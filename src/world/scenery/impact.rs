use super::*;
use bevy::{
    camera::primitives::Aabb,
    mesh::MeshTag,
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use std::collections::{BTreeMap, HashMap};
use winter_sim::{
    evac, fronts,
    workshop::{self, Strike, Task},
};

#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct Respond;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<Bough>::default(),
        MaterialPlugin::<Chips>::default(),
    ))
    .init_resource::<Library>()
    .init_resource::<Falling>()
    .add_systems(Startup, setup)
    .add_systems(
        PostUpdate,
        (coat, react).chain().in_set(Respond).in_set(Present),
    );
}

// All instances of one GLB surface keep sharing one PBR material. The four
// bytes of motion belong to the mesh instance, not to the asset or the camera.
pub(super) type Bough = ExtendedMaterial<StandardMaterial, Flex>;
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct Flex {
    #[uniform(100)]
    wood: u32,
}

impl MaterialExtension for Flex {
    fn vertex_shader() -> ShaderRef {
        "shaders/strain.wesl".into()
    }
    fn prepass_vertex_shader() -> ShaderRef {
        Self::vertex_shader()
    }
}

#[derive(Resource, Default)]
struct Library {
    surfaces: HashMap<AssetId<StandardMaterial>, Handle<Bough>>,
    roots: BTreeMap<Target, Entity>,
}

#[derive(Component)]
pub(super) struct Coats(pub(super) [Handle<Bough>; 2]);

fn coat(
    mut commands: Commands,
    mut library: ResMut<Library>,
    ghost: Res<cutaway::Cutaway>,
    originals: Res<Assets<StandardMaterial>>,
    mut responsive: ResMut<Assets<Bough>>,
    roots: Query<(Entity, &Harvest), Added<cutaway::NewCover>>,
    parts: Query<(&MeshMaterial3d<StandardMaterial>, Has<cutaway::Opaque>)>,
    children: Query<&Children>,
) {
    for (root, harvest) in &roots {
        library.roots.insert(harvest.target, root);
        let wood = matches!(harvest.target, Target::Tree(_));
        let mut material = |handle: &Paint| {
            library
                .surfaces
                .entry(handle.id())
                .or_insert_with(|| {
                    responsive.add(Bough {
                        base: originals.get(handle).unwrap().clone(),
                        extension: Flex {
                            wood: u32::from(wood),
                        },
                    })
                })
                .clone()
        };
        for part in children.iter_descendants(root) {
            let Ok((original, fades)) = parts.get(part) else {
                continue;
            };
            let normal = material(&original.0);
            let mut mesh = commands.entity(part);
            if fades {
                let faded = material(if wood { &ghost.scenery } else { &ghost.rock });
                mesh.remove::<cutaway::Opaque>()
                    .insert(Coats([normal.clone(), faded]));
            }
            mesh.remove::<MeshMaterial3d<StandardMaterial>>()
                .insert((MeshMaterial3d(normal), MeshTag::new(0)));
        }
    }
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
struct Chips {
    #[uniform(0)]
    blow: Vec4,
    #[uniform(0)]
    surface: Vec4,
}

impl Material for Chips {
    fn vertex_shader() -> ShaderRef {
        "shaders/chips.wesl".into()
    }
    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Component)]
struct Burst(usize);

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Chips>>,
) {
    const COUNT: usize = 28;
    let mut rng = Scatter(0x5749_4e44);
    let mut uv = Vec::with_capacity(COUNT * 4);
    let mut seeds = Vec::with_capacity(COUNT * 4);
    let mut indices = Vec::with_capacity(COUNT * 6);
    for n in 0..COUNT {
        let i = n as u16 * 4;
        indices.extend([i, i + 1, i + 2, i, i + 2, i + 3]);
        uv.extend([[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]);
        let v = [
            n as f32 / COUNT as f32,
            rng.range(0., 1.),
            rng.range(0., 1.),
            rng.range(0., 1.),
        ];
        seeds.extend([v; 4]);
    }
    let cards = meshes.add(
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.; 3]; COUNT * 4])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, seeds)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U16(indices)),
    );
    for i in 0..SEATS {
        commands.spawn((
            Burst(i),
            Mesh3d(cards.clone()),
            MeshMaterial3d(materials.add(Chips {
                blow: Vec4::ZERO,
                surface: Vec4::ZERO,
            })),
            Aabb::from_min_max(vec3(-3., -0.5, -3.), vec3(3., 5.5, 3.)),
            NotShadowCaster,
            Visibility::Hidden,
            Pickable::IGNORE,
        ));
    }
}

