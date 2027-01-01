use super::{journal::Book, *};
use std::fmt::Write;
use winter_sim::{
    cabin,
    field::Command::Social,
    fronts,
    social::{self, Command, Phrase},
};

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    let has = g.players[i].has(Supply::Radio);
    let r = g.social.radios[i];
    let keys = book.keys;
    book.line(format_args!(
        "{} 近讲 · {} 同频通话报位",
        keys.talk, keys.transmit
    ));
    if has {
        book.line(format_args!("频道 {} · 电量 {}%", r.channel, r.percent()));
        let next = (r.channel + 1) % 4;
        book.choice(
            format_args!("切至频道 {} · 右键切换 · 0 关机", next),
            Social(Command::Tune(next)),
        );
        if cabin::inside(g.players[i].pos) {
            book.line("站内自动充电");
        } else if g.players[i].has(Supply::Cell) && r.percent() < 100 {
            book.choice("充满 · 动力电池×1", Social(Command::Recharge));
        } else if r.percent() < 100 {
            book.line("充电 · 回站或动力电池×1");
        }
        if fronts::interference(g) {
            book.line("电磁干扰 · 仅限近讲");
        } else if r.channel == 0 {
            book.line("对讲机已关机");
        } else if r.percent() == 0 {
            book.line("电量耗尽");
        }
    } else {
        book.line("无对讲机 · 仅限近讲和呼喊");
    }
    if !g.active(i) {
        book.line("暂时无法呼叫");
    } else if !social::ready_to_call(g, i) {
        book.line("呼叫间隔 2 秒");
    } else {
        for radio in [false, true] {
            if radio && !social::radio_active(g, i) {
                break;
            }
            book.line(if radio {
                "同频快讯 · 耗电 1 秒 · 室内或暴雪不报位"
            } else {
                "附近呼喊 · 14 米内，隔间不通"
            });
            for phrase in Phrase::ALL {
                book.choice(phrase.label(), Social(Command::Say(phrase, radio)));
            }
        }
    }
    for j in 0..SEATS {
        if let Some(c) = social::call(g, i, j) {
            if let Some(pos) = c.pos {
                book.line(format_args!(
                    "{} 号 {} · {} · {:.0} 米",
                    j + 1,
                    if c.radio { "电台" } else { "附近" },
                    c.phrase.label(),
                    pos.distance(g.players[i].pos)
                ));
            } else {
                book.line(format_args!(
                    "{} 号电台 · {} · 未定位",
                    j + 1,
                    c.phrase.label()
                ));
            }
        }
    }
}

fn proposal(revoke: bool) -> &'static str {
    if revoke { "解除驱逐" } else { "驱逐" }
}

