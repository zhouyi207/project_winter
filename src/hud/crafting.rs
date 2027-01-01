use super::*;
use bevy::{
    asset::RenderAssetUsages,
    picking::pointer::{PointerAction, PointerId, PointerInput},
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::{f32::consts::TAU, fmt::Write};
use winter_sim::crafting::{Availability, Recipe, recipes};

const OUTER: f32 = 272.;
const INNER: f32 = 122.;
const GAP: f32 = 3.;
const HUB: f32 = 228.;

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Update, input.before(crate::session::update))
        .add_systems(PostUpdate, render.after(screen).before(UiSystems::Prepare));
}

// One cropped sector texture, rotated for each recipe. The same signed
// distance drives the soft corners, thin rim and pointer hit test.
pub(super) struct Slice {
    texture: Handle<Image>,
    size: Vec2,
    center: Vec2,
}

fn edge(point: Vec2, radius: f32, half: Vec2) -> f32 {
    let arc = (OUTER - radius).min(radius - INNER);
    let side = if half.y < 0. {
        OUTER // one recipe spans the whole circle
    } else {
        -point.y * half.x - point.x.abs() * half.y - GAP
    };
    let corner = vec2(arc, side) - Vec2::splat(8.);
    8. + corner.min_element().max(0.) - corner.min(Vec2::ZERO).length()
}

fn half_angle(n: usize) -> Vec2 {
    let (sin, cos) = (TAU * 0.5 / n as f32).sin_cos();
    vec2(sin, if n == 1 { -1. } else { cos.max(0.) })
}

