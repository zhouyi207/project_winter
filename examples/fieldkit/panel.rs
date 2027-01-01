use super::{Catalog, View, stage::Orbit};
use bevy::{picking::hover::Hovered, prelude::*, ui::Pressed, ui_widgets::Button};

pub(super) const SIDEBAR: f32 = 264.;
const PAGE: usize = 32;
const CLIPS: usize = 6;
const INK: Color = Color::srgb(0.054, 0.115, 0.169);
const GRAY: Color = Color::srgb(0.56, 0.675, 0.74);
const MUTED: Color = Color::srgb(0.23, 0.32, 0.40);
const ORANGE: Color = Color::srgb(1.0, 0.44, 0.20);
const WHITE: Color = Color::srgb(0.97, 0.985, 1.0);

#[derive(Component, Clone, Copy)]
pub(super) enum Control {
    Item(usize),
    NextPage,
    Detail(usize),
    Clip(usize),
    ClipPage(bool),
    Play,
    Rig,
}

#[derive(Component)]
pub(super) enum Field {
    Title,
    Info,
    Stat(usize),
    Button(Control),
    Help,
}

#[derive(Component)]
pub(super) struct Timeline;

fn position(left: f32, top: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(left),
        top: px(top),
        ..default()
    }
}

fn label(font: &Handle<Font>, value: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (
        Text::new(value),
        TextFont::from_font_size(size).with_font(font.clone()),
        TextColor(color),
    )
}

fn button(font: &Handle<Font>, control: Control, text: &str, width: f32) -> impl Bundle {
    let nav = matches!(control, Control::Item(_));
    (
        control,
        Button,
        Hovered::default(),
        Node {
            width: px(width),
            height: if nav { percent(100) } else { px(37.) },
            justify_content: if nav {
                JustifyContent::Start
            } else {
                JustifyContent::Center
            },
            padding: UiRect::left(px(if nav { 8. } else { 0. })),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(Color::NONE),
        children![(
            Field::Button(control),
            label(font, text, if nav { 14. } else { 15. }, WHITE)
        )],
    )
}

pub(super) fn setup(
    mut commands: Commands,
    server: Res<AssetServer>,
    camera: Single<Entity, With<Camera3d>>,
    catalog: Res<Catalog>,
) {
    let font = server.load("ui/Fieldkit.ttf");
    commands
        .spawn((
            UiTargetCamera(*camera),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    width: px(SIDEBAR),
                    height: percent(100),
                    ..default()
                },
                BackgroundColor(INK),
            ))
            .with_children(|rail| {
                rail.spawn((
                    Node {
                        width: px(45),
                        height: px(45),
                        ..position(24., 29.)
                    },
                    ImageNode::new(server.load("ui/summit.png")),
                ));
                rail.spawn((position(81., 23.), label(&font, "FIELDKIT", 25., WHITE)));
                rail.spawn((
                    position(83., 56.),
                    label(&font, "雪  野  资  产  库", 12., GRAY),
                ));
                if catalog.0.len() > PAGE {
                    rail.spawn(position(17., 89.)).with_child(button(
                        &font,
                        Control::NextPage,
                        "",
                        164.,
                    ));
                } else {
                    rail.spawn((position(30., 104.), label(&font, "资产目录", 13., GRAY)));
                }
                rail.spawn((
                    position(211., 104.),
                    label(&font, format!("{:02}", catalog.0.len()), 13., GRAY),
                ));
                let rows = catalog.0.len().min(PAGE).div_ceil(2);
                let step = (446. / rows as f32).min(48.);
                for (i, item) in catalog.0.iter().enumerate() {
                    rail.spawn(Node {
                        height: px((step - 2.).min(37.)),
                        ..position(
                            12. + (i % PAGE / rows) as f32 * 121.,
                            135. + (i % rows) as f32 * step,
                        )
                    })
                    .with_child(button(
                        &font,
                        Control::Item(i),
                        &format!("{:02}  {}", i + 1, item.name),
                        119.,
                    ));
                }
                rail.spawn((
                    Node {
                        position_type: PositionType::Absolute,
                        left: px(28.),
                        bottom: px(210.),
                        width: px(208),
                        height: px(1),
                        ..default()
                    },
                    BackgroundColor(MUTED),
                ));
                for (i, text) in ["三角面", "顶点", "材质", "骨骼", "文件大小"]
                    .iter()
                    .enumerate()
                {
                    let bottom = px(161. - i as f32 * 33.);
                    let at = Node {
                        position_type: PositionType::Absolute,
                        bottom,
                        ..default()
                    };
                    rail.spawn((
                        Node {
                            left: px(30.),
                            ..at.clone()
                        },
                        label(&font, *text, 14., GRAY),
                    ));
                    rail.spawn((
                        Node {
                            right: px(30.),
                            ..at
                        },
                        Field::Stat(i),
                        label(&font, "", 15., WHITE),
                    ));
                }
            });
            root.spawn(Node {
                flex_grow: 1.,
                height: percent(100),
                ..default()
            })
            .with_children(|main| {
                main.spawn((position(36., 23.), Field::Title, label(&font, "", 32., INK)));
                main.spawn((
                    position(38., 71.),
                    Field::Info,
                    label(&font, "", 14., MUTED),
                ));
                main.spawn(Node {
                    position_type: PositionType::Absolute,
                    top: px(35.),
                    right: px(34.),
                    column_gap: px(5.),
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(button(&font, Control::Detail(0), "近景   0", 86.));
                    row.spawn(button(&font, Control::Detail(1), "远景   1", 86.));
                });
                main.spawn((
                    Timeline,
                    Node {
                        position_type: PositionType::Absolute,
                        bottom: px(61.),
                        width: percent(100),
                        justify_content: JustifyContent::Center,
                        column_gap: px(5.),
                        ..default()
                    },
                ))
                .with_children(|row| {
                    row.spawn(button(&font, Control::Play, "", 81.));
                    row.spawn(button(&font, Control::ClipPage(false), "<", 36.));
                    for i in 0..CLIPS {
                        row.spawn(button(&font, Control::Clip(i), "", 74.));
                    }
                    row.spawn(button(&font, Control::ClipPage(true), "", 87.));
                    row.spawn(button(&font, Control::Rig, "骨架   B", 86.));
                });
                main.spawn((Node {
                    position_type: PositionType::Absolute,
                    bottom: px(20.),
                    width: percent(100),
                    justify_content: JustifyContent::Center,
                    ..default()
                },))
                    .with_child((Field::Help, label(&font, "", 14., MUTED)));
            });
        });
}

pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    clicks: Query<&Control, Added<Pressed>>,
    catalog: Res<Catalog>,
    mut view: ResMut<View>,
    mut orbit: ResMut<Orbit>,
    mut exit: MessageWriter<AppExit>,
) {
    if keys.just_pressed(KeyCode::KeyG) && super::camp::available(&catalog)
        || view.camp && keys.just_pressed(KeyCode::Escape)
    {
        view.camp = !view.camp;
        return;
    }
    if view.camp {
        return;
    }
    let count = catalog.0.len();
    let clips = catalog.0[view.item].clips.len();
    let action = if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        None
    } else if keys.just_pressed(KeyCode::KeyR) {
        *orbit = default();
        None
    } else if keys.just_pressed(KeyCode::PageDown) {
        Some(Control::NextPage)
    } else if keys.just_pressed(KeyCode::PageUp) {
        let pages = count.div_ceil(PAGE);
        Some(Control::Item((view.item / PAGE + pages - 1) % pages * PAGE))
    } else if keys.any_just_pressed([KeyCode::ArrowLeft, KeyCode::ArrowUp]) {
        Some(Control::Item((view.item + count - 1) % count))
    } else if keys.any_just_pressed([KeyCode::ArrowRight, KeyCode::ArrowDown]) {
        Some(Control::Item((view.item + 1) % count))
    } else if keys.just_pressed(KeyCode::KeyL) {
        Some(Control::Detail(1 - view.lod))
    } else if clips > 0 && keys.just_pressed(KeyCode::Space) {
        Some(Control::Play)
    } else if clips > 0 && keys.just_pressed(KeyCode::KeyB) {
        Some(Control::Rig)
    } else if clips > 0 && keys.just_pressed(KeyCode::Enter) {
        let advance = if keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
            clips - 1
        } else {
            1
        };
        Some(Control::Clip((view.clip + advance) % clips))
    } else {
        clicks.iter().next().copied()
    };
    match action {
        Some(selection @ (Control::Item(_) | Control::NextPage)) => {
            let item = if let Control::Item(index) = selection {
                index
            } else {
                (view.item / PAGE + 1) % count.div_ceil(PAGE) * PAGE
            };
            *view = View {
                item,
                lod: view.lod,
                ..default()
            }
        }
        Some(Control::Detail(i)) => view.lod = i,
        Some(Control::Rig) => view.skeleton = !view.skeleton,
        Some(Control::Play) => view.paused = !view.paused,
        Some(Control::Clip(i)) => view.clip = i,
        Some(Control::ClipPage(next)) => {
            let pages = clips.div_ceil(CLIPS);
            let offset = if next { 1 } else { pages - 1 };
            view.clip = (view.clip / CLIPS + offset) % pages * CLIPS;
        }
        None => {}
    }
}

fn selected(control: Control, view: &View) -> bool {
    match control {
        Control::Item(index) => view.item == index,
        Control::NextPage | Control::ClipPage(_) => false,
        Control::Detail(index) => view.lod == index,
        Control::Clip(index) => view.clip == index,
        Control::Play => view.paused,
        Control::Rig => view.skeleton,
    }
}

