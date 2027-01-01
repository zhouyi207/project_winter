mod activity;
mod arsenal;
mod chart;
mod crafting;
mod evac;
mod expedition;
mod explore;
mod fronts;
mod gear;
mod guide;
pub(crate) mod journal;
mod loot;
mod mission;
mod outfitter;
mod plans;
mod port;
mod quest;
mod radio;
mod scout;
mod screens;
mod settings;
mod social;
mod workshop;

use crate::{
    audio::UiSound,
    career::Career,
    menu::{Desk, Dialog, Menu, Mode, Panel, options::Draft, plans::Plans},
    radio::Radio,
};
use bevy::{
    camera::CameraUpdateSystems,
    ecs::relationship::Relationship,
    picking::hover::Hovered,
    prelude::*,
    ui::{Pressed, UiStack, UiSystems},
    ui_widgets::Button,
    window::{Monitor, OnMonitor, PrimaryWindow},
};
use winter_controls::{ActionState, Key, Settings};
use winter_sim::{game::*, island};

const INK: Color = Color::srgb_u8(18, 30, 36);
const PANEL: Color = Color::srgba(0.082, 0.137, 0.165, 0.95);
const TILE: Color = Color::srgb_u8(58, 77, 82);
const HOVER: Color = Color::srgb_u8(76, 101, 104);
const RULE: Color = Color::srgba(0.97, 0.96, 0.89, 0.24);
const WHITE: Color = Color::srgb_u8(250, 245, 227);
const ICE: Color = Color::srgb_u8(191, 207, 203);
const AMBER: Color = Color::srgb_u8(255, 183, 92);
const MINT: Color = Color::srgb_u8(153, 207, 167);
const RED: Color = Color::srgb_u8(251, 110, 90);
const BLUE: Color = Color::srgb_u8(137, 195, 229);

fn swatch(suit: usize) -> Color {
    let [r, g, b] = COLORS[suit];
    Color::srgb_u8(r, g, b)
}

#[derive(Resource)]
struct Kit {
    font: Handle<Font>,
    display: Handle<Font>,
    title: Handle<Image>,
    marks: Handle<Image>,
    key: Handle<Image>,
    swipe: Handle<Image>,
    slate: Handle<Image>,
    art: Handle<Image>,
    symbols: Handle<Image>,
    scrim: Handle<Image>,
    chart: Handle<Image>,
    slice: crafting::Slice,
}

// Each symbol occupies a 96px square; supply art keeps its own colours.
#[derive(Clone, Copy)]
enum Glyph {
    Summit,
    Person,
    Heart = 5,
    Energy,
    Heat,
    Food,
    Cell,
    Meal,
    Clock,
    Signal,
    Shelter,
    Axe,
    Stick,
    Shovel,
    Wood,
    Stone,
    Pickaxe,
    Knife,
    Torch,
    Campfire,
    Fish,
    Grilled,
    Meat,
    Steak,
    Bow,
    ArrowAmmo,
    Crossbow,
    Pistol,
    Rifle,
    Shotgun,
    Ammo,
    Spear,
    Trap,
    Alarm,
    Mine,
    Smoke,
    Flare,
    Bait,
    Bandage,
    Splint,
    Antidote,
    Herb,
    Berry,
    Ore,
    Scrap,
    Metal,
    Wire,
    Fuel,
    Cloth,
    Leather,
    Radio,
    Timber,
    Jerky,
    Pack,
    Keycard,
}

