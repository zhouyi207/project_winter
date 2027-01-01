use super::*;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use winter_sim::{
    combat::{IMPACT, SWING_TICKS},
    fishing::Spot,
};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Lake>::default())
        .add_systems(Startup, ponds)
        .add_systems(PostUpdate, fish.in_set(Present));
}

type Lake = ExtendedMaterial<StandardMaterial, Ice>;

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone, Default, PartialEq)]
struct Ice {
    #[uniform(100)]
    storm: f32,
    #[uniform(100)]
    fracture: f32,
    #[uniform(100)]
    shock: f32,
    #[uniform(100)]
    foam: f32,
}

impl Ice {
    // Mine and Dig both play twice. Each contact drives a fast crack front,
    // then leaves that much of the plug crushed until the next blow.
    fn strike(&mut self, progress: f32) {
        let since = 2. * progress - f32::from(IMPACT) / f32::from(SWING_TICKS);
        if since >= 0. {
            let spread = (since.fract() * 5.).min(1.);
            self.fracture = 0.5 * (since.floor() + 1. - 0.8 * (1. - spread).powi(2));
            self.shock = (1. - since.fract() * 3.4).max(0.);
        }
    }
}

impl MaterialExtension for Ice {
    fn fragment_shader() -> ShaderRef {
        "shaders/lake_ice.wesl".into()
    }
}

const WAKE_SECONDS: f32 = 0.44;

#[derive(Component)]
struct Pond {
    index: usize,
    contact: Option<(Spot, usize)>,
    since: u64,
}

impl Pond {
    // Only a witnessed breakthrough or catch can leave a wake. In particular,
    // arriving at an open hole or losing sight of an angler isn't a splash.
    fn observe(&mut self, game: &Game, frame: &Frame, viewer: usize, spot: Spot) -> Option<f32> {
        let previous = self.contact.take();
        if game.phase != Phase::Playing || game.storm() {
            return None;
        }
        let visible = |i: usize| {
            frame.rooms[i] == Room::Outside && game.active(i) && game.visible_to(viewer, i)
        };
        let seat = match spot {
            Spot::Frozen => (0..SEATS)
                .filter(|&i| {
                    game.players[i].action == Some(Action::BreakIce(self.index)) && visible(i)
                })
                .max_by(|&a, &b| {
                    game.players[a]
                        .progress
                        .total_cmp(&game.players[b].progress)
                })?,
            Spot::Waiting | Spot::Bite => (0..SEATS).find(|&i| {
                matches!(game.players[i].stance, Stance::Fishing { pond, .. } if pond == self.index)
                    && visible(i)
            })?,
            Spot::Open | Spot::Resting => {
                let (last, i) = previous?;
                if !matches!(
                    (last, spot),
                    (Spot::Frozen | Spot::Open, Spot::Open)
                        | (Spot::Waiting | Spot::Bite | Spot::Resting, Spot::Resting)
                ) || !visible(i)
                {
                    return None;
                }
                i
            }
        };
        let now = game.elapsed_ticks();
        if previous != Some((spot, seat)) {
            self.since = now;
        }
        // The same interpolated tick clock as the tool; it stops on pause.
        let age = (now.saturating_sub(self.since) as f32 * TICK - frame.lag).max(0.);
        if matches!(spot, Spot::Open | Spot::Resting) && age >= WAKE_SECONDS {
            return None;
        }
        self.contact = Some((spot, seat));
        Some(age)
    }
}

#[derive(Component)]
enum Detail {
    Plug,
    Trout,
    Float,
    Ripple,
    Splash,
}

const FROST: Vec3 = vec3(0.78, 0.95, 1.);
const AQUA: Vec3 = vec3(0.14, 0.67, 0.78);
const BLUE: Vec3 = vec3(0.031, 0.32, 0.53);
const DEEP: Vec3 = vec3(0.008, 0.067, 0.128);
const ORANGE: Vec3 = vec3(1., 0.116, 0.012);
const GOLD: Vec3 = vec3(1., 0.61, 0.044);

// Counterclockwise about Y, so each band winds from the inner edge out.
fn radial(angle: f32, radius: f32, y: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    vec3(c * radius, y, -s * radius)
}

