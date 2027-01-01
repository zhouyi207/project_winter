use super::*;
use bevy::{render::render_resource::AsBindGroup, shader::ShaderRef};
use winter_sim::{evac, fronts, game::Interaction, scout, workshop::Task};

pub(super) fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<Scuff>::default())
        .add_systems(Startup, prepare)
        .add_systems(PostUpdate, (reconcile, animate).chain().in_set(Present));
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
struct Scuff {
    #[uniform(0)]
    tint: Vec4,
}

impl Material for Scuff {
    fn fragment_shader() -> ShaderRef {
        "shaders/pickup.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
struct Selected;

fn prepare(
    mut commands: Commands,
    assets: Res<Supplies>,
    shapes: Res<Shapes>,
    mut materials: ResMut<Assets<Scuff>>,
) {
    // A first-time GLB load must not consume the short hop from the cut face.
    for kind in [Supply::Wood, Supply::Stone, Supply::Meat] {
        assets.model(kind);
    }
    commands.spawn((
        Selected,
        Mesh3d(shapes.plane.clone()),
        MeshMaterial3d(materials.add(Scuff {
            tint: vec4(1.14, 0.65, 0.135, 0.93),
        })),
        shared_layers(),
        Visibility::Hidden,
        Pickable::IGNORE,
        NotShadowCaster,
    ));
}

struct Pile {
    item: GroundItem,
    root: Entity,
    shadow: Entity,
}

// A pile is one pickup. Extra silhouettes communicate a handful or a heap;
// never create one scene per item in a large stack.
fn pieces(item: GroundItem) -> u16 {
    match item.kind {
        Supply::Stone | Supply::Ore | Supply::Wood | Supply::Meat | Supply::Timber => {
            item.count.min(3)
        }
        _ => 1,
    }
}

fn layer(item: GroundItem, n: u16) -> Transform {
    use Supply::*;
    match (item.kind, n) {
        (Wood | Timber, 1) => {
            Transform::from_xyz(0.038, 0.204, 0.052).with_rotation(Quat::from_rotation_y(1.21))
        }
        (Wood | Timber, 2) => {
            Transform::from_xyz(-0.063, 0.39, -0.025).with_rotation(Quat::from_rotation_y(-0.33))
        }
        (Stone | Ore | Meat, 1) => Transform::from_xyz(0.26, 0.048, 0.14)
            .with_scale(Vec3::splat(0.91))
            .with_rotation(Quat::from_rotation_y(1.62)),
        (Stone | Ore | Meat, 2) => Transform::from_xyz(-0.18, 0.11, 0.11)
            .with_scale(Vec3::splat(0.84))
            .with_rotation(Quat::from_rotation_y(-1.14)),
        (Stone | Ore | Meat | Wood | Timber, _) => Transform::from_scale(Vec3::splat(1.29)),
        _ => grounded(item.kind),
    }
}

#[derive(Clone, Copy)]
enum End {
    Settle,
    Absorb,
    Hand(usize),
}

#[derive(Component, Clone, Copy)]
struct ArcFlight {
    tick: u64,
    start: Vec3,
    rest: Transform,
    end: End,
}

impl ArcFlight {
    fn drop(
        g: &Game,
        viewer: usize,
        since: u64,
        item: GroundItem,
        goal: Transform,
    ) -> Option<Self> {
        // Only use observed actions that belong to this change, not the old
        // slot number: swap_remove routinely moves another player's pile.
        for i in 0..SEATS {
            if let Some(hit) = g.workshop.strikes[i]
                && hit.tick > since
                && hit.landing == Some(item.pos)
                && matches!(
                    (hit.task, item.kind),
                    (Task::Chop(_), Supply::Wood) | (Task::Mine(_), Supply::Stone)
                )
                && g.visible_to(viewer, i)
            {
                let center = hit.task.position(g);
                let face = center + (hit.from - center).normalize_or_zero() * hit.task.radius();
                return Some(Self {
                    tick: hit.tick,
                    start: at(face, 0.9),
                    rest: goal,
                    end: End::Settle,
                });
            }
            if let Some(t) = g.workshop.transfers[i]
                && !t.pickup
                && t.tick > since
                && t.ground == item.pos
                && t.kind == item.kind
                && g.visible_to(viewer, i)
            {
                return Some(Self {
                    tick: t.tick,
                    start: at(t.hand, cabin::lift(t.hand) + 0.97),
                    rest: goal,
                    end: End::Settle,
                });
            }
        }
        // Meat and spent projectiles have no releasing hand. A small local
        // bounce shows the floor contact, never a line back to a hidden actor.
        let near = g.players[viewer].pos.distance_squared(item.pos);
        (matches!(
            item.kind,
            Supply::Meat | Supply::Arrow | Supply::Axe | Supply::Spear | Supply::Stone
        ) && (near <= scout::DARK_SIGHT.powi(2)
            || near < 6. * 6. && (fronts::light(g) > 0.4 || scout::illuminated(g, item.pos))))
        .then_some(Self {
            tick: g.elapsed_ticks(),
            start: goal.translation + Vec3::Y * 0.24,
            rest: goal,
            end: End::Settle,
        })
    }

    // Existing silhouettes stay put. Only the new layer flies in, in the
    // pile's local space, so picking it up mid-flight also takes this layer.
    fn merging(self, layer: Transform, capped: bool) -> Self {
        Self {
            tick: self.tick,
            start: self.rest.rotation.inverse() * (self.start - self.rest.translation),
            rest: layer,
            end: if capped { End::Absorb } else { End::Settle },
        }
    }

    fn collect(
        g: &Game,
        viewer: usize,
        since: u64,
        item: GroundItem,
        current: Transform,
    ) -> Option<Self> {
        g.workshop
            .transfers
            .iter()
            .enumerate()
            .find_map(|(seat, t)| {
                let t = t.as_ref()?;
                (t.pickup
                    && t.tick > since
                    && t.kind == item.kind
                    && t.ground == item.pos
                    && g.visible_to(viewer, seat))
                .then_some(Self {
                    tick: t.tick,
                    start: current.translation,
                    rest: current,
                    end: End::Hand(seat),
                })
            })
    }
}

fn reconcile(
    mut commands: Commands,
    game: Res<Game>,
    desk: Res<Desk>,
    frame: Res<Frame>,
    assets: Res<Supplies>,
    shapes: Res<Shapes>,
    munitions: Res<arsenal::Munitions>,
    mut shown: Local<Vec<Pile>>,
    poses: Query<&Transform, Without<Selected>>,
    selected: Single<(&mut Transform, &mut Visibility), With<Selected>>,
) {
    if frame.since == Some(game.elapsed_ticks()) {
        return;
    }
    let (mut glow, mut visible) = selected.into_inner();
    if game.phase != Phase::Playing {
        visible.set_if_neq(Visibility::Hidden);
        for pile in shown.drain(..) {
            commands.entity(pile.shadow).despawn();
            commands.entity(pile.root).despawn();
        }
        return;
    }
    let viewer = evac::watch(&game, desk.me);
    let focus = if game.active(desk.me)
        && !game.ground.is_empty()
        && let Some(Interaction::Pickup(index)) = game.interaction(desk.me)
    {
        Some(game.ground[index])
    } else {
        None
    };
    if let Some(item) = focus {
        let mut pose = rest(item.pos);
        pose.translation.y += 0.026;
        pose.scale = if item.kind.handheld() {
            vec3(1.93, 1., 1.43)
        } else {
            vec3(1.46, 1., 1.14)
        };
        glow.set_if_neq(pose);
        visible.set_if_neq(Visibility::Inherited);
    } else {
        visible.set_if_neq(Visibility::Hidden);
    }
    let single = |item: GroundItem| item.kind == Supply::Arrow && item.count == 1;
    for (i, &item) in game.ground.iter().enumerate() {
        if shown.get(i).is_some_and(|old| old.item == item) {
            continue;
        }
        let same = |old: &Pile| {
            old.item.kind == item.kind
                && old.item.pos == item.pos
                && old.item.count <= item.count
                && single(old.item) == single(item)
        };
        let mut first = 0;
        if let Some(offset) = shown[i..].iter().position(same) {
            shown.swap(i, i + offset);
            let pile = &mut shown[i];
            if pile.item.count == item.count {
                continue;
            }
            first = pieces(pile.item);
            pile.item = item;
        }
        let room = Room::at(item.pos);
        let mut goal = rest(item.pos);
        if item.kind.stackable() {
            goal.rotation *=
                Quat::from_rotation_y((item.pos.x * 4.7 + item.pos.y * 3.3).sin() * 0.81);
        }
        let mut arrival = frame
            .since
            .filter(|_| frame.room == room && !game.aboard(viewer))
            .and_then(|old| ArcFlight::drop(&game, viewer, old, item, goal));
        if first == 0 {
            let layers = RenderLayers::layer(room.layer());
            let shadow = commands
                .spawn((
                    shapes.contact(goal.mul_transform(
                        Transform::from_xyz(0., 0.008, 0.).with_scale(vec3(1.11, 1., 0.86)),
                    )),
                    layers,
                ))
                .id();
            let mut root = commands.spawn((goal, Visibility::Inherited));
            if let Some(flight) = arrival.take() {
                root.insert(flight);
            }
            let end = shown.len();
            shown.push(Pile {
                item,
                root: root.id(),
                shadow,
            });
            shown.swap(i, end);
        }
        let parent = shown[i].root;
        if single(item) {
            commands.spawn((
                munitions.loose_arrow(),
                RenderLayers::layer(room.layer()),
                ChildOf(parent),
            ));
        } else {
            let count = pieces(item);
            let capped = first == count && arrival.is_some();
            for n in first..count + u16::from(capped) {
                let pose = layer(item, n.min(count - 1));
                let mut model = commands.spawn((assets.model(item.kind), pose, ChildOf(parent)));
                if let Some(flight) = arrival {
                    model.insert(flight.merging(pose, capped));
                }
                if room != Room::Outside {
                    model
                        .insert(RenderLayers::layer(room.layer()))
                        .observe(layers_ready);
                }
            }
        }
    }
    for pile in shown.drain(game.ground.len()..) {
        commands.entity(pile.shadow).despawn();
        let mut root = commands.entity(pile.root);
        if let Some(old) = frame.since
            && frame.room == Room::at(pile.item.pos)
            && let Ok(&pose) = poses.get(pile.root)
            && let Some(flight) = ArcFlight::collect(&game, viewer, old, pile.item, pose)
        {
            root.insert(flight);
        } else {
            root.despawn();
        }
    }
}

fn animate(
    mut commands: Commands,
    game: Res<Game>,
    desk: Res<Desk>,
    frame: Res<Frame>,
    mut arcs: Query<(Entity, &ArcFlight, &mut Transform)>,
) {
    for (e, arc, mut pose) in &mut arcs {
        let age = if frame.since.is_some() {
            frame.age(&game, arc.tick)
        } else {
            1.
        };
        if let End::Hand(i) = arc.end {
            let u = age / 0.215;
            if u >= 1.
                || frame.rooms[i] != frame.room
                || !game.visible_to(evac::watch(&game, desk.me), i)
            {
                commands.entity(e).despawn();
                continue;
            }
            let hand = at(frame.pos[i], cabin::lift(frame.pos[i]) + 0.85);
            let mut lift = arc.rest;
            lift.translation = arc.start.lerp(hand, u * (2. - u)) + Vec3::Y * (0.95 * u * (1. - u));
            lift.scale *= 1. - u * u;
            pose.set_if_neq(lift);
        } else if matches!(arc.end, End::Absorb) && age >= 0.36 {
            commands.entity(e).try_despawn();
        } else if age >= 0.52 {
            pose.set_if_neq(arc.rest);
            commands.entity(e).try_remove::<ArcFlight>();
        } else {
            let mut hop = arc.rest;
            let u = (age / 0.36).min(1.);
            let b = ((age - 0.36) / 0.16).max(0.);
            let wide = arc.start.xz().distance(arc.rest.translation.xz()).min(1.5);
            let lift = (0.47 + wide * 1.66) * u * (1. - u) + 0.36 * b * (1. - b);
            hop.translation =
                arc.start.lerp(arc.rest.translation, u * (1.21 - 0.21 * u)) + Vec3::Y * lift;
            hop.rotation *= Quat::from_rotation_z((u * 2. - 1.) * lift * 1.84);
            if matches!(arc.end, End::Absorb) {
                hop.scale *= 1. - u.powi(4);
            }
            pose.set_if_neq(hop);
        }
    }
}
