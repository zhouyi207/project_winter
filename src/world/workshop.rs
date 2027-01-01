use super::*;
use winter_sim::workshop::{self as shop, Kind, SitePlan};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(PostUpdate, present.in_set(Present));
}

#[derive(Resource)]
struct Models {
    structures: [Handle<Mesh>; Kind::ALL.len()],
    paint: Paint,
}

#[derive(Component)]
struct Patch(usize);

const OAK: Vec3 = vec3(0.32, 0.14, 0.055);
const BARK: Vec3 = vec3(0.104, 0.046, 0.027);
const PINE: Vec3 = vec3(0.62, 0.34, 0.14);
const ROPE: Vec3 = vec3(0.78, 0.58, 0.32);
const IRON: Vec3 = vec3(0.055, 0.089, 0.12);
const STEEL: Vec3 = vec3(0.23, 0.32, 0.37);
const TEAL: Vec3 = vec3(0.036, 0.39, 0.4);
const SNOW: Vec3 = vec3(0.81, 0.9, 0.96);
const RED: Vec3 = vec3(0.75, 0.044, 0.026);
const AMBER: Vec3 = vec3(1., 0.35, 0.024);

// One flat-shaded mesh per model, not a hierarchy of entities per slat.
#[derive(Default)]
struct Model {
    points: Vec<[f32; 3]>,
    colors: Vec<[f32; 4]>,
}

impl Model {
    fn finish(self) -> Mesh {
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
        .with_computed_flat_normals()
    }

    fn block(&mut self, color: Vec3, center: Vec3, size: Vec3) {
        self.tilt(color, center, size, Quat::IDENTITY);
    }

    fn tilt(&mut self, color: Vec3, center: Vec3, size: Vec3, rotation: Quat) {
        let x = rotation * Vec3::X * (size.x * 0.5);
        let y = rotation * Vec3::Y * (size.y * 0.5);
        let z = rotation * Vec3::Z * (size.z * 0.5);
        for (n, u, v) in [(x, y, z), (y, z, x), (z, x, y)] {
            for side in [-1., 1.] {
                let c = center + n * side;
                let u = u * side;
                self.quad(color, c - u - v, c + u - v, c + u + v, c - u + v);
            }
        }
    }

    fn triangle(&mut self, color: Vec3, a: Vec3, b: Vec3, c: Vec3) {
        self.points.extend([a, b, c].map(|p| p.to_array()));
        self.colors.extend([color.extend(1.).to_array(); 3]);
    }

    fn quad(&mut self, color: Vec3, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
        self.points.extend([a, b, c, c, d, a].map(|p| p.to_array()));
        self.colors.extend([color.extend(1.).to_array(); 6]);
    }

    // Rims run counterclockwise looking back down the extrusion axis.
    fn band<const N: usize>(&mut self, color: Vec3, base: &[Vec3; N], top: &[Vec3; N]) {
        for i in 0..N {
            let j = (i + 1) % N;
            self.quad(color, base[i], base[j], top[j], top[i]);
        }
    }

    fn cap<const N: usize>(&mut self, color: Vec3, rim: &[Vec3; N], peak: Vec3) {
        for i in 0..N {
            self.triangle(color, rim[i], rim[(i + 1) % N], peak);
        }
    }

    fn chest(&mut self, base: Vec3) {
        for n in 0..3 {
            self.block(
                if n == 2 { PINE } else { OAK },
                base + Vec3::Y * (0.105 + 0.2 * n as f32),
                vec3(1.12, 0.19, 0.75),
            );
        }
        for side in [-1., 1.] {
            self.block(
                IRON,
                base + vec3(0.41 * side, 0.32, 0.),
                vec3(0.1, 0.64, 0.78),
            );
        }
        self.block(TEAL, base + vec3(0., 0.625, 0.), vec3(0.63, 0.05, 0.75));
        self.block(ROPE, base + vec3(0., 0.423, 0.402), vec3(0.17, 0.17, 0.06));
    }
}

