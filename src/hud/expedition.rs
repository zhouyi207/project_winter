use super::*;
use std::fmt::Write;

#[derive(Component, Copy, Clone)]
pub(super) enum Field {
    Vital(usize),
    Clock,
    Hazard(Route),
    RouteName(Route),
    Map,
    Destination,
    Advice,
    Shortcut,
    Goal,
    Weather,
    Night,
    Ally(usize),
}

#[derive(Component, Copy, Clone)]
pub(super) enum Instrument {
    Vital(usize),
    Selected(Route),
}

#[derive(Component, Copy, Clone)]
pub(super) enum Meter {
    Life,
    Ally(usize),
    Objective,
}

#[derive(Component)]
pub(super) enum Compass {
    Dial,
    Letter,
    Waypoint,
    Aid,
}

#[derive(Component)]
pub(super) struct Tracker;

const VITALS: [(Glyph, Color); 4] = [
    (Glyph::Heart, RED),
    (Glyph::Energy, MINT),
    (Glyph::Heat, BLUE),
    (Glyph::Food, AMBER),
];

pub(super) fn play(ui: &mut ChildSpawnerCommands, k: &Kit, d: &Desk) {
    gear::scene(ui);
    squad(ui, k, d);
    status(ui, k);
    objective(ui, k);
    tracker(ui, k);
    gear::backpack(ui, k);
}

fn squad(ui: &mut ChildSpawnerCommands, k: &Kit, d: &Desk) {
    ui.spawn(k.plate(rect(26., 26., 164., 76.)))
        .with_children(|list| {
            for (column, i) in (0..SEATS).filter(|&i| i != d.me).enumerate() {
                let tone = swatch(d.suits[i]);
                let x = 9. + 51. * column as f32;
                list.spawn((
                    Meter::Ally(i),
                    activity::ring(middle(rect(x, 7., 44., 44.)), 3., 0., tone),
                ))
                .with_child(k.text((i + 1).to_string(), 19., tone));
                list.spawn(middle(rect(x - 3., 51., 50., 20.)))
                    .with_child((Field::Ally(i), k.text("", 13., ICE)));
            }
        });
}

fn status(ui: &mut ChildSpawnerCommands, k: &Kit) {
    ui.spawn(k.plate(rect(26., 660., 354., 114.)))
        .with_children(|panel| {
            panel
                .spawn((
                    Meter::Life,
                    activity::ring(rect(12., 17., 80., 80.), 5., 1., RED),
                ))
                .with_children(|life| {
                    life.spawn(k.icon(26., 6., 18., Glyph::Heart, RED));
                    life.spawn(middle(rect(1., 24., 68., 36.)))
                        .with_child((Field::Vital(0), k.text("", 27., WHITE)));
                });
            for (i, (symbol, color)) in VITALS.into_iter().enumerate().skip(1) {
                let y = 16. + (i - 1) as f32 * 31.;
                panel.spawn(k.icon(103., y, 20., symbol, color));
                panel
                    .spawn(middle(rect(207., y - 2., 36., 24.)))
                    .with_child((Field::Vital(i), k.text("", 15., WHITE)));
                panel
                    .spawn((rect(130., y + 7., 76., 6.), BackgroundColor(TILE)))
                    .with_child((Instrument::Vital(i), layer(), BackgroundColor(color)));
            }
            compass(panel, k);
        });
}

