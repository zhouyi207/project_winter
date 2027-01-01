use crate::{
    game::*,
    island::{self, map},
    obstacles,
};
use bevy::prelude::*;
use std::{collections::VecDeque, sync::Mutex};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Goal {
    Box(usize),
    Tower(usize),
    Home(usize),
    Car,
    Project(Site),
}

impl Goal {
    pub(super) fn position(self) -> Vec2 {
        match self {
            Self::Box(i) => map().boxes[i],
            Self::Tower(i) => map().towers[i],
            Self::Home(i) => crate::cabin::REST[i],
            Self::Car => map().car,
            Self::Project(site) => site.position(),
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Box(i) => i,
            Self::Tower(i) => BOX_COUNT + i,
            Self::Home(i) => BOX_COUNT + map().towers.len() + i,
            Self::Car => BOX_COUNT + map().towers.len() + SEATS,
            Self::Project(site) => Self::Car.index() + 1 + site as usize,
        }
    }
    fn reach(self) -> f32 {
        match self {
            Self::Box(_) => 1.7,
            Self::Tower(_) => 2.5,
            Self::Home(_) => 0.25,
            Self::Car => 3.5,
            Self::Project(_) => Site::REACH - 0.5,
        }
    }
}

// Static half-metre grid. Flood from each target's interaction zone once, so a
// blocked destination (e.g. the centre of the snowcat) is never a waypoint.
const W: usize = EDGE.x as usize * 4 + 1;
const H: usize = EDGE.y as usize * 4 + 1;
fn center(i: usize) -> Vec2 {
    vec2((i % W) as f32, (i / W) as f32) * 0.5 - EDGE
}
fn grid(p: Vec2) -> UVec2 {
    ((p + EDGE) * 2.).round().as_uvec2()
}

fn cell(p: Vec2) -> usize {
    let g = grid(p);
    g.y as usize * W + g.x as usize
}

fn cells(area: Rect) -> impl Iterator<Item = usize> {
    let lo = grid(area.min.max(-EDGE));
    let hi = grid(area.max.min(EDGE));
    (lo.y..=hi.y).flat_map(move |z| (lo.x..=hi.x).map(move |x| z as usize * W + x as usize))
}

// Only reachable cells are expanded. The outer ring stays blocked, so
// every expansion has four valid indices, in steering tie-break order.
fn neighbors(i: usize) -> [usize; 4] {
    [i - 1, i + 1, i - W, i + W]
}

#[derive(Resource)]
pub struct Trails {
    fields: Vec<Vec<u16>>,
    mobile: [Mutex<Path>; SEATS],
    resources: [Vec<Harvest>; 2],
}

// Only the authority builds these. One reverse flood per seat is shared by
// moving escorts, search parties and ad-hoc interaction points. Expand only
// until the bot is reached. The FIFO also lists exactly the cells to reset.
struct Path {
    target: Option<usize>,
    cost: Vec<u16>,
    queue: Vec<usize>,
    cursor: usize,
}

#[derive(Clone, Copy)]
struct Harvest {
    target: Target,
    center: Vec2,
    stand: Vec2,
}

impl Path {
    fn new() -> Self {
        Self {
            target: None,
            cost: vec![u16::MAX; W * H],
            queue: Vec::with_capacity(W * H),
            cursor: 0,
        }
    }

    fn expand(&mut self, start: usize, target: usize, terrain: &[u16]) {
        if self.target != Some(target) {
            for &i in &self.queue {
                self.cost[i] = u16::MAX;
            }
            self.queue.clear();
            self.cost[target] = 0;
            self.queue.push(target);
            self.cursor = 0;
            self.target = Some(target);
        }
        while self.cost[start] == u16::MAX && self.cursor < self.queue.len() {
            let i = self.queue[self.cursor];
            self.cursor += 1;
            for n in neighbors(i) {
                if terrain[n] != u16::MAX && self.cost[n] == u16::MAX {
                    self.cost[n] = self.cost[i] + 1;
                    self.queue.push(n);
                }
            }
        }
    }
}