fn bench() -> Mesh {
    let mut m = Model::default();
    for x in [-0.98, 0.98] {
        for z in [-0.37, 0.37] {
            m.block(BARK, vec3(x, 0.38, z), vec3(0.13, 0.94, 0.13));
        }
        m.block(PINE, vec3(x, 1.36, -0.37), vec3(0.086, 1.13, 0.086));
    }
    m.block(OAK, vec3(0., 1.9, -0.37), vec3(2.25, 0.12, 0.13));
    m.block(SNOW, vec3(0., 1.976, -0.37), vec3(2.29, 0.055, 0.15));
    for i in 0..4 {
        let x = 0.1 + 0.19 * i as f32;
        m.block(ROPE, vec3(x, 1.79, -0.37), vec3(0.02, 0.24, 0.02));
        m.block(
            RED * 0.55,
            vec3(x, 1.52, -0.37),
            vec3(0.12, 0.38 - 0.04 * i as f32, 0.09),
        );
    }
    for z in [-0.34, 0., 0.34] {
        m.block(PINE, vec3(0., 0.83, z), vec3(2.25, 0.16, 0.33));
    }
    m.chest(vec3(-0.24, 0., 0.09));
    m.block(TEAL, vec3(0.54, 1.09, 0.15), vec3(0.55, 0.39, 0.3));
    for size in [vec3(0.24, 0.065, 0.03), vec3(0.065, 0.24, 0.03)] {
        m.block(SNOW, vec3(0.54, 1.09, 0.31), size);
    }
    m.block(IRON, vec3(-0.58, 1.15, 0.), vec3(0.6, 0.55, 0.58));
    m.block(STEEL, vec3(-0.58, 1.56, -0.12), vec3(0.23, 0.43, 0.23));
    m.block(AMBER, vec3(-0.58, 1.13, 0.305), vec3(0.43, 0.23, 0.04));
    for dx in [-0.14, 0., 0.14] {
        m.block(IRON, vec3(-0.58 + dx, 1.13, 0.34), vec3(0.033, 0.26, 0.046));
    }
    m.finish()
}

fn patch(kind: Supply) -> Mesh {
    use Supply::*;
    let mut m = Model::default();
    match kind {
        Stone | Ore => outcrop(&mut m, kind == Ore),
        Berry => berry_bush(&mut m),
        Herb => sage(&mut m),
        Wood => woodpile(&mut m),
        Scrap => scrap(&mut m),
        Cloth => cloth(&mut m),
        Leather => hide(&mut m),
        _ => unreachable!(),
    }
    m.finish()
}

fn radial(angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    vec3(c, 0., -s)
}

fn rim<const N: usize>(center: Vec3, radius: f32, rotation: Quat) -> [Vec3; N] {
    std::array::from_fn(|i| center + rotation * radial(TAU * i as f32 / N as f32) * radius)
}

