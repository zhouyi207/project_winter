use super::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, build)
        .add_systems(PostUpdate, cutaway.in_set(Present));
}

#[derive(Component)]
struct Panel {
    center: Vec2,
    outward: Vec2, // Zero for the roof.
    bounds: Aabb3d,
}

fn cutaway(frame: Res<Frame>, desk: Res<Desk>, mut panels: Query<(&Panel, &mut Visibility)>) {
    let player = frame.pos[desk.me];
    let inside = island::hut_at(player);
    let ray = RayCast3d::new(
        at(player, cabin::lift(player) + 0.4),
        Dir3::new(frame.sight).unwrap(),
        frame.sight.length(),
    );
    let toward_eye = frame.sight.xz().normalize_or_zero();
    for (part, mut visibility) in &mut panels {
        let p = player - part.center;
        let half = if part.center == island::map().bunker() {
            island::VAULT_HALF
        } else {
            island::room_half(0)
        };
        let entering = inside == Some(part.center)
            || (p.x.abs() < half.x && (-0.33..1.42).contains(&(p.y - half.y)));
        let near_side = part.outward == Vec2::ZERO || part.outward.dot(toward_eye) > 0.1;
        // A low eye can look through both walls from outside. Test them separately,
        // leaving the opposite wall and its heater up when the player is indoors.
        let hide = frame.lobby == Some(false)
            && ((entering && near_side) || ray.aabb_intersection_at(&part.bounds).is_some());
        visibility.set_if_neq(if hide {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}

// Linear vertex paints. Each independently removable section is a single mesh,
// with any hot glass in a second, unlit mesh inheriting the section's visibility.
const BEAM: Vec3 = vec3(0.105, 0.038, 0.023);
const CEDAR: Vec3 = vec3(0.45, 0.152, 0.061);
const STONE: Vec3 = vec3(0.19, 0.235, 0.29);
const IRON: Vec3 = vec3(0.015, 0.036, 0.056);
const STEEL: Vec3 = vec3(0.135, 0.21, 0.26);
const COPPER: Vec3 = vec3(0.83, 0.26, 0.055);
const IVORY: Vec3 = vec3(0.88, 0.82, 0.65);
const SNOW: Vec3 = vec3(0.82, 0.905, 0.97);

#[derive(Default)]
pub(super) struct Joinery {
    positions: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Joinery {
    fn quad(&mut self, points: [Vec3; 4], tint: Vec3) {
        let i = self.positions.len() as u32;
        self.positions.extend(points.map(|p| p.to_array()));
        self.colors.extend([tint.extend(1.).to_array(); 4]);
        self.indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
    }

    // Counterclockwise cross-section in the wall plane, extruded in Z.
    fn solid(&mut self, profile: [Vec2; 4], z: f32, depth: f32, tint: Vec3) {
        let a = profile.map(|p| p.extend(z - depth * 0.5));
        let b = profile.map(|p| p.extend(z + depth * 0.5));
        self.quad([a[3], a[2], a[1], a[0]], tint);
        self.quad(b, tint);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad([a[i], a[j], b[j], b[i]], tint);
        }
    }

    pub(super) fn block(&mut self, center: Vec3, size: Vec3, tint: Vec3) {
        let lo = center - size * 0.5;
        let hi = center + size * 0.5;
        self.solid(
            [lo.xy(), vec2(hi.x, lo.y), hi.xy(), vec2(lo.x, hi.y)],
            center.z,
            size.z,
            tint,
        );
    }

    pub(super) fn brace(&mut self, a: Vec2, b: Vec2, z: f32, width: f32, depth: f32, tint: Vec3) {
        let n = (b - a).normalize().perp() * width * 0.5;
        self.solid([a - n, b - n, b + n, a + n], z, depth, tint);
    }

    pub(super) fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
        .with_computed_area_weighted_normals()
    }
}

// Eaves, changes of pitch and ridge, ordered left to right. The fourth hut
// uses a broken pitch to make a notably deeper attic over the same clear floor.
const PROFILES: [&[Vec2]; 4] = [
    &[vec2(-2.78, 2.43), vec2(0., 3.77), vec2(2.78, 2.43)],
    &[vec2(-2.78, 2.43), vec2(-1.27, 3.65), vec2(2.78, 2.43)],
    &[vec2(-2.78, 2.43), vec2(2.78, 3.37)],
    &[
        vec2(-2.78, 2.43),
        vec2(-1.99, 3.29),
        vec2(0., 3.73),
        vec2(1.99, 3.29),
        vec2(2.78, 2.43),
    ],
];

fn roof(m: &mut Joinery, profile: &[Vec2], trim: Vec3, rng: &mut Scatter, room: usize) {
    let mut chimney = 0.;
    for pair in profile.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let slope = |x: f32| a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x);
        if a.x <= 0. && b.x >= 0. {
            chimney = slope(0.);
        }
        // Fill the attic to the walls, not to the ends of the overhanging deck.
        let l = a.x.max(-2.5);
        let r = b.x.min(2.5);
        m.solid(
            [
                vec2(l, 2.31),
                vec2(r, 2.31),
                vec2(r, slope(r)),
                vec2(l, slope(l)),
            ],
            0.,
            3.6,
            BEAM,
        );
        let boards = ((r - l) / 0.25).ceil() as usize;
        let pitch = (r - l) / boards as f32;
        for i in 0..boards {
            let x = l + i as f32 * pitch;
            let end = x + pitch - 0.012;
            m.solid(
                [
                    vec2(x, 2.33),
                    vec2(end, 2.33),
                    vec2(end, slope(end)),
                    vec2(x, slope(x)),
                ],
                0.,
                3.64,
                CEDAR * rng.range(0.68, 1.),
            );
        }
        let rise = Vec2::Y * 0.145;
        m.solid([a, b, b + rise, a + rise], 0., 4.36, IRON);
        for side in [-1., 1.] {
            m.brace(a, b, side * 2.18, 0.214, 0.12, trim);
            m.brace(a, b, side * 2.243, 0.046, 0.018, IVORY);
        }
    }
    for side in [-1., 1.] {
        m.block(vec3(0., 2.313, side * 1.77), vec3(5.27, 0.198, 0.256), BEAM);
        m.block(vec3(0., 2.32, side * 1.91), vec3(5.2, 0.106, 0.045), trim);
        m.brace(
            vec2(0., chimney),
            vec2(side * 1.24, 2.37),
            1.856,
            0.119,
            0.1,
            BEAM,
        );
    }
    super::explore::fascia(m, room, trim);
    blanket(m, profile, rng);
    // Continue the wall flue through the snow with a high-visibility storm cap.
    for (y, w, h, paint) in [
        (0.5, 0.32, 1.14, IRON),
        (0.33, 0.49, 0.24, STEEL),
        (0.73, 0.34, 0.292, COPPER),
        (0.81, 0.35, 0.07, IVORY),
        (1.055, 0.54, 0.093, IRON),
        (1.143, 0.51, 0.11, SNOW),
    ] {
        m.block(vec3(0., chimney + y, -1.44), vec3(w, h, w), paint);
    }
}

