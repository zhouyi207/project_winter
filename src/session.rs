use crate::{
    link::{Client, Host, JoinError},
    menu::{
        Desk, Dialog, Menu, Mode, Panel,
        options::Draft,
        plans::{Plan, Plans},
    },
    radio::{Radio, Section},
    voice::{Mix, Packet, Voice},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    env, io,
    net::{IpAddr, SocketAddr},
    process::Command,
    sync::{Arc, OnceLock},
};
use winter_controls::{ActionState, Key, Settings};
use winter_sim::{
    departure::Departure, game::*, island, physics::Drive, sim::Input, trails::Trails,
};

pub(crate) const PORT: u16 = 47632;
const USAGE: &str = "冬日求生\n  cargo run                       单机\n  cargo run -- --host [IP:端口]   主持可信局域网对局 (默认 0.0.0.0:47632)\n  cargo run -- --join IP[:端口]   加入房间\n  WINTER_SEED=7397 cargo run      指定雪岛种子（单机或房主）\n  WINTER_HOUR=21 cargo run        指定开局小时（0～23，单机或房主）";

// Terrain, recipes and authority plugins are fixed before Bevy starts. Tear down the
// window normally before switching to a different world; never run two simulations.
#[derive(Clone, Default, Resource)]
pub(crate) struct NextRoom(Arc<OnceLock<Option<SocketAddr>>>);

impl NextRoom {
    fn switch(&self, address: Option<SocketAddr>, exit: &mut MessageWriter<AppExit>) {
        if self.0.set(address).is_ok() {
            exit.write(AppExit::Success);
        }
    }

    pub(crate) fn finish(self, status: AppExit) -> AppExit {
        let Some(destination) = self.0.get() else {
            return status;
        };
        let run = || -> io::Result<()> {
            let mut child = Command::new(env::current_exe()?);
            if let Some(addr) = destination {
                child.arg("--visit").arg(addr.to_string());
            }
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                Err(child.exec())
            }
            #[cfg(not(unix))]
            child.spawn().map(|_| ())
        };
        match run() {
            Ok(()) => AppExit::Success,
            Err(e) => {
                eprintln!("无法切换房间：{e}");
                AppExit::error()
            }
        }
    }
}

pub(crate) fn announce(desk: Res<Desk>, mut radio: ResMut<Radio>) {
    if desk.mode == Mode::Host {
        radio.announce(desk.room_addr);
    }
}

enum Link {
    Solo,
    Host(Host),
    Guest(Client),
}

#[derive(Resource)]
pub struct Session {
    link: Link,
    controls: [Input; SEATS],
    silence: [f32; SEATS],
    broadcast: bool,
}

#[derive(Serialize, Deserialize)]
struct ClientInput {
    input: Input,
    suit: usize,
    confirmed: bool,
    speech: Packet,
}

#[derive(Serialize, Deserialize)]
struct Frame {
    seat: usize,
    suits: [usize; SEATS],
    lobby_rules: Option<Departure>,
    game: Game,
    speech: Mix,
}

impl Frame {
    fn for_seat(game: &Game, seat: usize, suits: [usize; SEATS], rules: Departure) -> Self {
        let mut game = game.clone();
        winter_sim::scout::redact(&mut game, seat);
        winter_sim::social::redact(&mut game, seat);
        winter_sim::evac::redact(&mut game, seat);
        if matches!(game.phase, Phase::Briefing | Phase::Playing) && !game.is_spy(seat) {
            game.spy = None;
            game.cooldown = 0.;
            for p in &mut game.players {
                p.action = match p.action {
                    Some(Action::Cut(t)) => Some(Action::Install(t)),
                    Some(Action::Tamper(site)) => Some(Action::Patch(site)),
                    action => action,
                };
            }
        }
        Self {
            seat,
            suits,
            lobby_rules: (game.phase == Phase::Lobby).then_some(rules),
            game,
            speech: default(),
        }
    }
}

