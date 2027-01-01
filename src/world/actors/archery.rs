use super::*;

pub(super) fn bow_nock(pull: f32) -> Vec3 {
    vec3(0.044, 0., -0.205 - (poses::FULL_DRAW - 0.205) * pull)
}

pub(super) fn crossbow_nock(pull: f32) -> Vec3 {
    vec3(0., 0.162, 0.162 - 0.294 * pull)
}

#[derive(Component)]
pub(super) struct Launcher {
    arrow: Entity,
    cord: [Entity; 2],
    // The entity owns one immutable bow type. A new instance starts unposed.
    last: Option<(bool, Vec3)>,
}

// Both LODs carry the same articulated parts. Only the equipped instance
// animates; the ground model and its shared meshes retain their rest pose.
pub(in crate::world) fn string_bow(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    children: Query<&Children>,
    names: Query<&Name, Without<Mesh3d>>,
) {
    let mut arrow = None;
    let mut cord = [None; 2];
    for e in children.iter_descendants(event.entity) {
        let Ok(name) = names.get(e) else { continue };
        match name.as_str() {
            "Nocked" => arrow = Some(e),
            "CordA" => cord[0] = Some(e),
            "CordB" => cord[1] = Some(e),
            _ => (),
        }
    }
    commands.entity(event.entity).insert(Launcher {
        arrow: arrow.expect("Nocked projectile"),
        cord: cord.map(|e| e.expect("Bowstring")),
        last: None,
    });
}

impl Launcher {
    pub(super) fn pose(
        mut launcher: Mut<Self>,
        kind: Supply,
        loaded: bool,
        nock: Vec3,
        transforms: &mut Query<&mut Transform>,
        visible: &mut Query<&mut Visibility>,
    ) {
        let previous = launcher.last;
        if previous == Some((loaded, nock)) {
            return;
        }
        launcher.last = Some((loaded, nock));
        let bow = kind == Supply::Bow;
        if previous.is_none_or(|(was_loaded, _)| loaded != was_loaded) {
            visible
                .get_mut(launcher.arrow)
                .unwrap()
                .set_if_neq(if loaded {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
        }
        if loaded && bow {
            transforms
                .get_mut(launcher.arrow)
                .unwrap()
                .set_if_neq(Transform::from_xyz(0., 0., nock.z + 0.404));
        }
        // Seating an arrow does not move an already tensioned string.
        if previous.is_some_and(|(_, last)| last == nock) {
            return;
        }
        for (cord, side) in launcher.cord.into_iter().zip([-1., 1.]) {
            let tip = if bow {
                vec3(0., 0.73 * side, -0.15)
            } else {
                vec3(0.46 * side, 0.124, 0.162)
            };
            // The cord vertices are in model space, not centred at a joint.
            // Pivot about the limb and stretch just enough to reach the nock.
            let rest = if bow {
                vec3(0.044, 0., -0.404)
            } else {
                vec3(0., 0.162, -0.132)
            };
            let from = rest - tip;
            let to = nock - tip;
            let rotation = Quat::from_rotation_arc(from.normalize(), to.normalize());
            let scale = to.length() / from.length();
            let transform = Transform::from_translation(tip - rotation * tip * scale)
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale));
            transforms.get_mut(cord).unwrap().set_if_neq(transform);
        }
    }
}
