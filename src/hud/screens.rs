use super::*;

pub(super) fn shade(ui: &mut ChildSpawnerCommands) {
    ui.spawn((viewport(), BackgroundColor(INK.with_alpha(0.68))));
}

pub(super) fn briefing(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    prefs: &Settings,
    desk: &Desk,
    game: &Game,
    spy: bool,
    confirmed: bool,
) {
    let bind = |action| prefs.binding_label(action);
    let route = game.quest.tracking(desk.me);
    let (role, goal, art) = if desk.practice {
        ("训练队员", "修好西岸的船，一起撤离", 2)
    } else if spy {
        ("潜伏者", "在登乘前击倒所有考察员", 3)
    } else {
        ("考察员", "一名考察员撤离，全队获胜", 5)
    };
    shade(ui);
    ui.spawn(k.plate(size(1104., 568.))).with_children(|p| {
        p.spawn(k.heading(46., 33., role, 58., if spy { RED } else { WHITE }));
        p.spawn(k.label(50., 123., goal, 24., WHITE));
        p.spawn(k.art(rect(626., 46., 430., 322.), art));
        if desk.practice {
            p.spawn(k.label(316., 66., "无潜伏者，免解谜", 18., ICE));
        } else if spy {
            p.spawn(k.label(262., 66., "不能登乘", 18., ICE));
        }
        let minute = game.minute();
        p.spawn(k.label(
            626.,
            385.,
            format!(
                "{:02}:{:02}    {}",
                minute / 60,
                minute % 60,
                game.weather().name()
            ),
            17.,
            ICE,
        ));
        if let Some((target, label)) = mission::marker(game, desk.me) {
            let delta = target - game.players[desk.me].pos;
            p.spawn(k.label(
                834.,
                385.,
                mission::destination(delta, label).to_string(),
                17.,
                ICE,
            ));
        }

        p.spawn(block(50., 192., 536., 1., TILE));
        p.spawn(k.heading(49., 226., route.name(), 30., WHITE));
        if !spy {
            let mut objective = String::new();
            mission::summary(&mut objective, game, route, true);
            let size = text_size(&objective, 404., 19.);
            p.spawn(k.label(182., 236., objective, size, MINT));
        }
        let (first, action) = if desk.practice {
            (
                format!("持斧靠近树，按住 {} 砍伐", bind(Key::Interact)),
                "松开再按，捡木材送到码头".into(),
            )
        } else if spy {
            let tactic = match route {
                Route::Car => "让两座信号塔同时断电，阻止登车",
                Route::Plane => "守住桥头，等飞机修好再破坏",
                Route::Boat => "等船修好再破坏，切断信号无效",
            };
            (
                tactic.into(),
                format!("靠近后按住 {} 破坏，会留下痕迹", bind(Key::Sabotage)),
            )
        } else {
            let pos = game.players[desk.me].pos;
            let first = if route == game.quest.motor_route()
                && let Some(n) = game.quest.next_note(pos)
            {
                let hut = winter_sim::explore::landmark(game.quest.huts[n] as usize);
                format!("到{hut}靠近纸条，在手册任务页读密笺")
            } else {
                match route {
                    Route::Car => "修发电站，给双塔供电，再到电台发报",
                    Route::Plane => "修桥后去机场修飞机，暴风雪时停飞",
                    Route::Boat => "去西岸码头修船，无需修桥或发报",
                }
                .into()
            };
            (
                first,
                format!("按住 {} 搜箱、分批交料或登乘", bind(Key::Interact)),
            )
        };
        for (y, text, color) in [(295., first, WHITE), (350., action, ICE)] {
            let size = text_size(&text, 536., 21.);
            p.spawn(k.label(50., y, text, size, color));
        }
        let (back, label) = match desk.mode {
            Mode::Guest => (Menu::Ask(Dialog::Leave), "离开房间"),
            Mode::Host => (Menu::Lobby, "返回房间"),
            _ => (Menu::Lobby, "返回主菜单"),
        };
        p.spawn(k.tab(rect(37., 462., 142., 58.), back, label, false));
        if !desk.practice && !spy {
            let journal = format!("{}  打开手册切换路线", bind(Key::Journal));
            let size = text_size(&journal, 290., 17.);
            p.spawn(k.label(214., 478., journal, size, ICE));
        }
        if confirmed {
            p.spawn(k.label(819., 476., "已就绪，等待队友", 21., MINT));
        } else {
            let key = bind(Key::Confirm);
            let font_size = text_size(&key, 236., 18.);
            p.spawn(Node {
                justify_content: JustifyContent::End,
                align_items: AlignItems::Center,
                ..rect(524., 460., 236., 60.)
            })
            .with_child(k.text(key, font_size, ICE));
            p.spawn((
                Initial,
                k.button(
                    rect(790., 460., 266., 60.),
                    Menu::Ready,
                    if desk.mode == Mode::Solo {
                        "出发"
                    } else {
                        "就绪"
                    },
                    true,
                ),
            ));
        }
    });
}

