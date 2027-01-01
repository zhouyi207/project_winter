mod ground;

use crate::{game::*, island, obstacles::reachable, scout::SoundKind, workshop::Transfer};
use bevy::prelude::Vec2;
use std::sync::Arc;

const HAND: usize = EQUIPPED as usize;
const REACH: f32 = 1.65;

impl Person {
    pub(super) fn can_store(&self, kind: Supply) -> bool {
        self.can_fit(kind, 1)
    }

    pub(crate) fn can_fit(&self, kind: Supply, quantity: u16) -> bool {
        if kind.stackable()
            && let Some(stack) = self.pack.iter().flatten().find(|s| s.kind == kind)
        {
            return stack.count.checked_add(quantity).is_some();
        }
        self.space() > 0
    }

    pub(super) fn store(&mut self, kind: Supply) -> bool {
        self.store_stack(Stack::one(kind))
    }

    pub(crate) fn store_stack(&mut self, stack: Stack) -> bool {
        let bag = &mut self.pack[..HAND];
        if stack.kind.stackable()
            && let Some(existing) = bag.iter_mut().flatten().find(|s| s.kind == stack.kind)
        {
            let Some(total) = existing.count.checked_add(stack.count) else {
                return false;
            };
            existing.count = total;
            return true;
        }
        let Some(empty) = bag.iter_mut().find(|s| s.is_none()) else {
            return false;
        };
        *empty = Some(stack);
        true
    }

    pub(super) fn remove(&mut self, slot: u8) -> Option<Stack> {
        self.pack.get_mut(slot as usize)?.take()
    }

    // Take exactly one unit from the selected slot, not another stack of that kind.
    pub(crate) fn spend_one(&mut self, index: u8) {
        let slot = &mut self.pack[index as usize];
        let stack = slot.as_mut().unwrap();
        stack.count -= 1;
        if stack.count == 0 {
            *slot = None;
        }
    }

    // Ingredients stack; a project can also accept several single-slot cells.
    pub(super) fn consume(&mut self, kind: Supply, mut quantity: u16) {
        for slot in &mut self.pack[..HAND] {
            let Some(stack) = slot.as_mut().filter(|s| s.kind == kind) else {
                continue;
            };
            let taken = quantity.min(stack.count);
            stack.count -= taken;
            quantity -= taken;
            if stack.count == 0 {
                *slot = None;
            }
            if quantity == 0 {
                return;
            }
        }
        unreachable!("ingredients checked before consumption")
    }

    pub(super) fn needs_meal(&self) -> bool {
        self.food < 46. || self.heat < 30. || self.hp < 58.
    }

    pub(super) fn food_slot(&self) -> Option<u8> {
        (0..EQUIPPED).find(|&i| self.slot(i).is_some_and(Supply::edible))
    }

    pub fn ration(&self) -> Option<ItemCommand> {
        let index = self.food_slot()?;
        Some(ItemCommand::Use(index, self.slot(index)?))
    }

    pub(super) fn eat(&mut self, food: Supply) {
        let meal = food.nutrition().expect("consumed item must be edible");
        self.warmth = self.warmth.max(meal.warmth);
        self.food = (self.food + meal.food).min(100.);
        self.heat = (self.heat + meal.heat).min(100.);
        self.hp = (self.hp + meal.hp).min(100.);
    }

    pub fn cycle_weapon(&self) -> Option<ItemCommand> {
        // Cycle by type, not by the first occupied slot: swaps change slot order.
        use Supply::*;
        const ORDER: [Supply; 12] = [
            Stick, Axe, Shovel, Pickaxe, Knife, Spear, Bow, Crossbow, Pistol, Rifle, Shotgun, Torch,
        ];
        let start = ORDER
            .iter()
            .position(|&kind| self.equipped() == Some(kind))
            .map_or(0, |i| i + 1);
        ORDER
            .iter()
            .cycle()
            .skip(start)
            .take(ORDER.len())
            .find_map(|&kind| {
                (0..EQUIPPED)
                    .find(|&i| self.slot(i) == Some(kind))
                    .map(|i| ItemCommand::Use(i, kind))
            })
    }
}

