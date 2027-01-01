use super::*;
use crate::clock::HZ;
use Supply::*;

fn hold(g: &mut Game, seat: usize, ticks: usize) {
    let mut input = [Input::default(); SEATS];
    input[seat].activate = true;
    for _ in 0..ticks {
        g.step(&input, &PATHS);
    }
    g.step(&[Input::default(); SEATS], &PATHS);
}

fn repair(g: &mut Game, site: Site) {
    g.players[0].pos = site.position();
    for &(kind, count) in site.cost() {
        let p = &mut g.players[0];
        p.pack.fill(None);
        for _ in 0..count {
            assert!(p.store(kind));
        }
        assert_eq!(
            g.interaction(0),
            Some(Interaction::Work(Action::Deliver(site, kind)))
        );
        hold(g, 0, 65);
        assert_eq!(g.players[0].count(kind), 0);
    }
    assert!(g.built(site));
}

pub(super) fn until_blizzard(g: &mut Game) {
    let gap = (g.storm_in() * HZ as f32).round() as u64;
    for _ in 1..gap {
        g.clock.advance();
    }
    assert!(!g.storm());
}

fn connect(g: &mut Game) {
    use crate::{field, quest::Command};
    let send = |g: &mut Game, cmd| {
        let mut inputs = [Input::default(); SEATS];
        inputs[0].command = Some(field::Command::Quest(cmd));
        g.step(&inputs, &PATHS);
    };
    g.players[0].pos = Site::Generator.position();
    for step in 0..3 {
        let color = g.quest.terminals.iter().position(|&c| c == step).unwrap() as u8;
        send(g, Command::Connect { color, step });
    }
    g.players[0].pos = Site::Radio.position();
    for from in 0..12 {
        send(g, Command::Tune { up: true, from });
    }
}

pub(super) fn call_for_help(g: &mut Game) {
    repair(g, Site::Generator);
    connect(g);
    assert_eq!(g.interaction(0), Some(Interaction::Work(Action::Transmit)));
    hold(g, 0, 95);
    assert!(g.built(Site::Radio));
}

pub(super) fn dock(g: &mut Game, route: Route) {
    for _ in 0..35 * HZ {
        if g.escape_ready(route) && g.evac.trip(route) == crate::evac::Trip::Docked {
            return;
        }
        g.step(&[default(); SEATS], &PATHS);
    }
    panic!(
        "{route:?} not ready, trip {:?}, signal {}",
        g.evac.trip(route),
        g.signal
    );
}

pub(super) fn depart(g: &mut Game, route: Route) {
    dock(g, route);
    let mut inputs = [Input::default(); SEATS];
    for (p, input) in g.players[..3].iter_mut().zip(&mut inputs) {
        p.pos = if route == Route::Car {
            map().car + Vec2::Y * 3.
        } else {
            route.position()
        };
        input.activate = true;
    }
    g.step(&[default(); SEATS], &PATHS);
    for _ in 0..90 {
        g.step(&inputs, &PATHS);
    }
    assert_eq!(g.phase, Phase::Playing, "boarding is not instant escape");
    assert_eq!(g.evac.passengers(route), 3);
    for _ in 0..11 * HZ {
        if g.phase != Phase::Playing {
            break;
        }
        g.step(&[default(); SEATS], &PATHS);
    }
    assert!(
        g.evac.records[..3]
            .iter()
            .all(|r| r.escaped && r.route == Some(route))
    );
    assert_eq!(g.phase, Phase::Over(End::Escape(route)));
}

#[test]
fn damage_disables_work_until_restart_without_spending_a_second_set_of_parts() {
    let mut g = human_room();
    repair(&mut g, Site::Generator);
    g.cooldown = 0.;
    g.players[3].pos = Site::Generator.position();
    let mut input = [Input::default(); SEATS];
    input[3].sabotage = true;
    for _ in 0..95 {
        g.step(&input, &PATHS);
    }
    assert!(!g.built(Site::Generator));
    assert!(g.remaining(Site::Generator).next().is_none());
    assert_eq!(
        g.interaction(0),
        Some(Interaction::Work(Action::Patch(Site::Generator)))
    );
    let before = g.players[0].pack;
    hold(&mut g, 0, 70);
    assert!(g.built(Site::Generator));
    assert_eq!(g.players[0].pack, before);
    assert_eq!(g.breaches, 1);
}

#[test]
fn tracking_waits_for_available_relays_and_returns_to_the_radio_before_the_car() {
    use crate::quest;
    let mut g = human_room();
    quest::complete(&mut g, Route::Car);
    let goal = |g: &Game| quest::marker(g, 0).map(|(point, _)| point);
    assert_eq!(goal(&g), Some(Site::Generator.position()));
    repair(&mut g, Site::Generator);
    g.power = [CAPACITY, 0, 0];
    g.lock = [0., 5., 0.];
    assert_eq!(goal(&g), Some(map().towers[2]));
    g.lock[2] = 1.;
    assert_eq!(goal(&g), None);
    g.lock[2] = 0.;
    g.power[2] = CAPACITY;
    assert_eq!(goal(&g), Some(Site::Radio.position()));
    g.players[0].pos = Site::Radio.position();
    hold(&mut g, 0, 95);
    assert_eq!(goal(&g), Some(map().car));
    g.fault[Site::Generator as usize] = 5.;
    assert_eq!(goal(&g), Some(Site::Generator.position()));
}