pub(super) fn modal(ui: &mut ChildSpawnerCommands, k: &Kit, desk: &Desk) {
    shade(ui);
    let lost = desk.mode == Mode::Lost;
    ui.spawn(k.plate(size(828., 378.))).with_children(|p| {
        p.spawn(k.art(rect(36., 36., 314., 306.), if lost { 1 } else { 4 }));
        if lost {
            let title = if desk.notice.is_some() {
                "无法加入房间"
            } else {
                "与房主断开连接"
            };
            p.spawn(k.heading(393., 42., title, 38., WHITE));
            if let Some(reason) = desk.notice {
                p.spawn(k.label(396., 115., reason, text_size(reason, 394., 19.), WHITE));
            }
            if let Some(addr) = desk.room_addr {
                p.spawn(k.label(396., 158., "未出发且有空位时可重连", 17., ICE));
                p.spawn((
                    Initial,
                    k.button(rect(396., 218., 390., 56.), Menu::Join(addr), "重连", true),
                ));
                p.spawn(k.tab(
                    rect(396., 290., 390., 50.),
                    Menu::Lobby,
                    "返回主菜单",
                    false,
                ));
            } else {
                p.spawn((
                    Initial,
                    k.button(rect(396., 218., 390., 56.), Menu::Lobby, "返回主菜单", true),
                ));
            }
            return;
        }

        if desk.mode == Mode::Solo {
            p.spawn(k.heading(393., 53., "游戏暂停", 42., WHITE));
        } else {
            p.spawn(k.heading(393., 53., "联机未暂停", 37., AMBER));
        }
        p.spawn((
            Initial,
            k.button(rect(396., 150., 390., 60.), Menu::Resume, "继续游戏", true),
        ));
        p.spawn(k.tab(rect(396., 222., 390., 50.), Menu::Settings, "设置", false));
        let (cmd, label) = match desk.mode {
            Mode::Host => (Dialog::Lobby, "全队返回房间"),
            Mode::Guest => (Dialog::Leave, "离开房间"),
            _ => (Dialog::Lobby, "返回主菜单"),
        };
        p.spawn(k.tab(rect(396., 291., 190., 50.), Menu::Ask(cmd), label, false));
        p.spawn(k.tab(
            rect(612., 291., 174., 50.),
            Menu::Ask(Dialog::Exit),
            "退出游戏",
            false,
        ));
    });
}

pub(super) fn confirm(ui: &mut ChildSpawnerCommands, k: &Kit, dialog: Dialog) {
    let (title, warning, action) = match dialog {
        Dialog::Exit => ("退出游戏？", "结束本局并断开连接", "退出"),
        Dialog::Lobby => ("结束本局？", "全队退出，不计战绩", "结束"),
        Dialog::Leave => ("离开房间？", "房主离开会解散房间", "离开"),
        Dialog::Switch(_) => ("切换房间？", "房主离开会解散原房间", "切换"),
        Dialog::Replace(_) => ("覆盖预设？", "用当前方案替换原预设", "覆盖"),
        Dialog::Delete(_) => ("删除预设？", "无法撤销，不影响当前方案", "删除"),
    };
    shade(ui);
    ui.spawn(k.plate(size(620., 278.))).with_children(|p| {
        p.spawn(k.heading(40., 34., title, 35., WHITE));
        p.spawn(k.label(43., 105., warning, 19., ICE));
        p.spawn((
            Initial,
            k.button(rect(43., 181., 246., 55.), Menu::Cancel, "取消", true),
        ));
        p.spawn(k.button(rect(331., 181., 246., 55.), Menu::Accept, action, false));
    });
}

