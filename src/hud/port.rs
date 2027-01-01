use super::*;
use crate::{career::Section as Outfit, radio::Section as Band};
use bevy::{
    mesh::skinning::SkinnedMesh,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

#[derive(Resource, Default)]
pub(super) struct SceneWarmup {
    idle: Arc<AtomicBool>,
    portrait: u8,
    island: u8,
}

impl SceneWarmup {
    // Compile the skinned suit behind the landscape and the orthographic
    // island behind the briefing. Allow for extraction and pipelined frames.
    fn preparing(
        &mut self,
        phase: Phase,
        skins: &Query<&ViewVisibility, With<SkinnedMesh>>,
    ) -> bool {
        let frames = match phase {
            Phase::Lobby => &mut self.portrait,
            Phase::Briefing => &mut self.island,
            _ => return false,
        };
        const SETTLED: u8 = 3;
        if *frames == SETTLED {
            return false;
        }
        if self.idle.load(Ordering::Relaxed) && skins.iter().any(|v| v.get()) {
            *frames += 1;
        } else {
            *frames = 0;
        }
        *frames < SETTLED
    }
}

pub(super) fn warm_up(app: &mut App) {
    let warmup = SceneWarmup::default();
    let idle = warmup.idle.clone();
    app.insert_resource(warmup);
    app.sub_app_mut(RenderApp).add_systems(
        Render,
        (move |cache: Res<PipelineCache>| {
            idle.store(
                cache.waiting_pipelines().next().is_none(),
                Ordering::Relaxed,
            );
        })
        .in_set(RenderSystems::Cleanup),
    );
}

#[derive(Component)]
pub(super) struct Landscape;

#[derive(Component)]
pub(super) struct Flurry;

pub(super) fn landscape(commands: &mut Commands, server: &AssetServer) {
    let snow = server.load("ui/flurry.png");
    commands
        .spawn((
            Landscape,
            GlobalZIndex(-1),
            middle(Node {
                overflow: Overflow::clip(),
                ..layer()
            }),
            BackgroundColor(Color::srgb_u8(5, 22, 32)),
            Pickable::IGNORE,
        ))
        .with_children(|scene| {
            // The centre 1280 x 800 of the print is the menu canvas; the rest
            // bleeds into wide or tall windows without moving the trailhead.
            scene.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    ..size(2240., 1200.)
                },
                ImageNode::new(server.load("ui/northlight.png")).with_mode(NodeImageMode::Stretch),
                Pickable::IGNORE,
            ));
            for x in [0., 100.] {
                for y in [-100., 0.] {
                    scene.spawn((
                        Flurry,
                        Node {
                            left: percent(x),
                            top: percent(y),
                            ..layer()
                        },
                        ImageNode::new(snow.clone())
                            .with_mode(NodeImageMode::Stretch)
                            .with_color(Color::srgba(1., 1., 1., 0.47)),
                        Pickable::IGNORE,
                    ));
                }
            }
        });
}

pub(super) fn backdrop(
    game: Res<Game>,
    desk: Res<Desk>,
    time: Res<Time<Real>>,
    mut visibility: Single<&mut Visibility, With<Landscape>>,
    mut camera: Single<&mut Camera, With<Camera3d>>,
    mut snow: Query<&mut UiTransform, With<Flurry>>,
    mut warmup: ResMut<SceneWarmup>,
    skins: Query<&ViewVisibility, With<SkinnedMesh>>,
) {
    let warming = warmup.preparing(game.phase, &skins);
    let in_world =
        game.phase == Phase::Playing || game.phase == Phase::Lobby && desk.panel.fitting();
    if camera.is_active != (in_world || warming) {
        camera.is_active = in_world || warming;
    }
    if in_world && !warming {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    }
    visibility.set_if_neq(Visibility::Inherited);
    let fall = (time.elapsed_secs() * 0.031).fract() * 100.;
    for mut transform in &mut snow {
        transform.translation = Val2::percent(-fall, fall);
    }
}

#[derive(Clone, Copy)]
enum Mark {
    North,
    Friends,
    Case,
    Voucher,
    Arrow,
    Person,
    Settings,
    Exit,
}

