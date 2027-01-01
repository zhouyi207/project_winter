use super::*;
use winter_sim::{evac::Trip, fronts, island, scout};

#[derive(Clone, Copy)]
enum Source {
    Wind,
    Blizzard,
    Sea,
    Hearth,
    Generator,
    Engine(Route),
    Flyby,
}

#[derive(Component)]
pub(super) struct Track {
    source: Source,
    level: f32,
}

pub(super) fn setup(mut commands: Commands, server: Res<AssetServer>) {
    use Source::*;
    let mut spawn = |source, clip: Handle<AudioSource>| {
        commands.spawn((
            Track { source, level: 0. },
            AudioPlayer::new(clip),
            PlaybackSettings::LOOP.paused(),
        ));
    };
    for (source, path) in [
        (Wind, "sounds/wind.wav"),
        (Blizzard, "sounds/wild/blizzard.wav"),
        (Sea, "sounds/wild/sea.wav"),
        (Hearth, "sounds/wild/fire.wav"),
        (Generator, "sounds/signals/generator.wav"),
        (Engine(Route::Car), "sounds/car.wav"),
        (Engine(Route::Boat), "sounds/boat.wav"),
    ] {
        spawn(source, server.load(path));
    }
    let plane = server.load("sounds/plane.wav");
    spawn(Engine(Route::Plane), plane.clone());
    spawn(Flyby, plane);
}

fn engine(route: Route, trip: Trip, storm: bool) -> f32 {
    if route == Route::Plane && storm && !matches!(trip, Trip::Departing(_)) {
        return 0.;
    }
    match trip {
        Trip::Approaching(_) | Trip::Departing(_) => 0.85,
        Trip::Docked | Trip::Boarding(_) => 0.32,
        Trip::Waiting | Trip::Away(_) => 0.,
    }
}

fn level(source: Source, g: &Game, viewer: usize, fleet: &world::Fleet, shelter: f32) -> f32 {
    use Source::*;
    if g.phase != Phase::Playing {
        return if matches!(source, Wind) { 0.75 } else { 0. };
    }
    let pos = g.players[viewer].pos;
    match source {
        Wind if !g.storm() => 0.88 * shelter,
        Blizzard if g.storm() => 0.85 * shelter,
        Sea => (1. - island::inland(pos) / 14.).clamp(0., 1.) * shelter,
        Hearth => scout::gain(g, viewer, g.closest_fire(pos), 8.),
        Generator if g.built(Site::Generator) => {
            scout::gain(g, viewer, Site::Generator.position(), 16.) * 0.78
        }
        Engine(route) => {
            let volume = engine(route, g.evac.trip(route), g.storm());
            if volume == 0. || g.evac.passenger(viewer) == Some(route) {
                return volume;
            }
            let Some(at) = fleet.position(route) else {
                return 0.;
            };
            let range = match route {
                Route::Car => 30.,
                Route::Boat => 38.,
                Route::Plane => 55.,
            };
            volume * scout::gain(g, viewer, at.xz(), range)
        }
        Flyby if fronts::current(g) == Some(fronts::Event::Flyby) => {
            let t = fronts::progress(g);
            0.6 * shelter * 4. * t * (1. - t)
        }
        _ => 0.,
    }
}

pub(super) fn mix(
    game: Res<Game>,
    desk: Res<Desk>,
    prefs: Res<Settings>,
    fleet: Res<world::Fleet>,
    time: Res<Time>,
    mut tracks: Query<(&mut Track, &mut AudioSink)>,
) {
    let viewer = evac::watch(&game, desk.me);
    let shelter = if game.indoors(viewer) { 0.23 } else { 1. };
    let quiet = prefs.muted || desk.frozen();
    let fade = time.delta_secs() * 2.5;
    for (mut track, mut sink) in &mut tracks {
        let slider = match track.source {
            Source::Engine(_) | Source::Flyby => prefs.audio.effects,
            _ => prefs.audio.wind,
        };
        let next = if quiet || slider == 0 {
            0.
        } else {
            let target =
                level(track.source, &game, viewer, &fleet, shelter) * f32::from(slider) / 100.;
            target.clamp(track.level - fade, track.level + fade)
        };
        if next == track.level {
            continue;
        }
        track.level = next;
        if next == 0. {
            sink.pause();
        } else {
            sink.set_volume(Volume::Linear(next));
            if sink.is_paused() {
                sink.play();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pre_departure_aircraft_are_grounded_and_docked_motors_idle() {
        let moving = engine(Route::Boat, Trip::Approaching(5), true);
        let idle = engine(Route::Boat, Trip::Docked, true);
        assert!(moving > idle && idle > 0.);
        assert_eq!(engine(Route::Car, Trip::Away(5), false), 0.);
        for trip in [Trip::Approaching(1), Trip::Docked, Trip::Boarding(3)] {
            assert_eq!(engine(Route::Plane, trip, true), 0.);
            assert!(engine(Route::Plane, trip, false) > 0.);
        }
        assert!(engine(Route::Plane, Trip::Departing(1), true) > 0.);
    }
}
