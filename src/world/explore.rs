use super::{shelters::Joinery, *};
use winter_sim::explore::{self, Fixture};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, furnish)
        .add_systems(PostUpdate, update.in_set(Present));
}

const INK: Vec3 = vec3(0.015, 0.033, 0.047);
const PLATE: Vec3 = vec3(0.128, 0.207, 0.249);
const RIM: Vec3 = vec3(0.45, 0.55, 0.58);
const OAK: Vec3 = vec3(0.39, 0.153, 0.048);
const GOLD: Vec3 = vec3(0.97, 0.46, 0.049);
const BONE: Vec3 = vec3(0.97, 0.92, 0.78);

// Enamel badges: parcel, weather mast, medical cross, pine, pick, shield,
// flask, abandoned tent. Mounted on the roof panel so they cut away with it.
pub(super) fn fascia(m: &mut Joinery, room: usize, trim: Vec3) {
    const SIGNS: [[u8; 7]; island::BUNKER] = [
        [127, 73, 73, 127, 65, 65, 127],
        [8, 42, 73, 8, 28, 42, 8],
        [28, 28, 127, 127, 127, 28, 28],
        [8, 28, 62, 28, 62, 127, 8],
        [28, 50, 9, 16, 32, 64, 0],
        [127, 73, 73, 73, 34, 20, 8],
        [28, 20, 20, 34, 127, 127, 127],
        [8, 20, 20, 42, 42, 73, 127],
    ];
    m.block(vec3(0., 2.85, 2.27), vec3(1.22, 1.19, 0.12), INK);
    m.block(vec3(0., 2.85, 2.34), vec3(1.12, 1.09, 0.045), trim);
    m.block(
        vec3(0., 3.49, 2.27),
        vec3(1.28, 0.1, 0.28),
        vec3(0.87, 0.95, 1.),
    );
    for (row, mask) in SIGNS[room].into_iter().enumerate() {
        for col in 0..7 {
            if mask & (1 << col) != 0 {
                m.block(
                    vec3(
                        (3. - col as f32) * 0.123,
                        2.85 + (3. - row as f32) * 0.123,
                        2.378,
                    ),
                    Vec3::new(0.122, 0.122, 0.033),
                    BONE,
                );
            }
        }
    }
    match room {
        explore::WEATHER => {
            m.block(vec3(0.86, 4.11, -0.31), vec3(0.085, 3.08, 0.085), PLATE);
            for (height, width) in [(5.05, 1.34), (5.26, 1.08), (5.47, 0.82)] {
                m.block(vec3(0.86, height, -0.31), vec3(width, 0.047, 0.051), RIM);
            }
            m.block(vec3(0.86, 5.7, -0.31), Vec3::splat(0.16), GOLD);
        }
        explore::MINE | 5 => {
            for s in [-1., 1.] {
                for k in 0..4 {
                    let x = s * (0.95 + k as f32 * 0.34);
                    m.brace(vec2(x, 2.25), vec2(x + 0.16, 2.47), 1.95, 0.13, 0.05, GOLD);
                }
            }
        }
        7 => {
            for k in 0..5 {
                let x = -1.9 + k as f32 * 0.31;
                m.block(
                    vec3(x, 2.22, 1.96),
                    vec3(0.19, 0.49 - 0.071 * k as f32, 0.035),
                    OAK,
                );
            }
        }
        _ => {}
    }
}

#[derive(Component)]
enum Mechanism {
    Gate,
    Handle(usize),
    Lid(usize),
    Seal(usize),
}

