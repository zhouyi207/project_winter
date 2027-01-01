use super::*;
use crate::{
    fishing::{Fishing, Spot},
    scout::SoundKind,
};
use Supply::*;

fn play(g: &mut Game, seat: usize, input: Input, frames: usize) {
    let mut inputs = [Input::default(); SEATS];
    inputs[seat] = input;
    for _ in 0..frames {
        g.step(&inputs, &PATHS);
    }
}

fn tap() -> Input {
    Input {
        interact: true,
        ..default()
    }
}

fn hold() -> Input {
    Input {
        activate: true,
        ..default()
    }
}

#[test]
fn using_one_ration_or_dressing_preserves_the_rest_of_the_selected_stack() {
    let mut g = human_room();
    let p = &mut g.players[0];
    p.food = 20.;
    p.hp = 50.;
    p.pack[0] = Some(Stack {
        kind: Jerky,
        count: 3,
    });
    p.pack[1] = Some(Stack {
        kind: Bandage,
        count: 2,
    });
    g.handle_item(0, ItemCommand::Use(0, Jerky));
    assert_eq!(g.players[0].slot_count(0), 2);
    assert_eq!(g.players[0].food, 68.);
    let hp = g.players[0].hp;
    g.handle_item(0, ItemCommand::Use(1, Bandage));
    assert_eq!(g.players[0].slot_count(1), 1);
    assert!(g.players[0].hp > hp);
    g.players[0].hp = 100.;
    g.handle_item(0, ItemCommand::Use(1, Bandage));
    assert_eq!(g.players[0].slot(1), Some(Bandage));
    let sounds = g.scout.sounds(0).map(|s| s.kind).collect::<Vec<_>>();
    assert_eq!(sounds, [SoundKind::Eat, SoundKind::Treat]);
    assert!(g.scout.sounds(1).next().is_none());
}

#[test]
fn frozen_pond_needs_a_tool_then_one_angler_can_share_the_open_hole() {
    let mut g = human_room();
    let pond = map().ponds[0];
    g.players[0].pos = pond - Vec2::Y * 1.6;
    g.players[1].pos = pond + Vec2::Y * 1.6;
    assert_eq!(g.interaction(0), Some(Interaction::Fish(Fishing::NeedTool)));
    play(&mut g, 0, hold(), 65);
    assert_eq!(g.fishing_spot(0), Spot::Frozen);
    g.handle_item(0, ItemCommand::Use(1, Shovel));
    play(&mut g, 0, hold(), 24);
    play(&mut g, 0, default(), 1);
    assert_eq!(g.players[0].progress, 0.);
    play(&mut g, 0, hold(), 65);
    assert_eq!(g.fishing_spot(0), Spot::Open);
    play(&mut g, 1, tap(), 1);
    assert_eq!(g.fishing_spot(0), Spot::Waiting);
    assert_eq!(g.interaction(0), Some(Interaction::Fish(Fishing::Busy)));
    play(&mut g, 0, tap(), 1);
    assert_eq!(g.players[0].stance, Stance::Standing);
    for _ in 0..120 {
        if g.fishing_spot(0) == Spot::Bite {
            break;
        }
        play(&mut g, 1, hold(), 1);
    }
    assert_eq!(g.interaction(1), Some(Interaction::Fish(Fishing::Reel)));
    assert!(!g.players[1].has(Fish));
    play(&mut g, 1, tap(), 1);
    assert_eq!(g.players[1].count(Fish), 1);
    assert_eq!(g.fishing_spot(0), Spot::Resting);
    let mut heard = g.scout.sounds(1).collect::<Vec<_>>();
    heard.sort_by_key(|s| s.serial);
    assert_eq!(
        heard.iter().map(|s| s.kind).collect::<Vec<_>>(),
        [
            SoundKind::Ice,
            SoundKind::Cast,
            SoundKind::Bite,
            SoundKind::Reel
        ]
    );
    assert!(g.scout.sounds(0).all(|s| s.kind != SoundKind::Bite));
    play(&mut g, 0, tap(), 1);
    assert!(!g.players[0].has(Fish));
    play(&mut g, 0, default(), 365);
    assert_eq!(g.fishing_spot(0), Spot::Open);
    play_round(&mut g, 1);
    assert_eq!(g.fishing_spot(0), Spot::Frozen);
}