impl Glyph {
    fn supply(item: Supply) -> Self {
        match item {
            Supply::Cell => Self::Cell,
            Supply::Meal => Self::Meal,
            Supply::Axe => Self::Axe,
            Supply::Stick => Self::Stick,
            Supply::Shovel => Self::Shovel,
            Supply::Wood => Self::Wood,
            Supply::Stone => Self::Stone,
            Supply::Pickaxe => Self::Pickaxe,
            Supply::Knife => Self::Knife,
            Supply::Torch => Self::Torch,
            Supply::Campfire => Self::Campfire,
            Supply::Fish => Self::Fish,
            Supply::Grilled => Self::Grilled,
            Supply::Meat => Self::Meat,
            Supply::Steak => Self::Steak,
            Supply::Bow => Self::Bow,
            Supply::Arrow => Self::ArrowAmmo,
            Supply::Crossbow => Self::Crossbow,
            Supply::Pistol => Self::Pistol,
            Supply::Rifle => Self::Rifle,
            Supply::Shotgun => Self::Shotgun,
            Supply::Ammo => Self::Ammo,
            Supply::Spear => Self::Spear,
            Supply::Trap => Self::Trap,
            Supply::Alarm => Self::Alarm,
            Supply::Mine => Self::Mine,
            Supply::Smoke => Self::Smoke,
            Supply::Flare => Self::Flare,
            Supply::Bait => Self::Bait,
            Supply::Bandage => Self::Bandage,
            Supply::Splint => Self::Splint,
            Supply::Antidote => Self::Antidote,
            Supply::Herb => Self::Herb,
            Supply::Berry => Self::Berry,
            Supply::Ore => Self::Ore,
            Supply::Scrap => Self::Scrap,
            Supply::Metal => Self::Metal,
            Supply::Wire => Self::Wire,
            Supply::Fuel => Self::Fuel,
            Supply::Cloth => Self::Cloth,
            Supply::Leather => Self::Leather,
            Supply::Radio => Self::Radio,
            Supply::Timber => Self::Timber,
            Supply::Jerky => Self::Jerky,
            Supply::Pack => Self::Pack,
            Supply::Keycard => Self::Keycard,
        }
    }

    fn rect(self) -> Rect {
        let x = self as usize as f32 * 96.;
        Rect::new(x, 0., x + 96., 96.)
    }
}

#[derive(Component)]
pub(crate) struct Control {
    command: Menu,
    idle: Color,
    hot: Color,
}

// A quick press and release can both arrive before the next Update.
fn clicks(
    press: On<Add<Pressed>>,
    mut desk: ResMut<Desk>,
    mut sounds: MessageWriter<UiSound>,
    buttons: Query<&Control>,
    rows: Query<&journal::Row>,
) {
    if desk.map_open || desk.crafting {
        return;
    }
    if let Ok(button) = buttons.get(press.entity) {
        desk.click = Some(button.command);
        sounds.write(UiSound::Button(button.command));
    } else if let Ok(row) = rows.get(press.entity)
        && let Some(intent) = row.intent
    {
        desk.click = Some(Menu::Issue(intent));
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins((gear::plugin, crafting::plugin, port::warm_up))
        .add_observer(clicks)
        .add_systems(
            Update,
            (navigate, journal::input).before(crate::session::update),
        )
        .add_systems(PostUpdate, port::backdrop.before(CameraUpdateSystems))
        .add_systems(
            PostUpdate,
            loot::update.after(screen).before(UiSystems::Prepare),
        );
    app.add_systems(Startup, load).add_systems(
        PostUpdate,
        (
            screen,
            expedition::instruments,
            activity::update,
            chart::markers,
            journal::highlight,
            hover,
            journal::paint,
            journal::messages,
        )
            .chain()
            .after(CameraUpdateSystems)
            .before(UiSystems::Prepare),
    );
}

fn load(mut commands: Commands, server: Res<AssetServer>, mut images: ResMut<Assets<Image>>) {
    port::landscape(&mut commands, &server);
    commands.insert_resource(Kit {
        font: server.load("ui/Fieldkit.ttf"),
        display: server.load("ui/Ridgeline.ttf"),
        title: server.load("ui/wordmark.png"),
        marks: server.load("ui/wayfinding.png"),
        slate: server.load("ui/slate.png"),
        art: server.load("ui/passages.png"),
        key: server.load("ui/key.png"),
        swipe: server.load("ui/swipe.png"),
        symbols: server.load("ui/symbols.png"),
        scrim: server.load("ui/scrim.png"),
        chart: images.add(chart::coastline()),
        slice: crafting::slice(&mut images),
    });
}

fn hover(
    mut buttons: Query<
        (&Control, &Hovered, &mut ImageNode),
        Or<(Changed<Hovered>, Changed<Control>)>,
    >,
) {
    for (button, hover, mut image) in &mut buttons {
        let tint = if hover.get() { button.hot } else { button.idle };
        if image.color != tint {
            image.color = tint;
        }
    }
}

#[derive(Component)]
pub(crate) struct Initial;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Panel(Panel),
    Lesson,
    Settings,
    Confirm,
    Briefing,
    Pause,
    Result,
    Lost,
}