fn compass(panel: &mut ChildSpawnerCommands, k: &Kit) {
    // Rotate the rose under a fixed sight mark, counter-rotating its labels.
    panel.spawn(tile(rect(249., 9., 96., 96.), ICE, 48.));
    panel
        .spawn((Compass::Dial, tile(rect(251., 11., 92., 92.), INK, 46.)))
        .with_children(|dial| {
            for (letter, dir) in [
                ("N", Vec2::NEG_Y),
                ("E", Vec2::X),
                ("S", Vec2::Y),
                ("W", Vec2::NEG_X),
            ] {
                let p = Vec2::splat(36.) + dir * 33.;
                let color = if letter == "N" { RED } else { WHITE };
                dial.spawn((Compass::Letter, middle(rect(p.x, p.y, 20., 20.))))
                    .with_child(k.text(letter, 14., color));
            }
            for step in (1..16).filter(|n| n % 4 != 0) {
                let turn = Rot2::radians(step as f32 * std::f32::consts::FRAC_PI_8);
                let mark = Vec2::splat(46.) + turn * vec2(0., -41.);
                let h = if step % 2 == 0 { 8. } else { 4. };
                dial.spawn((
                    rect(mark.x - 1., mark.y - h * 0.5, 2., h),
                    BackgroundColor(ICE),
                    UiTransform::from_rotation(turn),
                ));
            }
            dial.spawn((
                rect(23., 23., 46., 46.),
                UiTransform::from_scale(vec2(0.46, 1.)),
            ))
            .with_children(|needle| {
                for (y, color) in [(3.5, RED), (26.5, ICE)] {
                    needle.spawn((
                        rect(15., y, 16., 16.),
                        BackgroundColor(color),
                        UiTransform::from_rotation(Rot2::radians(std::f32::consts::FRAC_PI_4)),
                    ));
                }
            });
            dial.spawn(block(41., 41., 10., 10., WHITE));
            dial.spawn(block(43., 43., 6., 6., INK));
        });
    panel.spawn(block(295., 7., 4., 8., AMBER));
}

fn tracker(ui: &mut ChildSpawnerCommands, k: &Kit) {
    ui.spawn((
        Tracker,
        k.control(
            rect(437., 26., 406., 78.),
            Menu::Journal(journal::TASKS),
            false,
            PANEL,
            HOVER,
        ),
    ))
    .with_children(|card| {
        card.spawn((
            Meter::Objective,
            activity::ring(rect(13., 12., 54., 54.), 4., 1., TILE),
        ));
        card.spawn((block(37., 36., 6., 6., AMBER), Pickable::IGNORE));
        card.spawn((Compass::Aid, rect(20., 19., 40., 40.), Pickable::IGNORE))
            .with_children(|aid| {
                for node in [rect(6., 16., 28., 8.), rect(16., 6., 8., 28.)] {
                    aid.spawn((node, BackgroundColor(RED), Pickable::IGNORE));
                }
            });
        card.spawn((
            Compass::Waypoint,
            rect(20., 19., 40., 40.),
            Pickable::IGNORE,
        ))
        .with_children(|arrow| {
            arrow.spawn((block(18., 7., 4., 26., AMBER), Pickable::IGNORE));
            for side in [-1., 1.] {
                arrow.spawn((
                    block(13. + side * 4., 9., 14., 4., AMBER),
                    UiTransform::from_rotation(Rot2::radians(side * std::f32::consts::FRAC_PI_4)),
                    Pickable::IGNORE,
                ));
            }
        });
        card.spawn((Field::Destination, k.label(80., 9., "", 20., WHITE)));
        card.spawn((Field::Shortcut, k.label(324., 13., "", 16., AMBER)));
        card.spawn((Field::Advice, k.label(80., 43., "", 17., ICE)));
    });
}

