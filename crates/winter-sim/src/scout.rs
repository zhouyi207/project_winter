use crate::{arsenal, cabin, clock::HZ, evac, fronts, game::*, island, obstacles, quest, social};
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

// Each row of the field map is one word. Only the observer's notebook travels
// over the wire. The bits survive darkness, blizzards and loss of radio contact.
pub const TILE: f32 = 6.;
pub const ROWS: usize = (2. * EDGE.y / TILE) as usize;
const COLS: usize = (2. * EDGE.x / TILE) as usize;
const _: () = assert!(COLS <= 32 && BOX_COUNT <= 32);

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Order {
    #[default]
    Auto,
    Follow,
    Wait,
    Wood,
    Search,
    Guard,
    Repair,
    Home,
    Rescue,
}

impl Order {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "自主行动",
            Self::Follow => "跟随我",
            Self::Wait => "原地等待",
            Self::Wood => "采木送回",
            Self::Search => "搜箱送电池",
            Self::Guard => "护卫我",
            Self::Repair => "采料维修",
            Self::Home => "返回考察站",
            Self::Rescue => "搜救倒地队友",
        }
    }
}

/// Public objective of a repair order, not a report of a bot's position,
/// inventory or activity. Guests can derive this from the same route progress.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repair {
    Build(Site),
    Patch(Site),
    Seal(Site),
    Relays,
    Standby(&'static str),
}

pub(super) fn available_relays(g: &Game) -> impl Iterator<Item = usize> + '_ {
    (0..g.power.len()).filter(|&t| g.power[t] < CAPACITY && g.lock[t] <= 0.)
}

