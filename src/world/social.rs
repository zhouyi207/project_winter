use super::*;
use winter_sim::social::{self, Phrase, TRACES};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, prepare_signs)
        .add_systems(PostUpdate, present.in_set(Present));
}

#[derive(Resource)]
struct Inks {
    wire: Paint,
    blood: Paint,
    calls: [Paint; 4],
}

#[derive(Component)]
enum Sign {
    Clue(usize, i8),
    Beacon(usize, i8),
}

fn prepare_signs(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let inks = Inks {
        wire: matte(&mut materials, Color::srgb_u8(230, 130, 22)),
        blood: matte(&mut materials, Color::srgb_u8(145, 22, 36)),
        calls: [
            [48, 223, 234],
            [255, 80, 36],
            [255, 210, 49],
            [99, 244, 130],
        ]
        .map(|[r, g, b]| luminous(&mut materials, Color::srgb_u8(r, g, b))),
    };
    let layers = shared_layers();
    for part in -1..=1 {
        for n in 0..TRACES {
            commands.spawn((
                Sign::Clue(n, part),
                layers.clone(),
                object(&shapes.cube, &inks.wire, Transform::IDENTITY),
                NotShadowCaster,
                Visibility::Hidden,
            ));
        }
        for i in 0..SEATS {
            commands.spawn((
                Sign::Beacon(i, part),
                layers.clone(),
                object(&shapes.cube, &shapes.gold, Transform::IDENTITY),
                NotShadowCaster,
                Visibility::Hidden,
            ));
        }
    }
    commands.insert_resource(inks);
}

fn clue(t: social::Trace, part: i8) -> Transform {
    let side = f32::from(part);
    let (offset, scale, yaw) = if t.cut {
        (
            vec2(0.22 * side, 0.07 * side.abs()),
            vec3(0.17, 0.048, 0.056),
            side * 0.63,
        )
    } else {
        let size = if part == 0 { 0.19 } else { 0.084 };
        (
            vec2(0.175 * side, 0.14 * side.abs()),
            vec3(size, 0.027, size * 0.82),
            0.34 + side,
        )
    };
    let pos = t.pos + offset;
    on_snow(pos, cabin::lift(pos) + 0.035, scale, yaw)
}

fn beacon(pos: Vec2, phrase: Phrase, part: i8, t: f32) -> Transform {
    let side = f32::from(part);
    let (x, y, w, h, angle) = match (phrase, part) {
        (_, 0) => (0., 0., 0.058, 0.62, 0.),
        (Phrase::Help, _) => (0.145 * side, 0.1, 0.26, 0.085, 0.),
        (Phrase::Supplies, _) => (0.11 * side, 0.18, 0.16, 0.21, 0.),
        (Phrase::Danger, _) => (0.17 * side, 0.13, 0.076, 0.4, side * 0.38),
        (Phrase::Gather, _) => (0.115 * side, -0.20, 0.065, 0.32, -side * 0.78),
    };
    let turn = Quat::from_rotation_y(t * 1.25);
    let height = cabin::lift(pos) + 1.94 + (t * 3.6).sin() * 0.10;
    Transform::from_translation(at(pos, height) + turn * vec3(x, y, 0.))
        .with_rotation(turn * Quat::from_rotation_z(angle))
        .with_scale(vec3(w, h, 0.085))
}

fn present(
    frame: Res<Frame>,
    game: Res<Game>,
    desk: Res<Desk>,
    inks: Res<Inks>,
    mut signs: Query<(
        &Sign,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
        &mut Visibility,
    )>,
) {
    let traces: [_; TRACES] = std::array::from_fn(|n| social::trace(&game, desk.me, n));
    for (sign, mut transform, mut material, mut visibility) in &mut signs {
        let visible = match *sign {
            _ if game.phase != Phase::Playing => None,
            Sign::Clue(n, part) => traces[n]
                .filter(|t| Room::at(t.pos) == frame.room)
                .map(|t| (clue(t, part), if t.cut { &inks.wire } else { &inks.blood })),
            Sign::Beacon(i, part) => social::call(&game, desk.me, i).and_then(|c| {
                let pos = c.pos.filter(|&p| Room::at(p) == frame.room)?;
                Some((
                    beacon(pos, c.phrase, part, frame.seconds),
                    &inks.calls[c.phrase as usize],
                ))
            }),
        };
        if let Some((pose, paint)) = visible {
            transform.set_if_neq(pose);
            if material.0 != *paint {
                material.0 = paint.clone();
            }
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