fn outcrop(m: &mut Model, ore: bool) {
    let slate = if ore {
        vec3(0.052, 0.054, 0.08)
    } else {
        vec3(0.125, 0.19, 0.27)
    };
    let seam = if ore {
        vec3(1., 0.53, 0.036)
    } else {
        vec3(0.46, 0.64, 0.75)
    };
    // Split the crown along an offset fault. The vein is part of the surface,
    // not an overlaid stripe that can disappear into a face at oblique angles.
    for (center, size, yaw) in [
        (vec3(-0.16, 0., -0.09), vec3(0.55, 0.58, 0.52), 0.46),
        (vec3(0.39, 0., 0.12), vec3(0.32, 0.41, 0.34), -1.42),
        (vec3(-0.15, 0., 0.43), vec3(0.29, 0.27, 0.26), 2.73),
        (vec3(0.28, 0., -0.47), vec3(0.21, 0.22, 0.18), 1.06),
        (vec3(-0.55, 0., 0.34), vec3(0.13, 0.14, 0.15), -0.85),
    ] {
        let rot = Quat::from_rotation_y(yaw);
        let cut = [
            vec3(-0.94, 0.49, 0.2),
            vec3(-0.35, 0.86, 0.84),
            vec3(0.58, 0.51, 0.65),
            vec3(0.94, 0.46, -0.1),
            vec3(0.12, 1., -0.73),
            vec3(-0.69, 0.72, -0.53),
        ];
        let foot =
            cut.map(|p| center + rot * vec3(p.x * size.x * 1.06, -0.07, p.z * size.z * 1.06));
        let top = cut.map(|p| center + rot * (size * p));
        m.band(slate * 0.72, &foot, &top);
        let [a, b, c, d, e, f] = top;
        let lip = b.lerp(c, 0.19);
        let edge = e.lerp(d, 0.16);
        m.triangle(slate * 1.4, a, b, e);
        m.triangle(slate, a, e, f);
        m.quad(seam, b, lip, edge, e);
        m.triangle(slate * 0.83, lip, c, d);
        m.triangle(slate * 1.1, lip, d, edge);
        if !ore {
            let frost = f + Vec3::Y * 0.018;
            let left = a.lerp(f, 0.38);
            let right = e.lerp(f, 0.42);
            m.triangle(SNOW, left, right, frost);
            m.triangle(SNOW, left, frost, foot[5].lerp(f, 0.64));
            m.triangle(SNOW, frost, right, foot[5].lerp(f, 0.64));
        }
    }
    if ore {
        for (start, tip, radius) in [
            (vec3(-0.12, 0.22, -0.09), vec3(-0.35, 0.92, -0.35), 0.157),
            (vec3(0.08, 0.18, -0.06), vec3(0.49, 0.66, -0.23), 0.126),
            (vec3(0., 0.21, 0.09), vec3(-0.09, 0.69, 0.46), 0.119),
        ] {
            let rot = Quat::from_rotation_arc(Vec3::Y, (tip - start).normalize());
            let root = rim::<5>(start, radius, rot);
            let shoulder = rim(start.lerp(tip, 0.73), radius * 0.86, rot);
            m.band(vec3(0.92, 0.32, 0.016), &root, &shoulder);
            m.cap(vec3(1., 0.76, 0.13), &shoulder, tip);
        }
    }
}

fn stem(m: &mut Model, color: Vec3, a: Vec3, b: Vec3, radius: f32) {
    let turn = Quat::from_rotation_arc(Vec3::Y, (b - a).normalize());
    m.band(
        color,
        &rim::<5>(a, radius, turn),
        &rim(b, radius * 0.64, turn),
    );
}

fn leaf(m: &mut Model, color: Vec3, root: Vec3, tip: Vec3, width: f32) {
    let mid = root.lerp(tip, 0.53);
    let side = (tip - root).cross(Vec3::Y).normalize() * width;
    let blade = [root, mid + side, tip, mid - side];
    m.cap(color, &blade, mid + Vec3::Y * (width * 0.6));
    m.quad(color * 0.55, root, mid - side, tip, mid + side);
}

fn bud(m: &mut Model, color: Vec3, center: Vec3, r: f32) {
    let mut belt = rim::<6>(center, r, Quat::IDENTITY);
    let crown = rim(center + Vec3::Y * (r * 0.73), r * 0.68, Quat::IDENTITY);
    m.band(color, &belt, &crown);
    m.cap(color * 1.16, &crown, center + Vec3::Y * r);
    belt.reverse();
    m.cap(color * 0.62, &belt, center - Vec3::Y * r);
}

fn berry_bush(m: &mut Model) {
    let evergreen = vec3(0.023, 0.19, 0.105);
    let scarlet = vec3(0.94, 0.012, 0.024);
    for (yaw, spread, height) in [
        (0.1, 0.44, 0.62),
        (1.49, 0.37, 0.85),
        (2.57, 0.48, 0.55),
        (3.85, 0.42, 0.78),
        (5.21, 0.43, 0.51),
    ] {
        let out = radial(yaw);
        let side = out.cross(Vec3::Y);
        let fork = out * 0.19 + Vec3::Y * (height * 0.47);
        let fruit = out * spread + Vec3::Y * height;
        let spur = fork + side * 0.27 + out * 0.08 + Vec3::Y * 0.19;
        stem(m, BARK, out * 0.07 - Vec3::Y * 0.04, fork, 0.067);
        stem(m, OAK * 0.62, fork, fruit, 0.048);
        stem(m, BARK, fork, spur, 0.038);
        leaf(m, evergreen, fork, spur + side * 0.17, 0.112);
        leaf(
            m,
            evergreen * 1.6,
            fork,
            fork + out * 0.43 - side * 0.22,
            0.14,
        );
        leaf(
            m,
            evergreen,
            fork.lerp(fruit, 0.58),
            fruit + out * 0.23 - side * 0.13,
            0.105,
        );
        bud(m, scarlet, fruit, 0.128);
        bud(
            m,
            scarlet * 0.76,
            fruit - side * 0.16 - Vec3::Y * 0.078,
            0.099,
        );
        bud(m, scarlet, spur, 0.1);
    }
}