fn objective(ui: &mut ChildSpawnerCommands, k: &Kit) {
    ui.spawn(k.plate(rect(944., 26., 310., 112.)))
        .with_children(|panel| {
            panel.spawn((Field::Clock, k.label(16., 10., "", 19., WHITE)));
            panel.spawn((
                Field::Map,
                Node {
                    position_type: PositionType::Absolute,
                    right: px(16),
                    top: px(14),
                    ..default()
                },
                k.text("", 15., ICE),
            ));
            panel.spawn((Field::Weather, k.label(16., 41., "", 16., ICE)));
            for (index, route) in mission::ROUTES.into_iter().enumerate() {
                let track =
                    winter_sim::field::Command::Quest(winter_sim::quest::Command::Track(route));
                panel
                    .spawn(k.control(
                        middle(rect(11. + index as f32 * 96., 68., 96., 39.)),
                        Menu::Issue(track),
                        false,
                        Color::NONE,
                        TILE,
                    ))
                    .with_children(|tab| {
                        tab.spawn((Field::RouteName(route), k.text(route.name(), 17., ICE)));
                        tab.spawn((
                            Instrument::Selected(route),
                            rect(31., 35., 33., 2.),
                            BackgroundColor(AMBER),
                            Pickable::IGNORE,
                        ));
                    });
            }
        });
    ui.spawn((
        Node {
            position_type: PositionType::Absolute,
            right: px(26),
            top: px(142),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        Pickable::IGNORE,
    ))
    .with_children(|list| {
        for field in [Field::Goal, Field::Night]
            .into_iter()
            .chain(mission::ROUTES.map(Field::Hazard))
        {
            list.spawn((
                field,
                Node {
                    display: Display::None,
                    padding: UiRect::axes(px(14), px(5)),
                    ..default()
                },
                BackgroundColor(PANEL),
                k.text("", 16., WHITE),
            ));
        }
    });
}

pub(super) fn instruments(
    desk: Res<Desk>,
    game: Res<Game>,
    mut scratch: Local<String>,
    prefs: Res<Settings>,
    mut bindings: Local<[String; 4]>,
    mut labels: Query<(&Field, &mut Text, &mut TextColor, &mut Node, &mut TextFont)>,
    mut tracker: Query<
        (&mut Visibility, &mut Control),
        (With<Tracker>, Without<Field>, Without<Compass>),
    >,
    mut parts: Query<(&Instrument, &mut Node, &mut BackgroundColor), Without<Field>>,
    mut meters: Query<(&Meter, &mut BorderGradient)>,
    view: Res<crate::view::View>,
    mut compass: Query<(&Compass, &mut UiTransform, &mut Visibility), Without<Field>>,
) {
    if prefs.is_changed() || bindings[0].is_empty() {
        *bindings = [Key::Map, Key::Interact, Key::CycleItem, Key::UseItem]
            .map(|key| prefs.binding_label(key));
    }
    if game.phase != Phase::Playing || desk.overlay_open() {
        return;
    }
    let map_key = &bindings[0];
    let g = &*game;
    let me = desk.me;
    let p = &g.players[me];
    let viewer = winter_sim::evac::watch(g, me);
    let outside = !g.indoors(viewer);
    let route = g.quest.tracking(me);
    let active = g.active(me);
    let down = p.rescue > 0.;
    let calling = g.evac.calling(me);
    let following = active && outside && winter_sim::fronts::tracked(g, me).is_some();
    let rally = !following && winter_sim::evac::can_rally(g, me, route);
    let rescue = down
        .then(|| {
            g.players
                .iter()
                .enumerate()
                .filter(|(_, helper)| helper.action == Some(Action::Rescue(me)))
                .max_by(|(_, a), (_, b)| a.progress.total_cmp(&b.progress))
        })
        .flatten();
    for (&meter, gradient) in &mut meters {
        let (fraction, tint) = match meter {
            Meter::Life => (p.hp * 0.01, RED),
            Meter::Ally(i) => {
                let ally = &g.players[i];
                if g.aboard(i) {
                    (1., MINT)
                } else if g.evac.calling(i) || (ally.rescue > 0. && g.visible_to(viewer, i)) {
                    (ally.rescue / Person::RESCUE_WINDOW, RED)
                } else if g.visible_to(viewer, i) {
                    (ally.hp * 0.01, swatch(desk.suits[i]))
                } else {
                    (0., TILE)
                }
            }
            Meter::Objective if down => rescue
                .map_or((p.rescue / Person::RESCUE_WINDOW, RED), |(_, helper)| {
                    (helper.progress, MINT)
                }),
            Meter::Objective if following => (winter_sim::fronts::time_left(g).unwrap(), BLUE),
            Meter::Objective if outside => {
                if let Some(left) = g.evac.time_left(route) {
                    (left, if left < 0.2 { RED } else { MINT })
                } else if route == Route::Car && g.built(Site::Radio) && !g.ready() {
                    (g.signal / GOAL, if g.online() < 2 { RED } else { AMBER })
                } else if let Some(done) = g.quest.route_meter(route) {
                    (done, AMBER)
                } else {
                    (1., TILE)
                }
            }
            Meter::Objective => (1., TILE),
        };
        activity::fill(gradient, fraction, tint);
    }
    if let Ok((mut visibility, mut shortcut)) = tracker.single_mut() {
        let sheltered = !outside
            && p.hp > 25.
            && p.food > 25.
            && p.heat > 25.
            && !matches!(p.stance, Stance::Sleeping | Stance::Warming)
            && !(0..2).any(|n| winter_sim::quest::can_read(g, me, n))
            && !(route == g.quest.motor_route()
                && g.quest.motor == winter_sim::quest::Motor::Buried
                && island::hut_index(p.pos).is_some());
        visibility.set_if_neq(if (active && !sheltered) || down {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let open = if down && !calling {
            Menu::Issue(winter_sim::field::Command::Evac(
                winter_sim::evac::Command::Distress,
            ))
        } else {
            Menu::Journal(if down {
                journal::TEAM
            } else if following {
                journal::EVENTS
            } else if rally {
                journal::EVAC
            } else {
                journal::TASKS
            })
        };
        if shortcut.command != open {
            shortcut.command = open;
        }
    }
    let goal = if active && outside {
        mission::marker(g, me).map(|(point, title)| (point - p.pos, title))
    } else {
        None
    };
    let heading = Rot2::radians(view.bearing());
    for (part, mut pose, mut visibility) in &mut compass {
        pose.set_if_neq(UiTransform::from_rotation(match part {
            Compass::Dial => heading.inverse(),
            Compass::Letter => heading,
            Compass::Aid => {
                visibility.set_if_neq(if down {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
                continue;
            }
            Compass::Waypoint => {
                let Some((delta, _)) = goal.filter(|(d, _)| d.length_squared() >= 1.) else {
                    visibility.set_if_neq(Visibility::Hidden);
                    continue;
                };
                visibility.set_if_neq(Visibility::Inherited);
                Rot2::radians(delta.x.atan2(-delta.y) - view.bearing())
            }
        }));
    }
    let vitals = [p.hp, p.stamina, p.heat, p.food].map(|v| v.ceil() as u32);
    let s = &mut *scratch;
    for (&field, mut text, mut color, mut node, mut font) in &mut labels {
        s.clear();
        let tint = match field {
            Field::Vital(i) => {
                write!(s, "{}", vitals[i]).unwrap();
                if vitals[i] <= 25 { RED } else { WHITE }
            }
            Field::Clock => {
                mission::clock(s, g);
                WHITE
            }
            Field::Map => {
                write!(s, "{map_key} 地图").unwrap();
                ICE
            }
            Field::Hazard(r) => {
                if outside && (mission::fault(g, r).is_some() || winter_sim::fronts::leaking(g, r))
                {
                    write!(s, "{}  ", r.name()).unwrap();
                    mission::summary(s, g, r, true)
                } else {
                    RED
                }
            }
            Field::RouteName(r) => {
                s.push_str(r.name());
                if active && route == r { AMBER } else { ICE }
            }
            Field::Destination if down => {
                s.push_str(if rescue.is_some() {
                    "救治中"
                } else if calling {
                    "已发出求救"
                } else {
                    "倒地"
                });
                RED
            }
            Field::Destination => {
                if desk.practice && !following {
                    s.push_str("训练   ");
                }
                if let Some((delta, label)) = goal {
                    write!(s, "{}", mission::destination(delta, label)).unwrap();
                } else {
                    s.push_str(route.name());
                }
                WHITE
            }
            Field::Advice if active => mission::advice(s, g, me, &bindings),
            Field::Advice if down => {
                if let Some((j, _)) = rescue {
                    write!(s, "{} 号在救你", j + 1).unwrap();
                    MINT
                } else if calling {
                    s.push_str("等待队友带食物来");
                    MINT
                } else {
                    s.push_str("求救会向所有人公开位置");
                    AMBER
                }
            }
            Field::Advice => ICE,
            Field::Shortcut => {
                if down && !calling {
                    write!(s, "{} 求救", bindings[1]).unwrap();
                } else if rally && active {
                    s.push_str("召集队友");
                }
                AMBER
            }
            Field::Weather if outside => mission::forecast(s, g),
            Field::Weather => {
                s.push_str("室内");
                ICE
            }
            Field::Night => {
                if active
                    && outside
                    && winter_sim::fronts::light(g) < 0.5
                    && !winter_sim::scout::torch_lit(g, me)
                    && !winter_sim::scout::illuminated(g, p.pos)
                {
                    if p.has(Supply::Torch) {
                        write!(s, "{} 换火把", bindings[2]).unwrap();
                    } else {
                        s.push_str("靠近火源");
                    }
                }
                AMBER
            }
            Field::Goal => {
                if active && g.is_spy(me) {
                    s.push_str(if g.cooldown > 0. {
                        "破坏冷却"
                    } else {
                        "阻止撤离"
                    });
                } else if g.evac.passenger(me).is_some() {
                    s.push_str("已登乘");
                } else if viewer == me && g.evac.records[me].escaped {
                    s.push_str("已脱险");
                } else if viewer == me && !down && p.hp <= 0. {
                    s.push_str("已遇难");
                }
                AMBER
            }
            Field::Ally(i) => {
                if g.aboard(i) {
                    s.push_str(if g.evac.records[i].escaped {
                        "已脱险"
                    } else {
                        "已登乘"
                    });
                    MINT
                } else if g.evac.calling(i) {
                    s.push_str("求救");
                    RED
                } else if g.visible_to(viewer, i) && g.players[i].hp <= 0. {
                    s.push_str(if g.players[i].rescue > 0. {
                        "待救"
                    } else {
                        "遇难"
                    });
                    RED
                } else {
                    s.push_str(if g.humans[i] { "联机" } else { "电脑" });
                    ICE
                }
            }
        };
        let display = if s.is_empty() {
            Display::None
        } else {
            Display::Flex
        };
        if node.display != display {
            node.display = display;
        }
        if text.0 != *s {
            let bounds = match field {
                Field::Destination => Some((if rally || down { 235. } else { 312. }, 20.)),
                Field::Shortcut => Some((72., 16.)),
                Field::Advice => Some((312., 17.)),
                Field::Weather => Some((278., 16.)),
                Field::Map => Some((146., 15.)),
                _ => None,
            };
            if let Some((width, max)) = bounds {
                let size = TextFont::from_font_size(text_size(s, width, max)).font_size;
                if font.font_size != size {
                    font.font_size = size;
                }
            }
            text.0.clone_from(s);
        }
        if color.0 != tint {
            color.0 = tint;
        }
    }
    for (&part, mut node, mut bg) in &mut parts {
        let width = match part {
            Instrument::Vital(i) => {
                bg.set_if_neq(BackgroundColor(if vitals[i] <= 25 {
                    RED
                } else {
                    if i == 2 && p.warmth > 0. {
                        AMBER
                    } else {
                        VITALS[i].1
                    }
                }));
                percent(vitals[i] as f32)
            }
            Instrument::Selected(r) => px(if active && route == r { 33. } else { 0. }),
        };
        if node.width != width {
            node.width = width;
        }
    }
}
