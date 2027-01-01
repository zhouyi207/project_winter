use crate::{
    clock::HZ,
    explore, field,
    game::*,
    island::{self, Scatter},
    obstacles,
    scout::SoundKind,
    sim::Input,
    trails::{Goal, Trails},
    wildlife::Species,
};
use bevy::prelude::{Vec2, vec2};
use serde::{Deserialize, Serialize};

const SECOND: u16 = HZ as u16;
const HOLD: u16 = 10 * SECOND;
const CLAMP: u16 = 12 * SECOND;
const TRIP: u16 = 2 * SECOND;
pub const PANEL_SYNC: f32 = 0.25;
const DIG_REACH: f32 = 1.5;
const FREQUENCIES: u8 = 12;
const WIRING: [[u8; 3]; 6] = [
    [0, 1, 2],
    [0, 2, 1],
    [1, 0, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
];
pub const COLORS: [&str; 3] = ["红", "黄", "蓝"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Motor {
    #[default]
    Buried,
    Defend(u16),
    Ground(Vec2),
    Carried(usize),
    Installed,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    track: [Option<Route>; SEATS],
    pub terminals: [u8; 3],
    pub connected: u8,
    pub tripped: u16,
    pub dial: u8,
    channel: u8,
    pub huts: [u8; 2],
    pub notes: [bool; 2],
    pub code: [u8; 3],
    pub shift: u8,
    pub wheels: [[u8; 3]; SEATS],
    pub rejected: [bool; SEATS],
    pub decoded: bool,
    pub flag: Vec2,
    pub east: bool,
    marine: bool,
    pub motor: Motor,
    #[serde(skip)]
    unattended: u16,
    pub clamps: [u16; 2],
    pub synced: bool,
    pub fueled: bool,
    pub smoke: Option<u16>,
}

impl State {
    pub fn tracking(&self, i: usize) -> Route {
        self.track[i].unwrap_or(Route::Car)
    }

    pub(super) fn depart(&mut self, route: Route, assisted: bool) {
        self.track.fill(Some(route));
        if !assisted {
            return;
        }
        if route == Route::Car {
            self.connected = 3;
            self.dial = self.channel;
        } else {
            if route == Route::Plane {
                self.synced = true;
            }
            if route == self.motor_route() {
                self.notes = [true; 2];
                self.decoded = true;
                self.motor = Motor::Installed;
            } else {
                self.fueled = true;
                self.smoke = Some(HOLD);
            }
        }
    }

    pub fn carrying(&self, i: usize) -> bool {
        self.motor == Motor::Carried(i)
    }

    pub fn motor_site(&self) -> Site {
        if self.marine { Site::Boat } else { Site::Plane }
    }

    pub fn fuel_site(&self) -> Site {
        if self.marine { Site::Plane } else { Site::Boat }
    }

    pub fn motor_route(&self) -> Route {
        if self.marine {
            Route::Boat
        } else {
            Route::Plane
        }
    }

    pub fn mound(&self, east: bool) -> Vec2 {
        self.flag + Vec2::X * if east { 3. } else { -3. }
    }

    fn dig(&self) -> Vec2 {
        self.mound(self.east)
    }

    pub fn wired(&self) -> bool {
        self.connected == 3
    }

    pub fn tuned(&self) -> bool {
        self.wired() && self.dial == self.channel
    }

    pub fn strength(&self) -> u8 {
        100 - self.dial.abs_diff(self.channel) * 8
    }

    pub fn signaled(&self) -> bool {
        self.smoke == Some(HOLD)
    }

    /// Progress of the current sustained task, or time left on a lockout.
    pub fn route_meter(&self, route: Route) -> Option<f32> {
        if route == Route::Car && self.tripped > 0 {
            return Some(f32::from(self.tripped) / f32::from(TRIP));
        }
        if route == Route::Plane && !self.synced && self.clamps != [0; 2] {
            let left = self.clamps[0].max(self.clamps[1]);
            return Some(f32::from(left) / f32::from(CLAMP));
        }
        if route == self.motor_route() {
            if let Motor::Defend(left) = self.motor {
                return Some(1. - f32::from(left) / f32::from(HOLD));
            }
        } else if route != Route::Car && !self.signaled() {
            return self.smoke.map(|t| f32::from(t) / f32::from(HOLD));
        }
        None
    }

    pub fn aircraft_powered(&self) -> bool {
        if self.motor_route() == Route::Plane {
            self.motor == Motor::Installed
        } else {
            self.signaled()
        }
    }

    pub fn next_note(&self, pos: Vec2) -> Option<usize> {
        (0..2)
            .filter(|&n| !self.notes[n])
            .min_by_key(|&n| pos.distance_squared(explore::clue_spot(self.huts[n] as usize)) as u32)
    }
}

pub fn panel(east: bool) -> Vec2 {
    Site::Plane.position() + vec2(if east { 4. } else { -4. }, 1.25)
}

fn clear(pos: Vec2) -> bool {
    let m = island::map();
    island::walkable(pos)
        && !crate::cabin::inside(pos)
        && !crate::cabin::on_steps(pos)
        && pos.distance_squared(FIRE) > 4. * 4.
        && pos.distance_squared(m.car) > 6. * 6.
        && m.towers.iter().all(|p| pos.distance_squared(*p) > 5. * 5.)
        && m.sites
            .iter()
            .chain(&m.boxes)
            .chain(&m.ponds)
            .all(|p| pos.distance_squared(*p) > 4. * 4.)
        && m.shelters().all(|p| pos.distance_squared(p) > 5. * 5.)
        && crate::workshop::nodes()
            .iter()
            .all(|node| pos.distance_squared(node.pos) > 3.1 * 3.1)
        && obstacles::free_at(pos, obstacles::RADIUS)
}

// Anchor both snow drifts on open ground along an existing path. Prefer a
// different pack's hunting ground each round, without moving or respawning it.
fn clearing(g: &Game, rng: &mut Scatter) -> Vec2 {
    let wolves = g.animals.iter().filter(|a| a.kind == Species::Wolf);
    let den = wolves
        .min_by_key(|_| rng.range(0., 65536.) as u32)
        .unwrap()
        .pos;
    island::map()
        .paths()
        .flat_map(|(a, b)| (0..8).map(move |j| a.lerp(b, j as f32 / 8.)))
        .filter(|&p| {
            [-3., 0., 3.].into_iter().all(|dx| {
                let spot = p + Vec2::X * dx;
                spot.length_squared() > 14. * 14. && clear(spot) && obstacles::reachable(p, spot)
            })
        })
        .min_by_key(|p| p.distance_squared(den).to_bits())
        .expect("no open path for the motor cache")
}

pub(super) fn setup(g: &mut Game, seed: u32) {
    let mut rng = Scatter(seed ^ 0xad47_0b91);
    let first = rng.range(0., 4.) as u8;
    let second = (first + rng.range(1., 4.) as u8) % 4;
    g.quest = State {
        terminals: WIRING[rng.range(0., 6.) as usize],
        channel: rng.range(1., f32::from(FREQUENCIES + 1)) as u8,
        huts: [first, second],
        code: std::array::from_fn(|_| rng.range(0., 5.) as u8),
        shift: 1 + rng.range(0., 4.) as u8,
        east: rng.range(0., 1.) < 0.5,
        marine: rng.range(0., 1.) < 0.5,
        flag: clearing(g, &mut rng),
        ..State::default()
    };
}

pub fn requirement(g: &Game, route: Route) -> Option<&'static str> {
    let q = &g.quest;
    if crate::fronts::leaking(g, route) {
        return Some("漏油 · 关闭阀门");
    }
    if route == Route::Car {
        return if !g.built(Site::Generator) {
            Some("先修复发电站")
        } else if !q.wired() {
            Some("任务页 · 发电站接线")
        } else if !q.tuned() {
            Some("任务页 · 电台调频")
        } else {
            None
        };
    }
    if route == q.motor_route() {
        match q.motor {
            Motor::Buried if !q.notes.iter().all(|n| *n) => return Some("搜集两张密笺"),
            Motor::Buried if !q.decoded => return Some("任务页 · 解密笺"),
            Motor::Buried => return Some("用雪铲挖马达"),
            Motor::Defend(_) => return Some("守住挖掘点"),
            Motor::Ground(_) => return Some("搬运马达"),
            Motor::Carried(_) => return Some("运回马达安装"),
            Motor::Installed => {}
        }
    } else if !q.fueled {
        return Some("为载具加注燃料 ×1");
    } else if q.smoke.is_none() {
        return Some("点燃信号烟 · 需要木材 ×1");
    } else if !q.signaled() {
        return Some("守在载具旁维持烟柱");
    }
    (route == Route::Plane && !q.synced).then_some("同步机翼两侧控制台")
}

// The runway is surrounded by water. Approach the north bank from the
// outside of the cut, then aim straight across the narrow bridge.
fn runway_approach(pos: Vec2) -> Option<(Vec2, &'static str)> {
    let map = island::map();
    let gate = map.crossing();
    if map.airstrip().contains(pos) || gate.contains(pos) {
        return None;
    }
    let entry = Site::Bridge.position();
    let rim = map.channel();
    let dx = pos.x - entry.x;
    if pos.y > rim.min.y {
        let side = if dx < 0. {
            rim.min.x - 1.
        } else {
            rim.max.x + 1.
        };
        let y = if pos.y > rim.max.y && dx.abs() < rim.half_size().x + 0.5 {
            rim.max.y + 1.
        } else {
            entry.y
        };
        return Some((vec2(side, y), "绕行至桥头"));
    }
    if dx.abs() > 1. {
        return Some((entry, "机场桥头"));
    }
    None
}

pub fn marker(g: &Game, i: usize) -> Option<(Vec2, &'static str)> {
    let q = &g.quest;
    let pos = g.players[i].pos;
    let route = q.tracking(i);
    if route == Route::Car {
        if !g.built(Site::Generator) || !q.wired() || crate::fronts::leaking(g, route) {
            return Some((Site::Generator.position(), "发电站"));
        }
        if !q.tuned() || g.fault[Site::Radio as usize] > 0. {
            return Some((Site::Radio.position(), "电台"));
        }
        if g.online() < 2 {
            let towers = island::map().towers;
            let t = crate::scout::available_relays(g).min_by_key(|&t| {
                let known_socket = g.discovered(i, towers[t]) && g.power[t] > 0;
                (!known_socket, towers[t].distance_squared(pos).to_bits())
            })?;
            return Some((towers[t], ["信号塔 A", "信号塔 B", "信号塔 C"][t]));
        }
        if !g.built(Site::Radio) {
            return Some((Site::Radio.position(), "电台"));
        }
    } else {
        let site = if route == Route::Plane {
            Site::Plane
        } else {
            Site::Boat
        };
        let damaged = g.fault[site as usize] > 0. || crate::fronts::leaking(g, route);
        if route == q.motor_route() && !damaged {
            if let Some(n) = q.next_note(pos) {
                return Some((explore::clue_spot(q.huts[n] as usize), "密笺"));
            }
            match q.motor {
                Motor::Buried => return q.decoded.then_some((q.flag, "红旗")),
                Motor::Defend(_) => return Some((q.dig(), "防守")),
                Motor::Ground(p) => return Some((p, "马达")),
                Motor::Carried(j) if j != i && g.visible_to(i, j) => {
                    return Some((g.players[j].pos, "马达"));
                }
                _ => {}
            }
        }
        if route == Route::Plane {
            if !g.built(Site::Bridge) {
                return Some((Site::Bridge.position(), "断桥"));
            }
            if let Some(waypoint) = runway_approach(pos) {
                return Some(waypoint);
            }
            if !island::map().airstrip().contains(pos) {
                return Some((Site::Plane.position(), "飞机"));
            }
            if g.built(Site::Plane) && q.aircraft_powered() && !q.synced && !damaged {
                let east =
                    q.clamps[0] > 0 || (q.clamps[1] == 0 && pos.x > Site::Plane.position().x);
                return Some((panel(east), "控制台"));
            }
        }
    }
    Some((route.position(), route.name()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Track(Route),
    Connect { color: u8, step: u8 },
    Tune { up: bool, from: u8 },
    Read(u8),
    Turn(u8),
    Decode,
    SetDown,
}

fn near(p: Vec2, target: Vec2, radius: f32) -> bool {
    p.distance_squared(target) <= radius * radius && obstacles::reachable(p, target)
}

pub fn at_site(g: &Game, i: usize, site: Site) -> bool {
    near(g.players[i].pos, site.position(), Site::REACH)
}

pub fn can_read(g: &Game, i: usize, n: usize) -> bool {
    let Some(&hut) = g.quest.huts.get(n) else {
        return false;
    };
    let spot = explore::clue_spot(hut as usize);
    let p = g.players[i].pos;
    !g.quest.notes[n]
        && island::hut_index(p) == Some(hut as usize)
        && p.distance_squared(spot) <= 2.5 * 2.5
}

fn set_down(g: &mut Game, i: usize) {
    let p = g.players[i].pos;
    let q = &mut g.quest;
    // Never leave the only motor on a bridge, behind a locked door, or on
    // top of another work prompt. A stranded crate returns to the dig site.
    let drop = if clear(p) && !island::map().channel().contains(p) {
        p
    } else {
        q.dig()
    };
    q.motor = Motor::Ground(drop);
    q.unattended = 0;
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    if i >= SEATS || g.phase != Phase::Playing || !g.active(i) {
        return;
    }
    let q = &g.quest;
    match command {
        Command::Track(route) => {
            g.quest.track[i] = Some(route);
            g.fronts.tracking[i] = false;
        }
        Command::Connect { color, step }
            if color < 3
                && step < 3
                && q.connected == step
                && q.tripped == 0
                && g.built(Site::Generator)
                && at_site(g, i, Site::Generator) =>
        {
            if q.terminals[color as usize] == step {
                g.quest.connected += 1;
                g.scout.feedback(i, SoundKind::PowerOn);
            } else {
                g.quest.connected = 0;
                g.quest.tripped = TRIP;
                g.scout.feedback(i, SoundKind::PowerOff);
            }
        }
        Command::Tune { up, from }
            if q.wired()
                && !q.tuned()
                && q.dial == from
                && g.built(Site::Generator)
                && at_site(g, i, Site::Radio) =>
        {
            g.quest.dial = if up {
                (from + 1).min(FREQUENCIES)
            } else {
                from.saturating_sub(1)
            };
            if g.quest.dial != from {
                g.scout.feedback(i, SoundKind::Radio);
            }
        }
        Command::Read(n) if can_read(g, i, n as usize) => {
            g.quest.notes[n as usize] = true;
            g.scout.feedback(i, SoundKind::Page);
        }
        Command::Turn(n) if n < 3 && q.notes == [true; 2] && !q.decoded => {
            let wheel = &mut g.quest.wheels[i][n as usize];
            *wheel = (*wheel + 1) % 5;
            g.quest.rejected[i] = false;
            g.scout.feedback(i, SoundKind::PowerOn);
        }
        Command::Decode if q.notes == [true; 2] && !q.decoded => {
            let matches = q.wheels[i] == q.code.map(|d| (d + q.shift) % 5);
            g.quest.rejected[i] = !matches;
            g.quest.decoded = matches;
            let cue = if matches {
                SoundKind::Confirm
            } else {
                SoundKind::Reject
            };
            g.scout.feedback(i, cue);
        }
        Command::SetDown if q.carrying(i) => {
            set_down(g, i);
            g.scout.feedback(i, SoundKind::Drop);
        }
        _ => {}
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Dig,
    Lift,
    Fit,
    Fuel,
    Light,
    Panel(bool),
}

impl Task {
    pub fn position(self, g: &Game) -> Vec2 {
        let q = &g.quest;
        match self {
            Self::Dig => q.dig(),
            Self::Lift => match q.motor {
                Motor::Ground(p) => p,
                _ => q.dig(),
            },
            Self::Fit => q.motor_site().position(),
            Self::Fuel | Self::Light => q.fuel_site().position(),
            Self::Panel(east) => panel(east),
        }
    }

    pub fn seconds(self) -> f32 {
        match self {
            Self::Dig => 2.5,
            Self::Lift => 0.85,
            Self::Fit | Self::Fuel => 2.,
            Self::Light => 1.5,
            Self::Panel(_) => 5.,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dig => "挖马达",
            Self::Lift => "搬马达",
            Self::Fit => "装马达",
            Self::Fuel => "加油 ×1",
            Self::Light => "点烟 · 木材×1",
            Self::Panel(_) => "同步控制台",
        }
    }
}

pub(super) fn prompt(g: &Game, i: usize) -> Option<Interaction> {
    let work = |task| Some(Interaction::Work(Action::Quest(task)));
    let p = &g.players[i];
    let q = &g.quest;
    match q.motor {
        Motor::Buried if q.decoded && near(p.pos, q.dig(), DIG_REACH) => {
            return if p.equipped() == Some(Supply::Shovel) {
                work(Task::Dig)
            } else {
                Some(Interaction::Notice("雪下有马达 · 先装备雪铲"))
            };
        }
        Motor::Ground(at) if near(p.pos, at, DIG_REACH) => return work(Task::Lift),
        Motor::Carried(j) if j == i && at_site(g, i, q.motor_site()) && g.built(q.motor_site()) => {
            return work(Task::Fit);
        }
        _ => {}
    }
    if !q.synced && g.built(Site::Bridge) && g.built(Site::Plane) {
        for east in [false, true] {
            if q.clamps[east as usize] == 0 && near(p.pos, panel(east), DIG_REACH) {
                return work(Task::Panel(east));
            }
        }
    }
    if q.smoke.is_none() && at_site(g, i, q.fuel_site()) && g.built(q.fuel_site()) {
        if !q.fueled && p.has(Supply::Fuel) {
            return work(Task::Fuel);
        }
        if q.fueled && p.has(Supply::Wood) {
            return work(Task::Light);
        }
    }
    None
}

pub(super) fn finish(g: &mut Game, i: usize, task: Task) {
    if prompt(g, i) != Some(Interaction::Work(Action::Quest(task))) {
        return;
    }
    let q = &mut g.quest;
    match task {
        Task::Dig => q.motor = Motor::Defend(HOLD),
        Task::Lift => {
            q.motor = Motor::Carried(i);
            q.unattended = 0;
            q.track[i] = Some(q.motor_route());
        }
        Task::Fit => q.motor = Motor::Installed,
        Task::Fuel => {
            g.players[i].consume(Supply::Fuel, 1);
            q.fueled = true;
        }
        Task::Light => {
            g.players[i].consume(Supply::Wood, 1);
            q.smoke = Some(0);
        }
        Task::Panel(east) => q.clamps[east as usize] = CLAMP,
    }
    let cue = match task {
        Task::Dig => SoundKind::Dig,
        Task::Lift => SoundKind::Equip,
        Task::Fit => SoundKind::Repair,
        Task::Fuel => SoundKind::Pour,
        Task::Light => SoundKind::Ignite,
        Task::Panel(_) => SoundKind::PowerOn,
    };
    g.scout.feedback(i, cue);
}

fn attended(g: &Game, at: Vec2) -> bool {
    (0..SEATS).any(|i| g.active(i) && g.players[i].pos.distance_squared(at) <= 5. * 5.)
}

pub fn defense(g: &Game) -> Option<Vec2> {
    matches!(g.quest.motor, Motor::Defend(_))
        .then(|| g.quest.dig())
        .filter(|&p| attended(g, p))
}

pub fn contested(g: &Game) -> bool {
    let point = g.quest.dig();
    g.animals
        .iter()
        .any(|a| a.hp > 0 && a.kind != Species::Rabbit && near(a.pos, point, 3.))
}

pub(super) fn tick(g: &mut Game) {
    g.quest.tripped = g.quest.tripped.saturating_sub(1);
    match g.quest.motor {
        Motor::Defend(t) if defense(g).is_some() && !contested(g) => {
            g.quest.motor = if t <= 1 {
                Motor::Ground(g.quest.dig())
            } else {
                Motor::Defend(t - 1)
            };
        }
        Motor::Carried(i) if !g.active(i) || !g.humans[i] => set_down(g, i),
        Motor::Ground(p) if p != g.quest.dig() => {
            g.quest.unattended = if attended(g, p) {
                0
            } else {
                g.quest.unattended + 1
            };
            if g.quest.unattended >= 90 * SECOND {
                g.quest.motor = Motor::Ground(g.quest.dig());
            }
        }
        _ => {}
    }
    if let Some(t) = g.quest.smoke
        && t < HOLD
    {
        let tended = !g.storm() && attended(g, g.quest.fuel_site().position());
        g.quest.smoke = Some(if tended { t + 1 } else { t.saturating_sub(1) });
    }
    if !g.quest.synced && g.built(Site::Plane) {
        let mut pressed = g.quest.clamps.map(|t| t > 0);
        for (i, p) in g.players.iter().enumerate() {
            if let Some(Action::Quest(Task::Panel(east))) = p.action
                && g.active(i)
                && p.progress >= PANEL_SYNC
                && near(p.pos, panel(east), DIG_REACH)
            {
                pressed[east as usize] = true;
            }
        }
        g.quest.synced = pressed == [true; 2];
        for clamp in &mut g.quest.clamps {
            *clamp = clamp.saturating_sub(1);
        }
    }
}

// An unattended crew still needs a technician. Use the normal navigation
// fields and the same on-site journal commands as a human player.
pub(super) fn bot(g: &mut Game, i: usize, trails: &Trails) -> Option<Input> {
    let q = &g.quest;
    if q.tuned()
        || !g.built(Site::Generator)
        || !g.active(i)
        || g.is_spy(i)
        || (0..SEATS).any(|j| g.active(j) && !g.is_spy(j) && (g.humans[j] || j < i))
    {
        return None;
    }
    let p = &g.players[i];
    let site = if q.wired() {
        Site::Radio
    } else {
        Site::Generator
    };
    let mut input = Input::default();
    if p.needs_meal() {
        input.item = p.ration();
    }
    if !at_site(g, i, site) {
        let dir = trails.heading(p.pos, Goal::Project(site));
        input.axis = [(dir.x * 100.).round() as i8, (dir.y * 100.).round() as i8];
    } else if g.clock.ticks.is_multiple_of(8) {
        input.command = Some(field::Command::Quest(if q.wired() {
            Command::Tune {
                up: true,
                from: q.dial,
            }
        } else {
            let color = q.terminals.iter().position(|&step| step == q.connected)?;
            Command::Connect {
                color: color as u8,
                step: q.connected,
            }
        }));
    }
    Some(input)
}

#[cfg(test)]
pub(crate) fn complete(g: &mut Game, route: Route) {
    g.quest.depart(route, true);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game() -> Game {
        let mut g = Game::lobby();
        g.humans = [true; SEATS];
        g.begin(3, 130);
        g.phase = Phase::Playing;
        g
    }

    fn repair(g: &mut Game, site: Site) {
        for &(kind, count) in site.cost() {
            g.players[0].pack.fill(None);
            for _ in 0..count {
                assert!(g.players[0].store(kind));
            }
            g.deliver(0, site, kind);
        }
    }

    #[test]
    fn crossed_commands_cannot_rewire_or_retune_a_locked_station() {
        let mut g = game();
        g.power = [2, 2, 0];
        repair(&mut g, Site::Generator);
        let wire = |color, step| Command::Connect { color, step };
        let mut order = [0, 1, 2];
        order.sort_by_key(|&c| g.quest.terminals[c as usize]);
        issue(&mut g, 0, wire(order[0], 0));
        assert_eq!(g.quest.connected, 0);
        g.players[0].pos = Site::Generator.position();
        issue(&mut g, 0, wire(255, 0));
        issue(&mut g, 0, wire(order[1], 0));
        issue(&mut g, 0, wire(order[0], 0));
        assert_eq!(g.quest.connected, 0, "wrong order trips the breaker");
        for _ in 0..2 * SECOND {
            tick(&mut g);
        }
        for (step, color) in order.into_iter().enumerate() {
            issue(&mut g, 0, wire(color, step as u8));
            issue(&mut g, 0, wire(color, step as u8));
        }
        g.players[0].pos = Site::Radio.position();
        assert_ne!(g.work_prompt(0), Some(Interaction::Work(Action::Transmit)));
        for from in 0..FREQUENCIES {
            issue(&mut g, 0, Command::Tune { up: true, from });
        }
        let channel = g.quest.dial;
        issue(
            &mut g,
            0,
            Command::Tune {
                up: false,
                from: channel,
            },
        );
        assert_eq!(g.work_prompt(0), Some(Interaction::Work(Action::Transmit)));
    }

    #[test]
    fn shared_clues_gate_shovel_and_predators_interrupt_recovery() {
        let mut g = game();
        issue(&mut g, 0, Command::Read(255));
        issue(&mut g, 0, Command::Read(0));
        assert_eq!(g.quest.notes, [false; 2]);
        for n in 0..2 {
            g.players[n].pos = explore::clue_spot(g.quest.huts[n] as usize);
            issue(&mut g, n, Command::Read(n as u8));
        }
        g.players[0].pos = g.quest.dig();
        g.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Shovel));
        assert_eq!(prompt(&g, 0), None);
        for (n, digit) in g.quest.code.into_iter().enumerate() {
            for _ in 0..(digit + g.quest.shift) % 5 {
                issue(&mut g, 1, Command::Turn(n as u8));
            }
        }
        issue(&mut g, 1, Command::Decode);
        finish(&mut g, 0, Task::Dig);
        for a in &mut g.animals {
            a.hp = 0;
        }
        let wolf = g
            .animals
            .iter_mut()
            .find(|a| a.kind == Species::Wolf)
            .unwrap();
        wolf.hp = 1;
        wolf.pos = g.players[0].pos;
        tick(&mut g);
        assert_eq!(g.quest.motor, Motor::Defend(HOLD));
        for a in &mut g.animals {
            a.hp = 0;
        }
        for _ in 0..HOLD {
            tick(&mut g);
        }
        finish(&mut g, 0, Task::Lift);
        assert!(g.quest.carrying(0));
        g.players[0].hp = 0.;
        tick(&mut g);
        g.players[1].pos = g.players[0].pos;
        finish(&mut g, 1, Task::Lift);
        assert!(g.quest.carrying(1));
    }

    #[test]
    fn air_route_stages_at_the_open_crossing_instead_of_aiming_through_water() {
        let mut g = game();
        complete(&mut g, Route::Plane);
        let gate = island::bridge_gate();
        let rim = island::map().channel();
        let bridge = Site::Bridge.position();
        let plane = Site::Plane.position();
        let target = |g: &Game| marker(g, 0).unwrap().0;
        g.players[0].pos = bridge - Vec2::X * 9.;
        assert_eq!(target(&g), bridge);
        repair(&mut g, Site::Bridge);
        assert_eq!(target(&g), bridge);
        g.players[0].pos = rim.max + Vec2::X * 2. - Vec2::Y;
        let corner = target(&g);
        assert!(corner.x > rim.max.x && corner.y < rim.min.y);
        g.players[0].pos = corner;
        assert_eq!(target(&g), bridge);
        g.players[0].pos = bridge;
        assert_eq!(target(&g), plane);
        g.players[0].pos = gate.center();
        assert_eq!(target(&g), plane);
        repair(&mut g, Site::Plane);
        g.quest.synced = false;
        g.players[0].pos = panel(true);
        assert_eq!(target(&g), panel(true));
        finish(&mut g, 0, Task::Panel(true));
        assert_eq!(target(&g), panel(false));
    }

    #[test]
    fn simultaneous_panels_or_temporary_clamp_can_open_the_runway() {
        let mut g = game();
        repair(&mut g, Site::Bridge);
        repair(&mut g, Site::Plane);
        let hold = |g: &mut Game, i, east| {
            let p = &mut g.players[i as usize];
            p.pos = panel(east);
            p.action = Some(Action::Quest(Task::Panel(east)));
            p.progress = 0.4;
        };
        hold(&mut g, 0, false);
        hold(&mut g, 1, true);
        tick(&mut g);
        assert!(g.quest.synced);

        g.quest.synced = false;
        g.players[1].interrupt();
        finish(&mut g, 0, Task::Panel(false));
        g.players[0].interrupt();
        for _ in 0..CLAMP {
            tick(&mut g);
        }
        hold(&mut g, 0, true);
        tick(&mut g);
        assert!(
            !g.quest.synced,
            "expired clamp is not a permanent second player"
        );
        finish(&mut g, 0, Task::Panel(true));
        hold(&mut g, 0, false);
        tick(&mut g);
        assert!(g.quest.synced);
    }

    #[test]
    fn one_fuel_payment_and_a_tended_signal_are_needed_even_after_repair() {
        let mut g = game();
        let site = g.quest.fuel_site();
        repair(&mut g, Site::Bridge);
        repair(&mut g, site);
        for p in &mut g.players[..2] {
            p.pos = site.position();
            p.pack.fill(None);
            p.store(Supply::Fuel);
            p.store(Supply::Wood);
        }
        finish(&mut g, 0, Task::Fuel);
        finish(&mut g, 1, Task::Fuel);
        assert_eq!(g.players[1].count(Supply::Fuel), 1);
        finish(&mut g, 1, Task::Light);
        for p in &mut g.players {
            p.pos = Vec2::ZERO;
        }
        for _ in 0..HOLD {
            tick(&mut g);
        }
        assert!(!g.quest.signaled());
        g.players[1].pos = site.position();
        for _ in 0..HOLD {
            tick(&mut g);
        }
        assert!(g.quest.signaled());
    }
}
