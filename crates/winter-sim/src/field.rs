//! Journal and container commands are intents; only the running host mutates field state.
use crate::{arsenal, evac, explore, fronts, game::*, quest, scout, social, workshop};
use bevy::prelude::Vec2;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum Command {
    Explore(explore::Command),
    Scout(scout::Command),
    Quest(quest::Command),
    Arsenal(arsenal::Command),
    Fronts(fronts::Command),
    Workshop(workshop::Command),
    Social(social::Command),
    Evac(evac::Command),
}

#[derive(PartialEq)]
pub struct Contents {
    pub name: &'static str,
    pub pos: Vec2,
    pub items: [Option<Find>; workshop::STORAGE],
}

#[derive(Clone, Copy, PartialEq)]
pub struct Find {
    pub stack: Stack,
    pub take: Option<Command>,
}

impl Contents {
    fn from_slots(
        name: &'static str,
        pos: Vec2,
        p: &Person,
        slots: &[Option<Stack>],
        take: impl Fn(u8, Stack) -> Command,
    ) -> Self {
        // Compact the display, never the source slot encoded in the claim.
        let mut items = [None; workshop::STORAGE];
        let occupied = slots.iter().enumerate().filter_map(|(row, slot)| {
            let stack = (*slot)?;
            Some(Find {
                stack,
                take: p
                    .can_fit(stack.kind, stack.count)
                    .then(|| take(row as u8, stack)),
            })
        });
        for (row, find) in occupied.enumerate() {
            items[row] = Some(find);
        }
        Self { name, pos, items }
    }
}

impl Game {
    /// World containers stay open for everyone. A shared locker is inspected
    /// locally; choosing a row still requires an authoritative withdrawal.
    pub fn contents(&self, i: usize, inspecting: Option<u16>) -> Option<Contents> {
        if self.phase != Phase::Playing || !self.active(i) {
            return None;
        }
        let p = &self.players[i];
        if fronts::opened(self, i) {
            return Some(Contents::from_slots(
                "空投箱",
                self.fronts.origin,
                p,
                &self.fronts.cargo,
                |slot, _| {
                    Command::Fronts(fronts::Command::Take {
                        start: self.fronts.start,
                        slot,
                    })
                },
            ));
        }
        if let Some((id, opened, slots)) = explore::supplies(self, i) {
            return Some(Contents::from_slots(
                "补给箱",
                crate::island::map().boxes[id],
                p,
                &slots,
                |row, _| {
                    Command::Explore(explore::Command::Supply {
                        id: id as u8,
                        opened,
                        row,
                    })
                },
            ));
        }
        if let Some(id) = explore::opened(self, i) {
            return Some(Contents::from_slots(
                explore::fixture(id).name(),
                explore::Task::Search(id as u8).position(self),
                p,
                &self.explore.contents(id),
                |row, stack| {
                    Command::Explore(explore::Command::Take {
                        id: id as u8,
                        row,
                        kind: stack.kind,
                    })
                },
            ));
        }
        let id = inspecting?;
        let (chest, pos) = workshop::locker(self, i)?;
        (chest.id == id).then(|| {
            Contents::from_slots("共享储物箱", pos, p, &chest.slots, |row, stack| {
                Command::Workshop(workshop::Command::Take(
                    workshop::Container::Shared(id),
                    row,
                    stack,
                ))
            })
        })
    }

    pub(super) fn setup_field(&mut self, seed: u32) {
        explore::setup(self, seed);
        scout::setup(self, seed);
        quest::setup(self, seed);
        fronts::setup(self, seed);
        workshop::setup(self, seed);
        evac::setup(self, seed);
    }

    pub(super) fn field_tick(&mut self) {
        explore::tick(self);
        scout::tick(self);
        quest::tick(self);
        arsenal::tick(self);
        fronts::tick(self);
        workshop::tick(self);
        social::tick(self);
        evac::tick(self);
    }

    pub(super) fn issue(&mut self, seat: usize, command: Command) {
        match command {
            Command::Evac(cmd) => evac::issue(self, seat, cmd),
            _ if !self.active(seat) => (),
            Command::Explore(cmd) => explore::issue(self, seat, cmd),
            Command::Scout(cmd) => scout::issue(self, seat, cmd),
            Command::Quest(cmd) => quest::issue(self, seat, cmd),
            Command::Arsenal(cmd) => arsenal::issue(self, seat, cmd),
            Command::Fronts(cmd) => fronts::issue(self, seat, cmd),
            Command::Workshop(cmd) => workshop::issue(self, seat, cmd),
            Command::Social(cmd) => social::issue(self, seat, cmd),
        }
    }

    // Keep the bridge traversable once built: nobody should be stranded at the airstrip.
    fn nearby_facility(&self, seat: usize) -> Option<Site> {
        let pos = self.players[seat].pos;
        [Site::Generator, Site::Radio, Site::Plane, Site::Boat]
            .into_iter()
            .find(|s| s.position().distance_squared(pos) <= Site::REACH * Site::REACH)
    }

    pub(super) fn fault_action(&self, seat: usize) -> Option<Action> {
        if !self.is_spy(seat) || self.cooldown > 0. || !self.active(seat) {
            return None;
        }
        let site = self.nearby_facility(seat)?;
        self.built(site).then_some(Action::Tamper(site))
    }

    pub(super) fn field_prompt(&self, seat: usize) -> Option<Interaction> {
        if let Some(site) = self.nearby_facility(seat)
            && self.fault[site as usize] > 0.
        {
            return Some(Interaction::Work(Action::Patch(site)));
        }
        // A passive instruction from one system must not mask usable work in another.
        let mut hint = None;
        for query in [
            arsenal::prompt,
            quest::prompt,
            fronts::prompt,
            explore::prompt,
            workshop::prompt,
            Game::work_prompt,
        ] {
            match query(self, seat) {
                Some(job @ Interaction::Work(_)) => return Some(job),
                other => hint = hint.or(other),
            }
        }
        hint
    }

    pub(super) fn field_motion(&self, i: usize, velocity: Vec2) -> Vec2 {
        let v = if self.quest.carrying(i) {
            velocity.clamp_length_max(1.9)
        } else {
            velocity
        };
        let v = arsenal::motion(self, i, v);
        let v = fronts::motion(self, i, v);
        let v = workshop::motion(self, i, v);
        social::motion(self, i, v)
    }
}
