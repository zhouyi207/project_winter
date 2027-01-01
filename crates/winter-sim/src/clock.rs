use crate::{
    game::{Game, Weather},
    island::Scatter,
};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

pub(super) const HZ: u64 = 30;
const MINUTES: u64 = 24 * 60;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Climate {
    start_hour: u8,
    day_seconds: u16,
    storm_gap: (u16, u16),
    blizzard: (u16, u16),
    clear: (u16, u16),
    snow: (u16, u16),
}

static CLIMATE: LazyLock<Climate> = LazyLock::new(|| {
    let mut c: Climate = crate::config("time.ron");
    if let Ok(hour) = std::env::var("WINTER_HOUR") {
        c.start_hour = hour.parse().expect("WINTER_HOUR 需要 0 到 23 之间的整数");
    }
    assert!(
        c.start_hour < 24 && c.day_seconds > 0,
        "invalid time.ron start hour or day length"
    );
    for (min, max) in [c.clear, c.snow, c.storm_gap, c.blizzard] {
        assert!(min > 0 && min <= max, "invalid time.ron weather interval");
    }
    c
});

// Only the host advances fronts. A snapshot also carries the host's time scale
// and origin so local preferences never change dawn, visibility or the HUD.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Clock {
    pub(super) ticks: u64,
    start_minute: u16,
    day_ticks: u64,
    weather: Weather,
    next_change: u64,
    next_storm: u64,
    #[serde(skip)]
    seed: u32,
}

impl Clock {
    pub(super) fn new(seed: u32) -> Self {
        let mut clock = Self {
            ticks: 0,
            start_minute: u16::from(CLIMATE.start_hour) * 60,
            day_ticks: u64::from(CLIMATE.day_seconds) * HZ,
            weather: Weather::Clear,
            next_change: 0,
            next_storm: 0,
            seed,
        };
        clock.clear_after_storm();
        clock
    }

    pub(super) fn depart(&mut self, hour: crate::departure::Hour, sky: Weather) {
        use crate::departure::Hour;
        self.start_minute = match hour {
            Hour::Local => self.start_minute,
            Hour::Dawn => 6 * 60,
            Hour::Noon => 12 * 60,
            Hour::Night => 22 * 60,
        };
        self.weather = sky;
        match sky {
            Weather::Clear => {}
            Weather::Snow => self.next_change = self.after(CLIMATE.snow).min(self.next_storm),
            Weather::Blizzard => {
                self.next_storm = self.ticks;
                self.next_change = self.after(CLIMATE.blizzard);
            }
        }
    }

    fn after(&mut self, (low, high): (u16, u16)) -> u64 {
        let mut rng = Scatter(self.seed);
        let seconds = rng.range(f32::from(low), f32::from(high) + 1.) as u64;
        self.seed = rng.0;
        self.ticks + seconds * HZ
    }

    fn clear_after_storm(&mut self) {
        self.weather = Weather::Clear;
        self.next_storm = self.after(CLIMATE.storm_gap);
        self.next_change = self.after(CLIMATE.clear).min(self.next_storm);
    }

    pub(super) fn advance(&mut self) {
        self.ticks += 1;
        if self.ticks < self.next_change {
            return;
        }
        if self.weather == Weather::Blizzard {
            self.clear_after_storm();
        } else if self.ticks == self.next_storm {
            self.weather = Weather::Blizzard;
            self.next_change = self.after(CLIMATE.blizzard);
        } else {
            let interval = if self.weather == Weather::Clear {
                self.weather = Weather::Snow;
                CLIMATE.snow
            } else {
                self.weather = Weather::Clear;
                CLIMATE.clear
            };
            self.next_change = self.after(interval).min(self.next_storm);
        }
    }

    fn local_ticks(&self) -> u64 {
        (self.ticks % self.day_ticks) * MINUTES + u64::from(self.start_minute) * self.day_ticks
    }
}