impl Kit {
    fn mark(&self, x: f32, y: f32, side: f32, mark: Mark, tint: Color) -> impl Bundle {
        let u = mark as usize as f32 * 96.;
        (
            rect(x, y, side, side),
            ImageNode::new(self.marks.clone())
                .with_rect(Rect::new(u, 0., u + 96., 96.))
                .with_color(tint)
                .with_mode(NodeImageMode::Stretch),
            Pickable::IGNORE,
        )
    }
}

pub(super) fn lobby(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    desk: &Desk,
    prefs: &Settings,
    plans: &Plans,
    career: &Career,
    radio: &Radio,
    game: &Game,
) {
    let panel = desk.panel;
    if panel.fitting() {
        ui.spawn((
            viewport(),
            ImageNode::new(k.scrim.clone()).with_mode(NodeImageMode::Stretch),
            Pickable::IGNORE,
        ));
    } else if panel != Panel::Home {
        ui.spawn((
            viewport(),
            BackgroundColor(Color::srgba(0.04, 0.075, 0.088, 0.92)),
            Pickable::IGNORE,
        ));
    }
    match panel {
        Panel::Home => home(ui, k, desk.mode),
        Panel::Career(section) => outfitter::show(ui, k, section, career, prefs),
        Panel::Radio(section) => radio::show(ui, k, section, radio, desk, game),
        Panel::Host | Panel::Rules(_) | Panel::Presets => plans::show(ui, k, desk, plans),
        Panel::Room => plans::room(ui, k, desk, plans.active, game, radio),
        Panel::Guide | Panel::Lesson(_) | Panel::News | Panel::Conduct => {
            guide::show(ui, k, desk, prefs);
        }
    }
    if panel == Panel::Home {
        tools(ui, k, true);
        identity(ui, k, 54., 22., radio, career);
    } else {
        if panel.fitting() {
            for (y, h) in [(0., 86.), (737., 63.)] {
                ui.spawn((
                    Node {
                        top: px(y),
                        height: px(h),
                        ..viewport()
                    },
                    BackgroundColor(PANEL),
                    Pickable::IGNORE,
                ));
            }
        }
        ui.spawn(k.control(
            rect(50., 18., 166., 55.),
            Menu::Open(Panel::Home),
            true,
            Color::NONE,
            TILE,
        ))
        .with_children(|item| {
            item.spawn(k.mark(5., 4., 44., Mark::North, AMBER));
            item.spawn(k.heading(61., 9., "回营地", 23., WHITE));
        });
        identity(ui, k, 706., 18., radio, career);
        tools(ui, k, false);
        let back = format!("{}    返回", prefs.binding_label(Key::Back));
        ui.spawn(k.tab(rect(49., 745., 159., 46.), Menu::Back, &back, false));
        let confirm = prefs.binding_label(Key::Confirm);
        let mut keys = format!("Tab   切换选项        {confirm}   确认");
        if matches!(panel, Panel::Lesson(_)) {
            keys = format!(
                "{} / {}   翻页        {keys}",
                prefs.binding_label(Key::Previous),
                prefs.binding_label(Key::Next)
            );
        }
        let size = text_size(&keys, 500., 16.);
        ui.spawn(Node {
            position_type: PositionType::Absolute,
            right: px(56),
            top: px(756),
            ..default()
        })
        .with_child(k.text(keys, size, ICE));
    }
    if let Some(notice) = desk.notice {
        ui.spawn(k.label(235., 754., notice, text_size(notice, 465., 17.), AMBER));
    }
}

fn identity(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    x: f32,
    y: f32,
    radio: &Radio,
    career: &Career,
) {
    ui.spawn(k.control(
        rect(x, y, 171., 56.),
        Menu::Open(Panel::Career(Outfit::Profile)),
        false,
        Color::NONE,
        TILE,
    ))
    .with_children(|tag| {
        tag.spawn(k.mark(9., 10., 35., Mark::North, ICE));
        tag.spawn(k.label(53., 1., radio.callsign(), 18., WHITE));
        tag.spawn(k.label(54., 29., career.title(), 15., ICE));
    });
    let value = career.credits().to_string();
    let font = text_size(&value, 104., 19.);
    ui.spawn(k.control(
        rect(x + 175., y, 156., 56.),
        Menu::Open(Panel::Career(Outfit::Rewards)),
        false,
        Color::NONE,
        TILE,
    ))
    .with_children(|tag| {
        tag.spawn(k.mark(5., 12., 31., Mark::Voucher, AMBER));
        tag.spawn(k.label(46., 1., value, font, AMBER));
        tag.spawn(k.label(46., 29., "补给券", 15., ICE));
    });
}