impl Session {
    pub fn open() -> io::Result<Option<(Self, Desk)>> {
        let args: Vec<_> = env::args().skip(1).collect();
        let address = |s: &str| {
            s.parse::<SocketAddr>()
                .or_else(|_| s.parse::<IpAddr>().map(|ip| SocketAddr::new(ip, PORT)))
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, USAGE))
        };
        let mut room_addr = None;
        let mut notice = None;
        let (link, mode) = match args.as_slice() {
            [] => (Link::Solo, Mode::Solo),
            [flag] if flag == "--help" || flag == "-h" => {
                println!("{USAGE}");
                return Ok(None);
            }
            [flag, rest @ ..] if flag == "--host" && rest.len() <= 1 => {
                let addr = address(rest.first().map_or("0.0.0.0", String::as_str))?;
                let host = Host::bind(addr)?;
                let addr = host.address()?;
                room_addr = Some(addr);
                println!("局域网房间 {addr} | 请仅在可信网络内使用");
                (Link::Host(host), Mode::Host)
            }
            [flag, addr] if flag == "--join" || flag == "--visit" => {
                let addr = address(addr)?;
                match Client::connect(addr) {
                    Ok(client) => {
                        room_addr = Some(addr);
                        (Link::Guest(client), Mode::Guest)
                    }
                    Err(JoinError::Denied(reason)) => {
                        room_addr = Some(addr);
                        notice = Some(reason);
                        (Link::Solo, Mode::Lost)
                    }
                    Err(JoinError::Network(e)) if flag == "--visit" => {
                        eprintln!("无法加入 {addr}：{e}");
                        notice = Some(if e.kind() == io::ErrorKind::InvalidData {
                            "地图或配方不兼容，请和房主使用相同的游戏版本。"
                        } else {
                            "无法连接。请检查地址和房间是否仍在开放。"
                        });
                        (Link::Solo, Mode::Solo)
                    }
                    Err(JoinError::Network(e)) => return Err(e),
                }
            }
            _ => return Err(io::Error::new(io::ErrorKind::InvalidInput, USAGE)),
        };
        if mode != Mode::Guest {
            let seed = match env::var_os("WINTER_SEED") {
                Some(raw) => raw.to_string_lossy().parse().map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "WINTER_SEED 需要 0 到 4294967295 之间的整数",
                    )
                })?,
                None => fastrand::u32(..),
            };
            if !island::select_seed(seed) {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "本次会话已载入其他地图",
                ));
            }
        }
        let mut desk = Desk::new(mode);
        desk.room_addr = room_addr;
        if notice.is_some() && mode == Mode::Solo {
            desk.open(Panel::Radio(Section::Browse));
        }
        desk.notice = notice;
        Ok(Some((
            Self {
                link,
                controls: default(),
                silence: [0.; SEATS],
                broadcast: false,
            },
            desk,
        )))
    }

    fn lost(&mut self, error: io::Error, game: &mut Game, desk: &mut Desk) {
        warn!("LAN connection closed: {error}");
        self.link = Link::Solo;
        let last = desk.room_addr;
        *desk = Desk::new(Mode::Lost);
        desk.room_addr = last;
        *game = Game::lobby();
    }

    fn network(
        &mut self,
        game: &mut Game,
        desk: &mut Desk,
        voice: &mut Voice,
        plans: &mut ResMut<Plans>,
        delta: f32,
    ) -> io::Result<()> {
        match &mut self.link {
            Link::Solo => {}
            Link::Host(host) => {
                if let Some(i) = host.accept(game.phase == Phase::Lobby)? {
                    game.humans[i] = true;
                    self.silence[i] = 0.;
                    self.controls[i] = default();
                }
                for i in 1..SEATS {
                    if !host.connected(i) {
                        continue;
                    }
                    self.silence[i] += delta;
                    for _ in 0..16 {
                        match host.receive::<ClientInput>(i) {
                            Ok(Some(packet)) => {
                                self.silence[i] = 0.;
                                match game.phase {
                                    Phase::Lobby if packet.suit < SEATS => {
                                        desk.suits[i] = packet.suit
                                    }
                                    Phase::Briefing => desk.confirmed[i] = packet.confirmed,
                                    Phase::Playing => {
                                        self.controls[i].merge(packet.input);
                                        voice.input(i, packet.speech);
                                    }
                                    _ => {}
                                }
                            }
                            Ok(None) => break,
                            Err(_) => {
                                host.disconnect(i);
                                break;
                            }
                        }
                    }
                    if self.silence[i] > 10. {
                        host.disconnect(i);
                    }
                    game.humans[i] = host.connected(i);
                }
            }
            Link::Guest(client) => {
                self.silence[0] += delta;
                for _ in 0..16 {
                    let Some(frame) = client.receive::<Frame>()? else {
                        break;
                    };
                    self.silence[0] = 0.;
                    let entering_result = game.phase != frame.game.phase
                        && matches!(frame.game.phase, Phase::Over(_));
                    if game.phase != frame.game.phase {
                        desk.click = None;
                        desk.confirmed = [false; SEATS];
                        desk.paused = false;
                        desk.journal = None;
                        desk.open(Panel::Room);
                        desk.dialog = None;
                        voice.reset();
                        self.controls = default();
                    }
                    desk.me = frame.seat;
                    desk.suits = frame.suits;
                    if let Some(rules) = frame.lobby_rules
                        && plans.active.rules != rules
                    {
                        plans.active.rules = rules;
                    }
                    *game = frame.game;
                    // A queued return-to-room must not hide the result from the career ledger.
                    if entering_result {
                        break;
                    }
                    if game.phase == Phase::Playing {
                        voice.receive(frame.speech);
                    }
                }
                if self.silence[0] > 10. {
                    return Err(io::ErrorKind::TimedOut.into());
                }
            }
        }
        Ok(())
    }
}

