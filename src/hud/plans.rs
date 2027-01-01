use super::*;
use crate::menu::plans::{Identity, Plan, Topic};
use winter_sim::{
    departure::{Cargo, Hour},
    fronts::Opening,
};

fn hour_name(hour: Hour) -> &'static str {
    match hour {
        Hour::Local => "默认时间",
        Hour::Dawn => "06:00",
        Hour::Noon => "12:00",
        Hour::Night => "22:00",
    }
}

fn cargo_name(cargo: Cargo) -> &'static str {
    match cargo {
        Cargo::Light => "轻装",
        Cargo::Standard => "标准装备",
        Cargo::Rescue => "救援装备",
    }
}

fn image(plan: Plan) -> usize {
    match plan.rules.hour {
        Hour::Night => 3,
        _ => match plan.rules.route {
            Route::Car => 0,
            Route::Boat => 2,
            Route::Plane => 5,
        },
    }
}

fn identity_name(identity: Identity) -> &'static str {
    match identity {
        Identity::Draw => "随机",
        Identity::Crew => "考察员",
        Identity::Spy => "潜伏者",
    }
}

fn puzzle(plan: Plan) -> &'static str {
    if plan.rules.assisted {
        "跳过谜题"
    } else {
        "现场解谜"
    }
}

// The room shares departure rules, never a player's solo identity.
fn preset(plan: Plan, mode: Mode) -> Option<(&'static str, Plan, usize)> {
    Plan::presets().into_iter().find(|(_, candidate, _)| {
        candidate.rules == plan.rules && (mode != Mode::Solo || candidate.identity == plan.identity)
    })
}

pub(super) fn show(ui: &mut ChildSpawnerCommands, k: &Kit, desk: &Desk, plans: &Plans) {
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|p| match desk.panel {
            Panel::Rules(topic) => rules(p, k, plans.active, topic, desk.mode),
            Panel::Presets => presets(p, k, plans),
            _ => host(p, k, plans.active, desk.mode),
        });
}

fn expedition(p: &mut ChildSpawnerCommands, k: &Kit, plan: Plan, mode: Mode) {
    let (name, _, scene) = preset(plan, mode).unwrap_or_else(|| (plan.name(), plan, image(plan)));
    let r = plan.rules;
    let objective = match r.route {
        Route::Car => "修发电站，启动双塔，再到电台呼叫雪地车",
        Route::Plane => "修桥后去机场修飞机，暴风雪时停飞",
        Route::Boat => "去西岸码头修船，无需修桥或发报",
    };
    p.spawn(k.art(rect(476., 32., 656., 300.), scene));
    p.spawn(k.heading(475., 348., name, 39., WHITE));
    p.spawn(k.label(
        914.,
        369.,
        format!("{}    {}", hour_name(r.hour), r.sky.name()),
        19.,
        ICE,
    ));
    p.spawn(k.label(477., 417., objective, 21., WHITE));
    p.spawn(k.label(
        477.,
        462.,
        format!(
            "{}      {}      首场：{}",
            cargo_name(r.cargo),
            puzzle(plan),
            r.opening.event().name()
        ),
        18.,
        ICE,
    ));
}

fn host(p: &mut ChildSpawnerCommands, k: &Kit, plan: Plan, mode: Mode) {
    let solo = mode == Mode::Solo;
    p.spawn(k.heading(
        40.,
        32.,
        if solo { "出发方案" } else { "房间方案" },
        36.,
        WHITE,
    ));
    let selected = preset(plan, mode);
    for (i, (name, candidate, _)) in Plan::presets().into_iter().enumerate() {
        let active = selected.is_some_and(|(_, current, _)| current == candidate);
        p.spawn(k.control(
            rect(34., 116. + i as f32 * 78., 392., 66.),
            Menu::Plan(candidate),
            true,
            if active { TILE } else { Color::NONE },
            HOVER,
        ))
        .with_children(|row| {
            row.spawn(k.heading(20., 12., name, 27., if active { AMBER } else { WHITE }));
            row.spawn(k.label(286., 20., candidate.rules.route.name(), 18., ICE));
        });
    }
    p.spawn(k.tab(
        rect(34., 371., 188., 53.),
        Menu::Open(Panel::Rules(Topic::Climate)),
        "自定规则",
        selected.is_none(),
    ));
    p.spawn(k.tab(
        rect(238., 371., 188., 53.),
        Menu::Open(Panel::Presets),
        "我的预设",
        false,
    ));
    p.spawn(k.label(42., 498., "4 人小队，电脑补位", 18., ICE));
    p.spawn(k.label(42., 538., "联机随机选 1 名潜伏者", 18., ICE));
    expedition(p, k, plan, mode);
    if solo {
        p.spawn(k.label(
            477.,
            547.,
            format!("单人：{}", identity_name(plan.identity)),
            17.,
            ICE,
        ));
        p.spawn(k.button(rect(678., 530., 190., 58.), Menu::Start, "单人出发", false));
    }
    let (action, label) = if solo {
        (Menu::Create, "创建局域网房间")
    } else {
        (Menu::Open(Panel::Room), "返回房间")
    };
    p.spawn((
        Initial,
        k.button(rect(888., 530., 244., 58.), action, label, true),
    ));
}

