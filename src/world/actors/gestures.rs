use super::*;
use motion::Clip::{self, *};
use winter_sim::{scout, social};

#[derive(Default, Resource)]
pub(in crate::world) struct Gestures {
    previous: [Option<Observation>; SEATS],
    playing: [Option<Cue>; SEATS],
    tick: Option<u64>,
    portrait: Option<usize>,
}

// Instant interactions have no sustained stance. Only use confirmed visible
// changes, never a button press (the host can reject an invalid item command).
struct Observation {
    pack: [Option<Stack>; SLOTS as usize],
    hp: f32,
    food: f32,
    heat: f32,
    work: bool,
    fishing: bool,
    flag: Option<Vec2>,
    call: Option<u64>,
    channel: u8,
    tick: u64,
}

#[derive(Clone, Copy)]
struct Cue {
    clip: Clip,
    age: f32,
    seconds: f32,
    item: Option<Supply>,
}

impl Cue {
    fn new(clip: Clip, seconds: f32) -> Self {
        Self {
            clip,
            age: 0.,
            seconds,
            item: None,
        }
    }

    fn holding(self, kind: Supply) -> Self {
        Self {
            item: Some(kind),
            ..self
        }
    }
}

impl Observation {
    fn current(game: &Game, viewer: usize, i: usize) -> Self {
        let p = &game.players[i];
        Self {
            pack: p.pack,
            hp: p.hp,
            heat: p.heat,
            food: p.food,
            work: p.action.is_some(),
            fishing: matches!(p.stance, Stance::Fishing { .. }),
            flag: scout::flag(game, viewer, i),
            call: social::call(game, viewer, i).map(|c| c.sent),
            channel: game.social.radios[i].channel,
            tick: game.elapsed_ticks(),
        }
    }

    fn changed(&self, old: &Self, game: &Game, viewer: usize, seat: usize) -> Option<Cue> {
        use Supply::*;
        if old.hp - self.hp > 0.75 {
            return Some(Cue::new(Flinch, 0.39));
        }
        if self.call != old.call
            && let Some(call) = social::call(game, viewer, seat)
        {
            return Some(if call.radio {
                Cue::new(Clip::Radio, 1.15)
            } else {
                Cue::new(Signal, 1.25)
            });
        }
        if self.flag.is_some() && self.flag != old.flag {
            return Some(Cue::new(Signal, 1.25));
        }
        if self.channel != old.channel && game.players[seat].has(Supply::Radio) {
            return Some(Cue::new(Clip::Radio, 0.85));
        }
        if let Some(t) = game.workshop.transfers[seat]
            && t.tick > old.tick
        {
            return Some(if t.pickup {
                Cue::new(Gather, 0.69)
            } else {
                Cue::new(Place, 0.65)
            });
        }
        if old.work
            || self.pack == old.pack
            || self.pack[EQUIPPED as usize] != old.pack[EQUIPPED as usize]
        {
            return None;
        }
        let p = &game.players[seat];
        // Count each changed supply across slots: sorting or merging stacks
        // must not look like taking something out or using it.
        let count = |kind| {
            old.pack
                .iter()
                .flatten()
                .filter(|v| v.kind == kind)
                .map(|v| v.count)
                .sum::<u16>()
        };
        let mut gained = false;
        for (&before, after) in old.pack.iter().zip(self.pack) {
            if before == after {
                continue;
            }
            if let Some(stack) = after
                && p.count(stack.kind) > count(stack.kind)
            {
                if old.fishing && stack.kind == Supply::Fish {
                    return Some(Cue::new(Reel, 0.77));
                }
                gained = true;
            }
            let Some(stack) = before else { continue };
            if p.count(stack.kind) >= count(stack.kind) {
                continue;
            }
            match stack.kind {
                kind if kind.edible()
                    && (p.food > old.food || p.heat > old.heat || p.hp > old.hp) =>
                {
                    return Some(Cue::new(Eat, 1.07).holding(kind));
                }
                Bandage | Splint | Antidote => {
                    return Some(Cue::new(Treat, 1.25).holding(stack.kind));
                }
                Trap | Alarm | Mine | Bait | Campfire | Smoke | Flare => {
                    return Some(Cue::new(Place, 0.83));
                }
                _ => (),
            }
        }
        gained.then(|| Cue::new(Search, 0.64))
    }
}

