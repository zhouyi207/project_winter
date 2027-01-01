use std::fs;

use super::runtime::{install_controls, preferences};
use super::storage::{load, save};
use super::*;
use bevy::input::InputPlugin;
use leafwing_input_manager::prelude::Buttonlike;

#[test]
fn rejects_malformed_or_ambiguous_preferences() {
    for text in [
        "(suit: 4)",
        "(video: (resolution: (1280, 0), fullscreen: false, vsync: true))",
        "(video: (resolution: (1280, 800), fullscreen: false, vsync: true, fps_limit: 1))",
        "(general: (brightness: 49, show_fps: true, confine_cursor: true))",
        "(general: (brightness: 151, show_fps: true, confine_cursor: true))",
        "(audio: (wind: 100, effects: 100, voice: true, microphone: 101, playback: 0))",
        "(sensitivity: NaN)",
        "(sensitivity: 0.49)",
        "(sensitivity: 2.01)",
        "(mute: true)",
        "(bindings: {TurnLeft: Mouse(Left)})",
        "(bindings: {TurnRight: Keyboard(KeyV)})",
        "(bindings: {Interact: Keyboard(KeyE)})",
        "(bindings: {Sprint: Keyboard(NotAKey)})",
        "(bindings: {Guid: Keyboard(Tab)})",
        "(bindings: {Up: Keyboard(KeyI), Up: Keyboard(KeyW)})",
        "(bindings: {Up: Keyboard(KeyI), Down: Keyboard(KeyI)})",
    ] {
        assert!(ron::from_str::<Settings>(text).is_err(), "{text}");
    }
}

#[test]
fn legacy_profile_frees_q_and_e_without_losing_unrelated_bindings() {
    let prefs: Settings = ron::from_str(
        "(suit: 2, close_camera: true, sensitivity: 1.5, bindings: {
                Camera: Keyboard(KeyV), Orbit: Mouse(Right), Recenter: Mouse(Middle),
                Interact: Keyboard(KeyE), Sabotage: Keyboard(KeyQ), Map: Mouse(Left),
                Ping: Keyboard(KeyF), Vote1: Keyboard(Digit1), Vote2: Keyboard(Digit2),
                Vote3: Keyboard(Digit3), Vote4: Keyboard(Digit4), Eat: Keyboard(KeyI)
            })",
    )
    .unwrap();
    assert_eq!(prefs.suit, 2);
    assert_eq!(prefs.bindings[&Key::Map], Binding::Mouse(MouseButton::Left));
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin));
    install_controls(&mut app, prefs);
    app.update();
    let mut states = app.world_mut().query::<&ActionState<Key>>();
    for (key, turn) in [
        (KeyCode::KeyQ, Key::TurnLeft),
        (KeyCode::KeyE, Key::TurnRight),
    ] {
        key.press(app.world_mut());
        app.update();
        let state = states.single(app.world()).unwrap();
        assert!(state.just_pressed(&turn));
        assert!(!state.pressed(&Key::Interact) && !state.pressed(&Key::Sabotage));
        key.release(app.world_mut());
    }
    KeyCode::KeyF.press(app.world_mut());
    KeyCode::Space.press(app.world_mut());
    KeyCode::KeyX.press(app.world_mut());
    KeyCode::KeyI.press(app.world_mut());
    app.update();
    let state = states.single(app.world()).unwrap();
    assert!(state.pressed(&Key::Interact) && state.pressed(&Key::Sabotage));
    assert!(state.just_pressed(&Key::UseItem));
    assert!(state.just_pressed(&Key::Attack));
    assert!(!state.pressed(&Key::TurnLeft) && !state.pressed(&Key::TurnRight));
}

