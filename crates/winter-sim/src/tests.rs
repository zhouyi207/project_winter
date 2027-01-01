mod expedition;
mod routes;
mod wildlife;

use crate::game::Interaction;
use crate::{
    cabin, combat,
    game::*,
    island::{self, map},
    physics::{self, Drive},
    sim::Input,
    trails::{Goal, Trails},
};
use bevy::{ecs::schedule::SingleThreadedExecutor, prelude::*};
use std::{
    ops::{Deref, DerefMut},
    sync::LazyLock,
    time::Duration,
};

static PATHS: LazyLock<Trails> = LazyLock::new(Trails::default);

// Skip rendering, networking and the variable-rate schedules. Each step uses
// the same fixed post-update, controllers, colliders and solver as the host.
struct Room(App);

impl Room {
    fn new(game: Game) -> Self {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), physics::plugin))
            .insert_resource(game)
            .edit_schedule(FixedPostUpdate, |schedule| {
                schedule.set_executor(SingleThreadedExecutor::new());
            });
        app.finish();
        app.cleanup();
        app.update();
        app.world_mut()
            .resource_mut::<Time>()
            .advance_by(Duration::from_secs_f32(TICK));
        Self(app)
    }

    fn drive(&mut self, desired: Option<[Vec2; SEATS]>) {
        let world = self.0.world_mut();
        world.resource_mut::<Drive>().0 = desired;
        world.run_schedule(FixedPostUpdate);
    }

    fn tick(&mut self, inputs: &[Input; SEATS]) {
        let desired = self.step(inputs, &PATHS);
        self.drive(Some(desired));
    }
}

impl Deref for Room {
    type Target = Game;

    fn deref(&self) -> &Game {
        self.0.world().resource()
    }
}

impl DerefMut for Room {
    fn deref_mut(&mut self) -> &mut Game {
        self.0.world_mut().resource_mut::<Game>().into_inner()
    }
}

fn play_round(game: &mut Game, spy: usize) {
    game.begin(spy, 7397);
    game.start_if_confirmed(&[true; SEATS]);
}

fn human_room() -> Game {
    let mut game = Game::lobby();
    game.humans.fill(true);
    play_round(&mut game, 3);
    game
}

#[test]
fn briefing_freezes_the_round_until_connected_players_confirm() {
    let mut game = Game::lobby();
    game.humans[1] = true;
    game.begin(1, 1);
    let mut confirmed = [true, false, false, false];
    game.start_if_confirmed(&confirmed);
    assert_eq!(game.phase, Phase::Briefing);
    assert!(game.is_spy(1));
    let inputs = [Input {
        axis: [100, 0],
        item: Some(ItemCommand::Drop(EQUIPPED, Supply::Stick)),
        ..default()
    }; SEATS];
    assert_eq!(game.step(&inputs, &PATHS), [Vec2::ZERO; SEATS]);
    assert_eq!(game.clock.ticks, 0);
    assert!(game.ground.is_empty());

    confirmed[1] = true;
    game.start_if_confirmed(&confirmed);
    assert_eq!(game.phase, Phase::Playing);
    assert!(game.step(&inputs, &PATHS)[0].x > 0.);
    assert_eq!(game.clock.ticks, 1);

    game.begin(0, 2);
    game.humans[1] = false;
    game.start_if_confirmed(&[true, false, false, false]);
    assert_eq!(game.phase, Phase::Playing);
    assert!(game.is_spy(0));
}

#[test]
fn trails_reach_all_interaction_zones_without_clipping() {
    let mut room = Room::new(human_room());
    // Run four routes in parallel, then take over every seat inside the cabin
    // and check that they can get back out through the same narrow doorway.
    let goals: Vec<_> = (0..BOX_COUNT)
        .map(Goal::Box)
        .chain((0..map().towers.len()).map(Goal::Tower))
        .chain([Goal::Car])
        .chain([Site::Generator, Site::Radio, Site::Boat, Site::Bridge].map(Goal::Project))
        .chain((0..SEATS).map(Goal::Home))
        .collect();
    for group in goals.chunks(SEATS).chain([&[Goal::Box(0); SEATS][..]]) {
        for _ in 0..1200 {
            let mut commands = [Vec2::ZERO; SEATS];
            for (seat, &goal) in group.iter().enumerate() {
                commands[seat] = PATHS.heading(room.players[seat].pos, goal) * 5.4;
            }
            if commands == [Vec2::ZERO; SEATS] {
                break;
            }
            room.drive(Some(commands));
        }
        for (seat, &goal) in group.iter().enumerate() {
            let pos = room.players[seat].pos;
            let arrived = match goal {
                Goal::Box(b) => room.near_box(seat) == Some(b),
                Goal::Tower(t) => room.near_tower(seat) == Some(t),
                Goal::Home(i) => {
                    crate::cabin::inside(pos) && pos.distance(crate::cabin::REST[i]) < 0.4
                }
                Goal::Car => room.near_car(seat),
                Goal::Project(site) => site.position().distance(pos) <= Site::REACH,
            };
            assert!(arrived, "seat {seat} blocked going to {goal:?} at {pos}");
        }
    }
}

#[test]
fn walk_in_warm_up_and_exit_through_the_same_door() {
    let mut g = Room::new(human_room());
    let mut inputs = [Input::default(); SEATS];
    inputs[0].axis = [0, -1];
    let mut crossed_steps = false;
    for _ in 0..80 {
        g.tick(&inputs);
        let pos = g.players[0].pos;
        crossed_steps |= crate::cabin::on_steps(pos) && crate::cabin::lift(pos) > 0.;
    }
    let p = &mut g.players[0];
    assert!(crossed_steps && crate::cabin::inside(p.pos));
    assert!(p.pos.distance(HEARTH) > 4.);
    p.heat = 25.;
    p.hp = 68.;
    inputs[0].axis = [-1, 0];
    for _ in 0..24 {
        g.tick(&inputs);
    }
    assert_eq!(g.players[0].stance, Stance::Standing);
    assert_eq!(
        g.players[0].heat, 25.,
        "sheltered, but not actively warming"
    );
    assert_eq!(g.interaction(0), Some(Interaction::Warm(cabin::STOVE)));
    inputs[0] = Input {
        interact: true,
        ..default()
    };
    g.tick(&inputs);
    inputs[0] = default();
    for _ in 0..32 {
        g.tick(&inputs);
    }
    let p = g.players[0];
    assert!(p.heat > 25. && p.hp > 68.);
    assert_eq!(p.stance, Stance::Warming);
    assert!(p.forward().dot((cabin::STOVE - p.pos).normalize()) > 0.99);
    inputs[0].axis = [1, 0];
    for _ in 0..24 {
        g.tick(&inputs);
    }
    assert_eq!(g.players[0].stance, Stance::Standing);
    inputs[0].axis = [0, 1];
    for _ in 0..80 {
        g.tick(&inputs);
    }
    assert!(g.players[0].pos.y > 1.);
    assert_eq!(crate::cabin::lift(g.players[0].pos), 0.);
}

