mod landing;

use super::*;
use std::sync::OnceLock;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(landing::plugin)
        .add_systems(PreStartup, prepare)
        .add_systems(Update, equip.after(actors::cast));
}

#[derive(Resource)]
pub(super) struct Supplies {
    server: AssetServer,
    models: [OnceLock<WorldAssetRoot>; MODELS.len()],
}

// Supply discriminants are append-only (the same order as the wire format).
const MODELS: [&str; Supply::Keycard as usize + 1] = [
    "cell",
    "meal",
    "axe",
    "stick",
    "shovel",
    "pickaxe",
    "knife",
    "wood",
    "stone",
    "torch",
    "campfire",
    "fish",
    "grilled",
    "meat",
    "steak",
    "bow",
    "arrow",
    "crossbow",
    "pistol",
    "rifle",
    "shotgun",
    "ammo",
    "spear",
    "trap",
    "alarm",
    "mine",
    "smoke",
    "flare",
    "bait",
    "bandage",
    "splint",
    "antidote",
    "herb",
    "berry",
    "ore",
    "scrap",
    "metal",
    "wire",
    "fuel",
    "cloth",
    "leather",
    "handheld_radio",
    "timber",
    "jerky",
    "pack",
    "keycard",
];

impl Supplies {
    pub(super) fn model(&self, kind: Supply) -> WorldAssetRoot {
        let i = kind as usize;
        self.models[i]
            .get_or_init(|| {
                let path = format!("fieldkit/{}.glb", MODELS[i]);
                WorldAssetRoot(self.server.load(GltfAssetLabel::Scene(0).from_asset(path)))
            })
            .clone()
    }
}

fn prepare(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Supplies {
        server: server.clone(),
        models: [const { OnceLock::new() }; MODELS.len()],
    });
}

fn rest(p: Vec2) -> Transform {
    if cabin::on_steps(p) {
        // Actors interpolate over the steps. A stationary prop needs the actual
        // tread under its centre (porch and two stair tops in basecamp.py).
        let z = (p.y - BASE.y) / cabin::SCALE.z;
        let top = if z <= 2.679 {
            0.5505
        } else if z <= 2.9975 {
            0.3735
        } else if z <= 3.3275 {
            0.1915
        } else {
            0.
        };
        placed(p, top * cabin::SCALE.y, Vec3::ONE, 0.)
    } else {
        on_snow(p, cabin::lift(p), Vec3::ONE, 0.)
    }
}

// Hand tools pivot at the grip rather than at the ground. Lay the broad
// face up, with the middle of the shaft over the pickup and its shadow.
fn grounded(kind: Supply) -> Transform {
    let (center, depth) = match kind {
        Supply::Axe => (0.169, 0.044),
        Supply::Stick => (0.231, 0.05),
        Supply::Shovel => (-0.367, 0.04),
        Supply::Pickaxe => (0.288, 0.058),
        Supply::Knife => (0.054, 0.023),
        Supply::Torch => (0.4, 0.076),
        Supply::Spear => (0.14, 0.04),
        Supply::Bow => (0., 0.066),
        item if item.ranged() => {
            return Transform::from_xyz(0., 0.14, 0.)
                .with_rotation(Quat::from_rotation_z(FRAC_PI_2));
        }
        _ => return Transform::IDENTITY,
    };
    let flat = Quat::from_rotation_y(-1.) * Quat::from_rotation_x(-FRAC_PI_2);
    Transform::from_translation(Vec3::Y * depth - flat * Vec3::Y * center).with_rotation(flat)
}

// Render layers aren't inherited by the imported meshes.
pub(super) fn layers_ready(
    event: On<WorldInstanceReady>,
    mut commands: Commands,
    layers: Query<&RenderLayers>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
) {
    let room = layers.get(event.entity).unwrap();
    for child in children.iter_descendants(event.entity) {
        if meshes.contains(child) {
            commands.entity(child).insert(room.clone());
        }
    }
}

// One decision for both the imported model and the upper-body layer.
// A thrown stone temporarily displaces the equipped item, even a torch.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Hands {
    // Full-body clips own both arms, including those holding a tool.
    Empty,
    Work(Supply),
    Carry(Option<Supply>),
    Aim(Supply),
    FollowThrough(Supply),
    Guard(Option<Supply>),
}

impl Hands {
    fn for_player(game: &Game, i: usize) -> Self {
        let p = &game.players[i];
        if game.phase != Phase::Playing || !game.active(i) || game.quest.carrying(i) {
            return Self::Empty;
        }
        let equipped = p.equipped();
        if p.action.is_some() || p.stance != Stance::Standing {
            let working = p
                .action
                .is_some_and(|action| actors::work_tool(action, equipped));
            let swinging = p.stance == Stance::Attacking
                && equipped.is_some_and(|kind| kind.weapon() && !kind.ranged());
            return if working || swinging {
                Self::Work(equipped.unwrap())
            } else {
                Self::Empty
            };
        }
        let kit = &game.arsenal.kits[i];
        if kit.guarding {
            return Self::Guard(equipped);
        }
        if let Some(kind) = kit.drawing {
            return Self::Aim(kind);
        }
        if let Some(shot) = game.arsenal.latest(i)
            && !shot.kind.ranged()
            && shot.age(game) < 0.38
        {
            return Self::FollowThrough(shot.kind);
        }
        match equipped {
            Some(kind) if kind.ranged() => Self::Aim(kind),
            _ => Self::Carry(equipped),
        }
    }
}

