use super::{journal::Book, *};
use std::fmt::{self, Write};
use winter_sim::{
    evac::{self, Command, ROUTES, Trip},
    field,
};

struct Schedule<'a>(&'a Game, Route);

impl fmt::Display for Schedule<'_> {
    fn fmt(&self, s: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self(g, route) = *self;
        let trip = g.evac.trip(route);
        let label = route.name();
        if route == Route::Plane
            && g.storm()
            && matches!(
                trip,
                Trip::Approaching(_) | Trip::Docked | Trip::Boarding(_)
            )
        {
            return s.write_str("飞机 · 暴风雪停航");
        }
        match trip {
            Trip::Waiting => write!(s, "{label} · 待命"),
            Trip::Approaching(_) => write!(s, "{label} · 即将到站"),
            Trip::Docked if !g.escape_ready(route) => write!(s, "{label} · 暂停登乘"),
            Trip::Docked if g.evac.rallied(route) => write!(s, "{label} · 集合中"),
            Trip::Docked => write!(s, "{label} · 可登乘"),
            Trip::Boarding(_) => write!(s, "{label} · 已登乘 {} 人", g.evac.passengers(route)),
            Trip::Departing(_) => write!(s, "{label} · 已出发"),
            Trip::Away(_) => write!(s, "{label} · 返程中"),
        }
    }
}

pub(super) fn status(s: &mut String, g: &Game, i: usize) {
    alert(s, g, i);
}

pub(super) fn alert(s: &mut String, g: &Game, i: usize) -> Option<f32> {
    if g.players[i].rescue > 0. {
        let state = if g.evac.calling(i) {
            "已发送求救"
        } else {
            "队伍页可求救"
        };
        s.push_str(state);
        return None;
    }
    if g.active(i)
        && let Some(j) = (0..SEATS).filter(|&j| g.evac.calling(j)).min_by_key(|&j| {
            g.players[i]
                .pos
                .distance_squared(g.players[j].pos)
                .to_bits()
        })
    {
        let delta = g.players[j].pos - g.players[i].pos;
        let aid = if g.players[i].ration().is_some() {
            "靠近救助"
        } else {
            "需食物"
        };
        write!(
            s,
            "{} 号{} · {aid}",
            j + 1,
            mission::destination(delta, "求救")
        )
        .unwrap();
        return None;
    }
    if let Some(route) = g.evac.passenger(i) {
        write!(s, "{}", Schedule(g, route)).unwrap();
        return g.evac.time_left(route);
    }
    let viewer = evac::watch(g, i);
    if viewer != i {
        let state = if g.evac.records[i].escaped {
            "已脱险"
        } else {
            "已遇难"
        };
        write!(s, "{state} · 观战 {} 号", viewer + 1).unwrap();
        return None;
    }
    // The compass already carries the tracked departure, including its arc.
    let tracked = (g.active(i) && !g.indoors(i) && winter_sim::fronts::tracked(g, i).is_none())
        .then(|| g.quest.tracking(i));
    let route = ROUTES
        .into_iter()
        .filter(|&r| Some(r) != tracked && g.evac.trip(r) != Trip::Waiting)
        .min_by_key(|&r| {
            let dist = g.players[i].pos.distance_squared(r.position());
            let priority = if dist < 10. * 10. {
                0
            } else {
                match g.evac.trip(r) {
                    Trip::Boarding(_) => 1,
                    Trip::Approaching(_) | Trip::Departing(_) => 2,
                    Trip::Docked => 3,
                    _ => 4,
                }
            };
            (priority, dist as u32)
        })?;
    write!(s, "{}", Schedule(g, route)).unwrap();
    g.evac.time_left(route)
}

pub(super) fn page(book: &mut Book, g: &Game, i: usize) {
    book.line("救援班次");
    for route in ROUTES {
        book.timed(Schedule(g, route), g.evac.time_left(route));
        if evac::can_rally(g, i, route) {
            book.choice(
                format_args!("召集队友 · {}等候 45 秒", route.name()),
                field::Command::Evac(Command::Rally(route)),
            );
        } else if g.evac.trip(route) == Trip::Waiting {
            book.line(match route {
                Route::Car => "电站供电 · 双塔发报",
                Route::Boat => "西岸修船 · 无需电网",
                Route::Plane => "修桥、修飞机 · 暴雪停航",
            });
        }
    }
    let row = &g.evac.records[i];
    if g.is_spy(i) {
        book.line("你不能登乘或召集队友");
        book.line("破坏可拦截，已登乘者不受影响");
        book.line(format_args!("破坏 {} 次 · 当心目击者", row.breaches));
    } else {
        book.line("首人登乘后等 18 秒 · 到齐即走");
        book.line("登乘前可召集一次");
    }
    book.line(format_args!(
        "在场 {} 分 {} 秒 · 行进 {:.0} 米",
        row.seconds() / 60,
        row.seconds() % 60,
        row.meters
    ));
    book.line(format_args!(
        "开箱 {} 次 · 交付 {} 件",
        row.crates, row.materials
    ));
    book.line(format_args!(
        "救起 {} 人次 · 倒下 {} 次",
        row.rescues, row.falls
    ));
    book.line(format_args!(
        "损失生命 {:.0} · 维修 {} 次",
        row.lost_hp, row.repairs
    ));
    book.line("乘员名册");
    for (j, row) in g.evac.records.iter().enumerate() {
        if let Some(route) = row.route {
            book.line(format_args!(
                "{} 号 · {} · {}",
                j + 1,
                route.name(),
                if row.escaped {
                    "已脱险"
                } else {
                    "已登乘"
                }
            ));
        } else {
            book.line(format_args!("{} 号 · 未登乘", j + 1));
        }
    }
}