// Roll the drifts down over the four exposed edges. Keep a single previous
// strip so adjoining pitches share the exact same snow line at the ridge.
fn blanket(m: &mut Joinery, profile: &[Vec2], rng: &mut Scatter) {
    let depths = [-2.28, -2.1, -1.42, -0.61, 0.24, 1.29, 2.09, 2.28];
    let mut previous = [Vec3::ZERO; 8];
    let mut prev_edge = Vec2::ZERO;
    let mut strip = |p: Vec2, first: bool, last: bool| {
        let edge = p + Vec2::Y * 0.14;
        let row = depths.map(|z: f32| {
            let lip = first || last || z.abs() > 2.2;
            let height = if lip {
                rng.range(0.055, 0.125)
            } else {
                rng.range(0.17, 0.32)
            };
            let x = if first || last {
                p.x + p.x.signum() * rng.range(0.03, 0.12)
            } else {
                p.x
            };
            vec3(x, edge.y + height, z + rng.range(-0.037, 0.037))
        });
        if first || last {
            for i in 0..7 {
                let mut face = [
                    edge.extend(depths[i]),
                    row[i],
                    row[i + 1],
                    edge.extend(depths[i + 1]),
                ];
                if first {
                    face.reverse();
                }
                m.quad(face, SNOW * 0.85);
            }
        }
        if !first {
            for i in 0..7 {
                m.quad(
                    [previous[i], previous[i + 1], row[i + 1], row[i]],
                    SNOW * rng.range(0.955, 1.025),
                );
            }
            for i in [0, 7] {
                let mut face = [
                    prev_edge.extend(depths[i]),
                    edge.extend(depths[i]),
                    row[i],
                    previous[i],
                ];
                if i == 0 {
                    face.reverse();
                }
                m.quad(face, SNOW * 0.88);
            }
        }
        previous = row;
        prev_edge = edge;
    };
    strip(profile[0], true, false);
    for pair in profile.windows(2) {
        let count = ((pair[1].x - pair[0].x) / 0.57).ceil() as usize;
        for i in 1..count {
            strip(pair[0].lerp(pair[1], i as f32 / count as f32), false, false);
        }
        strip(pair[1], false, pair[1] == profile[profile.len() - 1]);
    }
}

