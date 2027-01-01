use crate::{
    arsenal, cabin,
    game::*,
    island, obstacles, scout,
    scout::SoundKind,
    workshop::{Strike, Task},
};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{
    num::NonZeroU16,
    sync::{Arc, LazyLock},
};

// The drive of the Chop clip lands at 58% of its cycle. The authority owns
// that instant; animation sampling and hit particles use this same tick clock.
pub const SWING_TICKS: u8 = 24;
pub const IMPACT: u8 = 14;
pub const TREE_HP: u16 = 60;
pub const ROCK_HP: u16 = 80;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Damage {
    fists: NonZeroU16,
    axe: NonZeroU16,
    stick: NonZeroU16,
    shovel: NonZeroU16,
    pickaxe: NonZeroU16,
    knife: NonZeroU16,
    #[serde(default)]
    pub(super) arsenal: ArsenalDamage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ArsenalDamage {
    bow: NonZeroU16,
    crossbow: NonZeroU16,
    pistol: NonZeroU16,
    rifle: NonZeroU16,
    shotgun: NonZeroU16,
    spear: NonZeroU16,
    stone: NonZeroU16,
    trap: NonZeroU16,
    mine: NonZeroU16,
    bait: NonZeroU16,
    pub(super) bleeding: NonZeroU16,
    pub(super) poison: NonZeroU16,
}

impl Default for ArsenalDamage {
    // A hand-only override inherits the shipped projectile values. Never
    // recurse into the host's (possibly hand-only) file during loading.
    fn default() -> Self {
        #[derive(Deserialize)]
        struct Shipped {
            arsenal: ArsenalDamage,
        }
        ron::from_str::<Shipped>(include_str!("../../../assets/config/weapons.ron"))
            .unwrap()
            .arsenal
    }
}

impl Damage {
    pub(crate) fn load() -> Self {
        static TABLE: LazyLock<Damage> = LazyLock::new(|| crate::config("weapons.ron"));
        *TABLE
    }
}

impl Person {
    pub(super) fn hurt(&mut self, damage: u16) {
        self.hp -= f32::from(damage);
        if self.hp <= 0. {
            self.fall();
        } else if matches!(
            self.stance,
            Stance::Sleeping | Stance::Warming | Stance::Fishing { .. }
        ) || matches!(self.action, Some(Action::Rescue(_)))
        {
            self.interrupt();
        }
    }
}

impl Game {
    pub fn damage(&self, item: Option<Supply>) -> u16 {
        let w = &self.weapons;
        match item {
            Some(Supply::Axe) => w.axe,
            Some(Supply::Stick) => w.stick,
            Some(Supply::Shovel) => w.shovel,
            Some(Supply::Pickaxe) => w.pickaxe,
            Some(Supply::Knife) => w.knife,
            Some(Supply::Bow) => w.arsenal.bow,
            Some(Supply::Crossbow) => w.arsenal.crossbow,
            Some(Supply::Pistol) => w.arsenal.pistol,
            Some(Supply::Rifle) => w.arsenal.rifle,
            Some(Supply::Shotgun) => w.arsenal.shotgun,
            Some(Supply::Spear) => w.arsenal.spear,
            Some(Supply::Stone) => w.arsenal.stone,
            Some(Supply::Trap) => w.arsenal.trap,
            Some(Supply::Mine) => w.arsenal.mine,
            Some(Supply::Bait) => w.arsenal.bait,
            _ => w.fists,
        }
        .get()
    }

    pub fn health(&self, target: Target) -> u16 {
        let full = match target {
            Target::Player(i) => return self.players[i].hp.ceil() as u16,
            Target::Animal(i) => return self.animals[i].hp,
            Target::Tree(_) => TREE_HP,
            Target::Rock(_) => ROCK_HP,
        };
        self.durability.get(&target).copied().unwrap_or(full)
    }

    /// Sparse and ordered, including after a guest replaces its whole snapshot.
    pub fn depleted(&self) -> impl Iterator<Item = Target> + '_ {
        self.durability
            .iter()
            .filter_map(|(&target, &hp)| (hp == 0).then_some(target))
    }

    pub fn attack_target(&self, seat: usize) -> Option<Target> {
        let p = &self.players[seat];
        let facing = p.forward();
        let mut closest = match p.equipped() {
            Some(weapon) if weapon.ranged() => return arsenal::aim(self, seat, weapon),
            Some(Supply::Spear) => 2.1,
            Some(weapon) if weapon.weapon() => obstacles::WEAPON_REACH,
            _ => 1.,
        };
        let mut best = None;
        // Compare distances to the *surface*. A boulder's centre is behind
        // its collider, too far to target even when pressed against it.
        let mut consider = |target: Target, pos: Vec2, radius: f32| {
            let delta = pos - p.pos;
            let limit = closest + radius;
            if delta.length_squared() > limit * limit {
                return;
            }
            let distance = delta.length();
            if facing.dot(delta) < distance * 0.62 || self.health(target) == 0 {
                return;
            }
            if matches!(target, Target::Player(_) | Target::Animal(_))
                && !obstacles::reachable(p.pos, pos)
            {
                return;
            }
            closest = (distance - radius).max(0.);
            best = Some(target);
        };
        for (i, other) in self.players.iter().enumerate() {
            if i != seat && self.active(i) {
                consider(Target::Player(i), other.pos, obstacles::RADIUS);
            }
        }
        if !cabin::inside(p.pos) && island::hut_index(p.pos).is_none() {
            for (i, a) in self.animals.iter().enumerate() {
                consider(Target::Animal(i), a.pos, a.kind.radius());
            }
            for (target, center, radius) in obstacles::targets(p.pos) {
                consider(target, center, radius);
            }
        }
        best
    }

    pub(super) fn swing(&mut self, seat: usize) {
        let p = &mut self.players[seat];
        p.stance = Stance::Attacking;
        p.swing += 1;
        if p.swing != IMPACT {
            return;
        }
        let Some(target) = self.attack_target(seat) else {
            scout::noise(self, self.players[seat].pos, 6., SoundKind::Swing);
            return;
        };
        self.players[seat].hit = Some(target);
        self.strike_target(seat, target);
    }

    // Aimed attacks and assisted harvesting pay the same tool wear and share
    // the same finite resource, including when two seats hit it in one tick.
    pub(super) fn strike_target(&mut self, seat: usize, target: Target) {
        let damage = arsenal::impact(self, seat, target);
        let pos = self.players[seat].pos;
        let (task, kind, sound) = match target {
            Target::Player(_) | Target::Animal(_) => return,
            Target::Tree(n) => (Task::Chop(n), Supply::Wood, SoundKind::Chop),
            Target::Rock(n) => (Task::Mine(n), Supply::Stone, SoundKind::MineRock),
        };
        scout::noise(self, pos, 14., sound);
        let hp = self.health(target).saturating_sub(damage);
        Arc::make_mut(&mut self.durability).insert(target, hp);
        let landing = (hp == 0).then(|| self.harvest_drop(seat, task, kind));
        self.workshop.strikes[seat] = Some(Strike {
            tick: self.elapsed_ticks(),
            task,
            from: pos,
            damage,
            landing,
        });
    }
}
