use super::*;
use bevy::{
    camera::visibility::VisibilitySystems,
    render::render_resource::{AsBindGroup, ShaderType},
    shader::ShaderRef,
};
use winter_sim::{arsenal, evac, fronts, scout};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Veil>::default())
        .add_systems(Startup, prepare)
        .add_systems(PostUpdate, adapt.in_set(Present))
        .add_systems(
            PostUpdate,
            project_lights
                .after(TransformSystems::Propagate)
                .after(VisibilitySystems::VisibilityPropagate),
        );
}

// Includes the station lamps, shelter windows and mission beacons, even if
// all deployables end up on the same screen. Matches the WESL uniform.
const POOLS: usize = 112;
const _: () = assert!(
    MAX_FIRES
        + arsenal::DEVICES
        + SEATS
        + winter_sim::workshop::LIMIT
        + island::SHELTERS
        + Site::ALL.len()
        + 6
        <= POOLS
);

#[derive(Clone, Debug, PartialEq, ShaderType)]
struct Exposure {
    stage: Vec4,
    eye: Vec4,
    ground: Vec4,
    weather: Vec4,
    pools: [Vec4; POOLS],
}

impl Exposure {
    const EMPTY: Self = Self {
        stage: Vec4::ZERO,
        eye: Vec4::ZERO,
        ground: Vec4::ZERO,
        weather: Vec4::ZERO,
        pools: [Vec4::ZERO; POOLS],
    };
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Veil {
    #[uniform(0)]
    field: Exposure,
}

impl Material for Veil {
    fn fragment_shader() -> ShaderRef {
        "shaders/firelight.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn depth_bias(&self) -> f32 {
        24.
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component, Default, PartialEq)]
struct Night {
    darkness: f32,
    horizon: f32,
    viewer: usize,
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Veil>>,
) {
    commands.spawn((
        Night::default(),
        Mesh3d(meshes.add(Rectangle::from_size(STAGE))),
        MeshMaterial3d(materials.add(Veil {
            field: Exposure::EMPTY,
        })),
        NotShadowCaster,
        Pickable::IGNORE,
        Visibility::Hidden,
    ));
}

fn adapt(
    game: Res<Game>,
    desk: Res<Desk>,
    frame: Res<Frame>,
    camera: Single<&Transform, With<Lens>>,
    mask: Single<(&mut Transform, &mut Visibility, &mut Night), Without<Lens>>,
) {
    let (mut pose, mut visibility, mut night) = mask.into_inner();
    let viewer = evac::watch(&game, desk.me);
    let smoke = arsenal::smoke(&game, game.players[viewer].pos);
    let fog = fronts::fog(&game);
    let day = fronts::light(&game);
    if frame.lobby == Some(true)
        || frame.room != Room::Outside
        || game.aboard(viewer)
        || (day >= 1. && fog == 0. && !smoke && frame.storm <= weather::SNOW)
    {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    // Smoke and sea fog limit even a strong light. Neither can turn a
    // bright afternoon into a pitch-black night.
    let horizon = if smoke {
        4.6
    } else {
        7. + 25. * (1. - fog).powi(2)
    };
    night.set_if_neq(Night {
        darkness: (1. - day).powi(3),
        horizon,
        viewer,
    });
    visibility.set_if_neq(Visibility::Inherited);
    pose.set_if_neq(
        Transform::from_translation(camera.transform_point(vec3(0., 0., -0.4)))
            .with_rotation(camera.rotation),
    );
}

// Read the actual wick, lamp and flare transforms after skeletal animation
// and propagation. Project onto the snow, so light stays where its owner is
// as the camera turns, follows a different player or lags behind a sprint.
fn project_lights(
    camera: Single<&Transform, With<Lens>>,
    mask: Single<(&Night, &Visibility, &MeshMaterial3d<Veil>)>,
    frame: Res<Frame>,
    lights: Query<(
        &GlobalTransform,
        &PointLight,
        &InheritedVisibility,
        Option<&RenderLayers>,
    )>,
    mut materials: ResMut<Assets<Veil>>,
) {
    let (night, visible, material) = *mask;
    if *visible == Visibility::Hidden {
        return;
    }
    let pitch = camera.forward().y.abs();
    let inverse = camera.rotation.inverse();
    let ground = STAGE / vec2(1., pitch);
    let project = |p: Vec3| {
        let local = inverse * (p - camera.translation);
        vec2(local.x, local.y / pitch)
    };
    let mut field = Exposure::EMPTY;
    let p = frame.pos[night.viewer];
    let eye = project(at(p, cabin::lift(p) + 0.63));
    field.stage = vec4(ground.x, -ground.y, night.darkness, night.horizon);
    let right = camera.right();
    field.ground = vec4(frame.focus.x, frame.focus.y, right.x, right.z);
    field.weather = vec4(
        frame.seconds,
        frame.breeze,
        (frame.storm - weather::SNOW).max(0.) / (1. - weather::SNOW),
        if night.horizon < 5. { 1. } else { 0. },
    );
    let mut count = 0;
    if night.darkness > 0. {
        for (pose, light, shown, layers) in &lights {
            if !shown.get()
                || light.intensity <= 0.
                || layers.is_some_and(|layers| !layers.intersects(&RenderLayers::default()))
            {
                continue;
            }
            let tip = pose.translation();
            let radius = light.range * (1. - 0.18 * frame.storm);
            if tip.xz().distance_squared(frame.focus) > (21. + radius).powi(2) {
                continue;
            }
            let center = project(at(tip.xz(), cabin::lift(tip.xz()) + 0.56));
            if (center.abs() - ground * 0.5)
                .max(Vec2::ZERO)
                .length_squared()
                > radius * radius
            {
                continue;
            }
            let strength = (light.intensity / 110_000.).sqrt().min(1.);
            field.pools[count] = vec4(center.x, center.y, 1. / radius, strength);
            count += 1;
        }
    }
    field.eye = vec4(eye.x, eye.y, scout::DARK_SIGHT, count as f32);
    if materials.get(&material.0).unwrap().field != field {
        materials.get_mut(&material.0).unwrap().field = field;
    }
}
