use crate::{
    arsenal, cabin,
    fronts::{self, Event},
    game::*,
    island, obstacles, quest,
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{f32::consts::FRAC_PI_3, sync::LazyLock};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Species {
    Wolf,
    Bear,
    Rabbit,
}

use Species::*;

impl Species {
    pub fn name(self) -> &'static str {
        match self {
            Wolf => "灰狼",
            Bear => "棕熊",
            Rabbit => "雪兔",
        }
    }

    pub(crate) const fn radius(self) -> f32 {
        match self {
            Wolf => 0.54,
            Bear => 0.8,
            Rabbit => 0.3,
        }
    }

    fn traits(self) -> &'static Traits {
        match self {
            Wolf => &RULES.wolf,
            Bear => &RULES.bear,
            Rabbit => &RULES.rabbit,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Attack {
    damage: u16,
    windup: u8,
    recovery: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Traits {
    health: u16,
    meat: u16,
    speed: f32,
    notice: f32,
    attack: Option<Attack>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rules {
    wolf: Traits,
    bear: Traits,
    rabbit: Traits,
}

static RULES: LazyLock<Rules> = LazyLock::new(|| {
    let rules: Rules = crate::config("wildlife.ron");
    for t in [&rules.wolf, &rules.bear, &rules.rabbit] {
        assert!(
            t.health > 0
                && t.meat > 0
                && t.notice > 0.
                && t.speed > 0.
                && t.speed * TICK <= obstacles::RADIUS,
            "invalid wildlife.ron: health, loot, perception or movement"
        );
        if let Some(a) = &t.attack {
            assert!(
                a.damage > 0 && a.windup > 0 && a.recovery > 0,
                "invalid wildlife.ron attack"
            );
        }
    }
    rules
});

// One slot per territory for the entire round. A dead animal leaves the slot
// empty: even a delayed snapshot or a second hit can never mint more meat.
const SITES: [(Species, Vec2); 16] = [
    (Rabbit, vec2(-8., 2.8)),
    (Rabbit, vec2(8.5, 4.8)),
    (Rabbit, vec2(-17., -12.)),
    (Rabbit, vec2(14., -18.)),
    (Rabbit, vec2(-37., 8.)),
    (Rabbit, vec2(31., -6.)),
    (Rabbit, vec2(-14., 26.)),
    (Rabbit, vec2(4., 47.)),
    (Wolf, vec2(0., 19.)),
    (Wolf, vec2(-22., 0.)),
    (Wolf, vec2(29., -16.)),
    (Wolf, vec2(-31., 21.)),
    (Wolf, vec2(36., 13.)),
    (Bear, vec2(17., 2.)),
    (Bear, vec2(-29., -20.)),
    (Bear, vec2(35., 39.)),
];
pub const COUNT: usize = SITES.len();
pub const HALF_ARC: f32 = FRAC_PI_3;
const CAMP: f32 = 8.5;
const LEASH: f32 = 13.;
const FOLLOW_THROUGH: u8 = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Behavior {
    Idle,
    Roam,
    Flee,
    Pursue(usize),
    // The strike commits to its original heading and target. The signed clock
    // reaches zero exactly once at contact, then runs through the follow-through.
    Strike { seat: usize, clock: i16, windup: u8 },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Animal {
    pub kind: Species,
    pub pos: Vec2,
    pub yaw: f32,
    pub hp: u16,
    pub behavior: Behavior,
    // Only the authority chooses the next attack or hop.
    #[serde(skip)]
    rest: u8,
}

fn outside(p: Vec2) -> bool {
    !cabin::inside(p) && !cabin::on_steps(p) && island::hut_index(p).is_none()
}

fn clear(kind: Species, p: Vec2) -> bool {
    outside(p)
        && obstacles::free_at(p, kind.radius())
        && island::map()
            .ponds
            .iter()
            .all(|q| p.distance_squared(*q) > 1.5 * 1.5)
}

// Use a separate scatter stream; adding animals never changes a room's forest.
static HOMES: LazyLock<[Vec2; COUNT]> = LazyLock::new(|| {
    let mut rng = island::Scatter(island::map().seed ^ 0x6149_6d73);
    SITES.map(|(kind, center)| {
        (0..90)
            .map(|step| center + rng.offset(0.55 + step as f32 * 0.072))
            .find(|&pos| {
                (kind == Rabbit || pos.length_squared() > CAMP * CAMP)
                    && clear(kind, pos)
                    && island::walkable(pos)
            })
            .expect("no open snow in wildlife territory")
    })
});

pub(crate) fn population() -> [Animal; COUNT] {
    std::array::from_fn(|i| {
        let kind = SITES[i].0;
        let pos = HOMES[i];
        Animal {
            kind,
            pos,
            hp: kind.traits().health,
            yaw: (-pos.x).atan2(-pos.y),
            behavior: Behavior::Idle,
            rest: 0,
        }
    })
}

#[derive(Clone, Copy, Default)]
struct Hunt {
    lure: Option<Vec2>,
    raid: bool,
}

struct Shelter {
    protected: [bool; SEATS],
    guarding: [bool; SEATS],
}

impl Shelter {
    fn safe(&self, player: &Person, seat: usize, raid: bool) -> bool {
        self.protected[seat] || !raid && player.pos.length_squared() <= CAMP * CAMP
    }
}

impl Animal {
    pub fn reach(&self) -> f32 {
        self.kind.radius() + 1.2
    }

    pub fn target(&self) -> Option<usize> {
        match self.behavior {
            Behavior::Pursue(i) | Behavior::Strike { seat: i, .. } => Some(i),
            _ => None,
        }
    }

    /// Fraction of the authored strike clip; contact is at 60% for both predators.
    pub fn strike_phase(&self) -> Option<f32> {
        let Behavior::Strike { clock, windup, .. } = self.behavior else {
            return None;
        };
        Some(if clock < 0 {
            0.6 * (1. + f32::from(clock) / f32::from(windup))
        } else {
            0.6 + 0.4 * f32::from(clock) / f32::from(FOLLOW_THROUGH)
        })
    }

    fn travel(&mut self, delta: Vec2, speed: f32, behavior: Behavior, i: usize, raid: bool) {
        let heading = delta.normalize_or_zero();
        let side = if i.is_multiple_of(2) {
            heading.perp()
        } else {
            -heading.perp()
        };
        let step = speed * TICK;
        // When a raid ends the camp is safe immediately. Wolves still inside
        // can walk out rather than getting stuck behind the no-entry radius.
        let limit = if raid || self.kind == Rabbit {
            0.
        } else {
            self.pos.length_squared().min(CAMP * CAMP)
        };
        for dir in [
            heading,
            (heading + side) * std::f32::consts::FRAC_1_SQRT_2,
            (heading - side) * std::f32::consts::FRAC_1_SQRT_2,
            side,
            -side,
        ] {
            let next = self.pos + dir * step;
            if next.length_squared() >= limit && clear(self.kind, next) {
                self.pos = next;
                self.yaw = dir.x.atan2(dir.y);
                self.behavior = behavior;
                return;
            }
        }
        self.behavior = Behavior::Idle;
    }

    fn roam(&mut self, i: usize, tick: u32) {
        let home = HOMES[i];
        let age = tick.wrapping_add(37 * i as u32);
        let cycle = age / 144 * COUNT as u32 + i as u32;
        let mut rng = island::Scatter(island::map().seed ^ cycle.wrapping_mul(0x9e37_79b9));
        let delta = if home.distance_squared(self.pos) > 3.5 * 3.5 {
            home - self.pos
        } else if age % 144 < 78 {
            home + rng.offset(2.4) - self.pos
        } else {
            Vec2::ZERO
        };
        if delta.length_squared() > 0.2 * 0.2 {
            self.travel(delta, 1.08, Behavior::Roam, i, false);
        } else {
            self.behavior = Behavior::Idle;
        }
    }

    fn strike(&mut self, attack: &Attack, victim: &mut Person, safe: bool) {
        let Behavior::Strike { ref mut clock, .. } = self.behavior else {
            unreachable!()
        };
        *clock += 1;
        if *clock >= i16::from(FOLLOW_THROUGH) {
            self.behavior = Behavior::Idle;
        } else if *clock == 0 {
            self.rest = attack.recovery;
            let delta = victim.pos - self.pos;
            let (x, z) = self.yaw.sin_cos();
            if !safe
                && victim.hp > 0.
                && delta.length_squared() <= self.reach().powi(2)
                && vec2(x, z).dot(delta) >= delta.length() * HALF_ARC.cos()
                && obstacles::reachable(self.pos, victim.pos)
            {
                victim.hurt(attack.damage);
            }
        }
    }

    fn update(
        &mut self,
        i: usize,
        tick: u32,
        players: &mut [Person; SEATS],
        shelter: &Shelter,
        hunt: Hunt,
    ) {
        self.rest = self.rest.saturating_sub(1);
        let traits = self.kind.traits();
        if let Behavior::Strike { seat, .. } = self.behavior {
            let safe = shelter.guarding[seat] || shelter.safe(&players[seat], seat, hunt.raid);
            self.strike(traits.attack.as_ref().unwrap(), &mut players[seat], safe);
            return;
        }
        let mut distance = traits.notice * traits.notice;
        let mut nearest = None;
        for (seat, player) in players.iter().enumerate() {
            let d = self.pos.distance_squared(player.pos);
            if d >= distance || player.hp <= 0. {
                continue;
            }
            if traits.attack.is_some() {
                if shelter.safe(player, seat, hunt.raid)
                    || (HOMES[i].distance_squared(player.pos) > LEASH * LEASH
                        && !hunt.lure.is_some_and(|point| {
                            point.distance_squared(player.pos) <= LEASH * LEASH
                        }))
                {
                    continue;
                }
            } else if !outside(player.pos) {
                continue;
            }
            distance = d;
            nearest = Some(seat);
        }
        let Some(seat) = nearest else {
            if let Some(goal) = hunt.lure {
                let delta = goal - self.pos;
                if delta.length_squared() > 0.35 * 0.35 {
                    self.travel(delta, traits.speed * 0.72, Behavior::Roam, i, hunt.raid);
                } else {
                    self.behavior = Behavior::Idle;
                }
            } else {
                self.roam(i, tick);
            }
            return;
        };
        let pos = players[seat].pos;
        let delta = pos - self.pos;
        if let Some(attack) = &traits.attack {
            if distance > (self.kind.radius() + 0.87).powi(2)
                || !obstacles::reachable(self.pos, pos)
            {
                self.travel(delta, traits.speed, Behavior::Pursue(seat), i, hunt.raid);
            } else {
                self.yaw = delta.x.atan2(delta.y);
                self.behavior = if self.rest == 0 {
                    Behavior::Strike {
                        seat,
                        clock: -i16::from(attack.windup),
                        windup: attack.windup,
                    }
                } else {
                    Behavior::Idle
                };
            }
        } else {
            // Short bounds, then a pause to listen. A sprinting hunter can
            // close the gap and land a swing before the next burst.
            if self.rest == 0 {
                self.rest = 50;
            }
            if self.rest > 31 && self.pos.distance_squared(HOMES[i]) < LEASH * LEASH {
                let away = if distance > 0. {
                    -delta
                } else {
                    -players[seat].forward()
                };
                self.travel(away, traits.speed, Behavior::Flee, i, false);
            } else {
                self.behavior = Behavior::Idle;
            }
        }
    }
}

impl Game {
    pub(super) fn update_wildlife(&mut self) {
        let shelter = Shelter {
            protected: std::array::from_fn(|i| {
                let pos = self.players[i].pos;
                !self.active(i) || !outside(pos) || self.fire_in_reach(pos).is_some()
            }),
            guarding: std::array::from_fn(|i| arsenal::guarding(self, i)),
        };
        let tick = self.clock.ticks as u32;
        let event = fronts::current(self);
        let defense = quest::defense(self);
        let mut raiders = 0;
        for i in 0..COUNT {
            let animal = &self.animals[i];
            if animal.hp == 0 {
                continue;
            }
            if arsenal::snared(self, i) {
                self.animals[i].behavior = Behavior::Idle;
                continue;
            }
            let mut hunt = Hunt::default();
            if animal.kind != Rabbit {
                hunt.lure = arsenal::lure(self, animal.pos);
            }
            if animal.kind == Wolf {
                if hunt.lure.is_none() {
                    hunt.lure = defense.filter(|p| p.distance_squared(animal.pos) <= 22. * 22.);
                }
                if event == Some(Event::Raid) && raiders < 2 {
                    hunt.raid = true;
                    raiders += 1;
                    hunt.lure
                        .get_or_insert(self.fronts.origin + Vec2::X * (raiders as f32 - 1.5));
                } else if event == Some(Event::Migration) {
                    let flank = Vec2::from_angle(i as f32 * 2.4) * 1.7;
                    hunt.lure.get_or_insert(self.fronts.origin + flank);
                }
            }
            self.animals[i].update(i, tick, &mut self.players, &shelter, hunt);
        }
    }

    pub(super) fn hunt(&mut self, index: usize, damage: u16) {
        let animal = &mut self.animals[index];
        animal.hp = animal.hp.saturating_sub(damage);
        if animal.hp == 0 {
            animal.behavior = Behavior::Idle;
            let pos = animal.pos;
            let meat = Stack {
                kind: Supply::Meat,
                count: animal.kind.traits().meat,
            };
            self.spill(pos, Vec2::X, meat);
        }
    }
}
