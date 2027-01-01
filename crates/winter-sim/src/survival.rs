use crate::{cabin, game::*, island};
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Rates {
    day_cold: f32,
    night_cold: f32,
    snow_extra: f32,
    blizzard_cold: f32,
    sleep_food: f32,
    idle_food: f32,
    walk_food: f32,
    work_food: f32,
    run_food: f32,
    sprint_cost: f32,
    walk_rest: f32,
    idle_rest: f32,
    seated_rest: f32,
    sleep_rest: f32,
    fire_heat: f32,
    cold_damage: f32,
    hunger_damage: f32,
}

static RATES: LazyLock<Rates> = LazyLock::new(|| {
    let r: Rates = crate::config("survival.ron");
    for rate in [
        r.day_cold,
        r.night_cold,
        r.snow_extra,
        r.blizzard_cold,
        r.sleep_food,
        r.idle_food,
        r.walk_food,
        r.work_food,
        r.run_food,
        r.sprint_cost,
        r.walk_rest,
        r.idle_rest,
        r.seated_rest,
        r.sleep_rest,
        r.fire_heat,
        r.cold_damage,
        r.hunger_damage,
    ] {
        assert!(rate.is_finite() && rate >= 0., "invalid survival.ron rate");
    }
    r
});

impl Game {
    pub(super) fn outdoor_loss(&self) -> f32 {
        let r = &*RATES;
        let per_minute = match self.weather() {
            Weather::Blizzard => r.blizzard_cold,
            sky => {
                let clear = r.night_cold + (r.day_cold - r.night_cold) * self.daylight();
                if sky == Weather::Snow {
                    clear + r.snow_extra
                } else {
                    clear
                }
            }
        };
        per_minute * (TICK / 60.)
    }
}

impl Person {
    pub(super) fn survive(&mut self, loss: f32) {
        let r = &*RATES;
        let (rest, food) = if self.speed > 3.5 {
            (-r.sprint_cost, r.run_food)
        } else if self.stance == Stance::Sleeping {
            (r.sleep_rest, r.sleep_food)
        } else if self.stance == Stance::Sitting {
            (r.seated_rest, r.idle_food)
        } else if self.action.is_some() || self.stance == Stance::Attacking {
            (0., r.work_food)
        } else if self.speed < 0.1 {
            (r.idle_rest, r.idle_food)
        } else {
            (r.walk_rest, r.walk_food)
        };
        self.stamina = (self.stamina + TICK * rest).clamp(0., 100.);
        self.exhausted = self.stamina <= 0. || (self.exhausted && self.stamina < 25.);
        self.food = (self.food - food * (TICK / 60.)).max(0.);
        if self.stance == Stance::Warming {
            self.heat = (self.heat + TICK * r.fire_heat).min(100.);
            self.hp = (self.hp + TICK * 3.).min(100.);
        } else if self.stance == Stance::Sleeping {
            if self.heat > 0. && self.food > 0. {
                self.hp = (self.hp + TICK * 5.).min(100.);
            }
        } else if !cabin::inside(self.pos) && island::hut_index(self.pos).is_none() {
            let wind = if self.equipped() == Some(Supply::Torch) {
                0.5
            } else {
                1.
            };
            let exposure = if self.warmth > 0. { 0.35 } else { 1. };
            self.heat = (self.heat - loss * wind * exposure).max(0.);
        }
        if self.heat <= 0. {
            self.hp -= TICK * r.cold_damage;
        }
        if self.food <= 0. {
            self.hp -= TICK * r.hunger_damage;
        }
    }
}
