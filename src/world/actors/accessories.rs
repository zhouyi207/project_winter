use super::*;
use crate::career::{Career, Dye, Slot};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare)
        .add_systems(PostUpdate, dress.in_set(Present));
}

#[derive(Resource)]
struct Trims {
    roll: Handle<Mesh>,
    wool: [Paint; Dye::ALL.len()],
    graphite: Paint,
    bone: Paint,
    lens: Paint,
}

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Trims {
        roll: meshes.add(Cylinder::new(1., 1.).mesh().resolution(16)),
        wool: Dye::ALL.map(|dye| matte(&mut materials, dye.color())),
        graphite: matte(&mut materials, Color::srgb_u8(18, 35, 50)),
        bone: matte(&mut materials, Color::srgb_u8(255, 236, 188)),
        // A painted reflector, not a gameplay light source.
        lens: luminous(&mut materials, Color::srgb_u8(255, 248, 209)),
    });
}

#[derive(Component)]
struct Socket {
    seat: usize,
    slot: Slot,
    worn: Option<(Dye, Entity)>,
}

pub(super) fn bind(commands: &mut Commands, seat: usize, upper: &poses::UpperBody) {
    for (name, slot) in [("Head", Slot::Lamp), ("Chest", Slot::Scarf)] {
        let i = poses::JOINTS
            .iter()
            .position(|&joint| joint == name)
            .unwrap();
        commands.entity(upper.0[i]).insert(Socket {
            seat,
            slot,
            worn: None,
        });
    }
}

// The lobby uses rig zero even for a guest. In play, a change of seat or
// asynchronously replaced rig must move trims without changing the suit.
fn dress(
    mut commands: Commands,
    shapes: Res<Shapes>,
    trims: Res<Trims>,
    game: Res<Game>,
    desk: Res<Desk>,
    career: Res<Career>,
    mut sockets: Query<(Entity, &mut Socket)>,
) {
    let (seat, gear) = if game.phase == Phase::Lobby {
        (0, career.visible(desk.panel))
    } else {
        (desk.me, career.book.gear)
    };
    for (joint, mut socket) in &mut sockets {
        let want = if seat == socket.seat {
            gear.at(socket.slot)
        } else {
            None
        };
        if socket.worn.map(|(dye, _)| dye) == want {
            continue;
        }
        if let Some((_, old)) = socket.worn.take() {
            commands.entity(old).despawn();
        }
        if let Some(dye) = want {
            let cloth = &trims.wool[dye as usize];
            let id = commands
                .spawn((ChildOf(joint), Transform::IDENTITY, Visibility::Inherited))
                .with_children(|parts| match socket.slot {
                    Slot::Lamp => trims.lamp(parts, cloth, &shapes),
                    Slot::Scarf => trims.scarf(parts, cloth, &shapes),
                })
                .id();
            socket.worn = Some((dye, id));
        }
    }
}

impl Trims {
    // Bind-space metres from art/ranger.py: the watch cap sits just above
    // the visor. A shallow yoke cups the housing at each end.
    fn lamp(&self, parts: &mut ChildSpawnerCommands, cloth: &Paint, shapes: &Shapes) {
        let center = vec3(0., 0.334, 0.205);
        let layers = shared_layers();
        for (width, depth, offset, paint) in [
            (0.226, 0.07, -0.042, &self.graphite),
            (0.216, 0.033, 0., cloth),
        ] {
            let pose = Transform::from_translation(center + Vec3::Z * offset)
                .with_scale(vec3(width, 0.071, depth));
            parts.spawn((object(&shapes.cube, paint, pose), layers.clone()));
        }
        for x in [-0.084, 0.084] {
            let pose = Transform::from_translation(center + vec3(x, 0., 0.017))
                .with_scale(vec3(0.01, 0.018, 0.008));
            parts.spawn((object(&shapes.sphere, &self.bone, pose), layers.clone()));
        }
        for (radius, depth, offset, paint) in [
            (0.065, 0.065, 0.005, &self.graphite),
            (0.06, 0.021, 0.044, cloth),
            (0.047, 0.009, 0.057, &self.graphite),
            (0.04, 0.011, 0.06, &self.lens),
        ] {
            let pose = Transform::from_translation(center + Vec3::Z * offset)
                .with_scale(vec3(radius, depth, radius))
                .with_rotation(Quat::from_rotation_x(FRAC_PI_2));
            parts.spawn((object(&self.roll, paint, pose), layers.clone()));
        }
    }

    fn scarf(&self, parts: &mut ChildSpawnerCommands, cloth: &Paint, shapes: &Shapes) {
        let layers = shared_layers();
        for (y, radius, height, bias, paint) in [
            (0.205, 0.24, 0.068, -0.12, cloth),
            (0.224, 0.243, 0.012, -0.12, &self.bone),
            (0.26, 0.251, 0.061, 0.105, cloth),
            (0.276, 0.253, 0.009, 0.105, &self.bone),
        ] {
            let pose = Transform::from_xyz(0., y, 0.021)
                .with_rotation(Quat::from_rotation_z(bias))
                .with_scale(vec3(radius, height, radius * 0.96));
            parts.spawn((object(&self.roll, paint, pose), layers.clone()));
        }
        let knot =
            Transform::from_xyz(0.092, 0.185, 0.231).with_rotation(Quat::from_rotation_z(-0.19));
        for (y, height, depth, paint) in [
            (0., 0.079, 0.064, cloth),
            (-0.104, 0.218, 0.032, cloth),
            (-0.16, 0.017, 0.035, &self.bone),
            (-0.19, 0.01, 0.035, &self.bone),
        ] {
            let pose = knot.mul_transform(
                Transform::from_xyz(0., y, 0.).with_scale(vec3(0.104, height, depth)),
            );
            parts.spawn((object(&shapes.cube, paint, pose), layers.clone()));
        }
    }
}
