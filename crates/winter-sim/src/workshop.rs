use crate::{cabin, clock::HZ, game::*, island, obstacles, scout::SoundKind};
use Supply::*;
use bevy::prelude::{Vec2, vec2};
use serde::{Deserialize, Serialize};
use std::{f32::consts::TAU, sync::LazyLock};

const NODES: usize = 32;
pub const STORAGE: usize = 8;
const POCKETS: usize = 3;
pub const LIMIT: usize = 10;
pub const STAND_RADIUS: f32 = 6.;
const REACH: f32 = 2.4;

// A guest can skip the exact contact tick. Retain only one short-lived
// confirmation per seat, never an event history on every tree or ground item.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Strike {
    pub tick: u64,
    pub task: Task,
    pub from: Vec2,
    pub damage: u16,
    pub landing: Option<Vec2>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Transfer {
    pub tick: u64,
    pub hand: Vec2,
    pub kind: Supply,
    pub ground: Vec2,
    pub pickup: bool,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct State {
    recovery: [u8; NODES],
    pub strikes: [Option<Strike>; SEATS],
    pub transfers: [Option<Transfer>; SEATS],
    pub buildings: [Option<Building>; LIMIT],
    serial: u16,
    // One permanent locker at the station; two independent portable boxes.
    chests: [Chest; 3],
    pub pockets: [Option<[Option<Stack>; POCKETS]>; SEATS],
    private: [bool; SEATS],
    pub group: [Group; SEATS],
    message: [Option<(Feedback, u8)>; SEATS],
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Chest {
    pub id: u16,
    pub slots: [Option<Stack>; STORAGE],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Container {
    Shared(u16),
    Pocket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Browse(Group),
    Make(Group, u8),
    Stow(Container, u8, Stack),
    Take(Container, u8, Stack),
    Destination(Container),
    Sort,
    Build(Kind),
    Dismantle(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Feedback {
    Bench,
    Heat,
    Materials,
    Full,
    Far,
    Changed,
    Expanded,
    Already,
    Packed,
    Taken,
    Sorted,
    Made,
    Built,
    Removed,
    Blocked,
    Outdoors,
    Limit,
    NoBox,
    NotEmpty,
    Busy,
}

impl Feedback {
    pub fn text(self) -> &'static str {
        match self {
            Self::Bench => "需要工作台",
            Self::Heat => "靠近火源或工作台",
            Self::Materials => "随身材料不足",
            Self::Full => "背包已满",
            Self::Far => "距离太远",
            Self::Changed => "物品已变动，请重选",
            Self::Expanded => "侧袋 +3 格",
            Self::Already => "已有侧袋",
            Self::Packed => "已存入",
            Self::Taken => "已取出",
            Self::Sorted => "已整理",
            Self::Made => "已制成",
            Self::Built => "已搭好",
            Self::Removed => "已拆除",
            Self::Blocked => "前方受阻，换个方向",
            Self::Outdoors => "需要户外平地",
            Self::Limit => "营地已满",
            Self::NoBox => "储物空间已满",
            Self::NotEmpty => "先清空箱子",
            Self::Busy => "先放下重物",
        }
    }
}

pub(super) fn setup(g: &mut Game, seed: u32) {
    let locker = &mut g.workshop.chests[0].slots;
    locker[0] = Some(Stack {
        kind: Cloth,
        count: 2,
    });
    locker[1] = Some(Stack {
        kind: Scrap,
        count: 2,
    });
    locker[2] = Some(Stack::one([Leather, Herb, Fuel][seed as usize % 3]));
}

pub(super) fn tick(g: &mut Game) {
    let state = &mut g.workshop;
    for hit in &mut state.strikes {
        if hit.is_some_and(|hit| g.clock.ticks - hit.tick >= HZ) {
            *hit = None;
        }
    }
    for transfer in &mut state.transfers {
        if transfer.is_some_and(|t| g.clock.ticks - t.tick >= HZ) {
            *transfer = None;
        }
    }
    for message in &mut state.message {
        if let Some((_, left)) = message {
            *left -= 1;
            if *left == 0 {
                *message = None;
            }
        }
    }
    if !g.clock.ticks.is_multiple_of(HZ) {
        return;
    }
    for timer in &mut state.recovery {
        *timer = timer.saturating_sub(1);
    }
    for slot in &mut state.buildings {
        // Permanent lockers never time out with a teammate's possessions inside.
        if let Some(building) = slot
            && building.seconds > 0
        {
            building.seconds -= 1;
            if building.seconds == 0 {
                *slot = None;
            }
        }
    }
}

impl State {
    pub fn message(&self, i: usize) -> Option<&'static str> {
        self.message[i].map(|(notice, _)| notice.text())
    }

    fn notify(&mut self, i: usize, response: Feedback) {
        self.message[i] = Some((response, (HZ * 3) as u8));
    }

    pub(crate) fn covered(&self, pos: Vec2) -> bool {
        self.buildings.iter().flatten().any(|b| {
            let s = b.site;
            s.kind != Kind::Bridge && s.local(pos).abs().cmple(s.kind.half() + 0.26).all()
        })
    }

    pub fn ripe(&self, index: usize) -> bool {
        self.recovery.get(index) == Some(&0)
    }
}

pub struct Node {
    pub pos: Vec2,
    pub kind: Supply,
}

// Only regrowth timers travel over the wire. Keep every hold-F circle clear
// of the original jobs, even when the map seed moves a crate onto a ring.
pub fn nodes() -> &'static [Node] {
    static PATCHES: LazyLock<Vec<Node>> = LazyLock::new(|| {
        let map = island::map();
        let mut patches = Vec::<Node>::with_capacity(NODES);
        let mut rng = island::Scatter(map.seed ^ 0x5dc7_b94a);
        for radius in [9., 18., 30., 45.] {
            let start = rng.range(0., TAU);
            for (n, kind) in [Herb, Leather, Berry, Scrap, Ore, Cloth, Wood, Stone]
                .into_iter()
                .enumerate()
            {
                for step in 0..48 {
                    let angle = start + TAU * (n * 6 + step) as f32 / 48.;
                    let pos = Vec2::from_angle(angle) * radius;
                    if pos.distance_squared(BASE) < 8.5 * 8.5
                        || map.channel().inflate(2.).contains(pos)
                        || !island::walkable(pos)
                        || !obstacles::free_at(pos, 0.8)
                        || map.car.distance_squared(pos) < 6. * 6.
                        || map.huts.iter().any(|h| h.distance_squared(pos) < 6. * 6.)
                        || map.towers.iter().any(|t| t.distance_squared(pos) < 5. * 5.)
                        || map
                            .sites
                            .iter()
                            .chain(&map.boxes)
                            .chain(&map.ponds)
                            .any(|v| v.distance_squared(pos) < 4. * 4.)
                        || patches
                            .iter()
                            .any(|q| q.pos.distance_squared(pos) < 3.5 * 3.5)
                    {
                        continue;
                    }
                    patches.push(Node { pos, kind });
                    break;
                }
            }
        }
        patches
    });
    &PATCHES
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Gather(u8),
    Chop(usize),
    Mine(usize),
}

impl Task {
    pub fn radius(self) -> f32 {
        match self {
            Self::Chop(_) => obstacles::TREE_RADIUS,
            Self::Mine(_) => obstacles::ROCK_RADIUS,
            Self::Gather(_) => 0.,
        }
    }

    pub fn position(self, _: &Game) -> Vec2 {
        match self {
            Self::Gather(n) => nodes()[n as usize].pos,
            Self::Chop(n) => island::map().trees[n],
            Self::Mine(n) => island::map().rocks[n],
        }
    }

    pub fn seconds(self) -> f32 {
        match self {
            Self::Gather(_) => 1.1,
            Self::Chop(_) | Self::Mine(_) => 0.7,
        }
    }

    pub fn label(self) -> &'static str {
        let index = match self {
            Self::Chop(_) => return "伐木",
            Self::Mine(_) => return "采石",
            Self::Gather(n) => n,
        };
        match nodes()[index as usize].kind {
            Herb => "采草药",
            Berry => "摘浆果",
            Leather => "收皮革",
            Ore => "挖铁矿",
            Scrap => "拆废料",
            Cloth => "收布料",
            Wood => "捡树枝",
            _ => "捡石料",
        }
    }
}

fn harvest(p: &Person, kind: Supply) -> Stack {
    let bonus = matches!(
        (p.equipped(), kind),
        (Some(Pickaxe), Ore | Stone) | (Some(Axe), Wood) | (Some(Knife), Leather | Cloth)
    );
    Stack {
        kind,
        count: 2 + u16::from(bonus),
    }
}

pub(super) fn prompt(g: &Game, i: usize) -> Option<Interaction> {
    if !g.humans[i] || g.indoors(i) || g.quest.carrying(i) {
        return None;
    }
    let p = &g.players[i];
    let (index, node) = nodes().iter().enumerate().find(|(n, q)| {
        p.pos.distance_squared(q.pos) <= 1.6 * 1.6
            && g.workshop.ripe(*n)
            && obstacles::reachable(p.pos, q.pos)
    })?;
    let stack = harvest(p, node.kind);
    Some(if p.can_fit(stack.kind, stack.count) {
        Interaction::Work(Action::Workshop(Task::Gather(index as u8)))
    } else {
        Interaction::Notice("背包已满")
    })
}

// Deliberately last in interaction priority: a tree by the door must never
// take a rescue, repair, pickup or inspection away from its usual key.
pub(super) fn tool_prompt(g: &Game, i: usize) -> Option<Interaction> {
    let p = &g.players[i];
    let tool = p.equipped()?;
    if !matches!(tool, Axe | Pickaxe) || !g.humans[i] || g.indoors(i) || g.quest.carrying(i) {
        return None;
    }
    let mut closest = obstacles::WEAPON_REACH;
    let mut selected = None;
    for (target, center, radius) in obstacles::targets(p.pos) {
        let task = match (target, tool) {
            (Target::Tree(n), Axe) => Task::Chop(n),
            (Target::Rock(n), Pickaxe) => Task::Mine(n),
            _ => continue,
        };
        let delta = center - p.pos;
        if delta.length_squared() > (closest + radius).powi(2) || g.health(target) == 0 {
            continue;
        }
        // Test the accessible side, not the centre inside the solid collider.
        let distance = delta.length();
        let stand = center - delta.normalize_or_zero() * (radius + obstacles::RADIUS);
        if obstacles::reachable(p.pos, stand) {
            selected = Some(task);
            closest = (distance - radius).max(0.);
        }
    }
    let task = selected?;
    Some(if g.arsenal.kits[i].durability(tool) == 0 {
        Interaction::Notice("工具损坏 · 用废料在战备页修复")
    } else {
        Interaction::Work(Action::Workshop(task))
    })
}

pub(super) fn finish(g: &mut Game, i: usize, task: Task) {
    let target = match task {
        Task::Gather(n) => {
            if prompt(g, i) != Some(Interaction::Work(Action::Workshop(task))) {
                return;
            }
            let stack = harvest(&g.players[i], nodes()[n as usize].kind);
            if g.players[i].store_stack(stack) {
                g.workshop.recovery[n as usize] = 90;
                g.workshop.strikes[i] = Some(Strike {
                    tick: g.elapsed_ticks(),
                    task,
                    from: g.players[i].pos,
                    damage: 0,
                    landing: None,
                });
                let cue = match stack.kind {
                    Wood => SoundKind::Chop,
                    Stone | Ore => SoundKind::MineRock,
                    Scrap => SoundKind::Repair,
                    _ => SoundKind::Gather,
                };
                g.scout.feedback(i, cue);
            }
            return;
        }
        Task::Chop(n) => Target::Tree(n),
        Task::Mine(n) => Target::Rock(n),
    };
    // The simulation resolved this exact target on the settling tick. Keep
    // the action latched between swings so it cannot roll into another job.
    g.strike_target(i, target);
    if g.health(target) > 0 {
        g.players[i].interacted = false;
        g.players[i].action = Some(Action::Workshop(task));
    }
}

pub const YARD: Vec2 = vec2(3.8, -1.65);

pub fn benches() -> impl Iterator<Item = Vec2> {
    std::iter::once(YARD).chain(
        island::map()
            .huts
            .iter()
            .take(4)
            .map(|&pos| pos + vec2(1.45, 3.2)),
    )
}

fn close(from: Vec2, pos: Vec2) -> bool {
    from.distance_squared(pos) <= REACH * REACH && obstacles::reachable(from, pos)
}

pub fn at_bench(p: Vec2) -> bool {
    cabin::inside(p) || benches().any(|b| close(p, b))
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Group {
    #[default]
    Materials,
    Care,
    Gear,
}

#[derive(Clone, Copy)]
pub enum Facility {
    Hand,
    Bench,
    Furnace,
    Rack,
    Stove,
    Medical,
}

pub type Cost = &'static [(Supply, u16)];

pub struct Recipe {
    pub facility: Facility,
    pub output: Stack,
    pub cost: Cost,
}

const fn recipe(facility: Facility, kind: Supply, count: u16, cost: Cost) -> Recipe {
    Recipe {
        facility,
        output: Stack { kind, count },
        cost,
    }
}

impl Group {
    pub fn recipes(self) -> &'static [Recipe] {
        use Facility::*;
        const MATERIALS: &[Recipe] = &[
            recipe(Bench, Timber, 3, &[(Wood, 2)]),
            recipe(Furnace, Metal, 2, &[(Ore, 2), (Wood, 1)]),
            recipe(Furnace, Metal, 1, &[(Scrap, 2)]),
            recipe(Bench, Wire, 2, &[(Metal, 1)]),
            recipe(Furnace, Fuel, 2, &[(Wood, 2), (Berry, 1)]),
            recipe(Bench, Cloth, 2, &[(Herb, 2)]),
            recipe(Bench, Cell, 1, &[(Wire, 2), (Metal, 2), (Fuel, 1)]),
            recipe(Bench, Pack, 1, &[(Leather, 2), (Cloth, 2)]),
            recipe(Bench, Radio, 1, &[(Metal, 1), (Wire, 2), (Scrap, 1)]),
        ];
        const CARE: &[Recipe] = &[
            recipe(Rack, Jerky, 2, &[(Meat, 1)]),
            recipe(Stove, Meal, 1, &[(Berry, 2), (Fish, 1)]),
            recipe(Stove, Steak, 1, &[(Meat, 1)]),
            recipe(Stove, Grilled, 1, &[(Fish, 1)]),
            recipe(Hand, Bandage, 1, &[(Cloth, 1)]),
            recipe(Hand, Splint, 1, &[(Wood, 1), (Cloth, 1)]),
            recipe(Medical, Bandage, 3, &[(Herb, 1), (Cloth, 1)]),
            recipe(Medical, Antidote, 2, &[(Herb, 2), (Berry, 1)]),
            recipe(Hand, Bait, 1, &[(Meat, 1), (Herb, 1)]),
        ];
        const GEAR: &[Recipe] = &[
            recipe(Hand, Arrow, 5, &[(Wood, 1), (Stone, 1)]),
            recipe(Bench, Ammo, 4, &[(Metal, 1), (Fuel, 1)]),
            recipe(Hand, Spear, 1, &[(Wood, 2), (Stone, 1)]),
            recipe(Bench, Bow, 1, &[(Timber, 1), (Leather, 1)]),
            recipe(Bench, Crossbow, 1, &[(Timber, 2), (Wire, 2), (Metal, 1)]),
            recipe(Bench, Pistol, 1, &[(Metal, 3), (Scrap, 2)]),
            recipe(Bench, Rifle, 1, &[(Metal, 4), (Timber, 2), (Scrap, 2)]),
            recipe(Bench, Shotgun, 1, &[(Metal, 4), (Timber, 1), (Wire, 2)]),
            recipe(Bench, Trap, 1, &[(Metal, 1), (Wire, 1)]),
            recipe(Bench, Alarm, 1, &[(Wire, 1), (Scrap, 1)]),
            recipe(Bench, Mine, 1, &[(Metal, 2), (Wire, 1), (Fuel, 1)]),
            recipe(Hand, Smoke, 1, &[(Cloth, 1), (Fuel, 1)]),
            recipe(Hand, Flare, 1, &[(Wood, 1), (Fuel, 1)]),
        ];
        match self {
            Self::Materials => MATERIALS,
            Self::Care => CARE,
            Self::Gear => GEAR,
        }
    }
}

// Never count a torch in the hand: consume() only spends main bag slots.
fn enough(p: &Person, cost: Cost) -> Result<(), Feedback> {
    for &(kind, count) in cost {
        let available: u16 = p.pack[..EQUIPPED as usize]
            .iter()
            .flatten()
            .filter(|s| s.kind == kind)
            .map(|s| s.count)
            .sum();
        if available < count {
            return Err(Feedback::Materials);
        }
    }
    Ok(())
}

fn pay(p: &mut Person, cost: Cost) {
    for &(kind, count) in cost {
        p.consume(kind, count);
    }
}

impl Recipe {
    pub fn available(&self, g: &Game, i: usize) -> Result<(), Feedback> {
        let p = &g.players[i];
        match self.facility {
            Facility::Hand => (),
            _ if at_bench(p.pos) => (),
            Facility::Stove if g.fire_in_reach(p.pos).is_some() => (),
            Facility::Stove => return Err(Feedback::Heat),
            _ => return Err(Feedback::Bench),
        }
        enough(p, self.cost)?;
        let out = self.output;
        // Recipes with a full pack can spend a stack to make room. The same
        // exception must not permit overflowing an existing output stack.
        if !p.can_fit(out.kind, out.count)
            && (out.kind.stackable() && p.has(out.kind)
                || !self.cost.iter().any(|&(kind, n)| p.count(kind) == n))
        {
            return Err(Feedback::Full);
        }
        Ok(())
    }
}

pub(super) fn expand(g: &mut Game, i: usize, index: u8) {
    if index >= EQUIPPED || g.players[i].slot(index) != Some(Pack) {
        return;
    }
    let result = if g.workshop.pockets[i].is_some() {
        Feedback::Already
    } else {
        g.players[i].remove(index);
        g.workshop.pockets[i] = Some([None; POCKETS]);
        Feedback::Expanded
    };
    notify(g, i, result);
}

pub fn chest(g: &Game, i: usize) -> Option<&Chest> {
    storage(g, i).map(|(chest, _)| chest)
}

// The journal can reach station stock anywhere indoors. In-world interaction
// is local to the back table, the yard workbench or a constructed chest.
pub(super) fn locker(g: &Game, i: usize) -> Option<(&Chest, Vec2)> {
    if !g.humans[i] || g.quest.carrying(i) {
        return None;
    }
    let (chest, point) = storage(g, i)?;
    (g.players[i].pos.distance_squared(point) <= REACH * REACH).then_some((chest, point))
}

fn storage(g: &Game, i: usize) -> Option<(&Chest, Vec2)> {
    let pos = g.players[i].pos;
    if cabin::inside(pos) {
        let drawer = BASE + vec2(-0.915 * cabin::SCALE.x, -1.37 * cabin::SCALE.z);
        return Some((&g.workshop.chests[0], drawer));
    }
    if close(pos, YARD) {
        return Some((&g.workshop.chests[0], YARD));
    }
    let building = g
        .workshop
        .buildings
        .iter()
        .flatten()
        .filter(|b| b.site.kind == Kind::Chest && close(pos, b.site.pos))
        .min_by(|a, b| {
            pos.distance_squared(a.site.pos)
                .total_cmp(&pos.distance_squared(b.site.pos))
        })?;
    let chest = g.workshop.chests.iter().find(|c| c.id == building.id)?;
    Some((chest, building.site.pos))
}

pub fn destination(g: &Game, i: usize) -> Option<Container> {
    let pocket = g.workshop.pockets[i].is_some().then_some(Container::Pocket);
    if g.workshop.private[i] && pocket.is_some() {
        return pocket;
    }
    chest(g, i).map(|c| Container::Shared(c.id)).or(pocket)
}

fn slots(g: &mut Game, i: usize, target: Container) -> Result<&mut [Option<Stack>], Feedback> {
    match target {
        Container::Pocket => g.workshop.pockets[i]
            .as_mut()
            .map(|s| s.as_mut_slice())
            .ok_or(Feedback::Changed),
        Container::Shared(id) => {
            if chest(g, i).is_none_or(|c| c.id != id) {
                return Err(Feedback::Far);
            }
            Ok(&mut g
                .workshop
                .chests
                .iter_mut()
                .find(|c| c.id == id)
                .unwrap()
                .slots)
        }
    }
}

fn put(slots: &mut [Option<Stack>], stack: Stack) -> Result<(), Feedback> {
    if stack.kind.stackable()
        && let Some(s) = slots.iter_mut().flatten().find(|s| s.kind == stack.kind)
        && let Some(count) = s.count.checked_add(stack.count)
    {
        s.count = count;
        return Ok(());
    }
    *slots
        .iter_mut()
        .find(|s| s.is_none())
        .ok_or(Feedback::NoBox)? = Some(stack);
    Ok(())
}

fn sort(items: &mut [Option<Stack>]) {
    items.sort_unstable_by_key(|s| match s {
        Some(Stack { kind, .. }) => (
            if kind.edible() {
                0
            } else if kind.handheld() {
                1
            } else if kind.stackable() {
                2
            } else {
                3
            },
            *kind as u8,
        ),
        None => (4, 0),
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Tent,
    Windbreak,
    Barricade,
    TorchStand,
    Sign,
    Chest,
    Bridge,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Self::Tent,
        Self::Windbreak,
        Self::Barricade,
        Self::TorchStand,
        Self::Sign,
        Self::Chest,
        Self::Bridge,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Tent => "帐篷",
            Self::Windbreak => "避风墙",
            Self::Barricade => "木路障",
            Self::TorchStand => "火把架",
            Self::Sign => "路标",
            Self::Chest => "储物箱",
            Self::Bridge => "便桥",
        }
    }

    pub fn cost(self) -> Cost {
        match self {
            Self::Tent => &[(Wood, 2), (Cloth, 2)],
            Self::Windbreak => &[(Wood, 2)],
            Self::Barricade => &[(Timber, 2)],
            Self::TorchStand => &[(Wood, 1), (Torch, 1)],
            Self::Sign => &[(Wood, 1)],
            Self::Chest => &[(Timber, 2), (Scrap, 1)],
            Self::Bridge => &[(Timber, 3)],
        }
    }

    fn duration(self) -> u16 {
        match self {
            Self::Barricade => 90,
            Self::TorchStand | Self::Windbreak => 180,
            Self::Tent | Self::Bridge => 300,
            Self::Chest | Self::Sign => 0,
        }
    }

    fn half(self) -> Vec2 {
        match self {
            Self::Tent => vec2(1.28, 1.25),
            Self::Windbreak | Self::Barricade => vec2(1.4, 0.25),
            Self::Bridge => vec2(0.78, 2.2),
            _ => vec2(0.62, 0.45),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SitePlan {
    pub kind: Kind,
    pub pos: Vec2,
    heading: u8,
}

impl SitePlan {
    pub fn yaw(self) -> f32 {
        f32::from(self.heading) * (TAU / 8.)
    }

    fn forward(self) -> Vec2 {
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        [
            Vec2::Y,
            vec2(D, D),
            Vec2::X,
            vec2(D, -D),
            Vec2::NEG_Y,
            vec2(-D, -D),
            Vec2::NEG_X,
            vec2(-D, D),
        ][self.heading as usize]
    }

    fn local(self, p: Vec2) -> Vec2 {
        let d = p - self.pos;
        let f = self.forward();
        vec2(d.dot(f.perp()), d.dot(f))
    }

    // Test both local axes of each rectangle. A long bridge cannot clip a
    // narrow barricade just because their centres are several metres apart.
    fn overlaps(self, other: Self) -> bool {
        let f = self.forward();
        let o = other.forward();
        let h = self.kind.half();
        let k = other.kind.half();
        [f, f.perp(), o, o.perp()].into_iter().all(|axis| {
            let extent = |v: Vec2, half: Vec2| {
                axis.dot(v).abs() * half.y + axis.dot(v.perp()).abs() * half.x
            };
            (self.pos - other.pos).dot(axis).abs() < extent(f, h) + extent(o, k) + 0.35
        })
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Building {
    pub id: u16,
    pub site: SitePlan,
    pub seconds: u16,
}

fn placement(g: &Game, i: usize, kind: Kind) -> Result<SitePlan, Feedback> {
    let p = &g.players[i];
    if g.indoors(i) || cabin::on_steps(p.pos) {
        return Err(Feedback::Outdoors);
    }
    if g.workshop.buildings.iter().all(Option::is_some) {
        return Err(Feedback::Limit);
    }
    if kind == Kind::Chest && g.workshop.chests[1..].iter().all(|c| c.id != 0) {
        return Err(Feedback::NoBox);
    }
    let mut site = SitePlan {
        kind,
        pos: p.pos,
        heading: ((p.yaw * (8. / TAU)).round() as i32).rem_euclid(8) as u8,
    };
    let forward = site.forward();
    site.pos += forward * if kind == Kind::Bridge { 2.1 } else { 1.65 };
    let map = island::map();
    if !close(p.pos, site.pos)
        || g.workshop
            .buildings
            .iter()
            .flatten()
            .any(|b| site.overlaps(b.site))
        || benches().any(|b| site.pos.distance_squared(b) < 2.5 * 2.5)
        || map
            .sites
            .iter()
            .any(|q| q.distance_squared(site.pos) < 3. * 3.)
        || map
            .huts
            .iter()
            .any(|&q| (q + Vec2::Y * 1.8).distance_squared(site.pos) < 3. * 3.)
        || site.pos.distance_squared(cabin::DOOR) < 4. * 4.
        || kind != Kind::Bridge
            && map
                .ponds
                .iter()
                .any(|q| q.distance_squared(site.pos) < 2.25 * 2.25)
        || g.fires
            .iter()
            .any(|q| q.distance_squared(site.pos) < 1.7 * 1.7)
        || nodes().iter().any(|q| {
            site.local(q.pos)
                .abs()
                .cmplt(kind.half() + Vec2::splat(0.45))
                .all()
        })
    {
        return Err(Feedback::Blocked);
    }
    if kind == Kind::Barricade
        && g.players.iter().any(|other| {
            site.local(other.pos)
                .abs()
                .cmplt(kind.half() + Vec2::splat(0.4))
                .all()
        })
    {
        return Err(Feedback::Blocked);
    }
    // Follow the full footprint, not just the player's end of a plank.
    let half = kind.half();
    for x in -2..=2 {
        for z in -3..=3 {
            let v = site.pos
                + forward.perp() * (half.x * x as f32 / 2.)
                + forward * (half.y * z as f32 / 3.);
            if map.channel().inflate(0.5).contains(v)
                || !island::walkable(v)
                || !obstacles::free_at(v, 0.42)
                || cabin::inside(v)
                || cabin::on_steps(v)
                || island::hut_at(v).is_some()
            {
                return Err(Feedback::Blocked);
            }
        }
    }
    enough(p, kind.cost())?;
    Ok(site)
}

fn construct(g: &mut Game, i: usize, kind: Kind) -> Result<Feedback, Feedback> {
    let site = placement(g, i, kind)?;
    let state = &mut g.workshop;
    loop {
        state.serial = state.serial.wrapping_add(1).max(1);
        if !state
            .buildings
            .iter()
            .flatten()
            .any(|b| b.id == state.serial)
        {
            break;
        }
    }
    let id = state.serial;
    pay(&mut g.players[i], kind.cost());
    if kind == Kind::Chest {
        state.chests[1..].iter_mut().find(|c| c.id == 0).unwrap().id = id;
    }
    *state.buildings.iter_mut().find(|b| b.is_none()).unwrap() = Some(Building {
        id,
        site,
        seconds: kind.duration(),
    });
    Ok(Feedback::Built)
}

pub fn nearby(g: &Game, i: usize) -> impl Iterator<Item = &Building> {
    let pos = g.players[i].pos;
    g.workshop
        .buildings
        .iter()
        .flatten()
        .filter(move |b| close(pos, b.site.pos))
}

fn dismantle(g: &mut Game, i: usize, id: u16) -> Result<Feedback, Feedback> {
    let pos = g.players[i].pos;
    let state = &mut g.workshop;
    let slot = state
        .buildings
        .iter_mut()
        .find(|s| s.is_some_and(|b| b.id == id && close(pos, b.site.pos)))
        .ok_or(Feedback::Far)?;
    if let Some(c) = state.chests[1..].iter_mut().find(|c| c.id == id) {
        if c.slots.iter().any(Option::is_some) {
            return Err(Feedback::NotEmpty);
        }
        c.id = 0;
    }
    *slot = None;
    Ok(Feedback::Removed)
}

fn execute(g: &mut Game, i: usize, command: Command) -> Result<Feedback, Feedback> {
    if g.quest.carrying(i) {
        return Err(Feedback::Busy);
    }
    match command {
        Command::Browse(_) | Command::Destination(_) => unreachable!(),
        Command::Make(group, n) => {
            let recipe = group.recipes().get(n as usize).ok_or(Feedback::Changed)?;
            recipe.available(g, i)?;
            let p = &mut g.players[i];
            pay(p, recipe.cost);
            assert!(
                p.store_stack(recipe.output),
                "output space checked before spending"
            );
            Ok(Feedback::Made)
        }
        Command::Stow(target, index, stack) => {
            if g.players[i].pack.get(index as usize) != Some(&Some(stack)) {
                return Err(Feedback::Changed);
            }
            put(slots(g, i, target)?, stack)?;
            let p = &mut g.players[i];
            p.remove(index);
            if index == EQUIPPED && p.stance == Stance::Attacking {
                p.interrupt();
            }
            Ok(Feedback::Packed)
        }
        Command::Take(target, index, stack) => {
            if !g.players[i].can_fit(stack.kind, stack.count) {
                return Err(Feedback::Full);
            }
            let source = slots(g, i, target)?
                .get_mut(index as usize)
                .ok_or(Feedback::Changed)?;
            if *source != Some(stack) {
                return Err(Feedback::Changed);
            }
            *source = None;
            assert!(g.players[i].store_stack(stack), "withdrawal reserved space");
            Ok(Feedback::Taken)
        }
        Command::Sort => {
            sort(&mut g.players[i].pack[..EQUIPPED as usize]);
            if let Some(pocket) = &mut g.workshop.pockets[i] {
                sort(pocket);
            }
            Ok(Feedback::Sorted)
        }
        Command::Build(kind) => construct(g, i, kind),
        Command::Dismantle(id) => dismantle(g, i, id),
    }
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    match command {
        Command::Browse(group) => g.workshop.group[i] = group,
        Command::Destination(target) => g.workshop.private[i] = target == Container::Pocket,
        _ => {
            let response = execute(g, i, command).unwrap_or_else(|e| e);
            notify(g, i, response);
        }
    }
}

fn notify(g: &mut Game, i: usize, response: Feedback) {
    let cue = match response {
        Feedback::Made => SoundKind::Craft,
        Feedback::Built => SoundKind::Place,
        Feedback::Removed => SoundKind::Repair,
        Feedback::Taken => SoundKind::Pickup,
        Feedback::Packed | Feedback::Sorted | Feedback::Expanded => SoundKind::Search,
        _ => SoundKind::Reject,
    };
    g.scout.feedback(i, cue);
    g.workshop.notify(i, response);
}

pub fn sheltered(g: &Game, p: Vec2) -> bool {
    g.workshop.buildings.iter().flatten().any(|b| {
        let site = b.site;
        match site.kind {
            Kind::Tent => site.pos.distance_squared(p) <= 1.75 * 1.75,
            Kind::Windbreak => {
                let local = site.local(p);
                local.x.abs() <= 1.55 && (-2.5..=0.2).contains(&local.y)
            }
            _ => false,
        }
    })
}

pub fn lit(g: &Game, p: Vec2) -> bool {
    g.workshop.buildings.iter().flatten().any(|b| {
        b.site.kind == Kind::TorchStand
            && b.site.pos.distance_squared(p) <= STAND_RADIUS * STAND_RADIUS
    })
}

pub fn on_bridge(g: &Game, p: Vec2) -> bool {
    g.workshop.buildings.iter().flatten().any(|b| {
        b.site.kind == Kind::Bridge && b.site.local(p).abs().cmple(Kind::Bridge.half()).all()
    })
}

pub fn sign(g: &Game, p: Vec2) -> Option<&'static str> {
    let site = g
        .workshop
        .buildings
        .iter()
        .flatten()
        .map(|b| b.site)
        .filter(|b| b.kind == Kind::Sign && p.distance_squared(b.pos) < 5. * 5.)
        .min_by(|a, b| {
            p.distance_squared(a.pos)
                .total_cmp(&p.distance_squared(b.pos))
        })?;
    Some(["南", "东南", "东", "东北", "北", "西北", "西", "西南"][site.heading as usize])
}

pub(super) fn motion(g: &Game, i: usize, mut velocity: Vec2) -> Vec2 {
    if velocity == Vec2::ZERO {
        return velocity;
    }
    let pos = g.players[i].pos;
    if on_bridge(g, pos) {
        velocity *= 1.25;
    }
    for b in g.workshop.buildings.iter().flatten() {
        let site = b.site;
        if site.kind != Kind::Barricade || site.pos.distance_squared(pos) > 2.2 * 2.2 {
            continue;
        }
        let normal = site.forward();
        let delta = site.local(pos);
        let next = delta + vec2(velocity.dot(normal.perp()), velocity.dot(normal)) * TICK;
        let half = site.kind.half() + Vec2::splat(obstacles::RADIUS);
        if next.x.abs() <= half.x && next.y.abs() <= half.y {
            // Block only inward motion; slide along the boards and let a
            // player pushed into a wall by a hit back out on either side.
            if delta.x.abs() > half.x {
                velocity = normal * normal.dot(velocity);
            } else if velocity.dot(normal) * delta.y < 0. {
                velocity -= normal * velocity.dot(normal);
            }
        }
    }
    velocity
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refining_requires_a_bench_and_reserves_output_before_spending() {
        let mut g = Game::lobby();
        let saw = Command::Make(Group::Materials, 0);
        let p = &mut g.players[0];
        p.pack[..EQUIPPED as usize].fill(Some(Stack::one(Meal)));
        p.pack[0] = Some(Stack {
            kind: Wood,
            count: 3,
        });
        p.pos = BASE;
        issue(&mut g, 0, saw);
        assert_eq!(g.players[0].count(Wood), 3);

        g.players[0].pack[0] = Some(Stack {
            kind: Wood,
            count: 2,
        });
        g.players[0].pos = Vec2::ZERO;
        issue(&mut g, 0, saw);
        assert!(!g.players[0].has(Timber));
        g.players[0].pos = BASE;
        issue(&mut g, 0, saw);
        assert_eq!(g.players[0].count(Timber), 3);
        assert!(!g.players[0].has(Wood));

        g.players[0].pack[0] = Some(Stack {
            kind: Wood,
            count: 2,
        });
        g.players[0].pack[1] = Some(Stack {
            kind: Timber,
            count: u16::MAX,
        });
        issue(&mut g, 0, saw);
        assert_eq!(g.players[0].count(Wood), 2);
        assert_eq!(g.players[0].count(Timber), u16::MAX);
    }

    #[test]
    fn portable_locker_is_shared_but_distant_or_stale_claims_do_not_transfer() {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        g.humans[1] = true;
        for p in &mut g.players {
            p.pos = Vec2::ZERO;
        }
        let owner = &mut g.players[0];
        let ammo = Stack {
            kind: Ammo,
            count: 4,
        };
        owner.pack[0] = Some(ammo);
        owner.pack[1] = Some(Stack {
            kind: Timber,
            count: 2,
        });
        owner.pack[2] = Some(Stack::one(Scrap));
        issue(&mut g, 0, Command::Build(Kind::Chest));
        let id = chest(&g, 0).unwrap().id;
        let target = Container::Shared(id);
        issue(&mut g, 0, Command::Stow(target, 0, ammo));
        assert!(!g.players[0].has(Ammo));
        issue(&mut g, 0, Command::Dismantle(id));
        assert!(g.contents(1, None).is_none());
        let find = g.contents(1, Some(id)).unwrap().items[0].unwrap();
        assert_eq!(find.stack, ammo);
        let Some(crate::field::Command::Workshop(take)) = find.take else {
            panic!()
        };
        g.players[1].pos = BASE;
        assert!(g.contents(1, Some(id)).is_none());
        issue(&mut g, 1, take);
        assert!(!g.players[1].has(Ammo));
        g.players[1].pos = Vec2::ZERO;
        issue(&mut g, 1, Command::Take(target, u8::MAX, ammo));
        issue(&mut g, 1, Command::Take(target, 0, Stack::one(Ammo)));
        assert_eq!(chest(&g, 1).unwrap().slots[0], Some(ammo));
        issue(&mut g, 1, take);
        issue(&mut g, 0, take);
        assert_eq!(g.players[1].count(Ammo), 4);
        assert!(!g.players[0].has(Ammo));
        assert!(g.contents(1, Some(id)).unwrap().items[0].is_none());
        issue(&mut g, 1, Command::Dismantle(id));
        assert!(chest(&g, 0).is_none());
    }

    #[test]
    fn using_a_second_pack_keeps_the_first_pockets_and_the_spare() {
        let mut g = Game::lobby();
        let hand = Stack::one(Bow);
        g.players[0].pack[EQUIPPED as usize] = Some(hand);
        g.players[0].pack[1..3].fill(Some(Stack::one(Pack)));
        expand(&mut g, 0, 1);
        issue(
            &mut g,
            0,
            Command::Stow(Container::Pocket, 0, Stack::one(Meal)),
        );
        expand(&mut g, 0, 2);
        issue(&mut g, 0, Command::Sort);
        assert_eq!(g.players[0].equipped(), Some(Bow));
        assert_eq!(g.players[0].count(Pack), 1);
        assert!(!g.players[0].has(Meal));
        let take = Command::Take(Container::Pocket, 0, Stack::one(Meal));
        issue(&mut g, 1, take);
        assert_eq!(g.players[1].count(Meal), 1);
        issue(&mut g, 0, take);
        assert_eq!(g.players[0].count(Meal), 1);
    }

    #[test]
    fn two_gatherers_cannot_harvest_the_same_patch_before_regrowth() {
        let mut g = Game::lobby();
        g.humans.fill(true);
        let patch = &nodes()[0];
        for p in &mut g.players {
            p.pos = patch.pos;
        }
        let Some(Interaction::Work(Action::Workshop(task))) = prompt(&g, 0) else {
            panic!()
        };
        finish(&mut g, 0, task);
        finish(&mut g, 1, task);
        assert_eq!(g.players[0].count(patch.kind), 2);
        assert_eq!(g.players[1].count(patch.kind), 0);
        for _ in 0..90 {
            g.clock.ticks += HZ;
            tick(&mut g);
        }
        finish(&mut g, 1, task);
        assert_eq!(g.players[1].count(patch.kind), 2);
    }

    #[test]
    fn a_torch_in_hand_is_not_a_building_material_until_put_away() {
        let mut g = Game::lobby();
        let p = &mut g.players[0];
        p.pos = Vec2::ZERO;
        p.pack[0] = Some(Stack::one(Wood));
        p.pack[EQUIPPED as usize] = Some(Stack::one(Torch));
        let build = Command::Build(Kind::TorchStand);
        issue(&mut g, 0, build);
        assert!(g.players[0].has(Wood));
        assert_eq!(g.players[0].equipped(), Some(Torch));
        assert!(!lit(&g, g.players[1].pos));

        g.players[0].pack.swap(1, EQUIPPED as usize);
        issue(&mut g, 0, build);
        assert!(!g.players[0].has(Torch));
        assert!(lit(&g, g.players[1].pos));
    }

    #[test]
    fn bridge_protects_the_pond_not_the_airstrip_and_expires() {
        let mut g = Game::lobby();
        let build = Command::Build(Kind::Bridge);
        let pond = island::map().ponds[0];
        g.players[0].pack[0] = Some(Stack {
            kind: Timber,
            count: 3,
        });
        g.players[0].pos = Site::Bridge.position();
        issue(&mut g, 0, build);
        assert_eq!(g.players[0].count(Timber), 3);
        g.players[0].pos = pond - 2.1 * Vec2::Y;
        issue(&mut g, 0, build);
        assert!(!g.players[0].has(Timber));
        assert!(on_bridge(&g, pond));
        assert!(!on_bridge(&g, pond + Vec2::X));
        for _ in 0..Kind::Bridge.duration() {
            g.clock.ticks += HZ;
            tick(&mut g);
        }
        assert!(!on_bridge(&g, pond));
    }

    #[test]
    fn a_barricade_blocks_crossing_but_not_retreat_or_movement_along_it() {
        let mut g = Game::lobby();
        for p in &mut g.players {
            p.pos = Vec2::ZERO;
        }
        g.players[0].pack[0] = Some(Stack {
            kind: Timber,
            count: 2,
        });
        issue(&mut g, 0, Command::Build(Kind::Barricade));
        g.players[1].pos = vec2(0., 1.05);
        assert_eq!(motion(&g, 1, vec2(2., 3.)), vec2(2., 0.));
        assert_eq!(motion(&g, 1, -Vec2::Y), -Vec2::Y);
        let id = nearby(&g, 1).next().unwrap().id;
        issue(&mut g, 1, Command::Dismantle(id));
        assert_eq!(motion(&g, 1, vec2(2., 3.)), vec2(2., 3.));
    }
}
