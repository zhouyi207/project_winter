use crate::game::{BASE, BOX_COUNT, EDGE, HEARTH, Site};
use bevy::prelude::*;
use std::{f32::consts::TAU, sync::OnceLock};

// One immutable world per room. Guests receive its seed before Bevy builds any
// meshes, colliders or path fields; a rematch in the same room keeps the map.
static WORLD: OnceLock<Island> = OnceLock::new();

/// Without an explicit room (e.g. a standalone simulation), use a reproducible island.
pub fn map() -> &'static Island {
    WORLD.get_or_init(|| Island::generate(7397))
}

pub fn select_seed(seed: u32) -> bool {
    WORLD.get_or_init(|| Island::generate(seed)).seed == seed
}

// The four original trail huts retain their indices. The newer outposts
// share the same camera/interaction rooms, with the vault at the end.
pub const SHELTERS: usize = 9;
pub const BUNKER: usize = SHELTERS - 1;
pub const VAULT_HALF: Vec2 = vec2(3.5, 3.);
pub const BANK: f32 = 6.;
pub const DOOR_HALF: f32 = 1.35;

pub struct Island {
    pub seed: u32,
    pub shore: [Vec2; 256],
    pub towers: [Vec2; 3],
    pub car: Vec2,
    /// Operator positions, not model origins, in Site::ALL order.
    pub sites: [Vec2; 5],
    pub huts: [Vec2; 4],
    outposts: [Vec2; SHELTERS - 4],
    pub boxes: [Vec2; BOX_COUNT],
    pub ponds: [Vec2; crate::fishing::PONDS],
    pub trees: Vec<Vec2>,
    pub rocks: Vec<Vec2>,
    routes: Vec<(Vec2, Vec2)>,
}

pub struct Scatter(pub u32);

impl Scatter {
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
        lo + (hi - lo) * ((self.0 >> 8) as f32 / 16777216.)
    }
    pub fn offset(&mut self, radius: f32) -> Vec2 {
        Vec2::from_angle(self.range(0., TAU)) * radius
    }
    fn jitter(&mut self, x: f32, z: f32) -> Vec2 {
        vec2(self.range(-x, x), self.range(-z, z))
    }
}

fn coastline(rng: &mut Scatter) -> [Vec2; 256] {
    // Periodic bands produce broad headlands, smaller coves and a broken rim
    // without disconnected islands or a seam at the positive X axis.
    let mut radius = [0.875; 256];
    for (span, amplitude) in [(32, 0.074), (8, 0.032), (4, 0.014)] {
        let first = rng.range(-amplitude, amplitude);
        let mut a = first;
        let count = radius.len() / span;
        for (i, chunk) in radius.chunks_exact_mut(span).enumerate() {
            let b = if i + 1 == count {
                first
            } else {
                rng.range(-amplitude, amplitude)
            };
            for (k, r) in chunk.iter_mut().enumerate() {
                let t = k as f32 / span as f32;
                *r += (b - a) * t * t * (3. - 2. * t) + a;
            }
            a = b;
        }
    }
    let mut shore: [Vec2; 256] = std::array::from_fn(|i| {
        let angle = i as f32 * TAU / radius.len() as f32;
        Vec2::from_angle(angle) * EDGE * radius[i].min(0.965)
    });
    // Straight quay on the west rim. Keep each vertex on its original ray:
    // clipping and collision both rely on the polar sector index.
    let west = shore[128].x;
    for p in &mut shore[125..=131] {
        *p *= west / p.x;
    }
    shore[128].y = 0.;
    shore
}