// All walls are modelled in their own XY plane, with positive Z facing inside.
fn wall(m: &mut Joinery, half: f32, style: usize, trim: Vec3, rng: &mut Scatter) {
    m.block(vec3(0., 1.26, 0.), vec3(2. * half, 2.18, 0.15), BEAM);
    for i in 0..10 {
        let y = 0.31 + 0.21 * i as f32;
        let masonry = match style {
            0 => false,
            1 => i < 4,
            2 => i < 2,
            _ => true,
        };
        if masonry {
            let mut left = -half;
            while left < half {
                let mut right = left + rng.range(0.53, 1.03);
                if right > half - 0.34 {
                    right = half;
                }
                m.block(
                    vec3((left + right) * 0.5, y, 0.),
                    vec3(right - left - 0.018, 0.195, rng.range(0.2, 0.234)),
                    STONE * rng.range(0.69, 1.39),
                );
                left = right;
            }
        } else if style != 2 {
            m.block(
                vec3(0., y, 0.),
                vec3(2. * half, 0.199, rng.range(0.196, 0.224)),
                CEDAR * rng.range(0.7, 1.13),
            );
        }
    }
    if style == 2 {
        let count = (half * 8.).round() as usize;
        let step = 2. * half / count as f32;
        for i in 0..count {
            let x = -half + (i as f32 + 0.5) * step;
            m.block(
                vec3(x, 1.47, 0.),
                vec3(step - 0.014, 1.69, 0.199),
                trim * rng.range(0.81, 1.18),
            );
        }
    }
    m.block(vec3(0., 2.29, 0.), vec3(half * 2., 0.145, 0.24), BEAM);
    for s in [-1., 1.] {
        let x = s * (half - 0.105);
        m.block(vec3(x, 1.229, 0.), vec3(0.21, 2.23, 0.25), BEAM);
        for y in [0.4, 2.04] {
            m.block(vec3(x, y, 0.), vec3(0.221, 0.256, 0.262), trim);
            m.block(vec3(x, y + 0.04, 0.), vec3(0.224, 0.051, 0.269), IVORY);
        }
        m.brace(vec2(x, 0.49), vec2(s * 0.74, 2.18), 0., 0.128, 0.243, BEAM);
    }
}

fn window(m: &mut Joinery, glass: &mut Joinery, trim: Vec3, columns: usize) {
    m.block(vec3(0., 1.45, 0.), vec3(1.58, 1.09, 0.275), trim);
    m.block(vec3(0., 1.45, 0.), vec3(1.43, 0.962, 0.286), IVORY);
    glass.block(
        vec3(0., 1.45, 0.),
        vec3(1.31, 0.85, 0.295),
        vec3(1., 0.415, 0.072),
    );
    glass.block(
        vec3(0., 1.722, 0.),
        vec3(1.302, 0.301, 0.301),
        vec3(1., 0.73, 0.289),
    );
    m.block(vec3(0., 1.56, 0.), vec3(1.345, 0.052, 0.314), IRON);
    for i in 1..columns {
        let x = 1.31 * (i as f32 / columns as f32 - 0.5);
        m.block(vec3(x, 1.45, 0.), vec3(0.055, 0.881, 0.311), IRON);
    }
    m.block(vec3(0., 0.931, -0.04), vec3(1.749, 0.094, 0.401), BEAM);
    m.block(vec3(-0.22, 1., -0.192), vec3(1.21, 0.061, 0.101), SNOW);
    m.block(vec3(0., 2.035, -0.146), vec3(1.685, 0.076, 0.155), SNOW);
}