#[test]
fn fishing_releases_early_missed_and_interrupted_casts_without_free_food() {
    let mut g = human_room();
    g.players[0].pos = map().ponds[0] - Vec2::Y;
    g.players[0].pack[4] = Some(Stack::one(Pickaxe));
    g.handle_item(0, ItemCommand::Use(4, Pickaxe));
    play(&mut g, 0, hold(), 65);
    assert_eq!(g.interaction(0), Some(Interaction::Fish(Fishing::Full)));
    g.players[0].remove(4);
    play(&mut g, 0, tap(), 2);
    assert_eq!(g.fishing_spot(0), Spot::Open);
    play(&mut g, 0, tap(), 1);
    play(&mut g, 0, default(), 165);
    assert_eq!(g.fishing_spot(0), Spot::Open);
    play(&mut g, 0, tap(), 1);
    play(
        &mut g,
        0,
        Input {
            axis: [1, 0],
            ..default()
        },
        1,
    );
    assert_eq!(g.fishing_spot(0), Spot::Open);
    play(&mut g, 0, tap(), 1);
    routes::until_blizzard(&mut g);
    play(&mut g, 0, default(), 2);
    assert!(g.storm());
    assert_eq!(g.fishing_spot(0), Spot::Frozen);
    assert_eq!(g.interaction(0), Some(Interaction::Fish(Fishing::Storm)));
    assert!(!g.players[0].has(Fish));
    assert!(g.scout.sounds(0).all(|s| s.kind != SoundKind::Reel));
}

#[test]
fn cooking_requires_local_fire_and_the_last_fish_can_free_its_slot() {
    let mut g = human_room();
    let pos = map().ponds[0] - Vec2::Y * 2.;
    g.players[0].pos = pos;
    g.players[0].pack[4] = Some(Stack::one(Fish));
    let pack = g.players[0].pack;
    assert!(!g.craft(0, Grilled));
    assert_eq!(g.players[0].pack, pack);
    g.players[0].pos = FIRE + Vec2::Y;
    assert!(g.can_craft(0, Grilled));
    g.players[0].pos = cabin::REST[0];
    assert!(g.can_craft(0, Grilled));
    g.players[0].pos = map().huts[0];
    assert!(g.can_craft(0, Grilled));
    g.players[0].pos = pos;
    g.players[1].pos = pos + Vec2::X;
    g.players[1].pack[0] = Some(Stack::one(Campfire));
    g.handle_item(1, ItemCommand::Use(0, Campfire));
    assert!(g.craft(0, Grilled));
    assert_eq!(g.players[0].slot(4), Some(Grilled));
    g.handle_item(0, ItemCommand::Drop(4, Grilled));
    play(&mut g, 1, tap(), 1);
    assert!(g.players[1].has(Grilled));
    assert!(g.ground.is_empty());
    g.players[1].pack[2] = None;
    g.players[1].heat = 5.;
    g.players[1].food = 5.;
    let ration = g.players[1].ration();
    play(
        &mut g,
        1,
        Input {
            item: ration,
            ..default()
        },
        1,
    );
    assert!(g.players[1].food > 55. && g.players[1].heat > 35.);
    assert!(!g.players[1].has(Grilled));
    routes::until_blizzard(&mut g);
    for p in &mut g.players {
        p.heat = 60.;
    }
    play(&mut g, 0, default(), 60);
    assert!(g.players[1].heat > g.players[0].heat && g.players[1].heat < 60.);
    play(&mut g, 0, default(), 1100);
    assert_eq!(g.players[1].warmth, 0.);
}