// Continuous commands and one-shot inputs share a packet, but key edges
// are consumed only once even when a slow render frame spans several ticks.
fn controls(
    keys: &ActionState<Key>,
    view: &crate::view::View,
    p: &Person,
    cmd: Option<Menu>,
) -> Input {
    use Key::*;
    if p.rescue > 0. {
        let distress = winter_sim::field::Command::Evac(winter_sim::evac::Command::Distress);
        return Input {
            command: (keys.just_pressed(&Interact) || cmd == Some(Menu::Issue(distress)))
                .then_some(distress),
            ..default()
        };
    }
    let axis = |a, b| (keys.pressed(&a) as i8 - keys.pressed(&b) as i8) as f32;
    let screen = vec2(axis(Right, Left), axis(Down, Up));
    let movement = view.world_direction(screen.normalize_or_zero()) * 100.;
    Input {
        axis: [movement.x.round() as i8, movement.y.round() as i8],
        sprint: keys.pressed(&Sprint),
        activate: keys.pressed(&Interact),
        sabotage: keys.pressed(&Sabotage),
        sit: keys.just_pressed(&Sit),
        interact: keys.just_pressed(&Interact) || cmd == Some(Menu::Interact),
        attack: keys.just_pressed(&Attack) || cmd == Some(Menu::Attack),
        craft: None,
        command: if let Some(Menu::Issue(intent)) = cmd {
            Some(intent)
        } else if keys.just_pressed(&Previous) {
            Some(winter_sim::field::Command::Evac(
                winter_sim::evac::Command::Previous,
            ))
        } else if keys.just_pressed(&Next) {
            Some(winter_sim::field::Command::Evac(
                winter_sim::evac::Command::Next,
            ))
        } else {
            None
        },
        guard: keys.pressed(&Guard),
        throw: keys.pressed(&Throw),
        strike: keys.pressed(&Attack),
        mark: keys.just_pressed(&Mark),
        transmit: keys.pressed(&Transmit),
        item: match cmd {
            Some(Menu::Item(command)) => Some(command),
            _ if keys.just_pressed(&DropItem) => {
                p.equipped().map(|kind| ItemCommand::Drop(EQUIPPED, kind))
            }
            _ if keys.just_pressed(&UseItem) => p.ration(),
            _ if keys.just_pressed(&CycleItem) => p.cycle_weapon(),
            _ => None,
        },
    }
}

// A pointer hold belongs to the displayed action, not whatever becomes
// available under the cursor after a teammate finishes or the player moves.
fn pointer_work(game: &Game, desk: &mut Desk, input: &mut Input) {
    let Some(task) = desk.primary_work else {
        return;
    };
    let i = desk.me;
    let sabotage = matches!(task, Action::Cut(_) | Action::Tamper(_));
    let current = if sabotage {
        game.sabotage(i) == Some(task)
    } else {
        game.interaction(i) == Some(winter_sim::game::Interaction::Work(task))
    };
    if !current || input.attack || input.item.is_some() || input.guard || input.throw {
        desk.primary_work = None;
    } else if sabotage {
        input.sabotage = true;
    } else {
        input.activate = true;
    }
}