fn heater(m: &mut Joinery, glass: &mut Joinery, trim: Vec3, hand: f32) {
    // The shallow firebox hangs on a heat shield. Its flue is at z = -1.44.
    m.block(vec3(0., 1.07, 0.122), vec3(1.39, 1.51, 0.041), STEEL);
    m.block(vec3(0., 1.91, 0.24), vec3(0.195, 0.932, 0.191), IRON);
    for y in [1.625, 2.13] {
        m.block(vec3(0., y, 0.24), vec3(0.222, 0.083, 0.219), COPPER);
    }
    m.block(vec3(0., 1.014, 0.24), vec3(1.168, 1.036, 0.202), IRON);
    m.block(vec3(0., 1.057, 0.341), vec3(1.037, 0.754, 0.043), COPPER);
    glass.block(
        vec3(0., 1.057, 0.366),
        vec3(0.929, 0.631, 0.029),
        vec3(1., 0.093, 0.005),
    );
    for i in -3_i32..=3 {
        let x = i as f32 * 0.126;
        let height = 0.344 + (3 - i.abs()) as f32 * 0.056;
        glass.block(
            vec3(x, 0.794 + height * 0.5, 0.382),
            vec3(0.079, height, 0.011),
            vec3(1., 0.663, 0.09),
        );
    }
    for y in [0.866, 1.033, 1.2] {
        m.block(vec3(0., y, 0.393), vec3(0.993, 0.033, 0.032), IRON);
    }
    m.block(vec3(0., 0.581, 0.337), vec3(0.504, 0.059, 0.061), STEEL);
    // A pair of hanging ice tools and the corresponding pegs on the far side.
    for s in [-1., 1.] {
        let x = s * 1.47;
        m.block(vec3(x, 1.722, 0.145), vec3(0.86, 0.161, 0.081), trim);
        for d in [-1., 1.] {
            let hook = x + d * 0.214;
            m.block(vec3(hook, 1.72, 0.219), vec3(0.061, 0.078, 0.115), IRON);
            if s == hand {
                m.brace(
                    vec2(hook + d * 0.115, 0.91),
                    vec2(hook, 1.802),
                    0.211,
                    0.06,
                    0.062,
                    COPPER,
                );
                m.brace(
                    vec2(hook - 0.174, 1.766),
                    vec2(hook + 0.145, 1.823),
                    0.211,
                    0.082,
                    0.074,
                    STEEL,
                );
            }
        }
    }
}

fn build(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let map = island::map();
    let paint = matte(&mut materials, Color::WHITE);
    let glow = luminous(&mut materials, Color::WHITE);
    let trims = [
        vec3(0.55, 0.056, 0.026),
        vec3(0.039, 0.21, 0.206),
        vec3(0.768, 0.36, 0.051),
        vec3(0.042, 0.119, 0.219),
    ];
    let mut rng = Scatter(map.seed ^ 0x1ba3_67d1);
    for (i, center) in map.shelters().take(island::BUNKER).enumerate() {
        let origin = at(center, 0.);
        let layers = Room::Hut(i).building_layers();
        let style = (i + (map.seed & 3) as usize) % 4;
        let trim = match i {
            2 => vec3(0.73, 0.028, 0.044),
            4 => vec3(0.95, 0.46, 0.016),
            5 => vec3(0.16, 0.23, 0.128),
            6 => vec3(0.021, 0.41, 0.52),
            7 => vec3(0.26, 0.12, 0.06),
            _ => trims[(i + (map.seed >> 9) as usize) % 4],
        };
        // The low sill remains when cut away, outlining the actual collision strips.
        let mut sill = Joinery::default();
        // The island isn't rendered from inside. Lay a solid plank floor at boot level.
        sill.block(vec3(0., -0.08, 0.), vec3(5., 0.13, 3.6), BEAM);
        for row in 0..12 {
            let z = (row as f32 - 5.5) * 0.3;
            let tint = CEDAR * (0.56 + (row * 7 % 5) as f32 * 0.066);
            sill.block(vec3(0., -0.026, z), vec3(4.8, 0.052, 0.293), tint);
        }
        sill.block(vec3(0., 0.048, -1.68), vec3(5., 0.311, 0.24), STONE);
        for s in [-1., 1.] {
            sill.block(vec3(s * 2.4, 0.05, 0.), vec3(0.24, 0.31, 3.6), STONE);
        }
        commands.spawn((
            layers.clone(),
            object(
                &meshes.add(sill.mesh()),
                &paint,
                Transform::from_translation(origin),
            ),
        ));
        for outward in [Vec2::ZERO, Vec2::NEG_Y, Vec2::NEG_X, Vec2::X] {
            let mut m = Joinery::default();
            let mut glass = Joinery::default();
            let (offset, extents, yaw) = if outward == Vec2::ZERO {
                roof(&mut m, PROFILES[style], trim, &mut rng, i);
                (Vec2::ZERO, vec3(3.11, 2.53, 2.57), 0.)
            } else if outward == Vec2::NEG_Y {
                wall(&mut m, 2.5, style, trim, &mut rng);
                heater(&mut m, &mut glass, trim, rng.range(-1., 1.).signum());
                (outward * 1.68, vec3(2.78, 1.32, 0.41), 0.)
            } else {
                wall(&mut m, 1.8, style, trim, &mut rng);
                window(&mut m, &mut glass, trim, 2 + style % 2);
                (
                    outward * 2.4,
                    vec3(0.39, 1.32, 2.08),
                    -outward.x * FRAC_PI_2,
                )
            };
            let base = origin + vec3(offset.x, 0., offset.y);
            let pose = Transform::from_translation(base).with_rotation(Quat::from_rotation_y(yaw));
            let mut panel = commands.spawn((
                layers.clone(),
                Panel {
                    center,
                    outward,
                    bounds: Aabb3d::new(base + Vec3::Y * extents.y, extents),
                },
                object(&meshes.add(m.mesh()), &paint, pose),
            ));
            if !glass.positions.is_empty() {
                panel.with_child((
                    layers.clone(),
                    object(&meshes.add(glass.mesh()), &glow, Transform::IDENTITY),
                    NotShadowCaster,
                ));
            }
        }
        commands.spawn((
            layers,
            PointLight {
                color: Color::srgb_u8(255, 142, 45),
                intensity: if i == winter_sim::explore::MINE {
                    3_500.
                } else {
                    34_000.
                },
                range: 4.3,
                radius: 0.38,
                ..default()
            },
            Transform::from_translation(origin + vec3(0., 1.03, -0.85)),
        ));
    }
    vault(&mut commands, &mut meshes, &paint, &glow);
}

