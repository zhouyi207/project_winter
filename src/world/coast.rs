use super::*;
use bevy::{
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use terrain::{D, W};
use winter_sim::fronts;

pub(super) const SEA: f32 = -4.55;
const SKIN: f32 = 0.012; // Leave room for the contact shadows and boot prints.
const SNOW: Vec3 = vec3(0.678, 0.794, 0.884);
const ICE: Vec3 = vec3(0.315, 0.589, 0.705);
const SLATE: Vec3 = vec3(0.122, 0.165, 0.216);
const SURF: Vec3 = vec3(0.38, 0.754, 0.787);

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<Snow>::default(),
        MaterialPlugin::<Water>::default(),
    ))
    .add_systems(Startup, coast)
    .add_systems(Update, tide)
    .add_systems(PostUpdate, surface_weather.in_set(Present));
}

type Snow = ExtendedMaterial<StandardMaterial, Drifts>;
type Water = ExtendedMaterial<StandardMaterial, Tide>;

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
struct Drifts {
    #[uniform(100)]
    sunlight: f32,
}

impl MaterialExtension for Drifts {
    fn fragment_shader() -> ShaderRef {
        "shaders/drifts.wesl".into()
    }
}

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug)]
struct Tide {
    #[uniform(100)]
    storm: f32,
}

impl MaterialExtension for Tide {
    fn fragment_shader() -> ShaderRef {
        "shaders/tide.wesl".into()
    }
}

// Bevy's view clock drives individual crystals and waves. Only a change in
// the sky requires uploading either material again.
fn surface_weather(
    frame: Res<Frame>,
    game: Res<Game>,
    snow: Single<&MeshMaterial3d<Snow>>,
    water: Single<&MeshMaterial3d<Water>>,
    mut powders: ResMut<Assets<Snow>>,
    mut seas: ResMut<Assets<Water>>,
) {
    let sunlight = if frame.lobby == Some(true) {
        1.
    } else {
        fronts::light(&game).powi(2) * (1. - frame.storm.max(fronts::fog(&game)))
    };
    if powders.get(&snow.0).unwrap().extension.sunlight != sunlight {
        powders.get_mut(&snow.0).unwrap().extension.sunlight = sunlight;
    }
    if seas.get(&water.0).unwrap().extension.storm != frame.storm {
        seas.get_mut(&water.0).unwrap().extension.storm = frame.storm;
    }
}

// Share lattice vertices for the snow. Give each exposed rock and ice face its
// own vertices so the same normal calculation preserves the hard edges there.
struct Surface {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Surface {
    fn with_capacity(vertices: usize, triangles: usize) -> Self {
        Self {
            points: Vec::with_capacity(vertices),
            colors: Vec::with_capacity(vertices),
            indices: Vec::with_capacity(triangles * 3),
        }
    }

    fn vertex(&mut self, p: Vec3, color: Vec3) -> u32 {
        self.weighted_vertex(p, color, 1.)
    }

    // Both extended materials are opaque: carry the powder or offshore
    // weight in vertex alpha without adding another stream to the mesh.
    fn weighted_vertex(&mut self, p: Vec3, color: Vec3, weight: f32) -> u32 {
        let i = self.points.len() as u32;
        self.points.push(p.to_array());
        self.colors.push(color.extend(weight).to_array());
        i
    }