#[derive(Default)]
pub(crate) struct Focus {
    current: Option<Entity>,
    pointer: Option<Vec2>,
    keyboard: bool,
    // Retain the selection across a child page, a dialog or an ECS rebuild.
    trail: Vec<(Scope, Option<Vec2>)>,
}

pub(crate) fn navigate(
    mut desk: ResMut<Desk>,
    game: Res<Game>,
    draft: Option<Res<Draft>>,
    career: Res<Career>,
    radio: Res<Radio>,
    keys: Single<&ActionState<Key>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    window: Single<&Window, With<PrimaryWindow>>,
    stack: Res<UiStack>,
    controls: Query<(
        Entity,
        &Control,
        &UiGlobalTransform,
        &InheritedVisibility,
        &Hovered,
        Has<Initial>,
    )>,
    mut outlines: Query<&mut Outline>,
    mut focus: Local<Focus>,
    mut sounds: MessageWriter<UiSound>,
) {
    if desk.editing {
        desk.editing = false;
    }
    let scope = if desk.dialog.is_some() {
        Scope::Confirm
    } else if let Some(draft) = draft {
        if draft.is_capturing() {
            return;
        }
        Scope::Settings
    } else if desk.mode == Mode::Lost {
        Scope::Lost
    } else {
        match game.phase {
            Phase::Lobby if career.typing() || radio.typing() => return,
            Phase::Lobby if matches!(desk.panel, Panel::Lesson(_)) => Scope::Lesson,
            Phase::Lobby => Scope::Panel(desk.panel),
            Phase::Briefing => Scope::Briefing,
            Phase::Playing if desk.paused => Scope::Pause,
            Phase::Playing => {
                focus.current = None;
                focus.trail.clear();
                return;
            }
            Phase::Over(_) => Scope::Result,
        }
    };
    let moved = window.cursor_position() != focus.pointer;
    focus.pointer = window.cursor_position();
    let press = |k| keys.just_pressed(&k);
    let step = vec2(
        (press(Key::Next) as i8 - press(Key::Previous) as i8) as f32,
        (press(Key::MenuDown) as i8 - press(Key::MenuUp) as i8) as f32,
    );
    if scope == Scope::Lesson
        && step.x != 0.
        && desk.click.is_none()
        && let Panel::Lesson(index) = desk.panel
    {
        desk.click = guide::turn(index, step.x as isize);
        focus.keyboard = true;
        return;
    }
    let tab = keyboard.just_pressed(KeyCode::Tab);
    let accept = press(Key::Confirm);
    let old = focus.current;
    let changed = focus.trail.last().is_none_or(|&(last, _)| last != scope);
    if changed {
        if let Some(parent) = focus.trail.iter().position(|&(page, _)| page == scope) {
            // Returning from the expedition rules should offer departure,
            // not send Return straight back into the same editor.
            if scope == Scope::Panel(Panel::Home)
                && matches!(focus.trail.last(), Some((Scope::Panel(Panel::Rules(_)), _)))
            {
                focus.trail[parent].1 = None;
            }
            focus.trail.truncate(parent + 1);
        } else {
            if focus.trail.len() == 12 {
                focus.trail.remove(0);
            }
            focus.trail.push((scope, None));
        }
    } else if !moved
        && !tab
        && !accept
        && step == Vec2::ZERO
        && desk.click.is_none()
        && old.is_some_and(|id| controls.contains(id))
    {
        return;
    }
    let choices = || {
        controls
            .iter_many(&stack.uinodes)
            .matched()
            .filter(|c| c.3.get())
    };
    let center = window.size() * 0.5;
    let scale = (window.size() / crate::display::CANVAS.as_vec2())
        .min_element()
        .max(0.001);
    let saved = focus
        .trail
        .last()
        .unwrap()
        .1
        .map(|point| center + scale * point);
    let mut target = choices().min_by_key(|c| {
        saved.map_or(if c.5 { 0 } else { 1 }, |p| {
            p.distance_squared(c.2.translation) as u32
        })
    });
    if let Some(ptr) = choices().find(|c| c.4.get() && (moved || desk.click == Some(c.1.command))) {
        target = Some(ptr);
        focus.keyboard = false;
    }
    if let Some(from) = target {
        if step != Vec2::ZERO {
            let origin = from.2.translation;
            let offset = |p: Vec2| {
                let delta = p - origin;
                (delta.dot(step), delta.perp_dot(step).abs())
            };
            target = choices()
                .filter(|c| offset(c.2.translation).0 > 1.)
                .min_by_key(|c| {
                    let (forward, side) = offset(c.2.translation);
                    (forward + side * 2.4) as u32
                })
                .or_else(|| {
                    choices().min_by_key(|c| {
                        let (forward, side) = offset(c.2.translation);
                        (forward + side * 4.) as i32
                    })
                });
        } else if tab {
            if keyboard.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]) {
                target = choices()
                    .take_while(|c| c.0 != from.0)
                    .last()
                    .or_else(|| choices().last());
            } else {
                target = choices()
                    .skip_while(|c| c.0 != from.0)
                    .nth(1)
                    .or_else(|| choices().next());
            }
        }
        if tab || step != Vec2::ZERO || accept {
            focus.keyboard = true;
        }
    }
    if let Some(id) = old
        && let Ok(mut outline) = outlines.get_mut(id)
    {
        outline.color = Color::NONE;
    }
    focus.current = target.map(|c| c.0);
    if let Some((entity, control, pose, ..)) = target {
        focus.trail.last_mut().unwrap().1 = Some((pose.translation - center) / scale);
        if focus.keyboard
            && let Ok(mut outline) = outlines.get_mut(entity)
        {
            outline.color = WHITE;
        }
        if accept && desk.click.is_none() {
            desk.click = Some(control.command);
            sounds.write(UiSound::Button(control.command));
        } else if !changed
            && desk.click.is_none()
            && old.is_some_and(|id| id != entity && controls.contains(id))
            && (moved || tab || step != Vec2::ZERO)
        {
            sounds.write(UiSound::Focus);
        }
    }
}

