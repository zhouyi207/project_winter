use super::*;
use crate::{obstacles, workshop};
use std::f32::consts::FRAC_PI_6;

// A plan borrows no inventory. Removing the stack and changing the ground are
// one transaction, even when the only free space is an existing pile.
pub(super) enum Landing {
    Pile(usize),
    Bare(Vec2),
}

impl Landing {
    pub(super) fn put(self, g: &mut Game, stack: Stack) -> Vec2 {
        let ground = Arc::make_mut(&mut g.ground);
        match self {
            Self::Pile(i) => {
                ground[i].count += stack.count;
                ground[i].pos
            }
            Self::Bare(pos) => {
                ground.push(GroundItem {
                    pos,
                    kind: stack.kind,
                    count: stack.count,
                });
                pos
            }
        }
    }
}

fn radius(kind: Supply) -> f32 {
    match kind {
        Supply::Spear | Supply::Shovel | Supply::Rifle | Supply::Shotgun => 0.78,
        kind if kind.handheld() => 0.58,
        Supply::Wood | Supply::Timber | Supply::Campfire | Supply::Pack => 0.51,
        _ => 0.41,
    }
}

impl Game {
    // The physics gate is dynamic, unlike the island's permanent obstacles.
    pub(super) fn within_reach(&self, from: Vec2, to: Vec2) -> bool {
        let clear = |gate: obstacles::Barrier| {
            (1..=4).all(|n| !gate.blocks(from.lerp(to, n as f32 * 0.25), -0.08))
        };
        reachable(from, to)
            && (self.built(Site::Bridge) || clear(obstacles::bridge_gate()))
            && (self.explore.open || clear(obstacles::bunker_gate()))
    }

    fn pile(&self, stack: Stack, from: Vec2, center: Vec2) -> Option<Landing> {
        if !stack.kind.stackable() {
            return None;
        }
        // Reach is measured from the hand; the struck face only decides
        // which of several accessible piles receives the new material.
        let mut best = f32::INFINITY;
        let mut found = None;
        for (i, other) in self.ground.iter().enumerate() {
            if other.kind != stack.kind || other.count.checked_add(stack.count).is_none() {
                continue;
            }
            let d = center.distance_squared(other.pos);
            if d <= best
                && from.distance_squared(other.pos) <= REACH * REACH
                && self.within_reach(from, other.pos)
            {
                found = Some(Landing::Pile(i));
                best = d;
            }
        }
        found
    }

    fn open_floor(&self, from: Vec2, pos: Vec2, width: f32) -> bool {
        self.within_reach(from, pos)
            && island::walkable(pos)
            && !self.workshop.covered(pos)
            && self
                .fires
                .iter()
                .all(|fire| fire.distance_squared(pos) > (0.42 + width).powi(2))
            && workshop::nodes().iter().enumerate().all(|(i, node)| {
                node.pos.distance_squared(pos) > (0.36 + width).powi(2) || !self.workshop.ripe(i)
            })
    }

    fn clear_landing(&self, from: Vec2, pos: Vec2, width: f32) -> bool {
        self.ground
            .iter()
            .all(|d| d.pos.distance_squared(pos) > (width + radius(d.kind)).powi(2))
            && self.open_floor(from, pos, width)
    }

    fn clear_feet(&self, pos: Vec2) -> bool {
        self.players
            .iter()
            .enumerate()
            .all(|(i, p)| p.pos.distance_squared(pos) >= 0.62 * 0.62 || self.aboard(i))
    }

