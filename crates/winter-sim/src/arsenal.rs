use crate::{
    cabin, clock::HZ, combat, game::*, island, obstacles, scout, scout::SoundKind, sim::Input,
    wildlife,
};
use Supply::*;
use bevy::prelude::Vec2;
use serde::{Deserialize, Serialize};

const SECOND: u16 = HZ as u16;
const FULL_DRAW: u8 = 18;
const ARM: u16 = SECOND;
pub const USES: u8 = 24;
pub const DEVICES: usize = 8;
pub const SMOKE_RADIUS: f32 = 3.8;
pub const LIGHT_RADIUS: f32 = 12.;
const WEAPONS: [Supply; 11] = [
    Bow, Crossbow, Pistol, Rifle, Shotgun, Axe, Stick, Shovel, Pickaxe, Knife, Spear,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Reload(Supply),
    Repair(Supply),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Task {
    Disarm(u8, Supply),
    Release(u8),
}

impl Task {
    pub fn position(self, g: &Game) -> Vec2 {
        match self {
            Self::Disarm(n, _) => g
                .arsenal
                .devices
                .get(n as usize)
                .copied()
                .flatten()
                .map_or(Vec2::ZERO, |d| d.pos),
            Self::Release(n) => g.players.get(n as usize).map_or(Vec2::ZERO, |p| p.pos),
        }
    }
    pub fn seconds(self) -> f32 {
        match self {
            Self::Disarm(_, Mine) => 2.2,
            Self::Disarm(..) => 1.2,
            Self::Release(_) => 1.6,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Disarm(_, Mine) => "排雷",
            Self::Disarm(_, Alarm) => "拆警报器",
            Self::Disarm(_, Bait) => "收毒饵",
            Self::Disarm(..) => "拆捕兽夹",
            Self::Release(_) => "撬开捕兽夹",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Conditions {
    pub bleeding: u16,
    pub fracture: u16,
    pub poison: u16,
    pub frostbite: u16,
    pub fatigue: u16,
    pub wet: u16,
    pub caught: u8,
    #[serde(skip)]
    exposure: u16,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Kit {
    // Maintenance belongs to the survivor's kit by weapon type. Dropping,
    // cycling or recovering a thrown tool never resets its wear or chamber.
    wear: [u8; WEAPONS.len()],
    fired: [u8; 5],
    pub reloading: Option<Supply>,
    pub recovery: u8,
    pub conditions: Conditions,
    pub guarding: bool,
    pub last_damage: u16,
    charge: u8,
    pub drawing: Option<Supply>,
    notice: Option<Notice>,
    #[serde(skip)]
    display: u8,
    #[serde(skip)]
    impulse: Vec2,
    #[serde(skip)]
    stagger: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Notice {
    Full,
    Blocked,
    Repaired,
    NoScrap,
    NoStone,
    NoAmmo,
    GroundFull,
    Hit,
    Treated,
    Healthy,
}

impl Kit {
    fn tell(&mut self, notice: Notice) {
        self.notice = Some(notice);
        self.display = 45;
    }
    pub fn notice(&self) -> Option<&'static str> {
        Some(match self.notice? {
            Notice::Full => "布设已满 · 先拆除旧装置",
            Notice::Blocked => "前方无法布设 · 请换空地",
            Notice::Repaired => "武器已修复",
            Notice::NoScrap => "修复需要废料 ×1",
            Notice::NoStone => "缺少石料 · 或装备斧、矛后投掷",
            Notice::NoAmmo => "没有弹药 · 弓弩使用箭矢",
            Notice::GroundFull => "地面积物过多 · 先拾取掉落物",
            Notice::Hit => "命中目标",
            Notice::Treated => "已完成治疗",
            Notice::Healthy => "无需治疗 · 保留药品",
        })
    }
    pub fn durability(&self, weapon: Supply) -> u8 {
        WEAPONS
            .iter()
            .position(|&k| k == weapon)
            .map_or(USES, |n| USES - self.wear[n])
    }
    pub fn draw_percent(&self) -> u8 {
        let full = if self.drawing.is_some() {
            FULL_DRAW
        } else {
            combat::IMPACT
        };
        (100 * u16::from(self.charge.min(full)) / u16::from(full)) as u8
    }
    pub fn ready(&self, weapon: Supply, p: &Person) -> u16 {
        let Some(spec) = ranged(weapon) else { return 0 };
        let n = WEAPONS.iter().position(|&k| k == weapon).unwrap();
        u16::from(spec.capacity - self.fired[n]).min(p.count(spec.ammo))
    }
    fn wear(&mut self, kind: Supply) {
        if let Some(n) = WEAPONS.iter().position(|&k| k == kind) {
            self.wear[n] = (self.wear[n] + 1).min(USES);
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Device {
    pub pos: Vec2,
    pub kind: Supply,
    // Traps count down to armed. Smoke and light count down to expiry.
    pub ticks: u16,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub pos: Vec2,
    pub direction: Vec2,
    pub kind: Supply,
    pub travelled: f32,
    pub charged: bool,
    pub fired: u64,
}

// A close shot may begin and end between two client snapshots. Keep its
// terminal segment briefly, even when another round is already airborne.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Impact {
    pub shot: Shot,
    pub hit: bool,
    pub blocked: bool,
    pub tick: u64,
}

impl Impact {
    pub fn age(self, g: &Game) -> f32 {
        (g.clock.ticks - self.tick) as f32 * TICK
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Noise {
    pub pos: Vec2,
    pub kind: Supply,
    pub ticks: u8,
}

impl Noise {
    fn radius(self) -> f32 {
        match self.kind {
            Alarm | Mine => 30.,
            Shotgun | Rifle => 26.,
            Pistol | Flare => 19.,
            _ => 10.,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    pub kits: [Kit; SEATS],
    pub devices: [Option<Device>; DEVICES],
    pub shots: [Option<Shot>; SEATS],
    pub sounds: [Option<Noise>; SEATS],
    #[serde(skip)]
    snared: [u8; wildlife::COUNT],
    pub impacts: [Option<Impact>; SEATS],
}

impl State {
    pub fn latest(&self, i: usize) -> Option<Shot> {
        self.shots[i].or_else(|| self.impacts[i].map(|impact| impact.shot))
    }
}

pub struct Ranged {
    pub ammo: Supply,
    pub capacity: u8,
    pub range: f32,
    pub reload: u8,
}

pub fn ranged(kind: Supply) -> Option<Ranged> {
    let (ammo, capacity, range, reload) = match kind {
        Bow => (Arrow, 1, 16., 22),
        Crossbow => (Arrow, 1, 22., 46),
        Pistol => (Ammo, 6, 16., 37),
        Rifle => (Ammo, 3, 30., 54),
        Shotgun => (Ammo, 2, 10., 49),
        _ => return None,
    };
    Some(Ranged {
        ammo,
        capacity,
        range,
        reload,
    })
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    let p = &mut g.players[i];
    let kit = &mut g.arsenal.kits[i];
    let (Command::Reload(kind) | Command::Repair(kind)) = command;
    if p.equipped() != Some(kind) || p.stance == Stance::Attacking || kit.drawing.is_some() {
        return;
    }
    let Some(n) = WEAPONS.iter().position(|&k| k == kind) else {
        return;
    };
    match command {
        Command::Reload(_) => {
            let Some(spec) = ranged(kind) else { return };
            if kit.recovery == 0 && kit.fired[n] != 0 && p.has(spec.ammo) {
                kit.recovery = spec.reload;
                kit.reloading = Some(kind);
            }
        }
        Command::Repair(_) if kit.wear[n] > 0 => {
            if !p.has(Scrap) {
                kit.tell(Notice::NoScrap);
                return;
            }
            p.consume(Scrap, 1);
            kit.wear[n] = 0;
            kit.tell(Notice::Repaired);
            g.scout.feedback(i, SoundKind::Repair);
        }
        Command::Repair(_) => {}
    }
}

pub(super) fn soak(g: &mut Game, i: usize) {
    g.arsenal.kits[i].conditions.wet = 45 * SECOND;
}

pub(super) fn use_item(g: &mut Game, i: usize, index: u8, kind: Supply) {
    let p = &mut g.players[i];
    if index >= EQUIPPED || p.slot(index) != Some(kind) {
        return;
    }
    let kit = &mut g.arsenal.kits[i];
    let c = &mut kit.conditions;
    match kind {
        Bandage | Antidote | Splint => {
            match kind {
                Bandage if c.bleeding > 0 || p.hp < 100. => {
                    c.bleeding = 0;
                    p.hp = (p.hp + 16.).min(100.);
                }
                Antidote if c.poison > 0 => c.poison = 0,
                Splint if c.fracture > 0 => c.fracture = 0,
                _ => {
                    kit.tell(Notice::Healthy);
                    return;
                }
            }
            kit.tell(Notice::Treated);
        }
        Trap | Alarm | Mine | Smoke | Flare | Bait => {
            let pos = p.pos + p.forward() * 1.28;
            let devices = &mut g.arsenal.devices;
            if !island::walkable(pos)
                || !obstacles::reachable(p.pos, pos)
                || devices
                    .iter()
                    .flatten()
                    .any(|d| d.pos.distance_squared(pos) < 0.8 * 0.8)
            {
                kit.tell(Notice::Blocked);
                return;
            }
            let Some(slot) = devices.iter_mut().find(|s| s.is_none()) else {
                kit.tell(Notice::Full);
                return;
            };
            let ticks = match kind {
                Smoke => SECOND * 14,
                Flare => SECOND * 45,
                _ => ARM,
            };
            *slot = Some(Device { pos, kind, ticks });
        }
        _ => return,
    }
    p.spend_one(index);
    let pos = p.pos;
    match kind {
        Flare => sound(g, kind, pos),
        Smoke => scout::noise(g, pos, 10., SoundKind::Smoke),
        Bandage | Antidote | Splint => g.scout.feedback(i, SoundKind::Treat),
        _ => g.scout.feedback(i, SoundKind::Place),
    }
}

fn same_room(a: Vec2, b: Vec2) -> bool {
    cabin::inside(a) == cabin::inside(b) && island::hut_index(a) == island::hut_index(b)
}

fn covered(g: &Game, pos: Vec2, kind: Supply, radius: f32) -> bool {
    g.arsenal.devices.iter().flatten().any(|d| {
        d.kind == kind && d.pos.distance_squared(pos) <= radius * radius && same_room(pos, d.pos)
    })
}

pub fn smoke(g: &Game, p: Vec2) -> bool {
    covered(g, p, Smoke, SMOKE_RADIUS)
}
pub fn lit(g: &Game, p: Vec2) -> bool {
    covered(g, p, Flare, LIGHT_RADIUS)
}

pub(super) fn prompt(g: &Game, i: usize) -> Option<Interaction> {
    let p = &g.players[i];
    let task = |task| Some(Interaction::Work(Action::Arsenal(task)));
    if g.arsenal.kits[i].conditions.caught > 0 {
        return task(Task::Release(i as u8));
    }
    let facing = p.forward();
    let near = |pos: Vec2| {
        let delta = pos - p.pos;
        delta.length_squared() <= 1.8 * 1.8
            && facing.dot(delta) >= 0.48 * delta.length()
            && obstacles::reachable(p.pos, pos)
    };
    for (j, kit) in g.arsenal.kits.iter().enumerate() {
        if kit.conditions.caught > 0 && near(g.players[j].pos) {
            return task(Task::Release(j as u8));
        }
    }
    let (n, device) = g
        .arsenal
        .devices
        .iter()
        .enumerate()
        .filter_map(|(n, d)| {
            let d = d.as_ref()?;
            (!matches!(d.kind, Smoke | Flare) && near(d.pos)).then_some((n, d))
        })
        .min_by(|(_, a), (_, b)| {
            a.pos
                .distance_squared(p.pos)
                .total_cmp(&b.pos.distance_squared(p.pos))
        })?;
    if p.can_store(device.kind) {
        task(Task::Disarm(n as u8, device.kind))
    } else {
        Some(Interaction::Notice("背包已满"))
    }
}

pub(super) fn finish(g: &mut Game, i: usize, task: Task) {
    if prompt(g, i) != Some(Interaction::Work(Action::Arsenal(task))) {
        return;
    }
    match task {
        Task::Release(j) => {
            g.arsenal.kits[j as usize].conditions.caught = 0;
            g.scout.feedback(i, SoundKind::Repair);
        }
        Task::Disarm(n, kind) => {
            if g.players[i].store(kind) {
                g.arsenal.devices[n as usize] = None;
                g.scout.feedback(i, SoundKind::Equip);
            }
        }
    }
}

fn sound(g: &mut Game, kind: Supply, pos: Vec2) {
    let event = Noise {
        kind,
        pos,
        ticks: 6 * SECOND as u8,
    };
    let slot = g
        .arsenal
        .sounds
        .iter_mut()
        .min_by_key(|s| s.map_or(0, |e| e.ticks))
        .unwrap();
    *slot = Some(event);
    let cue = match kind {
        Pistol => SoundKind::Pistol,
        Rifle => SoundKind::Rifle,
        Shotgun => SoundKind::Shotgun,
        Alarm => SoundKind::Alarm,
        Trap => SoundKind::Trap,
        Mine => SoundKind::Mine,
        Flare => SoundKind::Flare,
        Stone => SoundKind::Strike,
        _ => unreachable!("only audible lures enter the wildlife noise list"),
    };
    scout::noise(g, pos, event.radius(), cue);
}

pub(super) fn lure(g: &Game, pos: Vec2) -> Option<Vec2> {
    let mut nearest = None;
    let mut distance = f32::MAX;
    let mut consider = |point: Vec2, radius: f32| {
        let d = pos.distance_squared(point);
        if d < distance && d < radius * radius && same_room(pos, point) {
            distance = d;
            nearest = Some(point);
        }
    };
    for d in g
        .arsenal
        .devices
        .iter()
        .flatten()
        .filter(|d| d.kind == Bait && d.ticks == 0)
    {
        consider(d.pos, 14.);
    }
    for e in g.arsenal.sounds.iter().flatten() {
        consider(e.pos, e.radius());
    }
    nearest
}

pub(super) fn snared(g: &Game, animal: usize) -> bool {
    g.arsenal.snared[animal] > 0
}
pub(super) fn guarding(g: &Game, i: usize) -> bool {
    g.arsenal.kits[i].guarding
}

fn clear_lane(start: Vec2, end: Vec2) -> bool {
    let legs = (start.distance(end) / 1.2).ceil().max(1.) as usize;
    let at = |n| start.lerp(end, n as f32 / legs as f32);
    (0..legs).all(|n| obstacles::reachable(at(n), at(n + 1)))
}

fn trigger(g: &mut Game, d: Device, target: Target) {
    match d.kind {
        Alarm => sound(g, Alarm, d.pos),
        Mine => {
            sound(g, Mine, d.pos);
            let damage = g.damage(Some(Mine));
            let inside =
                |pos: Vec2| pos.distance_squared(d.pos) <= 3.1 * 3.1 && clear_lane(d.pos, pos);
            for i in 0..SEATS {
                let pos = g.players[i].pos;
                if g.active(i) && inside(pos) {
                    g.players[i].hurt(damage);
                    let kit = &mut g.arsenal.kits[i];
                    kit.conditions.fracture = 60 * SECOND;
                    kit.stagger = 9;
                    kit.impulse = (pos - d.pos).normalize_or_zero() * 8.;
                }
            }
            for j in 0..wildlife::COUNT {
                if g.animals[j].hp > 0 && inside(g.animals[j].pos) {
                    g.hunt(j, damage);
                }
            }
        }
        Trap => {
            sound(g, Trap, d.pos);
            let damage = g.damage(Some(Trap));
            match target {
                Target::Player(i) => {
                    g.players[i].hurt(damage);
                    let c = &mut g.arsenal.kits[i].conditions;
                    c.caught = 6 * SECOND as u8;
                    c.fracture = 40 * SECOND;
                }
                Target::Animal(j) => {
                    g.hunt(j, damage);
                    g.animals[j].behavior = wildlife::Behavior::Idle;
                    g.arsenal.snared[j] = 6 * SECOND as u8;
                }
                _ => unreachable!(),
            }
        }
        Bait => match target {
            Target::Player(i) => g.arsenal.kits[i].conditions.poison = 14 * SECOND,
            Target::Animal(j) => g.hunt(j, g.damage(Some(Bait))),
            _ => unreachable!(),
        },
        _ => unreachable!(),
    }
}

fn devices(g: &mut Game) {
    for n in 0..DEVICES {
        let Some(d) = &mut g.arsenal.devices[n] else {
            continue;
        };
        d.ticks = d.ticks.saturating_sub(1);
        if d.ticks > 0 {
            continue;
        }
        let d = *d;
        if matches!(d.kind, Smoke | Flare) {
            g.arsenal.devices[n] = None;
            continue;
        }
        let trips = |pos: Vec2, radius: f32| {
            pos.distance_squared(d.pos) <= (0.32 + radius).powi(2)
                && obstacles::reachable(d.pos, pos)
        };
        let target = (0..SEATS)
            .find(|&j| g.active(j) && trips(g.players[j].pos, obstacles::RADIUS))
            .map(Target::Player)
            .or_else(|| {
                g.animals
                    .iter()
                    .position(|a| a.hp > 0 && trips(a.pos, a.kind.radius()))
                    .map(Target::Animal)
            });
        if let Some(target) = target {
            g.arsenal.devices[n] = None;
            trigger(g, d, target);
        }
    }
}

fn recover(g: &mut Game, i: usize) {
    let active = g.active(i);
    let p = &mut g.players[i];
    let kit = &mut g.arsenal.kits[i];
    kit.recovery = kit.recovery.saturating_sub(1);
    if kit.recovery == 0
        && let Some(kind) = kit.reloading.take()
    {
        let n = WEAPONS.iter().position(|&k| k == kind).unwrap();
        kit.fired[n] = 0;
    }
    kit.display = kit.display.saturating_sub(1);
    if kit.display == 0 {
        kit.notice = None;
    }
    kit.stagger = kit.stagger.saturating_sub(1);
    if !active {
        kit.conditions = Conditions::default();
        kit.guarding = false;
        kit.drawing = None;
        kit.charge = 0;
        return;
    }
    let c = &mut kit.conditions;
    c.caught = c.caught.saturating_sub(1);
    let warming = p.stance == Stance::Warming;
    let sleeping = p.stance == Stance::Sleeping;
    let resting = sleeping || warming || p.stance == Stance::Sitting;
    if p.heat <= 0. && !warming && !sleeping {
        c.exposure = c.exposure.saturating_add(1);
        if c.exposure >= SECOND * 8 {
            c.frostbite = 40 * SECOND;
        }
    } else {
        c.exposure = 0;
    }
    if p.exhausted && p.stamina < 1. {
        c.fatigue = 24 * SECOND;
    }
    c.fatigue = c.fatigue.saturating_sub(if resting { 12 } else { 1 });
    c.fracture = c.fracture.saturating_sub(if sleeping { 5 } else { 1 });
    c.frostbite = c
        .frostbite
        .saturating_sub(if warming || p.warmth > 0. { 8 } else { 1 });
    if c.wet > 0 {
        c.wet = c.wet.saturating_sub(if warming {
            12
        } else if sleeping {
            5
        } else {
            1
        });
        if !resting && !cabin::inside(p.pos) && island::hut_index(p.pos).is_none() {
            p.heat = (p.heat - 0.42 * TICK).max(0.);
        }
    }
    for (timer, damage) in [
        (&mut c.bleeding, g.weapons.arsenal.bleeding),
        (&mut c.poison, g.weapons.arsenal.poison),
    ] {
        if *timer > 0 {
            *timer -= 1;
            if timer.is_multiple_of(SECOND) {
                p.hurt(damage.get());
                if p.hp <= 0. {
                    break;
                }
            }
        }
    }
}

pub(super) fn tick(g: &mut Game) {
    for sound in g.arsenal.sounds.iter_mut() {
        if let Some(event) = sound {
            event.ticks -= 1;
            if event.ticks == 0 {
                *sound = None;
            }
        }
    }
    for t in &mut g.arsenal.snared {
        *t = t.saturating_sub(1);
    }
    for i in 0..SEATS {
        recover(g, i);
    }
    devices(g);
    for i in 0..SEATS {
        if g.arsenal.impacts[i].is_some_and(|impact| impact.age(g) >= 0.45) {
            g.arsenal.impacts[i] = None;
        }
        if let Some(shot) = g.arsenal.shots[i].take() {
            fly(g, i, shot);
        }
    }
}

pub(super) fn motion(g: &Game, i: usize, velocity: Vec2) -> Vec2 {
    let kit = &g.arsenal.kits[i];
    let c = &kit.conditions;
    if c.caught > 0 || !g.active(i) {
        return Vec2::ZERO;
    }
    if kit.stagger > 0 {
        return kit.impulse * (kit.stagger as f32 / 8.);
    }
    let pace = if c.fracture > 0 {
        0.56
    } else if c.frostbite > 0 {
        0.72
    } else if c.fatigue > 0 {
        0.82
    } else {
        1.
    };
    velocity * pace
}

fn hit(
    g: &mut Game,
    i: usize,
    target: Target,
    direction: Vec2,
    damage: u16,
    charged: bool,
    kind: Option<Supply>,
) -> u16 {
    let damage = if charged {
        damage.saturating_add(damage / 2)
    } else {
        damage
    };
    match target {
        Target::Player(j) => {
            let blocked = guarding(g, j) && g.players[j].forward().dot(direction) < -0.25;
            let damage = if blocked { damage.div_ceil(4) } else { damage };
            if kind != Some(Stone) {
                let cue = if blocked {
                    SoundKind::Strike
                } else {
                    SoundKind::Impact
                };
                scout::noise(g, g.players[j].pos, 12., cue);
            }
            crate::social::strike(g, i, j);
            g.players[j].hurt(damage);
            if !blocked {
                let kit = &mut g.arsenal.kits[j];
                kit.stagger = if charged { 9 } else { 6 };
                kit.impulse = direction
                    * if charged || kind == Some(Shotgun) {
                        8.
                    } else {
                        4.
                    };
                if charged || kind.is_some_and(Supply::ranged) || kind == Some(Spear) {
                    kit.conditions.bleeding = 8 * SECOND;
                }
            }
            damage
        }
        Target::Animal(j) => {
            if kind != Some(Stone) {
                scout::noise(g, g.animals[j].pos, 12., SoundKind::Impact);
            }
            g.hunt(j, damage);
            damage
        }
        _ => damage,
    }
}

pub(super) fn impact(g: &mut Game, i: usize, target: Target) -> u16 {
    let p = &g.players[i];
    let kind = p.equipped();
    let charged = g.arsenal.kits[i].charge >= combat::IMPACT && p.stamina >= 16.;
    let direction = p.forward();
    let damage = g.damage(kind);
    let damage = hit(g, i, target, direction, damage, charged, kind);
    if charged {
        g.players[i].stamina -= 16.;
    }
    let kit = &mut g.arsenal.kits[i];
    kit.last_damage = damage;
    if let Some(kind) = kind {
        kit.wear(kind);
    }
    damage
}

impl Shot {
    pub fn origin(self) -> Vec2 {
        self.pos - self.direction * self.travelled
    }
    pub fn age(self, g: &Game) -> f32 {
        (g.clock.ticks - self.fired) as f32 * TICK
    }
    pub fn range(self) -> f32 {
        let range = match self.kind {
            Axe => 8.,
            Spear => 12.,
            Stone => 10.,
            _ => ranged(self.kind).unwrap().range,
        };
        if self.charged { range * 1.25 } else { range }
    }
    fn recovery(self) -> Option<Supply> {
        match self.kind {
            Axe | Stone | Spear => Some(self.kind),
            Bow | Crossbow => Some(Arrow),
            _ => None,
        }
    }
    pub fn speed(self) -> f32 {
        match self.kind {
            Pistol | Rifle | Shotgun => 66.,
            Crossbow => 45.,
            Bow => 36.,
            _ => 22.,
        }
    }
    // Sweep along the whole segment, not just the frame endpoint. The
    // shotgun's widening pattern trades precision for range falloff.
    fn contact(self, g: &Game, i: usize, step: f32) -> Option<(Target, f32)> {
        let mut best = None;
        let mut closest = step;
        let mut consider = |target: Target, pos: Vec2, radius: f32| {
            let delta = pos - self.pos;
            let along = delta.dot(self.direction);
            let spread = if self.kind == Shotgun {
                0.09 * (self.travelled + along).max(0.)
            } else {
                0.06
            };
            let r = radius + spread;
            if along < 0. || along > closest + r {
                return;
            }
            let width = delta.perp_dot(self.direction);
            if width.abs() > r {
                return;
            }
            let distance = (along - (r * r - width * width).sqrt()).max(0.);
            if distance <= closest && clear_lane(self.pos, pos) {
                best = Some((target, distance));
                closest = distance;
            }
        };
        for (j, p) in g.players.iter().enumerate() {
            if i != j && g.active(j) {
                consider(Target::Player(j), p.pos, obstacles::RADIUS);
            }
        }
        for (j, a) in g.animals.iter().enumerate() {
            if a.hp > 0 {
                consider(Target::Animal(j), a.pos, a.kind.radius());
            }
        }
        best
    }
}

fn muzzle(g: &Game, i: usize, kind: Supply, charged: bool) -> Shot {
    let p = &g.players[i];
    Shot {
        pos: p.pos,
        direction: p.forward(),
        kind,
        travelled: 0.,
        charged,
        fired: g.clock.ticks,
    }
}

pub(super) fn aim(g: &Game, i: usize, kind: Supply) -> Option<Target> {
    let shot = muzzle(g, i, kind, g.arsenal.kits[i].charge >= FULL_DRAW);
    shot.contact(g, i, shot.range()).map(|(target, _)| target)
}

fn fly(g: &mut Game, i: usize, mut shot: Shot) {
    let step = (shot.speed() * TICK).min(shot.range() - shot.travelled);
    let next = shot.pos + shot.direction * step;
    let contact = shot.contact(g, i, step);
    let mut blocked = false;
    if let Some((target, distance)) = contact {
        shot.pos += shot.direction * distance;
        shot.travelled += distance;
        let mut damage = g.damage(Some(shot.kind));
        if shot.kind == Shotgun && shot.travelled > 5. {
            damage = damage.div_ceil(2);
        }
        hit(
            g,
            i,
            target,
            shot.direction,
            damage,
            shot.charged,
            Some(shot.kind),
        );
        g.arsenal.kits[i].tell(Notice::Hit);
    } else if island::walkable(next) && clear_lane(shot.pos, next) {
        shot.pos = next;
        shot.travelled += step;
        if shot.travelled < shot.range() {
            g.arsenal.shots[i] = Some(shot);
            return;
        }
    } else {
        // Stop at the near side of the obstruction, not at the previous
        // fixed step (up to 2.2 m away for a bullet).
        blocked = true;
        let (mut lo, mut hi) = (0., step);
        for _ in 0..6 {
            let mid = (lo + hi) * 0.5;
            let point = shot.pos + shot.direction * mid;
            if island::walkable(point) && clear_lane(shot.pos, point) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        shot.pos += shot.direction * lo;
        shot.travelled += lo;
    }
    g.arsenal.impacts[i] = Some(Impact {
        shot,
        hit: contact.is_some(),
        blocked,
        tick: g.clock.ticks,
    });
    if shot.kind == Stone {
        sound(g, Stone, shot.pos);
    } else if contact.is_none() && (blocked || shot.recovery().is_some()) {
        scout::noise(g, shot.pos, 8., SoundKind::Strike);
    }
    if let Some(kind) = shot.recovery() {
        g.spill(shot.pos, -shot.direction, Stack::one(kind));
    }
}

fn launch(g: &mut Game, i: usize, kind: Supply) {
    let charged = g.arsenal.kits[i].charge >= FULL_DRAW && g.players[i].stamina >= 16.;
    let shot = muzzle(g, i, kind, charged);
    let kit = &mut g.arsenal.kits[i];
    kit.drawing = None;
    kit.charge = 0;
    let p = &mut g.players[i];
    if shot.recovery().is_some()
        && g.ground.len()
            + g.arsenal
                .shots
                .iter()
                .flatten()
                .filter(|s| s.recovery().is_some())
                .count()
            >= LOOSE_SUPPLIES
    {
        kit.tell(Notice::GroundFull);
        return;
    }
    if let Some(spec) = ranged(kind) {
        if !p.has(spec.ammo) {
            kit.tell(Notice::NoAmmo);
            let cue = if spec.ammo == Ammo {
                SoundKind::DryFire
            } else {
                SoundKind::Reject
            };
            g.scout.feedback(i, cue);
            return;
        }
        // Ammo stays in its stack until fired, so a swap, drop, interrupted
        // reload or abandoned weapon can never duplicate a loaded round.
        p.consume(spec.ammo, 1);
        let n = WEAPONS.iter().position(|&k| k == kind).unwrap();
        kit.fired[n] += 1;
        if kit.fired[n] >= spec.capacity {
            kit.recovery = spec.reload;
            kit.reloading = Some(kind);
        } else {
            kit.recovery = match kind {
                Pistol => 9,
                Rifle => 20,
                _ => 15,
            };
        }
    } else {
        if kind == Stone {
            p.consume(Stone, 1);
        } else {
            p.remove(EQUIPPED);
        }
        kit.recovery = 20;
    }
    kit.wear(kind);
    if charged {
        p.stamina -= 16.;
    }
    g.arsenal.shots[i] = Some(shot);
    match kind {
        Pistol | Rifle | Shotgun => sound(g, kind, shot.pos),
        Bow => scout::noise(g, shot.pos, 8., SoundKind::Bow),
        Crossbow => scout::noise(g, shot.pos, 10., SoundKind::Crossbow),
        _ => scout::noise(g, shot.pos, 6., SoundKind::Swing),
    }
}

pub(super) fn combat_input(g: &mut Game, i: usize, input: &mut Input) -> bool {
    let p = &mut g.players[i];
    let kit = &mut g.arsenal.kits[i];
    kit.guarding = false;
    let hand = p.equipped();
    if p.stance == Stance::Attacking && p.swing < combat::SWING_TICKS {
        if p.swing < combat::IMPACT {
            kit.charge = if input.strike { kit.charge + 1 } else { 0 };
        } else {
            kit.charge = 0;
        }
        return false;
    }
    if kit.drawing.is_some_and(|kind| {
        if kind == Stone {
            !p.has(Stone)
        } else {
            hand != Some(kind)
        }
    }) || input.item.is_some()
        || input.activate
    {
        kit.drawing = None;
    }
    if kit.drawing.is_none() {
        kit.charge = 0;
    }
    let face = |p: &mut Person| {
        p.interrupt();
        if input.axis != [0, 0] {
            p.yaw = (input.axis[0] as f32).atan2(input.axis[1] as f32);
        }
    };
    if input.guard && !p.exhausted && p.stamina >= 1. {
        face(p);
        kit.drawing = None;
        kit.guarding = true;
        p.stamina -= 26. * TICK;
        if p.stamina < 1. {
            p.exhausted = true;
        }
        return true;
    }
    let drawing = kit.drawing;
    if !input.attack && !input.throw && drawing.is_none() {
        return false;
    }
    let kind = drawing.or_else(|| {
        if input.throw {
            Some(hand.filter(|k| matches!(k, Axe | Spear)).unwrap_or(Stone))
        } else {
            hand
        }
    });
    if kind.is_some_and(|k| kit.durability(k) == 0) || kit.recovery > 0 {
        input.attack = false;
        return false;
    }
    if !input.throw && drawing.is_none() && !hand.is_some_and(Supply::ranged) {
        kit.charge = u8::from(input.strike);
        return false;
    }
    let kind = kind.unwrap();
    face(p);
    if g.arsenal.shots[i].is_some() {
        return true;
    }
    if kind == Stone && !p.has(Stone) {
        kit.tell(Notice::NoStone);
        return true;
    }
    let held = if kind == Bow {
        input.strike
    } else {
        !kind.ranged() && input.throw
    };
    if held {
        kit.drawing = Some(kind);
        kit.charge = (kit.charge + 1).min(FULL_DRAW);
    } else {
        launch(g, i, kind);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::vec2;

    fn encounter(kind: Supply) -> Game {
        let mut g = Game::lobby();
        g.players[0].pos = vec2(0., 8.);
        g.players[0].yaw = 0.;
        g.players[0].pack[EQUIPPED as usize] = Some(Stack::one(kind));
        g.players[1].pos = vec2(0., 9.);
        g.players[1].yaw = std::f32::consts::PI;
        g
    }

    #[test]
    fn equal_range_lures_have_distinct_sounds_and_inaudible_events_stay_private() {
        let mut g = encounter(Stick);
        let origin = g.players[0].pos;
        g.players[2].pos = origin + Vec2::X * 31.;
        for kind in [Rifle, Shotgun, Alarm, Mine] {
            sound(&mut g, kind, origin);
        }
        let mut heard: Vec<_> = g.scout.sounds(1).collect();
        heard.sort_by_key(|event| event.serial);
        assert_eq!(
            heard.iter().map(|event| event.kind).collect::<Vec<_>>(),
            [
                SoundKind::Rifle,
                SoundKind::Shotgun,
                SoundKind::Alarm,
                SoundKind::Mine
            ]
        );
        g.players[2].pos = origin;
        assert!(g.scout.sounds(2).next().is_none());
    }

    #[test]
    fn an_empty_trigger_is_private_and_missing_arrows_do_not_click_like_a_gun() {
        for weapon in [Pistol, Rifle, Shotgun, Bow, Crossbow] {
            let mut g = encounter(weapon);
            g.players[0].pack[..EQUIPPED as usize].fill(None);
            let mut input = Input {
                attack: true,
                strike: true,
                ..Input::default()
            };
            combat_input(&mut g, 0, &mut input);
            input.attack = false;
            combat_input(&mut g, 0, &mut input);
            combat_input(&mut g, 0, &mut Input::default());
            let expected = match weapon {
                Bow | Crossbow => SoundKind::Reject,
                _ => SoundKind::DryFire,
            };
            assert!(g.scout.sounds(0).map(|s| s.kind).eq([expected]));
            assert!(g.scout.sounds(1).next().is_none());
            assert!(g.arsenal.sounds.iter().flatten().next().is_none());
            assert!(g.arsenal.shots[0].is_none());
            assert_eq!(g.arsenal.kits[0].durability(weapon), USES);
        }
    }

    #[test]
    fn a_fast_bolt_hits_once_between_steps_then_can_be_recovered() {
        let mut g = encounter(Crossbow);
        g.players[0].pack[1] = Some(Stack {
            kind: Arrow,
            count: 2,
        });
        let fire = Input {
            attack: true,
            ..Input::default()
        };
        combat_input(&mut g, 0, &mut fire.clone());
        tick(&mut g);
        combat_input(&mut g, 0, &mut fire.clone());
        tick(&mut g);
        assert_eq!(g.players[0].count(Arrow), 1);
        assert_eq!(g.players[1].hp, 100. - f32::from(g.damage(Some(Crossbow))));
        assert_eq!(g.ground[0].kind, Arrow);
        let impact = g.arsenal.impacts[0].unwrap();
        assert!(impact.hit && !impact.blocked);
        assert_eq!(impact.shot.pos, g.ground[0].pos);
        assert!(impact.shot.origin().distance(g.players[0].pos) < 0.001);
        assert!(impact.shot.travelled > 0.);
        g.pickup(0, 0);
        assert_eq!(g.players[0].count(Arrow), 2);
        assert!(g.ground.is_empty());
    }

    #[test]
    fn a_bullet_stops_at_the_wall_and_the_impact_outlives_a_skipped_frame() {
        let mut g = encounter(Pistol);
        let from = cabin::STOVE + Vec2::X * 1.8;
        g.players[0].pos = from;
        g.players[0].face(cabin::STOVE);
        g.players[0].pack[1] = Some(Stack::one(Ammo));
        g.clock.ticks = 12;
        launch(&mut g, 0, Pistol);
        g.clock.ticks += 1;
        tick(&mut g);
        let impact = g.arsenal.impacts[0].unwrap();
        assert!(impact.blocked && !impact.hit);
        assert!(impact.shot.travelled > 0.5 && impact.shot.travelled < 1.1);
        assert!(impact.shot.origin().distance(from) < 0.001);
        assert!(g.arsenal.shots[0].is_none());
        g.clock.ticks += 3;
        tick(&mut g);
        assert_eq!(g.arsenal.latest(0).unwrap().fired, 12);
        g.clock.ticks += HZ;
        tick(&mut g);
        assert!(g.arsenal.latest(0).is_none());
    }

    #[test]
    fn held_throw_is_one_weapon_and_guard_stops_bleeding_and_shove() {
        let mut g = encounter(Spear);
        let mut draw = Input {
            throw: true,
            ..Input::default()
        };
        for _ in 0..FULL_DRAW {
            combat_input(&mut g, 0, &mut draw);
        }
        combat_input(&mut g, 0, &mut Input::default());
        combat_input(
            &mut g,
            1,
            &mut Input {
                guard: true,
                ..Input::default()
            },
        );
        tick(&mut g);
        let damage = g.damage(Some(Spear));
        assert_eq!(
            g.players[1].hp,
            100. - f32::from((damage + damage / 2).div_ceil(4))
        );
        assert_eq!(motion(&g, 1, Vec2::ZERO), Vec2::ZERO);
        assert_eq!(g.arsenal.kits[1].conditions.bleeding, 0);
        assert!(!g.players[0].has(Spear));
        assert_eq!(g.ground[0].kind, Spear);
        assert_eq!(g.ground[0].count, 1);
    }

    #[test]
    fn disarming_a_mine_is_atomic_and_arm_delay_allows_retreat() {
        let mut g = encounter(Stick);
        g.players[0].pack[1] = Some(Stack::one(Mine));
        use_item(&mut g, 0, 1, Mine);
        tick(&mut g);
        assert_eq!(g.players[1].hp, 100.);
        let Some(Interaction::Work(Action::Arsenal(task))) = prompt(&g, 0) else {
            panic!()
        };
        finish(&mut g, 0, task);
        finish(&mut g, 0, task);
        assert_eq!(g.players[0].count(Mine), 1);
        let slot = g.players[0]
            .pack
            .iter()
            .position(|s| s.is_some_and(|s| s.kind == Mine))
            .unwrap();
        use_item(&mut g, 0, slot as u8, Mine);
        for _ in 0..ARM {
            tick(&mut g);
        }
        assert_eq!(g.players[0].hp, 100. - f32::from(g.damage(Some(Mine))));
        assert_eq!(g.players[1].hp, g.players[0].hp);
        finish(&mut g, 0, task);
        assert!(!g.players[0].has(Mine));
    }

    #[test]
    fn repair_checks_the_hand_and_spends_scrap_only_once() {
        let mut g = encounter(Axe);
        g.players[0].pack[1] = Some(Stack {
            kind: Scrap,
            count: 2,
        });
        g.arsenal.kits[0].wear(Axe);
        issue(&mut g, 0, Command::Repair(Pistol));
        assert_eq!(g.players[0].count(Scrap), 2);
        issue(&mut g, 0, Command::Repair(Axe));
        issue(&mut g, 0, Command::Repair(Axe));
        assert_eq!(g.players[0].count(Scrap), 1);
        assert_eq!(g.arsenal.kits[0].durability(Axe), USES);
    }
}