fn text_size(text: &str, width: f32, max: f32) -> f32 {
    let units: f32 = text
        .chars()
        .map(|ch| if ch.is_ascii() { 0.6 } else { 1. })
        .sum();
    (width / units.max(1.)).min(max).floor()
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Node {
    Node {
        position_type: PositionType::Absolute,
        left: px(x),
        top: px(y),
        ..size(w, h)
    }
}

fn size(w: f32, h: f32) -> Node {
    Node {
        width: px(w),
        height: px(h),
        ..default()
    }
}

fn middle(node: Node) -> Node {
    Node {
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..node
    }
}

fn tile(node: Node, color: Color, radius: f32) -> impl Bundle {
    (
        Node {
            border_radius: BorderRadius::all(px(radius)),
            ..node
        },
        BackgroundColor(color),
    )
}

fn block(x: f32, y: f32, w: f32, h: f32, color: Color) -> impl Bundle {
    tile(rect(x, y, w, h), color, h.min(w) / 2.)
}

fn layer() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

fn viewport() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: Val::Vw(100.),
        height: Val::Vh(100.),
        ..default()
    }
}

impl Kit {
    fn text(&self, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
        (
            Text::new(s),
            TextFont::from_font_size(size).with_font(self.font.clone()),
            TextLayout::no_wrap(),
            TextColor(color),
            Pickable::IGNORE,
        )
    }

