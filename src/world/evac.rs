use super::*;
use winter_sim::evac::ROUTES;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, fleet)
        .add_systems(PostUpdate, drive.in_set(Present));
}

#[derive(Component)]
struct Carrier(Route);

#[derive(Component)]
struct Passenger(Route, usize);

#[derive(Component)]
struct AirfieldShadow;

#[derive(Resource)]
struct Badges([Paint; SEATS]);

fn fleet(
    mut commands: Commands,
    server: Res<AssetServer>,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let colors = COLORS.map(|[r, g, b]| luminous(&mut materials, Color::srgb_u8(r, g, b)));
    for route in ROUTES {
        let (file, roof) = match route {
            Route::Car => ("fieldkit/crawler.glb", 3.42),
            Route::Plane => ("fieldkit/airplane.glb", 3.23),
            Route::Boat => ("fieldkit/launch.glb", 3.35),
        };
        commands
            .spawn((Carrier(route), Transform::IDENTITY, Visibility::Hidden))
            .with_children(|body| {
                body.spawn(scene(&server, file, Transform::IDENTITY));
                // One roof lamp per occupied seat follows the carrier itself,
                // not the character's last physics position at the stop.
                for (i, color) in colors.iter().enumerate() {
                    body.spawn((
                        Passenger(route, i),
                        object(
                            &shapes.sphere,
                            color,
                            Transform::from_xyz((i as f32 - 1.5) * 0.4, roof, 0.)
                                .with_scale(Vec3::splat(0.155)),
                        ),
                        NotShadowCaster,
                        Visibility::Hidden,
                    ));
                }
                if route == Route::Car {
                    body.spawn(shapes.contact(
                        Transform::from_xyz(0., 0.025, 0.).with_scale(vec3(5.62, 1., 9.23)),
                    ));
                }
                body.spawn(object(
                    &shapes.cube,
                    &shapes.gold,
                    Transform::from_xyz(0., roof - 0.18, 0.).with_scale(vec3(1.58, 0.055, 0.19)),
                ));
            });
    }
    commands.spawn((
        AirfieldShadow,
        shapes.contact(placed(
            island::map().airstrip().center(),
            0.12,
            vec3(11., 1., 10.),
            0.,
        )),
        Visibility::Hidden,
    ));
    commands.insert_resource(Badges(colors));
}

// Sample before the camera. Both a rider and their vehicle use the same
// interpolated transform; large snapshot gaps and direction changes snap.
#[derive(Resource, Default)]
pub(crate) struct Fleet {
    progress: [Option<f32>; 3],
    poses: [Option<Transform>; 3],
}

impl Fleet {
    pub(super) fn sample(&mut self, game: &Game, time: f32, blend: f32) {
        for route in ROUTES {
            let i = route as usize;
            let travel = game.evac.trip(route).travel();
            let previous = self.progress[i];
            if route != Route::Boat && previous == travel || travel.is_none() && previous.is_none()
            {
                continue;
            }
            let progress = match (previous, travel) {
                (Some(a), Some(b)) if b != 0. && (0.0001..0.12).contains(&(b - a)) => {
                    Some(a.lerp(b, blend))
                }
                _ => travel,
            };
            self.progress[i] = progress;
            self.poses[i] = progress.map(|t| pose(route, t, time));
        }
    }

    pub(crate) fn position(&self, route: Route) -> Option<Vec3> {
        self.poses[route as usize].map(|p| p.translation)
    }
}

fn pose(route: Route, travel: f32, time: f32) -> Transform {
    let map = island::map();
    let distance = travel * travel;
    match route {
        Route::Car => {
            // Back down the ice road to the rollers; drive out nose first.
            let lane = map.car + Vec2::Y * (EDGE.y + 6. - map.car.y) * distance;
            on_snow(lane, 0.10, Vec3::ONE, 0.)
        }
        Route::Boat => {
            // Curve into the mooring with the bow parallel to the dock.
            let pier = map.quay() - Vec2::X * 4.45;
            let z = 8. * travel;
            let pitch = 0.026 * (time * 1.48).cos() - 0.08 * distance;
            let tide = 0.052 * (time * 1.48).sin() + 0.023 * (time * 2.53).cos();
            Transform::from_xyz(pier.x - distance * 38., coast::SEA + tide, pier.y + z)
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    (-76. * travel).atan2(8.),
                    pitch,
                    0.,
                ))
        }
        Route::Plane => {
            let strip = map.airstrip().center();
            let roll = if travel < 0. { 62. } else { -108. } * distance;
            let climb = (roll.abs() - 4.).max(0.);
            let pitch = -0.38 * travel.signum() * (climb / 6.).min(1.);
            Transform::from_translation(at(strip, 0.10) + vec3(0., 0.45 * climb, roll))
                .with_rotation(Quat::from_euler(
                    EulerRot::YXZ,
                    std::f32::consts::PI,
                    pitch,
                    0.,
                ))
        }
    }
}

fn drive(
    game: Res<Game>,
    motion: Res<Fleet>,
    desk: Res<Desk>,
    badges: Res<Badges>,
    mut fleet: Query<(&Carrier, &mut Transform, &mut Visibility)>,
    mut lamps: Query<
        (
            &Passenger,
            &mut MeshMaterial3d<StandardMaterial>,
            &mut Visibility,
        ),
        Without<Carrier>,
    >,
    shadow: Single<
        (&mut Transform, &mut Visibility),
        (With<AirfieldShadow>, Without<Carrier>, Without<Passenger>),
    >,
) {
    let (mut shadow_pose, mut shadow_visible) = shadow.into_inner();
    if let Some(plane) = motion.position(Route::Plane)
        && plane.y < shadow_pose.translation.y + 1.
    {
        if plane.z != shadow_pose.translation.z {
            shadow_pose.translation.z = plane.z;
        }
        shadow_visible.set_if_neq(Visibility::Inherited);
    } else {
        shadow_visible.set_if_neq(Visibility::Hidden);
    }
    for (&Carrier(route), mut transform, mut visible) in &mut fleet {
        if let Some(pose) = motion.poses[route as usize] {
            transform.set_if_neq(pose);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    for (&Passenger(route, i), mut paint, mut visible) in &mut lamps {
        if game.evac.passenger(i) == Some(route) {
            let color = &badges.0[desk.suits[i]];
            if paint.0 != *color {
                paint.0 = color.clone();
            }
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
}