pub(super) fn results(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    d: &Desk,
    g: &Game,
    end: End,
    career: &Career,
) {
    shade(ui);
    let won = matches!(end, End::Escape(_)) != g.is_spy(d.me);
    let elapsed = g.elapsed_seconds();
    let escaped = g.evac.records.iter().filter(|r| r.escaped).count();
    ui.spawn(k.plate(size(1192., 740.))).with_children(|panel| {
        let (title, color) = if won {
            ("行动成功", MINT)
        } else {
            ("行动失败", RED)
        };
        panel.spawn(k.heading(42., 22., title, 42., color));
        let ending = match end {
            End::Escape(route) => format!("{escaped} 人脱险    首班：{}", route.name()),
            End::Down => "考察员全部倒下".into(),
        };
        panel.spawn(k.label(252., 40., ending, 21., WHITE));
        panel.spawn(k.label(
            956.,
            41.,
            format!(
                "用时  {:02}:{:02}:{:02}",
                elapsed / 3600,
                elapsed / 60 % 60,
                elapsed % 60
            ),
            19.,
            ICE,
        ));

        for (x, label) in [(46., "队员"), (158., "身份"), (269., "去向")] {
            panel.spawn(k.label(x, 106., label, 17., ICE));
        }
        let columns = [
            (357., 106., "在场"),
            (463., 110., "行进（米）"),
            (573., 82., "开箱"),
            (655., 82., "交付"),
            (737., 82., "维修"),
            (819., 82., "救起"),
            (901., 82., "倒下"),
            (983., 82., "失血"),
            (1065., 82., "破坏"),
        ];
        for (x, width, label) in columns {
            panel
                .spawn(middle(rect(x, 103., width, 30.)))
                .with_child(k.text(label, 17., ICE));
        }
        for (i, row) in g.evac.records.iter().enumerate() {
            let y = 144. + i as f32 * 42.;
            let spy = g.is_spy(i);
            let player = if i == d.me {
                "我"
            } else if g.humans[i] {
                "玩家"
            } else {
                "电脑"
            };
            let status = if let Some(route) = row.route {
                route.name()
            } else if g.players[i].hp <= 0. {
                "倒下"
            } else {
                "留岛"
            };
            panel
                .spawn(tile(
                    middle(rect(46., y, 27., 27.)),
                    swatch(d.suits[i]),
                    14.,
                ))
                .with_child(k.text((i + 1).to_string(), 16., INK));
            panel.spawn(k.label(84., y, player, 18., WHITE));
            panel.spawn(k.label(
                158.,
                y,
                if spy { "潜伏者" } else { "考察员" },
                18.,
                if spy { RED } else { WHITE },
            ));
            panel.spawn(k.label(269., y, status, 18., if row.escaped { MINT } else { ICE }));
            let seconds = row.seconds();
            let values = [
                format!("{:02}:{:02}", seconds / 60, seconds % 60),
                format!("{:.0}", row.meters),
                row.crates.to_string(),
                row.materials.to_string(),
                row.repairs.to_string(),
                row.rescues.to_string(),
                row.falls.to_string(),
                format!("{:.0}", row.lost_hp),
                row.breaches.to_string(),
            ];
            for ((x, width, _), value) in columns.into_iter().zip(values) {
                let font_size = text_size(&value, width - 8., 18.);
                panel
                    .spawn(middle(rect(x, y - 2., width, 30.)))
                    .with_child(k.text(value, font_size, WHITE));
            }
        }

        panel.spawn(block(46., 319., 1100., 1., TILE));
        panel.spawn(k.heading(45., 343., "行动记录", 26., WHITE));
        panel.spawn(k.label(201., 352., format!("过载 {} 次", g.breaches), 16., ICE));
        if g.built(Site::Radio) || g.signal > 0. {
            panel
                .spawn(activity::ring(
                    middle(rect(326., 343., 39., 39.)),
                    4.,
                    g.signal / GOAL,
                    MINT,
                ))
                .with_child((size(20., 20.), k.image(Glyph::Signal, ICE)));
        }
        for (n, &(time, event)) in g.evac.timeline.iter().flatten().enumerate() {
            let y = 398. + n as f32 * 31.;
            let stamp = format!("{:02}:{:02}", time / 60, time % 60);
            let font_size = text_size(&stamp, 85., 17.);
            panel.spawn(k.label(46., y, stamp, font_size, ICE));
            panel.spawn(k.label(145., y, describe(event), 17., WHITE));
        }

        if d.practice {
            panel.spawn(k.art(rect(535., 350., 611., 165.), 2));
            panel.spawn(k.heading(534., 541., "训练结束", 26., WHITE));
            panel.spawn(k.label(535., 591., "不计战绩和委托，不发券", 18., ICE));
        } else if let Some(last) = career.book.stats.last
            && let Some(receipt) = last.receipt
        {
            panel.spawn(k.heading(534., 343., "考察委托", 26., WHITE));
            for (i, order) in receipt.commissions.into_iter().enumerate() {
                let y = 397. + i as f32 * 73.;
                let next = order.next();
                let complete = order.complete();
                let tint = if complete { MINT } else { WHITE };
                panel.spawn(activity::ring(
                    rect(535., y + 3., 43., 43.),
                    5.,
                    f32::from(order.progress) / f32::from(order.goal()),
                    if complete { MINT } else { AMBER },
                ));
                panel.spawn(k.label(592., y, order.title(), 18., tint));
                let task = if complete {
                    panel.spawn(k.label(794., y, format!("已领 {} 券", order.bonus()), 17., MINT));
                    format!("下局   {}", next.task())
                } else {
                    next.task()
                };
                let font_size = text_size(&task, 438., 16.);
                panel.spawn(k.label(592., y + 29., task, font_size, ICE));
                panel.spawn(k.label(1045., y + 29., format!("+{} 券", next.bonus()), 16., ICE));
            }
            panel.spawn(k.heading(534., 634., format!("补给券 +{}", last.reward()), 25., AMBER));
            panel.spawn(k.label(
                535.,
                677.,
                format!("对局 +{}    委托 +{}", receipt.base, receipt.bonus),
                17.,
                WHITE,
            ));
        }
        if d.mode == Mode::Guest {
            panel.spawn(k.label(903., 613., "等房主返回", 17., ICE));
            panel.spawn(k.button(
                rect(895., 650., 251., 53.),
                Menu::Ask(Dialog::Leave),
                "离开房间",
                false,
            ));
        } else {
            panel.spawn(k.button(
                rect(895., 650., 251., 53.),
                Menu::Lobby,
                if d.mode == Mode::Host {
                    "返回房间"
                } else {
                    "返回主菜单"
                },
                true,
            ));
        }
    });
}

fn describe(event: winter_sim::evac::Event) -> String {
    use winter_sim::evac::Event;
    match event {
        Event::Down(i) => format!("{} 号倒下", i + 1),
        Event::Rescued(i, j) => format!("{} 号救起 {} 号", i + 1, j + 1),
        Event::Cut(i) => format!("{} 号破坏信号塔", i + 1),
        Event::Tamper(i, site) => format!("{} 号破坏{}", i + 1, site.name()),
        Event::Signal(i) => format!("{} 号开始发报", i + 1),
        Event::Arrival(route) => format!("{}抵达", route.name()),
        Event::Boarded(i, route) => format!("{} 号登上{}", i + 1, route.name()),
        Event::Escaped(route, count) => format!("{}撤离 {} 人", route.name(), count),
    }
}
