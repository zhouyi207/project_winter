use super::*;
use crate::menu::options::{Draft, Edit, Tab};
use bevy::window::Monitor;
use winter_controls::{Key, Video};

const ACTIONS: [(Key, &str); 29] = [
    (Key::Up, "前进"),
    (Key::Down, "后退"),
    (Key::Left, "左移"),
    (Key::Right, "右移"),
    (Key::Sprint, "冲刺"),
    (Key::Attack, "攻击 / 左键"),
    (Key::Throw, "蓄力投掷"),
    (Key::Guard, "格挡"),
    (Key::TurnLeft, "镜头左转"),
    (Key::TurnRight, "镜头右转"),
    (Key::Interact, "互动"),
    (Key::Sabotage, "破坏"),
    (Key::Sit, "坐下"),
    (Key::UseItem, "进食"),
    (Key::CycleItem, "切换手持"),
    (Key::DropItem, "丢弃手持"),
    (Key::Craft, "制作轮盘"),
    (Key::Map, "地图"),
    (Key::Journal, "野外手册"),
    (Key::Mark, "标记"),
    (Key::Talk, "近讲"),
    (Key::Transmit, "对讲机"),
    (Key::Mute, "静音"),
    (Key::MenuUp, "菜单上移"),
    (Key::MenuDown, "菜单下移"),
    (Key::Previous, "上一项 / 观战"),
    (Key::Next, "下一项 / 观战"),
    (Key::Confirm, "确认"),
    (Key::Back, "返回 / 暂停"),
];

// Keep intermediate window sizes even on monitors that only advertise one video mode.
fn adjacent(current: [u32; 2], monitor: Option<&Monitor>) -> [[u32; 2]; 2] {
    let mut modes = vec![
        [800, 600],
        [960, 540],
        [1024, 768],
        [1152, 720],
        [1280, 720],
        [1280, 800],
        [1366, 768],
        [1440, 900],
        [1600, 900],
        [1680, 1050],
        [1920, 1080],
        [1920, 1200],
        [2560, 1080],
        [2560, 1440],
        [2560, 1600],
        [3440, 1440],
        [3840, 1600],
        [3840, 2160],
    ];
    if let Some(m) = monitor {
        modes.extend(
            m.video_modes
                .iter()
                .map(|mode| mode.physical_size.to_array()),
        );
        modes.push(m.physical_size().to_array());
        modes.retain(|&[w, h]| {
            (800..=m.physical_width.min(8192)).contains(&w)
                && (540..=m.physical_height.min(8192)).contains(&h)
        });
    }
    modes.push(current);
    modes.sort_unstable();
    modes.dedup();
    cycle(&modes, current)
}

fn cycle<T: Ord + Copy>(choices: &[T], current: T) -> [T; 2] {
    let i = choices.binary_search(&current).unwrap();
    let n = choices.len();
    [choices[(i + n - 1) % n], choices[(i + 1) % n]]
}

fn row(ui: &mut ChildSpawnerCommands, k: &Kit, y: f32, label: &str, help: &str) {
    ui.spawn(k.label(124., y, label, 22., WHITE));
    ui.spawn(k.label(124., y + 34., help, text_size(help, 495., 17.), ICE));
}

fn toggle(ui: &mut ChildSpawnerCommands, k: &Kit, y: f32, enabled: bool, edit: fn(bool) -> Edit) {
    for (x, value, label) in [(685., true, "开启"), (905., false, "关闭")] {
        ui.spawn(k.tab(
            rect(x, y + 3., 176., 50.),
            Menu::Edit(edit(value)),
            label,
            enabled == value,
        ));
    }
}

fn steps(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    y: f32,
    labels: [&str; 2],
    buttons: [Option<Edit>; 2],
) {
    for ((x, label), command) in [666., 1040.].into_iter().zip(labels).zip(buttons) {
        let zone = rect(x, y + 3., 60., 50.);
        if let Some(edit) = command {
            ui.spawn(k.tab(zone, Menu::Edit(edit), label, false));
        } else {
            ui.spawn(middle(zone)).with_child(k.text(label, 18., TILE));
        }
    }
}

fn meter(ui: &mut ChildSpawnerCommands, k: &Kit, y: f32, value: u8, min: u8, edit: fn(u8) -> Edit) {
    let max = min + 100;
    steps(
        ui,
        k,
        y,
        ["−", "+"],
        [
            (value > min).then(|| edit(value.saturating_sub(10).max(min))),
            (value < max).then(|| edit((value + 10).min(max))),
        ],
    );
    ui.spawn(middle(rect(730., y, 306., 35.)))
        .with_child(k.text(format!("{value}%"), 20., WHITE));
    ui.spawn(block(738., y + 42., 290., 4., TILE));
    if value > min {
        ui.spawn(block(738., y + 42., f32::from(value - min) * 2.9, 4., ICE));
    }
}