#[test]
fn shelters_warm_from_inside_and_only_open_to_the_south() {
    let mut game = human_room();
    for (p, center) in game.players.iter_mut().zip(map().huts) {
        p.pos = center + Vec2::Y * 3.5;
        p.heat = 42.;
        assert_ne!(p.stance, Stance::Warming);
    }
    let mut room = Room::new(game);
    let mut walk = [Input::default(); SEATS];
    for input in &mut walk {
        input.axis = [0, -1];
    }
    for _ in 0..32 {
        room.tick(&walk);
    }
    assert!(room.players.iter().all(|p| p.heat < 42.));
    room.tick(
        &[Input {
            interact: true,
            ..default()
        }; SEATS],
    );
    for _ in 0..30 {
        room.tick(&[Input::default(); SEATS]);
    }
    for (p, center) in room.players.iter().zip(map().huts) {
        assert_eq!(island::hut_at(p.pos), Some(center));
        assert_eq!(p.stance, Stance::Warming);
        assert!(p.heat > 42.);
    }
    for _ in 0..45 {
        room.drive(Some([Vec2::NEG_Y * 5.4; SEATS]));
    }
    for (p, center) in room.players.iter().zip(map().huts) {
        assert_eq!(island::hut_at(p.pos), Some(center));
        assert!(p.pos.y < center.y - 1.);
    }
    for _ in 0..32 {
        room.drive(Some([Vec2::Y * 5.4; SEATS]));
    }
    room.tick(&[Input::default(); SEATS]);
    for (p, center) in room.players.iter().zip(map().huts) {
        assert!(p.pos.y > center.y + 2.);
        assert_ne!(p.stance, Stance::Warming);
    }
}

#[test]
fn sprinting_cannot_cut_through_walls_bunks_or_the_fire() {
    let mut room = Room::new(human_room());
    let approaches = [
        (vec2(-7.7, -7.), Vec2::X),
        (vec2(6., -7.), Vec2::NEG_X),
        (vec2(0., -13.), Vec2::Y),
        (vec2(-4., -1.7), Vec2::NEG_Y),
    ];
    for (p, (pos, _)) in room.players.iter_mut().zip(approaches) {
        p.pos = pos;
    }
    for _ in 0..100 {
        room.drive(Some(approaches.map(|(_, dir)| dir * 5.4)));
        assert!(room.players.iter().all(|p| !crate::cabin::inside(p.pos)));
    }
    room.players[0].pos = BASE;
    room.players[1].pos = HEARTH;
    room.players[2].pos = FIRE + Vec2::Y * 1.8;
    for _ in 0..90 {
        let fire = (FIRE - room.players[1].pos).normalize();
        let direct = (FIRE - room.players[2].pos).normalize();
        room.drive(Some([Vec2::X * 5.4, fire * 5.4, direct * 5.4, Vec2::ZERO]));
        assert!(room.players[1].pos.distance(FIRE) > 0.8);
        assert!(room.players[2].pos.distance(FIRE) > 0.8);
    }
    let player = room.players[0].pos;
    assert!(player.x < BASE.x + 2.7 && player.x > BASE.x + 2.);
    assert!(room.players[2].pos.distance(FIRE) < 0.95);
}

#[test]
fn sprinting_at_the_cliff_cannot_leave_the_island() {
    let mut room = Room::new(human_room());
    let shore = &map().shore;
    // Aim at joins in the cliff wall, including the closing seam. Pick a
    // clear approach in each quadrant so a boulder cannot mask a missing wall.
    let targets: [Vec2; SEATS] = std::array::from_fn(|i| {
        let span = shore.len() / SEATS;
        shore[i * span..(i + 1) * span]
            .iter()
            .copied()
            .find(|&p| {
                let start = p - p.normalize() * 2.;
                map().rocks.iter().all(|&r| r.distance(start) > 2.)
                    && map().trees.iter().all(|&t| t.distance(start) > 1.)
            })
            .unwrap()
    });
    for (player, target) in room.players.iter_mut().zip(targets) {
        player.pos = target - target.normalize() * 2.;
    }
    for _ in 0..40 {
        let drive = std::array::from_fn(|i| (targets[i] - room.players[i].pos).normalize() * 5.4);
        room.drive(Some(drive));
        for p in &room.players {
            assert!(island::walkable(p.pos), "crossed cliff at {}", p.pos);
        }
    }
    for (player, target) in room.players.iter().zip(targets) {
        assert!(player.pos.distance(target) < 1.5);
    }
}

#[test]
fn snapshots_and_new_rounds_override_previous_momentum() {
    let mut room = Room::new(human_room());
    let mut inputs = [Input::default(); SEATS];
    inputs[0].axis = [0, 1];
    for _ in 0..8 {
        room.tick(&inputs);
    }
    assert!(room.players[0].speed > 3.);
    room.players[0].pos = map().towers[0] + Vec2::X * 2.;
    let snapshot = room.players[0];
    room.drive(None);
    assert_eq!(room.players[0].pos, snapshot.pos);
    assert_eq!(room.players[0].speed, snapshot.speed);
    room.drive(Some([Vec2::ZERO; SEATS]));
    assert_eq!(room.players[0].pos, snapshot.pos);
    assert_eq!(room.players[0].speed, 0.);
    play_round(&mut room, 1);
    room.tick(&[Input::default(); SEATS]);
    assert_eq!(room.players[0].pos, Game::lobby().players[0].pos);
}

