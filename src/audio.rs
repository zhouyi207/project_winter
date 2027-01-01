mod ambience;
mod events;
mod interface;

use crate::{menu::Desk, world};
use bevy::{audio::Volume, prelude::*};
use interface::Screen;
use winter_controls::Settings;
use winter_sim::{evac, game::*, scout::SoundKind};

pub(crate) use interface::UiSound;

pub fn plugin(app: &mut App) {
    app.add_message::<UiSound>()
        .add_systems(Startup, (load, ambience::setup))
        // Read this frame's foot contacts and interpolated vehicle positions.
        .add_systems(PostUpdate, (play, ambience::mix).after(world::Present));
}

// Keep the asset table and its indices together. The exhaustive conversion
// makes a new authoritative event without a corresponding recording an error.
macro_rules! clips {
    ($($event:ident: $file:literal,)* ; $($local:ident: $path:literal,)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Clip { $($event,)* $($local,)* }

        impl From<SoundKind> for Clip {
            fn from(kind: SoundKind) -> Self {
                match kind { $(SoundKind::$event => Self::$event,)* }
            }
        }

        const FILES: &[&str] = &[
            $(concat!("sounds/", $file, ".wav"),)*
            $(concat!("sounds/", $path, ".wav"),)*
        ];
    };
}

clips! {
    Pistol: "combat/pistol",
    Rifle: "combat/rifle",
    Shotgun: "combat/shotgun",
    Bow: "combat/bow",
    Crossbow: "combat/crossbow",
    Swing: "combat/swing",
    Strike: "combat/strike",
    Impact: "impact",
    Alarm: "combat/alarm",
    Trap: "combat/trap",
    Mine: "combat/mine",
    Flare: "combat/flare",
    Smoke: "combat/smoke",
    Chop: "field/chop",
    MineRock: "field/mine_rock",
    Ice: "field/ice",
    Gather: "field/gather",
    Pickup: "pickup",
    Drop: "field/drop",
    Equip: "field/equip",
    Eat: "field/eat",
    Treat: "field/treat",
    Place: "field/place",
    Craft: "field/craft",
    Repair: "field/repair",
    Search: "field/search",
    Cast: "wild/cast",
    Bite: "wild/bite",
    Reel: "wild/reel",
    Dig: "field/dig",
    Pour: "field/pour",
    Ignite: "field/ignite",
    PowerOn: "power_on",
    PowerOff: "power_off",
    Radio: "signals/radio",
    Mark: "signals/mark",
    Page: "signals/page",
    Confirm: "signals/confirm",
    Reject: "signals/error",
    Avalanche: "signals/avalanche",
    DryFire: "combat/dry_fire",
    ;
    SnowRight: "snow_1",
    SnowLeft: "snow_2",
    WoodRight: "wood_1",
    WoodLeft: "wood_2",
    IceStep: "wild/step_ice",
    Bell: "bell",
    ReloadShotgun: "combat/reload",
    ReloadPistol: "combat/reload_pistol",
    ReloadRifle: "combat/reload_rifle",
    Nock: "combat/nock",
    CockCrossbow: "combat/cock_crossbow",
    Hurt: "wild/hurt",
    Breath: "wild/breath",
    Fall: "wild/fall",
    Wolf: "wild/wolf",
    Bear: "wild/bear",
    Static: "signals/static",
    Focus: "signals/focus",
    Select: "signals/select",
    Back: "signals/back",
}

#[derive(Resource)]
struct Library([Handle<AudioSource>; FILES.len()]);

fn load(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Library(std::array::from_fn(|i| server.load(FILES[i]))));
}

#[derive(Component)]
struct OneShot(f32);

#[derive(Default)]
struct Listener {
    screen: Option<Screen>,
    events: Option<events::Snapshot>,
}

fn play(
    mut commands: Commands,
    game: Res<Game>,
    desk: Res<Desk>,
    draft: Option<Res<crate::menu::options::Draft>>,
    prefs: Res<Settings>,
    contacts: Res<world::Footfalls>,
    library: Res<Library>,
    mut listener: Local<Listener>,
    mut input: MessageReader<UiSound>,
    mut playing: Query<(
        Entity,
        &OneShot,
        &mut PlaybackSettings,
        Option<&mut AudioSink>,
    )>,
) {
    let gain = if prefs.muted {
        0.
    } else {
        f32::from(prefs.audio.effects) / 100.
    };
    let viewer = evac::watch(&game, desk.me);
    let now = Screen::capture(&game, &desk, draft.as_deref());
    let previous = listener.screen.replace(now);
    let cut = previous.is_some_and(|old| old.phase != now.phase || !old.frozen && now.frozen)
        || listener
            .events
            .as_ref()
            .is_some_and(|s| s.cut(viewer, game.elapsed_ticks()));
    if prefs.is_changed() || cut {
        for (entity, effect, mut playback, sink) in &mut playing {
            if cut || gain == 0. {
                // Also discard pending loads: unmuting or changing perspective
                // must not play the tail of a previous listener's one-shot.
                commands.entity(entity).try_despawn();
                continue;
            }
            let volume = Volume::Linear(effect.0 * gain);
            if let Some(mut sink) = sink {
                if sink.volume() != volume {
                    sink.set_volume(volume);
                }
            } else if playback.volume != volume {
                playback.volume = volume;
            }
        }
    }
    let mut emit = |cue: Clip, volume: f32| {
        if gain > 0. && volume > 0.01 {
            commands.spawn((
                OneShot(volume),
                AudioPlayer::new(library.0[cue as usize].clone()),
                PlaybackSettings {
                    volume: Volume::Linear(volume * gain),
                    ..PlaybackSettings::DESPAWN
                },
            ));
        }
    };
    let interaction = input.read().copied().last();
    if let Some(old) = previous
        && let Some((cue, volume)) = now.feedback(old, interaction)
    {
        emit(cue, volume);
    }
    if game.phase != Phase::Playing {
        listener.events = None;
        return;
    }
    let audible = gain > 0. && !now.frozen;
    let tracking = events::observe(
        &mut listener.events,
        &game,
        viewer,
        desk.me,
        audible,
        &mut emit,
    );
    if tracking && audible {
        events::footsteps(&game, viewer, &contacts, emit);
    }
}
