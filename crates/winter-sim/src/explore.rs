use crate::{
    clock::HZ,
    game::*,
    island::{self, BUNKER, Island, SHELTERS, Scatter},
    scout::SoundKind,
    sim::Input,
    trails::Trails,
};
use Supply::*;
use bevy::prelude::{Rect, Vec2, vec2};
use serde::{Deserialize, Serialize};

pub const PER_ROOM: usize = 3;
const TOTAL: usize = SHELTERS * PER_ROOM;
pub const WEATHER: usize = 1;
pub const MINE: usize = 4;
const ARMORY: usize = 5;
const WINDOW: u16 = (8 * HZ) as u16;
const REACH: f32 = 1.25;
const REFILL: u64 = 28 * HZ;
const SUPPLIES: [Supply; 2] = [Cell, Meal];

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Cache {
    opened: Option<u64>,
    taken: u8,
}

impl Cache {
    pub(super) fn sealed(self) -> bool {
        self.opened.is_none()
    }

    pub fn refill(self, g: &Game) -> f32 {
        if self.taken.count_ones() as usize == SUPPLIES.len() {
            (self.opened.unwrap() + REFILL - g.clock.ticks) as f32 * TICK
        } else {
            0.
        }
    }

    fn stack(self, row: usize) -> Option<Stack> {
        let kind = *SUPPLIES.get(row)?;
        (self.taken & (1 << row) == 0).then(|| Stack::one(kind))
    }
}

pub(super) fn supplies(g: &Game, i: usize) -> Option<(usize, u64, [Option<Stack>; 2])> {
    let id = g.near_box(i)?;
    let cache = g.loot[id];
    Some((
        id,
        cache.opened?,
        std::array::from_fn(|row| cache.stack(row)),
    ))
}

fn withdraw(g: &mut Game, i: usize, id: usize, row: usize) {
    if let Some(stack) = g.loot[id].stack(row)
        && g.players[i].store_stack(stack)
    {
        g.loot[id].taken |= 1 << row;
        g.scout.feedback(i, SoundKind::Pickup);
    }
}

