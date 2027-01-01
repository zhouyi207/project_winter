use super::{journal::Book, *};
use std::fmt::Write;
use winter_sim::{
    explore,
    field::Command::Quest,
    quest::{self, Command, Motor},
};

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    let q = &g.quest;
    let pos = g.players[i].pos;
    if q.carrying(i) {
        write!(s, "搬运马达 · 送往{}", q.motor_site().name()).unwrap();
    } else if let Motor::Defend(_) = q.motor
        && pos.distance_squared(q.flag) < 12. * 12.
    {
        if quest::defense(g).is_none() {
            s.push_str("返回马达 5 米内");
        } else if quest::contested(g) {
            s.push_str("马达遇袭 · 驱兽");
        }
    } else if q.tracking(i) == Route::Car
        && g.built(Site::Generator)
        && quest::at_site(g, i, Site::Generator)
    {
        if q.tripped > 0 {
            s.push_str("接错跳闸");
        } else if !q.wired() {
            write!(s, "接线 · {} 号端子", q.connected + 1).unwrap();
        }
    } else if q.tracking(i) == Route::Car
        && q.wired()
        && !q.tuned()
        && quest::at_site(g, i, Site::Radio)
    {
        s.push_str("任务页 · 调频");
    } else if q.smoke.is_some()
        && !q.signaled()
        && pos.distance_squared(q.fuel_site().position()) < 10. * 10.
    {
        if g.storm() {
            s.push_str("暴风雪 · 烟柱减弱");
        } else {
            s.push_str("载具 5 米内护烟");
        }
    }
}

fn radio(book: &mut Book, g: &Game, i: usize) {
    let q = &g.quest;
    if !q.wired() {
        book.line("发电站 · 按 1、2、3 顺序接线");
        let [r, y, b] = q.terminals;
        book.line(format_args!(
            "接线图 · 红 {}  黄 {}  蓝 {}",
            r + 1,
            y + 1,
            b + 1
        ));
        if q.tripped > 0 {
            book.timed("跳闸，等待重接", q.route_meter(Route::Car));
        } else if g.built(Site::Generator) && quest::at_site(g, i, Site::Generator) {
            for (n, name) in quest::COLORS.iter().enumerate() {
                if q.terminals[n] >= q.connected {
                    book.choice(
                        format_args!("{}号端子接{name}线", q.connected + 1),
                        Quest(Command::Connect {
                            color: n as u8,
                            step: q.connected,
                        }),
                    );
                }
            }
        } else {
            book.line("交足电池后到站接线");
        }
    } else if !q.tuned() {
        // Each 0.1 MHz step changes strength by eight points.
        let bars = q.strength().div_ceil(8);
        book.line(std::fmt::from_fn(|f| {
            write!(f, "{}.{} MHz  ", 120 + q.dial / 10, q.dial % 10)?;
            for n in 0..13 {
                f.write_str(if n < bars { "■" } else { "□" })?;
            }
            Ok(())
        }));
        book.line("电台调频 · 最强信号自动锁定");
        if g.built(Site::Generator) && quest::at_site(g, i, Site::Radio) {
            for (name, up) in [("调高 0.1 MHz", true), ("调低 0.1 MHz", false)] {
                book.choice(name, Quest(Command::Tune { up, from: q.dial }));
            }
        }
    } else {
        book.line(format_args!(
            "已锁频 · {}.{} MHz",
            120 + q.dial / 10,
            q.dial % 10
        ));
    }
    let online = g.online();
    let signal = if !g.built(Site::Generator) {
        "等待供电"
    } else if !g.built(Site::Radio) {
        "双塔在线后到电台发报"
    } else if online < 2 {
        "发报中断 · 需双塔在线"
    } else if g.signal >= GOAL {
        "信号送达"
    } else {
        "发报中"
    };
    book.line(format_args!("在线 {online} 座 · {signal}"));
}

