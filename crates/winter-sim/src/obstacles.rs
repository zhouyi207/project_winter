use crate::{cabin, game::*, island};
use bevy::prelude::*;
use std::sync::LazyLock;

pub(super) const RADIUS: f32 = 0.30;
pub(super) const WEAPON_REACH: f32 = 1.35;
pub(super) const TREE_RADIUS: f32 = 0.4;
pub(super) const ROCK_RADIUS: f32 = 1.34;

// The same physical footprints feed Avian and the bot grid. For a wall, axis
// is its local +X in world X/Z; only the cliff rim needs rotated boxes.
#[derive(Clone, Copy)]
pub(super) enum Barrier {
    Round {
        center: Vec2,
        radius: f32,
        target: Option<Target>,
    },
    Wall {
        center: Vec2,
        half: Vec2,
        axis: Vec2,
    },
}

impl Barrier {
    fn round(center: Vec2, radius: f32, target: Option<Target>) -> Self {
        Self::Round {
            center,
            radius,
            target,
        }
    }

    fn wall(center: Vec2, half: Vec2) -> Self {
        Self::Wall {
            center,
            half,
            axis: Vec2::X,
        }
    }

    pub(super) fn bounds(self, margin: f32) -> Rect {
        match self {
            Self::Round { center, radius, .. } => {
                Rect::from_center_half_size(center, Vec2::splat(radius))
            }
            Self::Wall { center, half, axis } => Rect::from_center_half_size(
                center,
                axis.abs() * half.x + axis.perp().abs() * half.y,
            ),
        }
        .inflate(RADIUS + margin)
    }

    pub(super) fn blocks(self, p: Vec2, margin: f32) -> bool {
        let clearance = RADIUS + margin;
        match self {
            Self::Round { center, radius, .. } => {
                p.distance_squared(center) < (radius + clearance).powi(2)
            }
            Self::Wall { center, half, axis } => {
                let d = p - center;
                let local = vec2(d.dot(axis), d.dot(axis.perp()));
                (local.abs() - half).max(Vec2::ZERO).length_squared() < clearance * clearance
            }
        }
    }
}

fn works(map: &island::Island, mut add: impl FnMut(Barrier)) {
    let strip = map.airstrip();
    let rim = map.channel();
    let gate = map.crossing();
    let mut wall = |r: Rect| add(Barrier::wall(r.center(), r.half_size()));
    // Full-depth ice channel, with only the deck omitted from the north bank.
    wall(Rect::new(rim.min.x, rim.min.y, strip.min.x, rim.max.y));
    wall(Rect::new(strip.max.x, rim.min.y, rim.max.x, rim.max.y));
    wall(Rect::new(strip.min.x, strip.max.y, strip.max.x, rim.max.y));
    wall(Rect::new(strip.min.x, rim.min.y, gate.min.x, strip.min.y));
    wall(Rect::new(gate.max.x, rim.min.y, strip.max.x, strip.min.y));
    for rect in map.machinery() {
        wall(rect);
    }
    // Nose north. The feet can pass the wing tips but not the skis or spars.
    add(Barrier::wall(strip.center(), vec2(0.8, 3.75)));
    add(Barrier::wall(
        strip.center() - Vec2::Y * 0.65,
        vec2(4.8, 0.86),
    ));
}

pub(super) fn bridge_gate() -> Barrier {
    let gate = island::bridge_gate();
    Barrier::wall(gate.center(), gate.half_size())
}

pub(super) fn bunker_gate() -> Barrier {
    Barrier::wall(
        island::map().bunker() + Vec2::Y * island::VAULT_HALF.y,
        vec2(island::DOOR_HALF + 0.05, 0.14),
    )
}

