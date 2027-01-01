use super::*;
use std::{f32::consts::TAU, fmt::Write};
use winter_controls::Key;
use winter_sim::{fishing::Fishing, game::Interaction as Prompt, quest};

#[derive(Component)]
pub(super) struct Hint;
#[derive(Component)]
pub(super) struct Keycap;
#[derive(Component)]
pub(super) struct Caption;
#[derive(Component)]
pub(super) struct WorkRing;

// Make the two coincident stops a hard edge. Only the angle moves while the
// action is held; no per-frame textures, mesh rebuilds or progress strings.
pub(super) fn ring(mut node: Node, thickness: f32, fraction: f32, tint: Color) -> impl Bundle {
    let angle = TAU * fraction.clamp(0., 1.);
    node.border_radius = BorderRadius::MAX;
    node.border = UiRect::all(px(thickness));
    (
        node,
        BackgroundColor(INK),
        BorderGradient::from(ConicGradient::new(
            UiPosition::CENTER,
            vec![
                AngularColorStop::new(tint, 0.),
                AngularColorStop::new(tint, angle),
                AngularColorStop::new(HOVER, angle),
                AngularColorStop::new(HOVER, TAU),
            ],
        )),
        Pickable::IGNORE,
    )
}

pub(super) fn fill(mut border: Mut<BorderGradient>, fraction: f32, tint: Color) {
    let angle = Some(TAU * fraction.clamp(0., 1.));
    let Gradient::Conic(gradient) = &border.0[0] else {
        unreachable!()
    };
    if gradient.stops[1].angle == angle && gradient.stops[0].color == tint {
        return;
    }
    let Gradient::Conic(gradient) = &mut border.0[0] else {
        unreachable!()
    };
    gradient.stops[0].color = tint;
    gradient.stops[1].color = tint;
    gradient.stops[1].angle = angle;
    gradient.stops[2].angle = angle;
}

pub(super) fn spawn(ui: &mut ChildSpawnerCommands, k: &Kit) {
    ui.spawn((middle(rect(0., 510., 1280., 98.)), Pickable::IGNORE))
        .with_children(|row| {
            row.spawn((
                Hint,
                gear::Hit::Primary(None),
                Visibility::Hidden,
                Node {
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: px(3),
                    ..default()
                },
            ))
            .with_children(|prompt| {
                prompt
                    .spawn((WorkRing, ring(middle(size(58., 58.)), 5., 0., AMBER)))
                    .with_child((Keycap, k.text("", 21., WHITE)));
                prompt.spawn((
                    Caption,
                    Node {
                        padding: UiRect::axes(px(13), px(4)),
                        ..default()
                    },
                    BackgroundColor(PANEL),
                    k.text("", 18., WHITE),
                ));
            });
        });
}

fn work(s: &mut String, task: Action) {
    match task {
        Action::BreakIce(_) => s.push_str("破冰"),
        Action::Rescue(i) => write!(s, "救 {} 号   食物×1", i + 1).unwrap(),
        Action::Loot(_) => s.push_str("搜箱"),
        Action::Install(tower) => write!(s, "{} 塔装电池", LETTERS[tower]).unwrap(),
        Action::Deliver(_, item) => write!(s, "交付{}", item.name()).unwrap(),
        Action::Transmit => s.push_str("发报"),
        Action::Depart(route) => write!(s, "登上{}", route.name()).unwrap(),
        Action::Explore(t) => s.push_str(t.label()),
        Action::Quest(t) => s.push_str(t.label()),
        Action::Arsenal(t) => s.push_str(t.label()),
        Action::Fronts(t) => s.push_str(t.label()),
        Action::Workshop(t) => s.push_str(t.label()),
        Action::Patch(site) => write!(s, "抢修{}", site.name()).unwrap(),
        Action::Cut(t) => write!(s, "切断 {} 塔", LETTERS[t]).unwrap(),
        Action::Tamper(site) => write!(s, "破坏{}", site.name()).unwrap(),
    }
}