#[test]
fn buffered_sit_toggles_once_and_movement_interrupts_rest() {
    let mut g = Room::new(human_room());
    let mut inputs = [Input::default(); SEATS];
    g.tick(&inputs);
    let p = g.players[0];
    assert_eq!(p.stance, Stance::Standing);

    let mut pending = Input::default();
    pending.merge(Input {
        sit: true,
        ..default()
    });
    pending.merge(Input::default());
    for _ in 0..180 {
        inputs[0] = pending.take();
        g.tick(&inputs);
        assert_eq!(g.players[0].stance, Stance::Sitting);
    }
    inputs[0].sit = true;
    g.tick(&inputs);
    assert_eq!(g.players[0].stance, Stance::Standing);
    g.tick(&inputs);
    inputs[0].sit = false;
    inputs[0].axis = [0, 1];
    g.tick(&inputs);
    assert_eq!(g.players[0].stance, Stance::Standing);
    assert!(g.players[0].pos.y > p.pos.y);
}

#[test]
fn dropping_stacked_material_preserves_the_entire_stack_and_hand() {
    let mut g = human_room();
    let mut inputs = [Input::default(); SEATS];
    let hand = g.players[0].equipped();
    let before = g.players[0].count(Supply::Wood);
    inputs[0].item = Some(ItemCommand::Use(3, Supply::Wood));
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].count(Supply::Wood), before);
    inputs[0].item = Some(ItemCommand::Drop(3, Supply::Wood));
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground[0].count, before);
    assert_eq!(g.players[0].count(Supply::Wood), 0);
    assert_eq!(g.players[0].equipped(), hand);
    inputs[0] = Input {
        interact: true,
        ..default()
    };
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].count(Supply::Wood), before);
    assert!(g.ground.is_empty());
}

#[test]
fn fire_requires_facing_and_a_fresh_press_then_toggles_off() {
    let mut g = human_room();
    g.players[0].pos = FIRE + Vec2::Y * 1.2;
    g.players[0].heat = 30.;
    g.players[0].yaw = 0.;
    let mut input = [Input::default(); SEATS];
    input[0].interact = true;
    input[0].activate = true;
    assert_eq!(g.interaction(0), None);
    g.step(&input, &PATHS);
    g.players[0].face(FIRE);
    input[0].interact = false;
    g.step(&input, &PATHS);
    assert!(g.players[0].heat < 30.);
    assert_eq!(g.interaction(0), Some(Interaction::Warm(FIRE)));
    let mut press = Input::default();
    press.merge(Input {
        interact: true,
        ..default()
    });
    press.merge(default());
    for _ in 0..15 {
        input[0] = press.take();
        g.step(&input, &PATHS);
    }
    assert!(g.players[0].heat > 30.);
    assert_eq!(g.interaction(0), Some(Interaction::Stop));
    input[0].interact = true;
    g.step(&input, &PATHS);
    assert_eq!(g.players[0].stance, Stance::Standing);
    g.players[0].pos = FIRE + Vec2::Y * 3.;
    assert_eq!(g.interaction(0), None);
}

#[test]
fn one_sleeper_owns_the_bunk_and_wakes_on_interact_or_movement() {
    let mut g = human_room();
    for p in &mut g.players[..2] {
        p.pos = cabin::BED - Vec2::X * 1.55;
        p.hp = 50.;
        p.stamina = 10.;
        p.yaw = -std::f32::consts::FRAC_PI_2;
    }
    assert_eq!(g.interaction(0), None);
    for p in &mut g.players[..2] {
        p.face(cabin::BED);
    }
    assert_eq!(g.interaction(0), Some(Interaction::Sleep));
    let mut inputs = [Input::default(); SEATS];
    inputs[0].interact = true;
    inputs[1].interact = true;
    g.step(&inputs, &PATHS);
    for _ in 0..30 {
        g.step(&[default(); SEATS], &PATHS);
    }
    assert_eq!(g.players[0].stance, Stance::Sleeping);
    assert_eq!(g.players[1].stance, Stance::Standing);
    assert!(g.players[0].hp > 50. && g.players[0].stamina > g.players[1].stamina);
    assert_eq!(g.interaction(1), Some(Interaction::Occupied));
    inputs[1] = default();
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].stance, Stance::Standing);
    inputs[0] = default();
    inputs[1].interact = true;
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[1].stance, Stance::Sleeping);
    inputs[1] = Input {
        axis: [-1, 0],
        ..default()
    };
    assert!(g.step(&inputs, &PATHS)[1].x < 0.);
    assert_eq!(g.players[1].stance, Stance::Standing);
}

fn swing(g: &mut Game) {
    let mut pending = Input::default();
    pending.merge(Input {
        attack: true,
        ..default()
    });
    pending.merge(default());
    let mut inputs = [Input::default(); SEATS];
    for _ in 0..=combat::SWING_TICKS {
        inputs[0] = pending.take();
        g.step(&inputs, &PATHS);
    }
}

#[test]
fn a_swing_hits_once_only_at_contact_and_never_through_a_wall() {
    let mut g = human_room();
    g.players[0].pos = vec2(1., 8.);
    g.players[0].yaw = 0.;
    g.players[1].pos = vec2(1., 9.);
    g.players[2].pos = vec2(1., 9.4);
    g.players[3].pos = vec2(1., 7.);
    let mut inputs = [Input::default(); SEATS];
    inputs[0].attack = true;
    for _ in 1..combat::IMPACT {
        g.step(&inputs, &PATHS);
    }
    assert_eq!(g.players[0].stance, Stance::Attacking);
    assert_eq!(g.players[1].hp, 100.);
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].hit, Some(Target::Player(1)));
    for _ in combat::IMPACT..combat::SWING_TICKS {
        g.step(&inputs, &PATHS);
    }
    assert_eq!(
        g.players[1].hp,
        100. - f32::from(g.damage(g.players[0].equipped()))
    );
    assert_eq!(g.players[2].hp, 100.);
    assert_eq!(g.players[3].hp, 100.);
    g.step(&[default(); SEATS], &PATHS);
    g.players[0].pos = map().huts[0] - Vec2::Y * 2.3;
    g.players[1].pos = map().huts[0] - Vec2::Y;
    assert_eq!(g.attack_target(0), None);
    g.players[0].pos = vec2(0., 8.);
    g.players[1].pos = vec2(0., 9.);
    g.step(&inputs, &PATHS);
    g.players[1].pos.y += 4.;
    let before = g.players[1].hp;
    for _ in 0..combat::SWING_TICKS {
        g.step(&[default(); SEATS], &PATHS);
    }
    assert_eq!(g.players[1].hp, before);
    g.players[1].pos.y -= 4.;
    g.players[1].hp = 1.;
    swing(&mut g);
    assert_eq!(g.players[1].hp, 0.);
    assert_eq!(g.attack_target(0), None);
}

