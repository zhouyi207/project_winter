use super::*;
use winter_sim::fronts::{self, Event, RescueStage};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare_fronts)
        .add_systems(PostUpdate, present.in_set(Present));
}

#[derive(Component, Clone, Copy)]
enum Effect {
    Beacon,
    Crate,
    Lid,
    Chute,
    Sled,
    Guide,
    Heater,
    Bank,
    Break,
    Slick,
    Spray(f32),
    Aircraft,
    Curtain(f32),
    Mist(f32),
    Static,
}

// A translucent pleated sheet. The bright lower hem traces the field line;
// the top and both sides taper into the sky without a rectangular edge.
fn curtain() -> Mesh {
    const STEPS: u32 = 120;
    let mut positions = Vec::with_capacity(3 * (STEPS + 1) as usize);
    let mut colors = Vec::with_capacity(positions.capacity());
    let mut indices = Vec::with_capacity(12 * STEPS as usize);
    for i in 0..=STEPS {
        let u = i as f32 / STEPS as f32;
        let x = (u - 0.5) * 35.;
        let wave = (x * 0.6).sin() * 0.52 + (x * 0.25).cos() * 0.72;
        let pleat = 0.68 + (2.7 * x).sin() * 0.2 + (x * 4.4).cos() * 0.12;
        let alpha = (u * TAU * 0.5).sin().max(0.) * pleat;
        for (y, color) in [
            (-0.34, [0.08, 0.9, 0.95, 0.]),
            (0., [0.08, 1., 0.52, alpha * 0.56]),
            (2.4 + 2.2 * pleat, [0.34, 0.14, 0.88, 0.]),
        ] {
            positions.push([x, y + wave, 0.]);
            colors.push(color);
        }
        if i < STEPS {
            for j in 0..2 {
                let k = i * 3 + j;
                indices.extend([k, k + 3, k + 1, k + 1, k + 3, k + 4]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 0., 1.]; positions.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

fn prepare_fronts(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let blue = matte(&mut materials, Color::srgb_u8(25, 53, 69));
    let white = matte(&mut materials, Color::srgb_u8(208, 236, 250));
    let ice = matte(&mut materials, Color::srgb_u8(131, 192, 217));
    let red = matte(&mut materials, Color::srgb_u8(204, 52, 27));
    let fuel = matte(&mut materials, Color::srgb_u8(62, 48, 37));
    let cyan = luminous(&mut materials, Color::srgb_u8(104, 255, 235));
    let translucent = |color| StandardMaterial {
        base_color: color,
        unlit: true,
        cull_mode: None,
        alpha_mode: AlphaMode::Blend,
        fog_enabled: false,
        ..default()
    };
    let aurora = materials.add(translucent(Color::WHITE));
    let mist = materials.add(translucent(Color::srgba(0.68, 0.79, 0.85, 0.065)));
    let sheet = meshes.add(curtain());
    let ball = &shapes.sphere;
    let cube = &shapes.cube;
    let pose = |p, s| Transform::from_translation(p).with_scale(s);
    let part = |mesh: &Handle<Mesh>, paint: &Paint, transform| {
        (object(mesh, paint, transform), NotShadowCaster)
    };
    let root = |kind| (kind, Transform::IDENTITY, Visibility::Hidden);
    commands
        .spawn(root(Effect::Beacon))
        .with_child(part(
            cube,
            &shapes.gold,
            pose(Vec3::Y * 0.43, vec3(0.11, 0.65, 0.11)),
        ))
        .with_child(part(
            ball,
            &shapes.orange,
            pose(Vec3::ZERO, Vec3::splat(0.115)),
        ));

    let mut parcel = commands.spawn(root(Effect::Crate));
    parcel
        .with_child(part(
            cube,
            &red,
            pose(Vec3::Y * 0.39, vec3(1.23, 0.76, 0.91)),
        ))
        .with_child(part(
            cube,
            &blue,
            pose(Vec3::Y * 0.78, vec3(1., 0.045, 0.69)),
        ));
    for sign in [-1., 1.] {
        parcel.with_child(part(
            cube,
            &blue,
            pose(vec3(0.38 * sign, 0.41, 0.), vec3(0.13, 0.82, 0.96)),
        ));
    }
    let mut lid = commands.spawn(root(Effect::Lid));
    lid.with_child(part(cube, &white, pose(Vec3::ZERO, vec3(1.3, 0.105, 0.98))));
    for s in [vec3(0.52, 0.12, 0.16), vec3(0.16, 0.12, 0.52)] {
        lid.with_child(part(cube, &red, pose(Vec3::ZERO, s)));
    }
    let mut chute = commands.spawn(root(Effect::Chute));
    chute.with_child(part(
        ball,
        &white,
        pose(Vec3::Y * 3.53, vec3(1.63, 0.58, 1.63)),
    ));
    for i in 0..8 {
        let angle = TAU * i as f32 / 8.;
        let radial = Vec3::new(angle.cos(), 0., angle.sin());
        let end = radial * 1.38 + Vec3::Y * 3.43;
        let line = end - Vec3::Y * 0.68;
        chute.with_child(part(
            cube,
            &blue,
            pose(end - line * 0.5, vec3(0.021, line.length(), 0.021))
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, line.normalize())),
        ));
        chute.with_child(part(
            ball,
            if i % 2 == 0 { &red } else { &white },
            pose(end - radial * 0.45, vec3(0.83, 0.53, 0.83)),
        ));
    }

    // A red rescue pulk with upturned runners and a strapped bedroll.
    let mut sled = commands.spawn(root(Effect::Sled));
    sled.with_child(part(
        cube,
        &red,
        pose(Vec3::Y * 0.23, vec3(1.88, 0.22, 0.8)),
    ))
    .with_child(part(
        ball,
        &blue,
        pose(vec3(-0.55, 0.44, 0.), vec3(0.31, 0.24, 0.44)),
    ))
    .with_child(part(
        cube,
        &white,
        pose(vec3(-0.55, 0.46, 0.), vec3(0.095, 0.45, 0.89)),
    ));
    for z in [-0.31, 0.31] {
        sled.with_child(part(
            cube,
            &fuel,
            pose(vec3(0., 0.09, z), vec3(2., 0.14, 0.1)),
        ))
        .with_child(part(
            cube,
            &fuel,
            pose(vec3(1.07, 0.2, z), vec3(0.35, 0.14, 0.1))
                .with_rotation(Quat::from_rotation_z(0.84)),
        ));
    }
    // The guide sits beside the runners, hunched over an unlit hand warmer.
    let mut guide = commands.spawn(root(Effect::Guide));
    guide
        .with_child(part(
            ball,
            &red,
            pose(Vec3::Y * 0.47, vec3(0.31, 0.43, 0.25)),
        ))
        .with_child(part(ball, &blue, pose(Vec3::Y * 0.92, Vec3::splat(0.265))))
        .with_child(part(
            ball,
            &white,
            pose(vec3(0., 0.93, 0.12), vec3(0.23, 0.22, 0.18)),
        ))
        .with_child(part(
            ball,
            &fuel,
            pose(vec3(0., 0.92, 0.19), vec3(0.18, 0.17, 0.14)),
        ))
        .with_child(part(
            cube,
            &ice,
            pose(vec3(0., 0.96, 0.31), vec3(0.31, 0.088, 0.045)),
        ))
        .with_child(part(
            ball,
            &blue,
            pose(vec3(0., 0.4, 0.43), vec3(0.16, 0.12, 0.16)),
        ));
    for side in [-1., 1.] {
        guide
            .with_child(part(
                ball,
                &blue,
                pose(vec3(0.14 * side, 0.14, 0.19), vec3(0.14, 0.14, 0.43)),
            ))
            .with_child(part(
                ball,
                &red,
                pose(vec3(0.26 * side, 0.55, 0.17), vec3(0.113, 0.12, 0.32))
                    .with_rotation(Quat::from_rotation_x(0.55)),
            ))
            .with_child(part(
                ball,
                &white,
                pose(vec3(0.19 * side, 0.42, 0.4), Vec3::splat(0.098)),
            ));
    }
    commands
        .spawn(root(Effect::Heater))
        .with_child(part(
            ball,
            &shapes.orange,
            pose(vec3(0., 0.55, 0.43), vec3(0.12, 0.17, 0.12)),
        ))
        .with_child(part(
            ball,
            &shapes.gold,
            pose(vec3(0., 0.54, 0.5), vec3(0.085, 0.12, 0.085)),
        ));

    let mut bank = commands.spawn(root(Effect::Bank));
    bank.with_child(part(ball, &white, pose(Vec3::ZERO, vec3(2.1, 1.34, 2.05))));
    for i in 0..13 {
        let a = i as f32 * TAU / 13.;
        let height = 0.73 + 0.24 * (a * 5.).sin();
        let p = vec3(a.sin(), 0., a.cos()) * (fronts::DRIFT_RADIUS - 0.75);
        bank.with_child(part(
            ball,
            if i % 3 == 0 { &ice } else { &white },
            pose(p, vec3(0.87, height, 0.82)).with_rotation(Quat::from_rotation_y(a)),
        ));
    }
    let mut broken = commands.spawn(root(Effect::Break));
    broken.with_child(part(ball, &blue, pose(Vec3::ZERO, vec3(1.27, 0.048, 1.23))));
    for i in 0..10 {
        let a = i as f32 * TAU / 10.;
        let p = vec3(a.sin(), 0., a.cos());
        broken.with_child(part(
            cube,
            &blue,
            pose(p * 1.35, vec3(0.085, 0.026, 0.78)).with_rotation(Quat::from_rotation_y(a + 0.15)),
        ));
        broken.with_child(part(
            ball,
            &ice,
            pose(p * (0.85 + 0.2 * (3. * a).sin()), vec3(0.31, 0.095, 0.46))
                .with_rotation(Quat::from_rotation_y(a + 0.5)),
        ));
    }
    commands
        .spawn(root(Effect::Slick))
        .with_child(part(ball, &fuel, pose(Vec3::ZERO, vec3(0.99, 0.06, 0.58))))
        .with_child(part(
            ball,
            &fuel,
            pose(vec3(-0.61, 0., 0.44), vec3(0.63, 0.04, 0.29)),
        ));
    for i in 0..6 {
        commands
            .spawn(root(Effect::Spray(i as f32 / 6.)))
            .with_child(part(
                ball,
                &shapes.orange,
                pose(Vec3::ZERO, vec3(0.047, 0.082, 0.047)),
            ));
    }

    let mut aircraft = commands.spawn(root(Effect::Aircraft));
    aircraft
        .with_child(part(ball, &white, pose(Vec3::ZERO, vec3(1.92, 0.42, 0.45))))
        .with_child(part(
            ball,
            &blue,
            pose(vec3(0.86, 0.24, 0.), vec3(0.46, 0.23, 0.32)),
        ))
        .with_child(part(
            cube,
            &red,
            pose(vec3(0.22, -0.08, 0.), vec3(0.78, 0.13, 5.1)),
        ))
        .with_child(part(
            cube,
            &red,
            pose(vec3(-1.51, 0.14, 0.), vec3(0.53, 0.09, 1.95)),
        ))
        .with_child(part(
            cube,
            &blue,
            pose(vec3(-1.56, 0.38, 0.), vec3(0.46, 0.73, 0.09)),
        ));
    for sign in [-1., 1.] {
        aircraft
            .with_child(part(
                ball,
                &blue,
                pose(vec3(0.49, -0.15, sign), vec3(0.63, 0.21, 0.23)),
            ))
            .with_child(part(
                ball,
                if sign > 0. { &shapes.orange } else { &cyan },
                pose(vec3(0.22, 0., 2.47 * sign), Vec3::splat(0.094)),
            ));
    }
    for layer in [0., 1.] {
        commands.spawn((
            Effect::Curtain(layer),
            part(&sheet, &aurora, Transform::IDENTITY),
            Visibility::Hidden,
        ));
    }
    for i in 0..8 {
        commands.spawn((
            Effect::Mist(i as f32 / 8.),
            part(ball, &mist, Transform::IDENTITY),
            Visibility::Hidden,
        ));
    }
    let mut sparks = commands.spawn(root(Effect::Static));
    for sign in [-1., 1.] {
        sparks.with_child(part(
            cube,
            &cyan,
            pose(Vec3::Y * sign * 0.29, vec3(0.13, 0.78, 0.12))
                .with_rotation(Quat::from_rotation_z(-0.52)),
        ));
    }
    sparks.with_child(part(cube, &cyan, pose(Vec3::ZERO, vec3(0.45, 0.13, 0.13))));
}

fn present(
    game: Res<Game>,
    frame: Res<Frame>,
    mut idle: Local<bool>,
    mut effects: Query<(&Effect, &mut Transform, &mut Visibility)>,
) {
    let event = game
        .fronts
        .event
        .filter(|_| frame.room == Room::Outside && game.phase != Phase::Lobby);
    if event.is_none() && *idle {
        return;
    }
    *idle = event.is_none();
    let active = fronts::current(&game);
    let p = game.fronts.origin;
    let t = frame.seconds;
    let descent = if active.is_none() {
        fronts::remaining(&game)
    } else {
        0.
    };
    let altitude = 1.55 * descent;
    let sky = at(frame.focus, 0.8) + frame.sight * 0.48;
    let right = Vec3::Y.cross(frame.sight).normalize_or_zero();
    let rescue = match active {
        Some(Event::Rescue(stage)) => Some(stage),
        _ => None,
    };
    let guide = rescue.map(|stage| {
        let mut pose = on_snow(p + Vec2::Y * 0.31, 0., Vec3::ONE, 0.);
        if stage != RescueStage::Safe {
            let lean = if stage == RescueStage::Pinned {
                -0.92
            } else {
                0.14
            };
            pose.rotation *= Quat::from_rotation_z(lean + (t * 19.).sin() * 0.026);
        }
        pose
    });
    for (&kind, mut transform, mut visibility) in &mut effects {
        let pose = match kind {
            _ if event.is_none() => None,
            Effect::Beacon if fronts::marker(&game).is_some() => {
                Some(placed(p, 1.8 + (t * 3.5).sin() * 0.16, Vec3::ONE, 0.))
            }
            Effect::Crate if event == Some(Event::Drop) && descent < 7. => {
                Some(placed(p, altitude, Vec3::ONE, 0.))
            }
            Effect::Lid if event == Some(Event::Drop) && descent < 7. => {
                let mut pose = placed(p, altitude + 0.86, Vec3::ONE, 0.);
                if game.fronts.answered {
                    pose.translation += vec3(0., 0.43, -0.59);
                    pose.rotation = Quat::from_rotation_x(-1.85);
                }
                Some(pose)
            }
            Effect::Chute if event == Some(Event::Drop) && (0.01..7.).contains(&descent) => {
                Some(placed(p, altitude, Vec3::ONE, t * 0.21))
            }
            Effect::Sled => rescue.map(|stage| {
                let mut sled = on_snow(p - Vec2::Y * 0.32, 0., Vec3::ONE, 0.);
                if stage == RescueStage::Pinned {
                    sled.translation.y += 0.4;
                    sled.rotation *= Quat::from_rotation_x(1.29);
                }
                sled
            }),
            Effect::Guide => guide,
            Effect::Heater if rescue == Some(RescueStage::Safe) => guide,
            Effect::Bank if active == Some(Event::Avalanche) => {
                Some(on_snow(p, 0.03, Vec3::ONE, 0.))
            }
            Effect::Break if active == Some(Event::Ice) => Some(placed(p, 0.09, Vec3::ONE, 0.)),
            Effect::Slick if matches!(active, Some(Event::Leak(_))) => {
                Some(on_snow(p, 0.02, Vec3::ONE, -0.41))
            }
            Effect::Spray(offset) if matches!(active, Some(Event::Leak(_))) => {
                let age = (offset + t * 1.32).fract();
                Some(placed(
                    p + Vec2::from_angle(offset * TAU) * age * 0.84,
                    3.5 * age * (1. - age),
                    Vec3::ONE,
                    0.,
                ))
            }
            Effect::Aircraft if active == Some(Event::Flyby) => {
                let pass = fronts::progress(&game) - 0.5;
                let pose = Transform::from_translation(
                    sky + right * (pass * 37.) + Vec3::Y * (5.2 + pass * 3.),
                )
                .with_rotation(
                    Quat::from_rotation_y((-right.z).atan2(right.x)) * Quat::from_rotation_x(0.14),
                );
                Some(pose)
            }
            Effect::Curtain(layer) if active == Some(Event::Aurora) => {
                let phase = t * 0.41 + layer * 3.1;
                Some(
                    Transform::from_translation(
                        sky + right * (phase.sin() * 2.6)
                            + Vec3::Y * (5.8 + layer * 2.4 + phase.cos() * 0.46),
                    )
                    .looking_to(-frame.sight, Vec3::Y)
                    .with_scale(vec3(
                        1. - layer * 0.18,
                        1. + 0.26 * phase.sin(),
                        1.,
                    )),
                )
            }
            Effect::Mist(offset) if active == Some(Event::Fog) => {
                let drift = (t * 0.033 + offset).fract();
                let world =
                    frame.focus + vec2((drift - 0.5) * 52., (offset * TAU * 3.).sin() * 11.);
                Some(placed(
                    world,
                    1.4,
                    vec3(9., 1.64, 5.) * fronts::fog(&game).max(0.01),
                    0.26,
                ))
            }
            Effect::Static if fronts::interference(&game) => Some(placed(
                Site::Radio.position(),
                2.4,
                Vec3::splat(0.86 + 0.12 * (t * 9.).cos()),
                t * 1.7,
            )),
            _ => None,
        };
        if let Some(pose) = pose {
            transform.set_if_neq(pose);
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
