use super::{journal::Book, mission::bearing, *};
use std::fmt::Write;
use winter_sim::{
    field,
    fronts::{self, Command, Event::*, RescueStage},
};

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    if g.indoors(i) {
        return;
    }
    let Some(event) = g.fronts.event else {
        return;
    };
    let active = fronts::current(g).is_some();
    let name = event.name();
    if let Rescue(stage) = event {
        if stage == RescueStage::Safe {
            s.push_str("向导获救");
            return;
        }
        let delta = g.fronts.origin - g.players[i].pos;
        let step = if !active {
            "备木材×1"
        } else if stage == RescueStage::Pinned {
            "扶雪橇"
        } else {
            "生火 木材×1"
        };
        write!(
            s,
            "{name} · {} {:.0}米 · {step}",
            bearing(delta),
            delta.length()
        )
        .unwrap();
    } else if !active {
        write!(s, "预警  {name}").unwrap();
    } else if g.fronts.answered && event == Flyby {
        s.push_str("搜救机已应答");
    } else if g.fronts.answered && matches!(event, Static | Aurora) {
        s.push_str("通讯恢复");
    } else if event == Drop {
        let delta = g.fronts.origin - g.players[i].pos;
        write!(s, "空投 · {} {:.0}米", bearing(delta), delta.length()).unwrap();
    } else {
        s.push_str(name);
    }
}

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    if g.storm() {
        book.line("暴风雪中");
    } else if !g.explore.forecast && g.storm_in() > 45. {
        book.line(format_args!("{} · 长期预报未接通", g.weather().name()));
    } else {
        book.line(format_args!(
            "{} · 距暴风雪 {:.0} 秒",
            g.weather().name(),
            g.storm_in().ceil()
        ));
    }
    let start = g.fronts.start;
    if g.indoors(i) {
        book.line("室内无法定位");
    } else if let Some(event) = g.fronts.event {
        let phase = if fronts::current(g).is_some() {
            "现场"
        } else {
            "预警"
        };
        book.timed(
            format_args!("{phase}    {}", event.name()),
            fronts::time_left(g),
        );
        if let Some((pos, _)) = fronts::marker(g) {
            let delta = pos - g.players[i].pos;
            if event.trackable() {
                let enabled = fronts::tracked(g, i).is_none();
                let action = if enabled {
                    "追踪"
                } else {
                    "切回撤离路线"
                };
                book.choice(
                    format_args!("{action} · {}", mission::destination(delta, event.name())),
                    field::Command::Fronts(Command::Track { start, enabled }),
                );
            } else {
                book.line(format_args!(
                    "{}方 {:.0} 米",
                    bearing(delta),
                    delta.length()
                ));
            }
        }
        match event {
            Rescue(RescueStage::Safe) => book.line(event.advice()),
            Rescue(stage) => {
                if stage == RescueStage::Pinned {
                    book.line("先扶正雪橇 · 队友可接手");
                }
                book.line("为向导生火 · 木材×1");
                book.line("生火者获肉干×2 · 中断不扣木材");
            }
            Drop if g.fronts.answered => {
                for (n, item) in g.fronts.cargo.iter().enumerate() {
                    let Some(item) = item else {
                        continue;
                    };
                    if fronts::can_take(g, i, n as u8) {
                        book.choice(
                            format_args!("取走 {} ×{}", item.kind.name(), item.count),
                            field::Command::Fronts(Command::Take {
                                start,
                                slot: n as u8,
                            }),
                        );
                    } else {
                        book.line(format_args!(
                            "{} ×{} · 检查距离和背包",
                            item.kind.name(),
                            item.count
                        ));
                    }
                }
            }
            Static | Aurora if g.fronts.answered => book.line("已接地 · 通讯恢复"),
            Static | Aurora => {
                book.line(if fronts::interference(g) {
                    "无线电中断 · 可近讲"
                } else {
                    "无线电正常"
                });
                if fronts::can_ground(g, i) {
                    book.choice(
                        "电台接地 · 电线 ×1",
                        field::Command::Fronts(Command::Ground { start }),
                    );
                } else {
                    book.line("干扰期间到电台接地 · 电线 ×1");
                }
            }
            Flyby if g.fronts.answered => book.line("搜救机已应答 · 仍需双塔发报"),
            Flyby => book.line("室外用信号弹 · 仍需双塔发报"),
            Leak(_) => book.line("暂停登乘 · 关阀后恢复"),
            Drop => book.line("落地后解带取物"),
            _ => book.line(event.advice()),
        }
    } else {
        book.line("暂无预警");
    }
}