#[test]
fn rescue_is_interruptible_and_charges_only_the_first_helper() {
    let mut g = human_room();
    g.players[2].pos = vec2(0.8, 1.);
    g.players[2].heat = 0.;
    g.players[2].hp = 0.01;
    play(&mut g, 0, default(), 2);
    assert!(g.players[2].rescue > 0.);
    play(&mut g, 0, hold(), 35);
    play(&mut g, 0, default(), 1);
    assert_eq!(g.players[0].action, None);
    assert!(g.players[0].has(Meal));
    let mut inputs = [Input::default(); SEATS];
    inputs[0] = hold();
    inputs[1] = hold();
    for _ in 0..80 {
        g.step(&inputs, &PATHS);
    }
    assert!(g.players[2].hp > 0. && g.players[2].heat > 0.);
    assert_eq!(g.players[2].rescue, 0.);
    assert_eq!(g.players[0].count(Meal) + g.players[1].count(Meal), 1);
}

#[test]
fn a_distress_call_diverts_one_available_bot_then_releases_it_after_a_real_rescue() {
    use crate::{
        evac, field,
        scout::{self, Command, Order},
    };
    let mut g = human_room();
    g.humans[1] = false;
    g.humans[2] = false;
    g.players[0].pos = cabin::REST[0];
    g.players[1].pos = HEARTH;
    g.players[2].pos = vec2(0., 9.);
    scout::issue(&mut g, 0, Command::Give(1, Order::Wait));
    let signal = field::Command::Evac(evac::Command::Distress);
    g.issue(0, signal);
    assert!(!g.evac.calling(0));
    g.players[0].fall();
    assert_eq!(g.responders(), [None; SEATS]);
    g.issue(0, signal);
    g.issue(0, signal);
    assert!(g.evac.calling(0));
    assert_eq!(g.responders(), [None, Some(0), None, None]);
    let mut room = Room::new(g);
    for _ in 0..8 * crate::clock::HZ {
        room.tick(&[Input::default(); SEATS]);
        if room.active(0) {
            break;
        }
    }
    assert!(room.active(0));
    assert!(!room.evac.calling(0));
    assert!(!room.players[1].has(Meal) && room.players[2].has(Meal));
    assert_eq!(room.scout.order(0, 1), Some(Order::Wait));
    assert_eq!(room.evac.records[1].rescues, 1);
}

#[test]
fn a_beacon_expires_without_diverting_another_leaders_crew_or_spending_food() {
    use crate::{
        evac, field,
        scout::{self, Command, Order},
    };
    let mut g = human_room();
    g.humans[1] = false;
    g.players[0].pos = cabin::REST[0];
    g.players[1].pos = HEARTH;
    scout::issue(&mut g, 2, Command::Give(1, Order::Wait));
    g.players[0].fall();
    g.players[0].rescue = 2. * TICK;
    let mut calls = [Input::default(); SEATS];
    calls[0].command = Some(field::Command::Evac(evac::Command::Distress));
    g.step(&calls, &PATHS);
    assert!(g.evac.calling(0));
    assert_eq!(g.responders(), [None; SEATS]);
    g.step(&calls, &PATHS);
    assert!(!g.evac.calling(0));
    assert!(!g.active(0) && g.players[1].has(Meal));
    assert_eq!(g.scout.order(2, 1), Some(Order::Wait));
}

#[test]
fn rescue_checks_supplies_walls_and_deadline_and_bots_can_help() {
    let mut g = human_room();
    g.players[0].fall();
    g.players[1].pack.fill(None);
    assert_eq!(g.interaction(1), Some(Interaction::NeedFood));
    g.players[1].store(Grilled);
    let hut = map().huts[0];
    g.players[0].pos = hut + Vec2::X * 1.6;
    g.players[1].pos = hut + Vec2::X * 3.;
    play(&mut g, 1, hold(), 80);
    assert_eq!(g.players[0].hp, 0.);
    g.players[1].pos = hut + Vec2::X * 0.5;
    g.humans[1] = false;
    play(&mut g, 0, default(), 80);
    assert!(g.players[0].hp > 0. && g.players[0].warmth > 0.);
    assert!(!g.players[1].has(Grilled));
    g.humans[1] = true;
    g.players[1].store(Meal);
    g.players[0].fall();
    g.players[0].rescue = 0.5;
    play(&mut g, 1, hold(), 80);
    assert_eq!(g.players[0].hp, 0.);
    assert!(g.players[1].has(Meal));
}