pub(super) fn open_cache(g: &mut Game, i: usize, id: usize) {
    g.loot[id].opened = Some(g.clock.ticks);
    g.scout.feedback(i, SoundKind::Search);
    // Bots take only what their route needs. Human players choose from the
    // same stock, and anything left stays available until the next refill.
    if !g.humans[i] {
        if !g.players[i].has(Cell) {
            withdraw(g, i, id, 0);
        }
        if g.players[i].food_slot().is_none() {
            withdraw(g, i, id, 1);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixture {
    Drawers,
    Cabinet,
    Case,
    Safe,
}

impl Fixture {
    pub fn name(self) -> &'static str {
        match self {
            Self::Drawers => "抽屉",
            Self::Cabinet => "立柜",
            Self::Case => "手提箱",
            Self::Safe => "保险柜",
        }
    }
}

// Each room has three dependable finds. Two extra stacks per container
// come from the room's pool, without replacement; quantity varies as well.
struct Stock {
    name: &'static str,
    staples: [Supply; PER_ROOM],
    extras: &'static [Supply],
}

const STOCK: [Stock; SHELTERS] = [
    Stock {
        name: "西岸仓库",
        staples: [Keycard, Pack, Radio],
        extras: &[Metal, Wire, Cloth, Fuel, Scrap, Timber],
    },
    Stock {
        name: "气象站",
        staples: [Radio, Flare, Keycard],
        extras: &[Cell, Wire, Alarm, Smoke, Fuel, Meal],
    },
    Stock {
        name: "医疗站",
        staples: [Bandage, Antidote, Splint],
        extras: &[Herb, Cloth, Meal, Berry, Jerky, Keycard],
    },
    Stock {
        name: "伐木场",
        staples: [Axe, Timber, Bow],
        extras: &[Arrow, Leather, Trap, Bait, Spear, Wood],
    },
    Stock {
        name: "旧矿井",
        staples: [Ore, Pickaxe, Torch],
        extras: &[Scrap, Metal, Stone, Fuel, Wire, Cell],
    },
    Stock {
        name: "军械库",
        staples: [Ammo, Rifle, Pistol],
        extras: &[Shotgun, Mine, Alarm, Smoke, Crossbow, Arrow],
    },
    Stock {
        name: "实验室",
        staples: [Keycard, Antidote, Herb],
        extras: &[Cell, Alarm, Radio, Bandage, Wire, Smoke],
    },
    Stock {
        name: "废弃营地",
        staples: [Jerky, Spear, Bait],
        extras: &[Trap, Leather, Berry, Bow, Arrow, Radio],
    },
    Stock {
        name: "地下掩体",
        staples: [Shotgun, Crossbow, Ammo],
        extras: &[Pack, Rifle, Mine, Arrow, Pistol, Flare],
    },
];

pub fn landmark(i: usize) -> &'static str {
    STOCK[i].name
}

pub fn fixture(id: usize) -> Fixture {
    match id % PER_ROOM {
        0 => Fixture::Drawers,
        1 if matches!(id / PER_ROOM, 0 | ARMORY | 6 | BUNKER) => Fixture::Safe,
        1 => Fixture::Cabinet,
        _ => Fixture::Case,
    }
}

/// Furniture footprints are shared by Avian, bot navigation, F and rendering.
pub fn furniture(map: &Island, room: usize, slot: usize) -> Rect {
    let center = map.shelters().nth(room).unwrap();
    let half = island::room_half(room);
    if slot == 2 {
        Rect::from_center_half_size(
            center + vec2(0.45 - half.x, half.y - 0.85),
            vec2(0.26, 0.48),
        )
    } else {
        // The east cabinet abuts the heater shield. Leave the strip along
        // the window clear for reaching the notice board and dropping gear.
        let x = if slot == 0 {
            0.88 - half.x
        } else {
            half.x - 1.23
        };
        Rect::from_center_half_size(center + vec2(x, 0.53 - half.y), vec2(0.48, 0.26))
    }
}

/// A separate notice board opposite the tool case, clear of the stove.
pub fn clue_spot(n: usize) -> Vec2 {
    island::map().huts[n] + vec2(1.7, 1.05)
}

pub fn lever(side: usize) -> Vec2 {
    island::map().bunker()
        + vec2(
            if side == 0 { -2.3 } else { 2.3 },
            island::VAULT_HALF.y + 0.33,
        )
}

pub fn near_lever(pos: Vec2) -> Option<usize> {
    (pos.y >= island::map().bunker().y + island::VAULT_HALF.y)
        .then(|| (0..2).find(|&s| pos.distance_squared(lever(s)) <= REACH * REACH))?
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    #[serde(skip)]
    seed: u32,
    // One byte of entropy revealed on search; zero is still sealed.
    rolls: [u8; TOTAL],
    taken: [u8; TOTAL],
    pub forecast: bool,
    pub open: bool,
    latch: Option<Latch>,
    help: Option<Help>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Latch {
    side: u8,
    seat: u8,
    ticks: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Help {
    caller: u8,
    bot: u8,
    side: u8,
    ticks: u16,
}

impl State {
    pub fn remaining(&self, id: usize) -> Option<u32> {
        (self.rolls[id] != 0).then(|| 3 - self.taken[id].count_ones())
    }

    pub fn contents(&self, id: usize) -> [Option<Stack>; 3] {
        let roll = self.rolls[id];
        if roll == 0 {
            return [None; 3];
        }
        let stock = &STOCK[id / PER_ROOM];
        let pool = stock.extras;
        let a = roll as usize % pool.len();
        let b = (a + 1 + roll as usize / pool.len() % (pool.len() - 1)) % pool.len();
        let kinds = [stock.staples[id % PER_ROOM], pool[a], pool[b]];
        std::array::from_fn(|row| {
            if self.taken[id] & (1 << row) != 0 {
                return None;
            }
            let kind = kinds[row];
            let dice = (roll.rotate_left(row as u32 * 3) % 3) as u16;
            let count = match kind {
                Ammo | Arrow => 5 + dice * 2,
                _ if kind.stackable() => 1 + dice,
                _ => 1,
            };
            Some(Stack { kind, count })
        })
    }

    pub fn charged(&self) -> Option<(usize, u16)> {
        self.latch
            .map(|l| (l.side as usize, l.ticks.div_ceil(HZ as u16)))
    }

    pub fn helper(&self) -> Option<(usize, usize)> {
        self.help.map(|h| (h.caller as usize, h.bot as usize))
    }
}

pub(super) fn setup(g: &mut Game, seed: u32) {
    g.explore = State {
        seed: seed.wrapping_mul(0x85eb_ca6b) ^ island::map().seed.rotate_left(13),
        ..Default::default()
    };
}

pub(super) fn tick(g: &mut Game) {
    for cache in &mut g.loot {
        if cache
            .opened
            .is_some_and(|start| g.clock.ticks - start >= REFILL)
        {
            *cache = Cache::default();
        }
    }
    if let Some(latch) = &mut g.explore.latch {
        latch.ticks -= 1;
        if latch.ticks == 0 {
            g.explore.latch = None;
        }
    }
    if let Some(mut help) = g.explore.help {
        help.ticks -= 1;
        let caller = help.caller as usize;
        let bot = help.bot as usize;
        g.explore.help = (help.ticks > 0
            && !g.explore.open
            && g.active(caller)
            && g.humans[caller]
            && g.active(bot)
            && !g.humans[bot]
            && near_lever(g.players[caller].pos) == Some(1 - help.side as usize))
        .then_some(help);
    }
}

pub(super) fn assist(g: &Game, i: usize, trails: &Trails) -> Option<Input> {
    let help = g.explore.help.filter(|h| h.bot as usize == i)?;
    let side = help.side as usize;
    let p = &g.players[i];
    let mut input = Input::default();
    if near_lever(p.pos) == Some(side) {
        // Wait for the caller to latch their own switch. A bot never starts
        // the countdown while its partner is still reading the journal.
        input.activate = !p.interacted && g.explore.latch.is_some_and(|l| l.side != help.side);
    } else {
        let d = trails.toward(i, p.pos, lever(side), 0.65);
        input.axis = [(d.x * 100.).round() as i8, (d.y * 100.).round() as i8];
        input.sprint = true;
    }
    Some(input)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Search(u8),
    Take(u8, u8),
    Lever(u8),
    Override(u8),
    Supply(u8, u8),
}

impl Task {
    pub fn position(self, _g: &Game) -> Vec2 {
        match self {
            Self::Search(id) | Self::Take(id, _) => furniture(
                island::map(),
                id as usize / PER_ROOM,
                id as usize % PER_ROOM,
            )
            .center(),
            Self::Lever(s) | Self::Override(s) => lever(s as usize),
            Self::Supply(id, _) => island::map().boxes[id as usize],
        }
    }

    pub fn seconds(self) -> f32 {
        match self {
            Self::Search(id) if fixture(id as usize) == Fixture::Safe => 2.4,
            Self::Search(_) => 1.1,
            Self::Take(..) | Self::Supply(..) => 0.4,
            Self::Lever(_) => 1.2,
            Self::Override(_) => 3.5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Search(id) => match fixture(id as usize) {
                Fixture::Drawers => "翻找抽屉",
                Fixture::Cabinet => "搜查立柜",
                Fixture::Safe => "解锁保险柜",
                Fixture::Case => "打开手提箱",
            },
            Self::Take(..) | Self::Supply(..) => "取物资",
            Self::Lever(0) => "扳下西侧拉杆",
            Self::Lever(_) => "扳下东侧拉杆",
            Self::Override(_) => "单人手摇解锁",
        }
    }
}

pub fn nearby(g: &Game, i: usize) -> Option<usize> {
    let pos = g.players[i].pos;
    let room = island::hut_index(pos)?;
    if room == BUNKER && !g.explore.open {
        return None;
    }
    (0..PER_ROOM)
        .filter_map(|slot| {
            let d = pos.distance_squared(furniture(island::map(), room, slot).center());
            (d <= REACH * REACH).then_some((room * PER_ROOM + slot, d))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(id, _)| id)
}

pub(super) fn facing_cache(g: &Game, i: usize, source: Vec2) -> bool {
    let p = &g.players[i];
    let Some(id) = nearby(g, i) else {
        return false;
    };
    let target = Task::Search(id as u8).position(g);
    g.explore.remaining(id) != Some(0)
        && p.forward().dot((target - p.pos).normalize_or_zero())
            > p.forward().dot((source - p.pos).normalize_or_zero())
}

pub fn solo(g: &Game, i: usize) -> bool {
    !(0..SEATS).any(|j| j != i && g.humans[j] && g.active(j))
}

fn locked(g: &Game, i: usize, id: usize) -> Option<&'static str> {
    let p = &g.players[i];
    if id / PER_ROOM == MINE && id % PER_ROOM != 2 && p.equipped() != Some(Torch) {
        Some("矿井黑暗 · 先装备入口手提箱里的火把")
    } else if g.explore.remaining(id).is_none()
        && (id / PER_ROOM == ARMORY || fixture(id) == Fixture::Safe)
        && !p.has(Keycard)
        && !g.built(Site::Generator)
    {
        Some("门禁 · 携带门卡或修复发电站")
    } else {
        None
    }
}

pub(super) fn prompt(g: &Game, i: usize) -> Option<Interaction> {
    let p = &g.players[i];
    let work = |task| Some(Interaction::Work(Action::Explore(task)));
    if !g.explore.open
        && let Some(side) = near_lever(p.pos)
    {
        if let Some(l) = g.explore.latch {
            if side == l.side as usize {
                return Some(Interaction::Notice("拉杆已锁定 · 等待另一侧"));
            }
            if l.seat as usize == i {
                return if solo(g, i) {
                    work(Task::Override(side as u8))
                } else {
                    Some(Interaction::Notice("另一侧需要不同队员操作"))
                };
            }
        }
        return work(Task::Lever(side as u8));
    }
    if let Some(id) = g.near_box(i) {
        let cache = g.loot[id];
        if cache.sealed() {
            return Some(Interaction::Work(Action::Loot(id)));
        }
        if !g.humans[i] {
            return None;
        }
        let row = (0..SUPPLIES.len()).find(|&row| cache.stack(row).is_some())?;
        return if p.can_store(SUPPLIES[row]) {
            work(Task::Supply(id as u8, row as u8))
        } else {
            Some(Interaction::Notice("背包已满"))
        };
    }
    let id = nearby(g, i)?;
    if let Some(why) = locked(g, i, id) {
        return Some(Interaction::Notice(why));
    }
    match g.explore.remaining(id) {
        None => work(Task::Search(id as u8)),
        Some(0) => None,
        Some(_) => match g
            .explore
            .contents(id)
            .iter()
            .position(|s| s.is_some_and(|s| p.can_fit(s.kind, s.count)))
        {
            Some(row) => work(Task::Take(id as u8, row as u8)),
            None => Some(Interaction::Notice("背包已满")),
        },
    }
}

pub(super) fn opened(g: &Game, i: usize) -> Option<usize> {
    let id = nearby(g, i)?;
    g.explore.remaining(id)?;
    locked(g, i, id).is_none().then_some(id)
}

pub fn unavailable(g: &Game, i: usize, id: usize, stack: Stack) -> Option<&'static str> {
    locked(g, i, id)
        .or_else(|| (!g.players[i].can_fit(stack.kind, stack.count)).then_some("背包已满"))
}

fn take(g: &mut Game, i: usize, id: usize, row: usize) {
    if let Some(&Some(stack)) = g.explore.contents(id).get(row)
        && g.players[i].can_fit(stack.kind, stack.count)
        && g.players[i].store_stack(stack)
    {
        g.explore.taken[id] |= 1 << row;
        g.scout.feedback(i, SoundKind::Pickup);
    }
}

pub(super) fn finish(g: &mut Game, i: usize, task: Task) {
    if prompt(g, i) != Some(Interaction::Work(Action::Explore(task))) {
        return;
    }
    match task {
        Task::Search(id) => {
            let mut rng = Scatter(g.explore.seed ^ (id as u32).wrapping_mul(0x9e37_79b9));
            g.explore.rolls[id as usize] = rng.range(1., 256.) as u8;
            g.scout.feedback(i, SoundKind::Search);
        }
        Task::Take(id, row) => take(g, i, id as usize, row as usize),
        Task::Supply(id, row) => withdraw(g, i, id as usize, row as usize),
        Task::Lever(side) | Task::Override(side) => {
            g.scout.feedback(i, SoundKind::PowerOn);
            if g.explore.latch.is_some() {
                g.explore.open = true;
                g.explore.help = None;
                g.explore.latch = None;
            } else {
                g.explore.latch = Some(Latch {
                    side,
                    seat: i as u8,
                    ticks: WINDOW,
                });
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Take { id: u8, row: u8, kind: Supply },
    Forecast,
    Call(u8),
    Cancel,
    Supply { id: u8, opened: u64, row: u8 },
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    if i >= SEATS || g.phase != Phase::Playing || !g.active(i) {
        return;
    }
    let pos = g.players[i].pos;
    match command {
        Command::Take { id, row, kind } => {
            let id = id as usize;
            let row = row as usize;
            if nearby(g, i) == Some(id)
                && locked(g, i, id).is_none()
                && g.explore
                    .contents(id)
                    .get(row)
                    .is_some_and(|s| s.is_some_and(|s| s.kind == kind))
            {
                take(g, i, id, row);
            }
        }
        Command::Supply { id, opened, row } => {
            let id = id as usize;
            if g.near_box(i) == Some(id) && g.loot[id].opened == Some(opened) {
                withdraw(g, i, id, row as usize);
            }
        }
        Command::Forecast if island::hut_index(pos) == Some(WEATHER) => g.explore.forecast = true,
        Command::Call(side)
            if !g.explore.open
                && g.explore.help.is_none()
                && g.humans[i]
                && near_lever(pos) == Some(side as usize) =>
        {
            let target = lever(1 - side as usize);
            if let Some(bot) = (0..SEATS)
                .filter(|&j| !g.humans[j] && g.active(j) && !g.quest.carrying(j))
                .min_by(|&a, &b| {
                    g.players[a]
                        .pos
                        .distance_squared(target)
                        .total_cmp(&g.players[b].pos.distance_squared(target))
                })
            {
                g.explore.help = Some(Help {
                    caller: i as u8,
                    bot: bot as u8,
                    side: 1 - side,
                    ticks: (75 * HZ) as u16,
                });
            }
        }
        Command::Cancel if g.explore.help.is_some_and(|h| h.caller as usize == i) => {
            g.explore.help = None
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room() -> Game {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        setup(&mut g, 7397);
        g
    }

    fn approach(g: &mut Game, id: usize) {
        let body = furniture(island::map(), id / PER_ROOM, id % PER_ROOM);
        let target = body.center();
        let p = &mut g.players[0];
        p.pos = target + Vec2::X * if id % PER_ROOM == 1 { -0.84 } else { 0.84 };
        p.face(target);
        assert!(crate::obstacles::free_at(p.pos, crate::obstacles::RADIUS));
    }

    #[test]
    fn every_fixture_has_a_clear_search_angle_distinct_from_the_stove_and_board() {
        let mut g = room();
        g.explore.open = true;
        g.players[0].pack[1] = Some(Stack::one(Keycard));
        g.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Torch));
        for id in 0..TOTAL {
            approach(&mut g, id);
            assert_eq!(
                g.interaction(0),
                Some(Interaction::Work(Action::Explore(Task::Search(id as u8)))),
                "fixture {id}"
            );
        }
        for i in 0..4 {
            let p = clue_spot(i);
            assert!(crate::obstacles::free_at(p, crate::obstacles::RADIUS));
            assert_eq!(island::hut_index(p), Some(i));
            g.players[0].pos = p;
            assert_eq!(nearby(&g, 0), None);
        }
    }

    #[test]
    fn full_bag_and_stale_commands_never_burn_or_duplicate_the_key() {
        let mut g = room();
        approach(&mut g, 0);
        g.players[0].pack.fill(Some(Stack::one(Cell)));
        finish(&mut g, 0, Task::Search(0));
        assert_eq!(g.explore.remaining(0), Some(3));
        let claim = Command::Take {
            id: 0,
            row: 0,
            kind: Keycard,
        };
        issue(&mut g, 0, claim);
        g.players[0].pack.fill(None);
        issue(
            &mut g,
            0,
            Command::Take {
                id: 255,
                row: 0,
                kind: Keycard,
            },
        );
        issue(
            &mut g,
            0,
            Command::Take {
                id: 0,
                row: 255,
                kind: Keycard,
            },
        );
        issue(
            &mut g,
            0,
            Command::Take {
                id: 0,
                row: 0,
                kind: Radio,
            },
        );
        g.players[0].pos = island::map().huts[0] - Vec2::Y * 2.;
        issue(&mut g, 0, claim);
        assert_eq!(g.explore.remaining(0), Some(3));
        approach(&mut g, 0);
        issue(&mut g, 0, claim);
        issue(&mut g, 0, claim);
        assert_eq!(g.players[0].count(Keycard), 1);
        assert_eq!(g.explore.remaining(0), Some(2));
        approach(&mut g, 1);
        finish(&mut g, 0, Task::Search(1));
        assert!(!g.players[0].has(Pack));
        finish(&mut g, 0, Task::Take(1, 0));
        assert!(g.players[0].has(Pack));
    }

    #[test]
    fn torch_is_accessible_before_mine_but_required_to_search_inside() {
        let mut g = room();
        let ore = MINE * PER_ROOM;
        approach(&mut g, ore);
        finish(&mut g, 0, Task::Search(ore as u8));
        assert_eq!(g.explore.remaining(ore), None);
        approach(&mut g, ore + 2);
        finish(&mut g, 0, Task::Search((ore + 2) as u8));
        finish(&mut g, 0, Task::Take((ore + 2) as u8, 0));
        assert!(g.players[0].has(Torch));
        approach(&mut g, ore);
        assert!(matches!(prompt(&g, 0), Some(Interaction::Notice(_))));
        let slot = g.players[0]
            .pack
            .iter()
            .position(|s| s.is_some_and(|s| s.kind == Torch))
            .unwrap();
        g.players[0].pack.swap(slot, EQUIPPED as usize);
        finish(&mut g, 0, Task::Search(ore as u8));
        finish(&mut g, 0, Task::Take(ore as u8, 0));
        assert!(g.players[0].has(Ore));
    }

    #[test]
    fn a_room_seed_replays_the_same_loot_with_a_radio_even_if_searched_last() {
        let mut g = room();
        g.players[0].pack.fill(Some(Stack::one(Cell)));
        let radio = WEATHER * PER_ROOM;
        let search = |g: &mut Game, seed, first| {
            setup(g, seed);
            if first {
                approach(g, 0);
                finish(g, 0, Task::Search(0));
            }
            approach(g, radio);
            finish(g, 0, Task::Search(radio as u8));
            g.explore.contents(radio)
        };
        let original = search(&mut g, 12, false);
        assert_eq!(original[0], Some(Stack::one(Radio)));
        assert_eq!(search(&mut g, 12, true), original);
        assert!((13..25).any(|seed| search(&mut g, seed, false) != original));
    }

    #[test]
    fn only_a_caller_at_the_matching_lever_can_retain_a_helper() {
        let mut g = room();
        g.players[0].pos = lever(0) + Vec2::Y * 0.6;
        g.players[1].pos = lever(1) + Vec2::Y * 0.6;
        issue(&mut g, 0, Command::Call(1));
        assert_eq!(g.explore.helper(), None);
        issue(&mut g, 0, Command::Call(0));
        assert_eq!(g.explore.helper(), Some((0, 1)));
        g.players[0].pos = HEARTH;
        tick(&mut g);
        assert_eq!(g.explore.helper(), None);
    }

    #[test]
    fn only_distinct_operators_within_the_window_or_a_solo_override_open_the_vault() {
        let mut g = room();
        g.humans.fill(true);
        let west = lever(0) + Vec2::Y * 0.5;
        let east = lever(1) + Vec2::Y * 0.5;
        g.players[0].pos = west;
        finish(&mut g, 0, Task::Lever(0));
        g.players[0].pos = east;
        finish(&mut g, 0, Task::Lever(1));
        finish(&mut g, 0, Task::Override(1));
        assert!(!g.explore.open);
        for _ in 0..WINDOW {
            tick(&mut g);
        }
        g.players[1].pos = east;
        finish(&mut g, 1, Task::Lever(1));
        assert!(!g.explore.open);
        g.players[0].pos = west;
        finish(&mut g, 0, Task::Lever(0));
        assert!(g.explore.open);
        setup(&mut g, 4);
        assert!(!g.explore.open);
        g.humans[1..].fill(false);
        finish(&mut g, 0, Task::Lever(0));
        g.players[0].pos = east;
        finish(&mut g, 0, Task::Override(1));
        assert!(g.explore.open);
    }
}