fn update(
    game: Res<Game>,
    frame: Res<Frame>,
    mut parts: Query<(&Mechanism, &mut Transform, &mut Visibility)>,
) {
    let state = &game.explore;
    for (part, mut pose, mut visibility) in &mut parts {
        let hide = match *part {
            Mechanism::Gate => state.open,
            Mechanism::Handle(side) => {
                let on = state.open || state.charged().is_some_and(|(s, _)| s == side);
                let rotation = Quat::from_rotation_x(if on { 2.37 } else { 0.66 });
                if rotation != pose.rotation {
                    pose.rotation = rotation;
                }
                false
            }
            Mechanism::Lid(id) | Mechanism::Seal(id) => {
                if frame.room != Room::Hut(id / explore::PER_ROOM) {
                    continue;
                }
                let left = state.remaining(id);
                if matches!(part, Mechanism::Seal(_)) {
                    left == Some(0)
                } else {
                    let mut target = Transform::IDENTITY;
                    if left.is_some() {
                        match explore::fixture(id) {
                            Fixture::Case => target.rotation = Quat::from_rotation_x(-1.12),
                            Fixture::Drawers => target.translation.z = 0.20,
                            Fixture::Cabinet | Fixture::Safe => {
                                target.rotation = Quat::from_rotation_y(-0.45)
                            }
                        }
                    }
                    pose.set_if_neq(target);
                    false
                }
            }
        };
        visibility.set_if_neq(if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

struct Model {
    body: Handle<Mesh>,
    lid: Handle<Mesh>,
    hinge: Vec3,
    height: f32,
}

fn model(kind: Fixture, meshes: &mut Assets<Mesh>) -> Model {
    let mut body = Joinery::default();
    let mut lid = Joinery::default();
    let (height, hinge) = match kind {
        Fixture::Drawers => {
            body.block(vec3(0., 0.44, 0.), vec3(0.94, 0.86, 0.45), OAK * 0.45);
            body.block(vec3(0., 0.905, 0.), vec3(0.99, 0.075, 0.54), OAK);
            for n in 0..3 {
                let y = 0.20 + n as f32 * 0.258;
                let part = if n == 2 { &mut lid } else { &mut body };
                part.block(
                    vec3(0., y, 0.235),
                    vec3(0.84, 0.223, 0.062),
                    OAK * (0.75 + n as f32 * 0.13),
                );
                for x in [-0.24, 0.24] {
                    part.block(vec3(x, y, 0.293), vec3(0.139, 0.049, 0.074), GOLD);
                }
            }
            lid.block(vec3(0., 0.625, 0.09), vec3(0.81, 0.034, 0.24), OAK * 0.41);
            for x in [-0.394, 0.394] {
                lid.block(vec3(x, 0.7, 0.09), vec3(0.028, 0.18, 0.24), OAK);
            }
            (0.95, Vec3::ZERO)
        }
        Fixture::Case => {
            body.block(vec3(0., 0.194, 0.), vec3(0.96, 0.385, 0.51), INK);
            for x in [-0.34, 0.34] {
                body.block(vec3(x, 0.187, 0.), vec3(0.105, 0.37, 0.54), OAK);
                body.block(vec3(x, 0.315, 0.278), vec3(0.092, 0.082, 0.045), GOLD);
                lid.block(vec3(x, 0.068, 0.26), vec3(0.105, 0.14, 0.544), OAK);
            }
            body.block(vec3(0., 0.21, 0.296), vec3(0.34, 0.05, 0.084), RIM);
            lid.block(vec3(0., 0.06, 0.26), vec3(0.964, 0.12, 0.526), PLATE);
            (0.53, vec3(0., 0.388, -0.26))
        }
        Fixture::Cabinet | Fixture::Safe => {
            let tall = kind == Fixture::Cabinet;
            let h = if tall { 1.61 } else { 1.02 };
            body.block(vec3(0., h * 0.5, 0.), vec3(0.96, h, 0.48), PLATE);
            body.block(vec3(0., h * 0.5, 0.24), vec3(0.84, h - 0.12, 0.024), INK);
            lid.block(
                vec3(0.40, h * 0.5, 0.),
                vec3(0.80, h - 0.155, 0.056),
                if tall { RIM } else { PLATE },
            );
            if tall {
                for i in 0..4 {
                    lid.block(
                        vec3(0.4, 1.18 + i as f32 * 0.067, 0.032),
                        vec3(0.47, 0.031, 0.019),
                        INK,
                    );
                }
                lid.block(vec3(0.68, 0.77, 0.068), vec3(0.059, 0.31, 0.071), PLATE);
                lid.block(vec3(0.32, 0.81, 0.041), vec3(0.35, 0.15, 0.032), BONE);
            } else {
                for i in 0..6 {
                    let d = Vec2::from_angle(i as f32 * TAU / 6.);
                    let b = vec2(0.32, 0.51);
                    lid.brace(b, b + d * 0.19, 0.088, 0.045, 0.06, RIM);
                }
                lid.block(vec3(0.32, 0.51, 0.125), Vec3::splat(0.114), GOLD);
                for y in [0.24, 0.76] {
                    lid.block(vec3(0.025, y, 0.044), vec3(0.106, 0.18, 0.085), INK);
                }
                lid.block(vec3(0.67, 0.51, 0.049), vec3(0.11, 0.22, 0.059), GOLD);
            }
            (h, vec3(-0.40, 0., 0.267))
        }
    };
    Model {
        body: meshes.add(body.mesh()),
        lid: meshes.add(lid.mesh()),
        hinge,
        height,
    }
}

fn furnish(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let paint = matte(&mut materials, Color::WHITE);
    let amber = luminous(&mut materials, Color::srgb(1., 0.73, 0.14));
    let models = [
        Fixture::Drawers,
        Fixture::Cabinet,
        Fixture::Case,
        Fixture::Safe,
    ]
    .map(|kind| model(kind, &mut meshes));
    let seal = meshes.add(Cuboid::new(0.22, 0.066, 0.09));
    let map = island::map();
    for room in 0..island::SHELTERS {
        let layers = RenderLayers::layer(Room::Hut(room).layer());
        for slot in 0..explore::PER_ROOM {
            let id = room * explore::PER_ROOM + slot;
            let shape = &models[explore::fixture(id) as usize];
            let angle = if slot == 2 { FRAC_PI_2 } else { 0. };
            let center = explore::furniture(map, room, slot).center();
            let base = placed(center, 0., Vec3::ONE, angle);
            commands
                .spawn((layers.clone(), object(&shape.body, &paint, base)))
                .with_child((
                    layers.clone(),
                    Mechanism::Seal(id),
                    NotShadowCaster,
                    object(&seal, &amber, Transform::from_xyz(0., shape.height, 0.17)),
                ))
                .with_children(|parts| {
                    parts
                        .spawn((
                            Transform::from_translation(shape.hinge),
                            Visibility::Inherited,
                        ))
                        .with_child((
                            layers.clone(),
                            Mechanism::Lid(id),
                            object(&shape.lid, &paint, Transform::IDENTITY),
                        ));
                });
        }
    }

    let door = map.bunker() + Vec2::Y * island::VAULT_HALF.y;
    let mut m = Joinery::default();
    for s in [-1., 1.] {
        let x = s * island::DOOR_HALF * 0.5;
        m.block(vec3(x, 1.3, 0.), vec3(island::DOOR_HALF, 2.6, 0.23), INK);
        for i in 0..6 {
            m.block(
                vec3(x, 0.255 + i as f32 * 0.41, 0.),
                vec3(1.25, 0.385, 0.274),
                PLATE,
            );
        }
        for y in [0.34, 1.99] {
            m.brace(
                vec2(s * 0.08, y),
                vec2(s * 1.24, y + 0.25),
                0.154,
                0.126,
                0.05,
                GOLD,
            );
        }
    }
    commands.spawn((
        Mechanism::Gate,
        object(
            &meshes.add(m.mesh()),
            &paint,
            Transform::from_translation(at(door, 0.)),
        ),
    ));
    let mut base = Joinery::default();
    base.block(Vec3::ZERO, vec3(0.66, 1.04, 0.20), PLATE);
    base.block(vec3(0., 0., 0.108), vec3(0.49, 0.89, 0.034), GOLD);
    base.block(vec3(0., 0., 0.132), vec3(0.15, 0.72, 0.044), INK);
    let base = meshes.add(base.mesh());
    let mut handle = Joinery::default();
    handle.block(vec3(0., 0.18, 0.), vec3(0.078, 0.41, 0.076), RIM);
    handle.block(
        vec3(0., 0.39, 0.),
        vec3(0.46, 0.115, 0.11),
        vec3(1., 0.07, 0.025),
    );
    let handle = meshes.add(handle.mesh());
    let light = luminous(&mut materials, Color::WHITE);
    for side in 0..2 {
        let pivot = at(explore::lever(side), 1.18);
        commands.spawn(object(
            &base,
            &paint,
            Transform::from_translation(pivot - 0.107 * Vec3::Z),
        ));
        commands.spawn((
            Mechanism::Handle(side),
            object(
                &handle,
                &light,
                Transform::from_translation(pivot + 0.11 * Vec3::Z),
            ),
        ));
    }
}