pub fn update(
    mut session: ResMut<Session>,
    mut game: ResMut<Game>,
    mut desk: ResMut<Desk>,
    mut view: ResMut<crate::view::View>,
    mut voice: ResMut<Voice>,
    mut commands: Commands,
    draft: Option<ResMut<Draft>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    keys: Single<&ActionState<Key>>,
    mut prefs: ResMut<Settings>,
    time: Res<Time>,
    mut exit: MessageWriter<AppExit>,
    mut plans: ResMut<Plans>,
    mut radio: ResMut<Radio>,
    next: Res<NextRoom>,
) {
    let previous = game.phase;
    if let Err(error) = session.network(
        &mut game,
        &mut desk,
        &mut voice,
        &mut plans,
        time.delta_secs(),
    ) {
        voice.reset();
        session.lost(error, &mut game, &mut desk);
        radio.announce(None);
        commands.remove_resource::<Draft>();
        return;
    }
    if let Some(draft) = draft {
        let click = desk.click.take();
        if desk.mode == Mode::Lost
            || !(game.phase == Phase::Lobby || (game.phase == Phase::Playing && desk.paused))
            || Draft::input(draft, click, &keys, &keyboard, &mut prefs, &mut commands)
        {
            commands.remove_resource::<Draft>();
        }
        session.controls[0] = default();
        return;
    }
    let was_crafting = desk.crafting;
    let was_journal = desk.journal.is_some();
    // An input from the guest's previous screen must not confirm a new briefing.
    let cmd = if game.phase == previous {
        desk.command(game.phase, &keys, &mut prefs)
    } else {
        None
    };
    match cmd {
        Some(Menu::Settings) => commands.insert_resource(Draft::open(&prefs)),
        Some(Menu::Plan(plan)) => {
            plans.active = plan;
            desk.notice = None;
        }
        Some(Menu::Load(plan)) => {
            plans.active = plan;
            desk.open(Panel::Host);
        }
        Some(Menu::Save(slot)) => {
            if plans.slots[slot].is_some() {
                desk.dialog = Some(Dialog::Replace(slot));
            } else {
                let active = plans.active;
                plans.store(slot, Some(active));
                desk.notice = Some("预设已保存");
            }
        }
        Some(Menu::Create) if desk.mode == Mode::Solo && game.phase == Phase::Lobby => {
            match Host::bind(([0, 0, 0, 0], PORT).into())
                .and_then(|host| host.address().map(|addr| (host, addr)))
            {
                Ok((host, addr)) => {
                    session.link = Link::Host(host);
                    desk.mode = Mode::Host;
                    desk.room_addr = Some(addr);
                    desk.open(Panel::Room);
                    radio.announce(Some(addr));
                }
                Err(error) => {
                    warn!("Cannot host: {error}");
                    desk.notice = Some("无法建房。请检查端口 47632 是否已占用。");
                }
            }
        }
        Some(Menu::Join(addr)) if matches!(desk.mode, Mode::Solo | Mode::Lost) => {
            next.switch(Some(addr), &mut exit);
        }
        Some(Menu::Join(addr)) => desk.dialog = Some(Dialog::Switch(addr)),
        Some(Menu::Start | Menu::Drill)
            if game.phase == Phase::Lobby
                && (desk.mode == Mode::Solo
                    || desk.mode == Mode::Host && cmd == Some(Menu::Start)) =>
        {
            desk.practice = cmd == Some(Menu::Drill);
            let (rules, spy) = if desk.practice {
                (Plan::presets()[1].1.rules, None)
            } else {
                (plans.active.rules, Some(plans.active.spy(desk.mode)))
            };
            desk.dress_crew(&game.humans, prefs.suit);
            desk.confirmed = [false; SEATS];
            rules.begin(&mut game, spy, fastrand::u32(..));
            voice.reset();
            session.controls = default();
        }
        Some(Menu::Lobby) if desk.mode == Mode::Lost => next.switch(None, &mut exit),
        Some(Menu::Lobby) if desk.mode != Mode::Guest => {
            reset(&mut game, &mut desk, &mut voice);
        }
        Some(Menu::Accept) => match desk.dialog.take() {
            Some(Dialog::Exit) => {
                exit.write(AppExit::Success);
            }
            Some(Dialog::Lobby) => reset(&mut game, &mut desk, &mut voice),
            Some(Dialog::Switch(addr)) => next.switch(Some(addr), &mut exit),
            Some(Dialog::Leave) if desk.mode == Mode::Host => {
                session.link = Link::Solo;
                session.controls = default();
                radio.announce(None);
                voice.reset();
                *desk = Desk::new(Mode::Solo);
                *game = Game::lobby();
            }
            Some(Dialog::Leave) => next.switch(None, &mut exit),
            Some(Dialog::Replace(slot)) => {
                let active = plans.active;
                plans.store(slot, Some(active));
                desk.notice = Some("预设已替换");
            }
            Some(Dialog::Delete(slot)) => {
                plans.store(slot, None);
                desk.notice = Some("预设已删除");
            }
            None => {}
        },
        _ => {}
    }
    if game.phase == Phase::Briefing && desk.mode != Mode::Guest {
        game.start_if_confirmed(&desk.confirmed);
    }
    if matches!(game.phase, Phase::Over(_)) && desk.paused {
        desk.dialog = None;
    }
    if game.phase == Phase::Lobby && desk.mode == Mode::Host {
        desk.dress_crew(&game.humans, prefs.suit);
    }
    if game.phase != Phase::Playing {
        desk.paused = false;
        desk.map_open = false;
        desk.crafting = false;
        desk.journal = None;
        desk.inspecting = None;
        if game.phase == Phase::Lobby {
            view.set_if_neq(default());
        }
    }
    if game.phase != Phase::Playing || desk.overlay_open() {
        desk.primary_work = None;
    }
    if game.phase == Phase::Playing && (was_journal || desk.journal.is_some()) {
        // Journal commands survive a short click between fixed steps or sends.
        // Suppress movement while reading, not the server's world clock.
        let command = match cmd {
            Some(Menu::Issue(intent)) => Some(intent),
            _ => session.controls[0].command,
        };
        session.controls[0] = Input {
            command,
            ..default()
        };
    } else if was_crafting || desk.overlay_open() || game.phase != Phase::Playing {
        // The selection click must never double as an attack. Reject dark
        // sectors without closing; the host checks the ingredients again.
        session.controls[0] = default();
        if desk.crafting
            && let Some(Menu::Craft(output)) = cmd
            && game.can_craft(desk.me, output)
        {
            session.controls[0].craft = Some(output);
            desk.crafting = false;
        }
    } else {
        let turn =
            keys.just_pressed(&Key::TurnRight) as i8 - keys.just_pressed(&Key::TurnLeft) as i8;
        view.turn(turn, time.delta_secs());
        let mut input = controls(&keys, &view, &game.players[desk.me], cmd);
        input.strike |= desk.primary_attack;
        pointer_work(&game, &mut desk, &mut input);
        if input.interact || desk.inspecting.is_some() {
            let locker = match game.interaction(desk.me) {
                Some(winter_sim::game::Interaction::Storage(id, _)) => Some(id),
                _ => None,
            };
            if input.interact && !input.sabotage && desk.inspecting != locker {
                desk.inspecting = locker;
            } else if input.interact || desk.inspecting != locker {
                desk.inspecting = None;
            }
        }
        session.controls[0].merge(input);
    }
}