// Manual swings and held harvesting both reduce the same resource. Only
// interpolate the current stroke; completed strikes survive a change of tool.
fn harvest_fraction(g: &Game, p: &Person, target: Target, stroke: f32) -> f32 {
    let capacity = match target {
        Target::Tree(_) => winter_sim::combat::TREE_HP,
        Target::Rock(_) => winter_sim::combat::ROCK_HP,
        _ => unreachable!(),
    };
    let left = g.health(target);
    let damage = g.damage(p.equipped()).min(left);
    (f32::from(capacity - left) + stroke * f32::from(damage)) / f32::from(capacity)
}

fn work_fraction(g: &Game, p: &Person, task: Action) -> f32 {
    let stroke = if p.action == Some(task) {
        p.progress
    } else {
        0.
    };
    if let Action::Workshop(job) = task {
        use winter_sim::workshop::Task;
        return match job {
            Task::Chop(n) => harvest_fraction(g, p, Target::Tree(n), stroke),
            Task::Mine(n) => harvest_fraction(g, p, Target::Rock(n), stroke),
            Task::Gather(_) => stroke,
        };
    }
    // A second operator can complete a wing pair before a solo clamp locks.
    if let Action::Quest(quest::Task::Panel(east)) = task
        && (g.quest.clamps[(!east) as usize] > 0
            || g.players
                .iter()
                .any(|other| other.action == Some(Action::Quest(quest::Task::Panel(!east)))))
    {
        return stroke / quest::PANEL_SYNC;
    }
    stroke
}

