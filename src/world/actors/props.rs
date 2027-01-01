use super::*;
use bevy::transform::helper::TransformHelper;
use winter_sim::{
    evac,
    quest::{Motor, Task},
};

#[derive(Resource, Default)]
pub(in crate::world) struct LoadPose(pub(in crate::world) Option<Transform>);

struct Tackle {
    rod: Entity,
    line: Entity,
    item: Option<(Supply, Entity)>,
}

#[derive(Resource)]
pub(in crate::world) struct Tools([Tackle; SEATS]);

const TIP: f32 = 0.93;

pub(super) fn prepare(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let carbon = matte(&mut materials, Color::srgb_u8(29, 48, 64));
    let cord = matte(&mut materials, Color::srgb_u8(101, 132, 148));
    let cork = matte(&mut materials, Color::srgb_u8(202, 135, 71));
    let tools = std::array::from_fn(|_| {
        let rod = commands
            .spawn((Transform::IDENTITY, Visibility::Hidden))
            .with_children(|rod| {
                for (z, radius, length, paint) in [
                    (-0.023, 0.058, 0.31, &cork),
                    (-0.17, 0.065, 0.04, &carbon),
                    (0.123, 0.059, 0.067, &shapes.orange),
                    (0.35, 0.027, 0.45, &carbon),
                    (0.725, 0.016, 0.40, &carbon),
                    (0.543, 0.031, 0.036, &shapes.orange),
                    (TIP - 0.036, 0.022, 0.072, &shapes.orange),
                ] {
                    rod.spawn(object(
                        &shapes.cube,
                        paint,
                        Transform::from_xyz(0., 0., z).with_scale(vec3(radius, radius, length)),
                    ));
                }
                for (x, scale, paint) in [
                    (0.025, vec3(0.061, 0.075, 0.075), &carbon),
                    (0.075, vec3(0.023, 0.053, 0.053), &shapes.gold),
                ] {
                    rod.spawn(object(
                        &shapes.sphere,
                        paint,
                        Transform::from_xyz(x, -0.064, 0.074).with_scale(scale),
                    ));
                }
            })
            .id();
        let line = commands
            .spawn((
                object(&shapes.cube, &cord, Transform::IDENTITY),
                Visibility::Hidden,
                NotShadowCaster,
            ))
            .id();
        Tackle {
            rod,
            line,
            item: None,
        }
    });
    commands.insert_resource(Tools(tools));
}

// A shortest arc from +X alone can turn a load upside down when facing
// south. Keep its top upward while preserving the tilt of both handles.
fn handles(right: Vec3, left: Vec3) -> Transform {
    let x = (left - right).normalize();
    let z = x.cross(Vec3::Y).normalize();
    let y = z.cross(x);
    Transform::from_translation(left.midpoint(right) - y * 0.28)
        .with_rotation(Quat::from_mat3(&Mat3::from_cols(x, y, z)))
}

fn item_pose(kind: Supply, right: Vec3, left: Vec3, rotation: Quat) -> Transform {
    let delta = left - right;
    let across = Quat::from_rotation_y(-delta.z.atan2(delta.x))
        * Quat::from_rotation_z(delta.y.atan2(delta.xz().length()));
    let middle = right.midpoint(left);
    let (point, r, size) = match kind {
        Supply::Radio => (
            right + Vec3::Y * 0.012,
            rotation * Quat::from_rotation_x(1.93),
            0.56,
        ),
        Supply::Fuel => (middle, across, 0.89),
        Supply::Bandage | Supply::Splint | Supply::Antidote => (middle, across, 0.49),
        _ => (middle + Vec3::Y * 0.029, across, 0.43),
    };
    Transform::from_translation(
        point - r * Vec3::Y * size * if kind == Supply::Fuel { 0.26 } else { 0.095 },
    )
    .with_rotation(r)
    .with_scale(Vec3::splat(size))
}

// If the grab was cancelled or a carrier dropped the engine, let it settle
// from the last visible pose instead of teleporting back to the ground.
#[derive(Default)]
pub(in crate::world) struct Release {
    start: Option<Transform>,
    age: f32,
}

impl Release {
    fn settle(&mut self, previous: Transform, ground: Vec2, dt: f32) -> Option<Transform> {
        let start = self.start.get_or_insert(previous);
        self.age += dt;
        let t = self.age / 0.19;
        let target = at(ground, 0.03);
        if t >= 1. || start.translation.distance_squared(target) > 9. {
            return None;
        }
        let mut point = start.translation.lerp(target, smooth(t));
        point.y = start.translation.y.lerp(target.y, t * t);
        Some(
            Transform::from_translation(point)
                .with_rotation(start.rotation.slerp(Quat::IDENTITY, smooth(t))),
        )
    }
}

