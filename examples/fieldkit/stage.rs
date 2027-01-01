use super::{Catalog, Item, View, capture::Batch, panel::SIDEBAR};
use bevy::{
    camera::ScalingMode,
    input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll},
    light::{CascadeShadowConfigBuilder, NotShadowCaster},
    mesh::skinning::SkinnedMesh,
    prelude::*,
};

#[derive(Resource)]
pub(super) struct Orbit {
    yaw: f32,
    pitch: f32,
    zoom: f32,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            yaw: 0.49,
            pitch: 0.0,
            zoom: 1.0,
        }
    }
}

// Fit the rest pose once, not each animated frame or individual LOD.
fn dimensions(item: &Item) -> (Vec3, Vec3, f32) {
    let [min, max] = item.lods[0].bounds.map(Vec3::from_array);
    (min, max, 3.0 / (max - min).max_element())
}

pub(super) fn placement(item: &Item) -> Transform {
    let (min, max, scale) = dimensions(item);
    let center = (min + max) * 0.5;
    Transform::from_translation(-Vec3::new(center.x, min.y, center.z) * scale)
        .with_scale(Vec3::splat(scale))
}

#[derive(Component)]
pub(super) struct Contact;

pub(super) fn setup(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    batch: Option<ResMut<Batch>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    assets: Res<AssetServer>,
    mut gizmos: ResMut<GizmoConfigStore>,
) {
    let (config, _) = gizmos.config_mut::<DefaultGizmoConfigGroup>();
    config.depth_bias = -1.0;
    config.line.width = 2.5;
    let sky = Color::srgb_u8(198, 217, 232);
    commands.insert_resource(ClearColor(sky));
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection::default_3d()),
        DistanceFog {
            color: sky,
            falloff: FogFalloff::Linear {
                start: 13.5,
                end: 24.0,
            },
            ..default()
        },
    ));
    if let Some(mut batch) = batch {
        camera.insert(batch.target(&mut images));
    }
    commands.insert_resource(GlobalAmbientLight {
        color: Color::srgb_u8(199, 223, 255),
        brightness: 1100.0,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            shadow_maps_enabled: true,
            color: Color::srgb_u8(255, 240, 216),
            illuminance: 8000.0,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 28.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-4.0, 7.0, 5.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        DirectionalLight {
            color: Color::srgb_u8(191, 228, 255),
            illuminance: 3200.0,
            ..default()
        },
        Transform::from_xyz(4.0, 3.0, -4.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(180.0, 180.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb_u8(196, 211, 224),
            perceptual_roughness: 1.0,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.01, 0.0),
        NotShadowCaster,
    ));
    commands.spawn((
        Contact,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(1., 1.))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(assets.load("ui/contact.png")),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::from_xyz(0.0, -0.005, 0.0),
        NotShadowCaster,
    ));
}

pub(super) fn orbit(
    view: Res<View>,
    catalog: Res<Catalog>,
    mut orbit: ResMut<Orbit>,
    mut camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut contact: Single<&mut Transform, (With<Contact>, Without<Camera3d>)>,
    window: Option<Single<&Window>>,
    mut scale: ResMut<UiScale>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    wheel: Res<AccumulatedMouseScroll>,
) {
    let size = window.as_ref().map_or(Vec2::new(1280., 800.), |w| w.size());
    if size.min_element() <= 0.0 {
        return;
    }
    let ui = (size.y / 800.).min(size.x / 1120.);
    let sidebar = SIDEBAR * ui;
    let mut resized = false;
    if scale.0 != ui {
        scale.0 = ui;
        resized = true;
    }
    if view.camp {
        if !view.is_changed() {
            return;
        }
        let (camera, projection) = &mut *camera;
        let rotation = Quat::from_rotation_x(-0.59);
        **camera = Transform::from_translation(Vec3::Y * 1.1 + rotation * Vec3::Z * 14.0)
            .with_rotation(rotation);
        **projection = Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::AutoMin {
                min_width: 22.4,
                min_height: 14.0,
            },
            ..OrthographicProjection::default_3d()
        });
        contact.translation.y = -1.;
        return;
    }
    let item = &catalog.0[view.item];
    let base = if item.bones > 0 { 0.19 } else { 0.39 };
    if let Some(cursor) = window.and_then(|w| w.cursor_position())
        && cursor.x > sidebar
        && cursor.y < size.y - 100. * ui
    {
        if buttons.pressed(MouseButton::Left) && motion.delta != Vec2::ZERO {
            orbit.yaw -= motion.delta.x * 0.007;
            orbit.pitch = (orbit.pitch + motion.delta.y * 0.007).clamp(0.04 - base, 1.49 - base);
        }
        if wheel.delta.y != 0.0 {
            orbit.zoom = (orbit.zoom * (wheel.delta.y * 0.11).exp()).clamp(0.55, 3.0);
        }
    }
    let (camera, projection) = &mut *camera;
    let origin = Vec2::new(0.5 + sidebar / size.x * 0.5, 0.515);
    if !resized
        && !orbit.is_changed()
        && !view.is_changed()
        && matches!(&**projection, Projection::Orthographic(p) if p.viewport_origin == origin)
    {
        return;
    }
    let (min, max, factor) = dimensions(item);
    let span = (max - min) * factor;
    contact.translation.y = -0.005;
    contact.scale = Vec3::new(span.x * 1.8, 1.0, span.z * 1.8);
    let focus = Vec3::Y * span.y * 0.5;
    let rotation = Quat::from_euler(EulerRot::YXZ, orbit.yaw, -base - orbit.pitch, 0.);
    **camera =
        Transform::from_translation(focus + rotation * Vec3::Z * 11.0).with_rotation(rotation);
    let height = span.y * base.cos() + (span.x * 0.47 + span.z * 0.88) * base.sin();
    let width = span.x * 0.88 + span.z * 0.47;
    let fit = (height / 0.705).max(width * size.y / ((size.x - sidebar) * 0.75));
    **projection = Projection::Orthographic(OrthographicProjection {
        viewport_origin: origin,
        scaling_mode: ScalingMode::FixedVertical {
            viewport_height: fit / orbit.zoom,
        },
        ..OrthographicProjection::default_3d()
    });
}

pub(super) fn bones(
    view: Res<View>,
    skins: Query<&SkinnedMesh>,
    joints: Query<(&GlobalTransform, &ChildOf)>,
    mut gizmos: Gizmos,
) {
    if !view.skeleton || view.camp {
        return;
    }
    // Primitives of this exhibit share the same armature.
    let Some(skin) = skins.iter().next() else {
        return;
    };
    for &entity in &skin.joints {
        let Ok((joint, parent)) = joints.get(entity) else {
            continue;
        };
        let pos = joint.translation();
        gizmos
            .sphere(pos, 0.026, Color::srgb_u8(13, 65, 86))
            .resolution(8);
        if skin.joints.contains(&parent.parent())
            && let Ok((other, _)) = joints.get(parent.parent())
        {
            gizmos.line(pos, other.translation(), Color::srgb_u8(53, 255, 234));
        }
    }
}
