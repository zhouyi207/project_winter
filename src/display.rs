use bevy::{
    asset::RenderAssetUsages,
    camera::{CameraUpdateSystems, RenderTarget, visibility::RenderLayers},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages},
    window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode},
    winit::{UpdateMode, WinitSettings},
};
use std::time::Duration;
use winter_controls::{Settings, Video};

// One canvas for the 3D view and HUD. Only its pixel density can vary.
const UNIT: UVec2 = uvec2(8, 5);
const UNITS: u32 = 160;
pub(crate) const CANVAS: UVec2 = uvec2(UNIT.x * UNITS, UNIT.y * UNITS);

pub fn canvas() -> Node {
    Node {
        width: px(CANVAS.x),
        height: px(CANVAS.y),
        align_self: AlignSelf::Center,
        justify_self: JustifySelf::Center,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    }
}

fn fit(size: UVec2) -> UVec2 {
    UNIT * (size / UNIT).min_element().max(1)
}

fn source_size(video: Video, window: UVec2) -> UVec2 {
    // A borderless window is desktop-sized; its render resolution is still selectable.
    fit(if video.fullscreen {
        video.resolution.into()
    } else {
        window
    })
}

#[derive(Event)]
pub struct ApplyVideo;

fn frame_pacing(limit: u16) -> WinitSettings {
    if limit == 0 {
        return WinitSettings::game();
    }
    // Winit queues input until the next deadline. Mouse motion must not
    // bypass the cap, and the fixed simulation clock remains independent.
    let capped = |fps: u16| UpdateMode::Reactive {
        wait: Duration::from_secs_f64(1. / f64::from(fps)),
        react_to_device_events: false,
        react_to_user_events: false,
        react_to_window_events: false,
    };
    WinitSettings {
        focused_mode: capped(limit),
        unfocused_mode: capped(limit.min(60)),
    }
}

fn apply(window: &mut Window, video: Video) {
    window.present_mode = if video.vsync {
        PresentMode::AutoVsync
    } else {
        PresentMode::AutoNoVsync
    };
    window.mode = if video.fullscreen {
        WindowMode::BorderlessFullscreen(MonitorSelection::Current)
    } else {
        WindowMode::Windowed
    };
    if !video.fullscreen && window.physical_size().to_array() != video.resolution {
        let [w, h] = video.resolution;
        window.resolution.set_physical_resolution(w, h);
    }
}

pub fn plugin(app: &mut App) {
    // Set the initial size before winit creates the native window, not a frame later.
    let current = app.world().resource::<Settings>().video;
    let world = app.world_mut();
    let mut windows = world.query_filtered::<&mut Window, With<PrimaryWindow>>();
    let mut window = windows.single_mut(world).unwrap();
    window.resolution.set_scale_factor_override(Some(1.));
    apply(&mut window, current);
    app.insert_resource(frame_pacing(current.fps_limit))
        .add_systems(PostStartup, compose)
        .add_observer(
            |_: On<ApplyVideo>,
             prefs: Res<Settings>,
             mut pacing: ResMut<WinitSettings>,
             mut window: Single<&mut Window, With<PrimaryWindow>>| {
                apply(&mut window, prefs.video);
                *pacing = frame_pacing(prefs.video.fps_limit);
            },
        )
        .add_systems(PostUpdate, resize.before(CameraUpdateSystems))
        .add_systems(PostUpdate, tint_mist.before(CameraUpdateSystems));
}

fn extent(size: UVec2) -> Extent3d {
    Extent3d {
        width: size.x,
        height: size.y,
        depth_or_array_layers: 1,
    }
}

#[derive(Component)]
struct SceneImage;

#[derive(Component)]
struct Margin;

fn tint_mist(game: Res<winter_sim::game::Game>, mut mist: Query<&mut ImageNode, With<Margin>>) {
    // The feather and the letterbox are drawn by the UI camera. Leaving
    // either snow-white at midnight surrounds the darkness with a bright frame.
    let shade = if game.phase == winter_sim::game::Phase::Playing {
        let day = winter_sim::fronts::light(&game);
        1. - 0.95 * (1. - day).powi(3)
    } else {
        1.
    };
    let tint = Color::srgb(shade, shade, shade);
    for mut bank in &mut mist {
        if bank.color != tint {
            bank.color = tint;
        }
    }
}

