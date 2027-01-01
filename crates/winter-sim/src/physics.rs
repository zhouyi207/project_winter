use crate::{
    cabin,
    game::*,
    obstacles::{self, Barrier, RADIUS},
    terrain,
};
use avian3d::{
    parry::{
        shape::{HeightField, HeightFieldFlags, SharedShape},
        utils::Array2,
    },
    physics_transform::PhysicsTransformConfig,
    prelude::*,
};
use bevy::prelude::*;
use bevy_tnua::{builtins::TnuaBuiltinWalkConfig, prelude::*};
use bevy_tnua_avian3d::TnuaAvian3dPlugin;

/// Velocities in world X/Z, supplied only by the local authority each fixed tick.
#[derive(Resource, Default)]
pub struct Drive(pub Option<[Vec2; SEATS]>);

#[derive(TnuaScheme)]
#[scheme(basis = TnuaBuiltinWalk)]
enum Survivor {}

#[derive(Component)]
struct Seat(usize);

#[derive(Component)]
enum Gate {
    Bridge,
    Bunker,
}

const FLOAT_HEIGHT: f32 = 0.96;

pub fn plugin(app: &mut App) {
    // These bodies are simulation-only. The scene interpolates Game, never the
    // other way around, so don't propagate the whole render hierarchy per tick.
    app.insert_resource(PhysicsTransformConfig {
        propagate_before_physics: false,
        transform_to_position: false,
        ..default()
    })
    .add_plugins((
        PhysicsPlugins::default(),
        TnuaControllerPlugin::<Survivor>::new(PhysicsSchedule),
        TnuaAvian3dPlugin::new(PhysicsSchedule),
    ))
    .insert_resource(SubstepCount(2))
    .init_resource::<Drive>()
    .add_systems(Startup, spawn_world)
    .configure_sets(
        FixedPostUpdate,
        PhysicsSystems::StepSimulation.run_if(driving),
    )
    .add_systems(
        FixedPostUpdate,
        (
            reconcile.in_set(PhysicsSystems::First),
            gates.in_set(PhysicsSystems::First),
            commit.in_set(PhysicsSystems::Last).run_if(driving),
        ),
    )
    .add_systems(PhysicsSchedule, steer.in_set(TnuaUserControlsSystems));
}

fn driving(game: Res<Game>, drive: Res<Drive>) -> bool {
    drive.0.is_some() && game.phase == Phase::Playing
}

fn floor(p: Vec2) -> f32 {
    terrain::height(p) + cabin::lift(p)
}

fn ground() -> Collider {
    // A single continuous surface (including the cabin ramp) prevents a ground
    // sensor seeing snow through the floor. Parry indexes its rows along Z.
    let half = EDGE - Vec2::splat(0.5);
    let heights = Array2::from_fn(
        (4. * half.y) as usize + 1,
        (4. * half.x) as usize + 1,
        |z, x| {
            let p = vec2(x as f32, z as f32) * 0.5 - half;
            floor(p)
        },
    );
    SharedShape::new(HeightField::with_flags(
        heights,
        vec3(half.x * 2., 1., half.y * 2.),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    ))
    .into()
}

impl Barrier {
    fn body(self) -> (Position, Rotation, Collider) {
        // Span the full relief at both ends of an obstacle, including the drop
        // at the cliff. These are barriers, not surfaces one can climb onto.
        let height = 12.;
        let (p, yaw, collider) = match self {
            Self::Round { center, radius, .. } => (center, 0., Collider::cylinder(radius, height)),
            Self::Wall { center, half, axis } => (
                center,
                -axis.to_angle(),
                Collider::cuboid(2. * half.x, height, 2. * half.y),
            ),
        };
        (
            Position::from_xyz(p.x, terrain::height(p), p.y),
            Rotation(Quat::from_rotation_y(yaw)),
            collider,
        )
    }
}