impl Default for Trails {
    fn default() -> Self {
        // Stamp local footprints instead of scanning the entire forest per
        // grid point. Leave half a cell of steering margin around obstacles.
        const MARGIN: f32 = 0.25;
        let mut free = vec![false; W * H];
        for z in 1..H - 1 {
            for x in 1..W - 1 {
                let i = z * W + x;
                free[i] = island::walkable(center(i));
            }
        }
        for b in obstacles::all() {
            for i in cells(b.bounds(MARGIN)) {
                if b.blocks(center(i), MARGIN) {
                    free[i] = false;
                }
            }
        }
        let mut queue = VecDeque::new();
        let goals = (0..BOX_COUNT)
            .map(Goal::Box)
            .chain((0..map().towers.len()).map(Goal::Tower))
            .chain((0..SEATS).map(Goal::Home))
            .chain([Goal::Car])
            // The airstrip is a cul-de-sac. Its one entrance never shortens
            // another path; bots only select the plane once the gate opens.
            .chain(Site::ALL.map(Goal::Project));
        let mut fields = Vec::with_capacity(goals.size_hint().0);
        for goal in goals {
            let mut cost = vec![u16::MAX; W * H];
            let target = goal.position();
            let reach = goal.reach();
            for i in cells(Rect::from_center_half_size(target, Vec2::splat(reach))) {
                if free[i] && center(i).distance_squared(target) <= reach * reach {
                    queue.push_back(i);
                    cost[i] = 0;
                }
            }
            assert!(
                !queue.is_empty(),
                "no reachable interaction zone for {goal:?}"
            );
            while let Some(i) = queue.pop_front() {
                let distance = cost[i] + 1;
                for next in neighbors(i) {
                    if free[next] && cost[next] == u16::MAX {
                        cost[next] = distance;
                        queue.push_back(next);
                    }
                }
            }
            fields.push(cost);
        }
        // One reachable striking position per node. Keep each material sorted
        // by x so a query can stop at the first column outside its best radius.
        let terrain = &fields[Goal::Home(0).index()];
        let mut resources = [Vec::new(), Vec::new()];
        for &barrier in obstacles::all() {
            let obstacles::Barrier::Round {
                center: point,
                target: Some(target),
                radius,
            } = barrier
            else {
                continue;
            };
            let reach = radius + 0.92;
            let area = Rect::from_center_half_size(point, Vec2::splat(reach));
            if let Some(stand) = cells(area)
                .filter(|&n| terrain[n] != u16::MAX)
                .map(center)
                .filter(|&p| p.distance_squared(point) <= reach * reach)
                .min_by(|a, b| {
                    a.distance_squared(point)
                        .total_cmp(&b.distance_squared(point))
                })
            {
                let slot = usize::from(matches!(target, Target::Rock(_)));
                resources[slot].push(Harvest {
                    target,
                    center: point,
                    stand,
                });
            }
        }
        for nodes in &mut resources {
            nodes.sort_unstable_by(|a, b| a.stand.x.total_cmp(&b.stand.x));
        }
        Self {
            fields,
            mobile: std::array::from_fn(|_| Mutex::new(Path::new())),
            resources,
        }
    }
}

impl Trails {
    pub fn heading(&self, pos: Vec2, goal: Goal) -> Vec2 {
        Self::steer(pos, goal.position(), &self.fields[goal.index()])
    }

    // The home field doubles as the connected component of the half-metre
    // grid: never select an isolated pocket behind a wall or a cliff.
    pub(super) fn toward(&self, i: usize, pos: Vec2, target: Vec2, reach: f32) -> Vec2 {
        let delta = target - pos;
        if delta.length_squared() <= reach.max(1.5).powi(2) && obstacles::reachable(pos, target) {
            return if delta.length_squared() <= reach * reach {
                Vec2::ZERO
            } else {
                delta.normalize_or_zero()
            };
        }
        let terrain = &self.fields[Goal::Home(i).index()];
        let start = cell(pos);
        if terrain[start] == u16::MAX {
            return (center(Self::nearest(pos, terrain)) - pos).normalize_or_zero();
        }
        let end = Self::nearest(target, terrain);
        if end == start {
            return delta.normalize_or_zero();
        }
        let mut path = self.mobile[i].lock().unwrap();
        path.expand(start, end, terrain);
        Self::steer(pos, target, &path.cost)
    }

    pub(super) fn harvest(&self, g: &Game, i: usize, kind: Supply) -> Option<(Vec2, Vec2)> {
        let pos = g.players[i].pos;
        let nodes = &self.resources[usize::from(kind == Supply::Stone)];
        let pivot = nodes.partition_point(|h| h.stand.x < pos.x);
        let mut best = None;
        let mut distance = f32::INFINITY;
        for (mut cursor, step) in [(pivot, 1isize), (pivot.wrapping_sub(1), -1)] {
            while let Some(h) = nodes.get(cursor) {
                let d = pos - h.stand;
                if d.x * d.x >= distance {
                    break;
                }
                if d.length_squared() < distance && g.health(h.target) > 0 {
                    distance = d.length_squared();
                    best = Some((h.stand, h.center));
                }
                cursor = cursor.wrapping_add_signed(step);
            }
        }
        best
    }

    fn nearest(pos: Vec2, field: &[u16]) -> usize {
        let index = cell(pos);
        if field[index] != u16::MAX {
            return index;
        }
        let mut radius = 0.5;
        loop {
            let area = Rect::from_center_half_size(pos, Vec2::splat(radius));
            if let Some(i) = cells(area)
                .filter(|&i| field[i] != u16::MAX)
                .min_by(|&a, &b| {
                    center(a)
                        .distance_squared(pos)
                        .total_cmp(&center(b).distance_squared(pos))
                })
            {
                return i;
            }
            radius *= 2.;
        }
    }

    fn steer(pos: Vec2, target: Vec2, field: &[u16]) -> Vec2 {
        let mut index = cell(pos);
        if field[index] == u16::MAX {
            return (center(Self::nearest(pos, field)) - pos).normalize_or_zero();
        }
        if field[index] == 0 {
            return Vec2::ZERO;
        }
        // Stay in reachable cells through bends, without recasting against
        // every tree. The first cardinal neighbour is always a clear step.
        for _ in 0..3 {
            let Some(next) = neighbors(index)
                .into_iter()
                .filter(|&n| field[n] < field[index])
                .min_by_key(|&n| (center(n).distance_squared(target) * 100.) as u32)
            else {
                break;
            };
            let to = center(next) - pos;
            if (1..8).any(|i| field[cell(pos + to * (i as f32 / 8.))] == u16::MAX) {
                break;
            }
            index = next;
        }
        (center(index) - pos).normalize_or_zero()
    }
}
