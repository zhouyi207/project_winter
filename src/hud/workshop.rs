use super::{journal::Book, *};
use std::fmt::{self, Display, Write};
use winter_sim::{
    field,
    workshop::{self as shop, Command, Container, Feedback, Group, Kind},
};

fn choice(book: &mut Book, label: impl Display, command: Command) {
    book.choice(label, field::Command::Workshop(command));
}

struct Cost(shop::Cost);
impl Display for Cost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for &(kind, n) in self.0 {
            write!(f, " {}×{n}", kind.name())?;
        }
        Ok(())
    }
}

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    let group = g.workshop.group[i];
    book.line(if shop::at_bench(g.players[i].pos) {
        "工作台    使用随身材料"
    } else {
        "工作台在考察站、木屋门口"
    });
    for (tab, title) in [
        (Group::Materials, "加工与装备"),
        (Group::Care, "食物与药品"),
        (Group::Gear, "武器与陷阱"),
    ] {
        if tab == group {
            book.line(format_args!("■  {title}"));
        } else {
            choice(book, title, Command::Browse(tab));
        }
    }
    for (n, recipe) in group.recipes().iter().enumerate() {
        let result = recipe.available(g, i);
        let tag = match result {
            Ok(()) => "制作",
            Err(Feedback::Materials) => "缺料",
            Err(Feedback::Full) => "包满",
            Err(Feedback::Heat) => "需火",
            Err(Feedback::Bench) => "需工作台",
            Err(reason) => reason.text(),
        };
        let item = recipe.output.kind.name();
        let amount = recipe.output.count;
        let cost = Cost(recipe.cost);
        let label = format_args!("{item}×{amount}    {tag}   {cost}");
        if result.is_ok() {
            choice(book, label, Command::Make(group, n as u8));
        } else {
            book.line(label);
        }
    }
}

fn take(book: &mut Book, target: Container, slots: &[Option<Stack>], label: &str) {
    for (slot, stack) in slots.iter().enumerate() {
        if let Some(s) = stack {
            choice(
                book,
                format_args!("{label}{}    取出 {} ×{}", slot + 1, s.kind.name(), s.count),
                Command::Take(target, slot as u8, *s),
            );
        } else {
            book.line(format_args!("{label}{}  空", slot + 1));
        }
    }
}

pub(super) fn storage(book: &mut Book, g: &Game, i: usize) {
    let shared = shop::chest(g, i);
    let pockets = &g.workshop.pockets[i];
    book.line(if shared.is_some() {
        "共享箱"
    } else {
        "到考察站或储物箱存取"
    });
    if let Some(chest) = shared {
        take(book, Container::Shared(chest.id), &chest.slots, "箱");
    }
    choice(book, "整理背包", Command::Sort);
    let target = shop::destination(g, i);
    match (shared, pockets, target) {
        (Some(c), Some(_), Some(Container::Pocket)) => choice(
            book,
            "存入侧袋 · 改用共享箱",
            Command::Destination(Container::Shared(c.id)),
        ),
        (Some(_), Some(_), _) => choice(
            book,
            "存入共享箱 · 改用侧袋",
            Command::Destination(Container::Pocket),
        ),
        (_, _, Some(Container::Pocket)) => book.line("存入侧袋"),
        (_, _, Some(_)) => book.line("存入共享箱"),
        _ => book.line("暂无可用容器"),
    }
    for (slot, stack) in g.players[i].pack.iter().enumerate() {
        let label = if slot == EQUIPPED as usize {
            "手持"
        } else {
            "随身"
        };
        match (stack, target) {
            (Some(s), Some(dest)) => choice(
                book,
                format_args!("{label}  存 {} ×{}", s.kind.name(), s.count),
                Command::Stow(dest, slot as u8, *s),
            ),
            (Some(s), None) => book.line(format_args!("{label}  {} ×{}", s.kind.name(), s.count)),
            _ => book.line(format_args!("{label}  空")),
        }
    }
    if let Some(slots) = pockets {
        take(book, Container::Pocket, slots, "侧袋");
    } else {
        book.line("扩容背包可加 3 格");
    }
}

pub(super) fn build(book: &mut Book, g: &Game, i: usize) {
    let count = g.workshop.buildings.iter().flatten().count();
    book.line(format_args!("营地 {count}/{}    面朝空地搭建", shop::LIMIT));
    for kind in Kind::ALL {
        let effect = match kind {
            Kind::Tent => "圈内保温",
            Kind::Windbreak => "墙后避风",
            Kind::Barricade => "拦截行人",
            Kind::TorchStand => "夜间照明",
            Kind::Sign => "面向指路",
            Kind::Chest => "八格共享",
            Kind::Bridge => "防裂冰加速",
        };
        choice(
            book,
            format_args!("{}    {effect}   {}", kind.name(), Cost(kind.cost())),
            Command::Build(kind),
        );
    }
    book.line("冰面便桥不能替代机场断桥");
    book.line("拆除不返还材料");
    for b in shop::nearby(g, i) {
        let name = b.site.kind.name();
        if b.seconds == 0 {
            choice(
                book,
                format_args!("拆除 {name} {} 号 · 常驻", b.id),
                Command::Dismantle(b.id),
            );
        } else {
            choice(
                book,
                format_args!("拆除 {name} {} 号 · {} 秒", b.id, b.seconds),
                Command::Dismantle(b.id),
            );
        }
    }
}

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    let p = g.players[i].pos;
    if let Some(note) = g.workshop.message(i) {
        s.push_str(note);
    } else if shop::on_bridge(g, p) {
        s.push_str("便桥 · 防裂冰");
    } else if let Some(direction) = shop::sign(g, p) {
        write!(s, "路标 · {direction}").unwrap();
    } else if shop::sheltered(g, p) {
        s.push_str("避风保温");
    }
}