pub(super) fn update(
    desk: Res<Desk>,
    game: Res<Game>,
    prefs: Res<Settings>,
    mut hint: Query<(&mut gear::Hit, &mut Visibility), With<Hint>>,
    mut keycap: Query<(&mut Text, &mut TextFont), With<Keycap>>,
    mut dial: Query<(&mut Node, &mut BorderGradient), With<WorkRing>>,
    mut labels: Query<(&mut Text, &mut TextColor), (With<Caption>, Without<Keycap>)>,
    mut scratch: Local<String>,
    mut bindings: Local<[String; 4]>,
) {
    let Ok((mut hint, mut visible)) = hint.single_mut() else {
        return;
    };
    let i = desk.me;
    if desk.overlay_open() || !game.active(i) {
        visible.set_if_neq(Visibility::Hidden);
        return;
    }
    if prefs.is_changed() || bindings[0].is_empty() {
        *bindings = [Key::Interact, Key::Attack, Key::Sabotage, Key::Throw]
            .map(|key| prefs.binding_label(key));
    }
    let [interact, attack, sabotage, throw] = &*bindings;
    let p = &game.players[i];
    let kit = &game.arsenal.kits[i];
    let text = &mut *scratch;
    text.clear();
    let mut tint = WHITE;
    let mut button = Some(Menu::Interact);
    let mut binding = Some(interact);
    let mut fraction = 1.;
    let mut arc = AMBER;
    // Use the authoritative ongoing action first: attack flashes between two
    // strokes must not steal the held target or hide its next revolution.
    let mut task = p.action.or_else(|| game.sabotage(i));
    let charge = kit.draw_percent();
    if charge > 0 {
        fraction = f32::from(charge) / 100.;
        let (key, verb) = match kit.drawing {
            Some(Supply::Bow) => (attack, "射箭"),
            Some(_) => (throw, "投掷"),
            None => (attack, "重击"),
        };
        binding = Some(key);
        text.push_str(verb);
        button = None;
        task = None;
    } else if task.is_none() {
        if let Some(hit @ (Target::Player(_) | Target::Animal(_))) = p.hit {
            if let Target::Animal(j) = hit
                && game.animals[j].hp == 0
            {
                write!(text, "猎获{}", game.animals[j].kind.name()).unwrap();
            } else {
                write!(text, "−{}", kit.last_damage).unwrap();
            }
            tint = AMBER;
            binding = None;
            button = None;
        } else if let Some(prompt) = game.interaction(i) {
            match prompt {
                Prompt::Fish(Fishing::Cast(_)) => text.push_str("下钩"),
                Prompt::Fish(Fishing::Reel) => {
                    tint = AMBER;
                    text.push_str("提竿！");
                }
                Prompt::Fish(status) => {
                    binding = None;
                    button = None;
                    tint = ICE;
                    text.push_str(match status {
                        Fishing::NeedTool => "需要雪铲或矿镐",
                        Fishing::Storm => "风雪封冰",
                        Fishing::Busy => "有人垂钓",
                        Fishing::Resting(_) => "鱼群游走了",
                        Fishing::Full => "背包已满",
                        Fishing::Wait => "等鱼咬钩",
                        Fishing::Cast(_) | Fishing::Reel => unreachable!(),
                    });
                }
                Prompt::NeedFood => {
                    binding = None;
                    button = None;
                    text.push_str("救人需要食物");
                }
                Prompt::Warm(_) => text.push_str("烤火"),
                Prompt::Sleep => text.push_str("睡觉"),
                Prompt::Stop => text.push_str(if p.stance == Stance::Sleeping {
                    "起床"
                } else {
                    "离开火堆"
                }),
                Prompt::Occupied => {
                    binding = None;
                    button = None;
                    text.push_str("床铺有人");
                }
                Prompt::Storage(id, _) => text.push_str(if desk.inspecting == Some(id) {
                    "合上储物箱"
                } else {
                    "打开储物箱"
                }),
                Prompt::Pickup(index) => {
                    let item = game.ground[index];
                    write!(text, "捡起{}", item.kind.name()).unwrap();
                    if item.count > 1 {
                        write!(text, " ×{}", item.count).unwrap();
                    }
                }
                Prompt::Notice(message) => {
                    binding = None;
                    button = None;
                    tint = ICE;
                    text.push_str(message);
                }
                Prompt::Missing(site) => {
                    binding = None;
                    button = None;
                    tint = AMBER;
                    text.push_str("还缺");
                    mission::materials(text, game.remaining(site));
                }
                Prompt::Work(action) => task = Some(action),
            }
        } else if let Some(target) = game.attack_target(i) {
            button = Some(Menu::Attack);
            binding = Some(attack);
            match target {
                Target::Animal(j) => write!(text, "攻击{}", game.animals[j].kind.name()).unwrap(),
                Target::Player(_) => text.push_str("攻击队员"),
                Target::Rock(_) | Target::Tree(_) => {
                    fraction = harvest_fraction(&game, p, target, 0.);
                    text.push_str(if matches!(target, Target::Rock(_)) {
                        "敲石"
                    } else {
                        "砍树"
                    });
                }
            }
        } else {
            visible.set_if_neq(Visibility::Hidden);
            return;
        }
    }
    let hit = if let Some(task) = task {
        if matches!(task, Action::Cut(_) | Action::Tamper(_)) {
            binding = Some(sabotage);
            tint = AMBER;
            arc = RED;
        }
        if p.action != Some(task) {
            text.push_str("按住  ");
        }
        work(text, task);
        fraction = work_fraction(&game, p, task);
        gear::Hit::Hold(task)
    } else {
        gear::Hit::Primary(button)
    };
    hint.set_if_neq(hit);
    let (mut node, gradient) = dial.single_mut().unwrap();
    let display = if let Some(binding) = binding {
        let (mut key, mut font) = keycap.single_mut().unwrap();
        if key.0 != *binding {
            font.font_size = TextFont::from_font_size(text_size(binding, 44., 21.)).font_size;
            key.0.clone_from(binding);
        }
        fill(
            gradient,
            fraction,
            if fraction >= 1. && button.is_none() {
                MINT
            } else {
                arc
            },
        );
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    let (mut label, mut color) = labels.single_mut().unwrap();
    if label.0 != *text {
        label.0.clone_from(text);
    }
    color.set_if_neq(TextColor(tint));
    visible.set_if_neq(Visibility::Inherited);
}