impl Island {
    pub(crate) fn generate(seed: u32) -> Self {
        let mut rng = Scatter(seed);
        let shore = coastline(&mut rng);
        // Separate sectors keep every relay, service yard and warming hut on
        // land even on the most deeply indented coastline. Align pads to snow.
        let mut site = |x, z, dx, dz| (vec2(x, z) + rng.jitter(dx, dz)).round();
        let towers = [
            site(-43., -24., 7., 6.),
            site(38., -26., 8., 5.),
            site(40., 24., 7., 6.),
        ];
        let car = site(-9., 39., 6., 5.);
        let huts = [
            site(-57., 1., 5., 6.),
            site(1., -43., 10., 3.),
            site(59., -1., 4., 6.),
            site(-42., 28., 6., 5.),
        ];
        // Do not advance the original scatter stream for the new works.
        let mut works = Scatter(seed ^ 0x2973_d651);
        let generator = (vec2(-21., 11.) + works.jitter(3., 2.)).round();
        let runway = (vec2(14., 28.) + works.jitter(1., 1.)).round();
        let mut map = Self {
            seed,
            shore,
            towers,
            car,
            sites: [
                generator,
                vec2(7., -10.),
                runway - Vec2::Y * 15.,
                runway - Vec2::Y * 5.5,
                shore[128] + Vec2::X * 2.5,
            ],
            huts,
            outposts: [
                (vec2(-21., -25.) + works.jitter(2., 2.)).round(),
                (vec2(19., -29.) + works.jitter(2., 2.)).round(),
                (vec2(-21., 25.) + works.jitter(2., 2.)).round(),
                (vec2(35., 40.) + works.jitter(2., 1.)).round(),
                vec2(37., -1.),
            ],
            boxes: [Vec2::ZERO; BOX_COUNT],
            ponds: [Vec2::ZERO; crate::fishing::PONDS],
            trees: vec![vec2(-8., -5.), vec2(-9., -7.)],
            rocks: vec![vec2(-7.8, 5.7), vec2(4.8, 7.), vec2(7.6, -5.35)],
            routes: Vec::with_capacity(24),
        };
        map.trails(&mut rng);
        map.supplies(&mut rng);
        map.forest(&mut rng);
        map
    }

    /// Physical footprints, with both control panels facing south.
    pub fn machinery(&self) -> [Rect; 2] {
        [Site::Generator, Site::Radio].map(|site| {
            let half = if site == Site::Generator {
                vec2(1.7, 1.)
            } else {
                vec2(0.8, 0.6)
            };
            Rect::from_center_half_size(self.sites[site as usize] - Vec2::Y * 2., half)
        })
    }

    pub fn airstrip(&self) -> Rect {
        let center = self.sites[Site::Plane as usize] + Vec2::Y * 5.5;
        Rect::from_center_half_size(center, vec2(6., 8.))
    }

    /// Outer rim of the cut through the ice. Both rims follow metre cells.
    pub fn channel(&self) -> Rect {
        Rect::from_center_half_size(self.airstrip().center(), vec2(10., 13.))
    }

    pub(super) fn crossing(&self) -> Rect {
        let runway = self.airstrip();
        let x = runway.center().x;
        Rect::new(x - 1.6, self.channel().min.y, x + 1.6, runway.min.y)
    }

    pub fn quay(&self) -> Vec2 {
        self.shore[128]
    }