fn populate(map: &island::Island, mut add: impl FnMut(Barrier)) {
    for (i, &p) in map.trees.iter().enumerate() {
        add(Barrier::round(p, TREE_RADIUS, Some(Target::Tree(i))));
    }
    for (i, &p) in map.rocks.iter().enumerate() {
        add(Barrier::round(p, ROCK_RADIUS, Some(Target::Rock(i))));
    }
    for p in map.towers {
        add(Barrier::round(p, 1.42, None));
    }
    for p in map.boxes {
        add(Barrier::round(p, 0.58, None));
    }
    add(Barrier::round(FIRE, 0.57, None));
    add(Barrier::wall(map.car, vec2(1.58, 2.46)));
    works(map, &mut add);
    for rect in cabin::walls() {
        add(Barrier::wall(rect.center(), rect.half_size()));
    }
    for (center, half) in map.hut_walls() {
        add(Barrier::wall(center, half));
    }
    // The retained snow above the vault is not a second walkable storey.
    let h = island::VAULT_HALF;
    let bank = island::BANK;
    add(Barrier::wall(
        map.bunker() - Vec2::Y * ((h.y + bank) * 0.5),
        vec2(bank, (bank - h.y) * 0.5),
    ));
    for side in [-1., 1.] {
        add(Barrier::wall(
            map.bunker() + Vec2::X * side * ((h.x + bank) * 0.5),
            vec2((bank - h.x) * 0.5, h.y),
        ));
    }
    add(Barrier::wall(
        map.bunker() - Vec2::Y * 1.44,
        vec2(0.51, 0.34),
    ));
    for room in 0..island::SHELTERS {
        for slot in 0..crate::explore::PER_ROOM {
            let body = crate::explore::furniture(map, room, slot);
            add(Barrier::wall(body.center(), body.half_size()));
        }
    }
    // Overlap the ends of each pair of cliff segments, including the seam.
    let mut start = *map.shore.last().unwrap();
    for &end in &map.shore {
        let edge = end - start;
        add(Barrier::Wall {
            center: (start + end) * 0.5,
            half: vec2(edge.length() * 0.5 + 0.45, 0.45),
            axis: edge.normalize(),
        });
        start = end;
    }
}

// One immutable island per process. Insert in map order so a tie in attack
// distance still resolves exactly as a full scan (players, trees, then rocks).
const CELL: usize = 6;
const WIDTH: usize = (2 * EDGE.x as usize).div_ceil(CELL);
const HEIGHT: usize = (2 * EDGE.y as usize).div_ceil(CELL);

fn cell(p: Vec2) -> UVec2 {
    ((p + EDGE) / CELL as f32)
        .as_uvec2()
        .min(uvec2(WIDTH as u32 - 1, HEIGHT as u32 - 1))
}

struct Obstacles {
    barriers: Vec<Barrier>,
    buckets: Vec<Vec<usize>>,
}

static OBSTACLES: LazyLock<Obstacles> = LazyLock::new(|| {
    let mut barriers = Vec::new();
    let mut buckets = vec![Vec::new(); WIDTH * HEIGHT];
    populate(island::map(), |barrier| {
        // Transfer checks look up each sample point. Attack checks look up
        // the wielder, so include the weapon's reach around harvestable props.
        let margin = match barrier {
            Barrier::Round {
                target: Some(_), ..
            } => WEAPON_REACH,
            _ => 0.,
        };
        // A bear has the widest footprint of the mobile actors.
        let bounds = barrier.bounds(margin.max(crate::wildlife::Species::Bear.radius() - RADIUS));
        let lo = cell(bounds.min);
        let hi = cell(bounds.max);
        for z in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                buckets[z as usize * WIDTH + x as usize].push(barriers.len());
            }
        }
        barriers.push(barrier);
    });
    Obstacles { barriers, buckets }
});

pub(super) fn all() -> &'static [Barrier] {
    &OBSTACLES.barriers
}

fn nearby(p: Vec2) -> impl Iterator<Item = &'static Barrier> {
    let grid = &*OBSTACLES;
    let c = cell(p);
    grid.buckets[c.y as usize * WIDTH + c.x as usize]
        .iter()
        .map(|&i| &grid.barriers[i])
}

pub(super) fn free_at(p: Vec2, radius: f32) -> bool {
    // Wildlife navigation, like the static bot fields, never uses the bridge.
    !bridge_gate().blocks(p, radius - RADIUS) && !nearby(p).any(|b| b.blocks(p, radius - RADIUS))
}

pub(super) fn targets(p: Vec2) -> impl Iterator<Item = (Target, Vec2, f32)> {
    nearby(p).filter_map(|&barrier| match barrier {
        Barrier::Round {
            center,
            radius,
            target: Some(target),
        } => Some((target, center, radius)),
        _ => None,
    })
}

