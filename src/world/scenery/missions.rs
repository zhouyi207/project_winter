use super::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, sites)
        .add_systems(PostUpdate, progress.in_set(Present));
}

#[derive(Component)]
struct Span;

#[derive(Component)]
struct Beacon(Site);

#[derive(Component)]
struct Segment(Site, u16);

const AMBER: Color = Color::srgb_u8(255, 151, 32);
const GREEN: Color = Color::srgb_u8(56, 248, 187);
const RED: Color = Color::srgb_u8(255, 67, 45);

#[derive(Resource)]
struct Lamps {
    off: Paint,
    waiting: Paint,
    running: Paint,
    blocked: Paint,
}

fn sites(
    mut commands: Commands,
    server: Res<AssetServer>,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let map = island::map();
    let [generator, radio] = map.machinery();
    let strip = map.airstrip();
    for (base, model, yaw, height) in [
        (generator, "fieldkit/generator.glb", 0., 2.8),
        (radio, "fieldkit/transmitter.glb", 0., 3.5),
    ] {
        let p = base.center();
        let half = base.half_size();
        commands
            .spawn((
                scene(&server, model, placed(p, 0., Vec3::ONE, yaw)),
                Cover::new(p, half.x, half.y, height),
            ))
            .observe(remember);
        commands.spawn(shapes.contact(placed(
            p,
            -0.003,
            vec3((half.x * 3.4).min(strip.width()), 1., half.y * 3.4),
            0.,
        )));
    }

    let timber = matte(&mut materials, Color::srgb_u8(124, 77, 51));
    let pine = matte(&mut materials, Color::srgb_u8(177, 121, 72));
    let steel = matte(&mut materials, Color::srgb_u8(50, 69, 78));
    let white = matte(&mut materials, Color::srgb_u8(235, 239, 221));
    let lamps = Lamps {
        off: luminous(&mut materials, Color::srgb_u8(24, 43, 52)),
        waiting: luminous(&mut materials, AMBER),
        running: luminous(&mut materials, GREEN),
        blocked: luminous(&mut materials, RED),
    };
    let block = |paint: &Paint, center, size| {
        object(
            &shapes.cube,
            paint,
            Transform::from_translation(center).with_scale(size),
        )
    };

    // Fixed abutments frame the gap. Only the planks, stringers and rails
    // share the repairable parent, so a rematch reopens the entire span.
    let gate = island::bridge_gate();
    let deck = at(gate.center(), 0.);
    let half = gate.half_size();
    let span = commands
        .spawn((Span, Transform::IDENTITY, Visibility::Hidden))
        .id();
    for side in [-1., 1.] {
        let x = half.x * side;
        for end in [-half.y, half.y] {
            let p = deck + vec3(x, 0., end);
            commands.spawn(block(&timber, p - Vec3::Y * 0.66, vec3(0.27, 3.38, 0.27)));
            commands.spawn(block(&white, p + Vec3::Y * 0.87, vec3(0.29, 0.17, 0.29)));
        }
        commands.spawn((
            ChildOf(span),
            block(
                &timber,
                deck + vec3(x * 0.74, -0.23, 0.),
                vec3(0.28, 0.29, gate.height() + 0.4),
            ),
        ));
        for y in [0.41, 0.85] {
            commands.spawn((
                ChildOf(span),
                block(
                    &steel,
                    deck + vec3(x, y, 0.),
                    vec3(0.065, 0.065, gate.height()),
                ),
            ));
        }
    }
    for i in 0..16 {
        let step = gate.height() / 16.;
        let p = deck + Vec3::Z * ((i as f32 + 0.5) * step - half.y);
        let wood = if i % 3 == 0 { &timber } else { &pine };
        commands.spawn((
            ChildOf(span),
            block(
                wood,
                p - Vec3::Y * 0.05,
                vec3(gate.width(), 0.13, step - 0.015),
            ),
        ));
    }

    // The maintenance cradle marks the fixed footprint even between flights.
    let center = at(strip.center(), 0.);
    for (offset, size) in [(0., vec3(1.6, 0.09, 7.5)), (-0.65, vec3(9.6, 0.09, 1.72))] {
        commands.spawn(block(&steel, center + vec3(0., 0.035, offset), size));
        for side in [-1., 1.] {
            commands.spawn(block(
                &shapes.orange,
                center + vec3(side * (size.x * 0.5 - 0.06), 0.086, offset),
                vec3(0.12, 0.024, size.z),
            ));
        }
    }
    // Threshold bars, paired edge lights and a dashed centreline in the snow.
    for side in [-1., 1.] {
        for z in [-7., -3.5, 0., 3.5, 7.] {
            let p = center + vec3(side * 5.42, 0., z);
            commands.spawn(block(&steel, p + 0.05 * Vec3::Y, vec3(0.33, 0.12, 0.33)));
            commands.spawn(block(&shapes.gold, p + 0.15 * Vec3::Y, vec3(0.2, 0.1, 0.2)));
        }
        for i in 0..4 {
            let x = side * (2.1 + i as f32 * 0.77);
            for z in [-6.6, 6.6] {
                commands.spawn(block(
                    &white,
                    center + vec3(x, 0., z),
                    vec3(0.42, 0.02, 1.85),
                ));
            }
        }
        for i in 0..3 {
            commands.spawn(block(
                &white,
                center + vec3(0., 0., side * (4.25 + i as f32 * 1.47)),
                vec3(0.2, 0.02, 0.82),
            ));
        }
    }

    // Shore control point above a low floating launch. The lower landing is
    // beyond the cliff collider; descend by ladder as part of boarding.
    let quay = at(map.quay(), 0.);
    let pier = vec3(quay.x - 2.35, coast::SEA + 0.62, quay.z);
    for i in 0..17 {
        let p = pier + Vec3::Z * ((i as f32 - 8.) * 0.34);
        let wood = if i % 2 == 0 { &timber } else { &pine };
        commands.spawn(block(wood, p, vec3(1.42, 0.16, 0.33)));
    }
    for side in [-1., 1.] {
        for x in [-0.5, 0.5] {
            let post = pier + vec3(x, -0.24, side * 2.66);
            commands.spawn(block(&timber, post, vec3(0.25, 2.1, 0.25)));
            commands.spawn(block(&white, post + Vec3::Y * 0.95, vec3(0.26, 0.18, 0.26)));
        }
        let p = quay + vec3(0., 0., side * 1.33);
        commands.spawn(block(&timber, p + Vec3::Y * 0.31, vec3(0.25, 1.62, 0.25)));
        commands.spawn(block(&steel, p + Vec3::Y * 0.8, vec3(0.28, 0.13, 0.28)));
    }
    for i in 0..10 {
        let p = quay + vec3(1.8 - 0.4 * i as f32, -0.06, 0.);
        commands.spawn(block(&timber, p, vec3(0.39, 0.16, 2.6)));
    }
    let drop = quay.y - pier.y;
    for z in [-0.52, 0.52] {
        commands.spawn(block(
            &steel,
            quay + vec3(-2.1, 0.35 - drop * 0.5, z),
            vec3(0.09, drop + 0.7, 0.09),
        ));
    }
    for i in 0..7 {
        let rung = quay + vec3(-2.1, -(i as f32) * drop / 7., 0.);
        commands.spawn(block(&pine, rung, vec3(0.15, 0.09, 1.1)));
    }

    // Service panels face the operator. One segment per delivered item;
    // the radio substitutes a signal-strength meter for the material slots.
    for (site, p, height) in [
        (Site::Generator, generator.max, 2.38),
        (Site::Radio, radio.max, 1.92),
        (Site::Bridge, gate.min, 1.16),
        (Site::Plane, strip.center() - vec2(5.42, 7.), 0.49),
        (Site::Boat, map.quay() + vec2(0., 1.33), 1.26),
    ] {
        let pos = at(p, height);
        commands.spawn(block(
            &steel,
            pos - Vec3::Y * (height * 0.5),
            vec3(0.12, height, 0.12),
        ));
        commands.spawn((
            Beacon(site),
            object(
                &shapes.sphere,
                &lamps.waiting,
                Transform::from_translation(pos).with_scale(Vec3::splat(0.18)),
            ),
            PointLight {
                color: AMBER,
                intensity: 1700.,
                radius: 0.18,
                range: 3.2,
                ..default()
            },
            NotShadowCaster,
        ));
        let count = if site == Site::Radio {
            8
        } else {
            site.cost().iter().map(|(_, n)| n).sum()
        };
        let yaw = if site == Site::Boat { FRAC_PI_2 } else { 0. };
        let front = Quat::from_rotation_y(yaw) * Vec3::Z;
        let offset = if matches!(site, Site::Bridge | Site::Plane) {
            1.12
        } else {
            -0.62
        };
        let panel = at(site.position(), 0.035) + front * offset;
        let segment = |x, y, width, depth| {
            Transform::from_translation(panel + Quat::from_rotation_y(yaw) * vec3(x, y, 0.))
                .with_rotation(Quat::from_rotation_y(yaw))
                .with_scale(vec3(width, 0.048, depth))
        };
        commands.spawn(object(&shapes.cube, &steel, segment(0., 0., 1.95, 0.38)));
        let step = 1.8 / f32::from(count);
        for i in 0..count {
            let x = (f32::from(i) + 0.5) * step - 0.9;
            commands.spawn((
                Segment(site, i),
                object(
                    &shapes.cube,
                    &lamps.off,
                    segment(x, 0.034, step - 0.035, 0.26),
                ),
                NotShadowCaster,
            ));
        }
    }
    commands.insert_resource(lamps);
}