pub(super) fn slice(images: &mut Assets<Image>) -> Slice {
    let n = recipes().len();
    let half = half_angle(n);
    let size = if n == 1 {
        Vec2::splat(OUTER * 2. + 4.)
    } else {
        vec2(OUTER * half.x * 2., OUTER - INNER * half.y).ceil() + 4.
    };
    let center = vec2(0., size.y * 0.5 - OUTER - 2.);
    let dims = (size * 2.).as_uvec2();
    let mut bytes = Vec::with_capacity((dims.x * dims.y * 4) as usize);
    for y in 0..dims.y {
        for x in 0..dims.x {
            let p = (vec2(x as f32, y as f32) + 0.5) * 0.5 - size * 0.5 + center;
            let r = p.length();
            let d = edge(p, r, half);
            let tone = if r > OUTER - 5. {
                255
            } else if d < 1.4 {
                201
            } else {
                (102. + 44. * (r - INNER) / (OUTER - INNER)) as u8
            };
            bytes.extend([tone, tone, tone, (255. * (d + 0.5).clamp(0., 1.)) as u8]);
        }
    }
    let texture = images.add(Image::new(
        Extent3d {
            width: dims.x,
            height: dims.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        bytes,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    ));
    Slice {
        texture,
        size,
        center,
    }
}

fn sector(point: Vec2, n: usize) -> Option<usize> {
    let r = point.length();
    if !(INNER..=OUTER).contains(&r) {
        return None;
    }
    let step = TAU / n as f32;
    let index = (point.x.atan2(-point.y) / step).round() as i32;
    let local = Rot2::radians(-step * index as f32) * point;
    (edge(local, r, half_angle(n)) >= 0.).then_some(index.rem_euclid(n as i32) as usize)
}

#[test]
fn crafting_hit_test_matches_clockwise_segments_and_excludes_gaps() {
    for n in [1, 2, 5, 7, 9] {
        assert_eq!(sector(Vec2::ZERO, n), None);
        assert_eq!(sector(Vec2::NEG_Y * 300., n), None);
        let step = TAU / n as f32;
        for i in 0..n {
            let center = Rot2::radians(step * i as f32) * Vec2::NEG_Y * 190.;
            assert_eq!(sector(center, n), Some(i));
            if n > 1 {
                assert_eq!(sector(Rot2::radians(step * 0.5) * center, n), None);
            }
        }
    }
}

#[derive(Component, Default)]
struct Wheel {
    pointer: Option<Vec2>,
    focus: Option<usize>,
    drawn: Option<DisplayState>,
}

#[derive(PartialEq)]
struct DisplayState {
    focus: Option<usize>,
    stock: [u16; Supply::MATERIALS.len()],
    near_fire: bool,
    space: u8,
    down: bool,
}

#[derive(Component)]
enum Picture {
    Segment(usize),
    Icon(usize),
}

#[derive(Component)]
enum Caption {
    Product(usize),
    Title,
    Amount(Supply),
    Status,
}

#[derive(Component)]
struct MaterialRow(Supply);

pub(super) fn show(ui: &mut ChildSpawnerCommands, k: &Kit, prefs: &Settings) {
    screens::shade(ui);
    let art = &k.slice;
    let center = Vec2::splat(OUTER);
    ui.spawn((Wheel::default(), middle(size(2. * OUTER, 2. * OUTER))))
        .with_children(|wheel| {
            wheel
                .spawn(tile(
                    Node {
                        flex_direction: FlexDirection::Column,
                        ..middle(rect(OUTER - 324., OUTER * 2. + 21., 648., 46.))
                    },
                    PANEL,
                    14.,
                ))
                .with_children(|tips| {
                    let turn = format!(
                        "{} / {}  切换       {}  制作       {}  返回",
                        prefs.binding_label(Key::Previous),
                        prefs.binding_label(Key::Next),
                        prefs.binding_label(Key::Confirm),
                        prefs.binding_label(Key::Craft)
                    );
                    let size = text_size(&turn, 610., 17.);
                    tips.spawn(k.text(turn, size, WHITE));
                });
            for (i, recipe) in recipes().iter().enumerate() {
                let turn = Rot2::radians(TAU * i as f32 / recipes().len() as f32);
                let corner = center + turn * art.center - art.size * 0.5;
                wheel.spawn((
                    Picture::Segment(i),
                    rect(corner.x, corner.y, art.size.x, art.size.y),
                    UiTransform::from_rotation(turn),
                    ImageNode::new(art.texture.clone()),
                ));
                let at = center + turn * vec2(0., -(INNER + OUTER) * 0.5);
                wheel.spawn((
                    Picture::Icon(i),
                    k.icon(
                        at.x - 34.,
                        at.y - 49.,
                        68.,
                        Glyph::supply(recipe.output),
                        WHITE,
                    ),
                ));
                wheel
                    .spawn(middle(rect(at.x - 60., at.y + 20., 120., 31.)))
                    .with_child((
                        Caption::Product(i),
                        k.text(recipe.output.name(), 19., WHITE),
                    ));
            }
            wheel
                .spawn((
                    tile(
                        Node {
                            border: UiRect::all(px(1.5)),
                            ..size(HUB, HUB)
                        },
                        INK,
                        HUB * 0.5,
                    ),
                    BorderColor::all(RULE),
                ))
                .with_children(|hub| {
                    hub.spawn(middle(rect(0., 15., HUB, 38.)))
                        .with_child((Caption::Title, k.text("", 24., WHITE)));
                    hub.spawn(block(49., 56., HUB - 98., 1.5, RULE));
                    hub.spawn(Node {
                        flex_direction: FlexDirection::Column,
                        justify_content: JustifyContent::Center,
                        row_gap: px(2),
                        ..rect(42., 62., HUB - 84., 113.)
                    })
                    .with_children(|list| {
                        for kind in Supply::MATERIALS {
                            list.spawn((
                                MaterialRow(kind),
                                Node {
                                    align_items: AlignItems::Center,
                                    column_gap: px(9.),
                                    ..size(HUB - 84., 26.)
                                },
                            ))
                            .with_children(|row| {
                                row.spawn((size(26., 26.), k.image(Glyph::supply(kind), WHITE)));
                                row.spawn(k.text(kind.name(), 17., ICE));
                                row.spawn((
                                    Caption::Amount(kind),
                                    Node {
                                        margin: UiRect::left(Val::Auto),
                                        ..default()
                                    },
                                    k.text("", 18., WHITE),
                                ));
                            });
                        }
                    });
                    hub.spawn(middle(rect(0., 180., HUB, 28.)))
                        .with_child((Caption::Status, k.text("", 16., MINT)));
                });
        });
}

fn target(point: Vec2, node: &ComputedNode, pose: &UiGlobalTransform) -> Option<usize> {
    sector(
        (point - pose.translation) * node.inverse_scale_factor,
        recipes().len(),
    )
}

fn turn(focus: Option<usize>, n: usize, forward: bool) -> usize {
    match (focus, forward) {
        (None, true) => 0,
        (Some(i), true) => (i + 1) % n,
        (None | Some(0), false) => n - 1,
        (Some(i), false) => i - 1,
    }
}

fn input(
    mut events: MessageReader<PointerInput>,
    window: Single<&Window, With<PrimaryWindow>>,
    keys: Single<&ActionState<Key>>,
    mut desk: ResMut<Desk>,
    mut wheel: Query<(&mut Wheel, &ComputedNode, &UiGlobalTransform)>,
    mut sounds: MessageWriter<UiSound>,
) {
    let Ok((mut wheel, node, pose)) = wheel.single_mut() else {
        events.clear();
        return;
    };
    let press = |key| keys.just_pressed(&key);
    if !window.focused
        || !desk.crafting
        || desk.click.is_some()
        || press(Key::Back)
        || press(Key::Craft)
    {
        events.clear();
        return;
    }
    // Consume all pointer edges now, including any after the first click.
    let click = events
        .read()
        .find(|event| {
            event.pointer_id == PointerId::Mouse
                && matches!(event.action, PointerAction::Press(PointerButton::Primary))
        })
        .map(|event| event.location.position * window.scale_factor());
    events.clear();
    let pointer = window.physical_cursor_position();
    let moved = wheel.pointer != pointer;
    if moved {
        wheel.pointer = pointer;
    }
    let previous = wheel.focus;
    let forward = press(Key::Next) || press(Key::MenuDown);
    let back = press(Key::Previous) || press(Key::MenuUp);
    let confirm = if let Some(point) = click {
        wheel.focus = target(point, node, pose);
        true
    } else if forward || back {
        if forward != back {
            wheel.focus = Some(turn(wheel.focus, recipes().len(), forward));
        }
        false
    } else if press(Key::Confirm) {
        true
    } else {
        if moved {
            wheel.focus = pointer.and_then(|point| target(point, node, pose));
        }
        false
    };
    if confirm && let Some(i) = wheel.focus {
        let command = Menu::Craft(recipes()[i].output);
        desk.click = Some(command);
        sounds.write(UiSound::Button(command));
    } else if wheel.focus.is_some() && wheel.focus != previous && (forward || back || moved) {
        sounds.write(UiSound::Focus);
    }
}

#[test]
fn crafting_keyboard_starts_at_either_end_and_wraps_even_for_one_recipe() {
    for n in [1, 2, 9] {
        assert_eq!(turn(None, n, true), 0);
        assert_eq!(turn(None, n, false), n - 1);
        assert_eq!(turn(Some(n - 1), n, true), 0);
        assert_eq!(turn(Some(0), n, false), n - 1);
        for i in 0..n {
            let next = turn(Some(i), n, true);
            assert_eq!(turn(Some(next), n, false), i);
        }
    }
}

fn cost(recipe: &Recipe, item: Supply) -> Option<u16> {
    recipe
        .ingredients
        .iter()
        .find(|(kind, _)| *kind == item)
        .map(|&(_, n)| n)
}

fn render(
    desk: Res<Desk>,
    game: Res<Game>,
    mut wheel: Query<&mut Wheel>,
    mut pictures: Query<(&Picture, &mut ImageNode)>,
    mut labels: Query<(&Caption, &mut Text, &mut TextColor, &mut TextFont)>,
    mut rows: Query<(&MaterialRow, &mut Node)>,
    mut scratch: Local<String>,
) {
    let Ok(mut wheel) = wheel.single_mut() else {
        return;
    };
    let p = &game.players[desk.me];
    let focus = wheel.focus;
    let near_fire = game.fire_in_reach(p.pos).is_some();
    let state = DisplayState {
        focus,
        stock: Supply::MATERIALS.map(|kind| p.count(kind)),
        near_fire,
        space: p.space(),
        down: p.hp <= 0.,
    };
    if wheel.drawn.as_ref() == Some(&state) {
        return;
    }
    wheel.drawn = Some(state);
    let active = focus.map(|i| &recipes()[i]);
    let available = |i: usize| recipes()[i].availability(p, near_fire) == Availability::Ready;
    for (part, mut image) in &mut pictures {
        let color = match *part {
            Picture::Segment(i) => match (available(i), focus == Some(i)) {
                (true, true) => AMBER,
                (true, false) => Color::srgb_u8(73, 226, 198),
                (false, true) => Color::srgb_u8(114, 137, 151),
                (false, false) => Color::srgb_u8(62, 87, 104),
            },
            Picture::Icon(i) if focus == Some(i) || available(i) => WHITE,
            Picture::Icon(_) => Color::srgba(0.66, 0.72, 0.76, 0.56),
        };
        if image.color != color {
            image.color = color;
        }
    }
    for (MaterialRow(item), mut row) in &mut rows {
        let display = if active.is_none_or(|r| cost(r, *item).is_some()) {
            Display::Flex
        } else {
            Display::None
        };
        if row.display != display {
            row.display = display;
        }
    }
    for (label, mut text, mut tint, mut font) in &mut labels {
        if let Caption::Product(i) = label {
            tint.set_if_neq(TextColor(if focus == Some(*i) {
                AMBER
            } else if available(*i) {
                WHITE
            } else {
                Color::srgb_u8(162, 180, 189)
            }));
            continue;
        }
        scratch.clear();
        let color = match *label {
            Caption::Title => {
                scratch.push_str(active.map_or("野外制作", |r| r.output.name()));
                WHITE
            }
            Caption::Amount(kind) => {
                let n = p.count(kind);
                if let Some(recipe) = active {
                    let Some(price) = cost(recipe, kind) else {
                        continue;
                    };
                    write!(scratch, "{n} / {price}").unwrap();
                    if n < price { RED } else { MINT }
                } else {
                    write!(scratch, "× {n}").unwrap();
                    WHITE
                }
            }
            Caption::Status => {
                let (label, color) =
                    match active.map(|recipe| (recipe, recipe.availability(p, near_fire))) {
                        None => ("随身材料", ICE),
                        Some((recipe, Availability::Ready)) if recipe.fire => ("可烹饪", MINT),
                        Some((_, Availability::Ready)) => ("可制作", MINT),
                        Some((_, Availability::NeedFire)) => ("请靠近火源", AMBER),
                        Some((recipe, Availability::Missing)) => {
                            let mut prefix = "缺";
                            for &(kind, price) in &recipe.ingredients {
                                if p.count(kind) < price {
                                    scratch.push_str(prefix);
                                    scratch.push_str(kind.name());
                                    prefix = "、";
                                }
                            }
                            ("", RED)
                        }
                        Some((_, Availability::Full)) => ("背包需腾出一格", AMBER),
                        Some((_, Availability::Down)) => ("倒地时无法制作", ICE),
                    };
                scratch.push_str(label);
                color
            }
            Caption::Product(_) => unreachable!(),
        };
        if text.0 != *scratch {
            let length = scratch.chars().count() as f32;
            let size = match label {
                Caption::Amount(_) => (66. / (length * 0.6)).min(18.),
                Caption::Status => (144. / length).min(16.),
                _ => 24.,
            };
            let size = TextFont::from_font_size(size.floor()).font_size;
            if font.font_size != size {
                font.font_size = size;
            }
            text.0.clone_from(&scratch);
        }
        tint.set_if_neq(TextColor(color));
    }
}
