use super::*;
use crate::{
    obstacles,
    wildlife::{Behavior, Species, Species::*},
};

// Start with a real territory and a short unobstructed approach. Only one
// animal is left alive, so the source of a hit or a drop is unambiguous.
fn encounter(kind: Species) -> (Game, usize) {
    let mut game = human_room();
    let index = game.animals.iter().position(|a| a.kind == kind).unwrap();
    for (i, a) in game.animals.iter_mut().enumerate() {
        if i != index {
            a.hp = 0;
        }
    }
    let origin = game.animals[index].pos;
    let lane = (0..16)
        .map(|i| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.))
        .find(|&dir| {
            (1..=10).all(|step| {
                let p = origin + dir * step as f32 * 0.35;
                obstacles::free_at(p, kind.radius())
                    && map().ponds.iter().all(|at| p.distance(*at) > 1.6)
            })
        })
        .unwrap();
    let p = &mut game.players[0];
    p.pos = origin + lane * 3.5;
    p.face(origin);
    (game, index)
}

fn wait_for_attack(g: &mut Game, index: usize) {
    let start = g.animals[index].pos;
    for _ in 0..55 {
        g.step(&[default(); SEATS], &PATHS);
        if let Behavior::Strike { seat, clock, .. } = g.animals[index].behavior {
            assert_eq!(seat, 0);
            assert!(clock < 0 && g.animals[index].pos.distance(start) > 1.);
            assert_eq!(g.players[0].hp, 100.);
            return;
        }
    }
    panic!("predator failed to close on an idle survivor");
}

#[test]
fn both_predators_initiate_and_deal_one_hit_per_telegraphed_attack() {
    let damage = [Wolf, Bear].map(|kind| {
        let (mut g, i) = encounter(kind);
        wait_for_attack(&mut g, i);
        while let Behavior::Strike { clock, .. } = g.animals[i].behavior {
            assert_eq!(g.players[0].hp == 100., clock < 0);
            g.step(&[default(); SEATS], &PATHS);
        }
        let hp = g.players[0].hp;
        for _ in 0..12 {
            g.step(&[default(); SEATS], &PATHS);
        }
        assert_eq!(g.players[0].hp, hp, "no damage on recovery");
        g.players[0].hp = 1.;
        for _ in 0..90 {
            g.step(&[default(); SEATS], &PATHS);
        }
        assert_eq!(g.players[0].hp, 0.);
        assert!(g.players[0].rescue > 0. && g.players[0].rescue < 30.);
        100. - hp
    });
    assert!(damage[0] > 0. && damage[1] > damage[0]);
}

#[test]
fn a_locked_attack_can_be_dodged_and_fire_and_shelters_break_pursuit() {
    for kind in [Wolf, Bear] {
        let (mut g, i) = encounter(kind);
        wait_for_attack(&mut g, i);
        let pos = g.animals[i].pos;
        let offset = g.players[0].pos - pos;
        for escape in [
            pos - offset,
            pos + 3. * offset,
            map().huts[0],
            cabin::REST[0],
        ] {
            let mut dodge = g.clone();
            dodge.players[0].pos = escape;
            for _ in 0..36 {
                dodge.step(&[default(); SEATS], &PATHS);
            }
            assert_eq!(dodge.players[0].hp, 100.);
        }
        g.players[0].pack[0] = Some(Stack::one(Supply::Campfire));
        g.handle_item(0, ItemCommand::Use(0, Supply::Campfire));
        assert_eq!(g.fires.len(), 1);
        for _ in 0..120 {
            g.step(&[default(); SEATS], &PATHS);
        }
        assert_eq!(g.players[0].hp, 100.);
        assert_eq!(g.animals[i].target(), None);
    }
}