fn current(p: &mut ChildSpawnerCommands, k: &Kit, plan: Plan, mode: Mode) {
    let r = plan.rules;
    let name = preset(plan, mode).map_or_else(|| plan.name(), |(name, _, _)| name);
    p.spawn(k.art(rect(40., 137., 350., 175.), image(plan)));
    p.spawn(k.heading(39., 332., name, 30., WHITE));
    p.spawn(k.label(
        41.,
        392.,
        format!(
            "{}    {}    {}",
            hour_name(r.hour),
            r.sky.name(),
            cargo_name(r.cargo)
        ),
        18.,
        ICE,
    ));
    p.spawn(k.label(
        41.,
        431.,
        format!("{}    {}", r.route.name(), puzzle(plan)),
        18.,
        ICE,
    ));
    p.spawn(k.label(
        41.,
        470.,
        format!("首场：{}", r.opening.event().name()),
        18.,
        ICE,
    ));
}

fn presets(p: &mut ChildSpawnerCommands, k: &Kit, plans: &Plans) {
    p.spawn(k.heading(40., 29., "本机预设", 35., WHITE));
    current(p, k, plans.active, Mode::Solo);
    p.spawn(k.label(202., 346., "当前方案", 17., ICE));
    p.spawn(k.label(
        41.,
        509.,
        format!("单人：{}", identity_name(plans.active.identity)),
        18.,
        ICE,
    ));
    for (i, slot) in plans.slots.iter().copied().enumerate() {
        let y = 137. + i as f32 * 133.;
        p.spawn(k.heading(453., y + 5., format!("{:02}", i + 1), 25., ICE));
        if let Some(plan) = slot {
            let r = plan.rules;
            p.spawn(k.heading(522., y + 4., plan.name(), 25., WHITE));
            p.spawn(k.label(654., y + 10., identity_name(plan.identity), 17., ICE));
            p.spawn(k.label(
                523.,
                y + 59.,
                format!(
                    "{}   {}   {}   {}   {}   {}",
                    hour_name(r.hour),
                    r.sky.name(),
                    cargo_name(r.cargo),
                    r.route.name(),
                    puzzle(plan),
                    r.opening.event().name()
                ),
                17.,
                ICE,
            ));
            p.spawn(k.button(rect(834., y, 100., 46.), Menu::Load(plan), "载入", false));
            p.spawn(k.tab(rect(945., y, 89., 46.), Menu::Save(i), "覆盖", false));
            p.spawn(k.tab(
                rect(1043., y, 89., 46.),
                Menu::Ask(Dialog::Delete(i)),
                "删除",
                false,
            ));
        } else {
            p.spawn(k.button(rect(522., y, 188., 48.), Menu::Save(i), "保存当前", false));
        }
    }
    p.spawn((
        Initial,
        k.button(
            rect(888., 530., 244., 58.),
            Menu::Open(Panel::Host),
            "返回方案",
            true,
        ),
    ));
}

fn choices<const N: usize>(
    p: &mut ChildSpawnerCommands,
    k: &Kit,
    y: f32,
    title: &str,
    hint: &str,
    current: Plan,
    entries: [(&str, Plan); N],
) {
    p.spawn(k.heading(453., y, title, 27., WHITE));
    p.spawn(k.label(454., y + 125., hint, 17., ICE));
    let span = 688. / N as f32;
    for (i, (label, plan)) in entries.into_iter().enumerate() {
        p.spawn(k.tab(
            rect(449. + i as f32 * span, y + 52., span - 10., 51.),
            Menu::Plan(plan),
            label,
            plan == current,
        ));
    }
}

