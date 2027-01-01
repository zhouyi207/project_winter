use crate::menu::Mode;
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};
use winter_controls::archive::Archive;
use winter_sim::{
    departure::{Cargo, Departure, Hour},
    game::{Route, SEATS, Weather},
};

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Identity {
    #[default]
    Draw,
    Crew,
    Spy,
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub rules: Departure,
    pub identity: Identity,
}

impl Plan {
    pub fn presets() -> [(&'static str, Self, usize); 3] {
        [
            ("雪原考察", Self::default(), 0),
            (
                "晨光救援",
                Self {
                    rules: Departure {
                        hour: Hour::Dawn,
                        cargo: Cargo::Rescue,
                        assisted: true,
                        route: Route::Boat,
                        ..Departure::default()
                    },
                    identity: Identity::Crew,
                },
                2,
            ),
            (
                "极夜穿越",
                Self {
                    rules: Departure {
                        hour: Hour::Night,
                        sky: Weather::Snow,
                        cargo: Cargo::Light,
                        route: Route::Plane,
                        ..Departure::default()
                    },
                    identity: Identity::Draw,
                },
                3,
            ),
        ]
    }

    pub fn name(self) -> &'static str {
        Self::presets()
            .into_iter()
            .find_map(|(name, preset, _)| (preset == self).then_some(name))
            .unwrap_or("自定行动")
    }

    pub fn spy(self, mode: Mode) -> usize {
        match (mode, self.identity) {
            (Mode::Solo, Identity::Crew) => fastrand::usize(1..SEATS),
            (Mode::Solo, Identity::Spy) => 0,
            _ => fastrand::usize(0..SEATS),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Climate,
    Crew,
    Mission,
    Incident,
}

type Slots = [Option<Plan>; 3];

#[derive(Resource)]
pub struct Plans {
    pub active: Plan,
    pub slots: Slots,
    archive: Archive<Slots>,
}

impl Default for Plans {
    fn default() -> Self {
        let (archive, slots) = Archive::open("expeditions.ron");
        Self {
            active: Plan::default(),
            slots,
            archive,
        }
    }
}

impl Plans {
    pub fn store(&mut self, index: usize, plan: Option<Plan>) {
        self.slots[index] = plan;
        self.archive.save(&self.slots);
    }
}
