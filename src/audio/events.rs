use super::*;
use winter_sim::{
    arsenal, cabin,
    evac::{ROUTES, Trip},
    fronts, island, scout, social,
    wildlife::{self, Species},
    workshop,
};

pub(super) struct Snapshot {
    viewer: usize,
    tick: u64,
    heard: [Option<u16>; 4],
    hp: [f32; SEATS],
    distress: [bool; SEATS],
    exhausted: bool,
    reload: Option<Supply>,
    interference: bool,
    threats: [bool; wildlife::COUNT],
    trips: [Trip; ROUTES.len()],
    passenger: Option<Route>,
}

impl Snapshot {
    fn capture(g: &Game, viewer: usize) -> Self {
        let mut sounds = g.scout.sounds(viewer);
        Self {
            viewer,
            tick: g.elapsed_ticks(),
            heard: std::array::from_fn(|_| sounds.next().map(|s| s.serial)),
            hp: g.players.each_ref().map(|p| p.hp),
            distress: std::array::from_fn(|i| g.evac.calling(i)),
            exhausted: g.players[viewer].exhausted,
            reload: g.arsenal.kits[viewer].reloading,
            interference: fronts::interference(g),
            threats: g
                .animals
                .each_ref()
                .map(|a| a.hp > 0 && a.target().is_some()),
            trips: ROUTES.map(|r| g.evac.trip(r)),
            passenger: g.evac.passenger(viewer),
        }
    }

    // Same continuity window as character interpolation. After a camera cut,
    // rematch or long packet gap the queue describes history, not new sounds.
    pub(super) fn cut(&self, viewer: usize, tick: u64) -> bool {
        self.viewer != viewer || tick.checked_sub(self.tick).is_none_or(|gap| gap > 8)
    }

    fn changes(&self, old: &Self, g: &Game, me: usize, emit: &mut impl FnMut(Clip, f32)) {
        let viewer = self.viewer;
        for sound in g.scout.sounds(viewer) {
            if !old.heard.contains(&Some(sound.serial)) {
                emit(sound.kind.into(), f32::from(sound.volume) / 255.);
            }
        }
        for (i, p) in g.players.iter().enumerate() {
            if old.hp[i] > 0. && p.hp <= 0. {
                emit(Clip::Fall, scout::gain(g, viewer, p.pos, 12.));
            } else if old.hp[i] - p.hp >= 3. {
                // Do not grunt on every tick of hunger and cold.
                emit(Clip::Hurt, scout::gain(g, viewer, p.pos, 9.));
            }
            if self.distress[i] && !old.distress[i] {
                emit(Clip::Mark, 0.9);
            }
            // Calls have their own recipient mask, not the spectated seat's.
            if let Some(call) = social::call(g, me, i)
                && call.sent > old.tick
            {
                emit(if call.radio { Clip::Radio } else { Clip::Mark }, 0.8);
            }
        }
        if self.exhausted && !old.exhausted && g.active(viewer) {
            emit(Clip::Breath, 0.85);
        }
        // The last shot still starts recovery even with no ammunition left.
        // Check only at the edge: picking up ammo mid-cycle isn't a reload.
        if self.reload != old.reload
            && let Some(kind) = self.reload
            && let Some(spec) = arsenal::ranged(kind)
            && g.players[viewer].has(spec.ammo)
        {
            match kind {
                Supply::Pistol => emit(Clip::ReloadPistol, 0.8),
                Supply::Rifle => emit(Clip::ReloadRifle, 0.8),
                Supply::Shotgun => emit(Clip::ReloadShotgun, 0.8),
                Supply::Bow => emit(Clip::Nock, 0.8),
                Supply::Crossbow => emit(Clip::CockCrossbow, 0.8),
                _ => {}
            }
        }
        if self.interference && !old.interference {
            let radio = g.social.radios[me];
            let receiving = g.active(me)
                && g.players[me].has(Supply::Radio)
                && radio.channel != 0
                && radio.percent() > 0;
            let level = if receiving {
                1.
            } else if g.built(Site::Radio) {
                scout::gain(g, viewer, Site::Radio.position(), 12.)
            } else {
                0.
            };
            emit(Clip::Static, level);
        }
        // A pack can start chasing in the same tick. Mix one voice per
        // species, using the loudest audible threat, not one per render frame.
        let mut wolf = 0_f32;
        let mut bear = 0_f32;
        for (i, animal) in g.animals.iter().enumerate() {
            if self.threats[i] && !old.threats[i] {
                let level = scout::gain(g, viewer, animal.pos, 18.);
                match animal.kind {
                    Species::Wolf => wolf = wolf.max(level),
                    Species::Bear => bear = bear.max(level),
                    Species::Rabbit => {}
                }
            }
        }
        if wolf > 0. {
            emit(Clip::Wolf, wolf);
        }
        if bear > 0. {
            emit(Clip::Bear, bear);
        }
        for (i, route) in ROUTES.into_iter().enumerate() {
            match (old.trips[i], self.trips[i]) {
                (Trip::Waiting | Trip::Away(_), Trip::Approaching(_)) => emit(Clip::Radio, 0.9),
                (Trip::Approaching(_), Trip::Docked | Trip::Boarding(_)) => {
                    emit(Clip::Bell, scout::gain(g, viewer, route.position(), 30.));
                }
                _ => {}
            }
        }
        if self.passenger.is_some() && old.passenger.is_none() {
            emit(Clip::Confirm, 0.8);
        }
    }
}