#[derive(Default)]
struct Facets {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Facets {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Vec3) {
        self.facet(a, b, c, color, [1.; 3]);
    }

    // The lake is opaque. Use vertex alpha as a frost wash: 0 is water,
    // 0.25..0.75 is clear to frosted ice, 1 leaves ordinary props alone.
    fn facet(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Vec3, wash: [f32; 3]) {
        self.points
            .extend([a.to_array(), b.to_array(), c.to_array()]);
        self.colors.extend(wash.map(|w| color.extend(w).to_array()));
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Vec3) {
        self.tri(a, b, c, color);
        self.tri(c, d, a, color);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_computed_flat_normals()
    }

    // A stack of hexagonal frustums, capped only at the very top.
    fn stack(&mut self, base: Vec3, mut radius: f32, profile: &[(f32, f32, Vec3)]) {
        let mut y = 0.;
        for &(top, width, color) in profile {
            for i in 0..6 {
                let a = i as f32 * TAU / 6.;
                let b = (i + 1) as f32 * TAU / 6.;
                self.quad(
                    base + radial(a, radius, y),
                    base + radial(b, radius, y),
                    base + radial(b, width, top),
                    base + radial(a, width, top),
                    color,
                );
            }
            y = top;
            radius = width;
        }
        let color = profile.last().unwrap().2;
        for i in 0..6 {
            self.tri(
                base + Vec3::Y * y,
                base + radial(i as f32 * TAU / 6., radius, y),
                base + radial((i + 1) as f32 * TAU / 6., radius, y),
                color,
            );
        }
    }

    fn pennant(&mut self) {
        let pole = vec3(-1.1, 0., -0.88);
        self.stack(
            pole,
            0.065,
            &[
                (0.77, 0.043, vec3(0.16, 0.067, 0.032)),
                (1.12, 0.041, FROST),
                (1.19, 0.047, ORANGE),
            ],
        );
        // A folded cloth with a cream stripe, visible from either side.
        let mut a = pole + Vec3::Y * 1.09;
        let mut b = pole + Vec3::Y * 0.73;
        for (offset, height, color) in [
            (vec3(0.13, 1.09, 0.05), 0.34, ORANGE),
            (vec3(0.21, 1.07, 0.07), 0.32, FROST),
            (vec3(0.38, 1.05, 0.11), 0.27, ORANGE),
            (vec3(0.65, 1.02, -0.03), 0.08, vec3(1., 0.24, 0.018)),
        ] {
            let c = pole + offset;
            let d = c - Vec3::Y * height;
            self.quad(a, b, d, c, color);
            self.quad(c, d, b, a, color);
            (a, b) = (c, d);
        }
    }

    fn lake_mesh(self) -> Mesh {
        let local: Vec<_> = self.points.iter().map(|&[x, _, z]| [x, z]).collect();
        self.mesh()
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, local)
    }
}

// The water stays underneath the removable ice plug. Share its cut line
// with the bank so the hole has no gaps, even at the sharp corners.
fn ice() -> (Mesh, Mesh) {
    let mut bank = Facets::default();
    let mut plug = Facets::default();
    let mut rng = Scatter(981);
    const N: usize = 17;
    let ring: [_; N] = std::array::from_fn(|i| {
        let angle = i as f32 * TAU / N as f32;
        let cut = rng.range(0.54, 0.61);
        let shore = rng.range(1.35, 1.55);
        [
            radial(angle, cut - 0.055, 0.002),
            radial(angle, cut, 0.032),
            radial(angle, cut + rng.range(0.055, 0.12), 0.032),
            radial(angle + 0.14, rng.range(0.88, 1.19), 0.032),
            radial(angle, shore, 0.032),
            radial(angle, shore + 0.085, rng.range(0.048, 0.13)),
            radial(angle, rng.range(1.66, 1.84), -0.025),
        ]
    });
    for i in 0..N {
        let a = ring[i];
        let b = ring[(i + 1) % N];
        bank.facet(
            Vec3::Y * 0.002,
            a[0],
            b[0],
            DEEP * rng.range(0.78, 1.2),
            [0.; 3],
        );
        let bands = [
            (BLUE * 0.43, 1., 1.),
            (FROST, 1., 1.),
            (BLUE, 0.65, 0.25),
            (AQUA, 0.25, 0.75),
            (FROST * 0.82, 1., 1.),
            (FROST, 1., 1.),
        ];
        for (j, (color, inner, outer)) in bands.into_iter().enumerate() {
            bank.facet(
                a[j],
                a[j + 1],
                b[j],
                color * rng.range(0.82, 1.),
                [inner, outer, inner],
            );
            bank.facet(
                b[j],
                a[j + 1],
                b[j + 1],
                color * rng.range(0.99, 1.16),
                [inner, outer, outer],
            );
        }
        plug.facet(
            vec3(0.04, 0.032, -0.055),
            a[1],
            b[1],
            BLUE * rng.range(0.65, 1.05),
            [0.25, 0.56, 0.56],
        );
    }
    for (angle, radius, size) in [
        (0.75, 0.67, 0.14),
        (1.13, 0.76, 0.086),
        (2.72, 0.63, 0.105),
        (2.97, 0.74, 0.063),
        (4.08, 0.68, 0.123),
        (5.13, 0.69, 0.084),
        (5.36, 0.77, 0.056),
    ] {
        bank.stack(
            radial(angle, radius, 0.022),
            size,
            &[(size * 0.73, size * 0.87, AQUA), (size, size * 0.68, FROST)],
        );
    }
    bank.pennant();
    (bank.lake_mesh(), plug.lake_mesh())
}

