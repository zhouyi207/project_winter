use crate::{cabin, game::*, island};
use bevy::prelude::Vec2;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recipe {
    pub output: Supply,
    pub ingredients: Vec<(Supply, u16)>,
    #[serde(default)]
    pub fire: bool,
}

// The wheel and the authority use the same immutable room configuration.
// Guests receive it once, before the first UI frame, along with the seed.
static BOOK: OnceLock<Vec<Recipe>> = OnceLock::new();

pub fn recipes() -> &'static [Recipe] {
    BOOK.get_or_init(|| {
        let book: Vec<Recipe> = crate::config("crafting.ron");
        validate(&book).expect("invalid assets/config/crafting.ron");
        book
    })
}

pub fn select_recipes(book: Vec<Recipe>) -> Result<(), String> {
    validate(&book)?;
    if let Err(other) = BOOK.set(book)
        && recipes() != other
    {
        return Err("制作配方与房主不一致".into());
    }
    Ok(())
}

fn validate(book: &[Recipe]) -> Result<(), String> {
    if book.is_empty() {
        return Err("empty crafting wheel".into());
    }
    for (i, recipe) in book.iter().enumerate() {
        let product = recipe.output;
        if book[..i].iter().any(|r| r.output == product) {
            return Err(format!("duplicate recipe: {product:?}"));
        }
        if recipe.ingredients.is_empty() || Supply::MATERIALS.contains(&product) {
            return Err(format!("invalid recipe: {product:?}"));
        }
        for (j, &(kind, count)) in recipe.ingredients.iter().enumerate() {
            if count == 0
                || !Supply::MATERIALS.contains(&kind)
                || recipe.ingredients[..j].iter().any(|&(k, _)| k == kind)
            {
                return Err(format!("invalid cost for {product:?}: {kind:?} × {count}"));
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Availability {
    Ready,
    Missing,
    NeedFire,
    Full,
    Down,
}

impl Recipe {
    pub fn availability(&self, player: &Person, near_fire: bool) -> Availability {
        if player.hp <= 0. {
            return Availability::Down;
        }
        // Ingredients are stackable. A recipe can use the last slot by
        // spending the final unit in a stack, even with a full pack.
        let mut frees_slot = false;
        for &(kind, cost) in &self.ingredients {
            let held = player.count(kind);
            if held < cost {
                return Availability::Missing;
            }
            frees_slot |= held == cost;
        }
        if self.fire && !near_fire {
            return Availability::NeedFire;
        }
        if frees_slot || player.space() > 0 {
            Availability::Ready
        } else {
            Availability::Full
        }
    }
}

impl Game {
    fn ready_recipe(&self, seat: usize, output: Supply) -> Option<&'static Recipe> {
        if self.phase != Phase::Playing {
            return None;
        }
        let recipe = recipes().iter().find(|r| r.output == output)?;
        let p = &self.players[seat];
        let near_fire = recipe.fire && self.fire_in_reach(p.pos).is_some();
        (recipe.availability(p, near_fire) == Availability::Ready).then_some(recipe)
    }

    pub fn can_craft(&self, seat: usize, output: Supply) -> bool {
        self.ready_recipe(seat, output).is_some()
    }

    pub(crate) fn craft(&mut self, seat: usize, output: Supply) -> bool {
        let Some(recipe) = self.ready_recipe(seat, output) else {
            return false;
        };
        let p = &mut self.players[seat];
        for &(kind, cost) in &recipe.ingredients {
            p.consume(kind, cost);
        }
        assert!(
            p.store(output),
            "recipe must reserve a slot before spending"
        );
        true
    }

    pub(crate) fn deploy_fire(&mut self, seat: usize, slot: u8) -> bool {
        let p = &self.players[seat];
        if self.phase != Phase::Playing
            || p.hp <= 0.
            || p.slot(slot) != Some(Supply::Campfire)
            || self.fires.len() >= crate::game::MAX_FIRES
            || !outdoors(p.pos)
        {
            return false;
        }
        let Some(pos) = self.fire_spot(seat).filter(|&pos| outdoors(pos)) else {
            return false;
        };
        self.players[seat].remove(slot);
        Arc::make_mut(&mut self.fires).push(pos);
        true
    }

    pub(super) fn near_fire(&self, pos: Vec2) -> Option<Vec2> {
        self.fires
            .iter()
            .copied()
            .min_by(|a, b| a.distance_squared(pos).total_cmp(&b.distance_squared(pos)))
    }
}

fn outdoors(pos: Vec2) -> bool {
    !cabin::inside(pos) && !cabin::on_steps(pos) && island::hut_index(pos).is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{sim::Input, trails::Trails};
    use Supply::*;

    fn room() -> Game {
        let mut g = Game::lobby();
        g.humans.fill(true);
        g.begin(3, 1);
        g.start_if_confirmed(&[true; SEATS]);
        g
    }

    #[test]
    fn craft_each_product_from_exact_materials_only_once() {
        let mut g = room();
        let paths = Trails::default();
        for recipe in recipes() {
            let p = &mut g.players[1];
            p.pack.fill(None);
            for (slot, &(kind, count)) in p.pack.iter_mut().zip(&recipe.ingredients) {
                *slot = Some(Stack { kind, count });
            }
            p.pos = FIRE + Vec2::Y * 1.5;
            assert!(g.can_craft(1, recipe.output));
            let mut pending = Input::default();
            pending.merge(Input {
                craft: Some(recipe.output),
                ..Input::default()
            });
            pending.merge(Input::default());
            let mut input = [Input::default(); SEATS];
            input[1] = pending.take();
            g.step(&input, &paths);
            assert_eq!(pending.take().craft, None);
            assert_eq!(g.players[1].count(recipe.output), 1);
            assert!(
                Supply::MATERIALS
                    .iter()
                    .all(|&kind| !g.players[1].has(kind))
            );
            assert!(!g.craft(1, recipe.output));
            if recipe.output.handheld() {
                g.handle_item(1, ItemCommand::Use(0, recipe.output));
                assert_eq!(g.players[1].equipped(), Some(recipe.output));
            }
        }
    }

    #[test]
    fn failed_craft_never_charges_and_spent_stacks_free_space() {
        let mut g = room();
        let p = &mut g.players[0];
        p.pack[..EQUIPPED as usize].fill(Some(Stack::one(Meal)));
        p.pack[2] = Some(Stack {
            kind: Wood,
            count: 2,
        });
        let before = p.pack;
        for invalid in [Axe, Shovel, Cell, Torch] {
            assert!(!g.can_craft(0, invalid));
            assert!(!g.craft(0, invalid));
            assert_eq!(g.players[0].pack, before);
        }
        g.players[0].hp = 0.;
        assert!(!g.craft(0, Campfire));
        assert_eq!(g.players[0].pack, before);
        g.players[0].hp = 80.;
        assert!(g.craft(0, Campfire));
        assert_eq!(g.players[0].slot(2), Some(Campfire));
        assert_eq!(
            g.players[0].equipped(),
            before[EQUIPPED as usize].map(|s| s.kind)
        );
        assert_eq!(g.players[0].count(Meal), 4);
    }

    #[test]
    fn placed_fire_warms_a_teammate_and_never_consumes_indoors() {
        let mut g = room();
        g.players[0].pack[0] = Some(Stack::one(Campfire));
        g.players[0].pos = cabin::STOVE;
        let deploy = ItemCommand::Use(0, Campfire);
        g.handle_item(0, deploy);
        assert!(g.fires.is_empty());
        assert_eq!(g.players[0].slot(0), Some(Campfire));
        let snow = FIRE + Vec2::Y * 4.;
        g.players[0].pos = snow;
        g.players[0].face(snow + Vec2::Y);
        g.handle_item(0, deploy);
        g.handle_item(0, deploy);
        assert_eq!(g.players[0].slot(0), None);
        assert_eq!(g.fires.len(), 1);
        let fire = g.fires[0];
        g.players[2].pos = snow;
        g.players[2].face(fire);
        g.players[2].heat = 25.;
        assert_eq!(g.interaction(2), Some(Interaction::Warm(fire)));
        let mut inputs = [Input::default(); SEATS];
        inputs[2].interact = true;
        g.step(&inputs, &Trails::default());
        assert_eq!(g.players[2].stance, Stance::Warming);
        assert!(g.players[2].heat > 25.);
        g.begin(2, 2);
        assert!(g.fires.is_empty());
    }

    #[test]
    fn malformed_recipes_cannot_create_free_items_or_charge_twice() {
        for source in [
            "[]",
            "[(output:Torch, ingredients:[])]",
            "[(output:Torch, ingredients:[(Wood,0)])]",
            "[(output:Torch, ingredients:[(Stone,1),(Stone,1)])]",
            "[(output:Stick, ingredients:[(Wood,1)]),(output:Stick, ingredients:[(Wood,2)])]",
        ] {
            let book: Vec<Recipe> = ron::from_str(source).unwrap();
            assert!(validate(&book).is_err());
        }
    }
}