    // The four camera headings swap ±X and ±Y. Keep a shoulder's width
    // clear on both axes so the pack cannot hide the new pile after a turn.
    fn flanks(&self, from: Vec2, toward: Vec2, width: f32) -> impl Iterator<Item = Vec2> + '_ {
        let corner =
            toward.signum() * (toward.abs() * 1.12).clamp(Vec2::splat(0.92), Vec2::splat(1.12));
        let side = if corner.perp().dot(toward) >= 0. {
            corner.perp()
        } else {
            -corner.perp()
        };
        [corner, side, -side, -corner]
            .into_iter()
            .map(move |v| from + v)
            .filter(move |&pos| self.clear_feet(pos) && self.clear_landing(from, pos, width))
    }

    // Try neighbours before widening the fan. A pile near a wall ends up
    // alongside it, never on the other side or underneath a different item.
    fn fan<'a>(
        &'a self,
        from: Vec2,
        forward: Vec2,
        width: f32,
        radii: &'a [f32],
    ) -> impl Iterator<Item = Vec2> + 'a {
        radii
            .iter()
            .flat_map(move |&r| {
                [0, 2, -2, 1, -1, 3, -3, 4, -4, 5, -5, 6]
                    .into_iter()
                    .map(move |step| {
                        from + forward.rotate(Vec2::from_angle(step as f32 * FRAC_PI_6)) * r
                    })
            })
            .filter(move |&pos| self.clear_feet(pos) && self.clear_landing(from, pos, width))
    }

    // Already-paid loot must stay on this side and within a single pickup.
    // If every normal footprint is occupied, score the gaps between them
    // instead of jumping to a distant ring or stacking everything at the feet.
    fn scatter(&self, from: Vec2, direction: Vec2, width: f32) -> Vec2 {
        if let Some(clear) = self.fan(from, direction, width, &[1.16, 1.61, 0.79]).next() {
            return clear;
        }
        let mut widest = 0.;
        let mut best = from;
        for step in 0..24 {
            let ray = direction.rotate(Vec2::from_angle(step as f32 * FRAC_PI_6 * 0.5));
            for r in [1.63, 1.36, 0.99, 0.67, 0.39] {
                let pos = from + ray * r;
                if !self.open_floor(from, pos, width) {
                    continue;
                }
                let mut gap = self.ground.iter().fold(1.0_f32, |gap, other| {
                    gap.min(other.pos.distance_squared(pos) / (width + radius(other.kind)).powi(2))
                });
                if !self.clear_feet(pos) {
                    gap *= 0.32;
                }
                if gap >= 1. {
                    return pos;
                }
                if gap > widest {
                    widest = gap;
                    best = pos;
                }
            }
        }
        best
    }

    pub(super) fn discard_plan(&self, seat: usize, stack: Stack) -> Option<Landing> {
        let p = &self.players[seat];
        let forward = p.forward();
        self.pile(stack, p.pos, p.pos).or_else(|| {
            if self.ground.len() >= LOOSE_SUPPLIES {
                return None;
            }
            // A neighbouring teammate should be able to take a handoff,
            // even when a fire, a wall or another pile blocks the first arc.
            let partner = (0..SEATS)
                .filter(|&i| i != seat && self.active(i))
                .map(|i| self.players[i].pos)
                .filter(|&q| {
                    p.pos.distance_squared(q) <= REACH * REACH && self.within_reach(p.pos, q)
                })
                .min_by(|a, b| {
                    p.pos
                        .distance_squared(*a)
                        .total_cmp(&p.pos.distance_squared(*b))
                });
            let width = radius(stack.kind);
            // Along a wall a straight toss is better than throwing backwards
            // just to keep the diagonal offset.
            let mut spots = self
                .flanks(p.pos, forward, width)
                .filter(|&pos| (pos - p.pos).dot(forward) > 0.)
                .chain(self.fan(p.pos, forward, width, &[1.12, 1.54, 0.76]));
            let first = spots.next()?;
            let Some(q) = partner else {
                return Some(Landing::Bare(first));
            };
            let shared = std::iter::once(first)
                .chain(spots)
                .find(|&pos| q.distance_squared(pos) <= REACH * REACH && self.within_reach(q, pos));
            Some(Landing::Bare(shared.unwrap_or(first)))
        })
    }

    pub fn can_drop(&self, seat: usize, slot: u8) -> bool {
        self.players[seat]
            .pack
            .get(slot as usize)
            .copied()
            .flatten()
            .is_some_and(|stack| self.discard_plan(seat, stack).is_some())
    }

    pub(crate) fn fire_spot(&self, seat: usize) -> Option<Vec2> {
        let p = &self.players[seat];
        self.fan(p.pos, p.forward(), 0.78, &[1.04]).next()
    }

    pub(crate) fn harvest_drop(&mut self, seat: usize, task: workshop::Task, kind: Supply) -> Vec2 {
        let from = self.players[seat].pos;
        let center = task.position(self);
        let delta = center - from;
        let inward = delta.normalize_or(Vec2::Y);
        let face = center - inward * task.radius();
        let stack = Stack { kind, count: 2 };
        let landing = self.pile(stack, from, face).unwrap_or_else(|| {
            // Kick material off one shoulder of the struck face, not behind
            // the survivor. Mirror the preferred side between outcrops.
            let side = if (face.x + face.y).rem_euclid(2.) < 1. {
                1.
            } else {
                -1.
            };
            let forward = inward * (delta.length() - task.radius() - 0.65).clamp(-0.23, 0.76);
            let sideways = inward.perp() * side;
            let width = radius(kind);
            let pos = self
                .flanks(from, forward + sideways, width)
                .find(|&pos| {
                    pos.distance_squared(center) > (task.radius() + width).powi(2)
                        && (pos - center).dot(inward) < 0.
                })
                .unwrap_or_else(|| self.scatter(from, sideways, width));
            Landing::Bare(pos)
        });
        landing.put(self, stack)
    }

    // A spent projectile or a kill is already paid for. Preserve its exact
    // impact when clear; if crowded, scatter, but never erase the reward.
    pub(crate) fn spill(&mut self, at: Vec2, away: Vec2, stack: Stack) {
        let plan = self.pile(stack, at, at).unwrap_or_else(|| {
            let width = radius(stack.kind);
            if self.clear_landing(at, at, width) {
                Landing::Bare(at)
            } else {
                Landing::Bare(self.scatter(at, away, width))
            }
        });
        plan.put(self, stack);
    }
}