pub fn repair(g: &Game, owner: usize) -> Repair {
    let route = g.quest.tracking(owner);
    let site = match route {
        Route::Boat => Site::Boat,
        Route::Plane if !g.built(Site::Bridge) => return Repair::Build(Site::Bridge),
        Route::Plane => Site::Plane,
        Route::Car => Site::Generator,
    };
    if g.fault[site as usize] > 0. {
        return Repair::Patch(site);
    }
    if !g.built(site) {
        return Repair::Build(site);
    }
    if fronts::leaking(g, route) {
        return Repair::Seal(site);
    }
    if route == Route::Car {
        if g.fault[Site::Radio as usize] > 0. {
            return Repair::Patch(Site::Radio);
        }
        if g.online() < 2 {
            return if available_relays(g).next().is_some() {
                Repair::Relays
            } else {
                Repair::Standby("等待信号塔解除锁定")
            };
        }
    }
    // Re-evaluate on every order decision: changing routes or losing power
    // resumes work without taking over the crew's journal or puzzle controls.
    Repair::Standby(quest::requirement(g, route).unwrap_or_else(|| match route {
        Route::Car if !g.built(Site::Radio) => "请到电台发送求救信号",
        Route::Car if g.signal < GOAL => "等待求救信号送达",
        Route::Plane if g.storm() => "等待暴风雪结束",
        _ => "维修完成，准备登乘",
    }))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Command {
    Select(u8),
    Give(u8, Order),
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Fix {
    pos: Vec2,
    until: u64,
}

// Unit variants keep the cue in the single postcard byte formerly used for
// the radius. Neither the source's position nor its identity leaves the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SoundKind {
    Pistol,
    Rifle,
    Shotgun,
    Bow,
    Crossbow,
    Swing,
    Strike,
    Impact,
    Alarm,
    Trap,
    Mine,
    Flare,
    Smoke,
    Chop,
    MineRock,
    Ice,
    Gather,
    Pickup,
    Drop,
    Equip,
    Eat,
    Treat,
    Place,
    Craft,
    Repair,
    Search,
    Cast,
    Bite,
    Reel,
    Dig,
    Pour,
    Ignite,
    PowerOn,
    PowerOff,
    Radio,
    Mark,
    Page,
    Confirm,
    Reject,
    Avalanche,
    DryFire,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Sound {
    pub serial: u16,
    pub volume: u8,
    pub kind: SoundKind,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Notebook {
    rows: [u32; ROWS],
    boxes: u32,
    radio: [Option<Fix>; SEATS],
    flags: [Option<Fix>; SEATS],
    select: Option<u8>,
    sounds: [Option<Sound>; 4],
    serial: u16,
}

fn tile(pos: Vec2) -> UVec2 {
    ((pos + EDGE) / TILE)
        .as_uvec2()
        .min(uvec2(COLS as u32 - 1, ROWS as u32 - 1))
}

impl Notebook {
    fn dot(&mut self, pos: Vec2) {
        let p = tile(pos);
        self.rows[p.y as usize] |= 1 << p.x;
    }

    fn reveal(&mut self, pos: Vec2, radius: f32) {
        let lo = tile(pos - Vec2::splat(radius));
        let hi = tile(pos + Vec2::splat(radius));
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let center = (vec2(x as f32, y as f32) + 0.5) * TILE - EDGE;
                if center.distance_squared(pos) <= radius * radius {
                    self.rows[y as usize] |= 1 << x;
                }
            }
        }
        self.dot(pos);
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Assignment {
    pub owner: usize,
    pub order: Order,
    #[serde(skip)]
    pub anchor: Vec2,
    #[serde(skip)]
    pub returning: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct State {
    books: [Option<Notebook>; SEATS],
    tasks: [Option<Assignment>; SEATS],
    // A monotonic snow-coverage counter. Prints use differences, so even a
    // client missing snapshots erases old evidence at the host's rate.
    pub snow: u32,
}

impl State {
    pub fn ordered(&self, i: usize) -> bool {
        self.tasks[i].is_some()
    }

    pub fn order(&self, owner: usize, bot: usize) -> Option<Order> {
        self.tasks[bot]
            .filter(|a| a.owner == owner)
            .map(|a| a.order)
    }

    pub(super) fn assignment(&self, i: usize) -> Option<Assignment> {
        self.tasks[i]
    }

    pub fn rows(&self, i: usize) -> &[u32; ROWS] {
        self.books[i].as_ref().map_or(&[0; ROWS], |book| &book.rows)
    }

    pub fn found_box(&self, i: usize, b: usize) -> bool {
        self.books[i]
            .as_ref()
            .is_some_and(|book| book.boxes & (1 << b) != 0)
    }

    fn hear(&mut self, i: usize, kind: SoundKind, volume: u8) {
        let book = self.books[i].get_or_insert_default();
        book.serial = book.serial.wrapping_add(1);
        let slot = book.serial as usize % book.sounds.len();
        book.sounds[slot] = Some(Sound {
            serial: book.serial,
            volume,
            kind,
        });
    }

    // A confirmed inventory or menu result belongs only to its owner.
    pub(super) fn feedback(&mut self, i: usize, kind: SoundKind) {
        self.hear(i, kind, u8::MAX);
    }

    pub fn sounds(&self, i: usize) -> impl Iterator<Item = Sound> + '_ {
        self.books[i]
            .iter()
            .flat_map(|book| book.sounds.iter().flatten().copied())
    }
}

pub(super) fn setup(g: &mut Game, _seed: u32) {
    g.scout = State::default();
    for book in &mut g.scout.books {
        let b = book.get_or_insert_default();
        b.reveal(BASE, 10.);
        b.reveal(HEARTH, 8.);
    }
}

pub(super) fn same_room(a: Vec2, b: Vec2) -> bool {
    cabin::inside(a) == cabin::inside(b) && island::hut_index(a) == island::hut_index(b)
}

// Contact in the dark is limited to arm's reach. Beyond that, light must
// reach the subject, not just the observer. The renderer feathers these edges.
pub const DARK_SIGHT: f32 = 2.5;
pub const TORCH_RADIUS: f32 = 6.;
pub const FIRE_RADIUS: f32 = 7.5;
const DAY_SIGHT: f32 = 13.;

pub fn torch_lit(g: &Game, i: usize) -> bool {
    g.phase == Phase::Playing
        && g.active(i)
        && g.players[i].equipped() == Some(Supply::Torch)
        && !g.quest.carrying(i)
}

pub fn illuminated(g: &Game, pos: Vec2) -> bool {
    let near = |p: Vec2, radius: f32| p.distance_squared(pos) <= radius * radius;
    arsenal::lit(g, pos)
        || (0..SEATS).any(|i| {
            torch_lit(g, i)
                && near(g.players[i].pos, TORCH_RADIUS)
                && same_room(g.players[i].pos, pos)
        })
        || !cabin::inside(pos)
            && island::hut_index(pos).is_none()
            && (near(FIRE, FIRE_RADIUS)
                || crate::workshop::lit(g, pos)
                || g.fires.iter().any(|&p| near(p, FIRE_RADIUS)))
}

fn limit(g: &Game, i: usize) -> f32 {
    if arsenal::smoke(g, g.players[i].pos) {
        return DARK_SIGHT;
    }
    let radius = DAY_SIGHT * (1. - 0.62 * fronts::fog(g));
    if g.storm() { radius.min(6.) } else { radius }
}

fn sight(g: &Game, i: usize) -> f32 {
    let daylight = DARK_SIGHT.lerp(DAY_SIGHT, fronts::light(g));
    let local = if torch_lit(g, i) {
        TORCH_RADIUS
    } else {
        DARK_SIGHT
    };
    daylight.max(local).min(limit(g, i))
}

impl Game {
    pub fn discovered(&self, i: usize, pos: Vec2) -> bool {
        let cell = tile(pos);
        self.scout.rows(i)[cell.y as usize] & (1 << cell.x) != 0
    }

    // Visual contact only. A radio message is a dated fix, never permission
    // to render the sender or poll their current coordinates through a wall.
    pub fn visible_to(&self, i: usize, j: usize) -> bool {
        i == j || !self.aboard(j) && sees(self, i, self.players[j].pos)
    }
}

pub(super) fn sees(g: &Game, i: usize, b: Vec2) -> bool {
    let a = g.players[i].pos;
    let d = a.distance_squared(b);
    if d > DAY_SIGHT * DAY_SIGHT || !same_room(a, b) {
        return false;
    }
    if g.indoors(i) {
        return true;
    }
    d <= limit(g, i).powi(2)
        && (d <= DARK_SIGHT * DARK_SIGHT || !arsenal::smoke(g, b))
        && (d <= DARK_SIGHT.lerp(DAY_SIGHT, fronts::light(g)).powi(2) || illuminated(g, b))
        && clear(a, b)
}

pub(super) fn clear(a: Vec2, b: Vec2) -> bool {
    let steps = (a.distance(b) / 1.5).ceil() as u32;
    (0..steps).all(|n| {
        let at = |k: u32| a.lerp(b, k as f32 / steps as f32);
        obstacles::reachable(at(n), at(n + 1))
    })
}

pub fn selected(g: &Game, i: usize) -> Option<usize> {
    let available = |&j: &usize| !g.humans[j] && g.active(j);
    g.scout.books[i]
        .as_ref()
        .and_then(|b| b.select)
        .map(usize::from)
        .filter(available)
        .or_else(|| (0..SEATS).find(available))
}

pub(super) fn issue(g: &mut Game, i: usize, command: Command) {
    let (Command::Select(id) | Command::Give(id, _)) = command;
    let bot = usize::from(id);
    if g.phase != Phase::Playing
        || bot >= SEATS
        || g.humans[bot]
        || !g.active(bot)
        || !g.humans[i]
        || !g.active(i)
    {
        return;
    }
    match command {
        Command::Select(id) => g.scout.books[i].get_or_insert_default().select = Some(id),
        Command::Give(_, order) => {
            if selected(g, i) != Some(bot) || g.scout.tasks[bot].is_some_and(|a| a.owner != i) {
                return;
            }
            g.scout.tasks[bot] = (order != Order::Auto).then_some(Assignment {
                owner: i,
                order,
                anchor: g.players[bot].pos,
                returning: false,
            });
        }
    }
}

pub(super) fn tick(g: &mut Game) {
    g.scout.snow = g.scout.snow.wrapping_add(match g.weather() {
        Weather::Clear => 1,
        Weather::Snow => 3,
        Weather::Blizzard => 9,
    });
    for i in 0..SEATS {
        if let Some(mut a) = g.scout.tasks[i] {
            let p = &g.players[i];
            if g.humans[i]
                || !g.active(i)
                || !g.humans[a.owner]
                || g.aboard(a.owner)
                || !g.active(a.owner) && g.players[a.owner].rescue <= 0.
            {
                g.scout.tasks[i] = None;
            } else {
                let cargo = match a.order {
                    Order::Wood => Some((Supply::Wood, 4)),
                    Order::Search => Some((Supply::Cell, 1)),
                    _ => None,
                };
                if let Some((kind, count)) = cargo {
                    if a.returning && !p.has(kind) {
                        a.order = Order::Follow;
                        a.returning = false;
                    } else if p.count(kind) >= count {
                        a.returning = true;
                    }
                    g.scout.tasks[i] = Some(a);
                }
            }
        }
        if !g.active(i) || g.indoors(i) {
            continue;
        }
        let pos = g.players[i].pos;
        let radius = sight(g, i);
        let book = g.scout.books[i].get_or_insert_default();
        book.reveal(pos, radius);
        for (n, &p) in island::map().boxes.iter().enumerate() {
            if book.boxes & (1 << n) == 0 && pos.distance_squared(p) <= radius.min(5.).powi(2) {
                book.boxes |= 1 << n;
                book.dot(p);
            }
        }
    }
}

fn blocked(g: &Game) -> bool {
    g.storm() || fronts::interference(g)
}

pub(super) fn report(g: &mut Game, sender: usize) {
    if g.indoors(sender) || blocked(g) || !g.active(sender) {
        return;
    }
    let fix = Fix {
        pos: g.players[sender].pos,
        until: g.clock.ticks + HZ * 10,
    };
    for i in 0..SEATS {
        if i != sender && !g.indoors(i) && social::gain(g, sender, i, true) > 0. {
            let book = g.scout.books[i].get_or_insert_default();
            book.radio[sender] = Some(fix);
            book.dot(fix.pos);
        }
    }
}

pub(super) fn mark(g: &mut Game, i: usize) {
    if g.phase != Phase::Playing || !g.active(i) || g.indoors(i) {
        return;
    }
    let pos = g.players[i].pos;
    let fix = Fix {
        pos,
        until: g.clock.ticks + HZ * 45,
    };
    let mut broadcast = false;
    for j in 0..SEATS {
        if !g.active(j) || g.indoors(j) {
            continue;
        }
        let remote = j != i && !blocked(g) && social::gain(g, i, j, true) > 0.;
        if remote || g.visible_to(j, i) {
            let book = g.scout.books[j].get_or_insert_default();
            book.flags[i] = Some(fix);
            book.dot(pos);
            g.scout.feedback(j, SoundKind::Mark);
            broadcast |= remote;
        }
    }
    if broadcast {
        social::broadcast(g, i);
    }
}

pub fn flag(g: &Game, i: usize, owner: usize) -> Option<Vec2> {
    let f = g.scout.books[i].as_ref()?.flags[owner]?;
    (g.clock.ticks < f.until && !g.indoors(i)).then_some(f.pos)
}

pub fn last_radio(g: &Game, i: usize, sender: usize) -> Option<Vec2> {
    let f = g.scout.books[i].as_ref()?.radio[sender]?;
    (g.clock.ticks < f.until && !g.indoors(i) && !blocked(g)).then_some(f.pos)
}

pub fn gain(g: &Game, i: usize, pos: Vec2, range: f32) -> f32 {
    let listener = g.players[i].pos;
    let d = listener.distance_squared(pos);
    if d >= range * range {
        return 0.;
    }
    let wall = if !same_room(listener, pos) {
        0.18
    } else if clear(listener, pos) {
        1.
    } else {
        0.55
    };
    let wind = if g.storm() && !g.indoors(i) { 0.66 } else { 1. };
    (1. - d.sqrt() / range) * wall * wind
}

// Dispatch at emission, not at receipt. A distant player cannot learn the
// location of a gunfight from the payload or walk into an old sound.
pub(super) fn noise(g: &mut Game, pos: Vec2, range: f32, kind: SoundKind) {
    for i in 0..SEATS {
        let volume = (gain(g, i, pos, range) * 255.).round() as u8;
        if volume > 0 {
            g.scout.hear(i, kind, volume);
        }
    }
}

pub fn redact(g: &mut Game, i: usize) {
    let viewer = evac::watch(g, i);
    for j in 0..SEATS {
        if j != viewer {
            g.scout.books[j] = None;
        }
        if (g.workshop.strikes[j].is_some() || g.workshop.transfers[j].is_some())
            && !g.visible_to(viewer, j)
        {
            g.workshop.strikes[j] = None;
            g.workshop.transfers[j] = None;
        }
        // The party can see that a bot is busy. Its destination and cargo
        // are host-only even for the issuer.
        if let Some(a) = &mut g.scout.tasks[j] {
            a.anchor = Vec2::ZERO;
            a.returning = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expedition() -> Game {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        setup(&mut g, 7397);
        g
    }

    #[test]
    fn walking_back_retains_personal_box_discovery_but_a_rematch_does_not() {
        let mut g = expedition();
        let land = island::map();
        let (n, &site) = land
            .boxes
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| {
                a.distance_squared(BASE)
                    .total_cmp(&b.distance_squared(BASE))
            })
            .unwrap();
        assert!(g.discovered(0, BASE));
        assert!(!g.discovered(0, site));
        g.players[0].pos = site + Vec2::Y;
        tick(&mut g);
        g.players[0].pos = HEARTH;
        tick(&mut g);
        assert!(g.discovered(0, site) && g.scout.found_box(0, n));
        assert!(!g.discovered(1, site) && !g.scout.found_box(1, n));
        let mut frame = g.clone();
        redact(&mut frame, 1);
        assert!(!frame.discovered(0, site) && !frame.scout.found_box(0, n));
        assert!(frame.discovered(1, BASE));
        setup(&mut g, 7397);
        assert!(!g.discovered(0, site) && !g.scout.found_box(0, n));
    }

    #[test]
    fn light_belongs_to_the_source_and_smoke_still_blocks_witnesses() {
        let mut g = expedition();
        g.clock
            .depart(crate::departure::Hour::Night, Weather::Clear);
        let a = vec2(0., 2.);
        let b = a + Vec2::X * 4.;
        g.players[0].pos = a;
        g.players[1].pos = b;
        // The observer is next to the fire; the other player is past its edge.
        assert!(illuminated(&g, a));
        assert!(!illuminated(&g, b));
        assert!(!g.visible_to(0, 1));
        let hand = EQUIPPED as usize;
        g.players[1].pack[hand] = Some(Stack::one(Supply::Torch));
        assert!(g.visible_to(0, 1));
        g.quest.motor = quest::Motor::Carried(1);
        assert!(!g.visible_to(0, 1));
        g.quest.motor = quest::Motor::Buried;
        g.players[1].hp = 0.;
        assert!(!illuminated(&g, b));
        g.players[1].hp = 100.;
        g.players[1].pack.swap(0, hand);
        assert!(!g.visible_to(0, 1));
        g.fires = vec![b + Vec2::X].into();
        assert!(g.visible_to(0, 1));
        g.fires = Default::default();
        let device = |kind| {
            Some(arsenal::Device {
                pos: b,
                kind,
                ticks: 30,
            })
        };
        g.arsenal.devices[0] = device(Supply::Flare);
        assert!(g.visible_to(0, 1));
        g.arsenal.devices[1] = device(Supply::Smoke);
        assert!(!g.visible_to(0, 1));
        g.arsenal.devices.fill(None);
        g.clock.depart(crate::departure::Hour::Noon, Weather::Clear);
        assert!(g.visible_to(0, 1));
    }

    #[test]
    fn a_flame_inside_a_hut_does_not_light_the_other_side_of_the_door() {
        let mut g = expedition();
        let room = island::map().huts[0];
        g.players[1].pos = room;
        g.players[1].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Torch));
        assert!(illuminated(&g, room));
        assert!(!illuminated(&g, room + Vec2::Y * 2.));
    }

    #[test]
    fn distant_radio_reports_are_snapshots_not_live_tracking() {
        let mut g = expedition();
        let point = island::map().towers[0] + Vec2::Y * 2.;
        g.players[0].pos = point;
        for p in &mut g.players[..3] {
            p.store(Supply::Radio);
        }
        g.social.radios[2].channel = 2;
        mark(&mut g, 0);
        g.players[0].pos += Vec2::X * 3.;
        assert!(!g.visible_to(1, 0));
        assert_eq!(last_radio(&g, 1, 0), Some(point));
        assert_eq!(flag(&g, 1, 0), Some(point));
        assert!(g.discovered(1, point));
        assert_eq!(last_radio(&g, 2, 0), None);
        assert_eq!(flag(&g, 2, 0), None);
        assert_eq!(g.scout.sounds(1).next().unwrap().kind, SoundKind::Mark);
        assert!(g.scout.sounds(2).next().is_none());
        g.clock.ticks += HZ * 11;
        assert_eq!(last_radio(&g, 1, 0), None);
        assert_eq!(flag(&g, 1, 0), Some(point));
        g.clock.ticks += HZ * 35;
        assert_eq!(flag(&g, 1, 0), None);
    }

    #[test]
    fn cabin_walls_hide_marks_and_muffle_footsteps() {
        let mut g = expedition();
        g.players[0].pos = cabin::DOOR - Vec2::Y;
        g.players[1].pos = cabin::DOOR + Vec2::Y;
        mark(&mut g, 0);
        assert!(!g.visible_to(1, 0));
        assert_eq!(flag(&g, 1, 0), None);
        let behind_wall = gain(&g, 1, g.players[0].pos, 8.);
        assert!(behind_wall > 0. && behind_wall < gain(&g, 1, g.players[1].pos + Vec2::Y * 2., 8.));
        g.players[2].pos = island::map().towers[2];
        let pos = g.players[0].pos;
        noise(&mut g, pos, 8., SoundKind::Chop);
        let heard = g.scout.sounds(1).next().unwrap();
        assert_eq!(heard.kind, SoundKind::Chop);
        assert_eq!(heard.volume, (behind_wall * 255.).round() as u8);
        assert!(g.scout.sounds(2).next().is_none());
    }

    #[test]
    fn a_stale_or_competing_order_cannot_hijack_a_teammate() {
        let mut g = expedition();
        g.humans[1] = true;
        issue(&mut g, 0, Command::Select(255));
        issue(&mut g, 0, Command::Give(1, Order::Wait));
        assert!(!g.scout.ordered(1));
        issue(&mut g, 0, Command::Select(3));
        issue(&mut g, 0, Command::Give(2, Order::Wood));
        assert!(!g.scout.ordered(2));
        issue(&mut g, 0, Command::Give(3, Order::Guard));
        issue(&mut g, 1, Command::Select(3));
        issue(&mut g, 1, Command::Give(3, Order::Home));
        assert_eq!(g.scout.order(0, 3), Some(Order::Guard));
        g.humans[0] = false;
        tick(&mut g);
        assert!(!g.scout.ordered(3));
    }
}
