use super::*;
use bevy::{app::AnimationSystems, render::render_resource::AsBindGroup, shader::ShaderRef};
use winter_sim::{fronts, scout};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Embers>::default())
        .add_systems(Startup, prepare)
        .add_systems(Update, campfires.after(crate::session::update))
        .add_systems(
            PostUpdate,
            (light_torches, steady_wicks, flicker)
                .chain()
                .after(actors::move_actors)
                .after(AnimationSystems)
                .in_set(Present),
        );
}

// Only the equipped GLB root gets this marker, never a dropped torch.
#[derive(Component)]
pub(super) struct LitTorch(pub usize);

#[derive(Component)]
struct Wick(usize);

#[derive(Asset, TypePath, AsBindGroup, Clone)]
struct Embers {
    #[uniform(0)]
    wind: Vec4,
}

impl Material for Embers {
    fn fragment_shader() -> ShaderRef {
        "shaders/embers.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }
}

// Inverse of the parent's terrain tilt. The socket and log bed already
// cancel theirs, but signal flares sit directly on the deployed device.
#[derive(Component)]
struct Plume(Quat);

#[derive(Component)]
struct Glow {
    phase: f32,
    carrier: Option<usize>,
}

impl Glow {
    fn light(&self) -> PointLight {
        let held = self.carrier.is_some();
        PointLight {
            color: Color::srgb_u8(255, 168, 75),
            intensity: if held { 11_000. } else { 24_000. },
            range: if held {
                scout::TORCH_RADIUS
            } else {
                scout::FIRE_RADIUS
            } + 1.3,
            radius: if held { 0.16 } else { 0.34 },
            ..default()
        }
    }
}

#[derive(Resource)]
pub(super) struct Kindling {
    logs: WorldAssetRoot,
    plume: Handle<Mesh>,
    flame: Handle<Embers>,
    flare: Handle<Embers>,
}

fn prepare(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Embers>>,
) {
    let kit = Kindling {
        logs: WorldAssetRoot(
            server.load(GltfAssetLabel::Scene(0).from_asset("fieldkit/campfire.glb")),
        ),
        // Put the foot at the local origin so turning the camera cannot detach
        // the flame from a swaying hand, even in the close perspective view.
        plume: meshes.add(Mesh::from(Rectangle::new(2.5, 2.5)).translated_by(Vec3::Y * 0.7)),
        flame: materials.add(Embers { wind: Vec4::ZERO }),
        flare: materials.add(Embers { wind: Vec4::W }),
    };
    commands.spawn((
        kit.flame(),
        Transform::from_translation(at(FIRE, 0.23)).with_scale(Vec3::splat(1.22)),
    ));
    let hearth = Glow {
        phase: 0.,
        carrier: None,
    };
    commands.spawn((
        hearth.light(),
        hearth,
        Transform::from_translation(at(FIRE, 1.15)),
    ));
    // Lighting must outlive the hand prop: searching, eating or helping a
    // teammate borrows both hands, but does not extinguish an equipped torch.
    for i in 0..SEATS {
        let glow = Glow {
            phase: i as f32 * 2.4,
            carrier: Some(i),
        };
        commands.spawn((
            glow.light(),
            glow,
            shared_layers(),
            Transform::default(),
            Visibility::Hidden,
        ));
    }
    commands.insert_resource(kit);
}

impl Kindling {
    fn flame(&self) -> impl Bundle + use<> {
        (
            Plume(Quat::IDENTITY),
            Mesh3d(self.plume.clone()),
            MeshMaterial3d(self.flame.clone()),
            NotShadowCaster,
            Pickable::IGNORE,
        )
    }

    pub(super) fn signal(&self, pos: Vec2) -> impl Bundle + use<> {
        (
            Plume(terrain::tilt(pos).inverse()),
            Mesh3d(self.plume.clone()),
            MeshMaterial3d(self.flare.clone()),
            Transform::from_xyz(0., 0.32, 0.).with_scale(Vec3::splat(1.15)),
            NotShadowCaster,
            Pickable::IGNORE,
        )
    }

