use crate::{cabin, combat, game::*, island, scout, scout::SoundKind, trails::Trails};
use bevy::prelude::{Vec2, vec2};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Serialize, Deserialize)]
pub struct Input {
    pub axis: [i8; 2],
    pub sprint: bool,
    pub activate: bool,
    pub sabotage: bool,
    pub sit: bool,
    pub interact: bool,
    pub attack: bool,
    pub item: Option<ItemCommand>,
    pub craft: Option<Supply>,
    pub command: Option<crate::field::Command>,
    pub mark: bool,
    pub guard: bool,
    pub throw: bool,
    pub strike: bool,
    pub transmit: bool,
}

impl Input {
    // A press between two simulation ticks is delivered exactly once.
    pub fn merge(&mut self, next: Self) {
        *self = Self {
            sit: self.sit ^ next.sit,
            interact: self.interact || next.interact,
            attack: self.attack || next.attack,
            item: next.item.or(self.item),
            craft: next.craft.or(self.craft),
            command: next.command.or(self.command),
            mark: self.mark || next.mark,
            ..next
        };
    }
    pub fn take(&mut self) -> Self {
        let value = *self;
        self.sit = false;
        self.interact = false;
        self.attack = false;
        self.item = None;
        self.craft = None;
        self.command = None;
        self.mark = false;
        value
    }
}

fn tick(timer: &mut f32) {
    *timer = (*timer - TICK).max(0.);
}

impl Game {
    pub fn begin(&mut self, spy: impl Into<Option<usize>>, weather_seed: u32) {
        let spy = spy.into();
        *self = Self {
            phase: Phase::Briefing,
            clock: crate::clock::Clock::new(weather_seed),
            humans: self.humans,
            spy,
            cooldown: if spy.is_some() { 14. } else { 0. },
            ..Self::lobby()
        };
        for (p, human) in self.players.iter_mut().zip(self.humans) {
            if human {
                p.pack = [
                    Some(Stack::one(Supply::Axe)),
                    Some(Stack::one(Supply::Shovel)),
                    Some(Stack::one(Supply::Meal)),
                    Some(Stack {
                        kind: Supply::Wood,
                        count: 2,
                    }),
                    None,
                    Some(Stack::one(Supply::Stick)),
                ];
            }
        }
        self.setup_field(weather_seed);
    }

    pub fn start_if_confirmed(&mut self, confirmed: &[bool; SEATS]) {
        if self.phase == Phase::Briefing
            && self
                .humans
                .iter()
                .zip(confirmed)
                .all(|(&human, &ok)| !human || ok)
        {
            self.phase = Phase::Playing;
        }
    }

    /// Compute commands from one authoritative snapshot. Physics commits the
    /// resulting positions and speeds before the next fixed tick.
    pub fn step(&mut self, controls: &[Input; SEATS], trails: &Trails) -> [Vec2; SEATS] {
        let mut velocity = [Vec2::ZERO; SEATS];
        if self.phase != Phase::Playing {
            return velocity;
        }
        self.clock.advance();
        tick(&mut self.cooldown);
        self.fault.iter_mut().for_each(tick);
        self.lock.iter_mut().for_each(tick);
        if self.storm() {
            self.holes.fill(None);
        } else {
            self.holes.iter_mut().flatten().for_each(tick);
        }
        for p in &mut self.players {
            tick(&mut p.rescue);
            tick(&mut p.warmth);
        }
        self.field_tick();
        if self.phase != Phase::Playing {
            return velocity;
        }
        let loss = self.outdoor_loss() + crate::fronts::loss(self) * TICK;
        let responders = self.responders();
        for (id, &human_input) in controls.iter().enumerate() {
            let input = if self.humans[id] {
                human_input
            } else if !self.active(id) {
                continue;
            } else if let Some(target) = responders[id]
                && self.players[target].rescue > 0.
            {
                self.rush_to_patient(id, trails, self.players[target].pos)
            } else if !self.scout.ordered(id)
                && crate::evac::destination(self, id).is_none()
                && let Some(job) = crate::quest::bot(self, id, trails)
            {
                job
            } else {
                self.autopilot(id, trails)
            };
            if let Some(intent) = input.command {
                self.issue(id, intent);
            }
            if !self.active(id) {
                continue;
            }
            if input.transmit {
                crate::social::broadcast(self, id);
            }
            if input.mark {
                crate::scout::mark(self, id);
            }
            velocity[id] = self.advance(id, input, loss);
            if self.phase != Phase::Playing {
                return velocity;
            }
        }
        // A hunter who lands the killing blow this tick cancels the pending bite.
        self.update_wildlife();
        if !(0..SEATS).any(|i| !self.is_spy(i) && self.active(i)) {
            crate::evac::finish(self);
        } else {
            self.send_signal();
        }
        velocity
    }