fn general(ui: &mut ChildSpawnerCommands, k: &Kit, prefs: &Settings) {
    let general = prefs.general;
    row(ui, k, 175., "场景亮度", "不影响菜单和文字");
    meter(ui, k, 175., general.brightness, 50, Edit::Brightness);
    ui.spawn(k.label(124., 327., "显示帧率", 22., WHITE));
    toggle(ui, k, 315., general.show_fps, Edit::Fps);
    row(ui, k, 455., "鼠标锁定在窗口内", "打开菜单时解锁");
    toggle(ui, k, 455., general.confine_cursor, Edit::Confine);
    ui.spawn(k.label(
        124.,
        581.,
        concat!("冬日求生   ", env!("CARGO_PKG_VERSION")),
        16.,
        ICE,
    ));
}

fn graphics(ui: &mut ChildSpawnerCommands, k: &Kit, draft: &Draft, monitor: Option<&Monitor>) {
    let video = draft.prefs.video;
    row(ui, k, 134., "显示模式", "视野固定为 16:10");
    for (x, label, full) in [(685., "窗口", false), (905., "无边框全屏", true)] {
        ui.spawn(k.tab(
            rect(x, 137., 176., 50.),
            Menu::Edit(Edit::Fullscreen(full)),
            label,
            video.fullscreen == full,
        ));
    }
    let caption = if video.fullscreen {
        "渲染分辨率"
    } else {
        "窗口分辨率"
    };
    row(
        ui,
        k,
        231.,
        caption,
        "选中数字输入：宽 320–8192，高 200–8192",
    );
    if let Some(screen) = monitor {
        ui.spawn(k.label(
            124.,
            294.,
            format!(
                "屏幕   {} × {}",
                screen.physical_width, screen.physical_height
            ),
            16.,
            ICE,
        ));
    }
    steps(
        ui,
        k,
        231.,
        ["<", ">"],
        adjacent(video.resolution, monitor).map(|size| Some(Edit::Resolution(size))),
    );
    for (index, value) in video.resolution.into_iter().enumerate() {
        let field = draft.dimension.as_ref().filter(|(i, _)| *i == index);
        let label = match field {
            Some((_, digits)) => format!("{digits}|"),
            None => value.to_string(),
        };
        ui.spawn(k.button(
            rect(743. + 162. * index as f32, 234., 118., 50.),
            Menu::Edit(Edit::Dimension(index)),
            &label,
            field.is_some(),
        ));
    }
    ui.spawn(middle(rect(861., 234., 44., 50.)))
        .with_child(k.text("×", 20., ICE));

    ui.spawn(k.label(124., 394., "帧率上限", 22., WHITE));
    steps(
        ui,
        k,
        382.,
        ["<", ">"],
        cycle(&Video::FPS_LIMITS, video.fps_limit).map(|v| Some(Edit::FpsLimit(v))),
    );
    let limit = match video.fps_limit {
        0 => "不限".into(),
        fps => format!("{fps} FPS"),
    };
    ui.spawn(middle(rect(730., 385., 306., 50.)))
        .with_child(k.text(limit, 20., WHITE));
    row(ui, k, 490., "垂直同步", "帧率不超过屏幕刷新率");
    toggle(ui, k, 490., video.vsync, Edit::Vsync);
}

fn audio(ui: &mut ChildSpawnerCommands, k: &Kit, prefs: &Settings) {
    let audio = prefs.audio;
    ui.spawn(k.heading(123., 116., "游戏声音", 26., WHITE));
    let mute = format!(
        "按 {} 静音，同时停止语音通话。",
        prefs.binding_label(Key::Mute)
    );
    let font_size = text_size(&mute, 500., 17.);
    ui.spawn(k.label(124., 156., mute, font_size, ICE));
    toggle(ui, k, 120., !prefs.muted, Edit::Sound);
    ui.spawn(k.label(124., 220., "环境音 · 风雪、海浪、炉火与发电机", 20., WHITE));
    meter(ui, k, 205., audio.wind, 0, Edit::Wind);
    ui.spawn(k.label(124., 296., "动作与提示音", 20., WHITE));
    meter(ui, k, 281., audio.effects, 0, Edit::Effects);

    ui.spawn(k.heading(123., 379., "局域网语音", 26., WHITE));
    ui.spawn(k.label(
        124.,
        419.,
        "使用系统默认设备。关闭后不收听，也不开麦。",
        17.,
        ICE,
    ));
    toggle(ui, k, 383., audio.voice, Edit::Voice);
    row(ui, k, 472., "麦克风音量", "调到零可以只听不说。");
    meter(ui, k, 472., audio.microphone, 0, Edit::Microphone);
    ui.spawn(k.label(124., 561., "队友语音音量", 20., WHITE));
    meter(ui, k, 546., audio.playback, 0, Edit::Playback);
    for (x, action, name) in [(124., Key::Talk, "近讲"), (665., Key::Transmit, "对讲机")] {
        let label = format!("{name}    按住 {}", prefs.binding_label(action));
        let font_size = text_size(&label, 430., 16.);
        ui.spawn(k.label(x, 615., label, font_size, ICE));
    }
}