fn progress(
    game: Res<Game>,
    lamps: Res<Lamps>,
    mut deck: Single<&mut Visibility, With<Span>>,
    mut beacons: Query<(
        &Beacon,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut PointLight,
    )>,
    mut segments: Query<(&Segment, &mut MeshMaterial3d<StandardMaterial>), Without<Beacon>>,
) {
    deck.set_if_neq(if game.built(Site::Bridge) {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    let mut filled = [0; Site::ALL.len()];
    for (&Beacon(site), mut material, mut light) in &mut beacons {
        filled[site as usize] = if site == Site::Radio {
            (game.signal * 8. / GOAL) as u16
        } else {
            site.cost().iter().map(|(_, n)| n).sum::<u16>()
                - game.remaining(site).map(|(_, n)| n).sum::<u16>()
        };
        let route = match site {
            Site::Boat => Some(Route::Boat),
            Site::Plane => Some(Route::Plane),
            _ => None,
        };
        let (paint, color) = if !game.built(site) {
            (&lamps.waiting, AMBER)
        } else if site == Site::Radio && game.online() < 2
            || route.is_some_and(|r| !game.escape_ready(r))
        {
            (&lamps.blocked, RED)
        } else if route.is_some_and(|r| winter_sim::evac::notice(&game, r).is_some()) {
            (&lamps.waiting, AMBER)
        } else {
            (&lamps.running, GREEN)
        };
        if material.0 != *paint {
            material.0 = paint.clone();
            light.color = color;
        }
    }
    for (&Segment(site, i), mut material) in &mut segments {
        let paint = if i < filled[site as usize] {
            &lamps.running
        } else {
            &lamps.off
        };
        if material.0 != *paint {
            material.0 = paint.clone();
        }
    }
}