fn motor(book: &mut Book, g: &Game, i: usize) {
    let q = &g.quest;
    match q.motor {
        Motor::Buried if !q.decoded => {
            book.line("马达密笺 · 全队共享");
            for (n, &hut) in q.huts.iter().enumerate() {
                let place = explore::landmark(hut as usize);
                if quest::can_read(g, i, n) {
                    book.choice(
                        format_args!("读取{place}密笺"),
                        Quest(Command::Read(n as u8)),
                    );
                } else if !q.notes[n] {
                    book.line(format_args!("待查 · {place}"));
                } else if n == 0 {
                    let [a, b, c] = q.code;
                    book.line(format_args!("原文 · {a}   {b}   {c}"));
                } else {
                    book.line(format_args!("密钥 · 每位加 {}，过 4 回到 0", q.shift));
                }
            }
            if q.notes == [true; 2] {
                book.line("三位独立计算 · 每转一次加一");
                for (n, digit) in q.wheels[i].iter().enumerate() {
                    book.choice(
                        format_args!("第 {} 位 · {digit} · 转动", n + 1),
                        Quest(Command::Turn(n as u8)),
                    );
                }
                book.choice("核对密码", Quest(Command::Decode));
                if q.rejected[i] {
                    book.line("密码不匹配");
                }
            }
        }
        Motor::Buried => {
            let side = if q.east { "东" } else { "西" };
            book.line(format_args!("密笺 · 红旗正{side}三米的雪堆下"));
            book.line("雪铲挖掘会引狼 · 守住马达 10 秒");
        }
        Motor::Defend(_) => book.line("守在 5 米内 · 驱离 3 米内野兽"),
        Motor::Ground(_) => {
            book.line("马达可交接 · 无人看管 90 秒归位");
        }
        Motor::Carried(_) if q.carrying(i) => {
            book.line("搬运减速，无法攻击 · 修好载具后安装");
            book.line("无处放下时送回红旗旁");
        }
        Motor::Carried(_) => book.line("队友搬运中 · 护送或维修"),
        Motor::Installed => book.line("马达已安装"),
    }
}

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    let q = &g.quest;
    let route = q.tracking(i);
    for r in [Route::Car, Route::Plane, Route::Boat] {
        let job = if quest::requirement(g, r).is_none() {
            "专项已完成"
        } else if r == Route::Car {
            "接线与调频"
        } else if r == q.motor_route() {
            "解密与运输"
        } else {
            "加油与烟柱"
        };
        book.choice(
            format_args!(
                "{}{} · {job}",
                if r == route { "已选" } else { "追踪" },
                r.name()
            ),
            Quest(Command::Track(r)),
        );
    }
    if let Some((p, label)) = quest::marker(g, i) {
        book.line(mission::destination(p - g.players[i].pos, label));
    }
    book.line(std::fmt::from_fn(|f| {
        mission::summary(f, g, route, !g.indoors(i));
        Ok(())
    }));
    book.line(match route {
        Route::Car => "发电站、每座塔 · 各需电池×2",
        Route::Plane => "桥 · 木材×4 石料×2 · 飞机 电池×2",
        Route::Boat => "码头 · 木材×6 电池×1",
    });
    if q.carrying(i) {
        book.choice("放下马达", Quest(Command::SetDown));
    }
    if route == Route::Plane && !q.synced {
        book.line("修好飞机后同时按住两翼控制台");
        book.line("单人按 5 秒锁定 · 12 秒内到对侧按 1.25 秒");
    }
    if route == Route::Car {
        radio(book, g, i);
    } else if route == q.motor_route() {
        motor(book, g, i);
    } else if !q.signaled() {
        if !q.fueled {
            book.line("修好载具后加油 · 燃料×1");
        }
        if q.smoke.is_none() {
            book.line("点烟 · 木材×1");
        }
        book.line("5 米内护烟 10 秒 · 离开或暴雪会减弱");
    } else {
        book.line("信号烟已确认");
    }
}
