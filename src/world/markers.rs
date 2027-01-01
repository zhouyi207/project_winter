use super::*;
use winter_sim::combat::IMPACT;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, markers)
        .add_systems(PostUpdate, mark.in_set(Present));
}

#[derive(Resource)]
struct Palette {
    ink: Paint,
    amber: Paint,
    red: Paint,
    green: Paint,
}

#[derive(Component, Clone, Copy)]
enum Mark {
    Shadow(usize),
    Chip(usize, Vec3),
    Fallen(usize, f32),
    Cell(usize, u8),
    Lamp(usize),
    Fault(usize, f32),
}

fn markers(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let palette = Palette {
        ink: luminous(&mut materials, Color::srgb_u8(30, 61, 77)),
        amber: luminous(&mut materials, Color::srgb_u8(255, 168, 40)),
        red: luminous(&mut materials, Color::srgb_u8(253, 48, 50)),
        green: luminous(&mut materials, Color::srgb_u8(24, 242, 181)),
    };
    let cube = &shapes.cube;
    let layers = shared_layers();
    let mut put = |kind: Mark, mesh: &Handle<Mesh>, paint: &Paint| {
        commands.spawn((
            kind,
            layers.clone(),
            object(mesh, paint, Transform::IDENTITY),
            NotShadowCaster,
            Visibility::Hidden,
        ));
    };
    for i in 0..SEATS {
        put(Mark::Shadow(i), &shapes.plane, &shapes.shadow);
        for velocity in [
            vec3(-1.82, 1.17, -0.46),
            vec3(1.45, 1.72, -0.68),
            vec3(-1.24, 2.05, -0.2),
            vec3(1.93, 0.56, -0.3),
        ] {
            put(Mark::Chip(i, velocity), cube, &palette.amber);
        }
        for dir in [-1., 1.] {
            put(Mark::Fallen(i, dir), cube, &palette.ink);
        }
    }
    for i in 0..island::map().towers.len() {
        put(Mark::Lamp(i), &shapes.sphere, &palette.amber);
        for n in 0..CAPACITY {
            put(Mark::Cell(i, n), cube, &palette.ink);
        }
        for dir in [-1., 1.] {
            put(Mark::Fault(i, dir), cube, &palette.red);
        }
    }
    commands.insert_resource(palette);
}

fn mark(
    frame: Res<Frame>,
    game: Res<Game>,
    colors: Res<Palette>,
    mut icons: Query<(
        &Mark,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
) {
    let map = island::map();
    let t = frame.seconds;
    for (&kind, mut transform, mut material, mut visibility) in &mut icons {
        let mut tint = None;
        let pose = match kind {
            Mark::Shadow(i)
                if game.phase == Phase::Lobby && i != 0
                    || game.aboard(i)
                    || game.players[i].stance == Stance::Sleeping =>
            {
                None
            }
            Mark::Shadow(i) => Some(on_snow(frame.pos[i], 0.01, vec3(1.69, 1., 1.35), 0.)),
            _ if game.phase == Phase::Lobby => None,
            Mark::Chip(i, velocity) => game.players[i].hit.and_then(|hit| {
                let p = &game.players[i];
                tint = Some(match hit {
                    Target::Player(_) => &colors.red,
                    Target::Animal(_) => &colors.amber,
                    Target::Tree(_) | Target::Rock(_) => return None,
                });
                let age = f32::from(p.swing.saturating_sub(IMPACT)) * TICK;
                let turn = Quat::from_rotation_y(p.yaw);
                let offset =
                    vec3(-0.075, 0.99, 0.72) + velocity * age - Vec3::Y * (4.9 * age * age);
                Some(
                    Transform::from_translation(at(frame.pos[i], 0.) + turn * offset)
                        .with_rotation(turn * Quat::from_rotation_z(age * 12. * velocity.x))
                        .with_scale(vec3(0.128, 0.047, 0.065) * (1. - age / 0.46)),
                )
            }),
            Mark::Fallen(i, s) if game.players[i].hp <= 0. => Some(placed(
                frame.pos[i],
                0.91,
                vec3(0.105, 0.049, 0.81),
                s * 0.785,
            )),
            Mark::Lamp(i) => {
                let (paint, size) = if game.lock[i] > 0. {
                    (&colors.red, 0.23 + 0.09 * (t * 11.).sin())
                } else if game.powered(i) {
                    (&colors.green, 0.17)
                } else {
                    (&colors.amber, 0.17)
                };
                tint = Some(paint);
                Some(placed(
                    map.towers[i] + vec2(-0.905, -0.647),
                    5.91,
                    Vec3::splat(size),
                    0.,
                ))
            }
            Mark::Cell(i, n) if game.lock[i] <= 0. => {
                tint = Some(if game.power[i] > n {
                    &colors.green
                } else {
                    &colors.ink
                });
                Some(placed(
                    map.towers[i] + vec2((n as f32 - 0.5) * 0.9, 1.67),
                    0.044,
                    vec3(0.76, 0.06, 0.29),
                    0.,
                ))
            }
            Mark::Fault(i, s) if game.lock[i] > 0. => Some(placed(
                map.towers[i] + vec2(0., 1.77),
                0.068,
                vec3(0.17, 0.086, 1.19),
                s * 0.785,
            )),
            _ => None,
        };
        if let Some(mut pose) = pose.filter(|pose| Room::at(pose.translation.xz()) == frame.room) {
            let p = pose.translation.xz();
            let lift = cabin::lift(p);
            if lift > 0. {
                pose.translation.y += lift;
                if matches!(kind, Mark::Shadow(_)) && cabin::on_steps(p) {
                    let incline =
                        (cabin::lift(p - Vec2::Y * 0.55) - cabin::lift(p + Vec2::Y * 0.55)) / 1.1;
                    pose.rotation = Quat::from_rotation_x(incline.atan());
                    pose.translation.y += 0.06;
                }
            }
            transform.set_if_neq(pose);
            visibility.set_if_neq(Visibility::Inherited);
            if let Some(paint) = tint
                && material.0 != *paint
            {
                material.0 = paint.clone();
            }
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
