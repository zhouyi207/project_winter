use crate::{game::*, obstacles, scout::SoundKind, sim::Input};

const REACH: f32 = 1.7;
const HELP_RADIUS: f32 = 6.;

impl Person {
    pub const RESCUE_WINDOW: f32 = 30.;

    pub(super) fn fall(&mut self) {
        self.hp = 0.;
        self.warmth = 0.;
        self.rescue = Self::RESCUE_WINDOW;
        self.interrupt();
    }
}

impl Game {
    // A rescue never tests the casualty's hidden role. Check each short leg
    // with the same room and obstacle rules as handing over a dropped item.
    fn fallen_within(&self, seat: usize, range: f32) -> Option<usize> {
        let pos = self.players[seat].pos;
        self.players
            .iter()
            .enumerate()
            .filter_map(|(other, patient)| {
                if patient.rescue <= 0. {
                    return None;
                }
                let d = patient.pos.distance_squared(pos);
                if d > range * range {
                    return None;
                }
                let steps = (d.sqrt() / REACH).ceil().max(1.) as usize;
                let clear = (0..steps).all(|i| {
                    let point = |n: usize| pos.lerp(patient.pos, n as f32 / steps as f32);
                    obstacles::reachable(point(i), point(i + 1))
                });
                clear.then_some((other, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    pub(super) fn rescue_prompt(&self, seat: usize) -> Option<Interaction> {
        let target = self.fallen_within(seat, REACH)?;
        if self.players[seat].ration().is_some() {
            Some(Interaction::Work(Action::Rescue(target)))
        } else {
            Some(Interaction::NeedFood)
        }
    }

    pub(super) fn rescue(&mut self, seat: usize, target: usize) {
        // The prompt is resolved again on every tick, including the last one.
        // Only the first responder to finish spends a portion.
        let helper = &mut self.players[seat];
        let slot = helper.food_slot().unwrap();
        let food = helper.slot(slot).unwrap();
        helper.spend_one(slot);
        let patient = &mut self.players[target];
        patient.rescue = 0.;
        self.evac.distress[target] = false;
        patient.eat(food);
        patient.stamina = patient.stamina.max(40.);
        patient.exhausted = false;
        self.scout.feedback(seat, SoundKind::Treat);
        self.scout.feedback(target, SoundKind::Confirm);
    }

    fn can_assist(&self, seat: usize) -> bool {
        let p = &self.players[seat];
        p.food >= 20. && p.heat >= 15. && !self.is_spy(seat) && p.food_slot().is_some()
    }

    // A beacon temporarily diverts one available responder, never rewriting
    // their order. Reserve ongoing rescues before routing anyone else.
    pub(super) fn responders(&self) -> [Option<usize>; SEATS] {
        let mut jobs = [None; SEATS];
        if !self.evac.distress.contains(&true) {
            return jobs;
        }
        for (i, helper) in self.players.iter().enumerate() {
            if let Some(Action::Rescue(target)) = helper.action
                && self.players[target].rescue > 0.
            {
                jobs[i] = Some(target);
            }
        }
        for (target, patient) in self.players.iter().enumerate() {
            if !self.evac.calling(target) || jobs.contains(&Some(target)) {
                continue;
            }
            let responder = (0..SEATS)
                .filter(|&i| {
                    !self.humans[i]
                        && self.active(i)
                        && jobs[i].is_none()
                        && self.can_assist(i)
                        && (!self.scout.ordered(i) || self.scout.order(target, i).is_some())
                        && crate::evac::destination(self, i).is_none()
                })
                .min_by_key(|&i| patient.pos.distance_squared(self.players[i].pos).to_bits());
            if let Some(i) = responder {
                jobs[i] = Some(target);
            }
        }
        jobs
    }

    pub(super) fn assist_nearby(&self, seat: usize) -> Option<Input> {
        let p = &self.players[seat];
        if !self.can_assist(seat) {
            return None;
        }
        let target = self.fallen_within(seat, HELP_RADIUS)?;
        if self
            .players
            .iter()
            .enumerate()
            .any(|(i, helper)| i != seat && helper.action == Some(Action::Rescue(target)))
        {
            return None;
        }
        let delta = self.players[target].pos - p.pos;
        if delta.length_squared() <= REACH * REACH {
            return Some(Input {
                activate: true,
                ..Input::default()
            });
        }
        let dir = delta.normalize() * 100.;
        Some(Input {
            axis: [dir.x.round() as i8, dir.y.round() as i8],
            ..Input::default()
        })
    }
}
