use super::*;
use crate::{display::CANVAS, world};
use std::fmt::Write;
use winter_sim::{cabin, field::Contents, workshop::STORAGE};

const WIDTH: f32 = 224.;
const ROW: f32 = 43.;
const HEADER: f32 = 43.;
const GLASS: Color = Color::srgba(0.038, 0.095, 0.125, 0.955);

#[derive(Component, Default)]
pub(super) struct Callout(Option<Contents>);

#[derive(Component)]
pub(super) struct Row(usize);

#[derive(Component)]
pub(super) struct Lead;

#[derive(Component)]
pub(super) struct Icon(usize);

#[derive(Component)]
pub(super) enum Label {
    Title,
    Hint,
    Name(usize),
    Count(usize),
}

pub(super) fn spawn(ui: &mut ChildSpawnerCommands, k: &Kit) {
    ui.spawn((
        Callout::default(),
        Visibility::Hidden,
        tile(rect(0., 0., WIDTH, HEADER), GLASS, 14.),
    ))
    .with_children(|panel| {
        panel.spawn((Lead, block(0., 0., 1., 3., AMBER), Pickable::IGNORE));
        panel.spawn((block(12., 14., 4., 16., AMBER), Pickable::IGNORE));
        panel.spawn((Label::Title, k.label(24., 9., "", 18., WHITE)));
        panel.spawn((
            Label::Hint,
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                right: px(14),
                ..default()
            },
            k.text("", 14., MINT),
        ));
        for i in 0..STORAGE {
            panel
                .spawn((
                    Row(i),
                    Hovered::default(),
                    gear::Hit::Primary(None),
                    tile(
                        rect(8., HEADER + ROW * i as f32, WIDTH - 16., ROW - 4.),
                        TILE,
                        8.,
                    ),
                ))
                .with_children(|row| {
                    row.spawn((Icon(i), k.icon(7., 3., 33., Glyph::Cell, WHITE)));
                    row.spawn((Label::Name(i), k.label(48., 8., "", 16., WHITE)));
                    row.spawn((
                        Label::Count(i),
                        Node {
                            position_type: PositionType::Absolute,
                            top: px(9),
                            right: px(10),
                            ..default()
                        },
                        k.text("", 15., AMBER),
                    ));
                });
        }
    });
}

// The unparented lens renders into an image. Project with this frame's pose
// before transform propagation, and use canvas units, not window pixels.
fn project(camera: &Camera, pose: &Transform, pos: Vec2) -> Option<Vec2> {
    let point = world::at(pos, cabin::lift(pos) + 0.81);
    let ndc = camera.world_to_ndc(&GlobalTransform::from(*pose), point)?;
    (ndc.xy().abs().max_element() <= 1. && (0. ..=1.).contains(&ndc.z))
        .then(|| (ndc.xy() * vec2(0.5, -0.5) + Vec2::splat(0.5)) * CANVAS.as_vec2())
}

fn place(anchor: Vec2, count: usize) -> (Vec2, f32, f32) {
    let height = HEADER + count as f32 * ROW + if count == 0 { 0. } else { 5. };
    let canvas = CANVAS.as_vec2();
    // Place the list on the side away from the player. Leave room for the
    // compass, action prompt and hotbar, even with eight stacks on display.
    let right = anchor.x >= canvas.x * 0.5;
    let gap = if right { 62. } else { -62. - WIDTH };
    let side = if (12. ..=canvas.x - WIDTH - 12.).contains(&(anchor.x + gap)) {
        right
    } else {
        !right
    };
    let x = anchor.x + if side { 62. } else { -62. - WIDTH };
    let top = (anchor.y - 70.).clamp(178., canvas.y - 148. - height);
    (
        vec2(x, top).round(),
        height,
        if side { -48. } else { WIDTH },
    )
}