#[derive(Resource, Default, PartialEq)]
pub(super) struct Falling(pub(super) [Option<Target>; SEATS]);

fn material(task: Task) -> (Option<Target>, u8) {
    match task {
        Task::Chop(i) => (Some(Target::Tree(i)), 0),
        Task::Mine(i) => (Some(Target::Rock(i)), 1),
        Task::Gather(n) => (
            None,
            match workshop::nodes()[n as usize].kind {
                Supply::Wood => 0,
                Supply::Stone | Supply::Ore => 1,
                Supply::Scrap => 2,
                Supply::Herb | Supply::Berry => 3,
                _ => 4,
            },
        ),
    }
}

#[derive(Clone, Copy)]
struct Contact {
    hit: Strike,
    target: Option<Target>,
    age: f32,
    axis: Vec2,
    strength: f32,
    kind: u8,
}

impl Contact {
    fn visible(
        game: &Game,
        frame: &Frame,
        viewer: usize,
        seat: usize,
        witnessed: Option<u64>,
    ) -> Option<Self> {
        let hit = game.workshop.strikes[seat]?;
        if (hit.tick <= frame.since? && witnessed != Some(hit.tick))
            || game.phase != Phase::Playing
            || frame.room != Room::Outside
            || frame.rooms[seat] != Room::Outside
            || !game.visible_to(viewer, seat)
            || game.aboard(viewer)
        {
            return None;
        }
        let age = frame.age(game, hit.tick);
        if age >= 0.81 {
            return None;
        }
        let (target, kind) = material(hit.task);
        let axis = (hit.task.position(game) - hit.from).normalize_or(Vec2::Y);
        let strength = if matches!(hit.task, Task::Gather(_)) {
            0.68
        } else {
            (0.39 + f32::from(hit.damage) * 0.021).min(1.)
        };
        Some(Self {
            hit,
            target,
            age,
            axis,
            strength,
            kind,
        })
    }

    fn motion(self) -> Option<(Target, u32)> {
        let target = self.target?;
        let final_hit = self.hit.landing.is_some();
        let span = match (self.kind, final_hit) {
            (0, false) => 0.64,
            (0, true) => 0.42,
            (_, false) => 0.32,
            (_, true) => 0.26,
        };
        if self.age >= span {
            return None;
        }
        let axis = self.axis * 127. + 128.;
        let strength = (self.strength * 127.).round() as u8;
        let packed = u32::from_le_bytes([
            axis.x.round() as u8,
            axis.y.round() as u8,
            (self.age / span * 255.).round() as u8,
            strength | (u8::from(final_hit) << 7),
        ]);
        Some((target, packed))
    }
}