fn rules(p: &mut ChildSpawnerCommands, k: &Kit, plan: Plan, topic: Topic, mode: Mode) {
    p.spawn(k.heading(40., 29., "自定规则", 35., WHITE));
    current(p, k, plan, mode);
    for (i, (to, title)) in [
        (Topic::Climate, "时间与天气"),
        (Topic::Crew, "身份与装备"),
        (Topic::Mission, "撤离目标"),
        (Topic::Incident, "首场事件"),
    ]
    .into_iter()
    .enumerate()
    {
        let mut tab = p.spawn(k.tab(
            rect(232. + i as f32 * 166., 29., 156., 55.),
            Menu::Open(Panel::Rules(to)),
            title,
            to == topic,
        ));
        if to == topic {
            tab.insert(Initial);
        }
    }
    p.spawn(k.button(
        rect(968., 32., 164., 48.),
        Menu::Plan(Plan::default()),
        "恢复默认",
        false,
    ));
    match topic {
        Topic::Climate => {
            choices(
                p,
                k,
                131.,
                "出发时间",
                "昼夜照常交替",
                plan,
                [Hour::Local, Hour::Dawn, Hour::Noon, Hour::Night].map(|hour| {
                    let mut next = plan;
                    next.rules.hour = hour;
                    (hour_name(hour), next)
                }),
            );
            choices(
                p,
                k,
                332.,
                "初始天气",
                "暴风雪时视野缩小、失温加快、飞机停飞",
                plan,
                [Weather::Clear, Weather::Snow, Weather::Blizzard].map(|sky| {
                    let mut next = plan;
                    next.rules.sky = sky;
                    (sky.name(), next)
                }),
            );
        }
        Topic::Crew => {
            if mode == Mode::Solo {
                choices(
                    p,
                    k,
                    131.,
                    "单人身份",
                    "联机随机选 1 名潜伏者",
                    plan,
                    [Identity::Draw, Identity::Crew, Identity::Spy]
                        .map(|identity| (identity_name(identity), Plan { identity, ..plan })),
                );
            } else {
                p.spawn(k.heading(453., 131., "联机身份", 27., WHITE));
                p.spawn(k.label(454., 202., "随机分配：3 名考察员，1 名潜伏者", 21., WHITE));
            }
            choices(
                p,
                k,
                332.,
                "随身装备",
                "轻装无木材；救援改持火把，多带 1 块电池",
                plan,
                [Cargo::Light, Cargo::Standard, Cargo::Rescue].map(|cargo| {
                    let mut next = plan;
                    next.rules.cargo = cargo;
                    (cargo_name(cargo), next)
                }),
            );
        }
        Topic::Mission => {
            choices(
                p,
                k,
                131.,
                "优先追踪",
                "三条路线都能撤离，可在手册切换",
                plan,
                [Route::Car, Route::Plane, Route::Boat].map(|route| {
                    let mut next = plan;
                    next.rules.route = route;
                    (route.name(), next)
                }),
            );
            choices(
                p,
                k,
                332.,
                "维修辅助",
                "仅跳过优先路线的谜题，仍需交料维修",
                plan,
                [("现场解谜", false), ("跳过谜题", true)].map(|(label, assisted)| {
                    let mut next = plan;
                    next.rules.assisted = assisted;
                    (label, next)
                }),
            );
        }
        Topic::Incident => {
            choices(
                p,
                k,
                131.,
                "首场事件",
                "暴风雪会推迟预警，后续事件随机",
                plan,
                [Opening::Airdrop, Opening::Sled].map(|opening| {
                    let mut next = plan;
                    next.rules.opening = opening;
                    (opening.event().name(), next)
                }),
            );
            let (title, time, task) = match plan.rules.opening {
                Opening::Airdrop => (
                    "打开空投箱",
                    "落地后 78 秒内按住互动解开绑带",
                    "共享补给：绷带、弹药、信号弹、动力电池",
                ),
                Opening::Sled => (
                    "救出向导",
                    "开局 12 秒预警，18 秒开始，限时 60 秒",
                    "扶正雪橇后松开再按住互动，可接力。生火者用 1 份木材换 2 份肉干",
                ),
            };
            p.spawn(k.heading(453., 332., title, 27., WHITE));
            p.spawn(k.label(454., 387., time, 17., ICE));
            p.spawn(k.label(454., 426., task, 17., ICE));
        }
    }
    p.spawn(k.button(
        rect(40., 537., 168., 51.),
        Menu::Open(Panel::Presets),
        "我的预设",
        false,
    ));
    p.spawn(k.button(rect(888., 530., 244., 58.), Menu::Back, "完成", true));
}