    fn ignite(
        &self,
        commands: &mut Commands,
        parent: Entity,
        base: Transform,
        phase: f32,
        carrier: Option<usize>,
    ) {
        let mut fire = commands.spawn((ChildOf(parent), base, Visibility::Inherited));
        if let Some(i) = carrier {
            fire.insert(Wick(i));
            fire.with_child((
                self.flame(),
                shared_layers(),
                Transform::from_scale(Vec3::splat(0.78)),
            ));
        } else {
            let glow = Glow { phase, carrier };
            fire.with_child((glow.light(), glow, Transform::from_xyz(0., 0.64, 0.)));
            fire.with_child((self.flame(), Transform::from_scale(Vec3::splat(0.71))));
        }
    }
}

fn campfires(
    mut commands: Commands,
    game: Res<Game>,
    kit: Res<Kindling>,
    shapes: Res<Shapes>,
    mut shown: Local<Vec<(Vec2, Entity)>>,
) {
    let fires = if game.phase == Phase::Lobby {
        &[]
    } else {
        game.fires.as_slice()
    };
    // Fires are appended. Keep the common prefix even across skipped snapshots.
    let keep = shown
        .iter()
        .zip(fires)
        .take_while(|((p, _), q)| p == *q)
        .count();
    if keep < shown.len() {
        for (_, entity) in shown.drain(keep..) {
            commands.entity(entity).despawn();
        }
    }
    for &p in &fires[keep..] {
        let phase = p.x * 1.7 + p.y * 0.9;
        let pose = on_snow(p, 0., Vec3::splat(1.5), phase);
        let root = commands
            .spawn((kit.logs.clone(), pose))
            .with_child(
                shapes.contact(Transform::from_xyz(0., 0.005, 0.).with_scale(vec3(1.24, 1., 1.14))),
            )
            .id();
        // Sink the flame bases into the log bed, but let the fire rise vertically.
        let base = Transform::from_xyz(0., 0.135, 0.).with_rotation(pose.rotation.inverse());
        kit.ignite(&mut commands, root, base, phase, None);
        shown.push((p, root));
    }
}

fn light_torches(
    mut commands: Commands,
    torches: Query<(Entity, &LitTorch), Added<LitTorch>>,
    kit: Res<Kindling>,
    frame: Res<Frame>,
) {
    for (torch, &LitTorch(i)) in &torches {
        let base = Transform::from_xyz(0., 0.76, 0.).with_scale(Vec3::splat(0.67));
        kit.ignite(&mut commands, torch, base, frame.seconds, Some(i));
    }
}

fn steady_wicks(
    game: Res<Game>,
    frame: Res<Frame>,
    wicks: Query<(Entity, &ChildOf, &Wick)>,
    props: Query<&Visibility, (With<LitTorch>, Without<Glow>)>,
    mut poses: ParamSet<(
        TransformHelper,
        Query<&mut Transform, With<Wick>>,
        Query<(&Glow, &mut Transform, &mut Visibility)>,
    )>,
) {
    let mut tips = [None; SEATS];
    for (entity, torch, wick) in &wicks {
        if matches!(props.get(torch.parent()), Ok(Visibility::Hidden)) {
            continue;
        }
        let pose = poses.p0().compute_global_transform(torch.parent()).unwrap();
        let mut wicks = poses.p1();
        let mut base = wicks.get_mut(entity).unwrap();
        let upright = pose.rotation().inverse();
        if base.rotation != upright {
            base.rotation = upright;
        }
        tips[wick.0] = Some(pose.transform_point(base.translation) + Vec3::Y * 0.24);
    }
    for (glow, mut pose, mut visible) in &mut poses.p2() {
        let Some(i) = glow.carrier else { continue };
        if frame.room != frame.rooms[i] || !scout::torch_lit(&game, i) {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        }
        let tip = tips[i].unwrap_or_else(|| {
            let p = frame.pos[i];
            at(p, cabin::lift(p) + 1.28)
        });
        pose.set_if_neq(Transform::from_translation(tip));
        visible.set_if_neq(Visibility::Inherited);
    }
}

fn flicker(
    frame: Res<Frame>,
    game: Res<Game>,
    camera: Single<&Transform, With<camera::Lens>>,
    kit: Res<Kindling>,
    mut materials: ResMut<Assets<Embers>>,
    mut flames: Query<(&Plume, &mut Transform), Without<camera::Lens>>,
    mut lights: Query<(&Glow, &mut PointLight, &Visibility)>,
) {
    let t = frame.seconds;
    let outside = frame.room == Room::Outside;
    let drift = if outside {
        camera.right().x * (0.10 + frame.storm * 0.33)
    } else {
        0.
    };
    for (plume, mut pose) in &mut flames {
        let facing = plume.0 * camera.rotation;
        if pose.rotation != facing {
            pose.rotation = facing;
        }
    }
    let dark = (1. - fronts::light(&game)) * if outside { 1. } else { 0.36 };
    for (material, flare) in [(&kit.flame, 0.), (&kit.flare, 1.)] {
        materials.get_mut(material).unwrap().wind = vec4(t, drift, dark, flare);
    }
    for (glow, mut light, visible) in &mut lights {
        if *visible == Visibility::Hidden {
            continue;
        }
        let pulse = 0.054 * (7.3 * t + glow.phase).sin() + 0.032 * (13.1 * t - glow.phase).sin();
        let (lumens, reach) = if glow.carrier.is_some() {
            (11_000. + 162_000. * dark, scout::TORCH_RADIUS)
        } else {
            (24_000. + 194_000. * dark, scout::FIRE_RADIUS)
        };
        light.intensity = lumens * (1. + pulse);
        light.range = (reach + 1.3) * (1. + 0.26 * pulse);
    }
}
