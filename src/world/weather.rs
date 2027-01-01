use super::*;
use bevy::{camera::primitives::Aabb, render::render_resource::AsBindGroup, shader::ShaderRef};
use winter_sim::fronts::{self, Event};

// The camera blends the cloud cover continuously from clear to whiteout.
pub(super) const SNOW: f32 = 0.22;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Flurries>::default())
        .add_systems(Startup, atmosphere)
        .add_systems(PostUpdate, wind.after(actors::move_actors).in_set(Present));
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Flurries {
    #[uniform(0)]
    flow: Vec4,
    #[uniform(0)]
    sky: Vec4,
    #[uniform(0)]
    footfalls: Vec4,
}

impl Material for Flurries {
    fn vertex_shader() -> ShaderRef {
        "shaders/flurries.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Resource)]
struct Snowfall(Handle<Flurries>);

// Three cells across and two high guarantee at least 24 m of horizontal
// and 9 m of vertical coverage on either side of the shader's fade centre.
const TILE: Vec3 = vec3(24., 18., 24.);
#[derive(Component)]
enum Air {
    Snow { layer: usize, offset: Vec3 },
    Vapor,
    Powder(usize),
}

// Corners share a world anchor. The shader opens each quad in the view
// plane, so even the long streaks survive a quarter turn of the camera.
fn particles(rng: &mut Scatter, count: usize, layer: usize) -> Mesh {
    let mut anchors = Vec::with_capacity(count * 4);
    let mut corners = Vec::<[f32; 2]>::with_capacity(count * 4);
    let mut seeds = Vec::with_capacity(count * 4);
    let mut indices = Vec::with_capacity(count * 6);
    for particle in 0..count {
        let (anchor, phase) = if layer >= 3 {
            (Vec3::ZERO, particle as f32 / count as f32)
        } else {
            let cell = vec3(
                rng.range(-0.5, 0.5),
                rng.range(-0.5, 0.5),
                rng.range(-0.5, 0.5),
            );
            (cell * TILE, rng.range(0., 1.))
        };
        let seed = [
            phase,
            rng.range(0., 1.),
            rng.range(0., 1.),
            layer as f32 / 7.,
        ];
        let i = anchors.len() as u32;
        anchors.extend([anchor.to_array(); 4]);
        seeds.extend([seed; 4]);
        corners.extend([[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]);
        indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, anchors)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corners)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, seeds)
    .with_inserted_indices(Indices::U32(indices))
}

fn atmosphere(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Flurries>>,
) {
    let frost = materials.add(Flurries {
        flow: Vec4::ZERO,
        sky: Vec4::ZERO,
        footfalls: Vec4::ONE,
    });
    let mut rng = Scatter(791);
    // Bounds include the vertex shader's billow, tails and rising plume.
    let extent = TILE * 0.5 + Vec3::ONE;
    for (layer, count) in [148, 106, 804].into_iter().enumerate() {
        let mesh = meshes.add(particles(&mut rng, count, layer));
        for x in -1..=1 {
            for z in -1..=1 {
                for y in [-0.5, 0.5] {
                    let offset = vec3(x as f32, y, z as f32) * TILE;
                    commands.spawn((
                        Air::Snow { layer, offset },
                        Mesh3d(mesh.clone()),
                        MeshMaterial3d(frost.clone()),
                        Aabb::from_min_max(-extent, extent),
                        NotShadowCaster,
                        Pickable::IGNORE,
                    ));
                }
            }
        }
    }
    commands.spawn((
        Air::Vapor,
        Mesh3d(meshes.add(particles(&mut rng, 12, 3))),
        MeshMaterial3d(frost.clone()),
        Transform::from_translation(at(cabin::STOVE, 5.84 * cabin::SCALE.y)),
        Aabb::from_min_max(Vec3::NEG_ONE, vec3(7.5, 3.5, 1.5)),
        NotShadowCaster,
        Pickable::IGNORE,
    ));
    // A contact reuses its actor's nine quads; no particle entities or
    // per-step meshes. The four ages share the existing weather binding.
    const { assert!(SEATS == 4) }
    for i in 0..SEATS {
        commands.spawn((
            Air::Powder(i),
            Mesh3d(meshes.add(particles(&mut rng, 9, 4 + i))),
            MeshMaterial3d(frost.clone()),
            Aabb::from_min_max(vec3(-0.8, -0.2, -1.3), vec3(0.8, 0.8, 0.4)),
            Visibility::Hidden,
            NotShadowCaster,
            Pickable::IGNORE,
        ));
    }
    commands.insert_resource(Snowfall(frost));
}

fn wind(
    frame: Res<Frame>,
    game: Res<Game>,
    contacts: Res<Footfalls>,
    desk: Res<Desk>,
    time: Res<Time>,
    snow: Res<Snowfall>,
    mut materials: ResMut<Assets<Flurries>>,
    mut air: Query<(&Air, &mut Transform, &mut Visibility)>,
) {
    if frame.room != Room::Outside {
        if materials.get(&snow.0).unwrap().footfalls != Vec4::ONE {
            materials.get_mut(&snow.0).unwrap().footfalls = Vec4::ONE;
        }
        for (_, _, mut visibility) in &mut air {
            visibility.set_if_neq(Visibility::Hidden);
        }
        return;
    }
    let t = frame.seconds;
    let center = at(frame.focus, 0.) + frame.sight * 0.32;
    let lobby = frame.lobby == Some(true);
    let day = if lobby { 1. } else { fronts::light(&game) };
    let cold = fronts::current(&game) == Some(Event::Cold);
    let flakes = if lobby || cold {
        1.
    } else {
        (frame.storm / SNOW).min(1.)
    };
    let gust = ((frame.storm - SNOW) / (1. - SNOW)).max(if cold { 0.31 } else { 0. });
    let mut frost = materials.get_mut(&snow.0).unwrap();
    frost.flow = vec4(t, frame.storm, flakes, gust);
    frost.sky = center.extend(day);
    if !desk.frozen() {
        frost.footfalls = (frost.footfalls + Vec4::splat(time.delta_secs() / 0.31)).min(Vec4::ONE);
    }

    // Wrap whole lattice cells, not individual flakes. Adjacent instances
    // exchange places outside the fade volume with no change of scatter.
    let mut layers = [None; 3];
    for (layer, (speed, density)) in [(0.76, flakes), (1.43, flakes), (1.68, gust)]
        .into_iter()
        .enumerate()
    {
        if density < 0.01 {
            continue;
        }
        let phase = vec3(
            frame.breeze * speed,
            -t * 1.5 * speed,
            0.48 * t * speed + (t * speed).cos(),
        );
        let drift = (phase - center).rem_euclid(TILE) - TILE * 0.5;
        layers[layer] = Some(center + drift);
    }
    for (kind, mut transform, mut visibility) in &mut air {
        let show = match *kind {
            Air::Snow { layer, offset } => {
                if let Some(origin) = layers[layer] {
                    transform.translation = origin + offset;
                    true
                } else {
                    false
                }
            }
            Air::Vapor => !frame.stairs,
            Air::Powder(i) => {
                if game.phase != Phase::Playing
                    || frame.rooms[i] != Room::Outside
                    || !game.active(i)
                {
                    frost.footfalls[i] = 1.;
                } else if let Some(step) = contacts.0[i]
                    && step.running
                    && cabin::lift(step.pos) == 0.
                    && game.visible_to(winter_sim::evac::watch(&game, desk.me), i)
                {
                    frost.footfalls[i] = 0.;
                    *transform = on_snow(step.pos, 0.04, Vec3::ONE, step.yaw);
                }
                frost.footfalls[i] < 1.
            }
        };
        visibility.set_if_neq(if show {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
