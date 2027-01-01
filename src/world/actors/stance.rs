use super::*;

pub(super) const JOINTS: [&str; 7] = [
    "Hips",
    "LeftThigh",
    "LeftShin",
    "LeftFoot",
    "RightThigh",
    "RightShin",
    "RightFoot",
];

#[derive(Component)]
pub(super) struct Legs([Entity; JOINTS.len()]);

impl Legs {
    pub(super) fn new(joints: [Option<Entity>; JOINTS.len()]) -> Self {
        Self(joints.map(|joint| joint.expect("Suit leg")))
    }
}

// Evaluate the local grade once, including the ramp up the station steps.
// Never sample the cabin floor through a side wall or over the side of a stair.
fn grade(p: Vec2) -> Quat {
    if cabin::on_steps(p) {
        let rise = |y| cabin::lift(vec2(0., y));
        Quat::from_rotation_x((rise(p.y - 0.32) - rise(p.y + 0.32)).atan2(0.64))
    } else {
        terrain::tilt(p)
    }
}

struct Goal {
    ankle: Vec3,
    foot: Quat,
    drop: f32,
}

impl Goal {
    fn new(hip: Vec3, leg: [&Transform; 3], tilt: Quat) -> Self {
        let [thigh, shin, foot] = leg;
        let knee = thigh.rotation * shin.rotation;
        let mut ankle = thigh.rotation * shin.translation + knee * foot.translation;
        let point = hip + thigh.translation + ankle;
        let up = tilt * Vec3::Y;
        ankle.y -= (point.x * up.x + point.z * up.z) / up.y;
        // Lower the pelvis just enough to let the downhill boot reach. Keep
        // the baked toe-off and swing height, even in the airborne run phase.
        let length = shin.translation.length() + foot.translation.length();
        let down = (length * length - ankle.xz().length_squared())
            .max(0.)
            .sqrt();
        Self {
            ankle,
            foot: tilt * knee * foot.rotation,
            drop: (-down - ankle.y).max(0.),
        }
    }

    fn solve(&self, drop: f32, leg: [&mut Transform; 3]) {
        let [thigh, shin, foot] = leg;
        let target = self.ankle + drop * Vec3::Y;
        // The suit's upper and lower leg have equal length and share -Y at bind.
        let half = shin.translation.length();
        let axis = target.normalize();
        let thigh_axis = thigh.rotation * Vec3::NEG_Y;
        let shin_axis = thigh.rotation * shin.rotation * Vec3::NEG_Y;
        let bend = (thigh_axis - axis * thigh_axis.dot(axis))
            .try_normalize()
            .unwrap_or(Vec3::Z);
        let offset = (half * half - 0.25 * target.length_squared())
            .max(0.)
            .sqrt();
        let knee = 0.5 * target + bend * offset;
        let upper = Quat::from_rotation_arc(thigh_axis, knee.normalize()) * thigh.rotation;
        let lower = Quat::from_rotation_arc(shin_axis, (target - knee).normalize())
            * thigh.rotation
            * shin.rotation;
        thigh.rotation = upper;
        shin.rotation = upper.inverse() * lower;
        foot.rotation = lower.inverse() * self.foot;
    }
}

pub(super) fn plant(
    actors: Query<(&Transform, &Legs, &Visibility), With<Actor>>,
    mut bones: Query<&mut Transform, Without<Actor>>,
) {
    for (root, legs, visible) in &actors {
        if *visible == Visibility::Hidden {
            continue;
        }
        let tilt = grade(root.translation.xz());
        if tilt == Quat::IDENTITY {
            continue;
        }
        let [mut hip, mut lt, mut ls, mut lf, mut rt, mut rs, mut rf] =
            bones.get_many_mut(legs.0).unwrap();
        let weight = smooth(((hip.translation.y - 0.50) / 0.18).clamp(0., 1.));
        if weight == 0. || hip.rotation.dot(Quat::IDENTITY).abs() < 0.9999 {
            continue;
        }
        let local = root.rotation.inverse() * Quat::IDENTITY.slerp(tilt, weight) * root.rotation;
        let left = Goal::new(hip.translation, [&lt, &ls, &lf], local);
        let right = Goal::new(hip.translation, [&rt, &rs, &rf], local);
        let drop = left.drop.max(right.drop);
        hip.translation.y -= drop;
        left.solve(drop, [&mut lt, &mut ls, &mut lf]);
        right.solve(drop, [&mut rt, &mut rs, &mut rf]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uphill_and_downhill_preserve_the_sole_and_both_bone_lengths() {
        for grade in [-0.43, 0.43] {
            let tilt = Quat::from_rotation_x(grade);
            let hip = Vec3::Y * 0.9;
            let mut thigh =
                Transform::from_xyz(-0.124, 0., 0.).with_rotation(Quat::from_rotation_x(-0.54));
            let mut shin =
                Transform::from_xyz(0., -0.4025, 0.).with_rotation(Quat::from_rotation_x(0.41));
            let mut foot =
                Transform::from_xyz(0., -0.4025, 0.).with_rotation(Quat::from_rotation_x(0.13));
            let goal = Goal::new(hip, [&thigh, &shin, &foot], tilt);
            goal.solve(goal.drop, [&mut thigh, &mut shin, &mut foot]);
            let end = thigh * shin * foot;
            assert!(end.rotation.dot(tilt).abs() > 0.99999);
            assert!(
                (end.translation - thigh.translation - Vec3::Y * goal.drop).distance(goal.ankle)
                    < 1e-5
            );
            assert!(((thigh * shin).translation.distance(end.translation) - 0.4025).abs() < 1e-5);
        }
    }
}