#[test]
fn hand_damage_comes_from_ron_and_matches_what_the_victim_loses() {
    let mut g = human_room();
    g.weapons = ron::from_str("(axe:37,stick:11,shovel:19,fists:3,knife:23,pickaxe:15)").unwrap();
    g.players[0].pos = vec2(0., 8.);
    g.players[0].yaw = 0.;
    g.players[1].pos = vec2(0., 9.);
    for (weapon, damage) in [
        (None, 3.),
        (Some(Supply::Axe), 37.),
        (Some(Supply::Stick), 11.),
        (Some(Supply::Shovel), 19.),
        (Some(Supply::Knife), 23.),
        (Some(Supply::Pickaxe), 15.),
    ] {
        g.players[0].pack[EQUIPPED as usize] = weapon.map(Stack::one);
        g.players[1].hp = 100.;
        swing(&mut g);
        assert_eq!(g.players[1].hp, 100. - damage);
    }
}

#[test]
fn harvesting_spends_durability_once_and_drops_the_matching_material_until_rematch() {
    for (target, pos, distance, material) in [
        (Target::Tree(0), map().trees[0], 1., Supply::Wood),
        (Target::Rock(0), map().rocks[0], 1.8, Supply::Stone),
    ] {
        let mut g = human_room();
        g.players[0].pos = pos + Vec2::Y * distance;
        g.players[0].yaw = 0.;
        swing(&mut g);
        assert!(g.ground.is_empty());
        assert!(
            g.workshop.strikes[0].is_none(),
            "a miss cannot shake the target"
        );
        g.players[0].face(pos);
        assert_eq!(g.attack_target(0), Some(target));
        let original = g.health(target);
        let damage = g.damage(g.players[0].equipped());
        for n in 1..=original.div_ceil(damage) {
            swing(&mut g);
            assert_eq!(g.health(target), original.saturating_sub(n * damage));
        }
        swing(&mut g);
        assert_eq!(g.ground.len(), 1);
        assert_eq!(g.ground[0].kind, material);
        let count = g.players[0].count(material);
        let mut inputs = [Input::default(); SEATS];
        inputs[0].interact = true;
        g.step(&inputs, &PATHS);
        assert!(g.ground.is_empty());
        assert_eq!(g.players[0].count(material), count + 2);
        assert!(g.workshop.transfers[0].is_some_and(|t| t.kind == material && t.pickup));
        play_round(&mut g, 3);
        assert!(g.workshop.transfers[0].is_none() && g.workshop.strikes[0].is_none());
        assert_eq!(g.health(target), original);
    }
}

#[test]
fn holding_a_matching_tool_turns_and_harvests_but_does_not_auto_pick_up() {
    use crate::workshop::Task;
    for (task, target, tool, product, distance) in [
        (
            Task::Chop(0),
            Target::Tree(0),
            Supply::Axe,
            Supply::Wood,
            1.,
        ),
        (
            Task::Mine(0),
            Target::Rock(0),
            Supply::Pickaxe,
            Supply::Stone,
            1.8,
        ),
    ] {
        let mut g = human_room();
        let pos = task.position(&g);
        let p = &mut g.players[0];
        p.pos = pos + Vec2::Y * distance;
        p.yaw = 0.;
        p.pack.fill(None);
        p.pack[EQUIPPED as usize] = Some(Stack::one(tool));
        let before = g.arsenal.kits[0].durability(tool);
        let hp = g.health(target);
        let hits = hp.div_ceil(g.damage(Some(tool)));
        let mut input = [Input::default(); SEATS];
        input[0].activate = true;
        for _ in 0..10 {
            g.step(&input, &PATHS);
        }
        assert_eq!(g.players[0].action, Some(Action::Workshop(task)));
        assert!(g.players[0].forward().dot(Vec2::NEG_Y) > 0.99);
        g.step(&[default(); SEATS], &PATHS);
        assert_eq!(g.health(target), hp);
        assert_eq!(g.arsenal.kits[0].durability(tool), before);
        assert_eq!(g.players[0].progress, 0.);
        assert!(g.workshop.strikes[0].is_none(), "no contact on release");
        for _ in 0..90 {
            g.step(&input, &PATHS);
        }
        assert_eq!(g.health(target), 0);
        assert_eq!(g.arsenal.kits[0].durability(tool), before - hits as u8);
        assert_eq!(g.ground.len(), 1);
        assert_eq!(g.ground[0].kind, product);
        assert_eq!(g.players[0].count(product), 0);
        let landing = g.ground[0].pos;
        let hand = g.players[0].pos;
        assert!(landing.distance(hand) <= 1.65);
        assert!(
            (landing - hand).abs().min_element() > 0.75,
            "the player's silhouette covers the pile after a camera turn"
        );
        assert!(landing.distance(pos) > task.radius() + 0.2);
        assert!(
            (landing - pos).dot(hand - pos) > 0.,
            "loot behind the obstacle"
        );
        assert!(island::walkable(landing) && crate::obstacles::reachable(hand, landing));
        g.step(&[default(); SEATS], &PATHS);
        input[0].interact = true;
        g.step(&input, &PATHS);
        assert_eq!(g.players[0].count(product), 2);
        assert!(g.ground.is_empty());
    }
}

#[test]
fn a_finished_tree_cannot_retarget_a_held_tool_or_pay_twice() {
    let mut g = human_room();
    let tree = map().trees[0];
    let mut input = [Input::default(); SEATS];
    for (i, side) in [(0, 1.), (1, -1.)] {
        g.players[i].pos = tree + Vec2::Y * side;
        g.players[i].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Axe));
        input[i].activate = true;
    }
    let second = Target::Tree(1);
    let hp = g.health(second);
    for _ in 0..70 {
        g.step(&input, &PATHS);
    }
    assert_eq!(g.health(Target::Tree(0)), 0);
    assert_eq!(g.health(second), hp);
    assert_eq!(g.ground.len(), 1);
    assert_eq!(g.ground[0].count, 2);
}