    fn label(&self, x: f32, y: f32, s: impl Into<String>, size: f32, color: Color) -> impl Bundle {
        (
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y),
                ..default()
            },
            self.text(s, size, color),
        )
    }

    fn heading(
        &self,
        x: f32,
        y: f32,
        s: impl Into<String>,
        size: f32,
        color: Color,
    ) -> impl Bundle {
        (
            Node {
                position_type: PositionType::Absolute,
                left: px(x),
                top: px(y),
                ..default()
            },
            Text::new(s),
            TextLayout::no_wrap(),
            TextFont::from_font_size(size).with_font(self.display.clone()),
            TextColor(color),
            Pickable::IGNORE,
        )
    }

    fn plate(&self, node: Node) -> impl Bundle {
        (
            node,
            ImageNode::new(self.slate.clone()).with_mode(NodeImageMode::Stretch),
        )
    }

    fn art(&self, node: Node, index: usize) -> impl Bundle {
        let center = vec2(
            (index % 2) as f32 * 768. + 384.,
            (index / 2) as f32 * 384. + 192.,
        );
        let (Val::Px(w), Val::Px(h)) = (node.width, node.height) else {
            unreachable!("illustrations use fixed canvas dimensions")
        };
        let crop = vec2(w, h) * (766. / w).min(382. / h);
        (
            node,
            ImageNode::new(self.art.clone())
                .with_rect(Rect::from_center_size(center, crop))
                .with_mode(NodeImageMode::Stretch),
            Pickable::IGNORE,
        )
    }

    fn image(&self, icon: Glyph, color: Color) -> ImageNode {
        ImageNode {
            image: self.symbols.clone(),
            rect: Some(icon.rect()),
            color,
            ..default()
        }
    }

    fn icon(&self, x: f32, y: f32, side: f32, icon: Glyph, color: Color) -> impl Bundle {
        (
            rect(x, y, side, side),
            self.image(icon, color),
            Pickable::IGNORE,
        )
    }

    fn control(
        &self,
        node: Node,
        command: Menu,
        wide: bool,
        idle: Color,
        hot: Color,
    ) -> impl Bundle {
        (
            node,
            Control { command, idle, hot },
            Button,
            Hovered::default(),
            Outline::new(px(2), px(2), Color::NONE),
            ImageNode::new(if wide {
                self.swipe.clone()
            } else {
                self.key.clone()
            })
            .with_mode(NodeImageMode::Stretch)
            .with_color(idle),
        )
    }

    fn tab(&self, node: Node, command: Menu, s: &str, selected: bool) -> impl Bundle {
        let size = control_size(&node, s);
        (
            self.control(middle(node), command, false, Color::NONE, TILE),
            children![
                self.text(s, size, if selected { AMBER } else { ICE }),
                (
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(26),
                        bottom: px(1),
                        width: percent(48),
                        height: px(3),
                        ..default()
                    },
                    BackgroundColor(if selected { AMBER } else { Color::NONE }),
                    Pickable::IGNORE,
                ),
            ],
        )
    }

    fn button(&self, node: Node, command: Menu, s: &str, primary: bool) -> impl Bundle {
        let (idle, hot, fg) = button_colors(primary);
        let size = control_size(&node, s);
        (
            self.control(middle(node), command, primary, idle, hot),
            children![self.text(s, size, fg)],
        )
    }
}

fn control_size(node: &Node, text: &str) -> f32 {
    match node.width {
        Val::Px(width) => text_size(text, width * 0.88, 18.),
        _ => 18.,
    }
}