    pub fn shelters(&self) -> impl Iterator<Item = Vec2> + '_ {
        self.huts.iter().chain(&self.outposts).copied()
    }

    pub fn bunker(&self) -> Vec2 {
        self.outposts[BUNKER - self.huts.len()]
    }

    pub(super) fn hut_walls(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let door = self.bunker() + Vec2::Y * VAULT_HALF.y;
        let half = vec2((VAULT_HALF.x - DOOR_HALF) * 0.5, 0.14);
        let side = Vec2::X * (DOOR_HALF + half.x);
        self.shelters()
            .enumerate()
            .flat_map(|(i, p)| {
                let h = room_half(i);
                [
                    (p - Vec2::X * h.x, vec2(0.12, h.y + 0.12)),
                    (p + Vec2::X * h.x, vec2(0.12, h.y + 0.12)),
                    (p - Vec2::Y * h.y, vec2(h.x + 0.1, 0.12)),
                ]
            })
            .chain([(door - side, half), (door + side, half)])
    }

    // Each ray in normalised map space crosses exactly one edge. The sign is
    // exact for the polygon used by physics; near it the value is in metres.
    fn inland(&self, p: Vec2) -> f32 {
        let uv = p / EDGE;
        let turn = uv.y.atan2(uv.x).rem_euclid(TAU);
        let i = (turn * (self.shore.len() as f32 / TAU)) as usize % self.shore.len();
        let a = self.shore[i];
        let edge = self.shore[(i + 1) % self.shore.len()] - a;
        edge.perp_dot(p - a) / edge.length()
    }

    pub fn paths(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        self.routes.iter().copied()
    }

    fn trails(&mut self, rng: &mut Scatter) {
        let west = vec2(-12., -0.5);
        let east = vec2(11., -1.);
        let entrance = |i: usize| self.huts[i] + Vec2::Y * 1.8;
        self.routes
            .extend([(HEARTH, west), (HEARTH, east), (east, vec2(10., -17.))]);
        for (from, to) in [
            (west, self.towers[0]),
            (east, self.towers[1]),
            (east, self.towers[2]),
            (HEARTH, self.car),
            (west, entrance(0)),
            (vec2(10., -17.), entrance(1)),
            (east, entrance(2)),
            (west, entrance(3)),
        ] {
            let mut mid = from.lerp(to, 0.5) + rng.jitter(3., 3.);
            // Route the eastern relay trail around the north-east bank.
            if to == self.towers[2] {
                mid = vec2(self.channel().max.x + 4., self.channel().min.y - 4.);
            } else if to == entrance(3) {
                mid = vec2(-30., 4.);
            }
            self.routes.extend([(from, mid), (mid, to)]);
        }
        let [generator, radio, bridge, _, boat] = self.sites;
        let bend = generator + vec2(5., 1.);
        self.routes.extend([
            (west, bend),
            (bend, generator),
            (vec2(11., -8.), radio),
            (east, bridge),
            (entrance(0), boat),
            (west, self.outposts[0] + Vec2::Y * 2.),
            (vec2(10., -17.), self.outposts[1] + Vec2::Y * 2.),
            (generator, self.outposts[2] + Vec2::Y * 2.),
            (self.towers[2], self.outposts[3] + Vec2::Y * 2.),
            (east, self.bunker() + Vec2::Y * 5.),
        ]);
    }

    fn clearance(&self, p: Vec2) -> bool {
        (p - BASE).abs().cmpgt(vec2(8., 7.)).any()
            && p.distance_squared(HEARTH) > 8.5 * 8.5
            && p.distance_squared(self.car) > 7. * 7.
            && (p.y <= self.car.y || (p.x - self.car.x).abs() >= 3.2)
            && !self.channel().inflate(4.).contains(p)
            && self
                .sites
                .iter()
                .all(|&s| p.distance_squared(s) > 5.5 * 5.5)
            && self
                .towers
                .iter()
                .all(|t| p.distance_squared(*t) > 5.5 * 5.5)
            && self.shelters().all(|h| p.distance_squared(h) > 6. * 6.)
            && p.distance_squared(self.bunker()) > 10.5 * 10.5
    }

    fn supplies(&mut self, rng: &mut Scatter) {
        // A jittered lattice gives a guaranteed minimum separation. Take the
        // closest unused shelf for each route, then fill the outlying sectors.
        let mut sites = Vec::new();
        for z in -6..=6 {
            for x in -8..=8 {
                let p = (vec2(x as f32, z as f32) * 10. + rng.jitter(1.5, 1.5)).round();
                if self.inland(p) > 4.
                    && self.clearance(p)
                    && p.length_squared() > 14. * 14.
                    && self
                        .towers
                        .iter()
                        .chain(&self.huts)
                        .chain(&self.outposts)
                        .all(|q| q.distance_squared(p) >= 9. * 9.)
                    && p.distance_squared(self.car) >= 10. * 10.
                {
                    sites.push(p);
                }
            }
        }
        self.boxes[0] = vec2(-5.5, 2.);
        self.boxes[1] = vec2(5.5, 2.);
        let goals = self
            .towers
            .into_iter()
            .flat_map(|t| [t * 0.48, t * 0.82])
            .chain(self.huts.map(|h| h + vec2(4., 7.)))
            .chain([
                self.car * 0.64,
                vec2(-64., -20.),
                vec2(61., 26.),
                vec2(25., 46.),
                vec2(-26., 46.),
                vec2(25., -44.),
            ]);
        for (slot, target) in self.boxes[2..].iter_mut().zip(goals) {
            let (index, _) = sites
                .iter()
                .enumerate()
                .min_by_key(|(_, p)| p.distance_squared(target) as u32)
                .unwrap();
            *slot = sites.swap_remove(index);
        }

        // The first fishing flag is visible from spawn. The remaining sites
        // share the supply lattice, so they never overlap a cache or a hut.
        self.ponds[0] = vec2(0., 6.);
        for (slot, target) in self.ponds[1..].iter_mut().zip([
            vec2(-28., -8.),
            vec2(15., -31.),
            vec2(31., 13.),
            vec2(-21., 26.),
            vec2(-54., 16.),
        ]) {
            let index = (0..sites.len())
                .min_by_key(|&i| sites[i].distance_squared(target) as u32)
                .unwrap();
            *slot = sites.swap_remove(index);
        }
    }

    fn forest(&mut self, rng: &mut Scatter) {
        // Broad groves separated by meadows; the same clearings serve the
        // snow trails, interaction radii and the approach to every shelter.
        let groves: [Vec2; 22] = std::array::from_fn(|_| rng.jitter(72., 52.));
        for z in -17..=17 {
            for x in -23..=23 {
                let p = vec2(x as f32, z as f32) * 4. + rng.jitter(1.45, 1.45);
                if self.inland(p) < 2.7
                    || !self.clearance(p)
                    || self.boxes.iter().any(|b| b.distance_squared(p) < 3.8 * 3.8)
                    || self.paths().any(|(a, b)| {
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
                        p.distance_squared(a + d * t) < 2.65 * 2.65
                    })
                {
                    continue;
                }
                let grove = groves.iter().any(|c| c.distance_squared(p) < 12. * 12.);
                let roll = rng.range(0., 1.);
                if self.ponds.iter().any(|q| q.distance_squared(p) < 4.5 * 4.5) {
                    continue;
                }
                if roll < 0.085 {
                    if self.rocks.iter().all(|r| r.distance_squared(p) > 4.5 * 4.5)
                        && self.trees.iter().all(|t| t.distance_squared(p) > 3.5 * 3.5)
                    {
                        self.rocks.push(p);
                    }
                } else if roll < if grove { 0.67 } else { 0.275 }
                    && self.rocks.iter().all(|r| r.distance_squared(p) > 3.5 * 3.5)
                    && self
                        .trees
                        .iter()
                        .all(|t| t.distance_squared(p) > 2.45 * 2.45)
                {
                    self.trees.push(p);
                }
            }
        }
    }
}