    pub fn closest_fire(&self, pos: Vec2) -> Vec2 {
        if cabin::inside(pos) {
            cabin::STOVE
        } else if let Some(hut) = island::hut_at(pos) {
            hut - Vec2::Y * 1.44
        } else {
            self.near_fire(pos)
                .filter(|&other| pos.distance_squared(other) < pos.distance_squared(FIRE))
                .unwrap_or(FIRE)
        }
    }

    pub fn fire_in_reach(&self, pos: Vec2) -> Option<Vec2> {
        let source = self.closest_fire(pos);
        (pos.distance_squared(source) <= 2.4 * 2.4).then_some(source)
    }

    // UI and authority resolve the very same prompt. Entering a room or
    // walking through the hearth's radius never starts an activity.
    pub fn interaction(&self, seat: usize) -> Option<Interaction> {
        let p = &self.players[seat];
        match p.stance {
            _ if !self.active(seat) => return None,
            Stance::Attacking => return None,
            Stance::Fishing { .. } => return self.fishing_prompt(seat),
            Stance::Warming | Stance::Sleeping => return Some(Interaction::Stop),
            _ => {}
        }
        let aid = self.rescue_prompt(seat);
        if matches!(aid, Some(Interaction::Work(_))) {
            return aid;
        }
        let drop = self.nearest_drop(seat);
        if matches!(drop, Some(Interaction::Pickup(_))) {
            return drop;
        }
        let facing = p.forward();
        let faces = |point: Vec2| {
            let delta = point - p.pos;
            facing.dot(delta) >= 0.55 * delta.length()
        };
        if let Some(source) = self.fire_in_reach(p.pos)
            && faces(source)
            && !crate::explore::facing_cache(self, seat, source)
        {
            return Some(Interaction::Warm(source));
        }
        if cabin::inside(p.pos) {
            // Any point along the accessible side of the bunk, not just its centre.
            let edge = vec2(
                cabin::BED.x - 0.6,
                p.pos.y.clamp(cabin::BED.y - 1.15, cabin::BED.y + 1.65),
            );
            if p.pos.distance_squared(edge) <= 1.65 * 1.65 && faces(edge) {
                return Some(
                    if self
                        .players
                        .iter()
                        .any(|other| other.stance == Stance::Sleeping)
                    {
                        Interaction::Occupied
                    } else {
                        Interaction::Sleep
                    },
                );
            }
        }
        let field = self.field_prompt(seat);
        if matches!(field, Some(Interaction::Work(_))) {
            return field;
        }
        let pond = self.fishing_prompt(seat);
        if matches!(
            pond,
            Some(Interaction::Work(_) | Interaction::Fish(crate::fishing::Fishing::Cast(_)))
        ) {
            return pond;
        }
        if let Some((chest, point)) = crate::workshop::locker(self, seat) {
            return Some(Interaction::Storage(chest.id, point));
        }
        // Don't let a passive hint (e.g. a frozen pond without a shovel)
        // conceal a usable tool, or why the nearby loot can't be picked up.
        crate::workshop::tool_prompt(self, seat)
            .or(aid)
            .or(drop)
            .or(field)
            .or(pond)
    }