fn trout() -> Mesh {
    let mut fish = Facets::default();
    let p = |x, z| vec3(x, 0.009, z);
    fish.quad(
        p(-0.17, 0.),
        p(0.04, 0.09),
        p(0.23, 0.),
        p(0.04, -0.09),
        BLUE,
    );
    fish.tri(p(-0.27, -0.09), p(-0.27, 0.09), p(-0.14, 0.), BLUE);
    fish.mesh()
}

fn bobber() -> Mesh {
    let mut float = Facets::default();
    float.stack(
        Vec3::ZERO,
        0.09,
        &[
            (0.085, 0.136, ORANGE),
            (0.148, 0.116, FROST),
            (0.21, 0.043, ORANGE),
            (0.305, 0.026, GOLD),
        ],
    );
    float.mesh()
}

fn wave(bite: bool) -> Mesh {
    let mut wave = Facets::default();
    let (color, radius) = if bite { (GOLD, 0.88) } else { (FROST, 0.93) };
    for i in 0..20 {
        let a = i as f32 * TAU / 20.;
        let b = (i + 1) as f32 * TAU / 20.;
        if bite || i % 5 != 0 {
            wave.quad(
                radial(a, radius, 0.),
                radial(a, 1., 0.),
                radial(b, 1., 0.),
                radial(b, radius, 0.),
                color,
            );
        }
        if bite && i % 2 == 0 {
            let h = if i % 4 == 0 { 0.86 } else { 0.53 };
            let edge = radial(a + FRAC_PI_2, 0.105, 0.);
            let mid = radial(a, 0.71, h * 0.63);
            let low = radial(a, 0.39, h * 0.17);
            let tip = radial(a, 0.92, h);
            wave.quad(low, mid + edge, tip, mid - edge, GOLD);
            wave.quad(low, mid - edge, tip, mid + edge, GOLD);
        }
    }
    wave.mesh()
}

fn ponds(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut lakes: ResMut<Assets<Lake>>,
) {
    let ice = ice();
    let bank = meshes.add(ice.0);
    let plug = meshes.add(ice.1);
    let trout = meshes.add(trout());
    let float = meshes.add(bobber());
    let ripple = meshes.add(wave(false));
    let splash = meshes.add(wave(true));
    let surface = matte(&mut materials, Color::WHITE);
    let bright = luminous(&mut materials, Color::WHITE);
    for (i, &p) in island::map().ponds.iter().enumerate() {
        // The bank and plug share a continuous fracture, not another pond's.
        let lake = lakes.add(Lake {
            base: StandardMaterial {
                perceptual_roughness: 0.92,
                ..default()
            },
            extension: Ice::default(),
        });
        let pose = placed(p, 0., Vec3::ONE, (i as f32 * 2.4).sin() * 0.26);
        let mut pond = commands.spawn((
            Pond {
                index: i,
                contact: None,
                since: 0,
            },
            Mesh3d(bank.clone()),
            MeshMaterial3d(lake.clone()),
            pose,
            NotShadowCaster,
        ));
        pond.with_child((
            Detail::Plug,
            Mesh3d(plug.clone()),
            MeshMaterial3d(lake),
            NotShadowCaster,
        ));
        for (detail, mesh, paint) in [
            (Detail::Trout, &trout, &surface),
            (Detail::Float, &float, &bright),
            (Detail::Ripple, &ripple, &bright),
            (Detail::Splash, &splash, &bright),
        ] {
            pond.with_child((
                detail,
                object(mesh, paint, Transform::IDENTITY),
                NotShadowCaster,
            ));
        }
    }
}

