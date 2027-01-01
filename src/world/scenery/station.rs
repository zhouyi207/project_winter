use super::*;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(PostUpdate, station_view.in_set(Present));
}

fn spawn(mut commands: Commands, server: Res<AssetServer>) {
    commands
        .spawn((
            Station,
            scene(
                &server,
                "fieldkit/station.glb",
                placed(BASE, 0., cabin::SCALE, 0.),
            ),
            Cover::new(BASE + vec2(0., -0.61), 5.48, 4.15, 6.46),
        ))
        .observe(station_ready)
        .observe(remember);
    commands.spawn((
        Section::Porch,
        scene(
            &server,
            "fieldkit/radio.glb",
            placed(
                BASE + vec2(1.95, 2.47) * cabin::SCALE.xz(),
                1.474 * cabin::SCALE.y,
                Vec3::ONE,
                -0.35,
            ),
        ),
    ));
}

#[derive(Component)]
pub(super) struct Station;

#[derive(Component)]
enum Section {
    Roof,
    Exterior,
    Porch,
    Wall(Vec2),
    Door,
}

fn station_ready(
    event: On<WorldInstanceReady>,
    children: Query<&Children>,
    names: Query<&Name, Without<Mesh3d>>,
    meshes: Query<(), With<Mesh3d>>,
    mut commands: Commands,
) {
    for e in children.iter_descendants(event.entity) {
        if meshes.contains(e) {
            commands.entity(e).insert(Room::Station.building_layers());
            continue;
        }
        let Ok(name) = names.get(e) else { continue };
        let section = match name.as_str() {
            "NorthWall" => Section::Wall(Vec2::NEG_Y),
            "SouthWall" => Section::Wall(Vec2::Y),
            "WestWall" => Section::Wall(Vec2::NEG_X),
            "EastWall" => Section::Wall(Vec2::X),
            "Roof" => Section::Roof,
            "StormDoor" => Section::Door,
            "Exterior" => Section::Exterior,
            "Porch" => Section::Porch,
            _ => continue,
        };
        commands.entity(e).insert(section);
    }
}

fn station_view(
    frame: Res<Frame>,
    time: Res<Time>,
    mut parts: Query<(&Section, &mut Visibility, &mut Transform)>,
) {
    let direction = frame.sight.xz().normalize_or_zero();
    let inside = frame.room == Room::Station;
    let open = frame.lobby == Some(false)
        && frame
            .pos
            .iter()
            .zip(frame.rooms)
            .any(|(&p, room)| room == frame.room && cabin::near_door(p));
    let obstructs = |normal: Vec2| {
        let near_side = direction.dot(normal) > 0.12;
        if frame.stairs && direction.y < 0. {
            // When looking outwards on the steps the ray crosses both walls.
            near_side || normal == Vec2::Y
        } else {
            inside && near_side
        }
    };
    for (part, mut visible, mut transform) in &mut parts {
        let hidden = match part {
            Section::Roof => inside || frame.stairs,
            Section::Exterior => inside,
            Section::Porch => inside || (frame.stairs && direction.x.abs() > 0.3),
            Section::Wall(normal) => obstructs(*normal),
            Section::Door => {
                let goal = if open { 1.31 } else { 0. };
                let step = time.delta_secs() * 5.8;
                if transform.translation.x != goal {
                    transform.translation.x += (goal - transform.translation.x).clamp(-step, step);
                }
                obstructs(Vec2::Y)
            }
        };
        visible.set_if_neq(if hidden {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
}