fn tools(ui: &mut ChildSpawnerCommands, k: &Kit, home: bool) {
    let (fg, hot) = if home {
        (INK, WHITE.with_alpha(0.64))
    } else {
        (WHITE, TILE)
    };
    for (x, mark, cmd, label) in [
        (1042., Mark::Settings, Menu::Settings, "设置"),
        (1150., Mark::Exit, Menu::Ask(Dialog::Exit), "退出"),
    ] {
        ui.spawn(k.control(rect(x, 22., 95., 48.), cmd, false, Color::NONE, hot))
            .with_children(|tool| {
                tool.spawn(k.mark(9., 11., 26., mark, fg));
                tool.spawn(k.label(45., 10., label, 18., fg));
            });
    }
}

fn home(ui: &mut ChildSpawnerCommands, k: &Kit, mode: Mode) {
    ui.spawn((
        rect(53., 138., 360., 102.),
        ImageNode::new(k.title.clone()).with_mode(NodeImageMode::Stretch),
        Pickable::IGNORE,
    ));
    let (start, label, setup, setup_label) = match mode {
        Mode::Solo => (Menu::Start, "单人出发", Menu::Open(Panel::Host), "创建房间"),
        Mode::Host => (
            Menu::Open(Panel::Room),
            "返回房间",
            Menu::Open(Panel::Host),
            "房间设置",
        ),
        _ => (
            Menu::Open(Panel::Room),
            "返回房间",
            Menu::Ask(Dialog::Leave),
            "离开房间",
        ),
    };
    let (idle, hot, fg) = button_colors(true);
    ui.spawn((
        Initial,
        k.control(rect(53., 292., 221., 66.), start, true, idle, hot),
    ))
    .with_children(|item| {
        item.spawn(k.heading(28., 11., label, 29., fg));
        item.spawn(k.mark(166., 18., 30., Mark::Arrow, fg));
    });
    if mode == Mode::Solo {
        ui.spawn(k.tab(
            rect(281., 301., 108., 48.),
            Menu::Open(Panel::Rules(crate::menu::plans::Topic::Climate)),
            "自定规则",
            false,
        ));
    }
    for (y, action, text) in [
        (370., setup, setup_label),
        (438., Menu::Open(Panel::Radio(Band::Browse)), "加入房间"),
        (506., Menu::Open(Panel::Guide), "训练指南"),
    ] {
        ui.spawn(k.control(rect(53., y, 221., 60.), action, true, Color::NONE, TILE))
            .with_child(k.heading(28., 10., text, 27., WHITE));
    }
    ui.spawn(k.tab(
        rect(281., 444., 108., 48.),
        Menu::Open(Panel::Radio(Band::Quick)),
        "快速加入",
        false,
    ));

    for (x, icon, label, to) in [
        (58., Mark::Person, "行装", Panel::Career(Outfit::Wardrobe)),
        (173., Mark::Case, "补给站", Panel::Career(Outfit::Store)),
        (307., Mark::Friends, "好友", Panel::Radio(Band::Friends)),
    ] {
        let width = if label == "补给站" { 121. } else { 100. };
        ui.spawn(k.control(
            rect(x, 624., width, 51.),
            Menu::Open(to),
            false,
            Color::NONE,
            TILE,
        ))
        .with_children(|item| {
            item.spawn(k.mark(11., 11., 28., icon, ICE));
            item.spawn(k.label(49., 11., label, 19., WHITE));
        });
    }
    for (x, panel, label) in [
        (997., Panel::News, "营地快讯"),
        (1120., Panel::Conduct, "同行公约"),
    ] {
        ui.spawn(k.tab(rect(x, 726., 116., 46.), Menu::Open(panel), label, false));
    }
}
