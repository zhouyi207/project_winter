mod accessories;
mod archery;
mod gestures;
mod motion;
mod poses;
mod props;
mod stance;

use super::*;
use bevy::app::AnimationSystems;
use bevy::gltf::Gltf;
use std::sync::OnceLock;
use winter_controls::Settings;
use winter_sim::combat::SWING_TICKS;

pub(super) use archery::string_bow;
pub(super) use gestures::Gestures;
pub(super) use motion::work_tool;
pub(super) use poses::{RIGHT_PALM, aimed, bind_slide};
pub(super) use props::{LoadPose, follow_hands};

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Wardrobe>()
        .init_resource::<Gestures>()
        .init_resource::<Footfalls>()
        .init_resource::<LoadPose>()
        .add_plugins(accessories::plugin)
        .add_systems(Startup, props::prepare)
        .add_systems(Update, cast.after(crate::session::update))
        .add_systems(
            PostUpdate,
            motion::animate.in_set(Present).before(AnimationSystems),
        )
        .add_systems(
            PostUpdate,
            (poses::apply, move_actors, stance::plant, follow_hands)
                .chain()
                .after(AnimationSystems)
                .in_set(Present),
        );
}

// Each suit carries its own imported skeleton and animation target IDs.
const SUITS: [&str; SEATS] = [
    "fieldkit/ranger.glb",
    "fieldkit/guide.glb",
    "fieldkit/gold.glb",
    "fieldkit/violet.glb",
];
#[derive(Component)]
#[require(Visibility)]
pub(super) struct Actor {
    seat: usize,
    suit: usize,
}

#[derive(Clone, Copy)]
pub(crate) struct Footfall {
    pub(crate) pos: Vec2,
    pub(crate) yaw: f32,
    pub(crate) left: bool,
    pub(crate) running: bool,
}

#[derive(Default, Resource)]
pub(crate) struct Footfalls(pub(crate) [Option<Footfall>; SEATS]);

struct Suit {
    model: Handle<Gltf>,
    bank: OnceLock<motion::Bank>,
}

#[derive(Resource)]
pub(super) struct Wardrobe([Suit; SEATS]);

impl FromWorld for Wardrobe {
    fn from_world(world: &mut World) -> Self {
        let server = world.resource::<AssetServer>();
        Self(SUITS.map(|file| Suit {
            model: server.load(file),
            bank: OnceLock::new(),
        }))
    }
}

fn smooth(u: f32) -> f32 {
    u * u * (3. - 2. * u)
}

pub(super) fn cast(
    mut commands: Commands,
    server: Res<AssetServer>,
    game: Res<Game>,
    desk: Res<Desk>,
    prefs: Res<Settings>,
    wardrobe: Res<Wardrobe>,
    time: Res<Time>,
    mut gestures: ResMut<Gestures>,
    mut lineup: Local<[Option<(Entity, usize)>; SEATS]>,
) {
    gestures.update(&game, &desk, prefs.suit, time.delta_secs());
    for (seat, slot) in lineup.iter_mut().enumerate() {
        let requested = if game.phase == Phase::Lobby {
            (seat == 0).then_some(prefs.suit)
        } else {
            Some(desk.suits[seat])
        };
        if slot.map(|(_, suit)| suit) == requested
            || requested
                .is_some_and(|suit| !server.is_loaded_with_dependencies(&wardrobe.0[suit].model))
        {
            continue;
        }
        if let Some((old, _)) = slot.take() {
            commands.entity(old).despawn();
        }
        if let Some(suit) = requested {
            let entity = commands
                .spawn((
                    Actor { seat, suit },
                    scene(&server, SUITS[suit], Transform::IDENTITY),
                ))
                .observe(rig)
                .id();
            *slot = Some((entity, suit));
        }
    }
}

fn rig(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    actors: Query<&Actor>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
    players: Query<(), With<AnimationPlayer>>,
    names: Query<&Name>,
    wardrobe: Res<Wardrobe>,
    models: Res<Assets<Gltf>>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
) {
    let &Actor { seat, suit } = actors.get(event.entity).unwrap();
    let layers = shared_layers();
    let mut player = None;
    let mut joints = [None; poses::JOINTS.len()];
    let mut legs = [None; stance::JOINTS.len()];
    for e in children.iter_descendants(event.entity) {
        if meshes.contains(e) {
            commands.entity(e).insert(layers.clone());
        }
        if player.is_none() && players.contains(e) {
            player = Some(e);
        }
        if let Ok(name) = names.get(e) {
            if let Some(i) = poses::JOINTS
                .iter()
                .position(|&joint| joint == name.as_str())
            {
                joints[i] = Some(e);
            } else if let Some(i) = stance::JOINTS
                .iter()
                .position(|&joint| joint == name.as_str())
            {
                legs[i] = Some(e);
            }
        }
    }
    let player = player.expect("Suit armature");
    let upper = poses::UpperBody(joints.map(|joint| joint.expect("Suit upper body")));
    accessories::bind(&mut commands, seat, &upper);
    commands
        .entity(upper.right_hand())
        .insert((drops::Grip::new(seat, upper.left_hand()), upper));
    commands
        .entity(event.entity)
        .insert(stance::Legs::new(legs));
    let outfit = &wardrobe.0[suit];
    let bank = outfit
        .bank
        .get_or_init(|| motion::Bank::new(models.get(&outfit.model).unwrap(), &clips, &mut graphs));
    commands
        .entity(player)
        .insert((bank.graph.clone(), motion::Motion::new(seat, suit)));
}