// Read the newly evaluated joints, not last frame's propagated transforms.
// A scene change can remove a rig before its replacement is ready.
pub(in crate::world) fn follow_hands(
    mut commands: Commands,
    game: Res<Game>,
    frame: Res<Frame>,
    gestures: Res<Gestures>,
    models: Res<drops::Supplies>,
    mut tools: ResMut<Tools>,
    mut load: ResMut<LoadPose>,
    mut release: Local<Release>,
    time: Res<Time>,
    desk: Res<Desk>,
    rigs: Query<(&poses::UpperBody, &drops::Grip)>,
    mut transforms: ParamSet<(TransformHelper, Query<(&mut Transform, &mut Visibility)>)>,
) {
    let mut engine = None;
    let mut lifting = 0.;
    let mut angled = [false; SEATS];
    let mut held = [false; SEATS];
    for (rig, grip) in &rigs {
        let i = grip.seat;
        let p = &game.players[i];
        if frame.rooms[i] != frame.room || !game.active(i) || game.phase != Phase::Playing {
            continue;
        }
        let fishing = matches!(p.stance, Stance::Fishing { .. })
            || matches!(gestures.active(i), Some((motion::Clip::Reel, _)));
        let item = match p.action {
            Some(Action::Quest(Task::Fuel) | Action::Deliver(_, Supply::Fuel)) => {
                Some(Supply::Fuel)
            }
            Some(Action::Transmit) => Some(Supply::Radio),
            _ => gestures.held(i),
        };
        let pickup = p.action == Some(Action::Quest(Task::Lift));
        if !fishing && item.is_none() && !pickup && !game.quest.carrying(i) {
            continue;
        }
        let world = transforms.p0();
        let hand = world.compute_global_transform(rig.right_hand()).unwrap();
        let right = hand.transform_point(RIGHT_PALM);
        let tool = &mut tools.0[i];
        if fishing {
            angled[i] = true;
            let rod = Transform::from_translation(right)
                .with_rotation(hand.rotation() * Quat::from_rotation_x(1.09));
            let mut props = transforms.p1();
            let (mut handle, mut show) = props.get_mut(tool.rod).unwrap();
            handle.set_if_neq(rod);
            show.set_if_neq(Visibility::Inherited);
            let (mut line, mut show) = props.get_mut(tool.line).unwrap();
            if let Stance::Fishing { pond, .. } = p.stance {
                let tip = rod.transform_point(Vec3::Z * TIP);
                let end = at(island::map().ponds[pond], 0.135);
                let delta = end - tip;
                line.set_if_neq(
                    Transform::from_translation(tip.midpoint(end))
                        .with_rotation(Quat::from_rotation_arc(Vec3::Z, delta.normalize()))
                        .with_scale(vec3(0.009, 0.009, delta.length())),
                );
                show.set_if_neq(Visibility::Inherited);
            } else {
                show.set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        let left = world
            .compute_global_transform(rig.left_hand())
            .unwrap()
            .transform_point(poses::LEFT_PALM);
        if game.quest.carrying(i) {
            let viewer = evac::watch(&game, desk.me);
            if viewer == i || game.visible_to(viewer, i) {
                engine = Some(handles(right, left));
            }
        } else if pickup && let Motor::Ground(pos) = game.quest.motor {
            // Draw the grounded motor into the grasp during the reach.
            // Several players may attempt a pickup; show the leading visible one.
            let progress = p.progress - frame.lag / Action::Quest(Task::Lift).seconds();
            let viewer = evac::watch(&game, desk.me);
            if progress > lifting && (viewer == i || game.visible_to(viewer, i)) {
                lifting = progress;
                let t = smooth(((progress - 0.14) / 0.26).clamp(0., 1.));
                let grip = handles(right, left);
                let floor = at(pos, 0.03);
                let mut center = floor.lerp(grip.translation, t);
                center.y = floor.y.lerp(
                    grip.translation.y,
                    smooth(((progress - 0.35) / 0.08).clamp(0., 1.)),
                );
                engine = Some(
                    Transform::from_translation(center)
                        .with_rotation(Quat::IDENTITY.slerp(grip.rotation, t)),
                );
            }
        }
        if let Some(kind) = item {
            held[i] = true;
            let pose = item_pose(kind, right, left, hand.rotation());
            if let Some((old, entity)) = tool.item
                && old == kind
            {
                transforms.p1().get_mut(entity).unwrap().0.set_if_neq(pose);
            } else {
                if let Some((_, entity)) = tool.item {
                    commands.entity(entity).despawn();
                }
                let entity = commands
                    .spawn((models.model(kind), shared_layers(), pose))
                    .observe(drops::layers_ready)
                    .id();
                tool.item = Some((kind, entity));
            }
        }
    }
    let mut props = transforms.p1();
    for (i, tool) in tools.0.iter_mut().enumerate() {
        if !angled[i] {
            for e in [tool.rod, tool.line] {
                props.get_mut(e).unwrap().1.set_if_neq(Visibility::Hidden);
            }
        }
        if !held[i]
            && let Some((_, e)) = tool.item.take()
        {
            commands.entity(e).despawn();
        }
    }
    if engine.is_none()
        && let Some(previous) = load.0
        && let Motor::Ground(pos) = game.quest.motor
        && game.phase == Phase::Playing
    {
        let dt = if desk.frozen() { 0. } else { time.delta_secs() };
        engine = release.settle(previous, pos, dt);
    } else if release.start.is_some() {
        *release = default();
    }
    if load.0 != engine {
        load.0 = engine;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_lift_falls_from_the_last_pose_and_freezes_when_paused() {
        let mut release = Release::default();
        let ground = Vec2::ZERO;
        let start = placed(ground, 0.7, Vec3::ONE, 0.7);
        let part = release.settle(start, ground, 0.07).unwrap();
        assert!(part.translation.y < start.translation.y);
        assert!(part.translation.y > at(ground, 0.03).y);
        assert_eq!(release.settle(part, ground, 0.), Some(part));
        assert_eq!(release.settle(part, ground, 0.13), None);
    }

    #[test]
    fn load_stays_upright_through_half_turn_and_contacts_both_mittens() {
        for i in 0..=24 {
            let axis = Quat::from_rotation_y(TAU * i as f32 / 24.) * vec3(0.447, 0.006, 0.);
            let right = Vec3::Y - axis;
            let left = Vec3::Y + axis;
            let pose = handles(right, left);
            assert!(pose.up().y > 0.999);
            for (s, goal) in [(-1., right), (1., left)] {
                assert!(
                    pose.transform_point(vec3(s * 0.447, 0.28, 0.))
                        .distance(goal)
                        < 0.001
                );
            }
        }
    }
}
