use super::*;
use winter_sim::{
    evac, explore,
    quest::{self, Motor},
};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, props).add_systems(
        PostUpdate,
        present.after(actors::follow_hands).in_set(Present),
    );
}

#[derive(Component, Clone, Copy)]
enum Prop {
    Note(usize),
    Flag,
    Drift(bool),
    Engine,
    Console(bool),
    Lamp(bool),
    Cable(u8),
    Burner,
    Puff(u8),
}

const PUFFS: u8 = 9;

fn props(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let metal = matte(&mut materials, Color::srgb_u8(46, 62, 72));
    let rim = matte(&mut materials, Color::srgb_u8(142, 158, 161));
    let paper = matte(&mut materials, Color::srgb_u8(247, 225, 169));
    let snow = matte(&mut materials, Color::srgb_u8(198, 219, 231));
    let red = luminous(&mut materials, Color::srgb_u8(244, 52, 29));
    let blue = luminous(&mut materials, Color::srgb_u8(30, 179, 255));
    let green = luminous(&mut materials, Color::srgb_u8(54, 247, 173));
    let haze = materials.add(StandardMaterial {
        base_color: Color::srgba(0.91, 0.23, 0.09, 0.60),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let block = |paint: &Paint, x, y, z, w, h, d| {
        object(
            &shapes.cube,
            paint,
            Transform::from_xyz(x, y, z).with_scale(vec3(w, h, d)),
        )
    };
    let root = |prop| (prop, Transform::IDENTITY, Visibility::Hidden);
    for i in 0..2 {
        commands.spawn(root(Prop::Note(i))).with_children(|c| {
            c.spawn((block(&paper, 0., 0., 0., 0.44, 0.31, 0.04), shared_layers()));
            for row in [-0.05, 0.05] {
                c.spawn((
                    block(&metal, -0.04, row, 0., 0.23, 0.027, 0.05),
                    shared_layers(),
                ));
            }
            c.spawn((
                block(&red, 0.14, -0.06, 0., 0.077, 0.077, 0.06),
                shared_layers(),
            ));
        });
    }
    commands.spawn(root(Prop::Flag)).with_children(|c| {
        c.spawn(block(&metal, 0., 1.17, 0., 0.078, 2.43, 0.078));
        c.spawn(block(&red, 0.44, 2.06, 0., 0.86, 0.47, 0.05));
        c.spawn(block(&paper, 0.13, 2.06, 0., 0.1, 0.48, 0.055));
        c.spawn(block(&rim, 0., 0.12, 0., 0.5, 0.24, 0.5));
    });
    for east in [false, true] {
        commands.spawn((
            Prop::Drift(east),
            object(&shapes.sphere, &snow, Transform::IDENTITY),
            Visibility::Hidden,
        ));
        commands
            .spawn(root(Prop::Console(east)))
            .with_children(|c| {
                c.spawn(block(&metal, 0., 0.48, 0., 0.14, 1., 0.14));
                c.spawn(block(&rim, 0., 0.88, 0., 0.75, 0.51, 0.37));
                c.spawn(block(&metal, 0., 0.9, 0., 0.6, 0.33, 0.39));
                c.spawn(block(&shapes.orange, 0., 0.92, 0., 0.41, 0.13, 0.44));
            });
        commands.spawn((
            Prop::Lamp(east),
            object(&shapes.sphere, &green, Transform::IDENTITY),
            Visibility::Hidden,
        ));
    }
    commands.spawn(root(Prop::Engine)).with_children(|c| {
        c.spawn((
            block(&metal, 0., 0.21, 0., 0.76, 0.36, 0.48),
            shared_layers(),
        ));
        c.spawn((
            block(&shapes.orange, 0., 0.09, 0., 0.80, 0.085, 0.5),
            shared_layers(),
        ));
        for side in [-1., 1.] {
            c.spawn((
                block(&rim, 0.46 * side, 0.28, 0., 0.23, 0.065, 0.1),
                shared_layers(),
            ));
            c.spawn((
                block(&metal, 0.56 * side, 0.28, 0., 0.067, 0.086, 0.33),
                shared_layers(),
            ));
        }
        for x in [-0.22, 0., 0.22] {
            c.spawn((block(&rim, x, 0.4, 0., 0.153, 0.15, 0.41), shared_layers()));
        }
    });
    for (j, paint) in [&red, &shapes.gold, &blue].into_iter().enumerate() {
        commands.spawn((
            Prop::Cable(j as u8),
            object(&shapes.cube, paint, Transform::IDENTITY),
            Visibility::Hidden,
        ));
    }
    commands.spawn(root(Prop::Burner)).with_children(|c| {
        c.spawn(block(&metal, 0., 0.25, 0., 0.51, 0.51, 0.51));
        c.spawn(block(&shapes.orange, 0., 0.54, 0., 0.46, 0.11, 0.46));
    });
    for n in 0..PUFFS {
        commands.spawn((
            Prop::Puff(n),
            object(&shapes.sphere, &haze, Transform::IDENTITY),
            Visibility::Hidden,
            NotShadowCaster,
        ));
    }
}

fn present(
    game: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    load: Res<actors::LoadPose>,
    mut props: Query<(&Prop, &mut Transform, &mut Visibility)>,
) {
    let q = &game.quest;
    let viewer = evac::watch(&game, desk.me);
    let t = frame.seconds;
    let burner = q.fuel_site().position()
        + if q.fuel_site() == Site::Plane {
            vec2(2.1, -1.6)
        } else {
            vec2(0., -2.)
        };
    for (&prop, mut pose, mut visibility) in &mut props {
        let next = match prop {
            _ if game.phase == Phase::Lobby => None,
            Prop::Note(n) if !q.notes[n] => {
                let spot = explore::clue_spot(q.huts[n] as usize);
                Some(placed(
                    spot,
                    1.35 + (t * 3.).sin() * 0.08,
                    Vec3::ONE,
                    t * 0.8,
                ))
            }
            Prop::Flag if q.motor != Motor::Installed => Some(placed(q.flag, 0., Vec3::ONE, 0.)),
            Prop::Drift(east) if q.motor == Motor::Buried => {
                Some(on_snow(q.mound(east), 0.04, vec3(1.03, 0.39, 0.87), 0.))
            }
            Prop::Engine => match q.motor {
                Motor::Defend(_) => Some(placed(q.mound(q.east), 0., Vec3::ONE, 0.)),
                Motor::Ground(p) => Some(load.0.unwrap_or_else(|| placed(p, 0.03, Vec3::ONE, 0.))),
                Motor::Carried(i)
                    if game.active(i) && (viewer == i || game.visible_to(viewer, i)) =>
                {
                    load.0
                }
                _ => None,
            },
            Prop::Console(east) => Some(placed(quest::panel(east), 0., Vec3::ONE, 0.)),
            Prop::Lamp(east) if q.synced || q.clamps[east as usize] > 0 => {
                Some(placed(quest::panel(east), 1.24, Vec3::splat(0.13), 0.))
            }
            Prop::Cable(n) if q.terminals[n as usize] < q.connected => Some(placed(
                Site::Generator.position() + vec2((n as f32 - 1.) * 0.25, -0.85),
                1.14,
                vec3(0.08, 0.73, 0.09),
                0.,
            )),
            Prop::Burner if q.fueled => Some(placed(burner, 0., Vec3::ONE, 0.)),
            Prop::Puff(n) if q.smoke.is_some() && !q.signaled() && !game.storm() => {
                let age = (t * 0.32 + f32::from(n) / f32::from(PUFFS)).fract();
                let drift = vec2(1.5 + frame.breeze, (t + age * 5.).sin() * 0.63) * age;
                let mut puff = placed(
                    burner,
                    0.65 + age * 5.6,
                    Vec3::splat(0.18 + age * 0.91),
                    age * TAU,
                );
                puff.translation += vec3(drift.x, 0., drift.y);
                Some(puff)
            }
            _ => None,
        };
        if let Some(next) = next.filter(|t| Room::at(t.translation.xz()) == frame.room) {
            pose.set_if_neq(next);
            visibility.set_if_neq(Visibility::Inherited);
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
