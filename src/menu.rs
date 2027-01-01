pub mod options;
pub mod plans;

use crate::{career, radio};
use bevy::prelude::*;
use plans::{Plan, Topic};
use std::net::SocketAddr;
use winter_controls::{ActionState, Key, Settings};
use winter_sim::game::{Action, ItemCommand, Phase, SEATS, Supply};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Solo,
    Host,
    Guest,
    Lost,
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Panel {
    #[default]
    Home,
    Host,
    Rules(Topic),
    Presets,
    Room,
    Career(career::Section),
    Radio(radio::Section),
    Guide,
    Lesson(usize),
    News,
    Conduct,
}

impl Panel {
    pub fn fitting(self) -> bool {
        matches!(self, Self::Career(section) if section.fitting())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Exit,
    Lobby,
    Leave,
    Switch(SocketAddr),
    Replace(usize),
    Delete(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Start,
    Drill,
    Ready,
    Open(Panel),
    Back,
    Settings,
    Edit(options::Edit),
    Career(career::Action),
    Radio(radio::Action),
    Create,
    Join(SocketAddr),
    Plan(Plan),
    Load(Plan),
    Save(usize),
    Ask(Dialog),
    Cancel,
    Accept,
    Craft(Supply),
    OpenJournal,
    Journal(usize),
    CloseJournal,
    Issue(winter_sim::field::Command),
    Item(ItemCommand),
    Attack,
    Interact,
    Mute,
    Resume,
    Lobby,
}

#[derive(Resource)]
pub struct Desk {
    pub me: usize,
    pub mode: Mode,
    pub panel: Panel,
    history: Vec<Panel>,
    pub dialog: Option<Dialog>,
    pub room_addr: Option<SocketAddr>,
    pub notice: Option<&'static str>,
    pub editing: bool,
    pub practice: bool,
    pub suits: [usize; SEATS],
    pub confirmed: [bool; SEATS],
    pub paused: bool,
    pub map_open: bool,
    pub crafting: bool,
    pub journal: Option<usize>,
    pub inspecting: Option<u16>,
    last_page: usize,
    pub primary_attack: bool,
    pub primary_work: Option<Action>,
    pub click: Option<Menu>,
}

impl Desk {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            me: 0,
            panel: if matches!(mode, Mode::Host | Mode::Guest) {
                Panel::Room
            } else {
                Panel::Home
            },
            history: Vec::new(),
            dialog: None,
            room_addr: None,
            notice: None,
            editing: false,
            practice: false,
            suits: std::array::from_fn(|i| i),
            confirmed: [false; SEATS],
            paused: false,
            map_open: false,
            crafting: false,
            journal: None,
            inspecting: None,
            last_page: 0,
            primary_attack: false,
            primary_work: None,
            click: None,
        }
    }

    pub(crate) fn open(&mut self, next: Panel) {
        self.notice = None;
        if matches!(next, Panel::Home | Panel::Room) {
            self.history.clear();
        } else if let Some(index) = self.history.iter().position(|&parent| parent == next) {
            self.history.truncate(index);
        } else if self.panel != next
            && !matches!(
                (self.panel, next),
                (Panel::Rules(_), Panel::Rules(_)) | (Panel::Lesson(_), Panel::Lesson(_))
            )
        {
            self.history.push(self.panel);
        }
        self.panel = next;
    }

    // A human's choice always wins. Fill bot slots from the unused outfits.
    pub fn dress_crew(&mut self, humans: &[bool; SEATS], selected: usize) {
        self.suits[0] = selected;
        let mut used = [false; SEATS];
        for (i, &human) in humans.iter().enumerate() {
            if human {
                used[self.suits[i]] = true;
            }
        }
        let mut free = (0..SEATS).filter(|&s| !used[s]);
        for (suit, &human) in self.suits.iter_mut().zip(humans) {
            if !human {
                *suit = free.next().unwrap();
            }
        }
    }

