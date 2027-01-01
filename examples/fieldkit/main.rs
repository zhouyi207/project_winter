//! Interactive GLB inspector. `--capture DIR [id]` renders the same gallery offscreen.

mod camp;
mod capture;
mod panel;
mod stage;

use bevy::{
    app::ScheduleRunnerPlugin, mesh::skinning::SkinnedMesh, prelude::*, render::RenderPlugin,
    window::ExitCondition, winit::WinitPlugin, world_serialization::WorldInstanceReady,
};
use serde::Deserialize;
use std::{env, fs, path::PathBuf, time::Duration};

#[derive(Deserialize)]
struct Lod {
    file: String,
    bounds: [[f32; 3]; 2],
    triangles: usize,
    vertices: usize,
    primitives: usize,
    bytes: usize,
}

#[derive(Deserialize)]
struct Clip {
    name: String,
    seconds: f32,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
    bones: usize,
    clips: Vec<Clip>,
    lods: [Lod; 2],
}

#[derive(Resource)]
struct Catalog(Vec<Item>);

#[derive(Resource, Default, PartialEq, Clone, Copy)]
struct View {
    item: usize,
    lod: usize,
    clip: usize,
    paused: bool,
    skeleton: bool,
    camp: bool,
}

#[derive(Component)]
struct DisplayRoot {
    view: View,
}

#[derive(Component)]
struct Exhibit {
    key: (usize, usize),
    ready: bool,
}

#[derive(Component)]
struct Motion {
    item: usize,
    nodes: Vec<AnimationNodeIndex>,
    active: Option<usize>,
}

fn main() -> AppExit {
    let mut args = env::args_os().skip(1);
    let capture = match (args.next(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some(flag), Some(path), id) if flag == "--capture" && args.next().is_none() => {
            Some((PathBuf::from(path), id))
        }
        _ => {
            eprintln!("cargo run --example fieldkit [-- --capture DIR [id]]");
            return AppExit::error();
        }
    };
    let assets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets");
    let bytes = fs::read(assets.join("fieldkit/catalog.json")).expect("Run python3 art/build.py");
    let catalog = Catalog(serde_json::from_slice(&bytes).expect("Invalid fieldkit catalog"));
    let mut app = App::new();
    let plugins = DefaultPlugins.set(AssetPlugin {
        file_path: assets.to_string_lossy().into_owned(),
        ..default()
    });
    if let Some((dir, id)) = capture {
        let id = id.as_deref().map(|s| s.to_string_lossy());
        if let Some(name) = &id
            && !catalog.0.iter().any(|entry| entry.id == *name)
        {
            eprintln!("Unknown fieldkit asset: {name}");
            return AppExit::error();
        }
        app.add_plugins(
            plugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .set(RenderPlugin {
                    synchronous_pipeline_compilation: true,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::from_millis(16)))
        .insert_resource(capture::Batch::new(dir, &catalog, id.as_deref()))
        .add_systems(Update, capture::record.before(load_item));
    } else {
        app.add_plugins(plugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "FIELDKIT  /  雪野资产库".into(),
                resolution: (1280, 800).into(),
                ..default()
            }),
            ..default()
        }))
        .add_systems(Update, panel::input.before(load_item));
    }
    app.insert_resource(catalog)
        .init_resource::<View>()
        .init_resource::<stage::Orbit>()
        .add_systems(Startup, (stage::setup, panel::setup).chain())
        .add_systems(
            Update,
            (load_item, playback, stage::orbit, panel::refresh).chain(),
        )
        .add_systems(PostUpdate, stage::bones.after(TransformSystems::Propagate))
        .run()
}

fn load_item(
    mut commands: Commands,
    view: Res<View>,
    catalog: Res<Catalog>,
    server: Res<AssetServer>,
    existing: Query<(Entity, &DisplayRoot)>,
    mut orbit: ResMut<stage::Orbit>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if !view.is_changed() {
        return;
    }
    let key = (view.item, view.lod);
    if let Ok((entity, previous)) = existing.single() {
        let old = previous.view;
        if (old.item, old.lod, old.camp) == (view.item, view.lod, view.camp) {
            return;
        }
        if old.item != view.item || old.camp != view.camp {
            *orbit = default();
        }
        commands.entity(entity).despawn();
    }
    let root = commands
        .spawn((
            DisplayRoot { view: *view },
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    if view.camp {
        camp::populate(
            &mut commands,
            root,
            &catalog,
            &server,
            &mut meshes,
            &mut materials,
        );
        return;
    }
    let item = &catalog.0[view.item];
    let path = format!("fieldkit/{}", item.lods[view.lod].file);
    commands
        .spawn((
            ChildOf(root),
            Exhibit { key, ready: false },
            WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(path))),
            stage::placement(item),
        ))
        .observe(ready);
}

fn ready(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    mut exhibits: Query<&mut Exhibit>,
    children: Query<&Children>,
    players: Query<Entity, With<AnimationPlayer>>,
    meshes: Query<Option<&SkinnedMesh>, With<Mesh3d>>,
    catalog: Res<Catalog>,
    server: Res<AssetServer>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let mut exhibit = exhibits.get_mut(event.entity).unwrap();
    let item = &catalog.0[exhibit.key.0];
    let lod = &item.lods[exhibit.key.1];
    let mut primitives = 0;
    let mut player = None;
    for child in children.iter_descendants(event.entity) {
        if let Ok(skin) = meshes.get(child) {
            assert_eq!(
                skin.map_or(0, |s| s.joints.len()),
                item.bones,
                "{}",
                lod.file
            );
            primitives += 1;
        }
        if players.contains(child) {
            player = Some(child);
        }
    }
    assert_eq!(primitives, lod.primitives, "{}", lod.file);
    if !item.clips.is_empty() {
        let (graph, nodes) = AnimationGraph::from_clips((0..item.clips.len()).map(|i| {
            server.load(GltfAssetLabel::Animation(i).from_asset(format!("fieldkit/{}", lod.file)))
        }));
        commands
            .entity(player.expect("Animation root missing"))
            .insert((
                AnimationGraphHandle(graphs.add(graph)),
                Motion {
                    item: exhibit.key.0,
                    nodes,
                    active: None,
                },
            ));
    }
    exhibit.ready = true;
}

fn playback(
    view: Res<View>,
    catalog: Res<Catalog>,
    batch: Option<Res<capture::Batch>>,
    mut actors: Query<(&mut AnimationPlayer, &mut Motion)>,
) {
    let index = if view.camp { 0 } else { view.clip };
    for (mut player, mut motion) in &mut actors {
        let node = motion.nodes[index];
        if motion.active != Some(index) {
            // Paused clips still contribute pose weights. Inspect exactly one at a time.
            player.stop_all();
            player.start(node).repeat();
            motion.active = Some(index);
        } else if !view.is_changed() {
            continue;
        }
        let clip = player.animation_mut(node).unwrap();
        if batch.is_some() {
            let sample = &catalog.0[motion.item].clips[index];
            let phase = match sample.name.as_str() {
                "Punch" | "Chop" | "Slash" | "Bash" | "Dig" | "Mine" | "Thrust" => 14. / 24.,
                "Lift" => 0.21,
                "Gather" | "Rescue" | "Place" | "Reel" | "Eat" | "Treat" | "Lever" | "Pour" => 0.51,
                "Flinch" => 0.18,
                _ => 0.28,
            };
            clip.set_seek_time(sample.seconds * phase);
            clip.pause();
        } else if view.paused && !view.camp {
            clip.pause();
        } else {
            clip.resume();
        }
    }
}
