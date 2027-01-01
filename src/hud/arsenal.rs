use super::{journal::Book, *};
use std::fmt::Write;
use winter_sim::{
    arsenal::{self, Command},
    field,
};

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    let p = &g.players[i];
    let kit = &g.arsenal.kits[i];
    let hand = p.equipped().filter(|kind| kind.weapon());
    let name = hand.map_or("徒手", Supply::name);
    book.line(format_args!("{name} · 伤害 {} · 小心误伤", g.damage(hand)));
    if let Some(kind) = hand {
        book.line(format_args!(
            "同类耐久 {}/{} · 废料 ×{}",
            kit.durability(kind),
            arsenal::USES,
            p.count(Supply::Scrap)
        ));
        if kit.durability(kind) < arsenal::USES {
            book.choice(
                "修复 · 废料 ×1",
                field::Command::Arsenal(Command::Repair(kind)),
            );
        }
    }
    if let Some(kind) = hand
        && let Some(spec) = arsenal::ranged(kind)
    {
        book.line(format_args!(
            "射程 {} 米 · {} ×{}",
            spec.range,
            spec.ammo.name(),
            p.count(spec.ammo)
        ));
        book.line(format_args!(
            "可射 {}/{} · 空仓自动装填",
            kit.ready(kind, p),
            spec.capacity
        ));
        if kit.reloading.is_some() {
            book.line("装填中");
        } else if spec.capacity > 1
            && kit.ready(kind, p) < u16::from(spec.capacity).min(p.count(spec.ammo))
        {
            book.choice("提前装填", field::Command::Arsenal(Command::Reload(kind)));
        }
    }
    let keys = book.keys;
    book.line(format_args!("左键或 {} 攻击 · 长按重击", keys.attack));
    book.line("弓 · 松开发射 · 体力 16");
    book.line(format_args!("长按 {} 投斧、矛或石头", keys.throw));
    book.line(format_args!("长按 {} 正面格挡 · 耗体力", keys.guard));
    book.line("陷阱 · 前方布设，1 秒后生效");
    book.line("毒饵引兽 · 夹、雷、毒不分敌我");
    book.line(format_args!("长按 {} 拆除或脱困", keys.interact));
    let c = &kit.conditions;
    for (label, ticks, care) in [
        ("流血", c.bleeding, "绷带"),
        ("中毒", c.poison, "解毒剂"),
        ("骨折", c.fracture, "夹板或睡眠"),
        ("冻伤", c.frostbite, "烤火或热食"),
        ("疲劳", c.fatigue, "坐下、睡眠或烤火"),
        ("湿透", c.wet, "烤火或睡眠"),
    ] {
        if ticks > 0 {
            book.line(format_args!(
                "{label}  {:.0}秒 · {care}",
                (ticks as f32 * TICK).ceil()
            ));
        }
    }
}

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    let kit = &g.arsenal.kits[i];
    let p = &g.players[i];
    let c = &kit.conditions;
    if c.caught > 0 {
        s.push_str("捕兽夹 · 受困");
    } else if kit.guarding {
        s.push_str("格挡");
    } else if let Some(text) = kit.notice() {
        s.push_str(text);
    } else if c.poison > 0 {
        s.push_str("中毒 · 解毒剂");
    } else if c.bleeding > 0 {
        s.push_str("流血 · 绷带");
    } else if let Some(e) = g
        .arsenal
        .sounds
        .iter()
        .flatten()
        .filter(|e| e.kind == Supply::Alarm)
        .max_by_key(|e| e.ticks)
    {
        let d = e.pos - p.pos;
        write!(
            s,
            "警报 · {}{:.0}米 {}{:.0}米",
            if d.x >= 0. { "东" } else { "西" },
            d.x.abs(),
            if d.y >= 0. { "南" } else { "北" },
            d.y.abs()
        )
        .unwrap();
    } else if let Some(kind) = p.equipped()
        && kit.durability(kind) == 0
    {
        s.push_str("武器损坏 · 废料 ×1");
    } else if c.fracture > 0 {
        s.push_str("骨折 · 夹板");
    } else if c.wet > 0 {
        s.push_str("湿透 · 烤火");
    } else if c.frostbite > 0 {
        s.push_str("冻伤 · 热食");
    } else if c.fatigue > 0 {
        s.push_str("疲劳 · 休息");
    }
}