    pub fn overlay_open(&self) -> bool {
        self.paused || self.map_open || self.crafting || self.journal.is_some()
    }

    // The field journal accepts live commands, even in a solo game.
    pub(crate) fn frozen(&self) -> bool {
        self.mode == Mode::Solo && self.overlay_open() && self.journal.is_none()
    }

    pub fn command(
        &mut self,
        phase: Phase,
        keys: &ActionState<Key>,
        prefs: &mut ResMut<Settings>,
    ) -> Option<Menu> {
        let press = |key| keys.just_pressed(&key);
        let mut cmd = self.click.take();
        let back = !self.editing && press(Key::Back) || cmd == Some(Menu::Back);
        if self.dialog.is_some() {
            if back || cmd == Some(Menu::Cancel) {
                self.dialog = None;
            } else if cmd == Some(Menu::Accept) {
                return cmd;
            }
            return None;
        }
        if let Some(Menu::Ask(dialog)) = cmd {
            self.dialog = Some(dialog);
            return None;
        }
        if phase == Phase::Playing && !self.paused && !self.crafting {
            let tabs = crate::hud::journal::TABS.len();
            if let Some(current) = self.journal {
                if press(Key::Back) || press(Key::Journal) || cmd == Some(Menu::CloseJournal) {
                    self.journal = None;
                } else if let Some(Menu::Issue(_)) = cmd {
                    return cmd;
                } else {
                    if let Some(Menu::Journal(to)) = cmd {
                        self.last_page = to;
                    } else if press(Key::Next) {
                        self.last_page = (current + 1) % tabs;
                    } else if press(Key::Previous) {
                        self.last_page = (current + tabs - 1) % tabs;
                    }
                    self.journal = Some(self.last_page);
                }
                return None;
            }
            if let Some(Menu::Journal(to)) = cmd {
                self.last_page = to;
            }
            if press(Key::Journal) || matches!(cmd, Some(Menu::OpenJournal | Menu::Journal(_))) {
                self.journal = Some(self.last_page);
                self.map_open = false;
                return None;
            }
        }
        if phase == Phase::Playing && !self.paused && press(Key::Craft) {
            self.crafting = !self.crafting;
            self.map_open = false;
            return None;
        }
        if phase == Phase::Playing && self.crafting {
            if press(Key::Back) {
                self.crafting = false;
                return None;
            }
            return cmd.filter(|c| matches!(c, Menu::Craft(_)));
        }
        self.map_open = phase == Phase::Playing && !self.paused && keys.pressed(&Key::Map);
        if self.mode == Mode::Lost {
            return if back { Some(Menu::Lobby) } else { cmd };
        }
        if phase == Phase::Briefing {
            if back && self.mode == Mode::Guest {
                self.dialog = Some(Dialog::Leave);
            } else if back || cmd == Some(Menu::Lobby) {
                return Some(Menu::Lobby);
            } else if cmd == Some(Menu::Ready) {
                self.confirmed[self.me] = true;
            }
            return None;
        }
        if back {
            match phase {
                Phase::Playing => self.paused = !self.paused,
                Phase::Lobby if self.panel == Panel::Home => self.dialog = Some(Dialog::Exit),
                Phase::Lobby => {
                    self.panel = self.history.pop().unwrap_or(Panel::Home);
                    self.notice = None;
                }
                Phase::Over(_) if self.mode == Mode::Guest => self.dialog = Some(Dialog::Leave),
                Phase::Over(_) => return Some(Menu::Lobby),
                Phase::Briefing => unreachable!(),
            }
            return None;
        }
        if !self.editing && press(Key::Mute) {
            cmd = Some(Menu::Mute);
        }
        match cmd? {
            Menu::Open(tab) => self.open(tab),
            Menu::Mute => prefs.muted = !prefs.muted,
            Menu::Resume => self.paused = false,
            Menu::Start if self.mode == Mode::Guest => self.open(Panel::Room),
            next => return Some(next),
        }
        None
    }
}