#[test]
fn predator_hunts_pay_once_and_a_kill_cancels_contact() {
    for kind in [Wolf, Bear] {
        let (mut g, i) = encounter(kind);
        let spawn = g.animals[i];
        g.handle_item(0, ItemCommand::Use(0, Supply::Axe));
        wait_for_attack(&mut g, i);
        assert_eq!(g.attack_target(0), Some(Target::Animal(i)));
        let damage = g.damage(g.players[0].equipped());
        for hit in 1..=spawn.hp.div_ceil(damage) {
            swing(&mut g);
            assert_eq!(
                g.health(Target::Animal(i)),
                spawn.hp.saturating_sub(damage * hit)
            );
        }
        assert_eq!(g.animals[i].target(), None);
        let hp = g.players[0].hp;
        swing(&mut g);
        assert_eq!(g.players[0].hp, hp);
        assert_eq!(g.ground.len(), 1);
        let meat = g.ground[0];
        assert!(meat.kind == Supply::Meat && meat.count > 1);
        assert_eq!(meat.pos, g.animals[i].pos);
        g.players[1].pos = meat.pos;
        let mut input = [Input::default(); SEATS];
        input[1].interact = true;
        g.step(&input, &PATHS);
        assert!(g.ground.is_empty());
        assert_eq!(g.players[1].count(Supply::Meat), meat.count);
        play_round(&mut g, 3);
        assert_eq!(g.animals[i].hp, spawn.hp);
        assert_eq!(g.animals[i].pos, spawn.pos);
        assert!(!g.players[1].has(Supply::Meat));
    }
}

#[test]
fn rabbit_flees_but_a_sprint_and_swing_can_catch_it_then_cook_the_meat() {
    use Supply::*;
    let (mut game, i) = encounter(Rabbit);
    game.animals[i].pos = vec2(-3., 4.);
    game.players[0].pos = vec2(-3., 2.);
    let mut room = Room::new(game);
    let mut inputs = [Input::default(); SEATS];
    inputs[0].axis = [0, 100];
    inputs[0].sprint = true;
    for _ in 0..22 {
        room.tick(&inputs);
    }
    assert!(room.animals[i].pos.y > 5.5);
    assert_eq!(room.players[0].hp, 100.);
    assert_eq!(room.attack_target(0), Some(Target::Animal(i)));
    swing(&mut room);
    assert_eq!(room.animals[i].hp, 0);
    assert_eq!(room.interaction(0), Some(Interaction::Pickup(0)));
    inputs[0] = Input {
        interact: true,
        ..default()
    };
    room.step(&inputs, &PATHS);
    assert_eq!(room.players[0].slot(4), Some(Meat));
    assert_eq!(room.players[0].space(), 0);
    room.handle_item(0, ItemCommand::Use(4, Meat));
    assert!(room.players[0].has(Meat) && !room.craft(0, Steak));
    room.players[0].pos = FIRE + Vec2::Y * 1.5;
    assert!(room.craft(0, Steak));
    assert_eq!(room.players[0].slot(4), Some(Steak));
    room.players[0].food = 5.;
    room.players[0].hp = 5.;
    room.players[0].heat = 5.;
    room.handle_item(0, ItemCommand::Use(4, Steak));
    let p = &room.players[0];
    assert!(p.food > 65. && p.heat > 25. && p.hp > 30. && p.warmth > 0.);
    assert!(!p.has(Meat) && !p.has(Steak));
}

#[test]
fn animal_and_survivor_cannot_hit_through_a_trunk() {
    let (mut g, i) = encounter(Wolf);
    let tree = map().trees[0];
    g.animals[i].pos = tree + Vec2::X * 0.97;
    g.players[0].pos = tree - Vec2::X * 0.74;
    g.players[0].face(tree);
    assert_eq!(g.attack_target(0), Some(Target::Tree(0)));
    g.animals[i].yaw = -std::f32::consts::FRAC_PI_2;
    g.animals[i].behavior = Behavior::Strike {
        seat: 0,
        clock: -1,
        windup: 10,
    };
    g.step(&[default(); SEATS], &PATHS);
    assert_eq!(g.players[0].hp, 100.);
}
