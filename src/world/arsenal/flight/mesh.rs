use super::*;

// Vertex colours are linear. All of these meshes share the same unlit paints;
// the high values at the flash and tracer cores are intentional.
type Tint = [f32; 4];
const IVORY: Tint = [1.9, 1.55, 0.88, 1.];
const AMBER: Tint = [1.6, 0.55, 0.035, 1.];
const ORANGE: Tint = [1., 0.116, 0.014, 1.];
const INK: Tint = [0.017, 0.04, 0.059, 1.];
const STEEL: Tint = [0.19, 0.33, 0.42, 1.];
const FROST: Tint = [0.78, 0.93, 1., 1.];

#[derive(Default)]
struct Facets {
    vertices: Vec<[f32; 3]>,
    tints: Vec<Tint>,
}

impl Facets {
    fn face(&mut self, points: [Vec3; 3], colors: [Tint; 3]) {
        self.vertices.extend(points.map(|p| p.to_array()));
        self.tints.extend(colors);
    }

    fn finish(self) -> Mesh {
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.vertices)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.tints);
        mesh.compute_flat_normals();
        mesh
    }

    // A faceted spindle with the widest cross-section at `waist`.
    fn shard(&mut self, a: Vec3, b: Vec3, waist: f32, width: f32, colors: [Tint; 3]) {
        let axis = (b - a).normalize();
        let u = axis.any_orthonormal_vector() * width;
        let v = axis.cross(u);
        let middle = a.lerp(b, waist);
        for (p, q) in [(u, v), (v, -u), (-u, -v), (-v, u)] {
            self.face(
                [a, middle + q, middle + p],
                [colors[0], colors[1], colors[1]],
            );
            self.face(
                [middle + p, middle + q, b],
                [colors[1], colors[1], colors[2]],
            );
        }
    }
}

// Tip at the origin, fletching aft. The two-tone spine and swept vanes stay
// readable edge-on when the player rotates the orthographic camera.
pub(super) fn arrow() -> Mesh {
    let mut m = Facets::default();
    for (start, end, radius, color) in [
        (-1., -0.94, 0.038, AMBER),
        (-0.94, -0.28, 0.029, [0.36, 0.135, 0.035, 1.]),
        (-0.28, -0.23, 0.039, INK),
        (-0.23, -0.18, 0.039, AMBER),
        (-0.18, -0.12, 0.034, STEEL),
    ] {
        for i in 0..6 {
            let edge = |n: usize| Vec2::from_angle(n as f32 * TAU / 6.) * radius;
            let (a, b) = (edge(i), edge(i + 1));
            let tint = if i < 3 { color } else { INK };
            m.face([a.extend(start), b.extend(start), a.extend(end)], [tint; 3]);
            m.face([a.extend(end), b.extend(start), b.extend(end)], [tint; 3]);
        }
    }
    let base = Vec3::NEG_Z * 0.125;
    for (i, wing) in [Vec3::X, Vec3::Y, Vec3::NEG_X, Vec3::NEG_Y]
        .into_iter()
        .enumerate()
    {
        let ridge = wing * 0.099 - Vec3::Z * 0.205;
        let bevel = (wing + Vec3::Z.cross(wing)) * 0.034 + base;
        let edge = if i % 2 == 0 { FROST } else { STEEL };
        let next = Vec3::Z.cross(wing) * 0.099 - Vec3::Z * 0.205;
        for corner in [ridge, next] {
            m.face([corner, bevel, Vec3::ZERO], [INK, edge, INK]);
            m.face([corner, bevel, base], [INK; 3]);
        }
        let feather = if i == 1 { FROST } else { ORANGE };
        let p = |z: f32, width: f32| Vec3::Z * z + wing * width;
        m.face(
            [p(-0.87, 0.), p(-0.965, 0.11), p(-0.81, 0.094)],
            [INK, feather, feather],
        );
        m.face(
            [p(-0.87, 0.), p(-0.81, 0.094), p(-0.65, 0.)],
            [feather, feather, AMBER],
        );
        m.face(
            [p(-0.9, 0.), p(-0.995, 0.11), p(-0.965, 0.11)],
            [INK, FROST, FROST],
        );
    }
    m.finish()
}