pub(super) fn room(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    desk: &Desk,
    plan: Plan,
    game: &Game,
    radio: &Radio,
) {
    let host = desk.mode == Mode::Host;
    let count = game.humans.iter().filter(|&&human| human).count();
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|p| {
            if let Some(code) = radio.code() {
                p.spawn(k.label(42., 53., "房间号", 20., WHITE));
                p.spawn(k.heading(132., 23., code.to_string(), 49., AMBER));
            } else {
                let title = if host {
                    "IPv6 直连"
                } else {
                    "局域网房间"
                };
                p.spawn(k.heading(40., 32., title, 35., WHITE));
            }
            if let Some(addr) = desk.room_addr {
                let text = if addr.ip().is_unspecified() {
                    format!(
                        "{}，端口 {}",
                        if addr.is_ipv4() {
                            "局域网可见"
                        } else {
                            "仅地址直连"
                        },
                        addr.port()
                    )
                } else {
                    addr.to_string()
                };
                let size = text_size(&text, 405., 19.);
                p.spawn(k.label(42., 98., text, size, ICE));
            }
            p.spawn(k.heading(40., 165., "队员", 25., WHITE));
            p.spawn(k.label(118., 171., format!("{count} / {SEATS}"), 20., ICE));
            p.spawn(k.button(
                rect(274., 158., 152., 48.),
                Menu::Open(Panel::Radio(crate::radio::Section::Friends)),
                if host {
                    "邀请好友"
                } else {
                    "好友与邀请"
                },
                false,
            ));
            for (i, human) in game.humans.iter().copied().enumerate() {
                let y = 228. + i as f32 * 60.;
                if !human {
                    p.spawn(k.label(50., y + 6., format!("{:02}", i + 1), 19., ICE));
                    p.spawn(block(106., y + 26., 320., 1., TILE));
                    continue;
                }
                p.spawn(k.icon(40., y, 42., Glyph::Person, swatch(desk.suits[i])));
                if i == desk.me {
                    p.spawn(k.label(106., y + 4., radio.callsign(), 22., WHITE));
                    p.spawn(k.label(248., y + 8., format!("我   {} 号", i + 1), 17., MINT));
                } else {
                    p.spawn(k.label(106., y + 4., format!("队员 {:02}", i + 1), 22., WHITE));
                }
                if i == 0 {
                    p.spawn(k.label(376., y + 7., "房主", 18., ICE));
                }
            }
            let note = if count < SEATS {
                "电脑补位，随机选 1 名潜伏者"
            } else {
                "随机选 1 名潜伏者"
            };
            p.spawn(k.label(42., 474., note, 17., ICE));
            p.spawn(k.button(
                rect(40., 537., 168., 51.),
                Menu::Ask(Dialog::Leave),
                if host { "解散房间" } else { "离开房间" },
                false,
            ));
            expedition(p, k, plan, desk.mode);
            if host {
                p.spawn(k.button(
                    rect(678., 530., 190., 58.),
                    Menu::Open(Panel::Host),
                    "修改方案",
                    false,
                ));
                p.spawn((
                    Initial,
                    k.button(rect(888., 530., 244., 58.), Menu::Start, "全队出发", true),
                ));
            } else {
                p.spawn(k.label(477., 545., "等房主出发后确认身份", 18., WHITE));
                p.spawn((
                    Initial,
                    k.button(
                        rect(888., 530., 244., 58.),
                        Menu::Open(Panel::Career(crate::career::Section::Wardrobe)),
                        "整理装束",
                        false,
                    ),
                ));
            }
        });
}