#[test]
fn powered_towers_alone_never_call_for_help() {
    let mut g = human_room();
    g.power = [2, 2, 2];
    g.players[0].pos = Site::Radio.position();
    hold(&mut g, 0, 100);
    assert!(!g.built(Site::Radio) && g.signal == 0.);
    repair(&mut g, Site::Generator);
    connect(&mut g);
    hold(&mut g, 0, 30);
    assert!(g.signal == 0. && !g.built(Site::Radio));
    g.power = [0, 2, 0];
    hold(&mut g, 0, 100);
    assert!(!g.built(Site::Radio));
    g.power = [2; 3];
    hold(&mut g, 0, 100);
    assert!(g.signal > 0. && !g.ready());
    for _ in 0..1500 {
        g.step(&[default(); SEATS], &PATHS);
    }
    assert!(g.ready());
    depart(&mut g, Route::Car);
}

#[test]
fn boat_accepts_partial_work_without_double_spending_or_auto_departure() {
    let mut g = human_room();
    crate::quest::complete(&mut g, Route::Boat);
    let pier = Site::Boat.position();
    for p in &mut g.players {
        p.pos = pier;
        p.pack.fill(None);
    }
    assert_eq!(g.interaction(0), Some(Interaction::Missing(Site::Boat)));
    g.players[0].store(Wood);
    hold(&mut g, 0, 30);
    assert_eq!(g.players[0].count(Wood), 1);
    hold(&mut g, 0, 64);
    assert!(g.remaining(Site::Boat).eq([(Wood, 5), (Cell, 1)]));
    for _ in 0..7 {
        g.players[1].store(Wood);
    }
    hold(&mut g, 1, 64);
    assert_eq!(g.players[1].count(Wood), 2);
    assert!(g.remaining(Site::Boat).eq([(Cell, 1)]));
    let mut input = [Input::default(); SEATS];
    for (p, i) in g.players.iter_mut().zip(&mut input).take(2) {
        p.store(Cell);
        i.activate = true;
    }
    for _ in 0..175 {
        g.step(&input, &PATHS);
    }
    assert_eq!(g.phase, Phase::Playing);
    assert!(g.escape_ready(Route::Boat) && !g.ready());
    assert_eq!(g.players[0].count(Cell) + g.players[1].count(Cell), 1);
    assert_eq!(g.evac.passengers(Route::Boat), 0);
    dock(&mut g, Route::Boat);
    hold(&mut g, 3, 95);
    assert!(!g.aboard(3), "spy cannot pilot the boat");
    depart(&mut g, Route::Boat);
    play_round(&mut g, 1);
    assert!(
        g.remaining(Site::Boat)
            .eq(Site::Boat.cost().iter().copied())
    );
}

#[test]
fn real_bridge_opens_the_only_crossing_and_closes_on_rematch() {
    let mut room = Room::new(human_room());
    let gate = island::bridge_gate();
    let cross = |room: &mut Room| {
        room.players[0].pos = Site::Bridge.position();
        for _ in 0..90 {
            room.drive(Some([Vec2::Y * 3.2, Vec2::ZERO, Vec2::ZERO, Vec2::ZERO]));
        }
        room.players[0].pos
    };
    assert!(cross(&mut room).y < gate.min.y);
    repair(&mut room, Site::Bridge);
    assert!(cross(&mut room).distance(Site::Plane.position()) < Site::REACH);
    play_round(&mut room, 3);
    assert!(cross(&mut room).y < gate.min.y);
}

#[test]
fn blizzard_interrupts_takeoff_not_repairs_and_flight_needs_no_radio() {
    let mut g = human_room();
    g.players[0].pos = Site::Plane.position();
    g.players[0].store(Cell);
    hold(&mut g, 0, 70);
    assert_eq!(g.players[0].count(Cell), 1);
    repair(&mut g, Site::Bridge);
    repair(&mut g, Site::Plane);
    crate::quest::complete(&mut g, Route::Plane);
    assert!(g.escape_ready(Route::Plane));
    dock(&mut g, Route::Plane);
    let mut inputs = [Input::default(); SEATS];
    inputs[0].activate = true;
    for _ in 0..45 {
        g.step(&inputs, &PATHS);
    }
    assert!(g.players[0].progress > 0.);
    until_blizzard(&mut g);
    g.step(&inputs, &PATHS);
    assert!(g.storm() && g.built(Site::Plane) && !g.escape_ready(Route::Plane));
    assert_eq!(g.players[0].progress, 0.);
    hold(&mut g, 0, 90);
    assert_eq!(g.phase, Phase::Playing);
    while g.storm() {
        g.clock.advance();
    }
    depart(&mut g, Route::Plane);
    assert_eq!(g.signal, 0.);
}

#[test]
fn surviving_past_four_minutes_and_multiple_midnights_does_not_end_the_round() {
    let mut g = human_room();
    for p in &mut g.players {
        p.pos = cabin::REST[0];
    }
    for _ in 0..(241 * HZ) {
        g.step(&[default(); SEATS], &PATHS);
    }
    assert_eq!(g.elapsed_seconds(), 241);
    assert_eq!(g.phase, Phase::Playing);
    assert_eq!(g.players[0].heat, 100.);
    for _ in 0..(2 * 1440 * HZ) {
        g.clock.advance();
    }
    g.step(&[default(); SEATS], &PATHS);
    assert!(g.day() >= 3 && g.phase == Phase::Playing);
    play_round(&mut g, 0);
    assert_eq!(g.day(), 1);
    assert_eq!(g.elapsed_seconds(), 0);
}
