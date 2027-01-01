use crate::{
    arsenal,
    clock::HZ,
    game::*,
    island::{self, Scatter},
    obstacles,
    scout::{self, SoundKind},
    wildlife::Species,
    workshop,
};
use bevy::prelude::{Vec2, vec2};
use serde::{Deserialize, Serialize};

const WARNING: u64 = 18 * HZ;
const CALM: u64 = 24 * HZ;
pub const DRIFT_RADIUS: f32 = 2.6;
pub const ICE_RADIUS: f32 = 1.7;
const CACHE_REACH: f32 = 2.;
// Use the same post-payment capacity check as crafting, including a full
// bag where the last piece of firewood frees the slot for the guide's food.
const AID: workshop::Recipe = workshop::Recipe {
    facility: workshop::Facility::Hand,
    cost: &[(Supply::Wood, 1)],
    output: Stack {
        kind: Supply::Jerky,
        count: 2,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RescueStage {
    Pinned,
    Cold,
    Safe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    Drop,
    Fog,
    Cold,
    Migration,
    Raid,
    Avalanche,
    Ice,
    Static,
    Leak(Route),
    Flyby,
    Aurora,
    Rescue(RescueStage),
}
use Event::*;

impl Event {
    pub fn name(self) -> &'static str {
        match self {
            Drop => "搜救空投",
            Fog => "海雾登陆",
            Cold => "极寒夜",
            Migration => "狼群迁徙",
            Raid => "狼群袭营",
            Avalanche => "雪崩封路",
            Ice => "冰面开裂",
            Static => "电磁干扰",
            Leak(Route::Car) => "发电站漏油",
            Leak(Route::Plane) => "飞机漏油",
            Leak(Route::Boat) => "救援船漏油",
            Flyby => "搜救机过境",
            Aurora => "极光",
            Rescue(_) => "雪地救援",
        }
    }

    pub fn advice(self) -> &'static str {
        match self {
            Drop => "搜箱取物",
            Fog => "依靠指南针",
            Cold => "举火或回屋",
            Migration => "绕行或引开",
            Raid => "进屋或靠火",
            Avalanche => "装备雪铲清路",
            Ice => "绕行或搭桥",
            Static => "靠近交谈",
            Leak(_) => "到场关闭阀门",
            Flyby => "室外用信号弹",
            Aurora => "视野增亮 · 间歇断讯",
            Rescue(RescueStage::Pinned) => "扶正雪橇 · 备木材×1",
            Rescue(RescueStage::Cold) => "交木材×1 为向导取暖",
            Rescue(RescueStage::Safe) => "向导获救 · 生火者已获肉干×2",
        }
    }

    pub fn trackable(self) -> bool {
        matches!(
            self,
            Drop | Avalanche | Leak(_) | Rescue(RescueStage::Pinned | RescueStage::Cold)
        )
    }

    fn duration(self) -> u64 {
        let seconds = match self {
            Drop => 78,
            Avalanche | Leak(_) | Rescue(_) => 60,
            Aurora | Migration | Ice => 50,
            Cold | Fog => 40,
            Raid | Static | Flyby => 30,
        };
        seconds * HZ
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Opening {
    #[default]
    Airdrop,
    Sled,
}

impl Opening {
    pub fn event(self) -> Event {
        match self {
            Self::Airdrop => Drop,
            Self::Sled => Rescue(RescueStage::Pinned),
        }
    }

    pub(super) fn schedule(self, g: &mut Game) {
        g.fronts.host.opening = self;
        if self == Self::Sled {
            g.fronts.host.due = 12 * HZ;
        }
    }
}

// Only the host deals the next card. The public state is the forecast or
// incident currently visible to all seats, not the deck or the next draw.
#[derive(Clone, Debug, Default)]
struct Director {
    opening: Opening,
    seed: u32,
    due: u64,
    dealt: u16,
    soaked: [bool; SEATS],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub event: Option<Event>,
    pub start: u64,
    pub origin: Vec2,
    pub answered: bool,
    pub cargo: [Option<Stack>; 4],
    pub(super) tracking: [bool; SEATS],
    #[serde(skip)]
    host: Director,
}

pub(super) fn setup(g: &mut Game, seed: u32) {
    let mut rng = Scatter(seed ^ 0x3cb4_920f);
    let due = rng.range(48., 65.) as u64 * HZ;
    g.fronts = State {
        host: Director {
            seed: rng.0,
            due,
            ..Director::default()
        },
        ..State::default()
    };
}

pub fn current(g: &Game) -> Option<Event> {
    let age = g.clock.ticks.checked_sub(g.fronts.start)?;
    g.fronts.event.filter(|e| age < e.duration())
}

/// Seconds to onset for a forecast, seconds to clear for an active incident.
pub fn remaining(g: &Game) -> f32 {
    let Some(event) = g.fronts.event else {
        return 0.;
    };
    let start = g.fronts.start;
    let end = if g.clock.ticks < start {
        start
    } else {
        start + event.duration()
    };
    end.saturating_sub(g.clock.ticks) as f32 / HZ as f32
}

/// Time left in the forecast or incident, measured against that phase's duration.
pub fn time_left(g: &Game) -> Option<f32> {
    let event = g.fronts.event?;
    let start = g.fronts.start;
    let now = g.clock.ticks;
    if now < start {
        Some((start - now) as f32 / WARNING as f32)
    } else {
        let duration = event.duration();
        Some(duration.saturating_sub(now - start) as f32 / duration as f32)
    }
}

pub fn progress(g: &Game) -> f32 {
    current(g).map_or(0., |e| {
        (g.clock.ticks - g.fronts.start) as f32 / e.duration() as f32
    })
}

pub fn tracked(g: &Game, seat: usize) -> Option<Event> {
    g.fronts
        .event
        .filter(|e| g.fronts.tracking[seat] && e.trackable())
}

pub fn marker(g: &Game) -> Option<(Vec2, &'static str)> {
    let event = g.fronts.event?;
    match event {
        Fog | Cold | Static | Flyby | Aurora | Rescue(RescueStage::Safe) => None,
        _ => Some((g.fronts.origin, event.name())),
    }
}

pub fn leaking(g: &Game, route: Route) -> bool {
    current(g) == Some(Leak(route))
}

pub fn interference(g: &Game) -> bool {
    !g.fronts.answered
        && match current(g) {
            Some(Static) => true,
            Some(Aurora) => (g.clock.ticks - g.fronts.start) % (14 * HZ) < 4 * HZ,
            _ => false,
        }
}

fn strength(g: &Game, event: Event) -> f32 {
    if current(g) != Some(event) {
        return 0.;
    }
    let age = g.clock.ticks - g.fronts.start;
    (age.min(event.duration() - age) as f32 / (4 * HZ) as f32).min(1.)
}

pub fn light(g: &Game) -> f32 {
    g.daylight().max(0.64 * strength(g, Aurora))
}

pub fn fog(g: &Game) -> f32 {
    strength(g, Fog)
}

pub(super) fn loss(g: &Game) -> f32 {
    0.62 * strength(g, Cold)
}

// Use cleared trail segments, not the empty-looking surface of a channel,
// another work panel or a point behind a collider. Reservoir sampling keeps
// the choice uniform without allocating a list of possible sites.
fn trail(rng: &mut Scatter, suitable: impl Fn(Vec2) -> bool) -> Vec2 {
    let map = island::map();
    let mut chosen = vec2(-12., -0.5);
    let mut count = u32::from(suitable(chosen));
    for (a, b) in map.paths() {
        let p = a.lerp(b, rng.range(0.25, 0.75));
        if p.length_squared() < 12. * 12.
            || !island::walkable(p)
            || !obstacles::free_at(p, 1.3)
            || map.channel().inflate(4.).contains(p)
            || map
                .sites
                .iter()
                .chain(&map.huts)
                .chain(&map.towers)
                .chain(&map.boxes)
                .chain(&map.ponds)
                .chain([&map.car])
                .any(|q| p.distance_squared(*q) < 7. * 7.)
            || !suitable(p)
        {
            continue;
        }
        count += 1;
        if rng.range(0., count as f32) < 1. {
            chosen = p;
        }
    }
    chosen
}

fn facility(route: Route) -> Site {
    match route {
        Route::Car => Site::Generator,
        Route::Plane => Site::Plane,
        Route::Boat => Site::Boat,
    }
}

fn draw(g: &Game, rng: &mut Scatter) -> (Event, u16) {
    let night = matches!(g.minute(), 0..=270 | 1080..);
    let wolves = g
        .animals
        .iter()
        .any(|a| a.kind == Species::Wolf && a.hp > 0);
    let mut routes = [Route::Boat, Route::Car, Route::Plane];
    routes.rotate_left((rng.range(0., 3.) as usize).min(2));
    let leak = routes.into_iter().find(|&r| g.built(facility(r))).map(Leak);
    let deck = [
        Some(Drop),
        Some(Fog),
        night.then_some(Cold),
        wolves.then_some(Migration),
        wolves.then_some(Raid),
        Some(Avalanche),
        Some(Ice),
        Some(Static),
        leak,
        Some(Flyby),
        night.then_some(Aurora),
        Some(Rescue(RescueStage::Pinned)),
    ];
    // The opener is safe, but still counts toward the deck's first rotation.
    let mut dealt = g.fronts.host.dealt;
    if dealt == 0 {
        let event = g.fronts.host.opening.event();
        let index = deck.iter().position(|&card| card == Some(event)).unwrap();
        return (event, 1 << index);
    }
    let mut eligible = 0u16;
    for (i, event) in deck.iter().enumerate() {
        if event.is_some() {
            eligible |= 1 << i;
        }
    }
    if eligible & !dealt == 0 {
        dealt = 0;
    }
    let mut choices = eligible & !dealt;
    let pick = rng.range(0., choices.count_ones() as f32) as u32;
    for _ in 0..pick {
        choices &= choices - 1;
    }
    let index = choices.trailing_zeros() as usize;
    (deck[index].unwrap(), dealt | (1 << index))
}

fn forecast(g: &mut Game) {
    let mut rng = Scatter(g.fronts.host.seed);
    let (event, dealt) = draw(g, &mut rng);
    // Leave a recovery window on both sides of the existing storm clock.
    if g.storm_in() < (WARNING + event.duration() + CALM) as f32 * TICK {
        g.fronts.host.due = g.clock.ticks + HZ;
        return;
    }
    let origin = match event {
        Drop | Avalanche | Migration => trail(&mut rng, |_| true),
        Rescue(_) => trail(&mut rng, |p| {
            // Keep the optional job off the motor dig, hut doors and harvests.
            p.distance_squared(g.quest.flag) > 7. * 7.
                && island::map()
                    .shelters()
                    .all(|h| p.distance_squared(h) > 7. * 7.)
                && workshop::nodes()
                    .iter()
                    .all(|n| p.distance_squared(n.pos) > 4. * 4.)
        }),
        Ice => {
            let ponds = &island::map().ponds;
            ponds[rng.range(0., ponds.len() as f32) as usize]
        }
        Raid => vec2(-3., 2.),
        Leak(route) => facility(route).position(),
        _ => Vec2::ZERO,
    };
    g.fronts = State {
        event: Some(event),
        origin,
        start: g.clock.ticks + WARNING,
        host: Director {
            seed: rng.0,
            dealt,
            due: g.clock.ticks,
            ..Director::default()
        },
        ..State::default()
    };
}

fn clear(g: &mut Game) {
    let mut rng = Scatter(g.fronts.host.seed);
    // Even if the first crate is emptied at touchdown, no dangerous front
    // can reach the camp during the first two minutes.
    let due = (g.clock.ticks + CALM + rng.range(0., 20.) as u64 * HZ).max(120 * HZ - WARNING);
    g.fronts = State {
        host: Director {
            seed: rng.0,
            due,
            dealt: g.fronts.host.dealt,
            ..Director::default()
        },
        ..State::default()
    };
}

pub(super) fn tick(g: &mut Game) {
    if g.fronts.host.due == 0 {
        return;
    }
    if g.storm() {
        g.fronts.host.due = g.clock.ticks + CALM;
        return;
    }
    let Some(event) = g.fronts.event else {
        if g.clock.ticks >= g.fronts.host.due {
            forecast(g);
        }
        return;
    };
    if g.clock.ticks < g.fronts.start {
        return;
    }
    if g.clock.ticks >= g.fronts.start + event.duration() {
        clear(g);
        return;
    }
    if g.clock.ticks == g.fronts.start {
        let pos = g.fronts.origin;
        match event {
            Avalanche => scout::noise(g, pos, 48., SoundKind::Avalanche),
            Ice => scout::noise(g, pos, 26., SoundKind::Ice),
            Drop => scout::noise(g, pos, 18., SoundKind::Drop),
            _ => {}
        }
    }
    if event == Ice {
        if g.clock.ticks == g.fronts.start {
            let pond = island::map()
                .ponds
                .iter()
                .position(|&p| p == g.fronts.origin)
                .unwrap();
            g.holes[pond] = None;
        }
        for i in 0..SEATS {
            if g.fronts.host.soaked[i] || !g.active(i) || !unsafe_ice(g, g.players[i].pos) {
                continue;
            }
            g.fronts.host.soaked[i] = true;
            let p = &mut g.players[i];
            p.heat = (p.heat - 12.).max(0.);
            p.stamina = (p.stamina - 18.).max(0.);
            arsenal::soak(g, i);
        }
    }
}

fn unsafe_ice(g: &Game, p: Vec2) -> bool {
    p.distance_squared(g.fronts.origin) < ICE_RADIUS * ICE_RADIUS && !workshop::on_bridge(g, p)
}

pub(super) fn motion(g: &Game, i: usize, velocity: Vec2) -> Vec2 {
    let p = g.players[i].pos;
    match current(g) {
        Some(Ice) if unsafe_ice(g, p) => velocity * 0.48,
        Some(Avalanche) => {
            let offset = p - g.fronts.origin;
            if (offset + velocity * TICK).length_squared() >= DRIFT_RADIUS * DRIFT_RADIUS {
                return velocity;
            }
            // Slide along the bank, but never push a player caught under the
            // first fall further in. Outward movement is always permitted.
            let normal = offset.normalize_or_zero();
            velocity - normal * velocity.dot(normal).min(0.)
        }
        _ => velocity,
    }
}

pub(super) fn flare(g: &mut Game, i: usize) {
    if current(g) == Some(Flyby) && !g.fronts.answered && g.active(i) && !g.indoors(i) {
        g.signal = GOAL;
        g.fronts.answered = true;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Dig,
    Seal,
    Open,
    Take(u8),
    FreeSled,
    Rewarm,
}

impl Task {
    pub fn position(self, g: &Game) -> Vec2 {
        g.fronts.origin
    }
    pub fn seconds(self) -> f32 {
        match self {
            Self::Dig => 3.,
            Self::Seal => 2.4,
            Self::Open => 1.4,
            Self::Take(_) => 0.55,
            Self::FreeSled => 2.,
            Self::Rewarm => 3.,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Dig => "铲开积雪",
            Self::Seal => "关闭漏油阀门",
            Self::Open => "开空投",
            Self::Take(_) => "取物资",
            Self::FreeSled => "扶正雪橇",
            Self::Rewarm => "生火救人 · 木材×1",
        }
    }
}

fn near(g: &Game, i: usize, radius: f32) -> bool {
    let p = g.players[i].pos;
    p.distance_squared(g.fronts.origin) <= radius * radius
        && obstacles::reachable(p, g.fronts.origin)
}

pub(super) fn prompt(g: &Game, i: usize) -> Option<Interaction> {
    let p = &g.players[i];
    let task = match current(g)? {
        Avalanche if near(g, i, DRIFT_RADIUS + 1.45) => {
            if p.equipped() != Some(Supply::Shovel) {
                return Some(Interaction::Notice("装备雪铲清路 · 也可绕行"));
            }
            Task::Dig
        }
        Leak(_) if near(g, i, Site::REACH) => Task::Seal,
        Rescue(stage) if g.humans[i] && !g.quest.carrying(i) && near(g, i, CACHE_REACH) => {
            match stage {
                RescueStage::Pinned => Task::FreeSled,
                RescueStage::Cold => {
                    if let Err(why) = AID.available(g, i) {
                        return Some(Interaction::Notice(match why {
                            workshop::Feedback::Materials => "向导失温 · 缺木材×1",
                            _ => "给肉干×2 腾出空位",
                        }));
                    }
                    Task::Rewarm
                }
                RescueStage::Safe => return None,
            }
        }
        Ice if p.pos.distance_squared(g.fronts.origin) <= 2.25 * 2.25 => {
            return Some(Interaction::Notice("冰层破裂 · 暂停垂钓"));
        }
        Drop if near(g, i, CACHE_REACH) => {
            if !g.fronts.answered {
                Task::Open
            } else {
                let Some(slot) = g
                    .fronts
                    .cargo
                    .iter()
                    .position(|s| s.is_some_and(|s| p.can_fit(s.kind, s.count)))
                else {
                    return Some(Interaction::Notice("背包已满"));
                };
                Task::Take(slot as u8)
            }
        }
        _ => return None,
    };
    Some(Interaction::Work(Action::Fronts(task)))
}

pub(super) fn opened(g: &Game, i: usize) -> bool {
    current(g) == Some(Drop) && g.fronts.answered && near(g, i, CACHE_REACH)
}

pub fn can_take(g: &Game, i: usize, slot: u8) -> bool {
    opened(g, i)
        && g.fronts
            .cargo
            .get(slot as usize)
            .copied()
            .flatten()
            .is_some_and(|s| g.players[i].can_fit(s.kind, s.count))
}

fn take(g: &mut Game, i: usize, slot: u8) {
    if !can_take(g, i, slot) {
        return;
    }
    let cell = &mut g.fronts.cargo[slot as usize];
    if g.players[i].store_stack(cell.unwrap()) {
        *cell = None;
        g.scout.feedback(i, SoundKind::Pickup);
        if g.fronts.cargo.iter().all(Option::is_none) {
            clear(g);
        }
    }
}

pub(super) fn finish(g: &mut Game, i: usize, task: Task) {
    if prompt(g, i) != Some(Interaction::Work(Action::Fronts(task))) {
        return;
    }
    match task {
        Task::Dig | Task::Seal => {
            let cue = if task == Task::Dig {
                SoundKind::Dig
            } else {
                SoundKind::Repair
            };
            g.scout.feedback(i, cue);
            clear(g);
        }
        Task::Open => {
            g.scout.feedback(i, SoundKind::Search);
            g.fronts.answered = true;
            g.fronts.cargo = [
                Stack::one(Supply::Flare),
                Stack {
                    kind: Supply::Ammo,
                    count: 6,
                },
                Stack {
                    kind: Supply::Bandage,
                    count: 2,
                },
                Stack::one(Supply::Cell),
            ]
            .map(Some);
        }
        Task::Take(slot) => take(g, i, slot),
        Task::FreeSled => {
            g.fronts.event = Some(Rescue(RescueStage::Cold));
            g.scout.feedback(i, SoundKind::Dig);
        }
        Task::Rewarm => {
            let p = &mut g.players[i];
            for &(kind, count) in AID.cost {
                p.consume(kind, count);
            }
            assert!(
                p.store_stack(AID.output),
                "reward space checked before spending"
            );
            g.fronts.event = Some(Rescue(RescueStage::Safe));
            g.scout.feedback(i, SoundKind::Confirm);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Take { start: u64, slot: u8 },
    Ground { start: u64 },
    Track { start: u64, enabled: bool },
}

pub fn can_ground(g: &Game, i: usize) -> bool {
    let p = &g.players[i];
    matches!(current(g), Some(Static | Aurora))
        && !g.fronts.answered
        && p.has(Supply::Wire)
        && p.pos.distance_squared(Site::Radio.position()) <= Site::REACH * Site::REACH
        && obstacles::reachable(p.pos, Site::Radio.position())
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    if i >= SEATS || g.phase != Phase::Playing || !g.active(i) {
        return;
    }
    match command {
        Command::Track { start, enabled }
            if start == g.fronts.start
                && !g.indoors(i)
                && g.fronts.event.is_some_and(Event::trackable) =>
        {
            g.fronts.tracking[i] = enabled;
        }
        Command::Take { start, slot } if start == g.fronts.start => take(g, i, slot),
        Command::Ground { start } if start == g.fronts.start && can_ground(g, i) => {
            g.players[i].consume(Supply::Wire, 1);
            g.fronts.answered = true;
            g.scout.feedback(i, SoundKind::PowerOn);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sim::Input, trails::Trails};
    use std::sync::LazyLock;

    fn hold(g: &mut Game, seats: &[usize], ticks: u64) {
        static PATHS: LazyLock<Trails> = LazyLock::new(Trails::default);
        let mut controls = [Input::default(); SEATS];
        for &i in seats {
            controls[i].activate = true;
        }
        for _ in 0..ticks {
            g.step(&controls, &PATHS);
        }
    }

    fn incident(event: Event, origin: Vec2) -> Game {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        g.clock.ticks = 1;
        setup(&mut g, 7397);
        g.fronts.start = 1;
        g.fronts.event = Some(event);
        g.fronts.origin = origin;
        g
    }

    #[test]
    fn storms_have_quiet_margins_and_the_first_incident_is_a_supply_flight() {
        let mut g = Game::lobby();
        setup(&mut g, 42);
        let mut last = None;
        let mut storms = 0;
        let mut events = 0;
        let mut clear_ticks = u64::MAX;
        for _ in 0..HZ * 1000 {
            g.clock.advance();
            tick(&mut g);
            if g.storm() {
                assert!(g.fronts.event.is_none());
                if clear_ticks != 0 {
                    storms += 1;
                }
                clear_ticks = 0;
            } else {
                clear_ticks = clear_ticks.saturating_add(1);
            }
            if let Some(event) = g.fronts.event {
                assert!(clear_ticks >= CALM);
                assert!(g.storm_in() >= CALM as f32 * TICK);
                if last != Some(g.fronts.start) {
                    assert_eq!(g.fronts.start - g.clock.ticks, WARNING);
                    if last.is_none() {
                        assert_eq!(event, Drop);
                    }
                    last = Some(g.fronts.start);
                    events += 1;
                }
            }
        }
        assert!(events >= 3 && storms >= 2);
    }

    #[test]
    fn chosen_rescue_keeps_its_warning_and_each_players_evacuation_orders() {
        use crate::{departure::Departure, quest};
        let mut g = Game::lobby();
        g.humans.fill(true);
        let plan = Departure {
            opening: Opening::Sled,
            route: Route::Boat,
            ..Departure::default()
        };
        plan.begin(&mut g, None, 7397);
        g.start_if_confirmed(&[true; SEATS]);
        for _ in 0..12 * HZ {
            g.clock.advance();
            tick(&mut g);
        }
        assert_eq!(g.fronts.event, Some(Rescue(RescueStage::Pinned)));
        assert_eq!(g.fronts.start - g.clock.ticks, WARNING);
        let start = g.fronts.start;
        let pin = Command::Track {
            start,
            enabled: true,
        };
        issue(&mut g, 0, pin);
        issue(&mut g, 0, pin);
        assert_eq!(tracked(&g, 0), g.fronts.event);
        assert_eq!(tracked(&g, 1), None);
        assert_eq!(g.quest.tracking(0), Route::Boat);
        quest::issue(&mut g, 0, quest::Command::Track(Route::Plane));
        assert_eq!(tracked(&g, 0), None);
        issue(&mut g, 1, pin);
        for _ in 0..WARNING {
            g.clock.advance();
            tick(&mut g);
        }
        g.players[1].pos = g.fronts.origin;
        finish(&mut g, 1, Task::FreeSled);
        assert_eq!(tracked(&g, 1), Some(Rescue(RescueStage::Cold)));
        finish(&mut g, 1, Task::Rewarm);
        assert_eq!(current(&g), Some(Rescue(RescueStage::Safe)));
        assert_eq!(tracked(&g, 1), None);

        // Use the actual cooldown so consecutive forecasts have distinct
        // timestamps, and test the delayed click against another pinnable job.
        for _ in 0..3600 * HZ {
            g.clock.advance();
            tick(&mut g);
            if g.fronts.event.is_some_and(Event::trackable) {
                break;
            }
        }
        assert!(g.fronts.start > start && g.fronts.event.is_some_and(Event::trackable));
        assert_ne!(g.fronts.event, Some(Rescue(RescueStage::Pinned)));
        issue(&mut g, 0, pin);
        assert_eq!(tracked(&g, 0), None);
        assert_eq!(tracked(&g, 1), None);
        let start = g.fronts.start;
        issue(
            &mut g,
            0,
            Command::Track {
                start,
                enabled: true,
            },
        );
        assert_eq!(tracked(&g, 0), g.fronts.event);
    }

    #[test]
    fn rescue_forecast_leads_to_one_shared_job_and_one_payout() {
        let mut g = Game::lobby();
        g.humans.fill(true);
        g.begin(None, 7397);
        g.start_if_confirmed(&[true; SEATS]);
        // Advance the real forecast deck, then play the encounter on foot.
        for _ in 0..3600 * HZ {
            g.clock.advance();
            tick(&mut g);
            if g.fronts.event == Some(Rescue(RescueStage::Pinned)) {
                break;
            }
        }
        assert_eq!(g.fronts.event, Some(Rescue(RescueStage::Pinned)));
        let (site, _) = marker(&g).unwrap();
        assert!(island::walkable(site) && obstacles::free_at(site, 1.3));
        assert!(!island::map().channel().contains(site));
        assert!(island::hut_index(site).is_none());
        // Isolate the simultaneous interactions from wandering wolves.
        for a in &mut g.animals {
            a.hp = 0;
        }
        g.players[0].pos = site - Vec2::X;
        g.players[1].pos = site + Vec2::X;
        assert_eq!(prompt(&g, 0), None);
        hold(&mut g, &[0, 1], WARNING - 1);
        assert_eq!(g.players[0].progress, 0.);
        hold(&mut g, &[0, 1], 6 * HZ);
        assert_eq!(current(&g), Some(Rescue(RescueStage::Cold)));
        assert_eq!(g.players[0].count(Supply::Wood), 2);
        assert_eq!(g.players[1].count(Supply::Wood), 2);
        hold(&mut g, &[], 1);
        hold(&mut g, &[0, 1], 4 * HZ);
        assert_eq!(current(&g), Some(Rescue(RescueStage::Safe)));
        assert_eq!(marker(&g), None);
        hold(&mut g, &[], 1);
        hold(&mut g, &[1, 0], 4 * HZ);
        assert_eq!(g.players[0].count(Supply::Wood), 1);
        assert_eq!(g.players[0].count(Supply::Jerky), 2);
        assert_eq!(g.players[1].count(Supply::Wood), 2);
        assert_eq!(g.players[1].count(Supply::Jerky), 0);
        g.begin(None, 7397);
        assert_eq!(g.fronts.event, None);
        assert!(!g.players[0].has(Supply::Jerky));
    }

    #[test]
    fn rescue_release_distance_and_expiry_cancel_payment() {
        let event = Rescue(RescueStage::Cold);
        let mut g = incident(event, vec2(-12., -0.5));
        g.humans.fill(true);
        g.players[0].pos = g.fronts.origin;
        g.players[0].pack[1] = Some(Stack::one(Supply::Wood));
        let before = g.players[0].pack;
        hold(&mut g, &[0], HZ);
        assert!(g.players[0].progress > 0.);
        hold(&mut g, &[], 1);
        assert_eq!(g.players[0].progress, 0.);
        hold(&mut g, &[0], HZ);
        g.players[0].pos += Vec2::X * (CACHE_REACH + 0.1);
        hold(&mut g, &[0], HZ);
        assert_eq!(g.players[0].action, None);
        hold(&mut g, &[], 1);
        g.players[0].pos = g.fronts.origin;
        // The last required tick coincides with expiry: the clock wins.
        g.clock.ticks = g.fronts.start + event.duration() - 3 * HZ;
        hold(&mut g, &[0], 3 * HZ);
        assert_eq!(g.fronts.event, None);
        assert_eq!(g.players[0].pack, before);
        assert_eq!(g.players[0].action, None);
        assert_eq!(g.phase, Phase::Playing);
    }

    #[test]
    fn rescue_checks_reward_capacity_after_paying_and_never_overflows() {
        let mut g = incident(Rescue(RescueStage::Cold), vec2(-12., -0.5));
        g.humans.fill(true);
        let p = &mut g.players[0];
        p.pos = g.fronts.origin;
        p.pack[..EQUIPPED as usize].fill(Some(Stack::one(Supply::Meal)));
        p.pack[0] = Some(Stack {
            kind: Supply::Wood,
            count: 2,
        });
        let full = p.pack;
        hold(&mut g, &[0], 4 * HZ);
        assert_eq!(g.players[0].pack, full);
        g.players[0].pack[0] = Some(Stack::one(Supply::Wood));
        g.players[0].pack[1] = Some(Stack {
            kind: Supply::Jerky,
            count: u16::MAX - 1,
        });
        let overflow = g.players[0].pack;
        hold(&mut g, &[], 1);
        hold(&mut g, &[0], 4 * HZ);
        assert_eq!(g.players[0].pack, overflow);
        g.players[0].pack[1] = Some(Stack::one(Supply::Meal));
        hold(&mut g, &[], 1);
        hold(&mut g, &[0], 4 * HZ);
        assert!(!g.players[0].has(Supply::Wood));
        assert_eq!(g.players[0].count(Supply::Jerky), 2);
        assert_eq!(g.players[0].count(Supply::Meal), u16::from(EQUIPPED - 1));
    }

    #[test]
    fn cargo_is_local_finite_and_bound_to_the_opened_crate() {
        let origin = vec2(-12., -0.5);
        let mut g = incident(Drop, origin);
        let claim = Command::Take { start: 1, slot: 0 };
        g.players[0].pos = origin;
        issue(&mut g, 0, claim);
        assert!(!g.players[0].has(Supply::Flare));
        assert!(g.contents(0, None).is_none());
        finish(&mut g, 0, Task::Open);
        let ammo = g.contents(0, None).unwrap().items[1].unwrap();
        assert_eq!(
            ammo.stack,
            Stack {
                kind: Supply::Ammo,
                count: 6
            }
        );
        assert!(g.contents(1, None).is_none());
        issue(&mut g, 1, claim);
        issue(&mut g, 0, Command::Take { start: 0, slot: 0 });
        issue(
            &mut g,
            0,
            Command::Take {
                start: 1,
                slot: 255,
            },
        );
        assert!(g.fronts.cargo[0].is_some());
        issue(&mut g, 0, claim);
        g.players[1].pos = origin;
        issue(&mut g, 1, claim);
        assert_eq!(g.players[0].count(Supply::Flare), 1);
        assert!(!g.players[1].has(Supply::Flare));
        assert_eq!(
            g.contents(1, None).unwrap().items[0].unwrap().take,
            ammo.take
        );
    }

    #[test]
    fn a_bank_blocks_entry_not_escape_and_only_an_equipped_shovel_clears_it() {
        let origin = vec2(-12., -0.5);
        let mut g = incident(Avalanche, origin);
        g.players[0].pos = origin + Vec2::X * DRIFT_RADIUS;
        assert_eq!(motion(&g, 0, -Vec2::X), Vec2::ZERO);
        g.players[0].pos = origin + Vec2::X;
        assert_eq!(motion(&g, 0, Vec2::X), Vec2::X);
        finish(&mut g, 0, Task::Dig);
        assert_eq!(current(&g), Some(Avalanche));
        g.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Shovel));
        finish(&mut g, 0, Task::Dig);
        assert_eq!(motion(&g, 0, -Vec2::X), -Vec2::X);
    }

    #[test]
    fn flyby_only_hears_one_outdoor_flare_and_does_not_bypass_the_radio() {
        let mut g = incident(Flyby, Vec2::ZERO);
        g.players[0].pos = crate::cabin::REST[0];
        flare(&mut g, 0);
        assert_eq!(g.signal, 0.);
        g.players[0].pos = vec2(0., 2.);
        flare(&mut g, 0);
        assert_eq!(g.signal, GOAL);
        assert!(!g.ready());
        g.signal = 2.;
        flare(&mut g, 0);
        assert_eq!(g.signal, 2.);
    }

    #[test]
    fn interference_can_only_be_grounded_at_the_panel_once_per_event() {
        let mut g = incident(Static, Vec2::ZERO);
        let p = &mut g.players[0];
        p.pack[1] = Some(Stack {
            kind: Supply::Wire,
            count: 2,
        });
        let ground = Command::Ground { start: 1 };
        issue(&mut g, 0, ground);
        assert!(interference(&g));
        g.players[0].pos = Site::Radio.position();
        issue(&mut g, 0, ground);
        issue(&mut g, 0, ground);
        assert!(!interference(&g));
        assert_eq!(g.players[0].count(Supply::Wire), 1);
    }

    #[test]
    fn a_raid_can_breach_camp_but_not_the_hearth_and_safety_returns_afterward() {
        let mut g = incident(Raid, vec2(-3., 2.));
        let wolf = g
            .animals
            .iter()
            .position(|a| a.kind == Species::Wolf)
            .unwrap();
        g.animals[wolf].pos = vec2(-3., 3.);
        g.players[0].pos = vec2(-3., 2.);
        g.update_wildlife();
        assert_eq!(g.animals[wolf].target(), Some(0));
        g.players[0].pos = FIRE + Vec2::Y;
        g.animals[wolf].pos = FIRE + Vec2::Y * 2.;
        for _ in 0..HZ {
            g.update_wildlife();
        }
        assert_eq!(g.players[0].hp, 100.);
        clear(&mut g);
        g.players[0].pos = vec2(-3., 2.);
        for _ in 0..HZ {
            g.update_wildlife();
        }
        assert_eq!(g.animals[wolf].target(), None);
        assert_eq!(g.players[0].hp, 100.);
    }

    #[test]
    fn ice_penalty_does_not_stack_each_step_and_mobility_recovers() {
        let pos = island::map().ponds[0];
        let mut g = incident(Ice, pos);
        g.players[0].pos = pos;
        g.holes[0] = Some(0.);
        tick(&mut g);
        assert!(g.holes[0].is_none());
        assert!(motion(&g, 0, Vec2::X).x < 1.);
        g.clock.advance();
        tick(&mut g);
        assert_eq!(g.players[0].heat, 88.);
        g.clock.ticks = g.fronts.start + Ice.duration();
        tick(&mut g);
        assert_eq!(motion(&g, 0, Vec2::X), Vec2::X);
    }
}
