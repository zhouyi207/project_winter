use super::*;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

type Stamp = ExtendedMaterial<StandardMaterial, Impression>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
struct Impression {
    #[uniform(100)]
    kind: u32,
}

impl MaterialExtension for Impression {
    fn fragment_shader() -> ShaderRef {
        "shaders/footprint.wesl".into()
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Stamp>::default())
        .add_systems(Startup, lay)
        .add_systems(
            PostUpdate,
            tracks.after(actors::move_actors).in_set(Present),
        );
}

fn lay(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut stamps: ResMut<Assets<Stamp>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    let map = island::map();
    let mut rng = Scatter(map.seed ^ 0xc1ad_01ce);
    let trail = matte(&mut materials, Color::srgb_u8(157, 182, 204));
    for n in 0..47 {
        let z = 9. - n as f32 * 0.31;
        for x in [-1.13, 1.13] {
            commands.spawn((
                object(
                    &shapes.cube,
                    &trail,
                    on_snow(map.car + vec2(x, z), -0.006, vec3(0.53, 0.009, 0.101), 0.),
                ),
                NotShadowCaster,
            ));
        }
    }
    let mut stamp = |kind, color| {
        stamps.add(Stamp {
            base: StandardMaterial {
                base_color: color,
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.,
                ..default()
            },
            extension: Impression { kind },
        })
    };
    // One cullable mesh per trail, instead of an icosphere entity per foot.
    let old = stamp(0, Color::srgba_u8(130, 159, 184, 141));
    for (start, dest) in map.paths() {
        let delta = dest - start;
        let count = (delta.length() / 0.44) as usize;
        if count <= 3 {
            continue;
        }
        let dir = delta.normalize();
        let yaw = dir.x.atan2(dir.y);
        let mut points = Vec::with_capacity((count - 3) * 4);
        let mut normals = Vec::with_capacity((count - 3) * 4);
        let mut uv = Vec::with_capacity((count - 3) * 4);
        let mut indices = Vec::with_capacity((count - 3) * 6);
        for i in 1..count - 2 {
            let s = i as f32 / count as f32;
            let wobble = 0.45 * (s * TAU).sin() + if i % 2 == 0 { -0.108 } else { 0.108 };
            let p = start + delta * s + dir.perp() * wobble;
            let size = rng.range(0.87, 1.09);
            let pose = on_snow(p, -0.002, vec3(0.27 * size, 1., 0.42 * size), yaw);
            let base = points.len() as u32;
            for [u, v] in [[0., 0.], [0., 1.], [1., 1.], [1., 0.]] {
                points.push(pose.transform_point(vec3(u - 0.5, 0., v - 0.5)).to_array());
                uv.push([u, v]);
            }
            normals.extend([(pose.rotation * Vec3::Y).to_array(); 4]);
            indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        let mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(indices));
        commands.spawn((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(old.clone()),
            NotShadowCaster,
            Pickable::IGNORE,
        ));
    }
    let shades = [
        (1, Color::srgb_u8(80, 109, 138)),
        (2, Color::srgb_u8(152, 27, 39)),
    ]
    .map(|(kind, color)| {
        std::array::from_fn(|n| {
            stamp(
                kind,
                color.with_alpha(0.86 * (1. - n as f32 / SHADES as f32)),
            )
        })
    });
    let feet = std::array::from_fn(|_| {
        std::array::from_fn(|_| Print {
            id: commands
                .spawn((
                    Mesh3d(shapes.plane.clone()),
                    MeshMaterial3d(shades[0][0].clone()),
                    Pickable::IGNORE,
                    NotShadowCaster,
                    Visibility::Hidden,
                ))
                .id(),
            stamp: None,
        })
    });
    commands.insert_resource(Prints {
        feet,
        shades,
        step: [0; SEATS],
        snow: None,
    });
}

const STEPS: usize = 48;
const SHADES: usize = 8;

struct Print {
    id: Entity,
    stamp: Option<(u32, usize)>,
}

#[derive(Resource)]
struct Prints {
    feet: [[Print; STEPS]; SEATS],
    shades: [[Handle<Stamp>; SHADES]; 2],
    step: [usize; SEATS],
    snow: Option<u32>,
}

fn tracks(
    game: Res<Game>,
    frame: Res<Frame>,
    contacts: Res<Footfalls>,
    mut prints: ResMut<Prints>,
    mut poses: Query<(&mut Transform, &mut Visibility, &mut MeshMaterial3d<Stamp>)>,
) {
    let now = game.scout.snow;
    if game.phase != Phase::Playing {
        if prints.snow.take().is_some() {
            for print in prints.feet.iter_mut().flatten() {
                if print.stamp.take().is_some() {
                    poses
                        .get_mut(print.id)
                        .unwrap()
                        .1
                        .set_if_neq(Visibility::Hidden);
                }
            }
            prints.step.fill(0);
        }
        return;
    }

    if prints.snow != Some(now) {
        prints.snow = Some(now);
        let Prints { feet, shades, .. } = &mut *prints;
        for print in feet.iter_mut().flatten() {
            let Some((stamp, color)) = print.stamp else {
                continue;
            };
            let age = now.wrapping_sub(stamp) as f32 * TICK;
            let fade = (age * SHADES as f32 / 24.) as usize;
            let (_, mut visible, mut paint) = poses.get_mut(print.id).unwrap();
            if fade >= SHADES {
                print.stamp = None;
                visible.set_if_neq(Visibility::Hidden);
            } else if paint.0 != shades[color][fade] {
                paint.0 = shades[color][fade].clone();
            }
        }
    }
    for (i, step) in contacts.0.iter().enumerate() {
        let Some(step) = step else { continue };
        if !game.active(i) || frame.rooms[i] != Room::Outside || cabin::lift(step.pos) > 0. {
            continue;
        }
        let index = prints.step[i];
        let blood = game.arsenal.kits[i].conditions.bleeding > 0 && index.is_multiple_of(3);
        let color = usize::from(blood);
        let print = &mut prints.feet[i][index];
        print.stamp = Some((now, color));
        let (mut pose, mut visible, mut paint) = poses.get_mut(print.id).unwrap();
        let scale = if blood {
            vec3(0.29, 1., 0.34)
        } else {
            vec3(0.29, 1., 0.46)
        };
        let toe = if step.left { -0.09 } else { 0.09 };
        pose.set_if_neq(on_snow(step.pos, 0.002, scale, step.yaw + toe));
        visible.set_if_neq(Visibility::Inherited);
        if paint.0 != prints.shades[color][0] {
            paint.0 = prints.shades[color][0].clone();
        }
        prints.step[i] = (index + 1) % STEPS;
    }
}
