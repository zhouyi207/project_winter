use super::*;
use winter_sim::{evac, scout};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, pennants)
        .add_systems(PostUpdate, update.in_set(Present));
}

#[derive(Component)]
struct Flag {
    owner: usize,
    panel: bool,
}

#[derive(Resource)]
struct Cloth([Paint; SEATS]);

fn pennants(
    mut commands: Commands,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let poles = matte(&mut materials, Color::srgb_u8(74, 51, 42));
    let cloth = Cloth(COLORS.map(|[r, g, b]| luminous(&mut materials, Color::srgb_u8(r, g, b))));
    for owner in 0..SEATS {
        for panel in [false, true] {
            commands.spawn((
                Flag { owner, panel },
                object(&shapes.cube, &poles, Transform::IDENTITY),
                Visibility::Hidden,
                NotShadowCaster,
            ));
        }
    }
    commands.insert_resource(cloth);
}

fn update(
    game: Res<Game>,
    desk: Res<Desk>,
    frame: Res<Frame>,
    cloth: Res<Cloth>,
    mut flags: Query<(
        &Flag,
        &mut Visibility,
        &mut Transform,
        &mut MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let me = evac::watch(&game, desk.me);
    for (flag, mut visible, mut pose, mut material) in &mut flags {
        let Some(pos) = scout::flag(&game, me, flag.owner)
            .filter(|_| game.phase == Phase::Playing && frame.room == Room::Outside)
        else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        visible.set_if_neq(Visibility::Inherited);
        let next = if flag.panel {
            let color = &cloth.0[desk.suits[flag.owner]];
            if material.0 != *color {
                material.0 = color.clone();
            }
            let yaw = 0.34 + 0.17 * (frame.seconds * 3. + pos.x).sin();
            let mut panel = placed(pos, 1.23, vec3(0.56, 0.31, 0.036), yaw);
            panel.translation += panel.rotation * Vec3::X * 0.28;
            panel
        } else {
            placed(pos, 0.68, vec3(0.047, 1.47, 0.047), 0.)
        };
        pose.set_if_neq(next);
    }
}