fn reset(game: &mut Game, desk: &mut Desk, voice: &mut Voice) {
    let humans = game.humans;
    *game = Game::lobby();
    game.humans = humans;
    desk.practice = false;
    desk.open(if desk.mode == Mode::Host {
        Panel::Room
    } else {
        Panel::Home
    });
    voice.reset();
}

pub fn simulate(
    mut session: ResMut<Session>,
    mut game: ResMut<Game>,
    desk: Res<Desk>,
    trails: Res<Trails>,
    mut drive: ResMut<Drive>,
) {
    drive.0 = if game.phase == Phase::Playing
        && matches!(desk.mode, Mode::Host | Mode::Solo)
        && !desk.frozen()
    {
        let inputs = session.controls.each_mut().map(Input::take);
        Some(game.step(&inputs, &trails))
    } else {
        None
    };
}

// FixedLast follows Avian's write-back, so stance, speed and position refer
// to the same simulation tick on every client.
pub fn send(
    mut session: ResMut<Session>,
    mut game: ResMut<Game>,
    mut desk: ResMut<Desk>,
    prefs: Res<Settings>,
    plans: Res<Plans>,
    mut voice: ResMut<Voice>,
) {
    if desk.mode != Mode::Host && desk.mode != Mode::Guest {
        return;
    }
    session.broadcast = !session.broadcast;
    if !session.broadcast {
        return;
    }
    let session = &mut *session;
    match &mut session.link {
        Link::Guest(client) => {
            let packet = ClientInput {
                input: session.controls[0].take(),
                suit: prefs.suit,
                confirmed: game.phase == Phase::Briefing && desk.confirmed[desk.me],
                speech: if game.phase == Phase::Playing {
                    voice.packet()
                } else {
                    default()
                },
            };
            if let Err(error) = client.send(&packet) {
                voice.reset();
                session.lost(error, &mut game, &mut desk);
            }
        }
        Link::Host(host) => {
            if game.phase == Phase::Playing {
                voice.route(&game);
            }
            for i in 1..SEATS {
                if !game.humans[i] {
                    continue;
                }
                let mut frame = Frame::for_seat(&game, i, desk.suits, plans.active.rules);
                if game.phase == Phase::Playing {
                    frame.speech = voice.output(i);
                }
                if host.send(i, &frame).is_err() {
                    host.disconnect(i);
                    game.humans[i] = false;
                }
            }
        }
        Link::Solo => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holding_a_prompt_cannot_pay_a_different_material_or_board() {
        let mut game = Game::lobby();
        game.begin(None, 7397);
        game.start_if_confirmed(&[true; SEATS]);
        let mut desk = Desk::new(Mode::Solo);
        let p = &mut game.players[0];
        p.pos = Site::Boat.position();
        p.pack.fill(None);
        p.pack[0] = Some(Stack::one(Supply::Wood));
        p.pack[1] = Some(Stack::one(Supply::Cell));
        desk.primary_work = Some(Action::Deliver(Site::Boat, Supply::Wood));
        let mut input = Input::default();
        pointer_work(&game, &mut desk, &mut input);
        assert!(input.activate && !input.attack && !input.sabotage);
        game.players[0].pack[0] = None;
        let mut input = Input::default();
        pointer_work(&game, &mut desk, &mut input);
        assert!(!input.activate && desk.primary_work.is_none());
        game.players[0].pack[0] = Some(Stack::one(Supply::Wood));
        pointer_work(&game, &mut desk, &mut input);
        assert!(!input.activate);
    }

    #[test]
    fn spy_and_sabotage_are_private_until_the_result() {
        let mut game = Game::lobby();
        let suits = [1, 2, 3, 0];
        let rules = Departure {
            opening: winter_sim::fronts::Opening::Sled,
            ..Plan::presets()[1].1.rules
        };
        let room = Frame::for_seat(&game, 1, suits, rules);
        let bytes = postcard::to_stdvec(&room).unwrap();
        let received: Frame = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(received.lobby_rules, Some(rules));
        rules.begin(&mut game, Some(2), 7397);
        let crew = Frame::for_seat(&game, 1, suits, rules);
        assert!(crew.lobby_rules.is_none());
        assert_eq!(crew.game.phase, Phase::Briefing);
        assert!(crew.game.discovered(1, BASE) && !crew.game.discovered(0, BASE));
        assert_eq!(crew.game.spy, None);
        assert_eq!(crew.game.cooldown, 0.);
        assert!(Frame::for_seat(&game, 2, suits, rules).game.is_spy(2));
        game.start_if_confirmed(&[true; SEATS]);
        game.players[2].action = Some(Action::Cut(1));
        let peer = Frame::for_seat(&game, 1, suits, rules);
        let bytes = postcard::to_stdvec(&peer).unwrap();
        let received: Frame = postcard::from_bytes(&bytes).unwrap();
        assert_eq!(received.seat, 1);
        assert_eq!(received.suits, suits);
        assert_eq!(received.game.spy, None);
        assert_eq!(received.game.cooldown, 0.);
        assert_eq!(received.game.players[2].action, Some(Action::Install(1)));
        let own = Frame::for_seat(&game, 2, suits, rules);
        assert!(own.game.is_spy(2));
        assert_eq!(own.game.players[2].action, Some(Action::Cut(1)));
        game.phase = Phase::Over(End::Escape(Route::Boat));
        let result = Frame::for_seat(&game, 1, suits, rules);
        assert!(result.game.is_spy(2) && !result.game.discovered(0, BASE));
    }
}