// The world camera never targets the entire window. Even a transparent fog
// pixel, a resize or a projection change cannot reveal anything outside 16:10.
fn compose(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    window: Single<&Window, With<PrimaryWindow>>,
    prefs: Res<Settings>,
    world: Single<Entity, With<Camera3d>>,
) {
    let size = source_size(prefs.video, window.physical_size());
    let mut target = Image::new_uninit(
        extent(size),
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    target.texture_descriptor.usage =
        TextureUsages::TEXTURE_BINDING | TextureUsages::RENDER_ATTACHMENT;
    let image = images.add(target);
    commands
        .entity(*world)
        .insert(RenderTarget::Image(image.clone().into()));
    commands.spawn((
        Camera2d,
        Camera {
            order: 1,
            ..default()
        },
        RenderLayers::none(),
        Msaa::Off,
        IsDefaultUiCamera,
    ));
    commands.spawn((
        GlobalZIndex(-3),
        Margin,
        Node {
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(images.add(mist(false))).with_mode(NodeImageMode::Stretch),
        Pickable::IGNORE,
    ));
    commands
        .spawn((
            SceneImage,
            GlobalZIndex(-2),
            canvas(),
            ImageNode::new(image).with_mode(NodeImageMode::Stretch),
            Pickable::IGNORE,
        ))
        .with_child((
            Margin,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                ..default()
            },
            ImageNode::new(images.add(mist(true))).with_mode(NodeImageMode::Stretch),
            Pickable::IGNORE,
        ));
}

fn resize(
    window: Single<&Window, With<PrimaryWindow>>,
    prefs: Res<Settings>,
    node: Single<&ImageNode, With<SceneImage>>,
    mut images: ResMut<Assets<Image>>,
    mut scale: ResMut<UiScale>,
    draft: Option<ResMut<crate::menu::options::Draft>>,
    mut previous: Local<Option<(UVec2, Video)>>,
) {
    let size = window.physical_size();
    if size.min_element() == 0 {
        return;
    }
    // A manual drag updates the open dialog, not the saved preferences.
    if let Some(mut draft) = draft
        && (draft.is_added() || previous.is_none_or(|(last, _)| last != size))
        && window.mode == WindowMode::Windowed
        && !draft.prefs.video.fullscreen
        && Video::valid_resolution(size.to_array())
    {
        draft.prefs.video.resolution = size.to_array();
    }
    let state = Some((size, prefs.video));
    if *previous == state {
        return;
    }
    *previous = state;
    let fit_scale = fit(size).y as f32 / CANVAS.y as f32;
    if scale.0 != fit_scale {
        scale.0 = fit_scale;
    }
    let pixels = source_size(prefs.video, size);
    if images.get(&node.image).unwrap().size() != pixels {
        images.get_mut(&node.image).unwrap().resize(extent(pixels));
    }
}

// Smooth value noise at several scales gives the opaque banks depth. The
// feather on the inner edge is identical for everyone, behind the HUD.
fn cloud(p: Vec2) -> f32 {
    let base = p.floor().as_uvec2();
    let f = p.fract();
    let t = f * f * (3. - 2. * f);
    let sample = |x: u32, y: u32| {
        let n = (base.x + x).wrapping_mul(0x7feb352d) ^ (base.y + y).wrapping_mul(0x846ca68b);
        let h = (n ^ (n >> 16)).wrapping_mul(0x45d9f3b);
        h as f32 / u32::MAX as f32
    };
    sample(0, 0)
        .lerp(sample(1, 0), t.x)
        .lerp(sample(0, 1).lerp(sample(1, 1), t.x), t.y)
}

fn mist(feather: bool) -> Image {
    let size = CANVAS / 4;
    let mut pixels = Vec::with_capacity((size.x * size.y * 4) as usize);
    for y in 0..size.y {
        for x in 0..size.x {
            let edge = x.min(size.x - 1 - x).min(y.min(size.y - 1 - y));
            if feather && edge >= 14 {
                pixels.extend([0; 4]);
                continue;
            }
            let p = vec2(x as f32, y as f32) * vec2(0.022, 0.038);
            let n = 0.54 * cloud(p) + 0.29 * cloud(p * 2.7) + 0.17 * cloud(p * 7.1);
            let alpha = if feather {
                (1. - edge as f32 / (6. + 8. * n)).max(0.).powi(2)
            } else {
                1.
            };
            let c = (100. + n * 103.) as u8;
            pixels.extend([c, c + 22, c + 36, (255. * alpha) as u8]);
        }
    }
    Image::new(
        extent(size),
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    #[test]
    fn frame_cap_survives_input_and_focus_changes_and_can_be_removed() {
        let low = frame_pacing(30);
        assert_eq!(low.focused_mode, low.unfocused_mode);
        let UpdateMode::Reactive {
            wait,
            react_to_device_events,
            react_to_window_events,
            ..
        } = low.focused_mode
        else {
            panic!("30 FPS must be capped");
        };
        assert_eq!(wait, Duration::from_nanos(33_333_333));
        assert!(!react_to_device_events && !react_to_window_events);
        let high = frame_pacing(144);
        assert_eq!(high.unfocused_mode, frame_pacing(60).focused_mode);
        assert_ne!(high.focused_mode, high.unfocused_mode);
        assert_eq!(frame_pacing(0).focused_mode, UpdateMode::Continuous);
    }

    #[test]
    fn ultrawide_tall_and_high_resolution_views_show_the_same_world() {
        let mut outdoors = crate::world::camera::outdoor_projection();
        let mut indoors = PerspectiveProjection {
            fov: 0.91,
            ..default()
        };
        let mut reference = None;
        for (window, expected) in [
            ((1280, 800), (1280, 800)),
            ((2560, 1600), (2560, 1600)),
            ((3440, 1440), (2304, 1440)),
            ((3840, 2160), (3456, 2160)),
            ((1024, 768), (1024, 640)),
            ((900, 1600), (896, 560)),
            ((1366, 768), (1224, 765)),
        ] {
            let frame = fit(window.into());
            assert_eq!(frame, expected.into());
            outdoors.update(frame.x as f32, frame.y as f32);
            indoors.update(frame.x as f32, frame.y as f32);
            let projections = (outdoors.get_clip_from_view(), indoors.get_clip_from_view());
            assert_eq!(*reference.get_or_insert(projections), projections);
        }
        let video = Video {
            resolution: [1920, 1080],
            fullscreen: true,
            vsync: true,
            fps_limit: 0,
        };
        assert_eq!(source_size(video, uvec2(3440, 1440)), uvec2(1728, 1080));
    }
}