fn fish(
    game: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    mut ponds: Query<
        (&mut Pond, &Children, &MeshMaterial3d<Lake>, &mut Visibility),
        Without<Detail>,
    >,
    mut details: Query<(&Detail, &mut Transform, &mut Visibility)>,
    mut lakes: ResMut<Assets<Lake>>,
) {
    let outside = game.phase != Phase::Lobby && frame.room == Room::Outside;
    let viewer = winter_sim::evac::watch(&game, desk.me);
    for (mut pond, children, lake, mut root) in &mut ponds {
        if !outside {
            pond.contact = None;
            root.set_if_neq(Visibility::Hidden);
            continue;
        }
        root.set_if_neq(Visibility::Inherited);
        let spot = game.fishing_spot(pond.index);
        let age = pond.observe(&game, &frame, viewer, spot);
        let mut ice = Ice {
            storm: frame.storm,
            ..default()
        };
        if let Some((Spot::Frozen, seat)) = pond.contact {
            let action = Action::BreakIce(pond.index);
            ice.strike(game.players[seat].progress - frame.lag / action.seconds());
        } else if let Some(t) = age
            && spot != Spot::Waiting
        {
            ice.foam = (1. - t / WAKE_SECONDS).max(0.);
        }
        if lakes.get(&lake.0).unwrap().extension != ice {
            lakes.get_mut(&lake.0).unwrap().extension = ice;
        }
        for child in children.iter() {
            let (detail, mut pose, mut visibility) = details.get_mut(child).unwrap();
            let show = match (detail, spot, age) {
                (Detail::Plug, Spot::Frozen, _) => true,
                (Detail::Trout, Spot::Open, _) => {
                    let t = frame.seconds + pond.index as f32;
                    pose.translation = radial(t, 0.21, 0.);
                    pose.rotation = Quat::from_rotation_y(t + FRAC_PI_2);
                    true
                }
                (Detail::Float, Spot::Waiting, Some(t)) => {
                    let bob = (t * 3.6).sin();
                    pose.translation.y = 0.023 * bob;
                    pose.rotation = Quat::from_rotation_z(bob * 0.11);
                    true
                }
                (Detail::Float, Spot::Bite, Some(t)) => {
                    let tug = (t * 16.).cos();
                    pose.translation.y = 0.055 - 0.1 * tug;
                    pose.rotation = Quat::from_rotation_z(0.58 * tug);
                    true
                }
                (Detail::Ripple, Spot::Waiting, Some(t)) => {
                    pose.translation.y = 0.015;
                    pose.scale = Vec3::splat(0.17 + 0.29 * (t * 0.83).fract());
                    true
                }
                (Detail::Ripple, Spot::Open | Spot::Resting, Some(t)) => {
                    let u = t / WAKE_SECONDS;
                    let reach = if spot == Spot::Open { 0.57 } else { 0.32 };
                    pose.translation.y = 0.018 + 0.32 * u * (1. - u) - 0.035 * u;
                    pose.scale = Vec3::splat(0.19 + reach * u * (2. - u));
                    true
                }
                (Detail::Splash, Spot::Bite, Some(t)) => {
                    let pulse = (t * 16.).cos();
                    let radius = 0.49 + 0.065 * pulse;
                    pose.translation.y = 0.047;
                    pose.scale = vec3(radius, 0.43 + 0.18 * pulse, radius);
                    pose.rotation = Quat::from_rotation_y(t * 2.);
                    true
                }
                _ => false,
            };
            visibility.set_if_neq(if show {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }
    }
}