fn sage(m: &mut Model) {
    let sage = vec3(0.09, 0.38, 0.145);
    for i in 0..13 {
        let inner = i >= 8;
        let dir = radial(i as f32 * 2.4);
        let reach = if inner {
            0.4
        } else {
            0.73 - 0.048 * (i % 3) as f32
        };
        let rise = if inner {
            0.48
        } else {
            0.18 + 0.1 * (i % 2) as f32
        };
        let color = if inner { vec3(0.32, 0.61, 0.17) } else { sage };
        leaf(m, color, Vec3::ZERO, dir * reach + Vec3::Y * rise, 0.157);
    }
    for head in [
        vec3(0.24, 0.58, 0.12),
        vec3(-0.21, 0.68, 0.16),
        vec3(-0.05, 0.79, -0.24),
    ] {
        stem(m, sage, Vec3::ZERO, head, 0.034);
        let mut petals = rim::<10>(head, 0.151, Quat::IDENTITY);
        for p in petals.iter_mut().step_by(2) {
            *p = p.lerp(head, 0.4) - Vec3::Y * 0.035;
        }
        let pollen = rim(head + Vec3::Y * 0.023, 0.055, Quat::IDENTITY);
        m.band(vec3(1., 0.78, 0.038), &petals, &pollen);
        m.cap(AMBER, &pollen, head + Vec3::Y * 0.063);
        petals.reverse();
        m.cap(vec3(0.72, 0.4, 0.018), &petals, head - Vec3::Y * 0.078);
    }
}

fn woodpile(m: &mut Model) {
    // A rooted stump with two fresh lengths of cordwood and a snapped fork.
    for (a, b, r) in [
        (vec3(-0.32, -0.06, -0.08), vec3(-0.29, 0.49, -0.1), 0.328),
        (vec3(-0.34, 0.13, 0.46), vec3(0.52, 0.17, 0.19), 0.166),
        (vec3(0.44, 0.11, -0.47), vec3(0.14, 0.45, 0.5), 0.15),
        (vec3(-0.43, 0.21, -0.19), vec3(-0.53, 0.38, -0.43), 0.1),
    ] {
        let axis = (b - a).normalize();
        let rot = Quat::from_rotation_arc(Vec3::Y, axis);
        let mut base = rim::<9>(a, r * 1.06, rot);
        let top = rim(b, r, rot);
        for i in 0..9 {
            let j = (i + 1) % 9;
            let bark = [OAK, BARK, OAK * 0.68][i % 3];
            m.quad(bark, base[i], base[j], top[j], top[i]);
        }
        base.reverse();
        for (cut, center, normal) in [(base, a, -axis), (top, b, axis)] {
            let sap = cut.map(|p| center.lerp(p, 0.83) + normal * 0.009);
            let heart = sap.map(|p| center.lerp(p, 0.63));
            m.band(BARK, &cut, &sap);
            m.band(ROPE, &sap, &heart);
            m.cap(PINE, &heart, center);
        }
    }
}

// A continuous thick fold running along +Z, with the selvages or sheared
// metal edges following the same profile as the face.
fn fold(m: &mut Model, color: Vec3, path: &[Vec3], width: f32, thickness: f32) {
    let x = Vec3::X * (width * 0.5);
    let h = Vec3::Y * thickness;
    let section = |p: Vec3| [p - x, p - x - h, p + x - h, p + x];
    let mut last = section(path[0]);
    m.quad(color, last[3], last[2], last[1], last[0]);
    for &p in &path[1..] {
        let next = section(p);
        m.band(color, &last, &next);
        last = next;
    }
    m.quad(color, last[0], last[1], last[2], last[3]);
}