// The ribbon faces the lens around its longitudinal axis. A dark rim under
// the hot core gives the streak an edge even against full daylight snow.
pub(super) fn ribbon(hot: bool) -> Mesh {
    let mut m = Facets::default();
    let (core, rim, tail) = if hot {
        (IVORY, [0.85, 0.104, 0.008, 0.92], [0.61, 0.086, 0.01, 0.])
    } else {
        (FROST, [0.096, 0.28, 0.4, 0.42], [0.18, 0.38, 0.47, 0.])
    };
    for side in [-1., 1.] {
        let center = Vec3::NEG_Z * 0.12;
        let inner = center + Vec3::X * side * 0.016;
        let outer = center + Vec3::X * side * 0.052;
        for (point, color) in [(Vec3::ZERO, core), (Vec3::NEG_Z, tail)] {
            m.face([point, center, inner], [color, core, core]);
            m.face([point, inner, outer], [color, core, rim]);
        }
    }
    m.finish()
}

pub(super) fn flash() -> Mesh {
    let mut m = Facets::default();
    m.shard(
        Vec3::ZERO,
        Vec3::Z * 0.79,
        0.26,
        0.145,
        [AMBER, IVORY, ORANGE],
    );
    for i in 0..7 {
        let a = TAU * i as f32 / 7.;
        let spoke = Vec2::from_angle(a) * (0.22 + 0.09 * (3. * a).cos());
        m.shard(
            Vec3::Z * 0.05,
            spoke.extend(0.29 + spoke.x * 0.56),
            0.4,
            0.066,
            [IVORY, AMBER, ORANGE],
        );
    }
    m.finish()
}

pub(super) fn smoke() -> Mesh {
    let mut m = Facets::default();
    let mist = [0.63, 0.74, 0.81, 0.];
    for (x, y, radius, tint) in [
        (0., -0.16, 1.05, [0.09, 0.12, 0.16, 0.58]),
        (-0.52, 0.24, 0.85, [0.25, 0.31, 0.37, 0.43]),
        (0.55, 0.4, 0.68, [0.38, 0.45, 0.52, 0.48]),
        (-0.12, 0.97, 0.56, [0.49, 0.58, 0.65, 0.34]),
    ] {
        let center = vec3(x, y, 0.);
        let rim = |i: usize| center + Vec2::from_angle(i as f32 * TAU / 9.).extend(0.) * radius;
        for i in 0..9 {
            m.face([center, rim(i), rim(i + 1)], [tint, mist, mist]);
        }
    }
    m.finish()
}

pub(super) fn burst(kind: Part) -> Mesh {
    let mut m = Facets::default();
    for i in 0..13 {
        let n = i as f32;
        let a = n * 2.4;
        let radius = 0.46 + 0.22 * (n * 7.).cos();
        let (ray, width, tint) = match kind {
            Part::Hit => (
                vec3(a.cos(), a.sin(), 0.45 * (a * 4.).sin()) * radius,
                0.049,
                [[0.29, 0.008, 0.012, 1.], [0.88, 0.023, 0.012, 1.], ORANGE],
            ),
            Part::Block => (
                vec3(a.cos(), a.sin(), -0.82 * (a * 3.).sin().abs()) * radius,
                0.028,
                [ORANGE, AMBER, IVORY],
            ),
            Part::Snow => (
                vec3(a.cos(), 0.34 + (a * 3.).cos().abs(), a.sin()) * radius,
                0.066,
                [INK, STEEL, FROST],
            ),
            _ => unreachable!(),
        };
        let start = if i % 3 == 0 { 0.64 } else { 0.12 };
        m.shard(ray * start, ray, 0.28, width, tint);
    }
    m.finish()
}