// Weapon-local outlets from art/arsenal.py, +Z forward.
pub(super) fn tip(kind: Supply) -> Vec3 {
    use Supply::*;
    match kind {
        Bow => vec3(0.044, 0., 0.509 - (poses::FULL_DRAW - 0.404)),
        Crossbow => vec3(0., 0.166, 0.534),
        Pistol => vec3(0., 0.119, 0.277),
        Rifle => vec3(0., 0.121, 0.799),
        Shotgun => vec3(0., 0.136, 0.640),
        Spear => Vec3::Z * 1.197,
        _ => Vec3::ZERO,
    }
}

// World-space trails leave the pre-recoil grip, not the recoiling barrel.
pub(super) fn muzzle_offset(kind: Supply) -> Vec3 {
    Vec3::Y * 1.26 + poses::grip_point(kind) + tip(kind)
}

// The legal rescue radius extends beyond arm's reach. Step close enough
// to contact the near side of the fallen player's silhouette, not its centre.
// This offset belongs to the rig, never the physics body or targeting ray.
fn rescue_step(helper: &Person, patient: &Person, progress: f32) -> Vec2 {
    let delta = patient.pos - helper.pos;
    let facing = delta.normalize_or_zero();
    let along = facing.dot(patient.forward());
    // Mittens reach 61 cm forward. The prone suit extends farther along
    // the spine than across the belt. Leave the gloves at the near edge.
    let reach = 0.83 + 0.43 * along * along;
    let step = (delta.length() - reach).clamp(-0.22, 0.72);
    let weight = smooth(((progress.min(1. - progress) - 0.025) / 0.23).clamp(0., 1.));
    facing * (step * weight)
}

pub(super) fn move_actors(
    game: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    career: Res<crate::career::Career>,
    time: Res<Time>,
    mut approach: Local<[Vec2; SEATS]>,
    mut actors: Query<(&Actor, &mut Transform, &mut Visibility)>,
) {
    let blend = if desk.frozen() {
        0.
    } else {
        1. - (-17. * time.delta_secs()).exp()
    };
    for (actor, mut model, mut visibility) in &mut actors {
        let i = actor.seat;
        if frame.rooms[i] != frame.room || game.aboard(i) {
            approach[i] = Vec2::ZERO;
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        if frame.lobby == Some(true) {
            approach[i] = Vec2::ZERO;
            model.set_if_neq(placed(
                frame.pos[0],
                0.,
                Vec3::ONE,
                -0.84 + career.angle(desk.panel),
            ));
            continue;
        }
        let p = &game.players[i];
        let bunk = frame.bunk[i];
        // Turning and firing can be one command. Face the launch direction
        // for the snap, then resume the normal smoothed turn.
        let rotation = if let Some(shot) = game.arsenal.latest(i).filter(|shot| {
            p.hp > 0.
                && p.action.is_none()
                && p.stance == Stance::Standing
                && (!shot.kind.ranged() || p.equipped() == Some(shot.kind))
                && shot.age(&game) < 0.10
        }) {
            Quat::from_rotation_y(shot.direction.x.atan2(shot.direction.y))
        } else {
            let target = Quat::from_rotation_y(p.yaw).slerp(Quat::IDENTITY, bunk);
            model.rotation.slerp(target, blend)
        };
        let goal = if let Some(action @ Action::Rescue(j)) = p.action {
            rescue_step(
                p,
                &game.players[j],
                p.progress - frame.lag / action.seconds(),
            )
        } else {
            Vec2::ZERO
        };
        let offset = &mut approach[i];
        if *offset != goal {
            // On early release keep the current point of support as we rise.
            *offset = offset.lerp(goal, blend);
            if offset.distance_squared(goal) < 1e-6 {
                *offset = goal;
            }
        }
        let pos = frame.pos[i] + *offset;
        let floor = cabin::lift(pos).lerp(cabin::MATTRESS, bunk);
        model.set_if_neq(Transform::from_translation(at(pos, floor)).with_rotation(rotation));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rescue_reaches_the_near_side_then_returns_to_the_gameplay_position() {
        let game = Game::lobby();
        let mut helper = game.players[0];
        let mut patient = game.players[1];
        helper.pos = Vec2::ZERO;
        patient.yaw = 0.;
        for (axis, edge) in [(Vec2::X, 0.22), (Vec2::Y, 0.65), (Vec2::NEG_Y, 0.65)] {
            patient.pos = axis * 1.48;
            let step = rescue_step(&helper, &patient, 0.5);
            let hands = helper.pos + step + axis * 0.61;
            assert!(hands.distance(patient.pos - axis * edge) < 0.01);
            assert_eq!(rescue_step(&helper, &patient, 0.), Vec2::ZERO);
            assert_eq!(rescue_step(&helper, &patient, 1.), Vec2::ZERO);
        }
        patient.pos = helper.pos;
        assert_eq!(rescue_step(&helper, &patient, 0.5), Vec2::ZERO);
    }
}