#[test]
fn old_space_interaction_moves_unless_f_was_customised() {
    let old: Settings =
        ron::from_str("(bindings:{Interact:Keyboard(Space),Ping:Keyboard(KeyF)})").unwrap();
    assert_eq!(old.binding_label(Key::Interact), "F");
    assert_eq!(old.binding_label(Key::Attack), "空格");
    let custom: Settings =
        ron::from_str("(bindings:{Interact:Keyboard(Space),Up:Keyboard(KeyF)})").unwrap();
    assert_eq!(custom.binding_label(Key::Interact), "空格");
    assert_eq!(custom.binding_label(Key::Up), "F");
    assert_ne!(
        custom.bindings[&Key::Attack],
        custom.bindings[&Key::Interact]
    );
}

#[test]
fn crafting_supersedes_the_old_tab_default_but_not_a_rebind() {
    let old: Settings =
        ron::from_str("(bindings:{Map:Keyboard(Tab),Mute:Keyboard(KeyM),Sit:Keyboard(KeyH)})")
            .unwrap();
    assert_eq!(old.binding_label(Key::Craft), "Tab");
    assert_eq!(old.binding_label(Key::Map), "M");
    assert_eq!(old.binding_label(Key::Sit), "H");
    let saved: Settings =
        ron::from_str("(bindings:{Craft:Keyboard(KeyB),Map:Keyboard(Tab),Mute:Keyboard(KeyM)})")
            .unwrap();
    assert_eq!(saved.binding_label(Key::Craft), "B");
    assert_eq!(saved.binding_label(Key::Map), "Tab");
    assert_eq!(saved.binding_label(Key::Mute), "M");
}

#[test]
fn remapping_replaces_the_old_key_but_preserves_other_actions() {
    let settings: Settings =
        ron::from_str("(bindings: {Up: Keyboard(KeyI), Map: Mouse(Left)})").unwrap();

    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin));
    install_controls(&mut app, settings);
    app.update();
    KeyCode::KeyW.press(app.world_mut());
    MouseButton::Left.press(app.world_mut());
    KeyCode::ShiftRight.press(app.world_mut());
    app.update();
    let mut actions = app.world_mut().query::<&ActionState<Key>>();
    let state = actions.single(app.world()).unwrap();
    assert!(!state.pressed(&Key::Up));
    assert!(state.just_pressed(&Key::Map));
    assert!(state.pressed(&Key::Sprint));

    KeyCode::KeyI.press(app.world_mut());
    KeyCode::ShiftRight.release(app.world_mut());
    KeyCode::ShiftLeft.press(app.world_mut());
    app.update();
    let state = actions.single(app.world()).unwrap();
    assert!(state.just_pressed(&Key::Up));
    assert!(state.pressed(&Key::Sprint));
}

#[test]
fn unchanged_rebind_preserves_the_original_partial_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ron");
    let original = "(role: Spy, bindings: {Interact: Keyboard(KeyG)})";
    fs::write(&path, original).unwrap();
    let mut app = App::new();
    let settings = preferences(&mut app, path.clone());
    app.insert_resource(settings);
    app.world_mut()
        .resource_mut::<Settings>()
        .rebind(Key::Interact, KeyCode::KeyG)
        .unwrap();
    app.update();
    assert_eq!(fs::read_to_string(&path).unwrap(), original);
}

#[test]
fn changes_persist_without_losing_remaps_or_external_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ron");
    fs::write(
        &path,
        "(role: Spy, bindings: {Guide: Keyboard(Tab), Mute: Keyboard(KeyM), Interact: Keyboard(KeyG)})",
    )
    .unwrap();
    let mut app = App::new();
    let settings = preferences(&mut app, path.clone());
    app.insert_resource(settings);
    app.world_mut().resource_mut::<Settings>().suit = 3;
    app.update();
    let (saved, contents) = load(&path).unwrap();
    assert_eq!(saved.suit, 3);
    let contents = contents.unwrap();
    assert!(!contents.contains("role:"));
    assert!(!contents.contains("Guide:"));
    assert_eq!(saved.binding_label(Key::Craft), "Tab");
    assert_eq!(saved.binding_label(Key::Map), "M");
    assert_eq!(
        saved.bindings[&Key::Interact],
        Binding::Keyboard(KeyCode::KeyG)
    );

    assert_ne!(
        saved.bindings[&Key::DropItem],
        saved.bindings[&Key::Interact]
    );
    fs::write(&path, "(unfinished").unwrap();
    app.world_mut().resource_mut::<Settings>().suit = 2;
    app.update();
    assert_eq!(fs::read_to_string(&path).unwrap(), "(unfinished");

    // A failed save must not advance either the settings or the on-disk snapshot.
    fs::write(&path, &contents).unwrap();
    app.world_mut().resource_mut::<Settings>().suit = 2;
    app.update();
    assert_eq!(load(&path).unwrap().0.suit, 2);
}

