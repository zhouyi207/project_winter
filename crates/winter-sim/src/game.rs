use crate::island;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::Arc};

pub const SEATS: usize = 4;
pub const COLORS: [[u8; 3]; SEATS] = [
    [255, 101, 52],
    [21, 201, 181],
    [255, 190, 43],
    [174, 118, 255],
];
pub const TICK: f32 = 1. / crate::clock::HZ as f32;
pub const GOAL: f32 = 72.;
pub const CAPACITY: u8 = 2; // Cells per relay
pub const SLOTS: u8 = 6;
pub const EQUIPPED: u8 = SLOTS - 1;
pub const EDGE: Vec2 = vec2(96., 72.);
pub const BOX_COUNT: usize = 18;
// Crates and fishing are renewable. Reserve snapshot headroom for every
// finite harvest and animal drop, even after many days of discarded gear.
pub const LOOSE_SUPPLIES: usize = 768;
// Wood regrows, so deployed campfires also need a bounded snapshot budget.
pub const MAX_FIRES: usize = 64;
// The mesh origin is off-centre: align its door with the northbound trail.
pub const BASE: Vec2 = vec2(-0.748 * crate::cabin::SCALE.x, -7.);
pub const HEARTH: Vec2 = vec2(0., -0.8);
pub const FIRE: Vec2 = vec2(-2.65, -1.85);
pub const LETTERS: [&str; 3] = ["A", "B", "C"];

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Weather {
    Clear,
    Snow,
    Blizzard,
}