fn button_colors(primary: bool) -> (Color, Color, Color) {
    if primary {
        (AMBER, Color::srgb(1., 0.87, 0.57), INK)
    } else {
        (TILE, HOVER, WHITE)
    }
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Page {
    Lobby(Panel, Option<&'static str>),
    Room([bool; SEATS], [usize; SEATS]),
    Briefing { spy: bool, confirmed: bool },
    Play,
    Result(End),
    Lost,
}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Overlay {
    Map,
    Crafting,
    Journal,
    Pause(Mode),
    Settings,
    Confirm(Dialog),
}

#[derive(Default)]
struct Pages {
    main: Option<((Mode, usize, Page), Entity)>,
    overlay: Option<(Overlay, Entity)>,
}

fn screen(
    mut commands: Commands,
    kit: Res<Kit>,
    desk: Res<Desk>,
    game: Res<Game>,
    prefs: Res<Settings>,
    draft: Option<Res<Draft>>,
    outputs: Query<&OnMonitor, With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    mut pages: Local<Pages>,
    plans: Res<Plans>,
    career: Res<Career>,
    radio: Res<Radio>,
) {
    let page = if desk.mode == Mode::Lost {
        Page::Lost
    } else {
        match game.phase {
            Phase::Lobby if desk.panel == Panel::Room => Page::Room(game.humans, desk.suits),
            Phase::Lobby => Page::Lobby(desk.panel, desk.notice),
            Phase::Briefing => Page::Briefing {
                spy: game.is_spy(desk.me),
                confirmed: desk.confirmed[desk.me],
            },
            Phase::Playing => Page::Play,
            Phase::Over(end) => Page::Result(end),
        }
    };
    let key = (desk.mode, desk.me, page);
    let changed_page = pages.main.map(|(old, _)| old) != Some(key)
        || match page {
            Page::Play => prefs.is_changed(),
            Page::Lobby(panel, _) => {
                prefs.is_changed()
                    || plans.is_changed()
                    || career.is_changed()
                    || matches!(panel, Panel::Radio(_)) && radio.is_changed()
            }
            Page::Room(..) => plans.is_changed() || prefs.is_changed(),
            _ => false,
        };
    if changed_page {
        if let Some((_, id)) = pages.main.take() {
            commands.entity(id).despawn();
        }
        let id = commands
            .spawn(crate::display::canvas())
            .with_children(|ui| match page {
                Page::Briefing { spy, confirmed } => {
                    screens::briefing(ui, &kit, &prefs, &desk, &game, spy, confirmed)
                }
                Page::Play => {
                    expedition::play(ui, &kit, &desk);
                    activity::spawn(ui, &kit);
                    journal::alerts(ui, &kit, &prefs);
                    loot::spawn(ui, &kit);
                }
                Page::Lost => screens::modal(ui, &kit, &desk),
                Page::Result(end) => screens::results(ui, &kit, &desk, &game, end, &career),
                _ => port::lobby(ui, &kit, &desk, &prefs, &plans, &career, &radio, &game),
            })
            .id();
        pages.main = Some((key, id));
    }
    let overlay = if let Some(dialog) = desk.dialog {
        Some(Overlay::Confirm(dialog))
    } else if draft.is_some() && desk.mode != Mode::Lost {
        Some(Overlay::Settings)
    } else if game.phase != Phase::Playing {
        None
    } else if desk.journal.is_some() {
        Some(Overlay::Journal)
    } else if desk.crafting {
        Some(Overlay::Crafting)
    } else if desk.map_open {
        Some(Overlay::Map)
    } else if desk.paused {
        Some(Overlay::Pause(desk.mode))
    } else {
        None
    };
    let changed_overlay = pages.overlay.map(|(old, _)| old) != overlay
        || draft.as_ref().is_some_and(|draft| draft.is_changed());
    if (changed_page || changed_overlay)
        && let Some((_, main)) = pages.main
    {
        commands.entity(main).insert(if overlay.is_some() {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        });
    }
    if changed_overlay {
        if let Some((_, id)) = pages.overlay.take() {
            commands.entity(id).despawn();
        }
        pages.overlay = overlay.map(|panel| {
            let id = commands
                .spawn(crate::display::canvas())
                .with_children(|ui| match panel {
                    Overlay::Settings => {
                        let monitor = outputs
                            .single()
                            .ok()
                            .and_then(|on| monitors.get(on.get()).ok());
                        settings::show(ui, &kit, draft.as_deref().unwrap(), monitor);
                    }
                    Overlay::Map => chart::show(ui, &kit, &desk, &prefs, game.is_spy(desk.me)),
                    Overlay::Crafting => crafting::show(ui, &kit, &prefs),
                    Overlay::Journal => journal::show(ui, &kit, &prefs),
                    Overlay::Pause(_) => screens::modal(ui, &kit, &desk),
                    Overlay::Confirm(dialog) => screens::confirm(ui, &kit, dialog),
                })
                .id();
            (panel, id)
        });
    }
}
