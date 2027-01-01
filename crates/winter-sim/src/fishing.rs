use crate::{game::*, island, scout, scout::SoundKind, sim::Input};

pub const PONDS: usize = 6;
const REACH: f32 = 2.25;
const REEL_TICKS: u16 = 60;
const RECOVERY: f32 = 12.;

/// The float belongs to the angler. Deriving it from stance also releases a
/// pond immediately on interruption, disconnect, or knockdown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Frozen,
    Open,
    Waiting,
    Bite,
    Resting,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fishing {
    NeedTool,
    Storm,
    Busy,
    Resting(u8),
    Full,
    Cast(usize),
    Wait,
    Reel,
}

impl Game {
    pub fn fishing_spot(&self, index: usize) -> Spot {
        // None = solid ice. An open hole stores the time until fish return.
        match self.holes[index] {
            None => return Spot::Frozen,
            Some(t) if t > 0. => return Spot::Resting,
            _ => {}
        }
        for p in &self.players {
            if let Stance::Fishing { pond, ticks } = p.stance
                && pond == index
            {
                return if ticks <= REEL_TICKS {
                    Spot::Bite
                } else {
                    Spot::Waiting
                };
            }
        }
        Spot::Open
    }

    pub(super) fn fishing_prompt(&self, i: usize) -> Option<Interaction> {
        let p = &self.players[i];
        if let Stance::Fishing { ticks, .. } = p.stance {
            return Some(Interaction::Fish(if ticks <= REEL_TICKS {
                Fishing::Reel
            } else {
                Fishing::Wait
            }));
        }
        let index = island::map()
            .ponds
            .iter()
            .position(|&at| at.distance_squared(p.pos) <= REACH * REACH)?;
        let prompt = match self.fishing_spot(index) {
            Spot::Frozen if self.storm() => Fishing::Storm,
            Spot::Frozen if matches!(p.equipped(), Some(Supply::Shovel | Supply::Pickaxe)) => {
                return Some(Interaction::Work(Action::BreakIce(index)));
            }
            Spot::Frozen => Fishing::NeedTool,
            Spot::Waiting | Spot::Bite => Fishing::Busy,
            Spot::Resting => Fishing::Resting(self.holes[index].unwrap().ceil() as u8),
            Spot::Open if !p.can_store(Supply::Fish) => Fishing::Full,
            Spot::Open => Fishing::Cast(index),
        };
        Some(Interaction::Fish(prompt))
    }

    pub(super) fn cast_line(&mut self, seat: usize, pond: usize) {
        // Only the authority rolls the delay. Snapshots carry the actual ticks
        // so guests see the same splash and never roll a second bite window.
        let mut rng = island::Scatter(island::map().seed ^ self.clock.ticks as u32 ^ pond as u32);
        let ticks = REEL_TICKS + rng.range(45., 96.) as u16;
        let p = &mut self.players[seat];
        p.face(island::map().ponds[pond]);
        p.stance = Stance::Fishing { pond, ticks };
        scout::noise(self, island::map().ponds[pond], 8., SoundKind::Cast);
    }

    /// A held key never reels automatically. A fresh press before the splash
    /// brings up an empty hook; movement or another action gives up the line.
    pub(super) fn tend_line(&mut self, seat: usize, input: Input) -> bool {
        let p = &mut self.players[seat];
        let Stance::Fishing { pond, ticks } = p.stance else {
            return false;
        };
        if self.holes[pond].is_none()
            || !self.humans[seat]
            || input.axis != [0, 0]
            || input.sit
            || input.attack
            || input.sabotage
            || input.item.is_some()
            || input.craft.is_some()
            || p.pos.distance_squared(island::map().ponds[pond]) > REACH * REACH
        {
            p.interrupt();
            return false;
        }
        if input.interact || ticks == 1 {
            p.interrupt();
            p.interacted = true;
            if input.interact && ticks <= REEL_TICKS && p.store(Supply::Fish) {
                self.holes[pond] = Some(RECOVERY);
                scout::noise(self, island::map().ponds[pond], 8., SoundKind::Reel);
            }
        } else {
            p.stance = Stance::Fishing {
                pond,
                ticks: ticks - 1,
            };
            if ticks - 1 == REEL_TICKS {
                self.scout.feedback(seat, SoundKind::Bite);
            }
        }
        true
    }
}
