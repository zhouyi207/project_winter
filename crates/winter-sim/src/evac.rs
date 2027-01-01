use crate::{clock::HZ, game::*};
use serde::{Deserialize, Serialize};

pub const ROUTES: [Route; 3] = [Route::Car, Route::Plane, Route::Boat];
const SECOND: u16 = HZ as u16;
const TRAVEL: u16 = 6 * SECOND;
const BOARDING: u16 = 18 * SECOND;
const RALLY: u16 = 45 * SECOND;
const RETURN: u16 = 30 * SECOND;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Rally(Route),
    Previous,
    Next,
    Distress,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trip {
    #[default]
    Waiting,
    Approaching(u16),
    Docked,
    Boarding(u16),
    Departing(u16),
    Away(u16),
}

impl Trip {
    // Signed timetable from -1 (inbound) via zero (stopped) to +1 (outbound).
    pub fn travel(self) -> Option<f32> {
        match self {
            Self::Approaching(t) => Some(-f32::from(t) / f32::from(TRAVEL)),
            Self::Docked | Self::Boarding(_) => Some(0.),
            Self::Departing(t) => Some(1. - f32::from(t) / f32::from(TRAVEL)),
            Self::Waiting | Self::Away(_) => None,
        }
    }
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Record {
    pub meters: f32,
    pub lost_hp: f32,
    pub crates: u16,
    pub materials: u16,
    pub repairs: u16,
    pub rescues: u16,
    pub breaches: u16,
    pub falls: u16,
    active_ticks: u64,
    pub route: Option<Route>,
    pub escaped: bool,
}

impl Record {
    pub fn seconds(&self) -> u64 {
        self.active_ticks / HZ
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Event {
    Down(usize),
    Rescued(usize, usize),
    Cut(usize),
    Tamper(usize, Site),
    Signal(usize),
    Arrival(Route),
    Boarded(usize, Route),
    Escaped(Route, u8),
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct State {
    trips: [Trip; 3],
    rallied: [bool; 3],
    first_escape: Option<Route>,
    pub records: [Record; SEATS],
    pub timeline: [Option<(u64, Event)>; 10],
    watching: [Option<usize>; SEATS],
    pub(super) distress: [bool; SEATS],
    #[serde(skip)]
    last_hp: [f32; SEATS],
}

impl State {
    pub fn calling(&self, i: usize) -> bool {
        self.distress[i]
    }

    pub fn trip(&self, route: Route) -> Trip {
        self.trips[route as usize]
    }

    pub fn rallied(&self, route: Route) -> bool {
        self.rallied[route as usize]
    }

    pub fn time_left(&self, route: Route) -> Option<f32> {
        let (left, total) = match self.trip(route) {
            Trip::Approaching(t) | Trip::Departing(t) => (t, TRAVEL),
            Trip::Boarding(t) => (t, if self.rallied(route) { RALLY } else { BOARDING }),
            Trip::Away(t) => (t, RETURN),
            Trip::Waiting | Trip::Docked => return None,
        };
        Some(f32::from(left) / f32::from(total))
    }

    pub fn aboard(&self, i: usize) -> bool {
        self.records[i].route.is_some()
    }

    pub fn passenger(&self, i: usize) -> Option<Route> {
        let record = &self.records[i];
        record.route.filter(|_| !record.escaped)
    }

    pub fn passengers(&self, route: Route) -> usize {
        (0..SEATS)
            .filter(|&i| self.passenger(i) == Some(route))
            .count()
    }
}

pub(super) fn setup(g: &mut Game, _seed: u32) {
    g.evac = State {
        last_hp: std::array::from_fn(|i| g.players[i].hp),
        ..State::default()
    };
}

fn log(g: &mut Game, event: Event) {
    let now = g.elapsed_seconds();
    let history = &mut g.evac.timeline;
    history.rotate_left(1);
    *history.last_mut().unwrap() = Some((now, event));
}

// Called just before the successful work spends its materials.
pub(super) fn record(g: &mut Game, i: usize, action: Action) {
    let quantity = match action {
        Action::Deliver(site, item) => g
            .remaining(site)
            .find(|&(kind, _)| kind == item)
            .map_or(0, |(_, n)| n.min(g.players[i].count(item))),
        Action::Install(_) => 1,
        _ => 0,
    };
    let row = &mut g.evac.records[i];
    match action {
        Action::Loot(_) => row.crates = row.crates.saturating_add(1),
        Action::Deliver(..) | Action::Install(_) | Action::Patch(_) => {
            row.materials = row.materials.saturating_add(quantity);
            row.repairs = row.repairs.saturating_add(1);
        }
        Action::Rescue(target) => {
            row.rescues = row.rescues.saturating_add(1);
            log(g, Event::Rescued(i, target));
        }
        Action::Transmit => log(g, Event::Signal(i)),
        Action::Cut(_) | Action::Tamper(_) => {
            row.breaches = row.breaches.saturating_add(1);
            let event = if let Action::Tamper(site) = action {
                Event::Tamper(i, site)
            } else {
                Event::Cut(i)
            };
            log(g, event);
        }
        _ => {}
    }
}

fn health(g: &mut Game, i: usize) {
    let hp = g.players[i].hp;
    let before = std::mem::replace(&mut g.evac.last_hp[i], hp);
    if hp < before {
        let row = &mut g.evac.records[i];
        row.lost_hp += before - hp;
        if hp <= 0. {
            row.falls = row.falls.saturating_add(1);
            log(g, Event::Down(i));
        }
    }
}

pub fn notice(g: &Game, route: Route) -> Option<&'static str> {
    match g.evac.trip(route) {
        Trip::Waiting if g.escape_ready(route) => Some("等候救援"),
        Trip::Approaching(_) => Some("即将到站"),
        Trip::Departing(_) => Some("本班已出发"),
        Trip::Away(_) => Some("返程中"),
        _ => None,
    }
}

fn at_stop(g: &Game, i: usize, route: Route) -> bool {
    !g.is_spy(i)
        && g.active(i)
        && g.escape_ready(route)
        && matches!(g.evac.trip(route), Trip::Docked | Trip::Boarding(_))
        && match route {
            Route::Car => g.near_car(i),
            Route::Boat | Route::Plane => {
                g.players[i].pos.distance_squared(route.position()) <= Site::REACH * Site::REACH
            }
        }
}

pub fn can_rally(g: &Game, i: usize, route: Route) -> bool {
    !g.evac.rallied(route) && at_stop(g, i, route)
}

pub(super) fn board(g: &mut Game, i: usize, route: Route) {
    if g.phase != Phase::Playing || !at_stop(g, i, route) {
        return;
    }
    let p = &mut g.players[i];
    p.interrupt();
    p.speed = 0.;
    let s = &mut g.evac;
    s.records[i].route = Some(route);
    if s.trip(route) == Trip::Docked {
        s.trips[route as usize] = Trip::Boarding(if s.rallied(route) { RALLY } else { BOARDING });
    }
    log(g, Event::Boarded(i, route));
}

pub(super) fn destination(g: &Game, i: usize) -> Option<Route> {
    if g.is_spy(i) || !g.active(i) {
        return None;
    }
    let pos = g.players[i].pos;
    ROUTES
        .into_iter()
        .filter(|&r| g.escape_ready(r))
        .min_by_key(|&r| {
            let priority = match g.evac.trip(r) {
                Trip::Boarding(_) => 0,
                Trip::Docked if g.evac.rallied(r) => 1,
                Trip::Docked | Trip::Approaching(_) | Trip::Waiting => 2,
                Trip::Departing(_) | Trip::Away(_) => 3,
            };
            (priority, pos.distance_squared(r.position()) as u32)
        })
}

fn observer(g: &Game, i: usize) -> bool {
    let p = &g.players[i];
    g.evac.records[i].escaped || (p.hp <= 0. && p.rescue <= 0.)
}

fn cycle(g: &Game, from: usize, step: usize) -> Option<usize> {
    (1..=SEATS)
        .map(|offset| (from + offset * step) % SEATS)
        .find(|&j| g.active(j))
}

// Keep the chosen perspective in the snapshot: a guest's off-screen players
// may already have been redacted. Never filter by role, even on the host.
pub fn watch(g: &Game, i: usize) -> usize {
    if g.phase == Phase::Playing && observer(g, i) {
        g.evac.watching[i].unwrap_or(i)
    } else {
        i
    }
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    if g.phase != Phase::Playing || i >= SEATS {
        return;
    }
    match command {
        Command::Previous | Command::Next if observer(g, i) => {
            let step = if command == Command::Next {
                1
            } else {
                SEATS - 1
            };
            g.evac.watching[i] = cycle(g, watch(g, i), step);
        }
        Command::Distress if g.humans[i] && g.players[i].rescue > 0. => {
            g.evac.distress[i] = true;
        }
        Command::Rally(route) if can_rally(g, i, route) => {
            g.evac.rallied[route as usize] = true;
            if let Trip::Boarding(t) = &mut g.evac.trips[route as usize] {
                *t = RALLY;
            }
        }
        _ => {}
    }
}

fn advance(g: &mut Game, route: Route) -> Trip {
    use Trip::*;
    let current = g.evac.trip(route);
    match current {
        Waiting if g.escape_ready(route) => Approaching(TRAVEL),
        Approaching(_) | Boarding(_) if route == Route::Plane && g.storm() => current,
        Approaching(1) => {
            log(g, Event::Arrival(route));
            Docked
        }
        Approaching(t) => Approaching(t - 1),
        Boarding(1) => Departing(TRAVEL),
        Boarding(t) => Boarding(t - 1),
        Departing(1) => {
            let mut count = 0;
            for i in 0..SEATS {
                if g.evac.passenger(i) == Some(route) {
                    g.evac.records[i].escaped = true;
                    count += 1;
                }
            }
            log(g, Event::Escaped(route, count));
            g.evac.first_escape.get_or_insert(route);
            g.evac.rallied[route as usize] = false;
            Away(RETURN)
        }
        Departing(t) => Departing(t - 1),
        Away(1) => Waiting,
        Away(t) => Away(t - 1),
        Waiting | Docked => current,
    }
}

pub(super) fn tick(g: &mut Game) {
    for route in ROUTES {
        g.evac.trips[route as usize] = advance(g, route);
    }
    for i in 0..SEATS {
        health(g, i);
        if g.players[i].rescue <= 0. {
            g.evac.distress[i] = false;
        }
        if g.active(i) {
            let row = &mut g.evac.records[i];
            row.active_ticks += 1;
            row.meters += g.players[i].speed * TICK;
        }
        if observer(g, i) {
            if g.evac.watching[i].is_none_or(|j| !g.active(j)) {
                g.evac.watching[i] = cycle(g, i, 1);
            }
        } else {
            g.evac.watching[i] = None;
        }
    }
}

// No crew left on foot. Let every occupied vehicle finish its journey before
// revealing identities, including simultaneous departures on separate routes.
pub(super) fn finish(g: &mut Game) {
    let mut moving = false;
    for trip in &mut g.evac.trips {
        match trip {
            Trip::Boarding(t) => {
                *t = (*t).min(3 * SECOND);
                moving = true;
            }
            Trip::Departing(_) => moving = true,
            _ => {}
        }
    }
    if !moving {
        for i in 0..SEATS {
            health(g, i);
        }
        g.phase = Phase::Over(g.evac.first_escape.map_or(End::Down, End::Escape));
    }
}

pub fn redact(g: &mut Game, i: usize) {
    if matches!(g.phase, Phase::Over(_)) {
        return;
    }
    g.evac.timeline.fill(None);
    for j in 0..SEATS {
        if i != j {
            g.evac.watching[j] = None;
            let row = &mut g.evac.records[j];
            *row = Record {
                route: row.route,
                escaped: row.escaped,
                ..Record::default()
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(site: Site, g: &mut Game) {
        for &(kind, count) in site.cost() {
            g.players[0].pack[0] = Some(Stack { kind, count });
            g.deliver(0, site, kind);
        }
    }

    fn crew() -> Game {
        let mut g = Game::lobby();
        g.spy = Some(3);
        g.humans.fill(true);
        g.phase = Phase::Playing;
        setup(&mut g, 0);
        ready(Site::Boat, &mut g);
        crate::quest::complete(&mut g, Route::Boat);
        for player in &mut g.players {
            player.pos = Route::Boat.position();
        }
        g
    }

    fn pass(g: &mut Game, ticks: u16) {
        for _ in 0..ticks {
            g.clock.advance();
            tick(g);
            if !(0..SEATS).any(|i| !g.is_spy(i) && g.active(i)) {
                finish(g);
            }
            if g.phase != Phase::Playing {
                break;
            }
        }
    }

    #[test]
    fn boarding_is_shared_but_only_departure_secures_passengers() {
        let mut g = crew();
        let boat = Route::Boat;
        pass(&mut g, 1);
        board(&mut g, 0, boat);
        assert!(!g.aboard(0), "cannot board before docking");
        pass(&mut g, TRAVEL);
        board(&mut g, 3, boat);
        assert!(!g.aboard(3), "the spy cannot start the countdown");
        board(&mut g, 0, boat);
        pass(&mut g, BOARDING - 1);
        board(&mut g, 1, boat);
        assert_eq!(g.evac.passengers(boat), 2);
        pass(&mut g, 1);
        board(&mut g, 2, boat);
        assert!(g.active(2), "the doors closed before the last boarding");
        assert!(!g.evac.records[0].escaped);
        pass(&mut g, TRAVEL);
        assert!(g.evac.records[0].escaped && g.evac.records[1].escaped);
        assert_eq!(g.phase, Phase::Playing);
        pass(&mut g, RETURN + 1 + TRAVEL);
        board(&mut g, 2, boat);
        assert_eq!(
            g.evac.passengers(boat),
            1,
            "tickets from the first trip must not be reused"
        );
        assert_eq!(g.phase, Phase::Playing);
        pass(&mut g, BOARDING + TRAVEL);
        assert_eq!(g.phase, Phase::Over(End::Escape(boat)));
    }

    #[test]
    fn mixed_routes_wait_for_every_occupied_vehicle_to_clear() {
        let mut g = crew();
        ready(Site::Bridge, &mut g);
        ready(Site::Plane, &mut g);
        crate::quest::complete(&mut g, Route::Plane);
        pass(&mut g, 1 + TRAVEL);
        board(&mut g, 0, Route::Boat);
        pass(&mut g, BOARDING);
        g.players[1].pos = Route::Plane.position();
        board(&mut g, 1, Route::Plane);
        g.players[2].hp = 0.;
        pass(&mut g, TRAVEL);
        assert!(g.evac.records[0].escaped);
        assert!(!g.evac.records[1].escaped && g.phase == Phase::Playing);
        pass(&mut g, TRAVEL);
        assert!(g.evac.records[1].escaped);
        assert_eq!(g.phase, Phase::Over(End::Escape(Route::Boat)));
    }

    #[test]
    fn observer_cannot_scout_while_revivable_or_read_hidden_records() {
        let mut g = crew();
        g.players[0].fall();
        issue(&mut g, 0, Command::Next);
        assert_eq!(watch(&g, 0), 0);
        g.players[0].rescue = 0.;
        tick(&mut g);
        assert_eq!(watch(&g, 0), 1);
        issue(&mut g, 0, Command::Previous);
        assert_eq!(watch(&g, 0), 3, "cycling must not exclude the hidden spy");
        record(&mut g, 3, Action::Cut(0));
        let mut frame = g.clone();
        redact(&mut frame, 0);
        assert_eq!(watch(&frame, 0), 3);
        assert_eq!(frame.evac.records[3].breaches, 0);
        assert!(frame.evac.timeline.iter().all(Option::is_none));
        g.players[3].fall();
        tick(&mut g);
        assert_eq!(watch(&g, 0), 1);
        g.players[1].fall();
        g.players[2].fall();
        finish(&mut g);
        redact(&mut g, 0);
        assert_eq!(g.phase, Phase::Over(End::Down));
        assert_eq!(g.evac.records[3].breaches, 1);
    }
}
