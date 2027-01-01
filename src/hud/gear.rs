use super::*;
use bevy::{
    picking::pointer::{PointerAction, PointerId, PointerInput},
    ui::UiStack,
    window::WindowFocused,
};
use std::fmt::Write;

const SLOT: f32 = 58.;
const HAND: f32 = 86.;
const GAP: f32 = 8.;
const WIDTH: f32 = (SLOT + GAP) * EQUIPPED as f32 + HAND + GAP;
const GLASS: Color = Color::srgba(0.07, 0.12, 0.14, 0.86);
const DROP_MARGIN: f32 = 36.;

#[derive(Component)]
struct Bar;

#[derive(Component, PartialEq)]
pub(super) enum Hit {
    Primary(Option<Menu>),
    Hold(Action),
    Slot(u8),
}

#[derive(Component)]
enum Icon {
    Slot(u8),
    Drag,
}

#[derive(Component)]
enum Caption {
    Count(u8),
    Hint,
}

#[derive(Component)]
struct Reload;

#[derive(Default, Resource)]
struct Drag(Option<(u8, Supply)>);

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Drag>()
        .add_systems(PreUpdate, input)
        .add_systems(PostUpdate, render.after(screen).before(UiSystems::Prepare));
}

pub(super) fn scene(ui: &mut ChildSpawnerCommands) {
    ui.spawn((layer(), Hit::Primary(Some(Menu::Attack))));
}

pub(super) fn backpack(ui: &mut ChildSpawnerCommands, k: &Kit) {
    ui.spawn((
        Bar,
        Node {
            position_type: PositionType::Absolute,
            right: px(26),
            bottom: px(26),
            column_gap: px(GAP),
            align_items: AlignItems::End,
            ..size(WIDTH, HAND)
        },
    ))
    .with_children(|pack| {
        for i in 0..=EQUIPPED {
            let hand = i == EQUIPPED;
            let side = if hand { HAND } else { SLOT };
            let icon = if hand { 62. } else { 44. };
            pack.spawn((
                Hit::Slot(i),
                Hovered::default(),
                tile(
                    middle(Node {
                        flex_direction: FlexDirection::Column,
                        margin: UiRect::left(px(if hand { GAP } else { 0. })),
                        border: UiRect::all(px(if hand { 2. } else { 1. })),
                        ..size(side, side)
                    }),
                    if hand { PANEL } else { GLASS },
                    3.,
                ),
                BorderColor::all(if hand { AMBER } else { RULE }),
            ))
            .with_children(|slot| {
                slot.spawn((
                    Icon::Slot(i),
                    size(icon, icon),
                    k.image(Glyph::Cell, Color::NONE),
                    Pickable::IGNORE,
                ));
                if hand {
                    slot.spawn((
                        Reload,
                        Visibility::Hidden,
                        activity::ring(rect(55., 55., 24., 24.), 4., 0., MINT),
                    ));
                } else {
                    slot.spawn((
                        Caption::Count(i),
                        Visibility::Hidden,
                        tile(
                            Node {
                                position_type: PositionType::Absolute,
                                right: px(1),
                                bottom: px(1),
                                padding: UiRect::horizontal(px(4)),
                                ..default()
                            },
                            INK,
                            7.,
                        ),
                        k.text("", 14., WHITE),
                    ));
                }
            });
        }
        pack.spawn((
            Caption::Hint,
            Visibility::Hidden,
            tile(
                Node {
                    position_type: PositionType::Absolute,
                    right: px(0),
                    bottom: px(HAND + 10.),
                    padding: UiRect::axes(px(16.), px(10.)),
                    ..default()
                },
                PANEL,
                12.,
            ),
            k.text("", 16., WHITE),
        ))
        .remove::<Pickable>();
        pack.spawn((
            Icon::Drag,
            k.icon(
                (WIDTH - 54.) / 2.,
                (HAND - 54.) / 2.,
                54.,
                Glyph::Cell,
                Color::NONE,
            ),
        ));
    });
}

fn playing(desk: &Desk, game: &Game) -> bool {
    game.phase == Phase::Playing
        && desk.mode != Mode::Lost
        && !desk.overlay_open()
        && game.active(desk.me)
}

// Use the laid-out bar's center and density, not the window edges (fog margins).
fn offset(point: Vec2, bar: (&ComputedNode, &UiGlobalTransform)) -> Vec2 {
    (point - bar.1.translation) * bar.0.inverse_scale_factor
}

