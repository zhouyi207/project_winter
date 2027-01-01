mod cache;
mod cutaway;
mod impact;
mod missions;
mod station;
mod tracks;

use super::*;
use cutaway::{Cover, Harvest, remember};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        cache::plugin,
        impact::plugin,
        cutaway::plugin,
        missions::plugin,
        station::plugin,
        tracks::plugin,
    ))
    .add_systems(Startup, landscape);
}

#[derive(Component)]
struct Cache {
    index: usize,
    ground: f32,
}

fn landscape(
    mut commands: Commands,
    server: Res<AssetServer>,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let map = island::map();
    info!("雪岛种子 WINTER_SEED={}", map.seed);
    let mut rng = Scatter(map.seed ^ 0x2bd5_13aa);
    let snow = matte(&mut materials, Color::srgb_u8(227, 239, 249));
    let contact = |p, x, z| shapes.contact(on_snow(p, -0.003, vec3(x, 1., z), 0.));
    commands.spawn(contact(FIRE, 2.1, 1.9));
    let stone = matte(&mut materials, Color::srgb_u8(72, 83, 95));
    let log = matte(&mut materials, Color::srgb_u8(109, 54, 31));
    for i in 0..9 {
        let angle = i as f32 * TAU / 9.;
        let p = FIRE + Vec2::from_angle(angle) * 0.445;
        commands.spawn(object(
            &shapes.sphere,
            &stone,
            placed(p, 0.075, vec3(0.153, 0.157, 0.185), -angle),
        ));
    }
    for side in [-1., 1.] {
        for layer in 0..2 {
            let angle = 0.36 + layer as f32 * FRAC_PI_2;
            let p = FIRE + Vec2::from_angle(-angle) * (side * 0.17);
            commands.spawn(object(
                &shapes.cube,
                &log,
                placed(p, 0.11 + layer as f32 * 0.14, vec3(0.15, 0.16, 0.8), angle),
            ));
        }
    }
    commands.spawn(contact(BASE, 18., 13.));
    // Loading pit and rollers stay behind as the crawler drives away. The
    // platform, not the moving vehicle, occupies the fixed collision box.
    let steel = matte(&mut materials, Color::srgb_u8(56, 76, 89));
    let track = |paint: &Paint, offset, size| {
        object(
            &shapes.cube,
            paint,
            Transform::from_translation(at(map.car, 0.) + offset).with_scale(size),
        )
    };
    commands.spawn(track(&steel, vec3(0., 0.025, 0.), vec3(3.16, 0.05, 4.92)));
    for side in [-1., 1.] {
        commands.spawn(track(
            &shapes.orange,
            vec3(side * 1.52, 0.064, 0.),
            vec3(0.12, 0.036, 4.9),
        ));
        for rung in -5..=5 {
            commands.spawn(track(
                &log,
                vec3(side, 0.07, rung as f32 * 0.44),
                vec3(0.77, 0.06, 0.25),
            ));
        }
    }
    // Twin rails continue over the southern shelf onto the ice road.
    let mut p = map.car + Vec2::Y * 2.46;
    while p.y < EDGE.y + 10. {
        let a = at(p, 0.034);
        p.y += 1.;
        let b = at(p, 0.034);
        let along = Quat::from_rotation_arc(Vec3::Z, (b - a).normalize());
        for side in [-1., 1.] {
            commands.spawn(object(
                &shapes.cube,
                &stone,
                Transform::from_translation(a.midpoint(b) + Vec3::X * side)
                    .with_rotation(along)
                    .with_scale(vec3(0.58, 0.045, a.distance(b) + 0.01)),
            ));
        }
        if p.y > map.car.y + 9. {
            commands.spawn(object(
                &shapes.cube,
                &snow,
                Transform::from_translation(a.midpoint(b) - Vec3::Y * 0.115)
                    .with_rotation(along)
                    .with_scale(vec3(4., 0.18, a.distance(b) + 0.04)),
            ));
        }
    }
    for p in map.towers {
        commands
            .spawn((
                scene(&server, "fieldkit/relay.glb", placed(p, 0., Vec3::ONE, 0.)),
                Cover::new(p + vec2(0.25, 0.), 1.48, 1.13, 5.8),
            ))
            .observe(remember);
        commands.spawn(contact(p, 6., 5.));
    }
    for (i, p) in map.boxes.into_iter().enumerate() {
        let yaw = rng.range(-0.54, 0.54);
        let pose = placed(p, 0., Vec3::ONE, yaw);
        commands.spawn((
            scene(&server, "fieldkit/cache.glb", pose),
            Cache {
                index: i,
                ground: pose.translation.y,
            },
        ));
        commands.spawn(contact(p, 2.9, 2.1));
    }
    for (index, &p) in map.trees.iter().enumerate() {
        // Species and orientation depend only on the island seed. Vary height
        // without stretching the trunk away from the shared chopping distance.
        let (near, far, radius, base, top) = match rng.range(0., 10.) as u8 {
            0..=3 => (
                "fieldkit/spruce.glb",
                "fieldkit/spruce_far.glb",
                1.7,
                2.7,
                7.16,
            ),
            4..=6 => ("fieldkit/pine.glb", "fieldkit/pine_far.glb", 2.1, 3., 5.95),
            7..=8 => (
                "fieldkit/birch.glb",
                "fieldkit/birch_far.glb",
                2.,
                2.9,
                6.95,
            ),
            _ => ("fieldkit/snag.glb", "fieldkit/snag_far.glb", 1.1, 2.6, 4.43),
        };
        let height = rng.range(0.94, 1.17);
        let model = if height < 1. { far } else { near };
        let pose = placed(p, -0.12, vec3(1., height, 1.), rng.range(0., TAU));
        commands
            .spawn((
                scene(&server, model, pose),
                Cover::crown(p, radius, base * height - 0.12, top * height - 0.12),
                Harvest::new(Target::Tree(index)),
            ))
            .observe(remember);
        commands.spawn(contact(p, 3.6, 3.3));
    }
    const OUTCROPS: [&str; 5] = [
        "fieldkit/basalt.glb",
        "fieldkit/slate.glb",
        "fieldkit/quartz.glb",
        "fieldkit/sandstone.glb",
        "fieldkit/granite.glb",
    ];
    let start = map.seed as usize % OUTCROPS.len();
    for (index, &p) in map.rocks.iter().enumerate() {
        let height = rng.range(0.82, 1.26);
        commands
            .spawn((
                scene(
                    &server,
                    OUTCROPS[(start + index) % OUTCROPS.len()],
                    on_snow(p, -0.13, vec3(1., height, 1.), rng.range(0., TAU)),
                ),
                Cover::outcrop(p, 2. * height),
                Harvest::new(Target::Rock(index)),
            ))
            .observe(remember);
        commands.spawn(contact(p, 5.7, 4.6));
    }
    // Short banks at the windward edge of each object and around the cabin foundation.
    for p in map.trees.iter().copied().chain(map.towers).chain([
        BASE + vec2(-4.65, 2.38),
        BASE + vec2(-3.6, 2.86),
        BASE + vec2(4.8, 2.21),
    ]) {
        for _ in 0..3 {
            let offset = rng.offset(0.76);
            let scale = vec3(
                rng.range(0.55, 1.52),
                rng.range(0.18, 0.46),
                rng.range(0.39, 0.82),
            );
            commands.spawn(object(
                &shapes.sphere,
                &snow,
                on_snow(p + offset, -0.14, scale, rng.range(-0.45, 0.45)),
            ));
        }
    }
}
