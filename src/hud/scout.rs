use super::{journal::Book, *};
use std::fmt::Write;
use winter_sim::{
    field,
    scout::{self, Command, Order, Repair},
};

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    if !g.active(i) {
        if g.players[i].rescue > 0. {
            book.line("倒地 · 无法下令");
            if g.evac.calling(i) {
                book.line("求救中");
            } else {
                book.choice(
                    "发出求救信标",
                    field::Command::Evac(winter_sim::evac::Command::Distress),
                );
            }
            book.line("地图标「救」· 潜伏者也能看见你");
            book.line("队友救援 · 食物×1 · 2 秒");
        } else {
            book.line("已离场 · 无法下令");
        }
        return;
    }
    let selected = scout::selected(g, i);
    book.line(format_args!(
        "电脑队友 · {}路线",
        g.quest.tracking(i).name()
    ));
    for j in 0..SEATS {
        if j == i {
            continue;
        }
        if g.humans[j] || !g.active(j) {
            let state = if g.evac.calling(j) {
                "求救中 · 食物×1"
            } else if g.aboard(j) {
                "已登乘"
            } else if !g.active(j) {
                "无法行动"
            } else {
                "真人队友"
            };
            book.line(format_args!("{} 号   {state}", j + 1));
            continue;
        }
        let text = match g.scout.order(i, j) {
            Some(order) => order.label(),
            None if g.scout.ordered(j) => "已被调度",
            None => Order::Auto.label(),
        };
        let prefix = if selected == Some(j) {
            "已选"
        } else {
            "选择"
        };
        book.choice(
            format_args!("{prefix} {} 号 · {text}", j + 1),
            field::Command::Scout(Command::Select(j as u8)),
        );
    }
    match scout::repair(g, i) {
        Repair::Build(site) => {
            let needs = std::fmt::from_fn(|f| {
                for (kind, count) in g.remaining(site) {
                    write!(f, " {}×{count}", kind.name())?;
                }
                Ok(())
            });
            book.line(format_args!("{} · 缺{needs}", site.name()));
        }
        Repair::Patch(site) => book.line(format_args!("排除{}故障", site.name())),
        Repair::Seal(site) => book.line(format_args!("关闭{}漏油阀", site.name())),
        Repair::Relays => book.line(format_args!("搜电池 · 信号塔 {}/2", g.online())),
        Repair::Standby(reason) => book.line(format_args!("维修待命 · {reason}")),
    }
    book.line(format_args!(
        "{} 室外插旗 45 秒 · 附近及同频可见",
        book.keys.mark
    ));
    let Some(j) = selected else {
        book.line("暂无可调度队友");
        return;
    };
    if g.scout.ordered(j) && g.scout.order(i, j).is_none() {
        book.line("等待其他队友解除指令");
        return;
    }
    book.line(format_args!("向 {} 号下令", j + 1));
    for order in [
        Order::Follow,
        Order::Wait,
        Order::Guard,
        Order::Wood,
        Order::Search,
        Order::Repair,
        Order::Rescue,
        Order::Home,
        Order::Auto,
    ] {
        let command = field::Command::Scout(Command::Give(j as u8, order));
        match order {
            Order::Repair => book.choice(
                format_args!("{} · {}", order.label(), g.quest.tracking(i).name()),
                command,
            ),
            Order::Wood => book.choice("采木送回 ×4", command),
            Order::Rescue => book.choice("搜救队友 · 食物×1", command),
            _ => book.choice(order.label(), command),
        }
    }
}

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    if !g.active(i) {
        return;
    }
    if let Some(j) = (0..SEATS).find(|&j| j != i && scout::flag(g, i, j).is_some()) {
        write!(s, "{} 号插旗", j + 1).unwrap();
    }
}