pub(super) fn update(
    desk: Res<Desk>,
    game: Res<Game>,
    lens: Single<(&Camera, &Transform), With<Camera3d>>,
    mut panel: Query<(&mut Callout, &mut Node, &mut Visibility)>,
    mut leads: Query<&mut Node, (With<Lead>, Without<Callout>, Without<Row>)>,
    mut buttons: Query<
        (
            &Row,
            &mut Node,
            &Hovered,
            &mut BackgroundColor,
            &mut gear::Hit,
        ),
        Without<Callout>,
    >,
    mut icons: Query<(&Icon, &mut ImageNode)>,
    mut labels: Query<(&Label, &mut Text, &mut TextColor)>,
) {
    let Ok((mut last, mut panel, mut visible)) = panel.single_mut() else {
        return;
    };
    if desk.overlay_open() {
        return;
    }
    let Some(contents) = game.contents(desk.me, desk.inspecting) else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    let Some(anchor) = project(lens.0, lens.1, contents.pos) else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    visible.set_if_neq(Visibility::Inherited);
    let count = contents.items.iter().flatten().count();
    let (origin, height, line) = place(anchor, count);
    if panel.left != px(origin.x) || panel.top != px(origin.y) || panel.height != px(height) {
        panel.left = px(origin.x);
        panel.top = px(origin.y);
        panel.height = px(height);
    }
    let mut lead = leads.single_mut().unwrap();
    let y = (anchor.y - origin.y).round().clamp(14., height - 14.);
    if lead.left != px(line) || lead.top != px(y) {
        lead.left = px(line);
        lead.top = px(y);
        lead.width = px(48.);
    }
    let refresh = last.0.as_ref() != Some(&contents);
    for (&Row(i), mut node, hovered, mut bg, mut hit) in &mut buttons {
        let find = contents.items[i];
        let command = find.and_then(|f| f.take).map(Menu::Issue);
        if refresh {
            let display = if find.is_some() {
                Display::Flex
            } else {
                Display::None
            };
            if node.display != display {
                node.display = display;
            }
            hit.set_if_neq(gear::Hit::Primary(command));
        }
        let tint = if command.is_none() {
            RULE
        } else if hovered.get() {
            HOVER
        } else {
            TILE
        };
        bg.set_if_neq(BackgroundColor(tint));
    }
    if !refresh {
        return;
    }
    for (&Icon(i), mut image) in &mut icons {
        if let Some(find) = contents.items[i] {
            image.rect = Some(Glyph::supply(find.stack.kind).rect());
            image.color = if find.take.is_some() { WHITE } else { ICE };
        }
    }
    for (label, mut text, mut color) in &mut labels {
        let (value, tint) = match *label {
            Label::Title => (contents.name, WHITE),
            Label::Hint if count == 0 => ("已取空", ICE),
            Label::Hint if contents.items.iter().flatten().any(|f| f.take.is_some()) => ("", MINT),
            Label::Hint => ("背包已满", AMBER),
            Label::Name(i) => {
                let Some(find) = contents.items[i] else {
                    continue;
                };
                (
                    find.stack.kind.name(),
                    if find.take.is_some() { WHITE } else { ICE },
                )
            }
            Label::Count(i) => {
                let Some(find) = contents.items[i] else {
                    continue;
                };
                text.0.clear();
                write!(text.0, "×{}", find.stack.count).unwrap();
                continue;
            }
        };
        if text.0 != value {
            text.0.clear();
            text.0.push_str(value);
        }
        color.set_if_neq(TextColor(tint));
    }
    last.0 = Some(contents);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn even_a_full_locker_stays_inside_the_play_area_at_either_edge() {
        let canvas = CANVAS.as_vec2();
        for x in [0., 520., 760., canvas.x] {
            for y in [0., 400., canvas.y] {
                let (origin, height, _) = place(vec2(x, y), STORAGE);
                assert!(origin.x >= 0. && origin.x + WIDTH <= canvas.x);
                assert!(origin.y >= 0. && origin.y + height <= canvas.y - 148.);
                assert!(origin.x > x || origin.x + WIDTH < x);
            }
        }
    }
}