fn outside(offset: Vec2) -> bool {
    (offset.abs() - vec2(WIDTH, HAND) * 0.5).max_element() > DROP_MARGIN
}

fn input(
    mut events: MessageReader<PointerInput>,
    mut focus: MessageReader<WindowFocused>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut desk: ResMut<Desk>,
    game: Res<Game>,
    mut drag: ResMut<Drag>,
    bar: Query<(&ComputedNode, &UiGlobalTransform), With<Bar>>,
    stack: Res<UiStack>,
    nodes: Query<(
        &ComputedNode,
        &UiGlobalTransform,
        &InheritedVisibility,
        Option<&Pickable>,
        Option<&Hit>,
    )>,
) {
    if focus.read().any(|event| !event.focused)
        || !window.focused
        || window.physical_cursor_position().is_none()
        || !playing(&desk, &game)
    {
        drag.0 = None;
        desk.primary_attack = false;
        desk.primary_work = None;
        events.clear();
        return;
    }
    let p = &game.players[desk.me];
    // Bevy's hover map describes the last position of the frame. A quick drag
    // can cross the whole HUD in that frame, so hit-test at each press instead.
    for event in events
        .read()
        .filter(|event| event.pointer_id == PointerId::Mouse)
    {
        let pos = event.location.position * window.scale_factor();
        match event.action {
            PointerAction::Press(button) if drag.0.is_none() && desk.click.is_none() => {
                let hit = nodes
                    .iter_many(stack.uinodes.iter().rev())
                    .matched()
                    .find(|(node, pose, visible, pick, _)| {
                        visible.get()
                            && pick.is_none_or(|pick| pick.should_block_lower)
                            && node.contains_point(**pose, pos)
                    })
                    .and_then(|(_, _, _, _, hit)| hit);
                match hit {
                    Some(Hit::Slot(i)) => {
                        let Some(item) = p.slot(*i) else { continue };
                        match button {
                            PointerButton::Primary => drag.0 = Some((*i, item)),
                            PointerButton::Secondary => {
                                desk.click = Some(Menu::Item(ItemCommand::Use(*i, item)))
                            }
                            _ => {}
                        }
                    }
                    Some(Hit::Hold(task)) if button == PointerButton::Primary => {
                        desk.primary_work = Some(*task);
                    }
                    Some(Hit::Primary(command)) if button == PointerButton::Primary => {
                        desk.primary_attack = *command == Some(Menu::Attack);
                        desk.click = *command;
                    }
                    _ => {}
                }
            }
            PointerAction::Release(PointerButton::Primary) => {
                desk.primary_attack = false;
                desk.primary_work = None;
                if let Some((i, item)) = drag.0.take()
                    && p.slot(i) == Some(item)
                    && desk.click.is_none()
                    && let Ok(bar) = bar.single()
                    && outside(offset(pos, bar))
                {
                    desk.click = Some(Menu::Item(ItemCommand::Drop(i, item)));
                }
            }
            PointerAction::Cancel => {
                desk.primary_attack = false;
                desk.primary_work = None;
                drag.0 = None;
            }
            _ => {}
        }
    }
}

fn describe(s: &mut String, i: u8, p: &Person, game: &Game) {
    let Some(item) = p.slot(i) else {
        if i == EQUIPPED {
            write!(s, "徒手  ·  伤害 {}", game.damage(None)).unwrap();
        }
        return;
    };
    s.push_str(item.name());
    s.push_str("  ·  ");
    if item.handheld() {
        if item.weapon() {
            write!(s, "伤害 {}  ·  ", game.damage(Some(item))).unwrap();
            if matches!(item, Supply::Shovel | Supply::Pickaxe) {
                s.push_str("可破冰  ·  ");
            }
        } else {
            s.push_str("照明，失温减半  ·  ");
        }
        s.push_str(if i != EQUIPPED {
            "右键装备"
        } else if p.space() == 0 {
            "背包已满"
        } else {
            "右键收起"
        });
    } else if let Some(meal) = item.nutrition() {
        write!(
            s,
            "饱食 +{}  体温 +{}  生命 +{}",
            meal.food, meal.heat, meal.hp
        )
        .unwrap();
        if meal.warmth > 0. {
            write!(s, "  ·  暖身 {}s", meal.warmth).unwrap();
        }
        s.push_str("  ·  右键食用");
    } else {
        match item {
            Supply::Fish | Supply::Meat => s.push_str("靠火烤熟"),
            Supply::Cell => s.push_str("供电或维修"),
            Supply::Campfire if game.fires.len() >= MAX_FIRES => s.push_str("营火已达上限"),
            Supply::Campfire | Supply::Trap | Supply::Alarm | Supply::Mine | Supply::Bait => {
                s.push_str("右键放置")
            }
            Supply::Flare | Supply::Smoke => s.push_str("右键发射"),
            Supply::Bandage => s.push_str("右键止血"),
            Supply::Antidote => s.push_str("右键解毒"),
            Supply::Splint => s.push_str("右键固定骨折"),
            Supply::Radio => s.push_str("右键操作 · 通讯页调频"),
            Supply::Pack => s.push_str("右键扩容"),
            Supply::Keycard => s.push_str("开门"),
            Supply::Arrow => s.push_str("弓弩用"),
            Supply::Ammo => s.push_str("枪械用"),
            _ => s.push_str("制作材料"),
        }
    }
}