pub(super) fn refresh(
    view: Res<View>,
    catalog: Res<Catalog>,
    mut labels: Query<(&Field, &mut Text, &mut TextColor)>,
    mut buttons: Query<
        (&mut Control, Ref<Hovered>, &mut BackgroundColor, &mut Node),
        Without<Timeline>,
    >,
    mut timeline: Single<&mut Node, With<Timeline>>,
    mut panel: Single<&mut Visibility, With<UiTargetCamera>>,
) {
    if view.is_changed() {
        **panel = if view.camp {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    if view.camp {
        return;
    }
    let item = &catalog.0[view.item];
    let first = view.clip / CLIPS * CLIPS;
    for (mut key, hover, mut bg, mut node) in &mut buttons {
        if !view.is_changed() && !hover.is_changed() {
            continue;
        }
        if let Control::Clip(i) = *key
            && view.is_changed()
        {
            *key = Control::Clip(first + i % CLIPS);
        }
        let control = *key;
        if let Control::ClipPage(_) = control {
            node.display = if item.clips.len() > CLIPS {
                Display::Flex
            } else {
                Display::None
            };
        }
        if let Control::Item(i) = control {
            node.display = if i / PAGE == view.item / PAGE {
                Display::Flex
            } else {
                Display::None
            };
        }
        if let Control::Clip(i) = control {
            node.display = if i < item.clips.len() {
                Display::Flex
            } else {
                Display::None
            };
        }
        let nav = matches!(control, Control::Item(_));
        bg.0 = match (nav, selected(control, &view), hover.get()) {
            (true, true, _) => ORANGE,
            (true, _, true) => MUTED,
            (true, _, _) => Color::NONE,
            (false, true, _) => INK,
            (false, _, true) => WHITE,
            (false, _, _) => Color::srgba(1., 1., 1., 0.63),
        };
    }
    if !view.is_changed() {
        return;
    }
    timeline.display = if item.clips.is_empty() {
        Display::None
    } else {
        Display::Flex
    };
    let data = &item.lods[view.lod];
    for (field, mut text, mut color) in &mut labels {
        **text = match *field {
            Field::Title => item.name.clone(),
            Field::Info => format!(
                "{}   /   LOD {}   /   {:.2} m",
                item.id.to_uppercase(),
                view.lod,
                data.bounds[1][1] - data.bounds[0][1]
            ),
            Field::Stat(i) => match i {
                0 => data.triangles.to_string(),
                1 => data.vertices.to_string(),
                2 => data.primitives.to_string(),
                3 => item.bones.to_string(),
                _ => format!("{:.2} MB", data.bytes as f32 / 1_000_000.),
            },
            Field::Button(control) => {
                let control = match control {
                    Control::Clip(i) => Control::Clip(first + i),
                    other => other,
                };
                let active = selected(control, &view);
                color.0 = if active == matches!(control, Control::Item(_)) {
                    INK
                } else {
                    WHITE
                };
                match control {
                    Control::NextPage => format!(
                        "目录 {}/{}    下一页",
                        view.item / PAGE + 1,
                        catalog.0.len().div_ceil(PAGE)
                    ),
                    Control::ClipPage(true) => format!(
                        "{}/{}   >",
                        first / CLIPS + 1,
                        item.clips.len().div_ceil(CLIPS)
                    ),
                    Control::Play => if view.paused { "播放" } else { "暂停" }.into(),
                    Control::Clip(i) if i < item.clips.len() => match item.clips[i].name.as_str() {
                        "Idle" => "待机",
                        "Gait" => "奔跑",
                        "Strike" if item.id == "rabbit" => "跳跃",
                        "Strike" => "扑击",
                        "Walk" => "行走",
                        "Run" => "奔跑",
                        "Repair" => "维修",
                        "Signal" => "示意",
                        "Chop" => "挥斧",
                        "Sit" => "坐下",
                        "Warm" => "烤火",
                        "Sleep" => "睡觉",
                        "Punch" => "空手",
                        "Bash" => "挥棍",
                        "Slash" => "挥刀",
                        "Thrust" => "刺击",
                        "Dig" => "铲雪",
                        "Mine" => "挖矿",
                        "Search" => "搜查",
                        "Gather" => "采集",
                        "Rescue" => "救援",
                        "Lever" => "拉杆",
                        "Radio" => "通话",
                        "Pour" => "加油",
                        "Lift" => "抬起",
                        "Carry" => "搬运",
                        "Haul" => "搬运走",
                        "Fish" => "钓鱼",
                        "Reel" => "收线",
                        "Down" => "倒地",
                        "Flinch" => "受击",
                        "Eat" => "进食",
                        "Treat" => "治疗",
                        "Place" => "放置",
                        "Limp" => "伤行",
                        "Cold" => "寒冷",
                        "Winded" => "疲劳",
                        "Caught" => "被困",
                        "Board" => "登车",
                        name => name,
                    }
                    .into(),
                    _ => continue,
                }
            }
            Field::Help => {
                let more = if item.clips.is_empty() {
                    ""
                } else {
                    "      回车  切换动作      空格  暂停"
                };
                let scene = if super::camp::available(&catalog) {
                    "      G  营地场景"
                } else {
                    ""
                };
                format!(
                    "方向键  切换资产      拖动  旋转      滚轮  缩放      R  复位      L  切换精度{more}{scene}"
                )
            }
        };
    }
}