/// The removable part of the channel barrier. Static bot fields keep it closed.
pub fn bridge_gate() -> Rect {
    map().crossing()
}

pub fn inland(p: Vec2) -> f32 {
    map().inland(p)
}

pub fn walkable(p: Vec2) -> bool {
    let map = map();
    (!map.channel().contains(p) || map.airstrip().contains(p) || map.crossing().contains(p))
        && map.inland(p) >= 0.4
}

pub fn room_half(i: usize) -> Vec2 {
    if i == BUNKER {
        VAULT_HALF
    } else {
        vec2(2.4, 1.68)
    }
}

pub fn hut_index(p: Vec2) -> Option<usize> {
    map()
        .shelters()
        .enumerate()
        .position(|(i, c)| (p - c).abs().cmplt(room_half(i)).all())
}

pub fn hut_at(p: Vec2) -> Option<Vec2> {
    let map = map();
    hut_index(p).and_then(|i| map.shelters().nth(i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_seed_replays_the_coast_routes_and_encounters() {
        let map = Island::generate(0);
        let replay = Island::generate(0);
        assert_eq!(map.shore, replay.shore);
        assert_eq!(map.sites, replay.sites);
        assert_eq!(map.routes, replay.routes);
        assert_eq!(map.trees, replay.trees);
        assert_eq!(map.rocks, replay.rocks);
        assert_eq!(map.boxes, replay.boxes);
        let other = Island::generate(1);
        assert_ne!(map.shore, other.shore);
        assert_ne!(map.huts, other.huts);
        assert_ne!(map.towers, other.towers);
        assert_ne!(map.car, other.car);
        assert_ne!(map.sites, other.sites);
        assert_ne!(map.boxes, other.boxes);
        assert_ne!(map.trees, other.trees);
        assert_ne!(map.rocks, other.rocks);
    }

    #[test]
    fn every_sector_has_a_closed_rim_and_dry_approaches() {
        for seed in [0, 1, 7397, 527891, u32::MAX] {
            let map = Island::generate(seed);
            let mut a = *map.shore.last().unwrap();
            for b in map.shore {
                let mid = a.midpoint(b);
                assert!(map.inland(mid).abs() < 0.001);
                assert!(map.inland(mid * 0.95) > 0.4);
                assert!(map.inland(mid * 1.05) < 0.);
                assert!(mid.length() > 50.);
                a = b;
            }
            for (center, radius) in map
                .huts
                .map(|p| (p, 4.))
                .into_iter()
                .chain(map.towers.map(|p| (p, 3.5)))
                .chain([(map.car, 5.)])
                .chain(map.boxes.map(|p| (p, 2.)))
                .chain(map.ponds.map(|p| (p, 2.25)))
            {
                for i in 0..16 {
                    let p = center + Vec2::from_angle(i as f32 * TAU / 16.) * radius;
                    assert!(
                        map.inland(p) > 0.75,
                        "shore cuts into site {center} at seed {seed}"
                    );
                }
                assert!(map.trees.iter().all(|p| p.distance(center) > radius + 0.7));
                assert!(map.rocks.iter().all(|p| p.distance(center) > radius + 1.64));
            }
        }
    }
}