impl Game {
    /// Fixed timestamp of this snapshot, including on a guest that missed a packet.
    pub fn elapsed_ticks(&self) -> u64 {
        self.clock.ticks
    }

    pub fn elapsed_seconds(&self) -> u64 {
        self.clock.ticks / HZ
    }

    pub fn day(&self) -> u64 {
        let c = &self.clock;
        1 + c.ticks / c.day_ticks + c.local_ticks() / (MINUTES * c.day_ticks)
    }

    pub fn minute(&self) -> u16 {
        (self.clock.local_ticks() / self.clock.day_ticks % MINUTES) as u16
    }

    pub fn daylight(&self) -> f32 {
        let c = &self.clock;
        let minute = (c.local_ticks() % (MINUTES * c.day_ticks)) as f32 / c.day_ticks as f32;
        let t = ((minute - 300.).min(1080. - minute) / 120.).clamp(0., 1.);
        t * t * (3. - 2. * t)
    }

    pub fn weather(&self) -> Weather {
        self.clock.weather
    }

    pub fn storm(&self) -> bool {
        self.weather() == Weather::Blizzard
    }

    pub fn storm_in(&self) -> f32 {
        self.clock.next_storm.saturating_sub(self.clock.ticks) as f32 / HZ as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Stack, Supply};

    #[test]
    fn weather_replays_on_the_host_and_repeated_fronts_eventually_clear() {
        let sequence = |seed| {
            let mut c = Clock::new(seed);
            let mut forecast = Vec::new();
            for _ in 0..4 {
                let start = c.next_storm;
                let gap = (start - c.ticks) / HZ;
                assert!((CLIMATE.storm_gap.0 as u64..=CLIMATE.storm_gap.1 as u64).contains(&gap));
                let mut saw_snow = false;
                while c.ticks < start {
                    assert_ne!(c.weather, Weather::Blizzard);
                    saw_snow |= c.weather == Weather::Snow;
                    c.advance();
                }
                assert!(saw_snow);
                assert_eq!(c.weather, Weather::Blizzard);
                let duration = (c.next_change - start) / HZ;
                assert!(
                    (CLIMATE.blizzard.0 as u64..=CLIMATE.blizzard.1 as u64).contains(&duration)
                );
                forecast.push((gap, duration));
                while c.weather == Weather::Blizzard {
                    c.advance();
                }
                assert_eq!(c.weather, Weather::Clear);
            }
            forecast
        };
        assert_eq!(sequence(1), sequence(1));
        assert_ne!(sequence(1), sequence(7397));
    }

    #[test]
    fn midnight_wraps_the_clock_not_the_game_and_the_torch_limits_exposure() {
        let mut g = Game::lobby();
        g.clock.start_minute = 0;
        let at = |g: &mut Game, hour| {
            g.clock.ticks = g.clock.day_ticks * hour / 24;
            g.daylight()
        };
        assert_eq!(at(&mut g, 5), 0.);
        let dawn = at(&mut g, 6);
        assert!(dawn > 0. && dawn < 1.);
        assert_eq!(at(&mut g, 12), 1.);
        let day_loss = g.outdoor_loss();
        assert_eq!(at(&mut g, 17), dawn);
        assert_eq!(at(&mut g, 18), 0.);
        assert!(g.outdoor_loss() > day_loss);
        let cold = g.outdoor_loss();
        let mut p = g.players[0];
        let mut lit = p;
        lit.pack[crate::game::EQUIPPED as usize] = Some(Stack::one(Supply::Torch));
        for _ in 0..HZ * 30 {
            p.survive(cold);
            lit.survive(cold);
        }
        assert!(p.heat < lit.heat && lit.heat < 100.);
        g.clock.ticks = g.clock.day_ticks - 1;
        assert_eq!((g.day(), g.minute()), (1, 1439));
        g.clock.advance();
        assert_eq!((g.day(), g.minute()), (2, 0));
        assert_eq!(g.daylight(), 0.);
    }
}
