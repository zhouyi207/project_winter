mod actors;
mod arsenal;
pub(crate) mod camera;
mod coast;
mod drops;
mod evac;
mod explore;
mod fieldwork;
mod firelight;
mod fishing;
mod fronts;
mod markers;
mod quest;
mod scenery;
mod scout;
mod shelters;
mod social;
mod weather;
mod wildlife;
mod workshop;

use crate::{menu::Desk, view::Room};
pub(crate) use actors::Footfalls;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::RenderLayers,
    light::NotShadowCaster,
    mesh::Indices,
    prelude::*,
    render::render_resource::PrimitiveTopology,
    shape::{Aabb3d, RayCast3d},
    world_serialization::WorldInstanceReady,
};
pub(crate) use evac::Fleet;
use std::f32::consts::{FRAC_PI_2, TAU};
use winter_sim::{
    cabin,
    game::*,
    island::{self, Scatter},
    terrain,
};

pub fn plugin(app: &mut App) {
    app.add_systems(PreStartup, prepare)
        .add_plugins((
            camera::plugin,
            coast::plugin,
            scenery::plugin,
            shelters::plugin,
            actors::plugin,
            drops::plugin,
            firelight::plugin,
            fishing::plugin,
            markers::plugin,
            weather::plugin,
            wildlife::plugin,
        ))
        .add_plugins((
            explore::plugin,
            fieldwork::plugin,
            scout::plugin,
            quest::plugin,
            arsenal::plugin,
            fronts::plugin,
            workshop::plugin,
            social::plugin,
            evac::plugin,
        ));
}

// Camera interpolation publishes one frame before the world reads it.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Present;

#[derive(Resource, Default)]
struct Frame {
    lobby: Option<bool>,
    seconds: f32,
    breeze: f32,
    storm: f32,
    pos: [Vec2; SEATS],
    bunk: [f32; SEATS],
    lag: f32,
    // Last tick actually seen through this lens. None on a cut or reconnect.
    since: Option<u64>,
    focus: Vec2,
    rooms: [Room; SEATS],
    room: Room,
    sight: Vec3,
    stairs: bool,
}

impl Frame {
    // Same sub-tick position as the tool animation. Neither pause nor
    // repeatedly displaying a visitor snapshot can restart the effect.
    fn age(&self, game: &Game, tick: u64) -> f32 {
        ((game.elapsed_ticks() - tick + 1) as f32 * TICK - self.lag).max(0.)
    }
}

pub(crate) fn at(p: Vec2, y: f32) -> Vec3 {
    vec3(p.x, terrain::height(p) + y, p.y)
}

fn placed(p: Vec2, y: f32, scale: Vec3, yaw: f32) -> Transform {
    Transform::from_translation(at(p, y))
        .with_rotation(Quat::from_rotation_y(yaw))
        .with_scale(scale)
}

fn on_snow(p: Vec2, y: f32, scale: Vec3, yaw: f32) -> Transform {
    let mut pose = placed(p, y, scale, yaw);
    pose.rotation = terrain::tilt(p) * pose.rotation;
    pose
}

fn scene(server: &AssetServer, file: &'static str, transform: Transform) -> impl Bundle + use<> {
    (
        WorldAssetRoot(server.load(GltfAssetLabel::Scene(0).from_asset(file))),
        transform,
    )
}

type Paint = Handle<StandardMaterial>;
fn object(mesh: &Handle<Mesh>, paint: &Paint, transform: Transform) -> impl Bundle + use<> {
    (
        Mesh3d(mesh.clone()),
        MeshMaterial3d(paint.clone()),
        transform,
    )
}

fn matte(materials: &mut Assets<StandardMaterial>, color: Color) -> Paint {
    materials.add(StandardMaterial {
        base_color: color,
        perceptual_roughness: 0.96,
        ..default()
    })
}

fn luminous(materials: &mut Assets<StandardMaterial>, color: Color) -> Paint {
    materials.add(StandardMaterial {
        base_color: color,
        unlit: true,
        ..default()
    })
}

// Untagged meshes live outdoors. A building is visible from outside and
// from its own room; the camera always selects exactly one of those layers.
impl Room {
    fn layer(self) -> usize {
        match self {
            Room::Outside => 0,
            Room::Station => 1,
            Room::Hut(i) => 2 + i,
        }
    }

    fn building_layers(self) -> RenderLayers {
        RenderLayers::default().with(self.layer())
    }
}

fn shared_layers() -> RenderLayers {
    (0..2 + island::SHELTERS).collect()
}

#[derive(Resource)]
struct Shapes {
    sphere: Handle<Mesh>,
    cube: Handle<Mesh>,
    plane: Handle<Mesh>,
    shadow: Paint,
    orange: Paint,
    gold: Paint,
}

impl Shapes {
    fn contact(&self, pose: Transform) -> impl Bundle + use<> {
        (object(&self.plane, &self.shadow, pose), NotShadowCaster)
    }
}

fn prepare(
    mut commands: Commands,
    server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.insert_resource(Shapes {
        sphere: meshes.add(Sphere::new(1.).mesh().ico(1).unwrap()),
        cube: meshes.add(Cuboid::default()),
        plane: meshes.add(Plane3d::default().mesh().size(1., 1.)),
        shadow: materials.add(StandardMaterial {
            base_color_texture: Some(server.load("ui/contact.png")),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        orange: luminous(&mut materials, Color::srgb_u8(255, 95, 17)),
        gold: luminous(&mut materials, Color::srgb_u8(255, 224, 95)),
    });
}