fn scrap(m: &mut Model) {
    let rust = vec3(0.48, 0.115, 0.043);
    let buckled = [
        vec3(-0.06, 0.1, -0.53),
        vec3(-0.04, 0.34, -0.32),
        vec3(-0.08, 0.12, -0.08),
        vec3(0.04, 0.09, 0.34),
    ];
    fold(m, STEEL, &buckled, 0.94, 0.086);
    for dx in [-0.37, -0.19, 0.19, 0.37] {
        fold(
            m,
            IRON,
            &buckled.map(|p| p + vec3(dx, 0.036, 0.)),
            0.064,
            0.04,
        );
    }
    let elbow = vec3(-0.44, 0.16, 0.35);
    bud(m, rust, elbow, 0.139);
    for end in [vec3(-0.55, 0.43, -0.23), vec3(0.19, 0.13, 0.55)] {
        let rot = Quat::from_rotation_arc(Vec3::Y, (end - elbow).normalize());
        let lip = rim::<8>(end, 0.104, rot);
        m.band(rust, &rim(elbow, 0.11, rot), &lip);
        let bore = rim(end, 0.072, rot);
        m.band(STEEL * 1.6, &lip, &bore);
        m.cap(IRON * 0.32, &bore, end.lerp(elbow, 0.14));
    }
    let center = vec3(0.21, 0.32, 0.12);
    let tilt = Quat::from_rotation_x(0.34);
    let up = tilt * Vec3::Y;
    let outer = rim::<16>(center, 0.277, tilt);
    let inner = rim(center, 0.129, tilt);
    let base = outer.map(|p| p - up * 0.108);
    let bore = inner.map(|p| p - up * 0.108);
    m.band(IRON, &base, &outer);
    m.band(STEEL * 1.82, &outer, &inner);
    m.band(IRON, &inner, &bore);
    m.band(STEEL, &bore, &base);
    for i in 0..8 {
        let turn = tilt * Quat::from_rotation_y(i as f32 * TAU / 8.);
        m.tilt(
            STEEL * 1.56,
            center + turn * vec3(0.309, -0.054, 0.),
            vec3(0.119, 0.106, 0.118),
            turn,
        );
    }
}

fn cloth(m: &mut Model) {
    let scarf = [
        vec3(0., 0.08, -0.51),
        vec3(-0.04, 0.2, -0.22),
        vec3(0., 0.15, 0.06),
        vec3(0.08, 0.22, 0.24),
        vec3(0.03, 0.073, 0.48),
    ];
    fold(m, TEAL, &scarf, 0.86, 0.096);
    for x in [-0.34, 0.34] {
        fold(
            m,
            SNOW,
            &scarf.map(|p| p + vec3(x, 0.012, 0.)),
            0.072,
            0.024,
        );
    }
    for i in 0..9 {
        let x = -0.35 + 0.094 * i as f32;
        let len = 0.12 + 0.04 * (i % 2) as f32;
        m.block(
            if i % 4 == 0 { SNOW } else { TEAL },
            vec3(x, 0.044, 0.47 + len * 0.5),
            vec3(0.064, 0.05, len),
        );
    }
    let roll = |x, r| rim::<10>(vec3(x, 0.357, -0.18), r, Quat::from_rotation_z(-FRAC_PI_2));
    let mut left = roll(-0.54, 0.208);
    let right = roll(0.54, 0.208);
    m.band(TEAL * 1.42, &left, &right);
    left.reverse();
    for (end, x) in [(left, -0.54), (right, 0.54)] {
        let core = vec3(x, 0.357, -0.18);
        let lining = end.map(|p| p.lerp(core, 0.28));
        m.band(SNOW, &end, &lining);
        m.cap(TEAL * 0.46, &lining, core);
    }
    for x in [-0.31, 0.31] {
        m.band(ROPE, &roll(x - 0.052, 0.218), &roll(x + 0.052, 0.218));
    }
}

