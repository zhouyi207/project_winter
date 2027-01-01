use super::{Desk, Menu, Mode};
use bevy::{
    camera::Exposure,
    input::keyboard::KeyboardInput,
    prelude::*,
    ui::UiSystems,
    window::{CursorGrabMode, CursorOptions, PrimaryWindow},
};
use std::fmt::Write;
use winter_controls::{ActionState, Key, Settings, Video};
use winter_sim::game::{Game, Phase};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tab {
    General,
    Graphics,
    Audio,
    Keys,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Edit {
    Tab(Tab),
    Brightness(u8),
    Fps(bool),
    Confine(bool),
    Resolution([u32; 2]),
    Dimension(usize),
    Fullscreen(bool),
    FpsLimit(u16),
    Vsync(bool),
    Sound(bool),
    Wind(u8),
    Effects(u8),
    Voice(bool),
    Microphone(u8),
    Playback(u8),
    Listen(Key),
    ResetKeys,
    StopCapture,
    Revert,
    Cancel,
    Apply,
}

/// Only Apply publishes a draft. A dragged window may refresh its resolution
/// while open; the other edits remain independent of the live preferences.
#[derive(Resource)]
pub(crate) struct Draft {
    pub(crate) prefs: Settings,
    pub(crate) tab: Tab,
    pub(crate) capture: Option<Key>,
    pub(crate) conflict: Option<Key>,
    pub(crate) dimension: Option<(usize, String)>,
}

impl Draft {
    pub(crate) fn open(prefs: &Settings) -> Self {
        Self {
            prefs: prefs.clone(),
            tab: Tab::General,
            capture: None,
            conflict: None,
            dimension: None,
        }
    }

    pub(crate) fn is_capturing(&self) -> bool {
        self.capture.is_some() || self.dimension.is_some()
    }

    pub(crate) fn resolution(&self) -> [u32; 2] {
        let mut size = self.prefs.video.resolution;
        if let Some((index, digits)) = &self.dimension {
            size[*index] = digits.parse().unwrap_or(0);
        }
        size
    }

    fn stop_capture(&mut self) {
        self.capture = None;
        self.conflict = None;
        self.dimension = None;
    }

    pub(crate) fn input(
        mut draft: ResMut<Self>,
        clicked: Option<Menu>,
        keys: &ActionState<Key>,
        keyboard: &ButtonInput<KeyCode>,
        prefs: &mut ResMut<Settings>,
        commands: &mut Commands,
    ) -> bool {
        if keyboard.just_pressed(KeyCode::Escape) {
            if !draft.is_capturing() {
                return true;
            }
            draft.stop_capture();
            return false;
        }
        let command = match (clicked, draft.capture, draft.dimension.as_ref()) {
            (Some(Menu::Edit(edit)), _, _) => edit,
            (_, Some(action), _) => {
                if let Some(&code) = keyboard.get_just_pressed().next() {
                    draft.conflict = draft.prefs.rebind(action, code).err();
                    if draft.conflict.is_none() {
                        draft.capture = None;
                    }
                }
                return false;
            }
            (_, _, Some((index, _))) => {
                if keyboard.just_pressed(KeyCode::Tab) {
                    Edit::Dimension(1 - *index)
                } else if keyboard.just_pressed(KeyCode::Enter)
                    || keyboard.just_pressed(KeyCode::NumpadEnter)
                {
                    Edit::Resolution(draft.resolution())
                } else {
                    return false;
                }
            }
            _ => return keys.just_pressed(&Key::Back),
        };
        if command == Edit::Apply && draft.capture.is_some() {
            return false;
        }
        if draft.dimension.is_some()
            && !matches!(command, Edit::Revert | Edit::StopCapture | Edit::Cancel)
        {
            let size = draft.resolution();
            if !Video::valid_resolution(size) {
                return false;
            }
            draft.prefs.video.resolution = size;
        }
        draft.stop_capture();
        match command {
            Edit::Tab(tab) => draft.tab = tab,
            Edit::Brightness(value) => draft.prefs.general.brightness = value,
            Edit::Fps(on) => draft.prefs.general.show_fps = on,
            Edit::Confine(on) => draft.prefs.general.confine_cursor = on,
            Edit::Resolution(size) => draft.prefs.video.resolution = size,
            Edit::Dimension(index) => draft.dimension = Some((index, String::with_capacity(4))),
            Edit::Fullscreen(value) => draft.prefs.video.fullscreen = value,
            Edit::FpsLimit(value) => draft.prefs.video.fps_limit = value,
            Edit::Vsync(value) => draft.prefs.video.vsync = value,
            Edit::Sound(on) => draft.prefs.muted = !on,
            Edit::Wind(value) => draft.prefs.audio.wind = value,
            Edit::Effects(value) => draft.prefs.audio.effects = value,
            Edit::Voice(on) => draft.prefs.audio.voice = on,
            Edit::Microphone(value) => draft.prefs.audio.microphone = value,
            Edit::Playback(value) => draft.prefs.audio.playback = value,
            Edit::Listen(key) => draft.capture = Some(key),
            Edit::ResetKeys => draft.prefs.reset_bindings(),
            Edit::StopCapture => (),
            Edit::Revert => draft.prefs.clone_from(prefs),
            Edit::Cancel => return true,
            Edit::Apply => {
                if **prefs != draft.prefs {
                    std::mem::swap(&mut **prefs, &mut draft.prefs);
                }
                commands.trigger(crate::display::ApplyVideo);
                return true;
            }
        }
        false
    }
}

// ButtonInput has no ordering for multiple digits arriving on the same frame.
// Read the event stream before the session handles Enter, including at low FPS.
fn type_resolution(mut events: MessageReader<KeyboardInput>, draft: Option<ResMut<Draft>>) {
    let Some(mut draft) = draft.filter(|d| d.dimension.is_some()) else {
        events.clear();
        return;
    };
    for event in events.read().filter(|e| e.state.is_pressed()) {
        match event.key_code {
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape | KeyCode::Tab => break,
            KeyCode::Backspace => {
                draft.dimension.as_mut().unwrap().1.pop();
            }
            _ => {
                if let Some(text) = &event.text {
                    for digit in text.chars().filter(char::is_ascii_digit) {
                        let digits = &mut draft.dimension.as_mut().unwrap().1;
                        if digits.len() == 4 {
                            break;
                        }
                        digits.push(digit);
                    }
                }
            }
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(PreUpdate, type_resolution)
        .add_systems(Startup, frame_counter)
        .add_systems(
            PostUpdate,
            (exposure, confine, count_frames.before(UiSystems::Prepare)),
        );
}

fn exposure(
    mut commands: Commands,
    prefs: Res<Settings>,
    cameras: Query<(Entity, Ref<Camera3d>, Option<&Exposure>)>,
) {
    for (entity, camera, current) in &cameras {
        if prefs.is_changed() || camera.is_added() {
            // Exposure energy doubles for each stop subtracted from EV100.
            let gain = f32::from(prefs.general.brightness) / 100.;
            let ev100 = Exposure::default().ev100 - gain.log2();
            if current.copied().unwrap_or_default().ev100 != ev100 {
                commands.entity(entity).insert(Exposure { ev100 });
            }
        }
    }
}

fn confine(
    prefs: Res<Settings>,
    desk: Res<Desk>,
    game: Res<Game>,
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let (window, mut cursor) = window.into_inner();
    let mode = if prefs.general.confine_cursor
        && window.focused
        && game.phase == Phase::Playing
        && desk.mode != Mode::Lost
        && !desk.overlay_open()
    {
        CursorGrabMode::Confined
    } else {
        CursorGrabMode::None
    };
    if cursor.grab_mode != mode {
        cursor.grab_mode = mode;
    }
}

#[derive(Component)]
struct Counter;

fn frame_counter(mut commands: Commands, server: Res<AssetServer>) {
    commands
        .spawn((crate::display::canvas(), GlobalZIndex(20), Pickable::IGNORE))
        .with_child((
            Counter,
            Node {
                position_type: PositionType::Absolute,
                left: px(26),
                top: px(1),
                padding: UiRect::horizontal(px(8)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.06, 0.09, 0.82)),
            Text::new(String::with_capacity(12)),
            TextFont::from_font_size(16.).with_font(server.load("ui/Fieldkit.ttf")),
            Visibility::Hidden,
            Pickable::IGNORE,
        ));
}

fn count_frames(
    prefs: Res<Settings>,
    game: Res<Game>,
    desk: Res<Desk>,
    time: Res<Time<Real>>,
    mut sample: Local<(u32, f32)>,
    counter: Single<(&mut Text, &mut Visibility), With<Counter>>,
) {
    let (mut label, mut visible) = counter.into_inner();
    if !prefs.general.show_fps
        || game.phase != Phase::Playing
        || desk.mode == Mode::Lost
        || desk.overlay_open()
    {
        visible.set_if_neq(Visibility::Hidden);
        *sample = (0, 0.);
        return;
    }
    sample.0 += 1;
    sample.1 += time.delta_secs();
    if sample.1 >= 0.5 {
        let fps = (sample.0 as f32 / sample.1).round() as u32;
        *sample = (0, 0.);
        label.0.clear();
        write!(label.0, "{fps} FPS").unwrap();
        visible.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    fn input(world: &mut World, command: Option<Edit>, key: Option<KeyCode>) -> bool {
        let mut keyboard = ButtonInput::default();
        if let Some(key) = key {
            keyboard.press(key);
        }
        world
            .run_system_once(
                move |draft: ResMut<Draft>, mut prefs: ResMut<Settings>, mut commands: Commands| {
                    Draft::input(
                        draft,
                        command.map(Menu::Edit),
                        &ActionState::default(),
                        &keyboard,
                        &mut prefs,
                        &mut commands,
                    )
                },
            )
            .unwrap()
    }

    #[test]
    fn revert_restores_the_current_profile_after_a_key_reset_and_other_edits() {
        let mut live = Settings::default();
        live.rebind(Key::Sprint, KeyCode::KeyI).unwrap();
        live.audio.wind = 30;
        let mut world = World::new();
        world.insert_resource(Draft::open(&live));
        world.insert_resource(live.clone());
        for command in [Edit::ResetKeys, Edit::Wind(60), Edit::Tab(Tab::Keys)] {
            assert!(!input(&mut world, Some(command), None));
        }
        assert_eq!(world.resource::<Settings>(), &live);
        assert_ne!(world.resource::<Draft>().prefs, live);
        assert!(!input(&mut world, Some(Edit::Revert), None));
        assert_eq!(world.resource::<Draft>().prefs, live);
    }

    #[test]
    fn conflict_and_invalid_dimensions_cannot_apply_or_consume_escape_twice() {
        let mut world = World::new();
        let live = Settings::default();
        world.insert_resource(Draft::open(&live));
        world.insert_resource(live.clone());
        input(
            &mut world,
            Some(Edit::Listen(Key::Up)),
            Some(KeyCode::Enter),
        );
        assert!(!input(&mut world, None, Some(KeyCode::KeyQ)));
        assert_eq!(world.resource::<Draft>().conflict, Some(Key::TurnLeft));
        assert!(!input(&mut world, Some(Edit::Apply), None));
        assert!(!input(&mut world, None, Some(KeyCode::Escape)));
        assert!(!world.resource::<Draft>().is_capturing());
        world.resource_mut::<Draft>().dimension = Some((0, "9300".into()));
        assert!(!input(&mut world, None, Some(KeyCode::Enter)));
        assert!(world.resource::<Draft>().is_capturing());
        assert!(!input(&mut world, Some(Edit::Apply), None));
        assert!(!input(&mut world, None, Some(KeyCode::Escape)));
        assert!(input(&mut world, None, Some(KeyCode::Escape)));
        assert_eq!(world.resource::<Settings>(), &live);
    }
}