impl Weather {
    pub fn name(self) -> &'static str {
        match self {
            Self::Clear => "晴",
            Self::Snow => "降雪",
            Self::Blizzard => "暴风雪",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Site {
    Generator,
    Radio,
    Bridge,
    Plane,
    Boat,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Route {
    Car,
    Plane,
    Boat,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum End {
    Escape(Route),
    Down,
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Phase {
    Lobby,
    Briefing,
    Playing,
    Over(End),
}
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Action {
    BreakIce(usize),
    Rescue(usize),
    Loot(usize),
    Install(usize),
    Cut(usize),
    Deliver(Site, Supply),
    Transmit,
    Depart(Route),
    Explore(crate::explore::Task),
    Quest(crate::quest::Task),
    Arsenal(crate::arsenal::Task),
    Fronts(crate::fronts::Task),
    Workshop(crate::workshop::Task),
    Tamper(Site),
    Patch(Site),
}

impl Action {
    pub fn position(self, game: &Game) -> Vec2 {
        match self {
            Self::BreakIce(i) => island::map().ponds[i],
            Self::Rescue(i) => game.players[i].pos,
            Self::Loot(i) => island::map().boxes[i],
            Self::Install(i) | Self::Cut(i) => island::map().towers[i],
            Self::Deliver(site, _) | Self::Tamper(site) | Self::Patch(site) => site.position(),
            Self::Transmit => Site::Radio.position(),
            Self::Depart(route) => route.position(),
            Self::Explore(t) => t.position(game),
            Self::Quest(t) => t.position(game),
            Self::Arsenal(t) => t.position(game),
            Self::Fronts(t) => t.position(game),
            Self::Workshop(t) => t.position(game),
        }
    }
    pub fn seconds(self) -> f32 {
        match self {
            Self::BreakIce(_) => 1.6,
            Self::Rescue(_) => 2.,
            Self::Loot(_) => 0.85,
            Self::Install(_) => 1.35,
            Self::Cut(_) => 1.8,
            Self::Deliver(_, _) => 2.,
            Self::Transmit => 3.,
            Self::Depart(_) => 2.5,
            Self::Explore(t) => t.seconds(),
            Self::Quest(t) => t.seconds(),
            Self::Arsenal(t) => t.seconds(),
            Self::Fronts(t) => t.seconds(),
            Self::Workshop(t) => t.seconds(),
            Self::Tamper(_) => 3.,
            Self::Patch(_) => 2.,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum Stance {
    Standing,
    Attacking,
    Fishing { pond: usize, ticks: u16 },
    Sitting,
    Warming,
    Sleeping,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Interaction {
    Fish(crate::fishing::Fishing),
    NeedFood,
    Warm(Vec2),
    Sleep,
    Occupied,
    Stop,
    Pickup(usize),
    Storage(u16, Vec2),
    Missing(Site),
    Notice(&'static str),
    Work(Action),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Debug)]
pub enum Target {
    Player(usize),
    Tree(usize),
    Rock(usize),
    Animal(usize),
}

// Carry the expected item across the wire: a stale drag cannot discard
// a different item that has since filled the source slot.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
pub enum ItemCommand {
    Use(u8, Supply),
    Drop(u8, Supply),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Supply {
    Cell,
    Meal,
    Axe,
    Stick,
    Shovel,
    Pickaxe,
    Knife,
    Wood,
    Stone,
    Torch,
    Campfire,
    Fish,
    Grilled,
    Meat,
    Steak,
    Bow,
    Arrow,
    Crossbow,
    Pistol,
    Rifle,
    Shotgun,
    Ammo,
    Spear,
    Trap,
    Alarm,
    Mine,
    Smoke,
    Flare,
    Bait,
    Bandage,
    Splint,
    Antidote,
    Herb,
    Berry,
    Ore,
    Scrap,
    Metal,
    Wire,
    Fuel,
    Cloth,
    Leather,
    Radio,
    Timber,
    Jerky,
    Pack,
    Keycard,
}

pub struct Nutrition {
    pub food: f32,
    pub heat: f32,
    pub hp: f32,
    pub warmth: f32,
}

impl Supply {
    pub const MATERIALS: [Self; 4] = [Self::Wood, Self::Stone, Self::Fish, Self::Meat];

    pub fn stackable(self) -> bool {
        use Supply::*;
        matches!(
            self,
            Wood | Stone
                | Fish
                | Meat
                | Arrow
                | Ammo
                | Herb
                | Berry
                | Ore
                | Scrap
                | Metal
                | Wire
                | Fuel
                | Cloth
                | Leather
                | Timber
                | Jerky
                | Bandage
                | Splint
                | Antidote
        )
    }

    pub fn ranged(self) -> bool {
        matches!(
            self,
            Self::Bow | Self::Crossbow | Self::Rifle | Self::Pistol | Self::Shotgun
        )
    }

    pub fn nutrition(self) -> Option<Nutrition> {
        Some(match self {
            Self::Meal => Nutrition {
                food: 50.,
                heat: 24.,
                hp: 22.,
                warmth: 0.,
            },
            Self::Grilled => Nutrition {
                food: 68.,
                heat: 45.,
                hp: 35.,
                warmth: 35.,
            },
            Self::Steak => Nutrition {
                food: 80.,
                heat: 30.,
                hp: 42.,
                warmth: 35.,
            },
            Self::Berry => Nutrition {
                food: 12.,
                heat: 0.,
                hp: 3.,
                warmth: 0.,
            },
            Self::Jerky => Nutrition {
                food: 48.,
                heat: 5.,
                hp: 12.,
                warmth: 0.,
            },
            _ => return None,
        })
    }

    pub fn edible(self) -> bool {
        self.nutrition().is_some()
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Cell => "动力电池",
            Self::Meal => "应急口粮",
            Self::Axe => "伐木斧",
            Self::Stick => "木棍",
            Self::Shovel => "雪铲",
            Self::Pickaxe => "矿镐",
            Self::Knife => "求生刀",
            Self::Wood => "木材",
            Self::Stone => "石料",
            Self::Torch => "火把",
            Self::Campfire => "火堆",
            Self::Fish => "鲜鱼",
            Self::Grilled => "烤鱼",
            Self::Meat => "生肉",
            Self::Steak => "烤肉",
            Self::Bow => "猎弓",
            Self::Arrow => "箭矢",
            Self::Crossbow => "十字弩",
            Self::Pistol => "手枪",
            Self::Rifle => "猎枪",
            Self::Shotgun => "霰弹枪",
            Self::Ammo => "弹药",
            Self::Spear => "长矛",
            Self::Trap => "捕兽夹",
            Self::Alarm => "绊线警报器",
            Self::Mine => "压力地雷",
            Self::Smoke => "烟雾弹",
            Self::Flare => "信号弹",
            Self::Bait => "诱饵",
            Self::Bandage => "绷带",
            Self::Splint => "夹板",
            Self::Antidote => "解毒剂",
            Self::Herb => "草药",
            Self::Berry => "浆果",
            Self::Ore => "铁矿石",
            Self::Scrap => "废金属",
            Self::Metal => "金属锭",
            Self::Wire => "电线",
            Self::Fuel => "燃料",
            Self::Cloth => "布料",
            Self::Leather => "皮革",
            Self::Radio => "对讲机",
            Self::Timber => "木板",
            Self::Jerky => "肉干",
            Self::Pack => "扩容背包",
            Self::Keycard => "门禁卡",
        }
    }

    pub fn weapon(self) -> bool {
        matches!(
            self,
            Self::Axe | Self::Stick | Self::Shovel | Self::Pickaxe | Self::Knife | Self::Spear
        ) || self.ranged()
    }

    pub fn handheld(self) -> bool {
        self.weapon() || self == Self::Torch
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Stack {
    pub kind: Supply,
    pub count: u16,
}

impl Stack {
    pub fn one(kind: Supply) -> Self {
        Self { kind, count: 1 }
    }
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub struct GroundItem {
    pub pos: Vec2,
    pub kind: Supply,
    pub count: u16,
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
pub struct Person {
    pub pos: Vec2,
    pub yaw: f32,
    pub speed: f32,
    pub hp: f32,
    pub stamina: f32,
    pub exhausted: bool,
    pub heat: f32,
    pub food: f32,
    pub warmth: f32,
    pub rescue: f32,
    pub pack: [Option<Stack>; SLOTS as usize],
    // A tap owns the interaction until release, even if a crate is under the drop.
    #[serde(skip)]
    pub(crate) interacted: bool,
    pub swing: u8,
    pub hit: Option<Target>,
    pub action: Option<Action>,
    pub stance: Stance,
    pub progress: f32,
}

impl Person {
    pub fn slot(&self, index: u8) -> Option<Supply> {
        self.pack.get(index as usize)?.map(|s| s.kind)
    }

    pub fn slot_count(&self, index: u8) -> u16 {
        self.pack
            .get(index as usize)
            .copied()
            .flatten()
            .map_or(0, |s| s.count)
    }

    pub fn equipped(&self) -> Option<Supply> {
        self.slot(EQUIPPED)
    }

    pub fn has(&self, item: Supply) -> bool {
        self.pack.iter().flatten().any(|s| s.kind == item)
    }

    pub fn space(&self) -> u8 {
        self.pack[..EQUIPPED as usize]
            .iter()
            .filter(|s| s.is_none())
            .count() as u8
    }

    pub fn count(&self, kind: Supply) -> u16 {
        self.pack
            .iter()
            .flatten()
            .filter(|s| s.kind == kind)
            .map(|s| s.count)
            .sum()
    }

    pub fn forward(&self) -> Vec2 {
        let (x, z) = self.yaw.sin_cos();
        vec2(x, z)
    }

    pub(crate) fn face(&mut self, pos: Vec2) {
        let delta = pos - self.pos;
        self.yaw = delta.x.atan2(delta.y);
    }

    pub(crate) fn interrupt(&mut self) {
        self.stance = Stance::Standing;
        self.action = None;
        self.progress = 0.;
        self.swing = 0;
        self.hit = None;
    }
}

#[derive(Resource, Clone, Serialize, Deserialize, Debug)]
pub struct Game {
    pub phase: Phase,
    pub humans: [bool; SEATS],
    pub players: [Person; SEATS],
    // Hidden in transit from non-spies until the post-round reveal.
    pub spy: Option<usize>,
    pub(crate) clock: crate::clock::Clock,
    pub power: [u8; 3],
    pub lock: [f32; 3],
    pub loot: [crate::explore::Cache; BOX_COUNT],
    pub(crate) holes: [Option<f32>; crate::fishing::PONDS],
    // Per-peer redaction clones the snapshot, not the pile of static drops.
    pub ground: Arc<Vec<GroundItem>>,
    pub fires: Arc<Vec<Vec2>>,
    // Only touched nodes need to travel with the seeded island.
    pub(crate) durability: Arc<BTreeMap<Target, u16>>,
    pub(crate) weapons: crate::combat::Damage,
    pub signal: f32,
    pub cooldown: f32,
    pub breaches: u16,
    pub animals: [crate::wildlife::Animal; crate::wildlife::COUNT],
    pub(crate) projects: crate::missions::Projects,
    pub explore: crate::explore::State,
    pub scout: crate::scout::State,
    pub quest: crate::quest::State,
    pub arsenal: crate::arsenal::State,
    pub fronts: crate::fronts::State,
    pub workshop: crate::workshop::State,
    pub social: crate::social::State,
    pub evac: crate::evac::State,
    pub fault: [f32; Site::ALL.len()],
}

impl Game {
    pub fn lobby() -> Self {
        let mut pack = [None; SLOTS as usize];
        pack[0] = Some(Stack::one(Supply::Meal));
        let spawn = [
            vec2(0., 1.4),
            vec2(1.6, 1.),
            vec2(-3.25, -0.1),
            vec2(3.25, -0.35),
        ];
        Self {
            phase: Phase::Lobby,
            humans: [true, false, false, false],
            players: spawn.map(|pos| Person {
                pos,
                yaw: -pos.x * 0.15,
                speed: 0.,
                hp: 100.,
                stamina: 100.,
                exhausted: false,
                heat: 100.,
                food: 90.,
                warmth: 0.,
                rescue: 0.,
                pack,
                interacted: false,
                swing: 0,
                hit: None,
                action: None,
                stance: Stance::Standing,
                progress: 0.,
            }),
            spy: None,
            clock: crate::clock::Clock::new(0),
            projects: default(),
            power: [0; 3],
            lock: [0.; 3],
            loot: default(),
            holes: [None; crate::fishing::PONDS],
            ground: default(),
            fires: default(),
            durability: default(),
            weapons: crate::combat::Damage::load(),
            signal: 0.,
            cooldown: 0.,
            breaches: 0,
            animals: crate::wildlife::population(),
            explore: default(),
            scout: default(),
            quest: default(),
            arsenal: default(),
            fronts: default(),
            workshop: default(),
            social: default(),
            evac: default(),
            fault: [0.; Site::ALL.len()],
        }
    }
    pub fn aboard(&self, i: usize) -> bool {
        self.evac.aboard(i)
    }

    pub fn active(&self, i: usize) -> bool {
        self.players[i].hp > 0. && !self.aboard(i)
    }

    pub fn indoors(&self, i: usize) -> bool {
        let pos = self.players[i].pos;
        crate::cabin::inside(pos) || island::hut_index(pos).is_some()
    }

    pub fn is_spy(&self, i: usize) -> bool {
        self.spy == Some(i)
    }
    pub fn powered(&self, i: usize) -> bool {
        self.power[i] == CAPACITY && self.lock[i] <= 0.
    }
    pub fn online(&self) -> usize {
        (0..self.power.len()).filter(|&i| self.powered(i)).count()
    }
    pub fn near_tower(&self, i: usize) -> Option<usize> {
        island::map()
            .towers
            .iter()
            .position(|p| p.distance_squared(self.players[i].pos) <= 3.2 * 3.2)
    }
    pub fn near_box(&self, i: usize) -> Option<usize> {
        island::map()
            .boxes
            .iter()
            .position(|p| p.distance_squared(self.players[i].pos) <= 2.3 * 2.3)
    }
    pub fn near_car(&self, i: usize) -> bool {
        self.players[i].pos.distance_squared(island::map().car) <= 4.0 * 4.0
    }
}