fn hide(m: &mut Model) {
    // Pinched flanks, splayed paws and a short neck on a tawny pelt.
    let edge = [
        vec3(-0.18, 0.09, -0.65),
        vec3(-0.21, 0.12, -0.42),
        vec3(-0.56, 0.09, -0.51),
        vec3(-0.65, 0.07, -0.34),
        vec3(-0.35, 0.16, -0.13),
        vec3(-0.32, 0.12, 0.14),
        vec3(-0.63, 0.07, 0.36),
        vec3(-0.51, 0.09, 0.53),
        vec3(-0.23, 0.13, 0.42),
        vec3(0., 0.08, 0.62),
        vec3(0.23, 0.1, 0.43),
        vec3(0.53, 0.07, 0.54),
        vec3(0.63, 0.1, 0.36),
        vec3(0.32, 0.13, 0.14),
        vec3(0.35, 0.11, -0.13),
        vec3(0.65, 0.07, -0.34),
        vec3(0.56, 0.09, -0.51),
        vec3(0.21, 0.13, -0.42),
        vec3(0.18, 0.07, -0.65),
    ];
    let ridge = vec3(0., 0.32, 0.);
    let fur = edge.map(|p| p.lerp(ridge, 0.16));
    let saddle = edge.map(|p| p * vec3(0.52, 1., 0.64) + Vec3::Y * 0.096);
    m.band(BARK, &edge.map(|p| p - Vec3::Y * 0.12), &edge);
    m.band(ROPE, &edge, &fur);
    m.band(vec3(0.52, 0.19, 0.06), &fur, &saddle);
    m.cap(OAK * 0.82, &saddle, ridge);
}

fn structure(kind: Kind) -> Mesh {
    let mut m = Model::default();
    match kind {
        Kind::Tent => {
            for side in [-1., 1.] {
                let tilt = Quat::from_rotation_z(side * 0.66);
                m.tilt(
                    TEAL,
                    vec3(0.62 * side, 0.77, 0.),
                    vec3(0.065, 2.06, 2.4),
                    tilt,
                );
                for end in [-1.18, 1.18] {
                    m.tilt(
                        AMBER,
                        vec3(0.62 * side, 0.77, end),
                        vec3(0.096, 2.11, 0.1),
                        tilt,
                    );
                }
                m.block(OAK, vec3(0., 0.75, 1.16 * side), vec3(0.09, 1.72, 0.09));
            }
            m.block(SNOW, vec3(0., 1.6, 0.), vec3(0.19, 0.12, 2.58));
            m.block(ROPE, vec3(0., 0.046, 0.), vec3(1.85, 0.063, 2.24));
        }
        Kind::Barricade | Kind::Windbreak => {
            for x in [-1.15, 1.15] {
                m.block(BARK, vec3(x, 0.59, 0.), vec3(0.16, 1.46, 0.18));
                m.block(SNOW, vec3(x, 1.35, 0.), vec3(0.2, 0.084, 0.23));
            }
            if kind == Kind::Barricade {
                for side in [-1., 1.] {
                    let rot = Quat::from_rotation_z(0.29 * side);
                    let c = vec3(0., 0.72, 0.15 * side);
                    m.tilt(PINE, c, vec3(2.8, 0.24, 0.11), rot);
                    for n in -2..=2 {
                        m.tilt(
                            RED,
                            c + rot * Vec3::X * (0.57 * n as f32),
                            vec3(0.25, 0.25, 0.125),
                            rot,
                        );
                    }
                }
            } else {
                m.block(TEAL, vec3(0., 0.62, 0.), vec3(2.23, 1.19, 0.11));
                for y in [0.18, 1.16] {
                    m.block(ROPE, vec3(0., y, 0.), vec3(2.59, 0.065, 0.14));
                }
            }
        }
        Kind::Sign => {
            m.block(OAK, vec3(0., 0.67, 0.), vec3(0.12, 1.51, 0.12));
            m.block(TEAL, vec3(0., 1.46, 0.), vec3(0.3, 0.14, 1.04));
            for side in [-1., 1.] {
                m.tilt(
                    AMBER,
                    vec3(0.18 * side, 1.48, 0.37),
                    vec3(0.16, 0.2, 0.65),
                    Quat::from_rotation_y(-0.72 * side),
                );
            }
        }
        Kind::TorchStand => {
            for n in 0..3 {
                let turn = Quat::from_rotation_y(TAU * n as f32 / 3.);
                m.tilt(
                    OAK,
                    turn * vec3(0.12, 0.64, 0.),
                    vec3(0.084, 1.61, 0.084),
                    turn * Quat::from_rotation_z(0.3),
                );
            }
            m.block(IRON, vec3(0., 1.31, 0.), vec3(0.38, 0.27, 0.38));
            for n in 0..3 {
                m.tilt(
                    if n == 2 { ROPE } else { AMBER },
                    vec3(0., 1.5 + 0.13 * n as f32, 0.),
                    Vec3::splat(0.32 - n as f32 * 0.09),
                    Quat::from_rotation_z(0.67),
                );
            }
        }
        Kind::Chest => m.chest(Vec3::ZERO),
        Kind::Bridge => {
            for side in [-1., 1.] {
                m.block(BARK, vec3(side * 0.58, 0.02, 0.), vec3(0.16, 0.16, 4.4));
                for z in [-1.92, 1.92] {
                    m.block(OAK, vec3(side * 0.71, 0.27, z), vec3(0.14, 0.77, 0.14));
                }
                m.block(ROPE, vec3(side * 0.71, 0.52, 0.), vec3(0.048, 0.052, 3.88));
            }
            for n in 0..14 {
                m.block(
                    if n % 3 == 0 { OAK } else { PINE },
                    vec3(0., 0.111, (n as f32 - 6.5) * 4.4 / 14.),
                    vec3(1.53, 0.083, 0.29),
                );
            }
        }
    }
    m.finish()
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let paint = matte(&mut materials, Color::WHITE);
    let bench = meshes.add(bench());
    for pos in shop::benches() {
        commands.spawn(object(&bench, &paint, placed(pos, 0., Vec3::ONE, 0.)));
    }
    let mut patches = Vec::with_capacity(8);
    for (i, node) in shop::nodes().iter().enumerate() {
        let mesh = if let Some((_, mesh)) = patches.iter().find(|(kind, _)| *kind == node.kind) {
            mesh
        } else {
            patches.push((node.kind, meshes.add(patch(node.kind))));
            &patches.last().unwrap().1
        };
        commands.spawn((
            Patch(i),
            object(
                mesh,
                &paint,
                on_snow(node.pos, 0., Vec3::ONE, i as f32 * 2.4),
            ),
        ));
    }
    commands.insert_resource(Models {
        structures: Kind::ALL.map(|kind| meshes.add(structure(kind))),
        paint,
    });
}