#[test]
fn a_full_pack_explains_unclaimed_drops_without_hiding_stackable_loot() {
    use std::sync::Arc;
    let mut g = human_room();
    let pos = vec2(0., 8.);
    let p = &mut g.players[0];
    p.pos = pos;
    p.pack[4] = Some(Stack::one(Supply::Cell));
    assert_eq!(p.space(), 0);
    let ground = Arc::make_mut(&mut g.ground);
    ground.push(GroundItem {
        pos,
        kind: Supply::Meat,
        count: 1,
    });
    ground.push(GroundItem {
        pos: pos + Vec2::X,
        kind: Supply::Wood,
        count: 2,
    });
    assert_eq!(g.interaction(0), Some(Interaction::Pickup(1)));
    g.pickup(0, 1);
    assert!(matches!(g.interaction(0), Some(Interaction::Notice(why)) if why.contains("背包已满")));
    assert_eq!(g.ground[0].kind, Supply::Meat);
    g.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Shovel));
    assert_eq!(
        g.interaction(0),
        Some(Interaction::Work(Action::BreakIce(0)))
    );
}

#[test]
fn releasing_interaction_cancels_and_a_contested_crate_only_pays_once() {
    let mut g = human_room();
    let mut input = [Input::default(); SEATS];
    for (id, action) in input.iter_mut().enumerate().take(2) {
        g.players[id].pos = map().boxes[0] + Vec2::X;
        action.activate = true;
    }
    for _ in 0..20 {
        g.step(&input, &PATHS);
    }
    g.step(&[Input::default(); SEATS], &PATHS);
    for _ in 0..20 {
        g.step(&input, &PATHS);
    }
    assert!(g.contents(0, None).is_none());
    for _ in 0..30 {
        g.step(&input, &PATHS);
    }
    for (i, controls) in input.iter_mut().enumerate().take(2) {
        assert!(!g.players[i].has(Supply::Cell));
        let contents = g.contents(i, None).unwrap();
        let battery = contents.items[0].unwrap();
        assert_eq!(battery.stack, Stack::one(Supply::Cell));
        *controls = Input {
            command: battery.take,
            ..default()
        };
    }
    g.step(&input, &PATHS);
    assert!(g.players[0].has(Supply::Cell));
    assert!(!g.players[1].has(Supply::Cell));
    let meal = g.contents(1, None).unwrap().items[0].unwrap();
    assert_eq!(meal.stack, Stack::one(Supply::Meal));
    input[1].command = meal.take;
    g.step(&input, &PATHS);
    assert_eq!(g.players[1].count(Supply::Meal), 2);
    assert!(g.loot[0].refill(&g) > 0.);
    assert!(g.contents(0, None).unwrap().items[0].is_none());
    g.players[0].pos = map().towers[0] + Vec2::Y * 2.;
    assert!(g.contents(0, None).is_none());
    input[0] = Input {
        activate: true,
        ..default()
    };
    for _ in 0..50 {
        g.step(&input, &PATHS);
    }
    assert_eq!(g.power, [1, 0, 0]);
    assert!(!g.players[0].has(Supply::Cell));
}

#[test]
fn one_free_slot_takes_a_battery_and_full_packs_leave_supplies() {
    let mut g = human_room();
    let mut inputs = [Input::default(); SEATS];
    inputs[0].activate = true;
    let hand = g.players[0].equipped();
    g.players[0].pos = map().boxes[0] + Vec2::X;
    for _ in 0..30 {
        g.step(&inputs, &PATHS);
    }
    g.step(&[Input::default(); SEATS], &PATHS);
    for _ in 0..15 {
        g.step(&inputs, &PATHS);
    }
    assert_eq!(g.players[0].space(), 0);
    assert_eq!(g.players[0].count(Supply::Cell), 1);
    assert_eq!(g.players[0].equipped(), hand);
    let meal = g.contents(0, None).unwrap().items[0].unwrap();
    assert_eq!(meal.stack, Stack::one(Supply::Meal));
    assert!(meal.take.is_none());
    inputs[0] = Input {
        item: g.players[0].ration(),
        ..default()
    };
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].space(), 1);
    assert_eq!(g.players[0].equipped(), hand);
    let claim = g.contents(0, None).unwrap().items[0].unwrap().take.unwrap();
    g.players[0].pos = HEARTH;
    g.issue(0, claim);
    assert!(!g.players[0].has(Supply::Meal));
    g.clock.ticks += 28 * crate::clock::HZ;
    g.step(&[Input::default(); SEATS], &PATHS);
    g.players[0].pos = map().boxes[0] + Vec2::X;
    assert!(g.contents(0, None).is_none());
    assert_eq!(g.interaction(0), Some(Interaction::Work(Action::Loot(0))));
    inputs[0] = Input {
        activate: true,
        ..default()
    };
    for _ in 0..30 {
        g.step(&inputs, &PATHS);
    }
    g.issue(0, claim);
    assert!(!g.players[0].has(Supply::Meal));
    let fresh = g.contents(0, None).unwrap().items[1].unwrap();
    g.issue(0, fresh.take.unwrap());
    assert!(g.players[0].has(Supply::Meal));
    assert_eq!(
        g.contents(0, None).unwrap().items[0].unwrap().stack.kind,
        Supply::Cell
    );
}

