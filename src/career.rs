use crate::menu::{Desk, Menu, Mode, Panel, options::Draft};
use bevy::{input::keyboard::KeyboardInput, prelude::*};
use serde::{Deserialize, Serialize};
use winter_controls::{Settings, archive::Archive};
use winter_sim::{
    evac::Record,
    game::{End, Game, Phase, Route, SEATS},
};

pub(crate) fn plugin(app: &mut App) {
    let (mut archive, mut book) = Archive::<Book>::open("career.ron");
    book.validate();
    let mut saved = book.clone();
    app.insert_resource(Career { book, ..default() })
        .add_systems(
            Update,
            (
                input
                    .after(crate::hud::navigate)
                    .before(crate::session::update),
                // A host can dismiss the result in Update. Guests first receive it
                // in that same system, before the one-shot PostUpdate results UI.
                settle.before(crate::session::update).run_if(not(guest)),
                settle.after(crate::session::update).run_if(guest),
            ),
        )
        .add_systems(Last, move |career: Res<Career>| {
            if career.is_changed() && career.book != saved {
                archive.save(&career.book);
                saved.clone_from(&career.book);
            }
        });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Wardrobe,
    Gear,
    Sets,
    Profile,
    Rewards,
    Store,
    Confirm(Item, Trade),
    Redeem,
}

impl Section {
    pub(crate) fn fitting(self) -> bool {
        !matches!(self, Self::Profile | Self::Rewards | Self::Redeem)
    }

