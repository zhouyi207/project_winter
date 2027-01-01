use super::journal::Book;
use super::*;
use std::fmt::Write;
use winter_sim::{
    explore::{self, Command},
    field,
};

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    let pos = g.players[i].pos;
    let here = island::hut_index(pos);
    let key = &book.keys.interact;
    let state = &g.explore;
    let send = field::Command::Explore;
    book.line("已搜容器 / 总数 · 物资");
    let hints = [
        "门卡、背包、对讲机",
        "对讲机、门卡、预报",
        "绷带、解毒剂、夹板",
        "弓、板材、皮革",
        "火把、矿石、矿镐",
        "枪械、弹药、地雷",
        "门卡、药草、解毒剂",
        "肉干、长矛、诱饵",
        "霰弹枪、弩、弹药",
    ];
    for (room, hint) in hints.iter().enumerate() {
        let start = room * explore::PER_ROOM;
        let opened = (start..start + explore::PER_ROOM)
            .filter(|&id| state.remaining(id).is_some())
            .count();
        if here == Some(room) || g.discovered(i, island::map().shelters().nth(room).unwrap()) {
            let marker = if here == Some(room) { "此处" } else { "" };
            book.line(format_args!(
                "{marker}{} {opened}/{}  {hint}",
                explore::landmark(room),
                explore::PER_ROOM
            ));
        } else {
            book.line(format_args!("{}  未探明 · {hint}", explore::landmark(room)));
        }
    }

    if let Some(side) = explore::near_lever(pos).filter(|_| !state.open) {
        book.line(format_args!("南门双拉杆 · 两侧长按 {key}"));
        book.line("两杆间隔不超过 8 秒");
        if let Some((which, seconds)) = state.charged() {
            book.line(format_args!("{}侧锁定 · {seconds} 秒", ["西", "东"][which]));
        }
        if explore::solo(g, i) {
            book.line(format_args!("单人 · 换侧长按 {key} 3.5 秒"));
        }
        if let Some((caller, bot)) = state.helper() {
            let ready = explore::near_lever(g.players[bot].pos) == Some(1 - side);
            book.line(format_args!(
                "{} 号助手 · {}",
                bot + 1,
                if ready {
                    "已就位，可拉杆"
                } else {
                    "赶往对侧"
                }
            ));
            if caller == i {
                book.choice("取消协助", send(Command::Cancel));
            }
        } else if (0..SEATS).any(|j| !g.humans[j] && g.active(j) && !g.quest.carrying(j)) {
            book.choice("呼叫助手到对侧", send(Command::Call(side as u8)));
        } else {
            book.line("暂无空闲助手");
        }
        return;
    }

    if let Some(id) = explore::nearby(g, i) {
        let fixture = explore::fixture(id);
        match state.remaining(id) {
            None => book.line(format_args!("{} · 未搜索", fixture.name())),
            Some(0) => book.line(format_args!("{} · 已空", fixture.name())),
            Some(_) => {
                book.line(format_args!("{} · 长按 {key} 顺取", fixture.name()));
                for (row, stack) in state.contents(id).into_iter().enumerate() {
                    if let Some(s) = stack {
                        if let Some(why) = explore::unavailable(g, i, id, s) {
                            book.line(format_args!("{} ×{} · {why}", s.kind.name(), s.count));
                        } else {
                            book.choice(
                                format_args!("取出 {} ×{}", s.kind.name(), s.count),
                                send(Command::Take {
                                    id: id as u8,
                                    row: row as u8,
                                    kind: s.kind,
                                }),
                            );
                        }
                    }
                }
            }
        }
    } else {
        book.line(if state.open {
            "掩体南门已开"
        } else {
            "南门双拉杆 · 可呼叫助手"
        });
    }
    book.line("保险柜、军械库 · 需门卡或供电");
    if state.forecast {
        if g.storm() {
            book.line("暴风雪中");
        } else {
            book.line(format_args!("暴风雪 · {:.0} 秒后", g.storm_in().ceil()));
        }
    } else if here == Some(explore::WEATHER) {
        book.choice("接通全队预报", send(Command::Forecast));
    } else {
        book.line("气象站 · 可接通全队预报");
    }
}

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    let pos = g.players[i].pos;
    let state = &g.explore;
    if pos.distance_squared(island::map().bunker()) < 8. * 8. && !state.open {
        if let Some((side, secs)) = state.charged() {
            let _ = write!(s, "拉{}杆 · {secs} 秒", ["东", "西"][side]);
        } else if let Some((caller, bot)) = state.helper()
            && caller == i
        {
            let ready = explore::near_lever(g.players[bot].pos)
                .is_some_and(|side| explore::near_lever(pos) == Some(1 - side));
            let _ = write!(
                s,
                "{} 号助手 · {}",
                bot + 1,
                if ready {
                    "已就位，可拉杆"
                } else {
                    "赶往对侧"
                }
            );
        } else {
            s.push_str("双拉杆 · 搜寻页呼叫助手");
        }
    } else if let Some(room) = island::hut_index(pos) {
        if let Some(id) = explore::nearby(g, i)
            && let Some(left) = state.remaining(id)
            && left > 0
        {
            let _ = write!(s, "{} · 余 {left} 样", explore::fixture(id).name());
        } else if room == explore::WEATHER && !state.forecast {
            s.push_str("搜寻页 · 接通预报");
        } else if room == explore::MINE && g.players[i].equipped() != Some(Supply::Torch) {
            s.push_str("火把 · 入口手提箱");
        }
    }
}