#[derive(Component)]
pub(super) struct Grip {
    pub(super) seat: usize,
    pub(super) hands: Hands,
    left: Entity,
    pub(super) held: Option<(Supply, Entity)>,
    stone: Option<Entity>,
    windup: f32,
}

impl Grip {
    pub(super) fn new(seat: usize, left: Entity) -> Self {
        Self {
            seat,
            left,
            hands: Hands::Empty,
            held: None,
            stone: None,
            windup: 0.,
        }
    }
}

fn carried(kind: Supply) -> Transform {
    // RightHand is the wrist. Centre the shaft between the curled fingers and
    // thumb, angled out past the knee during the back half of a running stride.
    let palm = actors::RIGHT_PALM;
    let swing = Quat::from_rotation_y(-0.34) * Quat::from_rotation_x(2.13);
    let (rotation, grip) = match kind {
        // Choke up below the D handle; the scoop points down the negative Y axis.
        Supply::Shovel => (swing * Quat::from_rotation_z(TAU * 0.5), -0.21),
        // Unlike the haft tools, the spear is modelled on +Z for flight.
        Supply::Spear => (swing * Quat::from_rotation_x(-FRAC_PI_2), 0.),
        Supply::Torch => (
            Quat::from_rotation_y(-0.85) * Quat::from_rotation_x(0.82),
            0.22,
        ),
        _ => (swing * Quat::from_rotation_y(-FRAC_PI_2), 0.),
    };
    Transform::from_translation(palm - rotation * Vec3::Y * grip).with_rotation(rotation)
}

fn equip(
    mut commands: Commands,
    game: Res<Game>,
    gestures: Res<actors::Gestures>,
    desk: Res<Desk>,
    time: Res<Time>,
    assets: Res<Supplies>,
    munitions: Res<arsenal::Munitions>,
    mut hands: Query<(Entity, &mut Grip)>,
    mut models: Query<(&mut Visibility, &mut Transform)>,
) {
    let paused =
        desk.mode == crate::menu::Mode::Solo && desk.overlay_open() && desk.journal.is_none();
    let step = if paused { 0. } else { time.delta_secs() / 0.18 };
    for (hand, mut grip) in &mut hands {
        let seat = grip.seat;
        let state = if gestures.busy(seat) {
            Hands::Empty
        } else {
            Hands::for_player(&game, seat)
        };
        let equipped = game.players[seat].equipped();
        let same = grip.held.map(|(kind, _)| kind) == equipped;
        let hidden = matches!(
            state,
            Hands::Empty | Hands::FollowThrough(_) | Hands::Aim(Supply::Stone)
        );
        // Regrip the same haft in place; never tween an old mount into a
        // different model or into a grip authored in a full-body clip.
        let windup = match state {
            Hands::Aim(Supply::Axe | Supply::Spear) if same => (grip.windup + step).min(1.),
            Hands::Aim(Supply::Axe | Supply::Spear) => 1.,
            Hands::Carry(_) | Hands::Guard(_) if same => (grip.windup - step).max(0.),
            _ => 0.,
        };
        if state == grip.hands && (same || hidden && grip.held.is_none()) && windup == grip.windup {
            continue;
        }
        grip.hands = state;
        grip.windup = windup;
        let throwing_stone = state == Hands::Aim(Supply::Stone);
        if let Some(stone) = grip.stone {
            models
                .get_mut(stone)
                .unwrap()
                .0
                .set_if_neq(if throwing_stone {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
        } else if throwing_stone {
            grip.stone = Some(
                commands
                    .spawn((
                        assets.model(Supply::Stone),
                        actors::aimed(Supply::Stone),
                        shared_layers(),
                        ChildOf(hand),
                    ))
                    .observe(layers_ready)
                    .id(),
            );
        }

        if let Some((kind, root)) = grip.held
            && equipped != Some(kind)
        {
            // Despawn the old subtree even when the new item is temporarily hidden.
            commands.entity(root).despawn();
            grip.held = None;
        }
        let Some(kind) = equipped else { continue };
        if hidden {
            if let Some((_, root)) = grip.held {
                models
                    .get_mut(root)
                    .unwrap()
                    .0
                    .set_if_neq(Visibility::Hidden);
            }
            continue;
        }
        let pose = if kind.ranged() || windup == 1. {
            actors::aimed(kind)
        } else {
            let mut pose = carried(kind);
            if windup > 0. {
                let t = windup * windup * (3. - 2. * windup);
                pose.rotation = pose.rotation.slerp(actors::aimed(kind).rotation, t);
            }
            pose
        };
        if let Some((_, root)) = grip.held {
            let (mut show, mut transform) = models.get_mut(root).unwrap();
            show.set_if_neq(Visibility::Inherited);
            transform.set_if_neq(pose);
            continue;
        }
        let parent = if kind == Supply::Bow { grip.left } else { hand };
        let mut root = commands.spawn((assets.model(kind), pose, shared_layers(), ChildOf(parent)));
        root.observe(layers_ready);
        match kind {
            Supply::Bow | Supply::Crossbow => {
                root.observe(actors::string_bow);
            }
            Supply::Pistol | Supply::Shotgun | Supply::Rifle => {
                root.observe(actors::bind_slide)
                    .with_child(munitions.flash(seat));
            }
            Supply::Torch => {
                root.insert(super::firelight::LitTorch(seat));
            }
            _ => (),
        }
        grip.held = Some((kind, root.id()));
    }
}