    fn powder(&mut self, point: Vec3, height: f32, grain: f32, trails: &[Trail]) -> u32 {
        let p = point.xz();
        let packed = packing(p, trails);
        let shade = grain + 0.021 * (p.x * 0.6 + p.y * 1.2).sin() + 0.018 * height.clamp(-2., 5.);
        let color = SNOW + vec3(shade, shade, shade * 0.7) - vec3(0.145, 0.128, 0.087) * packed;
        self.weighted_vertex(point, color, 1. - packed)
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Vec3) {
        let i = self.vertex(a, color);
        self.vertex(b, color);
        self.vertex(c, color);
        self.vertex(d, color);
        self.indices.extend([i, i + 1, i + 2, i + 2, i + 3, i]);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_inserted_indices(Indices::U32(self.indices))
        .with_computed_area_weighted_normals()
    }
}

// Packing fades to zero just inside this radius. A single row of candidates
// serves both lattice samples and fractional vertices anywhere in its cells.
const TRAIL_RADIUS: f32 = 2.3;

struct Trail {
    start: Vec2,
    delta: Vec2,
    length_squared: f32,
    left: f32,
    right: f32,
}

fn row_trails(z: f32, paths: impl IntoIterator<Item = (Vec2, Vec2)>, trails: &mut Vec<Trail>) {
    trails.clear();
    for (a, b) in paths {
        if a.y.min(b.y) > z + 1. + TRAIL_RADIUS || a.y.max(b.y) < z - TRAIL_RADIUS {
            continue;
        }
        let delta = b - a;
        trails.push(Trail {
            start: a,
            delta,
            length_squared: delta.length_squared(),
            left: a.x.min(b.x) - TRAIL_RADIUS,
            right: a.x.max(b.x) + TRAIL_RADIUS,
        });
    }
}

fn packing(p: Vec2, trails: &[Trail]) -> f32 {
    let mut nearest = TRAIL_RADIUS * TRAIL_RADIUS;
    for trail in trails {
        if p.x < trail.left || p.x > trail.right {
            continue;
        }
        let t = ((p - trail.start).dot(trail.delta) / trail.length_squared).clamp(0., 1.);
        nearest = nearest.min(p.distance_squared(trail.start + trail.delta * t));
    }
    (1. - nearest.sqrt() * 0.44).max(0.)
}

// Convex clipping in XZ. Return the new boundary in winding order (land to
// sea, sea to land), so its two endpoints also define the top of the cliff.
fn cut(poly: &[Vec2], out: &mut Vec<Vec2>, a: Vec2, b: Vec2) -> Option<[Vec2; 2]> {
    out.clear();
    let mut prev = *poly.last()?;
    let mut side = (b - a).perp_dot(prev - a);
    let mut edge = [Vec2::ZERO; 2];
    let mut crossed = false;
    for &p in poly {
        let next = (b - a).perp_dot(p - a);
        if (side < 0.) != (next < 0.) {
            let q = prev.lerp(p, side / (side - next));
            edge[usize::from(side < 0.)] = q;
            crossed = true;
            if side != 0. && next != 0. {
                out.push(q);
            }
        }
        if next >= 0. {
            out.push(p);
        }
        prev = p;
        side = next;
    }
    crossed.then_some(edge)
}

struct Sample {
    vertex: Option<u32>,
    inland: f32,
}

// Emit every shared vertex before clipping. This preserves both the grain
// sequence and the order in which the mesh accumulates its normals.
fn lattice(snow: &mut Surface, rng: &mut Scatter, trails: &mut Vec<Trail>) -> Vec<Sample> {
    let map = island::map();
    let mut grid = Vec::with_capacity(W * D);
    for (z, row) in terrain::vertices().chunks_exact(W).enumerate() {
        row_trails(terrain::point(0, z).y, map.paths(), trails);
        for (x, &height) in row.iter().enumerate() {
            let p = terrain::point(x, z);
            let inland = island::inland(p);
            let vertex = (inland >= 0.).then(|| {
                snow.powder(
                    vec3(p.x, height - SKIN, p.y),
                    height,
                    rng.range(-0.016, 0.016),
                    trails,
                )
            });
            grid.push(Sample { vertex, inland });
        }
    }
    grid
}

fn snowfield(rng: &mut Scatter, rock: &mut Surface) -> Surface {
    let map = island::map();
    let shore = &map.shore;
    let mut trails = Vec::with_capacity(map.paths().size_hint().0);
    let mut snow = Surface::with_capacity(W * D, 2 * W * D);
    let grid = lattice(&mut snow, rng, &mut trails);
    let rim = map.channel();
    let strip = map.airstrip();
    ice_cut(rock, rim, false);
    ice_cut(rock, strip, true);
    // A triangle gains at most one vertex per clipping plane.
    let mut left = Vec::with_capacity(6);
    let mut wedge = Vec::with_capacity(5);
    for z in 0..D - 1 {
        row_trails(terrain::point(0, z).y, map.paths(), &mut trails);
        for x in 0..W - 1 {
            // Whole cells only: the two ice walls share their top edges with
            // the untouched land triangles. The ocean fan is visible below.
            let center = terrain::point(x, z) + 0.5;
            if rim.contains(center) && !strip.contains(center) {
                continue;
            }
            let i = z * W + x;
            let corners = [i, i + W, i + 1, i + W + 1];
            let vertices = corners.map(|j| grid[j].vertex);
            // Reuse the simulation's diagonal and area-weighted normals in
            // whole cells. Keep a margin for bends between lattice points.
            if grid[i].inland.abs() > 1.5 {
                match vertices {
                    [Some(a), Some(b), Some(c), Some(d)] => {
                        snow.indices.extend([a, b, c, c, b, d]);
                        continue;
                    }
                    [None, None, None, None] => continue,
                    _ => {}
                }
            }
            // Around the perimeter, intersect each triangle with the actual
            // fan of shore segments. A 1 m cell spans less than one sector
            // here, but may straddle either ray, including the 255/0 seam.
            let points = corners.map(|j| terrain::point(j % W, j / W));
            let turn = (points[0] / EDGE).to_angle().rem_euclid(TAU);
            let n = shore.len();
            let sector = (turn * (n as f32 / TAU)) as usize;
            for face in [[0, 1, 2], [2, 1, 3]] {
                let triangle = face.map(|corner| points[corner]);
                for k in sector + n - 1..=sector + n + 1 {
                    let (a, b) = (shore[k % n], shore[(k + 1) % n]);
                    cut(&triangle, &mut left, Vec2::ZERO, a);
                    if left.is_empty() {
                        continue;
                    }
                    cut(&left, &mut wedge, b, Vec2::ZERO);
                    if wedge.is_empty() {
                        continue;
                    }
                    if let Some([u, v]) = cut(&wedge, &mut left, a, b) {
                        cliff(rock, at(u, -SKIN), at(v, -SKIN));
                    }
                    let (mut first, mut previous) = (0, 0);
                    for (j, &p) in left.iter().enumerate() {
                        let current = triangle
                            .iter()
                            .position(|&q| q == p)
                            .and_then(|corner| vertices[face[corner]])
                            .unwrap_or_else(|| {
                                let point = at(p, -SKIN);
                                snow.powder(point, point.y, 0., &trails)
                            });
                        if j == 0 {
                            first = current;
                        } else if j >= 2 {
                            snow.indices.extend([first, previous, current]);
                        }
                        previous = current;
                    }
                }
            }
        }
    }
    snow
}

// Broken ledges on both sides of the airstrip channel. Sample offsets at
// shared lattice points so even the corner faces meet without cracks.
fn ice_cut(rock: &mut Surface, rect: Rect, inner: bool) {
    let section = |p: Vec2| {
        let edge = at(p, -SKIN);
        let dir = (p - rect.center()).normalize() * if inner { 1. } else { -1. };
        let rough = (p.x * 3.6 + p.y * 2.7).sin();
        let tip = |d: f32, y| vec3(p.x + d * dir.x, y, p.y + d * dir.y);
        [
            edge,
            tip(0.18 + 0.08 * rough, edge.y - 0.16),
            tip(0.05, edge.y - 0.59 - 0.21 * rough),
            tip(0.44 + 0.27 * rough, edge.y.lerp(SEA, 0.62)),
            tip(0.26, SEA + 0.14),
            tip(0.68 + 0.25 * rough, SEA - 0.15),
        ]
    };
    let mut corners = [
        rect.min,
        vec2(rect.max.x, rect.min.y),
        rect.max,
        vec2(rect.min.x, rect.max.y),
    ];
    if inner {
        corners.reverse();
    }
    let mut start = corners[3];
    for end in corners {
        let delta = end - start;
        let length = delta.abs().max_element();
        let step = delta / length;
        let mut a = section(start);
        for _ in 0..length as usize {
            start += step;
            let b = section(start);
            for (i, tint) in [SNOW, ICE, ICE * 0.47, SLATE, SURF].into_iter().enumerate() {
                rock.quad(a[i], a[i + 1], b[i + 1], b[i], tint);
            }
            a = b;
        }
    }
}

// Offset radially, not along adjacent face normals: even in a tight cove the
// two sides of each seam meet. The dark recess under the lip catches the eye
// from above; lower down the stone flares into submerged, wave-cut shelves.
fn profile(p: Vec3) -> [Vec3; 10] {
    let out = p.xz().normalize();
    let ridge = (p.x * 1.37 + p.z * 0.75).sin() * (p.z * 1.58 - p.x * 0.45).cos();
    let swell = (p.z * 0.66 + p.x * 0.53).cos();
    let ledge = 0.21 + ridge * 0.09;
    let shelf = 1.03 + swell * 0.46 + ridge * 0.43;
    let joint = (p.x * 2.63 + p.z * 2.17).sin();
    let seam = 0.47 + 0.12 * swell - 0.06 * ridge;
    let point = |d, y| vec3(p.x + out.x * d, y, p.z + out.y * d);
    [
        p,
        point(ledge, p.y - 0.095),
        point(ledge * 0.89, p.y - 0.37 - 0.145 * ridge),
        point(-0.08, p.y - 0.49 - 0.15 * ridge),
        point(0.22 + joint * 0.31, p.y.lerp(SEA, seam - 0.04)),
        point(0.53 + joint * 0.31 + ridge * 0.23, p.y.lerp(SEA, seam)),
        point(
            0.61 + joint * 0.23 + ridge * 0.28,
            p.y.lerp(SEA, seam + 0.044),
        ),
        point(shelf * 0.83, p.y.lerp(SEA, 0.775 + 0.06 * joint)),
        point(shelf, SEA + 0.29 + 0.19 * ridge),
        point(shelf + 0.37, SEA - 0.62),
    ]
}

fn cliff(rock: &mut Surface, u: Vec3, v: Vec3) {
    let a = profile(u);
    let b = profile(v);
    let vein = 0.92 + 0.23 * (u.x * 1.65 - u.z * 1.3).sin();
    let colors = [
        SNOW,
        ICE,
        ICE * 0.57,
        SLATE * vein,
        ICE * (0.59 + 0.22 * vein),
        SLATE * 0.67,
        SLATE * (vein + 0.31),
        SLATE * (1.76 - vein),
        SLATE * 0.55,
    ];
    for (i, color) in colors.into_iter().enumerate() {
        rock.quad(a[i], a[i + 1], b[i + 1], b[i], color);
    }
}

// The inner fan stays under the island. Successive rings follow each inlet,
// fading from glacial shallows to deep water well beyond the camera's fog.
fn ocean(rng: &mut Scatter) -> Surface {
    let shore = &island::map().shore;
    let mut water = Surface::with_capacity(1 + 5 * shore.len(), 9 * shore.len());
    let deep = vec3(0.014, 0.061, 0.133);
    let center = water.weighted_vertex(vec3(0., SEA, 0.), deep, 0.);
    for (distance, color) in [
        (0., vec3(0.031, 0.315, 0.361)),
        (3.2, vec3(0.021, 0.243, 0.302)),
        (8., vec3(0.012, 0.128, 0.203)),
        (18., deep),
        (160., deep),
    ] {
        let base = water.points.len() as u32;
        let count = shore.len() as u32;
        for (i, &p) in shore.iter().enumerate() {
            let q = p + p.normalize() * distance;
            let a = water.weighted_vertex(
                vec3(q.x, SEA, q.y),
                color * rng.range(0.86, 1.14),
                (distance / 8.).min(1.),
            );
            let b = base + (i as u32 + 1) % count;
            if distance == 0. {
                water.indices.extend([center, b, a]);
            } else {
                water
                    .indices
                    .extend([a - count, b - count, b, b, a, a - count]);
            }
        }
    }
    water
}

// Tilted, broken slabs. A broad base and an off-centre crown give the stacks
// a different silhouette from the thin, water-worn plates of drifting ice.
fn slab(mesh: &mut Surface, rng: &mut Scatter, p: Vec2, radius: f32, height: f32, stone: bool) {
    let axis = rng.offset(1.);
    let width = rng.range(0.48, 0.91);
    let top = if stone { rng.range(0.23, 0.67) } else { 0.92 };
    let lean = rng.offset(radius * (1. - top) * 0.65);
    let crown = vec3(p.x + lean.x, SEA + height, p.y + lean.y);
    let slope = rng.range(-0.13, 0.13) * height;
    let count = rng.range(5., 9.) as usize;
    let mut corner = |i: usize| {
        let v = Vec2::from_angle(i as f32 * TAU / count as f32);
        let delta = axis.rotate(v * vec2(1., width)) * rng.range(0.74, 1.12) * radius;
        let base = vec3(p.x + delta.x, SEA - 0.48, p.y + delta.y);
        let cap = crown + vec3(delta.x * top, slope * v.x, delta.y * top);
        let rim = cap.lerp(base, if stone { 0.09 } else { 0.16 });
        [base, rim, cap]
    };
    let first = corner(0);
    let mut a = first;
    for i in 1..=count {
        let b = if i == count { first } else { corner(i) };
        let wall = if stone { SLATE } else { ICE * 0.73 };
        mesh.quad(a[0], a[1], b[1], b[0], wall);
        mesh.quad(a[1], a[2], b[2], b[1], ICE);
        let k = mesh.vertex(crown, SNOW);
        mesh.vertex(b[2], SNOW);
        mesh.vertex(a[2], SNOW);
        mesh.indices.extend([k, k + 1, k + 2]);
        a = b;
    }
}

#[derive(Component)]
pub(super) struct Drift(pub(super) f32);

fn coast(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut powders: ResMut<Assets<Snow>>,
    mut seas: ResMut<Assets<Water>>,
) {
    let map = island::map();
    let mut rng = Scatter(map.seed ^ 0x65a7_1ce5);
    // Budget six cliff strips (9 quads each) and one broken stack per sector.
    let sectors = map.shore.len();
    let mut rock = Surface::with_capacity(304 * sectors, 152 * sectors);
    let snow = snowfield(&mut rng, &mut rock);
    let matte = matte(&mut materials, Color::WHITE);
    commands.spawn((
        Mesh3d(meshes.add(snow.mesh())),
        MeshMaterial3d(powders.add(Snow {
            base: StandardMaterial {
                perceptual_roughness: 0.96,
                ..default()
            },
            extension: Drifts { sunlight: 1. },
        })),
        NotShadowCaster,
    ));
    commands.spawn((
        Mesh3d(meshes.add(ocean(&mut rng).mesh())),
        MeshMaterial3d(seas.add(Water {
            base: StandardMaterial {
                perceptual_roughness: 0.48,
                reflectance: 0.26,
                ..default()
            },
            extension: Tide { storm: 0. },
        })),
        Drift(0.),
        NotShadowCaster,
    ));
    // Roughly one seven-sided floe per sector, split across three tide phases.
    let mut floes: [Surface; 3] =
        std::array::from_fn(|_| Surface::with_capacity(32 * sectors, 16 * sectors));
    for (i, &p) in map.shore.iter().enumerate() {
        // Leave the mooring and the departure lane clear of stacks and floes.
        if p.distance_squared(map.quay()) < 13. * 13. {
            continue;
        }
        let dir = p.normalize();
        // Low, wind-aligned ripples break through the surface as the tide falls.
        let swell = p + dir * rng.range(3.5, 20.);
        let glint = vec3(swell.x, SEA + rng.range(0.01, 0.095), swell.y);
        let along = vec3(1., 0., -0.21) * rng.range(0.25, 1.27);
        let across = vec3(0.017, 0., 0.085);
        let low = Vec3::Y * 0.12;
        rock.quad(
            glint - along - low,
            glint + across,
            glint + along - low,
            glint - across,
            SURF * rng.range(0.45, 0.88),
        );
        // Group broken columns against the cliff rather than repeating a
        // continuous, level rock band around the entire island.
        if rng.range(0., 1.) < 0.46 {
            let height = terrain::height(p) - SEA;
            let width = rng.range(0.93, 1.79);
            let peak = height * rng.range(0.48, 0.88);
            let foot = p + dir * rng.range(0.36, 1.15);
            slab(&mut rock, &mut rng, foot, width, peak, true);
            let debris = foot + dir * width + dir.perp() * rng.range(-1.4, 1.4);
            slab(&mut rock, &mut rng, debris, width * 0.8, peak * 0.39, true);
        }
        if rng.range(0., 1.) < 0.21 {
            let radius = rng.range(0.83, 2.2);
            let center = p + dir * rng.range(1.2, 4.8);
            let peak = radius * rng.range(0.76, 1.88);
            slab(&mut rock, &mut rng, center, radius, peak, true);
        }
        if rng.range(0., 1.) < 0.29 {
            let center = p + dir * rng.range(7.5, 25.);
            let count = rng.range(2., 6.) as usize;
            let ice = &mut floes[i % 3];
            for j in 0..count {
                let radius = rng.range(0.74, 2.45) / (j + 1) as f32;
                let offset = rng.offset(1.3 * j as f32);
                slab(
                    ice,
                    &mut rng,
                    center + offset,
                    radius,
                    0.12 + radius * 0.13,
                    false,
                );
            }
        }
    }
    commands.spawn(object(
        &meshes.add(rock.mesh()),
        &matte,
        Transform::IDENTITY,
    ));
    for (i, ice) in floes.into_iter().enumerate() {
        commands.spawn((
            object(&meshes.add(ice.mesh()), &matte, Transform::IDENTITY),
            Drift(1. + i as f32 * 2.1),
        ));
    }
}

fn tide(time: Res<Time>, mut sheets: Query<(&Drift, &mut Transform)>) {
    let t = time.elapsed_secs();
    let sea = 0.052 * (t * 1.48).sin() + 0.023 * (t * 2.53).cos();
    for (&Drift(phase), mut pose) in &mut sheets {
        pose.translation.y = sea;
        if phase != 0. {
            pose.translation.x = 0.64 * (t * 0.18 + phase).sin();
            pose.translation.z = 0.37 * (t * 0.32 + phase).cos();
            pose.translation.y += 0.046 * (t * 1.56 + phase).cos();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_snow_matches_all_paths_across_cell_boundaries() {
        let paths = [
            (vec2(3.25, -5.), vec2(-2., 1.)),
            (vec2(-4., 3.25), vec2(1., 3.25)),
            (vec2(5., 1.), vec2(5., 4.)),
        ];
        let mut trails = Vec::new();
        for z in -8..=7 {
            row_trails(z as f32, paths, &mut trails);
            for x in -8..=8 {
                for offset in [Vec2::ZERO, vec2(0.75, 0.99), Vec2::Y] {
                    let p = vec2(x as f32, z as f32) + offset;
                    let mut nearest = f32::INFINITY;
                    for (a, b) in paths {
                        let d = b - a;
                        let t = ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
                        nearest = nearest.min(p.distance_squared(a + d * t));
                    }
                    let expected = (1. - nearest.sqrt() * 0.44).max(0.);
                    assert_eq!(packing(p, &trails), expected, "at {p}");
                }
            }
        }
    }
}