    fn activity(&mut self, i: usize, mut input: Input) -> Vec2 {
        if self.tend_line(i, input) {
            return Vec2::ZERO;
        }
        if self.quest.carrying(i) {
            input.attack = false;
            input.strike = false;
            input.throw = false;
            input.guard = false;
            input.sprint = false;
        }
        if crate::arsenal::combat_input(self, i, &mut input) {
            return Vec2::ZERO;
        }
        let p = &mut self.players[i];
        if !input.activate {
            p.interacted = false;
        }
        if p.swing >= combat::SWING_TICKS {
            p.interrupt();
        }
        if input.attack && p.stance != Stance::Attacking {
            p.interrupt();
            if input.axis != [0, 0] {
                p.yaw = (input.axis[0] as f32).atan2(input.axis[1] as f32);
            }
        }
        if input.attack || p.stance == Stance::Attacking {
            self.swing(i);
            return Vec2::ZERO;
        }
        let dropping = matches!(input.item, Some(ItemCommand::Drop(..)));
        if dropping && input.activate {
            p.interacted = true;
        }
        if input.interact && !dropping && !input.sabotage {
            if !self.humans[i] && cabin::inside(p.pos) {
                p.face(cabin::STOVE);
            }
            if let Some(tap) = self.interaction(i)
                && !matches!(tap, Interaction::Work(_))
            {
                let p = &mut self.players[i];
                p.interacted = true;
                p.interrupt();
                match tap {
                    Interaction::Warm(pos) => {
                        p.face(pos);
                        p.stance = Stance::Warming;
                    }
                    Interaction::Sleep => p.stance = Stance::Sleeping,
                    Interaction::Pickup(index) => self.pickup(i, index),
                    Interaction::Storage(_, point) => p.face(point),
                    Interaction::Fish(crate::fishing::Fishing::Cast(pond)) => {
                        self.cast_line(i, pond)
                    }
                    Interaction::Stop
                    | Interaction::Occupied
                    | Interaction::NeedFood
                    | Interaction::Notice(_)
                    | Interaction::Missing(_)
                    | Interaction::Fish(_) => {}
                    Interaction::Work(_) => unreachable!(),
                }
                return Vec2::ZERO;
            }
        }
        let action = if input.sabotage {
            self.sabotage(i)
        } else if input.activate && !self.players[i].interacted {
            match self.interaction(i) {
                Some(Interaction::Work(task)) => Some(task),
                _ => None,
            }
        } else {
            None
        };
        let target = action.map(|task| task.position(self));
        let p = &mut self.players[i];
        if p.action != action {
            // A teammate finishing a repair must not turn a held contribution
            // into an automatic departure or a payment of another material.
            if matches!(
                p.action,
                Some(
                    Action::Deliver(..)
                        | Action::Loot(_)
                        | Action::Explore(_)
                        | Action::Quest(_)
                        | Action::Arsenal(_)
                        | Action::Fronts(_)
                        | Action::Workshop(_)
                        | Action::Patch(_)
                )
            ) && input.activate
            {
                p.interrupt();
                p.interacted = true;
                return Vec2::ZERO;
            }
            p.progress = 0.;
            p.action = action;
        }
        if let (Some(task), Some(pos)) = (action, target) {
            p.stance = Stance::Standing;
            p.face(pos);
            p.progress += TICK / task.seconds();
        } else if input.axis != [0, 0] {
            p.stance = Stance::Standing;
            let heading = vec2(input.axis[0] as f32, input.axis[1] as f32).normalize();
            p.yaw = heading.x.atan2(heading.y);
            let pace = if p.heat <= 0. || p.food <= 0. {
                1.85
            } else if input.sprint && !p.exhausted {
                5.4
            } else {
                3.2
            };
            return heading * pace;
        } else if input.sit {
            p.stance = if p.stance == Stance::Sitting {
                Stance::Standing
            } else {
                Stance::Sitting
            };
        } else if p.stance == Stance::Warming && self.fire_in_reach(self.players[i].pos).is_none() {
            self.players[i].stance = Stance::Standing;
        }
        Vec2::ZERO
    }