#[test]
fn conflicting_keys_are_not_stolen_and_accepted_keys_work_without_restart() {
    let mut prefs = Settings::default();
    for (code, owner) in [
        (KeyCode::ShiftRight, Key::Sprint),
        (KeyCode::KeyQ, Key::TurnLeft),
        (KeyCode::KeyE, Key::TurnRight),
        (KeyCode::KeyF, Key::Interact),
        (KeyCode::Space, Key::Attack),
    ] {
        assert_eq!(prefs.rebind(Key::Up, code), Err(owner));
    }
    assert_eq!(prefs, Settings::default());
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, InputPlugin));
    install_controls(&mut app, prefs);
    app.update();
    app.world_mut()
        .resource_mut::<Settings>()
        .rebind(Key::Up, KeyCode::KeyI)
        .unwrap();
    app.update();
    let mut states = app.world_mut().query::<&ActionState<Key>>();
    KeyCode::KeyW.press(app.world_mut());
    app.update();
    assert!(!states.single(app.world()).unwrap().pressed(&Key::Up));
    KeyCode::KeyI.press(app.world_mut());
    app.update();
    assert!(states.single(app.world()).unwrap().pressed(&Key::Up));
}

#[test]
fn existing_video_profiles_keep_their_sync_mode_without_an_extra_cap() {
    let prefs: Settings =
        ron::from_str("(video: (resolution: (1600, 900), fullscreen: true, vsync: false))")
            .unwrap();
    assert_eq!(prefs.video.resolution, [1600, 900]);
    assert!(prefs.video.fullscreen && !prefs.video.vsync);
    assert_eq!(prefs.video.fps_limit, 0);
}

#[test]
fn video_and_keys_persist_together_and_reset_is_keys_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ron");
    let mut prefs: Settings = ron::from_str("(muted: true)").unwrap();
    prefs.video = Video {
        resolution: [3440, 1440],
        fullscreen: true,
        vsync: false,
        fps_limit: 144,
    };
    prefs.general = General {
        brightness: 150,
        show_fps: true,
        confine_cursor: true,
    };
    prefs.audio = Audio {
        wind: 0,
        effects: 30,
        voice: false,
        microphone: 70,
        playback: 90,
    };
    prefs.rebind(Key::Guard, KeyCode::KeyJ).unwrap();
    prefs.rebind(Key::Interact, KeyCode::ControlLeft).unwrap();
    save(&path, None, &prefs).unwrap();
    let mut restored = load(&path).unwrap().0;
    assert_eq!(restored, prefs);
    assert_eq!(
        restored.rebind(Key::Map, KeyCode::ControlRight),
        Err(Key::Interact)
    );
    restored.reset_bindings();
    assert_eq!(restored.bindings, Settings::default().bindings);
    assert_eq!(restored.video, prefs.video);
    assert_eq!(restored.general, prefs.general);
    assert_eq!(restored.audio, prefs.audio);
    assert!(restored.muted);
}

#[test]
fn invalid_existing_file_stays_untouched_after_a_menu_change() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.ron");
    fs::write(&path, "(suit: 9)").unwrap();
    let mut app = App::new();
    let settings = preferences(&mut app, path.clone());
    assert_eq!(settings, Settings::default());
    app.insert_resource(settings);
    app.world_mut().resource_mut::<Settings>().muted = true;
    app.update();
    assert_eq!(fs::read_to_string(path).unwrap(), "(suit: 9)");
}