#[derive(Default)]
struct Receipt {
    last: Option<[Option<Stack>; SLOTS as usize]>,
    message: String,
    until: f64,
}

impl Receipt {
    fn observe(&mut self, p: &Person, now: f64, fresh: bool) {
        let Some(previous) = &self.last else {
            self.last = Some(p.pack);
            return;
        };
        if fresh {
            self.last = Some(p.pack);
            self.message.clear();
            return;
        }
        if *previous == p.pack {
            return;
        }
        // Compare totals, not slots: equipping, swapping or sorting a full
        // pack should never claim that the player has acquired a new item.
        let mut changed = false;
        for (i, stack) in p.pack.iter().enumerate() {
            let Some(Stack { kind, .. }) = *stack else {
                continue;
            };
            if p.pack[..i].iter().flatten().any(|s| s.kind == kind) {
                continue;
            }
            let before = previous
                .iter()
                .flatten()
                .filter(|s| s.kind == kind)
                .map(|s| s.count)
                .sum::<u16>();
            let gained = p.count(kind).saturating_sub(before);
            if gained > 0 {
                if !changed {
                    self.message.clear();
                    changed = true;
                } else {
                    self.message.push_str("   ");
                }
                write!(self.message, "{} +{gained}", kind.name()).unwrap();
                self.until = now + 2.;
            }
        }
        self.last = Some(p.pack);
    }
}