    pub(crate) fn store(self) -> bool {
        matches!(
            self,
            Self::Store | Self::Confirm(..) | Self::Redeem | Self::Rewards
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Suit(usize),
    Wear(Slot, Option<Dye>),
    Turn(i8),
    Shuffle,
    Save(usize),
    Load(usize),
    Preview(Item),
    Trade(Item, Trade),
    Badge(Option<Badge>),
    FocusCode,
    FillCode,
    Redeem,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Trade {
    Buy,
    Return,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Slot {
    #[default]
    Lamp,
    Scarf,
}

impl Slot {
    pub(crate) const ALL: [Self; 2] = [Self::Lamp, Self::Scarf];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Lamp => "头灯",
            Self::Scarf => "围巾",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) enum Dye {
    Gold,
    #[default]
    Jade,
    Red,
    Lilac,
}

impl Dye {
    pub(crate) const ALL: [Self; 4] = [Self::Gold, Self::Jade, Self::Red, Self::Lilac];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Gold => "暖阳",
            Self::Jade => "碧湾",
            Self::Red => "山莓",
            Self::Lilac => "暮紫",
        }
    }

    pub(crate) fn color(self) -> Color {
        match self {
            Self::Gold => Color::srgb_u8(255, 175, 39),
            Self::Jade => Color::srgb_u8(37, 234, 192),
            Self::Red => Color::srgb_u8(246, 42, 75),
            Self::Lilac => Color::srgb_u8(185, 119, 255),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Item(pub(crate) Slot, pub(crate) Dye);

impl Item {
    pub(crate) fn price(self) -> u32 {
        match self.1 {
            Dye::Gold => 0,
            Dye::Jade => 50,
            Dye::Red => 70,
            Dye::Lilac => 90,
        }
    }
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Gear([Option<Dye>; Slot::ALL.len()]);

impl Gear {
    pub(crate) fn at(self, slot: Slot) -> Option<Dye> {
        self.0[slot as usize]
    }

    fn set(&mut self, slot: Slot, dye: Option<Dye>) {
        self.0[slot as usize] = dye;
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Outfit {
    pub(crate) suit: usize,
    pub(crate) gear: Gear,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Badge {
    First,
    Trail,
    Mechanic,
    Rescue,
    Veteran,
}

impl Badge {
    pub(crate) const ALL: [Self; 5] = [
        Self::First,
        Self::Trail,
        Self::Mechanic,
        Self::Rescue,
        Self::Veteran,
    ];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::First => "初雪留痕",
            Self::Trail => "荒野行者",
            Self::Mechanic => "机修能手",
            Self::Rescue => "风雪援手",
            Self::Veteran => "极地先锋",
        }
    }

    pub(crate) fn progress(self, s: &Stats) -> (&'static str, u32, u32, u32) {
        match self {
            Self::First => ("完成对局", s.rounds, 1, 30),
            Self::Trail => ("行进米数", s.meters, 1500, 50),
            Self::Mechanic => ("参与维修", s.repairs, 10, 60),
            Self::Rescue => ("救起队友", s.rescues, 1, 80),
            Self::Veteran => ("阵营获胜", s.wins, 5, 100),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
enum Objective {
    Search,
    Trek,
    Repair,
    Support,
    Passage(Route),
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Commission {
    objective: Objective,
    pub(crate) progress: u16,
}

impl Commission {
    fn new(objective: Objective) -> Self {
        Self {
            objective,
            progress: 0,
        }
    }

    pub(crate) fn title(self) -> &'static str {
        match self.objective {
            Objective::Search => "搜寻补给",
            Objective::Trek => "雪原徒步",
            Objective::Repair => "设施维修",
            Objective::Support => "队伍支援",
            Objective::Passage(route) => route.name(),
        }
    }

    pub(crate) fn goal(self) -> u16 {
        match self.objective {
            Objective::Search => 4,
            Objective::Trek => 700,
            Objective::Repair => 3,
            Objective::Support => 5,
            Objective::Passage(_) => 2,
        }
    }

    pub(crate) fn task(self) -> String {
        let goal = self.goal();
        match self.objective {
            Objective::Search => format!("开启 {goal} 个物资箱"),
            Objective::Trek => format!("行进 {goal} 米"),
            Objective::Repair => format!("参与维修 {goal} 次"),
            Objective::Support => format!("交付 {goal} 份物资或救起 1 人"),
            Objective::Passage(route) => {
                format!("胜利 {goal} 次 · 乘{}脱险额外算 1 次", route.name())
            }
        }
    }

    pub(crate) fn bonus(self) -> u32 {
        match self.objective {
            Objective::Search | Objective::Trek => 15,
            Objective::Repair | Objective::Support => 20,
            Objective::Passage(_) => 25,
        }
    }

    fn advance(&mut self, row: &Record, meters: u32, won: bool) {
        let amount = match self.objective {
            Objective::Search => row.crates,
            Objective::Trek => meters.min(self.goal().into()) as u16,
            Objective::Repair => row.repairs,
            Objective::Support if row.rescues > 0 => self.goal(),
            Objective::Support => row.materials,
            Objective::Passage(route) => {
                u16::from(won) + u16::from(row.escaped && row.route == Some(route))
            }
        };
        self.progress = self.progress.saturating_add(amount).min(self.goal());
    }

    pub(crate) fn complete(self) -> bool {
        self.progress >= self.goal()
    }

    // A completed slot rotates only for the next round. Neither surplus
    // progress nor another action in the same report counts towards it.
    pub(crate) fn next(self) -> Self {
        if !self.complete() {
            return self;
        }
        use Objective::*;
        Self::new(match self.objective {
            Search => Trek,
            Trek => Search,
            Repair => Support,
            Support => Repair,
            Passage(Route::Car) => Passage(Route::Boat),
            Passage(Route::Boat) => Passage(Route::Plane),
            Passage(Route::Plane) => Passage(Route::Car),
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Receipt {
    pub(crate) base: u32,
    pub(crate) bonus: u32,
    pub(crate) commissions: [Commission; 3],
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Stats {
    pub(crate) rounds: u32,
    pub(crate) wins: u32,
    pub(crate) escapes: u32,
    pub(crate) meters: u32,
    pub(crate) repairs: u32,
    pub(crate) rescues: u32,
    pub(crate) supplies: u32,
    pub(crate) crates: u32,
    pub(crate) breaches: u32,
    pub(crate) seconds: u64,
    pub(crate) last: Option<Report>,
}

impl Stats {
    // The last settled board is also the save point for unfinished work.
    pub(crate) fn commissions(&self) -> [Commission; 3] {
        match self.last.and_then(|last| last.receipt) {
            Some(receipt) => receipt.commissions.map(Commission::next),
            None => [
                Objective::Search,
                Objective::Repair,
                Objective::Passage(Route::Car),
            ]
            .map(Commission::new),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Report {
    pub(crate) spy: bool,
    pub(crate) won: bool,
    pub(crate) end: End,
    pub(crate) meters: u32,
    pub(crate) seconds: u64,
    #[serde(default)]
    pub(crate) receipt: Option<Receipt>,
}

impl Report {
    fn base(won: bool) -> u32 {
        if won { 60 } else { 40 }
    }

    pub(crate) fn reward(self) -> u32 {
        match self.receipt {
            Some(receipt) => receipt.base.saturating_add(receipt.bonus),
            None => Self::base(self.won),
        }
    }
}

pub(crate) const CODE: &str = "SNOW100";
pub(crate) const WELCOME: u32 = 100;

// The chosen suit lives only in Settings. Local embellishments never change
// a crew colour, inventory, or the LAN snapshot.
#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Book {
    credits: u32,
    purchased: [[bool; Dye::ALL.len()]; Slot::ALL.len()],
    pub(crate) welcomed: bool,
    pub(crate) gear: Gear,
    pub(crate) sets: [Option<Outfit>; 3],
    pub(crate) stats: Stats,
    pub(crate) badge: Option<Badge>,
    collected: [bool; Badge::ALL.len()],
}

impl Book {
    pub(crate) fn owns(&self, item: Item) -> bool {
        item.price() == 0 || self.purchased[item.0 as usize][item.1 as usize]
    }

    pub(crate) fn earned(&self, badge: Badge) -> bool {
        self.collected[badge as usize]
    }

    fn validate(&mut self) {
        if self.badge.is_some_and(|b| !self.earned(b)) {
            self.badge = None;
        }
        for set in &mut self.sets {
            if set.is_some_and(|s| s.suit >= SEATS) {
                *set = None;
            }
        }
        for slot in Slot::ALL {
            for gear in std::iter::once(&mut self.gear)
                .chain(self.sets.iter_mut().flatten().map(|s| &mut s.gear))
            {
                if let Some(dye) = gear.at(slot)
                    && dye != Dye::Gold
                    && !self.purchased[slot as usize][dye as usize]
                {
                    gear.set(slot, None);
                }
            }
        }
    }

    fn finish(&mut self, game: &Game, seat: usize, end: End) {
        let record = &game.evac.records[seat];
        let spy = game.is_spy(seat);
        let won = spy == (end == End::Down);
        let meters = record.meters.round() as u32;
        let stats = &mut self.stats;
        let mut commissions = stats.commissions();
        let mut bonus = 0;
        for order in &mut commissions {
            order.advance(record, meters, won);
            if order.complete() {
                bonus += order.bonus();
            }
        }
        let before = self.credits;
        let after_base = before.saturating_add(Report::base(won));
        self.credits = after_base.saturating_add(bonus);
        let last = Report {
            spy,
            won,
            end,
            meters,
            seconds: record.seconds(),
            receipt: Some(Receipt {
                base: after_base - before,
                bonus: self.credits - after_base,
                commissions,
            }),
        };
        stats.rounds = stats.rounds.saturating_add(1);
        stats.wins = stats.wins.saturating_add(u32::from(last.won));
        stats.escapes = stats.escapes.saturating_add(u32::from(record.escaped));
        stats.meters = stats.meters.saturating_add(last.meters);
        stats.seconds = stats.seconds.saturating_add(last.seconds);
        stats.repairs = stats.repairs.saturating_add(record.repairs.into());
        stats.rescues = stats.rescues.saturating_add(record.rescues.into());
        stats.supplies = stats.supplies.saturating_add(record.materials.into());
        stats.crates = stats.crates.saturating_add(record.crates.into());
        stats.breaches = stats.breaches.saturating_add(record.breaches.into());
        stats.last = Some(last);
    }

    fn trade(&mut self, item: Item, trade: Trade) {
        let price = item.price();
        if price == 0 || self.owns(item) != (trade == Trade::Return) {
            return;
        }
        let Item(slot, dye) = item;
        let owned = &mut self.purchased[slot as usize][dye as usize];
        match trade {
            Trade::Buy if self.credits >= price => {
                self.credits -= price;
                *owned = true;
                self.gear.set(slot, Some(dye));
            }
            Trade::Return => {
                self.credits = self.credits.saturating_add(price);
                *owned = false;
                self.validate();
            }
            _ => {}
        }
    }

    fn badge(&mut self, selected: Option<Badge>) {
        if let Some(badge) = selected
            && !self.earned(badge)
        {
            let (_, value, goal, credit) = badge.progress(&self.stats);
            if value < goal {
                return;
            }
            self.collected[badge as usize] = true;
            self.credits = self.credits.saturating_add(credit);
        }
        self.badge = selected;
    }

    fn redeem(&mut self, code: &str) -> bool {
        if self.welcomed || !code.eq_ignore_ascii_case(CODE) {
            return false;
        }
        self.welcomed = true;
        self.credits = self.credits.saturating_add(WELCOME);
        true
    }
}

#[derive(Default, Resource)]
pub(crate) struct Career {
    pub(crate) book: Book,
    pub(crate) preview: Item,
    pub(crate) code: String,
    pub(crate) invalid: bool,
    typing: bool,
    turn: i8,
}

impl Career {
    pub(crate) fn credits(&self) -> u32 {
        self.book.credits
    }

    pub(crate) fn title(&self) -> &'static str {
        self.book.badge.map_or("雪原新兵", Badge::title)
    }

    pub(crate) fn typing(&self) -> bool {
        self.typing
    }

    pub(crate) fn angle(&self, panel: Panel) -> f32 {
        if panel.fitting() {
            self.turn as f32 * std::f32::consts::FRAC_PI_4
        } else {
            0.
        }
    }

    pub(crate) fn visible(&self, panel: Panel) -> Gear {
        let mut gear = self.book.gear;
        if matches!(panel, Panel::Career(Section::Store | Section::Confirm(..))) {
            gear.set(self.preview.0, Some(self.preview.1));
        }
        gear
    }

    fn submit(&mut self) {
        self.invalid = !self.book.redeem(&self.code);
        self.typing = false;
    }

    fn apply(
        &mut self,
        action: Action,
        section: Section,
        prefs: &mut ResMut<Settings>,
        desk: &mut Desk,
    ) {
        use Action::*;
        let book = &mut self.book;
        match action {
            Suit(i) if i < SEATS && prefs.suit != i => prefs.suit = i,
            Wear(slot, dye) if dye.is_none_or(|d| book.owns(Item(slot, d))) => {
                book.gear.set(slot, dye);
                if section == Section::Store {
                    desk.open(Panel::Career(Section::Gear));
                }
            }
            Turn(step) => self.turn = (self.turn + step).rem_euclid(8),
            Shuffle => {
                prefs.suit = (prefs.suit + fastrand::usize(1..SEATS)) % SEATS;
                for slot in Slot::ALL {
                    let choices = Dye::ALL.into_iter().filter(|&d| book.owns(Item(slot, d)));
                    let pick = fastrand::usize(0..=choices.clone().count());
                    let dye = choices.into_iter().nth(pick);
                    book.gear.set(slot, dye);
                }
            }
            Save(i) => {
                book.sets[i] = Some(Outfit {
                    suit: prefs.suit,
                    gear: book.gear,
                })
            }
            Load(i) => {
                if let Some(set) = book.sets[i] {
                    if prefs.suit != set.suit {
                        prefs.suit = set.suit;
                    }
                    book.gear = set.gear;
                }
            }
            Preview(item) => {
                self.preview = item;
                self.turn = 0;
                desk.open(Panel::Career(Section::Store));
            }
            Trade(item, kind)
                if section == Section::Confirm(item, kind) && item == self.preview =>
            {
                book.trade(item, kind);
                desk.open(Panel::Career(Section::Store));
            }
            Badge(badge) => book.badge(badge),
            FocusCode if !book.welcomed => {
                self.invalid = false;
                self.typing = true;
            }
            FillCode if !book.welcomed => {
                self.invalid = false;
                self.code.clear();
                self.code.push_str(CODE);
            }
            Redeem if !book.welcomed => self.submit(),
            _ => {}
        }
    }
}

fn guest(desk: Res<Desk>) -> bool {
    desk.mode == Mode::Guest
}

fn settle(game: Res<Game>, desk: Res<Desk>, mut career: ResMut<Career>, mut recorded: Local<bool>) {
    if let Phase::Over(end) = game.phase {
        if !*recorded && !desk.practice {
            career.book.finish(&game, desk.me, end);
        }
        *recorded = true;
    } else {
        *recorded = false;
    }
}

fn input(
    game: Res<Game>,
    mut desk: ResMut<Desk>,
    mut career: ResMut<Career>,
    draft: Option<Res<Draft>>,
    mut prefs: ResMut<Settings>,
    mut keys: MessageReader<KeyboardInput>,
) {
    if draft.is_some() || desk.dialog.is_some() {
        keys.clear();
        return;
    }
    if career.typing {
        if game.phase != Phase::Lobby
            || desk.panel != Panel::Career(Section::Redeem)
            || desk.click.is_some()
        {
            career.typing = false;
        } else {
            desk.editing = true;
            for key in keys.read().filter(|k| k.state.is_pressed()) {
                match key.key_code {
                    KeyCode::Escape | KeyCode::Tab => {
                        career.typing = false;
                        break;
                    }
                    KeyCode::Enter | KeyCode::NumpadEnter => {
                        career.submit();
                        break;
                    }
                    KeyCode::Backspace if !career.code.is_empty() => {
                        career.code.pop();
                    }
                    _ => {
                        if let Some(text) = &key.text {
                            for ch in text.chars().filter(char::is_ascii_alphanumeric) {
                                if career.code.len() < 16 {
                                    career.code.push(ch.to_ascii_uppercase());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    keys.clear();
    if let Some(Menu::Career(action)) = desk.click {
        desk.click = None;
        if game.phase == Phase::Lobby
            && let Panel::Career(section) = desk.panel
        {
            career.apply(action, section, &mut prefs, &mut desk);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returned_accessory_cannot_be_restored_or_refunded_twice() {
        let item = Item(Slot::Scarf, Dye::Lilac);
        let mut book = Book::default();
        book.trade(item, Trade::Buy);
        assert!(!book.owns(item));
        assert!(book.redeem("snow100"));
        assert!(!book.redeem(CODE));
        book.gear.set(Slot::Lamp, Some(Dye::Gold));
        book.trade(item, Trade::Buy);
        book.sets[2] = Some(Outfit {
            suit: 2,
            gear: book.gear,
        });
        book.trade(item, Trade::Return);
        book.trade(item, Trade::Return);
        assert_eq!(book.credits, WELCOME);
        assert!(book.gear.at(Slot::Scarf).is_none());
        let saved = book.sets[2].unwrap();
        assert!(saved.gear.at(Slot::Scarf).is_none());
        assert!(saved.gear.at(Slot::Lamp) == Some(Dye::Gold));
    }

    #[test]
    fn commissions_persist_across_rounds_and_rotate_independently() {
        let mut game = Game::lobby();
        game.spy = Some(3);
        let row = &mut game.evac.records[1];
        row.crates = 3;
        row.repairs = 1;
        game.evac.records[0].crates = 10;
        let mut book = Book::default();
        book.finish(&game, 1, End::Down);
        assert_eq!(book.credits, 40);
        let mut book: Book = serde_json::from_str(&serde_json::to_string(&book).unwrap()).unwrap();
        let row = &mut game.evac.records[1];
        row.crates = u16::MAX;
        row.meters = 900.;
        row.repairs = 1;
        row.route = Some(Route::Boat);
        row.escaped = true;
        book.finish(&game, 1, End::Escape(Route::Car));
        // Another passenger's first departure is not our own route bonus.
        assert_eq!(book.credits, 40 + 60 + 15);
        let [search, repair, passage] = book.stats.commissions();
        assert!(search.objective == Objective::Trek);
        assert_eq!(
            (search.progress, repair.progress, passage.progress),
            (0, 2, 1)
        );

        book.finish(&game, 1, End::Escape(Route::Boat));
        assert_eq!(book.stats.last.unwrap().reward(), 60 + 15 + 20 + 25);
        assert_eq!(book.credits, 235);
        let [search, repair, passage] = book.stats.commissions();
        assert!(search.objective == Objective::Search);
        assert!(repair.objective == Objective::Support);
        assert!(passage.objective == Objective::Passage(Route::Boat));
        assert_eq!(
            (search.progress, repair.progress, passage.progress),
            (0, 0, 0)
        );
        let row = &mut game.evac.records[1];
        row.crates = 0;
        row.rescues = 1;
        book.finish(&game, 1, End::Escape(Route::Plane));
        assert_eq!(book.stats.last.unwrap().reward(), 60 + 20 + 25);
        assert!(book.stats.commissions()[2].objective == Objective::Passage(Route::Plane));
    }

    #[test]
    fn deliveries_count_units_and_a_reserved_seat_is_not_an_escape() {
        let mut game = Game::lobby();
        game.spy = Some(3);
        let mut book = Book::default();
        game.evac.records[0].repairs = 3;
        book.finish(&game, 0, End::Down);
        let row = &mut game.evac.records[0];
        row.repairs = 1;
        row.materials = 4;
        row.route = Some(Route::Car);
        book.finish(&game, 0, End::Escape(Route::Boat));
        let [_, support, passage] = book.stats.commissions();
        assert_eq!((support.progress, passage.progress), (4, 1));
        let row = &mut game.evac.records[0];
        row.materials = 1;
        row.route = None;
        book.finish(&game, 0, End::Down);
        assert_eq!(book.stats.last.unwrap().reward(), 40 + 20);
        assert!(book.stats.commissions()[1].objective == Objective::Repair);
    }

    #[test]
    fn practice_and_repeated_result_frames_never_pay_twice() {
        let mut app = App::new();
        let mut game = Game::lobby();
        game.spy = Some(1);
        game.evac.records[1].crates = 4;
        game.phase = Phase::Over(End::Down);
        let mut desk = Desk::new(Mode::Solo);
        desk.me = 1;
        desk.practice = true;
        app.insert_resource(game)
            .insert_resource(desk)
            .init_resource::<Career>()
            .add_systems(Update, settle);
        app.update();
        app.world_mut().resource_mut::<Desk>().practice = false;
        app.update();
        assert!(app.world().resource::<Career>().book == Book::default());
        for expected in [75, 160] {
            app.world_mut().resource_mut::<Game>().phase = Phase::Playing;
            app.update();
            app.world_mut().resource_mut::<Game>().phase = Phase::Over(End::Down);
            app.update();
            app.update();
            assert_eq!(app.world().resource::<Career>().credits(), expected);
        }
        let book = &app.world().resource::<Career>().book;
        assert_eq!(book.stats.rounds, 2);
        assert_eq!(book.stats.escapes, 0);
        assert!(book.stats.commissions()[2].objective == Objective::Passage(Route::Boat));
    }

    #[test]
    fn legacy_report_starts_fresh_and_receipt_shows_only_credited_vouchers() {
        let mut book: Book = serde_json::from_str(
            r#"{
            "credits":4294967250, "welcomed":true,
            "stats":{"rounds":5,"wins":0,"escapes":0,"meters":900,"repairs":10,
                "rescues":0,"supplies":0,"crates":12,"breaches":0,"seconds":120,
                "last":{"spy":false,"won":false,"end":"Down","meters":20,"seconds":30}}
        }"#,
        )
        .unwrap();
        book.validate();
        assert!(book.welcomed);
        assert_eq!(book.stats.last.unwrap().reward(), 40);
        assert!(book.stats.commissions().iter().all(|c| c.progress == 0));
        let mut game = Game::lobby();
        game.spy = Some(3);
        game.evac.records[0].crates = 4;
        book.finish(&game, 0, End::Down);
        let last = book.stats.last.unwrap();
        assert_eq!(book.stats.crates, 16);
        assert_eq!(book.credits, u32::MAX);
        assert_eq!(last.reward(), 45);
        assert_eq!(last.receipt.unwrap().bonus, 5);
        book.finish(&game, 0, End::Down);
        assert_eq!(book.stats.last.unwrap().reward(), 0);
    }

    #[test]
    fn local_spy_win_and_milestone_are_not_tied_to_personal_escape() {
        let mut game = Game::lobby();
        game.spy = Some(2);
        game.evac.records[2].meters = 1562.;
        let mut book = Book::default();
        book.badge(Some(Badge::Trail));
        assert!(book.badge.is_none());
        book.finish(&game, 2, End::Down);
        assert_eq!(book.stats.wins, 1);
        assert_eq!(book.stats.escapes, 0);
        book.badge(Some(Badge::Trail));
        book.badge(None);
        book.badge(Some(Badge::Trail));
        assert_eq!(book.credits, 110);
    }
}