pub(super) fn council(book: &mut Book, g: &Game, i: usize) {
    book.line("站内提议、表决");
    if let Some(e) = g.social.exile {
        book.line(format_args!(
            "{} 号禁入 · {} 秒",
            e.seat + 1,
            social::remaining(g, e.until)
        ));
    } else if social::remaining(g, g.social.recess) > 0 {
        book.line(format_args!(
            "休会 · {} 秒",
            social::remaining(g, g.social.recess)
        ));
    } else {
        book.line("过半驱逐 120 秒 · 可重议");
    }
    if let Some(p) = g.social.poll {
        book.line(format_args!(
            "{} {} 号 · {} 秒",
            proposal(p.revoke),
            p.target + 1,
            social::remaining(g, p.deadline)
        ));
        book.line(format_args!(
            "同意 {} · 反对 {} · 需 {} 票",
            p.yes, p.no, p.needed
        ));
        if p.target == i {
            book.line("当事人回避");
        } else if !social::at_council(g, i) {
            book.line("需回站投票");
        } else {
            for yes in [true, false] {
                let label = if yes { "同意" } else { "反对" };
                if p.ballots[i] == Some(yes) {
                    book.line(format_args!("已投 · {label}"));
                } else {
                    book.choice(
                        label,
                        Social(Command::Vote {
                            deadline: p.deadline,
                            yes,
                        }),
                    );
                }
            }
        }
    } else {
        book.line("电脑依目击或多数票表决 · 4 秒计票");
        for j in (0..SEATS).filter(|&j| j != i) {
            let revoke = social::exiled(g, j);
            if social::may_propose(g, i, j) {
                book.choice(
                    format_args!("提议{} {} 号", proposal(revoke), j + 1),
                    Social(Command::Propose {
                        seat: j as u8,
                        revoke,
                    }),
                );
            } else {
                book.line(format_args!("{} 号 · 暂不可提议", j + 1));
            }
        }
    }
    book.line("目击记录 · 近 3 分钟");
    for j in (0..SEATS).filter(|&j| j != i) {
        if let Some(w) = g.social.seen[i][j] {
            let seconds = social::age(g, w.when);
            if let Some(v) = w.victim {
                book.line(format_args!(
                    "{} 秒前 · {} 号击中 {} 号",
                    seconds,
                    j + 1,
                    v + 1
                ));
            } else {
                book.line(format_args!("{} 秒前 · {} 号动过线路", seconds, j + 1));
            }
        }
    }
    book.line("现场查验 · 2 米内");
    if let Some(j) = social::nearby_body(g, i) {
        book.choice(
            format_args!("查验 {} 号伤势与物品", j + 1),
            Social(Command::CheckBody(j as u8)),
        );
    }
    if let Some((slot, t)) = social::nearby_trace(g, i) {
        book.choice(
            if t.cut {
                "检查断线"
            } else {
                "检查血迹"
            },
            Social(Command::Inspect(slot, t.when)),
        );
    }
    if let Some(r) = g.social.reports[i] {
        book.line(format_args!(
            "上次查验 · {} 秒前留下",
            social::age(g, r.when)
        ));
        book.line(r.clue.label());
        if let Some(body) = r.body {
            book.line(format_args!("{} 号随身物品 · 查验时", body.seat + 1));
            for (index, pair) in body.pack.chunks_exact(2).enumerate() {
                let name = |slot: Option<Stack>| slot.map_or("空", |s| s.kind.name());
                let count = |slot: Option<Stack>| slot.map_or(0, |s| s.count);
                book.line(format_args!(
                    "{} {} ×{} · {} {} ×{}",
                    2 * index + 1,
                    name(pair[0]),
                    count(pair[0]),
                    2 * index + 2,
                    name(pair[1]),
                    count(pair[1])
                ));
            }
        }
    }
}

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    if !g.active(i) {
        return;
    }
    if let Some((j, c)) = (0..SEATS)
        .filter_map(|j| social::call(g, i, j).map(|c| (j, c)))
        .filter(|(_, c)| social::age(g, c.sent) < 5)
        .max_by_key(|(_, c)| c.sent)
    {
        write!(s, "{} 号 · {}", j + 1, c.phrase.label()).unwrap();
        if let Some(pos) = c.pos {
            write!(s, " · {:.0} 米", pos.distance(g.players[i].pos)).unwrap();
        }
    } else if let Some(e) = g.social.exile
        && e.seat == i
    {
        write!(s, "已被驱逐 · {} 秒", social::remaining(g, e.until)).unwrap();
    } else if let Some(p) = g.social.poll {
        write!(
            s,
            "议事 · {} {} 号 · {} 秒",
            proposal(p.revoke),
            p.target + 1,
            social::remaining(g, p.deadline)
        )
        .unwrap();
    } else if let Some((seat, verdict)) = g.social.decision {
        let text = match verdict {
            social::Verdict::Exiled => "已被驱逐",
            social::Verdict::Reinstated => "已解除驱逐",
            social::Verdict::Dismissed => "议案未通过",
        };
        write!(s, "{} 号{}", seat + 1, text).unwrap();
    } else if g.social.seen[i]
        .iter()
        .flatten()
        .any(|w| social::age(g, w.when) < 5)
    {
        s.push_str("新增目击记录");
    } else if social::nearby_body(g, i).is_some() || social::nearby_trace(g, i).is_some() {
        s.push_str("议事页 · 查验线索");
    } else if g.players[i].has(Supply::Radio) && g.social.radios[i].percent() <= 10 {
        write!(s, "对讲机 · 电量 {}%", g.social.radios[i].percent()).unwrap();
    }
}