// Sunken concrete shell. The segmented front leaves the full gate width
// clear; its lock, sliding door and exterior levers are live exploration props.
fn vault(commands: &mut Commands, meshes: &mut Assets<Mesh>, paint: &Paint, glow: &Paint) {
    let center = island::map().bunker();
    let origin = at(center, 0.);
    let layers = Room::Hut(island::BUNKER).building_layers();
    // Cut into the hillside on three sides. Cover the retained earth right
    // down to the snow mesh, but leave the southern approach at floor level.
    let mut bank = Joinery::default();
    let h = island::VAULT_HALF;
    let b = island::BANK;
    let rim = [
        (vec2(-h.x, h.y), vec2(-b, h.y)),
        (vec2(-h.x, -h.y), vec2(-b, -b)),
        (vec2(h.x, -h.y), vec2(b, -b)),
        (vec2(h.x, h.y), vec2(b, h.y)),
    ];
    for ends in rim.windows(2) {
        let strip = |i: usize| {
            let t = i as f32 / 12.;
            let inner = ends[0].0.lerp(ends[1].0, t);
            let outer = ends[0].1.lerp(ends[1].1, t);
            let mut foot = at(center + outer, -0.13) - origin;
            foot.y = foot.y.max(-0.3);
            [vec3(inner.x, 3.1, inner.y), foot]
        };
        let mut prev = strip(0);
        for i in 1..=12 {
            let next = strip(i);
            bank.quad(
                [prev[0], next[0], next[1], prev[1]],
                SNOW * (0.82 + (i % 3) as f32 * 0.04),
            );
            prev = next;
        }
    }
    for hand in [-1., 1.] {
        let x = hand * h.x;
        let y = hand * b;
        let mut face = [
            vec3(x, -0.15, h.y),
            vec3(y, -0.15, h.y),
            vec3(y, 0., h.y),
            vec3(x, 3.1, h.y),
        ];
        if hand < 0. {
            face.reverse();
        }
        bank.quad(face, STONE);
    }
    commands.spawn(object(
        &meshes.add(bank.mesh()),
        paint,
        Transform::from_translation(origin),
    ));
    let mut floor = Joinery::default();
    floor.block(vec3(0., -0.1, 0.), vec3(h.x * 2., 0.19, h.y * 2.), IRON);
    for row in 0..6 {
        for col in 0..7 {
            floor.block(
                vec3(col as f32 - 3., -0.026, row as f32 - 2.5),
                vec3(0.979, 0.052, 0.979),
                STEEL * (0.62 + ((row + col) % 3) as f32 * 0.1),
            );
        }
    }
    for hand in [-1., 1.] {
        floor.block(
            vec3(hand * 1.24, 0.004, 1.5),
            vec3(0.065, 0.01, 2.95),
            COPPER,
        );
        floor.block(
            vec3(hand * h.x, 0.07, 0.),
            vec3(0.29, 0.18, 2. * h.y),
            STONE,
        );
    }
    // A freestanding stove, at the same offset as the wall stoves upstairs.
    let z = -1.44;
    floor.block(vec3(0., 0.55, z), vec3(1.02, 1.1, 0.68), IRON);
    floor.block(vec3(0., 0.58, z + 0.34), vec3(0.82, 0.68, 0.05), COPPER);
    floor.block(vec3(0., 1.13, z), vec3(1.1, 0.1, 0.74), STEEL);
    floor.block(vec3(0., 1.93, z), vec3(0.22, 1.55, 0.22), IRON);
    let mut glass = Joinery::default();
    for i in -2..=2 {
        glass.block(
            vec3(i as f32 * 0.138, 0.58, z + 0.37),
            vec3(0.106, 0.53, 0.022),
            vec3(1., 0.23, 0.02),
        );
    }
    let pose = Transform::from_translation(origin);
    commands.spawn((
        layers.clone(),
        object(&meshes.add(floor.mesh()), paint, pose),
    ));
    commands.spawn((
        layers.clone(),
        object(&meshes.add(glass.mesh()), glow, pose),
        NotShadowCaster,
    ));
    commands.spawn((
        layers.clone(),
        PointLight {
            color: Color::srgb_u8(255, 144, 46),
            intensity: 47_000.,
            range: 5.9,
            radius: 0.42,
            ..default()
        },
        Transform::from_translation(origin + vec3(0., 1.25, -0.82)),
    ));

    for outward in [Vec2::ZERO, Vec2::NEG_Y, Vec2::Y, Vec2::X, Vec2::NEG_X] {
        let mut m = Joinery::default();
        let mut dir = Quat::IDENTITY;
        let (offset, bounds) = if outward == Vec2::ZERO {
            m.block(vec3(0., 2.79, 0.), vec3(7.7, 0.42, 6.6), STONE);
            for row in -4_i32..=4 {
                let drift = (4 - row.abs()) as f32 * 0.087;
                m.block(
                    vec3(0., 3.08 + drift * 0.5, row as f32 * 0.72),
                    vec3(7.84, 0.17 + drift, 0.724),
                    SNOW * (0.92 + drift * 0.22),
                );
            }
            for x in [-1.95, 1.95] {
                m.block(vec3(x, 3.56, -1.5), vec3(0.74, 0.75, 0.67), IRON);
                for k in 0..4 {
                    m.block(
                        vec3(x, 3.5 + k as f32 * 0.12, -1.5),
                        vec3(0.81, 0.064, 0.78),
                        STEEL,
                    );
                }
                m.block(vec3(x, 3.99, -1.5), vec3(0.91, 0.14, 0.87), SNOW);
            }
            (Vec3::ZERO, vec3(3.95, 2.06, 3.34))
        } else {
            let lateral = outward.x != 0.;
            let half = if lateral { h.y } else { h.x };
            if lateral {
                dir = Quat::from_rotation_y(-outward.x * FRAC_PI_2);
            }
            let opening = if outward == Vec2::Y {
                island::DOOR_HALF
            } else {
                0.
            };
            let width = half - opening;
            for hand in [-1., 1.] {
                let x = hand * (half + opening) * 0.5;
                m.block(vec3(x, 1.29, 0.), vec3(width, 2.58, 0.25), STONE);
                for y in [0.3, 1.9, 2.32] {
                    m.block(vec3(x, y, 0.), vec3(width, 0.08, 0.28), STEEL);
                }
                for edge in [half - 0.1, opening + 0.1] {
                    m.block(vec3(hand * edge, 1.29, 0.), vec3(0.2, 2.59, 0.35), IRON);
                }
                m.block(vec3(x, 1.65, 0.), vec3(width, 0.17, 0.285), COPPER);
            }
            let d = h * outward;
            let bounds = if lateral {
                vec3(0.22, 1.31, half)
            } else {
                vec3(half, 1.31, 0.22)
            };
            (vec3(d.x, 0., d.y), bounds)
        };
        let base = origin + offset;
        commands.spawn((
            layers.clone(),
            Panel {
                center,
                outward,
                bounds: Aabb3d::new(base + Vec3::Y * bounds.y, bounds),
            },
            object(
                &meshes.add(m.mesh()),
                paint,
                Transform::from_translation(base).with_rotation(dir),
            ),
        ));
    }
}