impl Game {
    pub(super) fn handle_item(&mut self, seat: usize, command: ItemCommand) {
        let p = &mut self.players[seat];
        let (ItemCommand::Use(index, kind) | ItemCommand::Drop(index, kind)) = command;
        if p.slot(index) != Some(kind) {
            return;
        }
        match command {
            ItemCommand::Drop(..) => {
                let from = p.pos;
                let stack = p.pack[index as usize].unwrap();
                if let Some(landing) = self.discard_plan(seat, stack) {
                    self.players[seat].remove(index);
                    let pos = landing.put(self, stack);
                    self.workshop.transfers[seat] = Some(Transfer {
                        tick: self.elapsed_ticks(),
                        hand: from,
                        kind,
                        ground: pos,
                        pickup: false,
                    });
                    self.scout.feedback(seat, SoundKind::Drop);
                }
            }
            ItemCommand::Use(_, food) if food.edible() => {
                p.spend_one(index);
                p.eat(food);
                self.scout.feedback(seat, SoundKind::Eat);
            }
            ItemCommand::Use(_, Supply::Radio) => crate::social::use_radio(self, seat),
            ItemCommand::Use(_, Supply::Pack) => crate::workshop::expand(self, seat, index),
            ItemCommand::Use(
                _,
                Supply::Trap
                | Supply::Alarm
                | Supply::Mine
                | Supply::Bait
                | Supply::Smoke
                | Supply::Flare
                | Supply::Bandage
                | Supply::Splint
                | Supply::Antidote,
            ) => {
                let count = p.slot_count(index);
                crate::arsenal::use_item(self, seat, index, kind);
                if kind == Supply::Flare && self.players[seat].slot_count(index) < count {
                    crate::fronts::flare(self, seat);
                }
            }
            ItemCommand::Use(_, Supply::Campfire) => {
                if self.deploy_fire(seat, index) {
                    self.scout.feedback(seat, SoundKind::Ignite);
                }
            }
            ItemCommand::Use(_, kind) if kind.handheld() => {
                if index < EQUIPPED {
                    p.pack.swap(index as usize, HAND);
                } else if let Some(free) = p.pack[..HAND].iter().position(Option::is_none) {
                    p.pack.swap(free, HAND);
                } else {
                    return;
                }
                self.scout.feedback(seat, SoundKind::Equip);
            }
            // Materials are spent only by an explicit recipe or project.
            ItemCommand::Use(..) => {}
        }
    }

    pub(super) fn nearest_drop(&self, seat: usize) -> Option<Interaction> {
        let p = &self.players[seat];
        let mut result = None;
        let mut best = REACH * REACH;
        for (index, d) in self.ground.iter().enumerate() {
            let dist = d.pos.distance_squared(p.pos);
            if dist > best || (dist == best && matches!(result, Some(Interaction::Pickup(_)))) {
                continue;
            }
            let fits = p.can_fit(d.kind, d.count);
            if (!fits && (!self.humans[seat] || result.is_some()))
                || (!self.humans[seat] && !self.wants_drop(seat, d.kind))
                || !self.within_reach(p.pos, d.pos)
            {
                continue;
            }
            if fits {
                best = dist;
                result = Some(Interaction::Pickup(index));
            } else {
                result = Some(Interaction::Notice("背包已满"));
            }
        }
        result
    }

    pub(super) fn pickup(&mut self, seat: usize, index: usize) {
        let GroundItem { kind, count, pos } = self.ground[index];
        if self.players[seat].store_stack(Stack { kind, count }) {
            self.workshop.transfers[seat] = Some(Transfer {
                tick: self.elapsed_ticks(),
                hand: self.players[seat].pos,
                kind,
                ground: pos,
                pickup: true,
            });
            Arc::make_mut(&mut self.ground).swap_remove(index);
            self.scout.feedback(seat, SoundKind::Pickup);
        }
    }
}