fn standing_at(p: Vec2) -> Position {
    Position::from_xyz(p.x, floor(p) + FLOAT_HEIGHT, p.y)
}

fn spawn_world(
    mut commands: Commands,
    game: Res<Game>,
    mut configs: ResMut<Assets<SurvivorConfig>>,
) {
    commands.spawn((RigidBody::Static, ground()));
    for (gate, barrier) in [
        (Gate::Bridge, obstacles::bridge_gate()),
        (Gate::Bunker, obstacles::bunker_gate()),
    ] {
        commands.spawn((
            gate,
            RigidBody::Static,
            barrier.body(),
            CollisionLayers::DEFAULT,
        ));
    }
    for barrier in obstacles::all() {
        commands.spawn((RigidBody::Static, barrier.body()));
    }
    let config = configs.add(SurvivorConfig {
        basis: TnuaBuiltinWalkConfig {
            speed: 1., // Drive already contains metres per second.
            float_height: FLOAT_HEIGHT,
            acceleration: 130.,
            air_acceleration: 80.,
            ..default()
        },
    });
    for (seat, player) in game.players.iter().enumerate() {
        commands.spawn((
            Seat(seat),
            RigidBody::Dynamic,
            standing_at(player.pos),
            Collider::capsule(RADIUS, 0.82),
            // Scenery uses the default layer; crew never block one another.
            CollisionLayers::from_bits(0b10, 0b01),
            LockedAxes::ROTATION_LOCKED,
            SleepingDisabled,
            Friction::ZERO.with_combine_rule(CoefficientCombine::Multiply),
            TnuaController::<Survivor>::default(),
            TnuaConfig::<Survivor>(config.clone()),
        ));
    }
}

// Reconcile against the actual collider, including resets and new rounds.
fn gates(mut commands: Commands, game: Res<Game>, gates: Query<(Entity, &CollisionLayers, &Gate)>) {
    for (entity, current, gate) in &gates {
        let opened = match gate {
            Gate::Bridge => game.built(Site::Bridge),
            Gate::Bunker => game.explore.open,
        };
        let layers = if opened {
            CollisionLayers::NONE
        } else {
            CollisionLayers::DEFAULT
        };
        if *current != layers {
            commands.entity(entity).insert(layers);
        }
    }
}

fn reconcile(
    game: Res<Game>,
    drive: Res<Drive>,
    mut active: Local<bool>,
    mut bodies: Query<(
        &Seat,
        &mut Position,
        &mut LinearVelocity,
        &mut TnuaController<Survivor>,
    )>,
) {
    let was_active = *active;
    *active = drive.0.is_some() && game.phase == Phase::Playing;
    if !*active {
        return;
    }
    for (seat, mut position, mut velocity, mut controller) in &mut bodies {
        let player = &game.players[seat.0];
        // The previous writeback copied this exact X/Z. A mismatch means the
        // game reset the position, not a new movement command.
        if !was_active || player.pos != position.xz() {
            *position = standing_at(player.pos);
            velocity.0 = Vec3::ZERO;
            *controller = default();
        }
    }
}

fn steer(
    game: Res<Game>,
    drive: Res<Drive>,
    mut bodies: Query<(&Seat, &mut TnuaController<Survivor>)>,
) {
    let desired = drive.0.as_ref().unwrap();
    for (seat, mut controller) in &mut bodies {
        controller.initiate_action_feeding();
        controller.basis.desired_motion = if game.players[seat.0].hp > 0. {
            let v = desired[seat.0];
            vec3(v.x, 0., v.y)
        } else {
            Vec3::ZERO
        };
    }
}

fn commit(mut game: ResMut<Game>, bodies: Query<(&Seat, &Position)>) {
    for (seat, position) in &bodies {
        let player = &mut game.players[seat.0];
        if player.hp > 0. {
            let next = position.xz();
            player.speed = next.distance(player.pos) / TICK;
            player.pos = next;
        } else {
            player.speed = 0.;
        }
    }
}