#[derive(Default)]
struct Camp([Option<(SitePlan, Entity)>; shop::LIMIT]);

fn present(
    mut commands: Commands,
    game: Res<Game>,
    models: Res<Models>,
    mut patches: Query<(&Patch, &mut Visibility)>,
    mut camp: Local<Camp>,
) {
    let lobby = game.phase == Phase::Lobby;
    for (patch, mut vis) in &mut patches {
        vis.set_if_neq(if !lobby && game.workshop.ripe(patch.0) {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    for (old, building) in camp.0.iter_mut().zip(&game.workshop.buildings) {
        // The complete visual key is pose + kind; timers and stock never
        // rebuild geometry, and skipped snapshots can replace the same slot.
        let site = if lobby {
            None
        } else {
            building.map(|b| b.site)
        };
        if old.map(|pair| pair.0) == site {
            continue;
        }
        if let Some((_, entity)) = old.take() {
            commands.entity(entity).despawn();
        }
        let Some(site) = site else {
            continue;
        };
        let mesh = &models.structures[site.kind as usize];
        let mut entity = commands.spawn(object(
            mesh,
            &models.paint,
            on_snow(site.pos, 0., Vec3::ONE, site.yaw()),
        ));
        if site.kind == Kind::TorchStand {
            entity.with_child((
                PointLight {
                    color: Color::srgb_u8(255, 148, 52),
                    intensity: 145_000.,
                    range: winter_sim::workshop::STAND_RADIUS + 1.2,
                    radius: 0.15,
                    ..default()
                },
                Transform::from_xyz(0., 1.92, 0.),
            ));
        }
        *old = Some((site, entity.id()));
    }
}