// Transfers and melee hits must stay in the same room, clear of railings,
// trunks and furniture. Use the same four samples as the full collision test.
pub(super) fn reachable(from: Vec2, to: Vec2) -> bool {
    cabin::inside(from) == cabin::inside(to)
        && island::hut_index(from) == island::hut_index(to)
        && (1..=4).all(|i| {
            let sample = from.lerp(to, i as f32 * 0.25);
            !nearby(sample).any(|b| b.blocks(sample, -0.08))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_job_has_a_dry_approach_but_only_the_bridge_leads_to_the_plane() {
        use crate::terrain::{D, W, point};
        let cell = |p: Vec2| {
            let c = (p + EDGE).round().as_uvec2();
            c.y as usize * W + c.x as usize
        };
        for seed in (0..16u32)
            .map(|n| n.wrapping_mul(0x9e37_79b9))
            .chain([7397, u32::MAX])
        {
            let map = island::Island::generate(seed);
            let gate = map.crossing();
            let closed = Barrier::wall(gate.center(), gate.half_size());
            let [_, _, from, to, _] = map.sites;
            assert!(
                map.boxes
                    .iter()
                    .chain(&map.ponds)
                    .all(|&p| !map.channel().inflate(3.).contains(p))
            );
            // Flood the real footprints at one-metre spacing. Keep half a
            // cell of clearance on the edges so no path can jump a thin wall.
            let mut cells = vec![1u8; W * D];
            let mut stamp = |b: Barrier| {
                let rect = b.bounds(0.22);
                let l = (rect.min + EDGE).as_uvec2();
                let h = (rect.max + EDGE).min(EDGE * 2.).as_uvec2();
                for z in l.y as usize..=h.y as usize {
                    for x in l.x as usize..=h.x as usize {
                        if b.blocks(point(x, z), 0.22) {
                            cells[z * W + x] = 0;
                        }
                    }
                }
            };
            populate(&map, |b| {
                for p in map.sites {
                    assert!(!b.blocks(p, 0.), "obstructed job {p} on {seed}");
                }
                for i in 0..=40 {
                    let p = from.lerp(to, i as f32 / 40.);
                    assert!(!b.blocks(p, 0.), "obstructed bridge {p} on {seed}");
                }
                stamp(b);
            });
            stamp(closed);
            let mut stack = vec![cell(HEARTH)];
            while let Some(i) = stack.pop() {
                if cells[i] == 1 {
                    cells[i] = 2;
                    stack.extend([i - 1, i + 1, i - W, i + W]);
                }
            }
            for site in Site::ALL {
                let p = map.sites[site as usize];
                let expected = if site == Site::Plane { 1 } else { 2 };
                assert_eq!(cells[cell(p)], expected, "wrong access to {p} on {seed}");
            }
        }
    }

    #[test]
    fn cell_edges_preserve_transfer_blockers_and_attack_order() {
        for z in 0..=HEIGHT {
            for x in 0..=WIDTH {
                let corner = vec2(x as f32, z as f32) * CELL as f32 - EDGE;
                for offset in [-0.001, 0., 0.001] {
                    let p = corner + offset;
                    let blocked = |b: &Barrier| b.blocks(p, -0.08);
                    assert_eq!(nearby(p).any(blocked), all().iter().any(blocked), "{p}");
                    let radius = crate::wildlife::Species::Bear.radius();
                    assert_eq!(
                        free_at(p, radius),
                        !all()
                            .iter()
                            .chain([&bridge_gate()])
                            .any(|b| b.blocks(p, radius - RADIUS)),
                        "{p}"
                    );
                    let expected = all().iter().filter_map(|&b| match b {
                        Barrier::Round {
                            center,
                            radius,
                            target: Some(t),
                        } if p.distance(center) <= WEAPON_REACH + radius => Some(t),
                        _ => None,
                    });
                    let actual = targets(p).filter_map(|(t, center, radius)| {
                        (p.distance(center) <= WEAPON_REACH + radius).then_some(t)
                    });
                    assert!(actual.eq(expected), "missing or reordered target at {p}");
                }
            }
        }
    }
}