fn react(
    game: Res<Game>,
    frame: Res<Frame>,
    desk: Res<Desk>,
    library: Res<Library>,
    mut falling: ResMut<Falling>,
    mut active: Local<[Option<Target>; SEATS]>,
    mut witnessed: Local<[Option<u64>; SEATS]>,
    children: Query<&Children>,
    mut tags: Query<&mut MeshTag>,
    mut bursts: Query<(
        &Burst,
        &MeshMaterial3d<Chips>,
        &mut Visibility,
        &mut Transform,
    )>,
    mut materials: ResMut<Assets<Chips>>,
) {
    let viewer = evac::watch(&game, desk.me);
    let contacts: [_; SEATS] = std::array::from_fn(|i| {
        let contact = Contact::visible(&game, &frame, viewer, i, witnessed[i]);
        witnessed[i] = contact.map(|c| c.hit.tick);
        contact
    });
    let mut next = [None; SEATS];
    let mut finishing = Falling::default();
    let set = |target, value, tags: &mut Query<&mut MeshTag>| {
        if let Some(&root) = library.roots.get(&target) {
            for part in children.iter_descendants(root) {
                if let Ok(mut tag) = tags.get_mut(part) {
                    tag.set_if_neq(MeshTag::new(value));
                }
            }
        }
    };
    for (i, &contact) in contacts.iter().enumerate() {
        let Some(current) = contact else { continue };
        let Some((target, packed)) = current.motion() else {
            continue;
        };
        // All axes throw chips; only the latest contact bends this mesh.
        // At equal ticks the simulation pays in ascending seat order.
        if contacts.iter().enumerate().any(|(j, other)| {
            other.is_some_and(|c| {
                c.target == Some(target) && (c.hit.tick, j) > (current.hit.tick, i)
            })
        }) {
            continue;
        }
        set(target, packed, &mut tags);
        next[i] = Some(target);
        if current.hit.landing.is_some() {
            finishing.0[i] = Some(target);
        }
    }
    for &target in active.iter().flatten() {
        if !next.contains(&Some(target)) {
            set(target, 0, &mut tags);
        }
    }
    *active = next;
    falling.set_if_neq(finishing);
    for (burst, handle, mut visible, mut pose) in &mut bursts {
        let Some(contact) = contacts[burst.0] else {
            visible.set_if_neq(Visibility::Hidden);
            continue;
        };
        let hit = contact.hit;
        let radius = hit.task.radius();
        let point = hit.task.position(&game) - contact.axis * radius;
        let h = if radius == 0. {
            0.36
        } else if contact.kind == 0 {
            0.96
        } else {
            0.87
        };
        let mut brush = materials.get_mut(&handle.0).unwrap();
        brush.blow = vec4(
            contact.age,
            contact.strength,
            f32::from(contact.kind),
            f32::from(hit.landing.is_some()),
        );
        brush.surface = vec4(fronts::light(&game), h, radius, (hit.tick % 61) as f32);
        pose.set_if_neq(placed(
            point,
            0.,
            Vec3::ONE,
            contact.axis.x.atan2(contact.axis.y),
        ));
        visible.set_if_neq(Visibility::Inherited);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winter_sim::{sim::Input, trails::Trails};

    #[test]
    fn a_skipped_contact_frame_is_visible_but_walking_in_afterwards_is_not_a_new_hit() {
        let mut game = Game::lobby();
        game.humans.fill(true);
        game.begin(None, 7397);
        game.start_if_confirmed(&[true; SEATS]);
        let hand = island::map().trees[0] + Vec2::Y;
        game.players[0].pos = hand;
        game.players[0].pack[EQUIPPED as usize] = Some(Stack::one(Supply::Axe));
        let trails = Trails::default();
        let mut input = [Input::default(); SEATS];
        input[0].activate = true;
        for _ in 0..23 {
            game.step(&input, &trails);
        }
        let mut frame = Frame {
            since: Some(19),
            ..default()
        };
        let seen = Contact::visible(&game, &frame, 0, 0, None).unwrap();
        assert_eq!(seen.motion().unwrap().0, Target::Tree(0));
        frame.since = Some(game.elapsed_ticks());
        assert!(Contact::visible(&game, &frame, 0, 0, Some(seen.hit.tick)).is_some());
        game.players[1].pos = hand;
        assert!(game.visible_to(1, 0));
        assert!(Contact::visible(&game, &frame, 1, 0, None).is_none());
        frame.since = None;
        assert!(Contact::visible(&game, &frame, 0, 0, Some(seen.hit.tick)).is_none());
    }
}