impl Gestures {
    pub(in crate::world) fn busy(&self, i: usize) -> bool {
        self.playing[i].is_some()
    }

    pub(super) fn active(&self, i: usize) -> Option<(Clip, f32)> {
        self.playing[i].map(|cue| (cue.clip, cue.age / cue.seconds))
    }

    pub(super) fn held(&self, i: usize) -> Option<Supply> {
        let cue = self.playing[i]?;
        if cue.clip == Clip::Radio {
            Some(Supply::Radio)
        } else if (0.12..0.81).contains(&(cue.age / cue.seconds)) {
            cue.item
        } else {
            None
        }
    }

    pub(super) fn update(&mut self, game: &Game, desk: &Desk, suit: usize, dt: f32) {
        if desk.frozen() {
            return;
        }
        for slot in &mut self.playing {
            if let Some(cue) = slot {
                cue.age += dt;
                if cue.age >= cue.seconds {
                    *slot = None;
                }
            }
        }
        if game.phase != Phase::Playing {
            if self.tick.take().is_some() {
                self.previous.fill_with(|| None);
                self.playing.fill(None);
            }
            let portrait = (game.phase == Phase::Lobby && desk.panel.fitting()).then_some(suit);
            if self.portrait != portrait {
                self.playing[0] = portrait.map(|_| Cue::new(Signal, 1.65));
                self.portrait = portrait;
            }
            return;
        }
        let now = game.elapsed_ticks();
        if self.tick == Some(now) {
            return;
        }
        let continuous = self
            .tick
            .replace(now)
            .is_some_and(|last| last < now && now - last <= 8);
        for (i, slot) in self.playing.iter_mut().enumerate() {
            let p = &game.players[i];
            let kit = &game.arsenal.kits[i];
            let observed = Observation::current(game, desk.me, i);
            let old = self.previous[i].replace(observed);
            if !continuous
                || !game.active(i)
                || p.action.is_some()
                || p.stance != Stance::Standing
                || kit.guarding
                || kit.drawing.is_some()
                || kit.reloading.is_some()
                || game.quest.carrying(i)
                || game
                    .arsenal
                    .latest(i)
                    .is_some_and(|shot| shot.age(game) < 0.42)
            {
                *slot = None;
                continue;
            }
            if let Some(old) = old
                && let Some(cue) = self.previous[i]
                    .as_ref()
                    .unwrap()
                    .changed(&old, game, desk.me, i)
            {
                *slot = Some(cue);
            }
            if p.speed > 0.35 && slot.is_some_and(|cue| cue.clip != Flinch) {
                *slot = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withdrawals_and_rations_are_not_inferred_from_weapon_swaps_or_rejected_use() {
        let mut game = Game::lobby();
        let old = Observation::current(&game, 0, 0);
        let observed = |g: &Game| {
            Observation::current(g, 0, 0)
                .changed(&old, g, 0, 0)
                .map(|c| c.clip)
        };
        assert_eq!(observed(&game), None);
        game.players[0].pack.swap(0, 1);
        assert_eq!(observed(&game), None);
        game.players[0].pack.swap(1, 0);
        game.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Axe));
        assert_eq!(observed(&game), None);
        game.players[0].pack[EQUIPPED as usize] = None;
        game.players[0].pack[1] = Some(Stack::one(Supply::Cell));
        assert_eq!(observed(&game), Some(Search));
        game.players[0].pack[1] = None;
        game.players[0].pack[0] = None;
        game.players[0].food = 100.;
        assert_eq!(observed(&game), Some(Eat));
        game.players[0].hp = 89.;
        assert_eq!(observed(&game), Some(Flinch));
    }
}