// Only the animation contacts can change between identical fixed snapshots.
// Muting suppresses playback, not consumption of new serials and state edges.
pub(super) fn observe(
    last: &mut Option<Snapshot>,
    g: &Game,
    viewer: usize,
    me: usize,
    audible: bool,
    emit: &mut impl FnMut(Clip, f32),
) -> bool {
    let tick = g.elapsed_ticks();
    if last
        .as_ref()
        .is_some_and(|s| s.viewer == viewer && s.tick == tick)
    {
        return true;
    }
    let now = Snapshot::capture(g, viewer);
    let tracking = last.as_ref().is_some_and(|s| !s.cut(viewer, tick));
    if tracking && audible {
        now.changes(last.as_ref().unwrap(), g, me, emit);
    }
    *last = Some(now);
    tracking
}

fn surface(g: &Game, pos: Vec2, left: bool) -> Clip {
    let side = usize::from(left);
    if cabin::inside(pos)
        || cabin::on_steps(pos)
        || island::hut_index(pos).is_some()
        || island::bridge_gate().contains(pos) && g.built(Site::Bridge)
        || workshop::on_bridge(g, pos)
    {
        [Clip::WoodRight, Clip::WoodLeft][side]
    } else if island::map()
        .ponds
        .iter()
        .any(|p| p.distance_squared(pos) < fronts::ICE_RADIUS.powi(2))
    {
        Clip::IceStep
    } else {
        [Clip::SnowRight, Clip::SnowLeft][side]
    }
}

pub(super) fn footsteps(
    g: &Game,
    viewer: usize,
    contacts: &world::Footfalls,
    mut emit: impl FnMut(Clip, f32),
) {
    for (i, step) in contacts.0.iter().enumerate() {
        let Some(step) = step else { continue };
        if !g.active(i) {
            continue;
        }
        let range = if step.running { 13. } else { 8. };
        let level = scout::gain(g, viewer, step.pos, range);
        if level > 0.01 {
            emit(
                surface(g, step.pos, step.left),
                if step.running { level } else { 0.84 * level },
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winter_sim::{sim::Input, trails::Trails};

    #[test]
    fn contact_material_uses_the_foot_not_the_players_room() {
        let g = Game::lobby();
        assert_eq!(surface(&g, cabin::DOOR + Vec2::Y, false), Clip::WoodRight);
        assert_eq!(surface(&g, cabin::STOVE, true), Clip::WoodLeft);
        assert_eq!(surface(&g, island::map().ponds[0], true), Clip::IceStep);
        assert_eq!(surface(&g, g.players[0].pos, true), Clip::SnowLeft);
    }

    #[test]
    fn only_a_reload_started_with_spare_ammo_plays_the_weapon_once() {
        use Supply::*;
        for (weapon, expected) in [
            (Pistol, Clip::ReloadPistol),
            (Shotgun, Clip::ReloadShotgun),
            (Rifle, Clip::ReloadRifle),
            (Bow, Clip::Nock),
            (Crossbow, Clip::CockCrossbow),
        ] {
            let mut g = Game::lobby();
            g.players[0].pack.fill(None);
            g.players[0].pack[EQUIPPED as usize] = Some(Stack::one(weapon));
            let ammo = arsenal::ranged(weapon).unwrap().ammo;
            let mut last = Snapshot::capture(&g, 0);
            let mut heard = Vec::new();
            for (reload, spare, cue) in [
                (Some(weapon), false, None),
                (Some(weapon), true, None),
                (None, true, None),
                (Some(weapon), true, Some(expected)),
                (Some(weapon), true, None),
            ] {
                g.arsenal.kits[0].reloading = reload;
                g.players[0].pack[0] = spare.then_some(Stack::one(ammo));
                let now = Snapshot::capture(&g, 0);
                now.changes(&last, &g, 0, &mut |clip, _| heard.push(clip));
                assert_eq!(heard.as_slice(), cue.as_slice());
                heard.clear();
                last = now;
            }
        }
    }

    #[test]
    fn quiet_frames_skips_and_spectator_cuts_do_not_replay_an_old_inventory_sound() {
        let mut g = Game::lobby();
        g.phase = Phase::Playing;
        g.humans.fill(true);
        let trails = Trails::default();
        let mut last = None;
        let mut heard = Vec::new();
        let mut listen = |g: &Game, viewer, audible| {
            observe(&mut last, g, viewer, 0, audible, &mut |clip, volume| {
                if volume > 0.01 {
                    heard.push(clip);
                }
            });
        };
        listen(&g, 0, true);
        let mut eat = [Input::default(); SEATS];
        eat[0].item = Some(ItemCommand::Use(0, Supply::Meal));
        let idle = [Input::default(); SEATS];
        g.step(&eat, &trails);
        g.step(&idle, &trails);
        listen(&g, 0, true);
        listen(&g, 0, true);
        g.players[0].pack[0] = Some(Stack::one(Supply::Meal));
        g.step(&eat, &trails);
        listen(&g, 0, false);
        g.step(&idle, &trails);
        listen(&g, 0, true);
        listen(&g, 1, true);
        listen(&g, 0, true);
        g.players[0].pack[0] = Some(Stack::one(Supply::Meal));
        g.step(&eat, &trails);
        for _ in 0..8 {
            g.step(&idle, &trails);
        }
        listen(&g, 0, true);
        assert_eq!(heard, [Clip::Eat]);
        assert!(last.unwrap().cut(0, 0));
    }
}