    fn advance(&mut self, i: usize, input: Input, loss: f32) -> Vec2 {
        if let Some(product) = input.craft
            && self.craft(i, product)
        {
            self.scout.feedback(i, SoundKind::Craft);
        }
        if let Some(command) = input.item {
            let hand = self.players[i].equipped();
            self.handle_item(i, command);
            if hand != self.players[i].equipped() && self.players[i].stance == Stance::Attacking {
                self.players[i].interrupt();
            }
        }
        let velocity = self.activity(i, input);
        let sheltered = crate::workshop::sheltered(self, self.players[i].pos);
        let p = &mut self.players[i];
        p.survive(if sheltered { 0. } else { loss });
        if p.hp <= 0. {
            p.fall();
            return Vec2::ZERO;
        } else if p.progress >= 1. - 1e-6 {
            p.progress = 0.;
            let completed = p.action.take().unwrap();
            self.complete(i, completed);
        }
        self.field_motion(i, velocity)
    }

    fn complete(&mut self, i: usize, task: Action) {
        crate::evac::record(self, i, task);
        let p = &mut self.players[i];
        match task {
            Action::BreakIce(pond) => {
                self.holes[pond] = Some(0.);
                p.interacted = true;
                scout::noise(self, island::map().ponds[pond], 14., SoundKind::Ice);
            }
            Action::Rescue(target) => {
                p.interacted = true;
                self.rescue(i, target);
            }
            Action::Loot(b) => {
                p.interacted = true;
                crate::explore::open_cache(self, i, b);
            }
            Action::Install(t) => {
                p.consume(Supply::Cell, 1);
                self.power[t] += 1;
                scout::noise(self, island::map().towers[t], 22., SoundKind::PowerOn);
            }
            Action::Cut(t) => {
                self.power[t] -= 1;
                self.lock[t] = 22.;
                self.cooldown = 13.;
                scout::noise(self, island::map().towers[t], 22., SoundKind::PowerOff);
                self.breaches = self.breaches.saturating_add(1);
                crate::social::sabotage(self, i);
            }
            Action::Tamper(site) => {
                self.fault[site as usize] = 35.;
                self.cooldown = 24.;
                scout::noise(self, site.position(), 14., SoundKind::PowerOff);
                self.breaches = self.breaches.saturating_add(1);
                crate::social::sabotage(self, i);
            }
            Action::Patch(site) => {
                p.interacted = true;
                self.fault[site as usize] = 0.;
                scout::noise(self, site.position(), 14., SoundKind::Repair);
            }
            Action::Deliver(site, kind) => {
                p.interacted = true;
                self.deliver(i, site, kind);
                let cue = if kind == Supply::Cell {
                    SoundKind::PowerOn
                } else {
                    SoundKind::Place
                };
                scout::noise(self, site.position(), 10., cue);
            }
            Action::Transmit => {
                p.interacted = true;
                self.transmit();
                scout::noise(self, Site::Radio.position(), 14., SoundKind::Radio);
            }
            Action::Depart(route) => crate::evac::board(self, i, route),
            Action::Explore(t) => {
                p.interacted = true;
                crate::explore::finish(self, i, t);
            }
            Action::Quest(t) => {
                p.interacted = true;
                crate::quest::finish(self, i, t);
            }
            Action::Arsenal(t) => {
                p.interacted = true;
                crate::arsenal::finish(self, i, t);
            }
            Action::Fronts(t) => {
                p.interacted = true;
                crate::fronts::finish(self, i, t);
            }
            Action::Workshop(t) => {
                p.interacted = true;
                crate::workshop::finish(self, i, t);
            }
        }
    }
}
