use super::*;
use crate::menu::Mode;
use bevy::app::AnimationSystems;
use std::time::Duration;
use winter_sim::wildlife::{Animal, Behavior, HALF_ARC, Species};

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn)
        .add_systems(PostUpdate, animate.before(AnimationSystems))
        .add_systems(PostUpdate, present.in_set(Present));
}

#[derive(Component)]
struct Creature {
    index: usize,
    graph: AnimationGraphHandle,
    nodes: [AnimationNodeIndex; 3],
}

#[derive(Component)]
struct Motion {
    index: usize,
    nodes: [AnimationNodeIndex; 3],
    current: Option<usize>,
}

#[derive(Component)]
struct Warning(usize);

// Local +Z is the locked direction of the strike. The pale outer edge is the
// actual reach, not a pulse that could suggest a smaller safe distance.
fn warning_mesh() -> Mesh {
    const STEPS: u32 = 24;
    let mut points = Vec::with_capacity((STEPS as usize + 1) * 3);
    let mut colors = Vec::<[f32; 4]>::with_capacity(points.capacity());
    let mut indices = Vec::with_capacity(STEPS as usize * 12);
    for step in 0..=STEPS {
        let angle = HALF_ARC * (2. * step as f32 / STEPS as f32 - 1.);
        let (x, z) = angle.sin_cos();
        for (r, alpha) in [(0.12, 0.1), (0.92, 0.38), (1., 0.94)] {
            points.push([x * r, 0., z * r]);
            colors.push([1., 0.052, 0.012, alpha]);
        }
        if step < STEPS {
            for i in [step * 3, step * 3 + 1] {
                indices.extend_from_slice(&[i, i + 1, i + 3, i + 3, i + 1, i + 4]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
    .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
    .with_inserted_indices(Indices::U32(indices))
}

fn spawn(
    mut commands: Commands,
    game: Res<Game>,
    shapes: Res<Shapes>,
    server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
) {
    let fan = meshes.add(warning_mesh());
    let red = paints.add(StandardMaterial {
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        depth_bias: 2.,
        ..default()
    });
    for (species, file, shade) in [
        (Species::Wolf, "fieldkit/wolf.glb", vec3(1.45, 1., 2.2)),
        (Species::Bear, "fieldkit/bear.glb", vec3(2.1, 1., 3.1)),
        (Species::Rabbit, "fieldkit/rabbit.glb", vec3(0.83, 1., 1.1)),
    ] {
        let root = WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(file)));
        let (graph, nodes) = AnimationGraph::from_clips(
            [0, 1, 2].map(|i| server.load(GltfAssetLabel::Animation(i).from_asset(file))),
        );
        let graph = AnimationGraphHandle(graphs.add(graph));
        let nodes = [nodes[0], nodes[1], nodes[2]];
        for (index, a) in game
            .animals
            .iter()
            .enumerate()
            .filter(|(_, a)| a.kind == species)
        {
            let mut root = commands.spawn((
                Creature {
                    index,
                    graph: graph.clone(),
                    nodes,
                },
                root.clone(),
                Visibility::Hidden,
                Transform::IDENTITY,
            ));
            root.observe(bind)
                .with_child(shapes.contact(Transform::from_xyz(0., 0.015, 0.).with_scale(shade)));
            if species != Species::Rabbit {
                let pose = Transform::from_xyz(0., 0.045, 0.).with_scale(Vec3::splat(a.reach()));
                root.with_child((
                    Warning(index),
                    object(&fan, &red, pose),
                    NotShadowCaster,
                    Visibility::Hidden,
                ));
            }
        }
    }
}

fn bind(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    creatures: Query<&Creature>,
    children: Query<&Children>,
    players: Query<(), With<AnimationPlayer>>,
) {
    let animal = creatures.get(event.entity).unwrap();
    let player = children
        .iter_descendants(event.entity)
        .find(|&e| players.contains(e))
        .expect("animal armature");
    commands.entity(player).insert((
        animal.graph.clone(),
        AnimationTransitions::new(),
        Motion {
            index: animal.index,
            nodes: animal.nodes,
            current: None,
        },
    ));
}

fn nearby(a: &Animal, focus: Vec2) -> bool {
    a.hp > 0 && a.pos.distance_squared(focus) < 25. * 25.
}

fn animate(
    game: Res<Game>,
    desk: Res<Desk>,
    mut players: Query<(&mut AnimationPlayer, &mut AnimationTransitions, &mut Motion)>,
) {
    let focus = game.players[desk.me].pos;
    let paused = game.phase != Phase::Playing || desk.mode == Mode::Solo && desk.overlay_open();
    for (mut player, mut transitions, mut motion) in &mut players {
        let a = &game.animals[motion.index];
        if game.phase == Phase::Lobby || !nearby(a, focus) {
            if motion.current.is_some() {
                player.stop_all();
                motion.current = None;
            }
            continue;
        }
        let (clip, rate) = match a.behavior {
            Behavior::Idle => (0, 1.),
            Behavior::Roam => (
                1,
                if a.kind == Species::Rabbit {
                    0.61
                } else {
                    0.48
                },
            ),
            Behavior::Flee | Behavior::Pursue(_) => (
                1,
                match a.kind {
                    Species::Wolf => 1.85,
                    Species::Bear => 1.51,
                    Species::Rabbit => 2.2,
                },
            ),
            Behavior::Strike { .. } => (2, 0.),
        };
        let node = motion.nodes[clip];
        let animation = if motion.current == Some(clip) {
            player.animation_mut(node).unwrap()
        } else {
            motion.current = Some(clip);
            let animation = transitions.play(&mut player, node, Duration::from_millis(90));
            if clip == 0 {
                animation.set_seek_time(motion.index as f32 * 0.13);
            }
            animation.repeat()
        };
        if let Some(phase) = a.strike_phase() {
            animation.set_seek_time(phase);
        }
        animation.set_speed(if paused { 0. } else { rate });
    }
}

fn present(
    game: Res<Game>,
    frame: Res<Frame>,
    time: Res<Time>,
    mut models: Query<(&Creature, &mut Transform, &mut Visibility)>,
    mut warnings: Query<(&Warning, &mut Visibility), Without<Creature>>,
) {
    let blend = 1. - (-21. * time.delta_secs()).exp();
    for (model, mut pose, mut vis) in &mut models {
        let a = &game.animals[model.index];
        if game.phase == Phase::Lobby || frame.room != Room::Outside || !nearby(a, frame.focus) {
            vis.set_if_neq(Visibility::Hidden);
            continue;
        }
        let mut next = on_snow(a.pos, 0., Vec3::ONE, a.yaw);
        if *vis != Visibility::Hidden
            && !matches!(a.behavior, Behavior::Strike { .. })
            && pose.translation.distance_squared(next.translation) < 4.
        {
            next.translation = pose.translation.lerp(next.translation, blend);
            next.rotation = pose.rotation.slerp(next.rotation, blend);
        }
        vis.set_if_neq(Visibility::Inherited);
        pose.set_if_neq(next);
    }
    for (warning, mut vis) in &mut warnings {
        let winding_up =
            matches!(game.animals[warning.0].behavior, Behavior::Strike { clock, .. } if clock < 0);
        vis.set_if_neq(if winding_up {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}
