use std::path::PathBuf;

use bevy::prelude::*;
use leafwing_input_manager::prelude::{InputManagerPlugin, InputMap};

use crate::{Binding, Bindings, Key, Settings, storage};

fn input_map(bindings: &Bindings) -> InputMap<Key> {
    let mut inputs = InputMap::default();
    for (&key, &binding) in bindings {
        match binding {
            Binding::Keyboard(code) => inputs.insert(key, code),
            Binding::Modifier(modifier) => inputs.insert(key, modifier),
            Binding::Mouse(button) => inputs.insert(key, button),
        };
    }
    inputs
}

pub(super) fn install_controls(app: &mut App, settings: Settings) {
    app.add_plugins(InputManagerPlugin::<Key>::default());
    // Leafwing 0.22 stores the global map and its required ActionState on one entity.
    let mut applied = settings.bindings.clone();
    app.world_mut().spawn(input_map(&applied));
    app.insert_resource(settings);
    app.add_systems(
        PostUpdate,
        move |prefs: Res<Settings>, mut map: Single<&mut InputMap<Key>>| {
            if prefs.is_changed() && !prefs.is_added() && prefs.bindings != applied {
                **map = input_map(&prefs.bindings);
                applied.clone_from(&prefs.bindings);
            }
        },
    );
}

pub(super) fn preferences(app: &mut App, path: PathBuf) -> Settings {
    let (settings, mut original) = match storage::load(&path) {
        Ok(loaded) => loaded,
        Err(error) => {
            warn!(
                "Cannot load {}: {error}; using defaults without saving",
                path.display()
            );
            return Settings::default();
        }
    };
    // Only successful saves advance this snapshot, independently of the live input map.
    let mut saved = settings.clone();
    app.add_systems(Last, move |current: Res<Settings>| {
        if current.is_changed() && *current != saved {
            match storage::save(&path, original.as_deref(), &current) {
                Ok(contents) => {
                    original = Some(contents);
                    saved.clone_from(&current);
                }
                Err(error) => warn!("Cannot save {}: {error}", path.display()),
            }
        }
    });
    settings
}