fn render(
    desk: Res<Desk>,
    game: Res<Game>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut drag: ResMut<Drag>,
    time: Res<Time<Real>>,
    mut receipt: Local<Receipt>,
    bar: Query<(&ComputedNode, &UiGlobalTransform, Ref<Bar>)>,
    mut slots: Query<(&Hit, &Hovered, &mut BackgroundColor)>,
    mut reload: Query<(&mut Visibility, &mut BorderGradient), (With<Reload>, Without<Caption>)>,
    mut images: Query<(&Icon, &mut ImageNode, &mut UiTransform)>,
    mut labels: Query<(
        &Caption,
        &mut Text,
        &mut TextColor,
        &mut Visibility,
        &mut Node,
    )>,
    mut scratch: Local<String>,
) {
    let Ok((node, pose, bar)) = bar.single() else {
        drag.0 = None;
        return;
    };
    let p = &game.players[desk.me];
    let kit = &game.arsenal.kits[desk.me];
    if let Ok((mut visible, gradient)) = reload.single_mut() {
        if let Some(spec) = kit.reloading.and_then(winter_sim::arsenal::ranged) {
            activity::fill(
                gradient,
                1. - f32::from(kit.recovery) / f32::from(spec.reload),
                MINT,
            );
            visible.set_if_neq(Visibility::Inherited);
        } else {
            visible.set_if_neq(Visibility::Hidden);
        }
    }
    let now = time.elapsed_secs_f64();
    receipt.observe(p, now, bar.is_added());
    let pointer = window.physical_cursor_position();
    let active = playing(&desk, &game) && window.focused && pointer.is_some();
    if !active || drag.0.is_some_and(|(i, item)| p.slot(i) != Some(item)) {
        drag.0 = None;
    }
    let mut hovered = None;
    for (hit, over, mut bg) in &mut slots {
        let Hit::Slot(i) = *hit else { continue };
        let tint = if active && over.get() && drag.0.is_none() {
            hovered = Some(i);
            HOVER
        } else if i == EQUIPPED {
            PANEL
        } else {
            GLASS
        };
        bg.set_if_neq(BackgroundColor(tint));
    }
    let cursor = drag.0.and(pointer).map(|pos| offset(pos, (node, pose)));
    for (icon, mut image, mut pose) in &mut images {
        let (item, tint) = match *icon {
            Icon::Slot(i) => {
                let dragging = drag.0.is_some_and(|(slot, _)| slot == i);
                (
                    p.slot(i),
                    if dragging {
                        WHITE.with_alpha(0.3)
                    } else {
                        WHITE
                    },
                )
            }
            Icon::Drag => {
                if let Some(pos) = cursor {
                    pose.set_if_neq(UiTransform::from_xy(px(pos.x), px(pos.y)));
                }
                (drag.0.map(|(_, item)| item), WHITE)
            }
        };
        let color = if item.is_some() { tint } else { Color::NONE };
        if image.color != color {
            image.color = color;
        }
        if let Some(item) = item {
            let rect = Some(Glyph::supply(item).rect());
            if image.rect != rect {
                image.rect = rect;
            }
        }
    }
    for (caption, mut text, mut color, mut visible, mut node) in &mut labels {
        let s = &mut *scratch;
        s.clear();
        let tint = match *caption {
            Caption::Count(i) => {
                let count = p.slot_count(i);
                if count > 1 {
                    write!(s, "{count}").unwrap();
                }
                WHITE
            }
            Caption::Hint => {
                let (right, bottom) = if cursor.is_some() {
                    (WIDTH + 12., 10.)
                } else {
                    (0., HAND + 10.)
                };
                if node.right != px(right) {
                    node.right = px(right);
                    node.bottom = px(bottom);
                }
                if let Some(pos) = cursor {
                    if drag
                        .0
                        .is_some_and(|(slot, _)| !game.can_drop(desk.me, slot))
                    {
                        s.push_str("地面已满");
                        RED
                    } else if outside(pos) {
                        s.push_str("松开丢弃整组");
                        RED
                    } else {
                        s.push_str("拖出丢弃");
                        AMBER
                    }
                } else if let Some(i) = hovered {
                    describe(s, i, p, &game);
                    WHITE
                } else {
                    if now < receipt.until {
                        s.push_str(&receipt.message);
                    }
                    MINT
                }
            }
        };
        visible.set_if_neq(if s.is_empty() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
        if !s.is_empty() && text.0 != *s {
            text.0.clone_from(s);
        }
        if color.0 != tint {
            color.0 = tint;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorting_and_equipping_never_create_a_pickup_receipt() {
        let mut p = Game::lobby().players[0];
        let mut receipt = Receipt::default();
        p.pack.fill(None);
        p.pack[0] = Some(Stack::one(Supply::Axe));
        p.pack[1] = Some(Stack::one(Supply::Wood));
        receipt.observe(&p, 1., true);
        p.pack.swap(0, EQUIPPED as usize);
        p.pack.swap(1, 2);
        receipt.observe(&p, 2., false);
        assert!(receipt.message.is_empty());
        p.pack[2].as_mut().unwrap().count += 2;
        receipt.observe(&p, 3., false);
        assert_eq!(receipt.message, "木材 +2");
        p.pack[2] = None;
        receipt.observe(&p, 4., false);
        assert_eq!(receipt.until, 5.);
        receipt.observe(&p, 4.1, true);
        assert!(receipt.message.is_empty());
    }

    #[test]
    fn drag_must_clear_the_entire_bar_including_the_hand() {
        let half = vec2(WIDTH, HAND) * 0.5;
        assert!(!outside(vec2(half.x - HAND / 2., 0.)));
        assert!(!outside(vec2(-half.x - 36., half.y + 36.)));
        assert!(outside(vec2(0., -half.y - 37.)));
        assert!(outside(vec2(half.x + 37., 0.)));
    }

    #[test]
    fn drag_threshold_scales_with_canvas_inside_fog_margins() {
        // 2560 x 1600 canvas, with 440 physical pixels of fog on either side.
        let node = ComputedNode {
            inverse_scale_factor: 0.5,
            ..default()
        };
        let pose = UiGlobalTransform::from_xy(440. + 2. * 1042., 2. * 731.);
        let drop_at = |x, y| outside(offset(vec2(x, y), (&node, &pose)));
        assert!(!drop_at(440. + 2. * 794., 1480.));
        assert!(drop_at(440. + 2. * 793., 1480.));
        assert!(!drop_at(2800., 1304.));
        assert!(drop_at(2800., 1302.));
    }
}