fn keys(ui: &mut ChildSpawnerCommands, k: &Kit, draft: &Draft) {
    for (column, title) in ["移动与战斗", "生存与物品", "语音与菜单"]
        .into_iter()
        .enumerate()
    {
        let x = 52. + column as f32 * 381.;
        ui.spawn(k.heading(x, 117., title, 24., WHITE));
    }
    for (i, (action, name)) in ACTIONS.into_iter().enumerate() {
        let x = 52. + (i / 10) as f32 * 381.;
        let y = 170. + (i % 10) as f32 * 47.;
        let listening = draft.capture == Some(action);
        let color = if draft.conflict == Some(action) {
            RED
        } else if listening {
            AMBER
        } else {
            ICE
        };
        ui.spawn(k.label(x, y + 7., name, 18., color));
        let area = rect(x + 134., y, 216., 39.);
        let label = draft.prefs.binding_label(action);
        if action.fixed() {
            ui.spawn(middle(area))
                .with_child(k.text(format!("{label}  固定"), 16., ICE));
        } else if listening {
            ui.spawn(k.button(area, Menu::Edit(Edit::Listen(action)), "按下新键", true));
        } else {
            let font_size = text_size(&label, 198., 18.);
            ui.spawn(k.control(
                middle(area),
                Menu::Edit(Edit::Listen(action)),
                false,
                Color::NONE,
                HOVER,
            ))
            .with_child(k.text(label, font_size, WHITE));
        }
    }
    ui.spawn(k.button(
        rect(881., 593., 276., 42.),
        Menu::Edit(Edit::ResetKeys),
        "恢复默认键位",
        false,
    ));
}

fn footer(ui: &mut ChildSpawnerCommands, k: &Kit, draft: &Draft) {
    ui.spawn(block(52., 660., 1120., 1., TILE));
    let (hint, color) = if let Some(key) = draft.conflict {
        let name = ACTIONS.iter().find(|(action, _)| *action == key).unwrap().1;
        (format!("「{name}」已占用此键，换键或按 Esc 取消"), RED)
    } else if draft.capture.is_some() {
        ("Esc 取消改键".into(), AMBER)
    } else if let Some((index, digits)) = &draft.dimension {
        if !digits.is_empty() && !Video::valid_resolution(draft.resolution()) {
            (
                if *index == 0 {
                    "宽度须为 320–8192 像素"
                } else {
                    "高度须为 200–8192 像素"
                }
                .into(),
                RED,
            )
        } else {
            ("Tab 切换宽高    回车确认    Esc 取消".into(), AMBER)
        }
    } else if draft.tab == Tab::Keys {
        ("选中键位，再按新键".into(), ICE)
    } else {
        ("应用时保存全部设置。按 Esc 放弃修改。".into(), ICE)
    };
    ui.spawn(k.label(52., 688., hint, 17., color));
    if draft.is_capturing() {
        ui.spawn(k.button(
            rect(982., 674., 190., 52.),
            Menu::Edit(Edit::StopCapture),
            if draft.capture.is_some() {
                "取消改键"
            } else {
                "取消输入"
            },
            false,
        ));
        if draft.dimension.is_some() && Video::valid_resolution(draft.resolution()) {
            ui.spawn(k.button(
                rect(776., 674., 190., 52.),
                Menu::Edit(Edit::Resolution(draft.resolution())),
                "确认输入",
                true,
            ));
        }
    } else {
        ui.spawn(k.tab(
            rect(633., 674., 176., 52.),
            Menu::Edit(Edit::Revert),
            "撤销所有修改",
            false,
        ));
        ui.spawn(k.button(
            rect(836., 674., 126., 52.),
            Menu::Edit(Edit::Cancel),
            "取消",
            false,
        ));
        ui.spawn(k.button(
            rect(982., 674., 190., 52.),
            Menu::Edit(Edit::Apply),
            "应用并返回",
            true,
        ));
    }
}

pub(super) fn show(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    draft: &Draft,
    monitor: Option<&Monitor>,
) {
    screens::shade(ui);
    ui.spawn(k.plate(size(1224., 760.))).with_children(|panel| {
        panel.spawn(k.heading(50., 25., "设置", 42., WHITE));
        for (i, (tab, label)) in [
            (Tab::General, "通用"),
            (Tab::Graphics, "画面"),
            (Tab::Audio, "声音"),
            (Tab::Keys, "按键"),
        ]
        .into_iter()
        .enumerate()
        {
            panel.spawn(k.tab(
                rect(596. + i as f32 * 148., 33., 132., 50.),
                Menu::Edit(Edit::Tab(tab)),
                label,
                draft.tab == tab,
            ));
        }
        match draft.tab {
            Tab::General => general(panel, k, &draft.prefs),
            Tab::Graphics => graphics(panel, k, draft, monitor),
            Tab::Audio => audio(panel, k, &draft.prefs),
            Tab::Keys => keys(panel, k, draft),
        }
        footer(panel, k, draft);
    });
}