#[test]
fn use_is_slot_specific_and_materials_cannot_be_equipped_or_consumed() {
    let mut g = human_room();
    let p = &mut g.players[0];
    p.pack = [
        Some(Stack::one(Supply::Meal)),
        Some(Stack::one(Supply::Meal)),
        Some(Stack::one(Supply::Axe)),
        Some(Stack::one(Supply::Stone)),
        Some(Stack::one(Supply::Cell)),
        Some(Stack::one(Supply::Stick)),
    ];
    p.pos = map().towers[0] + Vec2::Y * 2.;
    p.food = 10.;
    let before = p.pack;
    let mut inputs = [Input::default(); SEATS];
    for cmd in [
        ItemCommand::Use(3, Supply::Stone),
        ItemCommand::Use(4, Supply::Cell),
        ItemCommand::Drop(2, Supply::Shovel),
        ItemCommand::Use(u8::MAX, Supply::Axe),
        ItemCommand::Use(EQUIPPED, Supply::Stick),
    ] {
        inputs[0].item = Some(cmd);
        g.step(&inputs, &PATHS);
        assert_eq!(g.players[0].pack, before);
        assert!(g.ground.is_empty() && g.players[0].action.is_none());
    }
    inputs[0].item = Some(ItemCommand::Use(2, Supply::Axe));
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].equipped(), Some(Supply::Axe));
    assert_eq!(g.players[0].slot(2), Some(Supply::Stick));
    inputs[0].item = Some(ItemCommand::Use(1, Supply::Meal));
    g.step(&inputs, &PATHS);
    assert!(g.players[0].food > 59.);
    assert_eq!(g.players[0].slot(0), Some(Supply::Meal));
    assert_eq!(g.players[0].slot(1), None);
    assert_eq!(g.players[0].equipped(), Some(Supply::Axe));
    inputs[0].item = Some(ItemCommand::Use(EQUIPPED, Supply::Axe));
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].slot(1), Some(Supply::Axe));
    assert_eq!(g.players[0].equipped(), None);
    inputs[0].item = Some(ItemCommand::Use(1, Supply::Axe));
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].equipped(), Some(Supply::Axe));
}

#[test]
fn dropping_during_installation_transfers_the_cell_once_and_cancels_work() {
    let mut g = human_room();
    let mut inputs = [Input::default(); SEATS];
    g.players[0].pos = map().towers[0] + Vec2::Y * 2.;
    g.players[0].store(Supply::Cell);
    inputs[0].activate = true;
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].action, Some(Action::Install(0)));
    let mut pending = Input::default();
    pending.merge(Input {
        item: Some(ItemCommand::Drop(4, Supply::Cell)),
        ..default()
    });
    pending.merge(default());
    for _ in 0..50 {
        inputs[0] = pending.take();
        g.step(&inputs, &PATHS);
    }
    assert_eq!(g.power[0], 0);
    assert_eq!(g.players[0].equipped(), Some(Supply::Stick));
    assert!(!g.players[0].has(Supply::Cell));
    assert_eq!(g.ground.len(), 1);
    let drop = g.ground[0];
    assert_eq!(drop.kind, Supply::Cell);
    assert!(drop.pos.distance(map().towers[0]) > 1.42);
    for i in [1, 2] {
        g.players[i].pos = drop.pos;
        inputs[i].interact = true;
        inputs[i].activate = true;
    }
    g.step(&inputs, &PATHS);
    assert!(g.ground.is_empty());
    assert_eq!(g.players[1].equipped(), Some(Supply::Stick));
    assert!(g.players[1].has(Supply::Cell));
    assert!(!g.players[2].has(Supply::Cell));
    for input in &mut inputs {
        input.interact = false;
    }
    for _ in 0..60 {
        g.step(&inputs, &PATHS);
    }
    // The same interaction must not immediately install what we picked up.
    assert_eq!(g.power[0], 0);
    assert!(g.players[1].has(Supply::Cell));
}

#[test]
fn ground_pickup_respects_range_room_capacity_and_round_boundaries() {
    let mut g = human_room();
    let mut inputs = [Input::default(); SEATS];
    let inside = map().huts[0] + Vec2::X * 1.9;
    g.players[0].pos = inside;
    g.players[0].yaw = std::f32::consts::PI;
    inputs[0].item = Some(ItemCommand::Drop(EQUIPPED, Supply::Stick));
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].equipped(), None);
    let item = g.ground[0];
    assert_eq!(island::hut_index(item.pos), Some(0));

    inputs[0] = default();
    inputs[1].interact = true;
    g.players[1].pos = vec2(map().huts[0].x + 2.9, item.pos.y);
    assert!(island::hut_index(g.players[1].pos).is_none());
    assert!(g.players[1].pos.distance(item.pos) < 1.65);
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground.as_slice(), &[item], "through a hut wall");
    g.players[1].pos = item.pos - Vec2::X * 3.;
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground.as_slice(), &[item], "out of reach");
    g.players[1].pos = item.pos;
    g.players[1].hp = 0.;
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground.as_slice(), &[item], "downed");
    g.players[1].hp = 100.;
    g.players[1].pack[..EQUIPPED as usize].fill(Some(Stack::one(Supply::Cell)));
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground.as_slice(), &[item], "full inventory");
    assert!(!g.players[1].has(Supply::Meal));

    inputs[0].interact = true;
    g.step(&inputs, &PATHS);
    assert_eq!(g.players[0].equipped(), None);
    assert_eq!(g.players[0].slot(4), Some(Supply::Stick));
    assert!(g.ground.is_empty());
    inputs[0].item = Some(ItemCommand::Drop(4, Supply::Stick));
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground.len(), 1);
    play_round(&mut g, 1);
    assert!(g.ground.is_empty());
    assert_eq!(g.players[0].count(Supply::Stick), 1);
}

#[test]
fn one_short_press_picks_the_nearest_of_several_distinct_drops() {
    let mut g = human_room();
    g.players[0].store(Supply::Cell);
    let mut inputs = [Input::default(); SEATS];
    inputs[0].item = Some(ItemCommand::Drop(2, Supply::Meal));
    g.step(&inputs, &PATHS);
    inputs[0].item = Some(ItemCommand::Drop(4, Supply::Cell));
    g.step(&inputs, &PATHS);
    assert_eq!(g.ground.len(), 2);
    assert!(g.ground[0].pos.distance(g.ground[1].pos) > 0.7);
    assert_eq!(g.players[0].space(), 2);
    g.players[1].pos = g.ground[1].pos;
    inputs[0] = default();
    let mut pending = Input::default();
    pending.merge(Input {
        interact: true,
        activate: true,
        ..default()
    });
    pending.merge(default());
    for _ in 0..3 {
        inputs[1] = pending.take();
        g.step(&inputs, &PATHS);
    }
    assert_eq!(g.ground.len(), 1);
    assert_eq!(g.ground[0].kind, Supply::Meal);
    assert!(g.players[1].has(Supply::Cell));
    assert_eq!(g.players[1].space(), 0);
}

