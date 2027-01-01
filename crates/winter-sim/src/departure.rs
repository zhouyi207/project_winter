//! A preset sets only initial conditions. The ordinary game snapshot already carries all of them.
use crate::{fronts::Opening, game::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hour {
    #[default]
    Local,
    Dawn,
    Noon,
    Night,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cargo {
    Light,
    #[default]
    Standard,
    Rescue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Departure {
    pub hour: Hour,
    pub sky: Weather,
    pub cargo: Cargo,
    pub route: Route,
    pub assisted: bool,
    #[serde(default)]
    pub opening: Opening,
}

impl Default for Departure {
    fn default() -> Self {
        Self {
            hour: Hour::Local,
            sky: Weather::Clear,
            cargo: Cargo::Standard,
            route: Route::Car,
            assisted: false,
            opening: Opening::default(),
        }
    }
}

impl Departure {
    pub fn begin(self, game: &mut Game, spy: Option<usize>, seed: u32) {
        game.begin(spy, seed);
        game.clock.depart(self.hour, self.sky);
        game.quest.depart(self.route, self.assisted);
        self.opening.schedule(game);
        for (p, human) in game.players.iter_mut().zip(game.humans) {
            if !human {
                continue;
            }
            match self.cargo {
                Cargo::Standard => {}
                Cargo::Light => p.pack[3] = None,
                Cargo::Rescue => {
                    p.pack[4] = Some(Stack::one(Supply::Cell));
                    p.pack[EQUIPPED as usize] = Some(Stack::one(Supply::Torch));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_departures_without_an_opener_keep_their_route_and_airdrop() {
        let old: Departure =
            ron::from_str("(hour:Noon,sky:Snow,cargo:Rescue,route:Plane,assisted:false)").unwrap();
        assert_eq!(old.route, Route::Plane);
        assert_eq!(old.opening, Opening::Airdrop);
        let plan = Departure {
            opening: Opening::Sled,
            ..old
        };
        let saved = ron::to_string(&plan).unwrap();
        assert_eq!(ron::from_str::<Departure>(&saved).unwrap(), plan);
    }

    #[test]
    fn guided_departure_applies_to_the_crew_and_expires_on_rematch() {
        let mut game = Game::lobby();
        game.humans[1] = true;
        let settings = Departure {
            hour: Hour::Night,
            sky: Weather::Blizzard,
            cargo: Cargo::Rescue,
            route: Route::Plane,
            assisted: true,
            ..Departure::default()
        };
        settings.begin(&mut game, None, 7397);
        assert!(game.storm());
        assert_eq!(game.minute(), 22 * 60);
        assert_eq!(game.spy, None);
        for i in 0..SEATS {
            assert_eq!(game.quest.tracking(i), Route::Plane);
            assert_eq!(game.players[i].has(Supply::Torch), game.humans[i]);
        }
        assert!(crate::quest::requirement(&game, Route::Plane).is_none());
        assert!(!game.escape_ready(Route::Plane));
        while game.storm() {
            game.clock.advance();
        }
        assert_eq!(game.weather(), Weather::Clear);
        Departure::default().begin(&mut game, Some(2), 7397);
        assert!(game.is_spy(2));
        assert!(!game.players[0].has(Supply::Torch));
        assert_eq!(game.quest.tracking(0), Route::Car);
        assert!(crate::quest::requirement(&game, Route::Plane).is_some());
    }
}