#[test]
fn near_materials_form_one_pickup_but_tools_keep_their_own_space() {
    use Supply::*;
    let mut g = human_room();
    let pos = vec2(0., 8.);
    for seat in 0..2 {
        g.players[seat].pos = pos;
        g.players[seat].face(pos + Vec2::Y);
        g.players[seat].pack[0] = Some(Stack {
            kind: Stone,
            count: 2 + seat as u16,
        });
        g.players[seat].pack[1] = Some(Stack::one(Axe));
        g.handle_item(seat, ItemCommand::Drop(0, Stone));
        g.handle_item(seat, ItemCommand::Drop(1, Axe));
    }
    assert_eq!(g.ground.len(), 3);
    assert_eq!(g.ground[0].count, 5);
    for (i, a) in g.ground.iter().enumerate() {
        assert!(a.pos.distance(pos) <= 1.65);
        for b in &g.ground[..i] {
            assert!(a.pos.distance(b.pos) > 0.9);
        }
    }
    g.players[1].pos = g.ground[0].pos;
    let mut input = [Input::default(); SEATS];
    input[1].interact = true;
    g.step(&input, &PATHS);
    assert_eq!(g.players[1].count(Stone), 5);
    assert!(g.ground.iter().all(|p| p.kind == Axe && p.count == 1));
}

#[test]
fn a_felling_blow_joins_nearby_wood_and_two_hands_cannot_take_it_twice() {
    use Supply::Wood;
    let mut g = human_room();
    let tree = map().trees[0];
    let hand = tree + Vec2::Y;
    g.players[0].pos = hand;
    g.players[0].face(hand + Vec2::X);
    g.handle_item(0, ItemCommand::Drop(3, Wood));
    let pile = g.ground[0].pos;
    g.handle_item(0, ItemCommand::Use(0, Supply::Axe));
    g.players[0].face(tree);
    let hits = g
        .health(Target::Tree(0))
        .div_ceil(g.damage(Some(Supply::Axe)));
    for _ in 0..hits {
        swing(&mut g);
    }
    assert_eq!(
        &**g.ground,
        &[GroundItem {
            pos: pile,
            kind: Wood,
            count: 4
        }]
    );
    let hit = g.workshop.strikes[0].unwrap();
    assert_eq!(hit.landing, Some(pile));
    assert_eq!(hit.from, hand);
    g.players[1].pos = hand;
    g.players[1].pack[3] = None;
    let mut input = [Input::default(); SEATS];
    input[0].interact = true;
    input[1].interact = true;
    g.step(&input, &PATHS);
    assert!(g.ground.is_empty());
    assert_eq!(g.players[0].count(Wood) + g.players[1].count(Wood), 4);
    assert!(g.workshop.transfers[0].is_some_and(|t| t.pickup && t.ground == pile));
    assert!(g.workshop.transfers[1].is_none());
    let mut close = g.clone();
    crate::scout::redact(&mut close, 1);
    assert!(close.workshop.strikes[0].is_some() && close.workshop.transfers[0].is_some());
    g.players[2].pos = cabin::BED;
    crate::scout::redact(&mut g, 2);
    assert!(g.workshop.strikes[0].is_none() && g.workshop.transfers[0].is_none());
}

#[test]
fn tossing_supplies_on_open_snow_keeps_them_visible_from_each_camera_heading() {
    for direction in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
        let mut g = human_room();
        let from = vec2(0., 8.);
        g.players[0].pos = from;
        g.players[0].face(from + direction);
        g.handle_item(0, ItemCommand::Drop(3, Supply::Wood));
        let offset = g.ground[0].pos - from;
        assert!(offset.dot(direction) > 0.);
        assert!(offset.abs().min_element() > 0.75);
        assert_eq!(g.interaction(0), Some(Interaction::Pickup(0)));
    }
}

#[test]
fn crowded_loot_finds_a_reachable_gap_but_a_manual_drop_can_be_refused() {
    let mut g = human_room();
    let center = vec2(0., 8.);
    g.players[0].pos = center;
    g.ground = (0..6)
        .map(|n| GroundItem {
            pos: center + Vec2::from_angle(n as f32 * std::f32::consts::FRAC_PI_3) * 1.2,
            kind: Supply::Spear,
            count: 1,
        })
        .collect::<Vec<_>>()
        .into();
    let held = g.players[0].pack;
    assert!(!g.can_drop(0, 1));
    g.handle_item(0, ItemCommand::Drop(1, Supply::Shovel));
    assert_eq!(g.players[0].pack, held);
    assert!(g.workshop.transfers[0].is_none());
    g.spill(center, Vec2::X, Stack::one(Supply::Spear));
    let last = g.ground.last().unwrap();
    assert!((0.62..=1.65).contains(&last.pos.distance(center)));
    assert!(
        g.ground[..6]
            .iter()
            .all(|d| d.pos.distance(last.pos) > 0.72)
    );
    assert_eq!(g.ground.len(), 7);
    assert!(crate::obstacles::reachable(center, last.pos));
}

#[test]
fn stacks_do_not_merge_through_a_wall_or_steal_a_far_pile() {
    use Supply::Wood;
    for (from, other) in [
        (
            map().huts[0] + Vec2::X * 1.9,
            map().huts[0] + Vec2::X * 2.91,
        ),
        (vec2(0., 8.), vec2(2.01, 8.)),
    ] {
        let mut g = human_room();
        g.players[0].pos = from;
        g.players[0].face(other);
        g.ground = vec![GroundItem {
            kind: Wood,
            count: 9,
            pos: other,
        }]
        .into();
        g.handle_item(0, ItemCommand::Drop(3, Wood));
        assert_eq!(g.ground.len(), 2);
        assert_eq!(g.ground[0].count, 9);
        assert_eq!(g.ground[1].count, 2);
        assert!(crate::obstacles::reachable(from, g.ground[1].pos));
        assert_eq!(g.interaction(0), Some(Interaction::Pickup(1)));
    }
}

#[test]
fn full_ground_allows_a_merge_but_never_destroys_an_overflowing_stack() {
    let mut g = human_room();
    g.players[0].pos = vec2(0., 8.);
    g.players[0].face(vec2(0., 9.));
    let mut items = vec![
        GroundItem {
            kind: Supply::Meal,
            count: 1,
            pos: BASE
        };
        LOOSE_SUPPLIES
    ];
    items[0] = GroundItem {
        kind: Supply::Wood,
        count: u16::MAX - 2,
        pos: vec2(0., 9.),
    };
    g.ground = items.into();
    let saved = g.ground.clone();
    let drop = ItemCommand::Drop(3, Supply::Wood);
    g.players[0].face(vec2(0., 7.));
    assert!(
        g.can_drop(0, 3),
        "turning away does not split a reachable stack"
    );
    g.handle_item(0, drop);
    assert_eq!(g.ground[0].count, u16::MAX);
    assert_eq!(saved[0].count, u16::MAX - 2);
    assert_eq!(g.players[0].count(Supply::Wood), 0);
    g.players[0].pack[3] = Some(Stack::one(Supply::Wood));
    assert!(!g.can_drop(0, 3));
    g.handle_item(0, drop);
    assert_eq!(g.players[0].count(Supply::Wood), 1);
    assert_eq!(g.ground.len(), LOOSE_SUPPLIES);
    assert_eq!(g.ground[0].count, u16::MAX);
}

#[test]
fn repeated_projectile_recovery_and_hunting_share_loot_space_without_overlap() {
    use Supply::*;
    let mut g = human_room();
    let pos = vec2(0., 8.);
    for kind in [Arrow, Arrow, Spear, Meat, Meat] {
        g.spill(pos, Vec2::X, Stack::one(kind));
    }
    assert_eq!(g.ground.len(), 3);
    assert_eq!((g.ground[0].kind, g.ground[0].count), (Arrow, 2));
    assert_eq!((g.ground[1].kind, g.ground[1].count), (Spear, 1));
    assert_eq!((g.ground[2].kind, g.ground[2].count), (Meat, 2));
    for (i, a) in g.ground.iter().enumerate() {
        for b in &g.ground[..i] {
            assert!(a.pos.distance(b.pos) > 0.8);
        }
    }
}

#[test]
fn sprint_exhaustion_requires_recovery_before_running_again() {
    let mut room = Room::new(human_room());
    room.players[0].stamina = 1.;
    let mut inputs = [Input::default(); SEATS];
    inputs[0].axis = [0, 100];
    inputs[0].sprint = true;
    for _ in 0..30 {
        room.tick(&inputs);
        if room.players[0].exhausted {
            break;
        }
    }
    for _ in 0..5 {
        room.tick(&inputs);
    }
    let tired = room.players[0];
    assert!(tired.exhausted && tired.speed > 2. && tired.speed < 3.5);
    inputs[0] = Input {
        sit: true,
        ..default()
    };
    room.tick(&inputs);
    for _ in 0..60 {
        room.tick(&[Input::default(); SEATS]);
    }
    assert!(room.players[0].stamina >= 25. && !room.players[0].exhausted);
    inputs[0] = Input {
        axis: [0, -100],
        sprint: true,
        ..default()
    };
    for _ in 0..5 {
        room.tick(&inputs);
    }
    assert!(room.players[0].speed > 5.);
}

#[test]
fn crew_can_finish_but_sabotage_cancels_an_in_progress_departure() {
    let mut g = human_room();
    g.power = [2, 2, 0];
    routes::call_for_help(&mut g);
    g.signal = GOAL;
    routes::dock(&mut g, Route::Car);
    g.cooldown = 0.;
    g.players[0].pos = map().car + Vec2::Y * 3.;
    g.players[3].pos = map().towers[0] + Vec2::Y * 2.;
    let mut input = [Input::default(); SEATS];
    input[0].activate = true;
    input[3].sabotage = true;
    for _ in 0..76 {
        g.step(&input, &PATHS);
    }
    assert_eq!(g.phase, Phase::Playing);
    assert!(g.signal < GOAL && g.lock[0] > 21. && g.cooldown > 12.);
    assert_eq!(g.players[0].progress, 0.);
    assert_eq!(g.breaches, 1);
    g.power[2] = 2;
    routes::depart(&mut g, Route::Car);
    play_round(&mut g, 1);
    assert_eq!(g.signal, 0.);
    assert_eq!(g.power, [0; 3]);
    assert!(g.is_spy(1) && !g.is_spy(3));
}

#[test]
fn frostbite_can_be_reversed_but_losing_the_entire_crew_ends_the_round() {
    let mut g = human_room();
    let inputs = [Input::default(); SEATS];
    g.players[0].pos = vec2(0., 8.);
    g.players[0].heat = 0.1;
    for _ in 0..60 {
        g.step(&inputs, &PATHS);
    }
    assert!(g.players[0].hp < 100. && g.players[1].hp == 100.);
    let mut eat = inputs;
    eat[0].item = g.players[0].ration();
    g.step(&eat, &PATHS);
    assert!(g.players[0].heat > 20. && !g.players[0].has(Supply::Meal));
    play_round(&mut g, 0);
    for p in &mut g.players[1..] {
        p.hp = 1.;
        p.heat = 0.;
        p.pos = vec2(-2., 6.);
    }
    for _ in 0..30 {
        g.step(&inputs, &PATHS);
    }
    assert_eq!(g.phase, Phase::Over(End::Down));
}

#[test]
fn ai_can_power_the_network_and_drive_against_a_passive_spy() {
    let mut g = Room::new(Game::lobby());
    play_round(&mut g, 0);
    for _ in 0..7200 {
        g.tick(&[Input::default(); SEATS]);
        if g.phase != Phase::Playing {
            break;
        }
    }
    assert_eq!(g.phase, Phase::Over(End::Escape(Route::Car)), "{:?}", *g);
}

#[test]
fn any_ai_slot_can_sabotage_a_powered_tower() {
    let mut g = Room::new(Game::lobby());
    for spy in 1..SEATS {
        play_round(&mut g, spy);
        let inputs = [Input::default(); SEATS];
        for _ in 0..2400 {
            g.tick(&inputs);
            if g.breaches > 0 {
                break;
            }
        }
        assert!(g.breaches > 0, "{:?}", *g);
        assert!(g.lock.iter().any(|&time| time > 0.));
    }
}
