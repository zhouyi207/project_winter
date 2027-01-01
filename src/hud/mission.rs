use super::*;
use std::fmt::Write;
use winter_sim::{evac::Trip, fronts, quest};

pub(super) const ROUTES: [Route; 3] = [Route::Car, Route::Plane, Route::Boat];

pub(super) fn clock(s: &mut String, game: &Game) {
    let t = game.minute();
    write!(s, "第 {} 天   {:02}:{:02}", game.day(), t / 60, t % 60).unwrap();
}

pub(super) fn forecast(s: &mut String, game: &Game) -> Color {
    s.push_str(game.weather().name());
    if game.storm() {
        return BLUE;
    }
    let until = game.storm_in();
    if until <= 45. {
        write!(s, "  ·  暴风雪 {} 秒后到", until.ceil() as u32).unwrap();
        AMBER
    } else if game.explore.forecast {
        write!(s, "  ·  距暴风雪 {:.0} 秒", until.ceil()).unwrap();
        WHITE
    } else {
        WHITE
    }
}

pub(super) fn materials(s: &mut impl Write, items: impl Iterator<Item = (Supply, u16)>) {
    for (item, count) in items {
        write!(s, "  {}×{count}", item.name()).unwrap();
    }
}

pub(super) fn bearing(delta: Vec2) -> &'static str {
    let turn = (delta.x.atan2(-delta.y) / std::f32::consts::FRAC_PI_4).round() as i32;
    ["北", "东北", "东", "东南", "南", "西南", "西", "西北"][turn as usize & 7]
}

pub(super) fn destination(delta: Vec2, label: &str) -> impl std::fmt::Display {
    std::fmt::from_fn(move |f| {
        let meters = delta.length();
        if meters < 1. {
            write!(f, "{label}  ·  附近")
        } else {
            write!(f, "{label}  ·  {} {:.0} 米", bearing(delta), meters)
        }
    })
}

// Follow the actual puzzle state, including assisted departures. There is
// no fuel or smoke step to advertise once a route has already been solved.
pub(super) fn project(g: &Game, route: Route) -> Option<Site> {
    if route == g.quest.motor_route()
        && !matches!(
            g.quest.motor,
            quest::Motor::Installed | quest::Motor::Carried(_)
        )
    {
        return None;
    }
    let site = match route {
        Route::Car => Site::Generator,
        Route::Plane if !g.built(Site::Bridge) => Site::Bridge,
        Route::Plane => Site::Plane,
        Route::Boat => Site::Boat,
    };
    (!g.built(site) && g.fault[site as usize] <= 0.).then_some(site)
}

pub(super) fn fault(g: &Game, route: Route) -> Option<Site> {
    let sites: &[Site] = match route {
        Route::Car => &[Site::Generator, Site::Radio],
        Route::Plane => &[Site::Plane],
        Route::Boat => &[Site::Boat],
    };
    sites
        .iter()
        .copied()
        .find(|&site| g.fault[site as usize] > 0.)
}

pub(super) fn summary(s: &mut impl Write, g: &Game, route: Route, outside: bool) -> Color {
    if !outside {
        s.write_str(match route {
            Route::Car => "发电站 · 双塔 · 电台",
            Route::Plane => "修桥后修飞机",
            Route::Boat => "西岸码头修船",
        })
        .unwrap();
        return ICE;
    }
    let trip = g.evac.trip(route);
    if matches!(trip, Trip::Departing(_) | Trip::Away(_)) {
        s.write_str("等下一班").unwrap();
        return BLUE;
    }
    if let Some(site) = fault(g, route) {
        write!(s, "{}故障", site.name()).unwrap();
        return RED;
    }
    if fronts::leaking(g, route) {
        s.write_str("漏油 · 到场关闭阀门").unwrap();
        return RED;
    }
    if let Some(site) = project(g, route) {
        if matches!(site, Site::Generator | Site::Bridge) {
            s.write_str(site.name()).unwrap();
        }
        materials(s, g.remaining(site));
        return ICE;
    }
    if let Some(objective) = quest::requirement(g, route) {
        s.write_str(objective).unwrap();
        return AMBER;
    }
    if route == Route::Plane && g.storm() {
        s.write_str("暴风雪 · 暂停起降").unwrap();
        return AMBER;
    }
    if route == Route::Car && !g.ready() {
        if g.online() < 2 {
            s.write_str("给两座塔供电").unwrap();
        } else if !g.built(Site::Radio) {
            s.write_str("回电台发报").unwrap();
        } else {
            s.write_str("电台发报中").unwrap();
        }
        return ICE;
    }
    match trip {
        Trip::Approaching(_) => {
            s.write_str("即将到站").unwrap();
            BLUE
        }
        Trip::Docked => {
            s.write_str("可登乘").unwrap();
            MINT
        }
        Trip::Boarding(_) => {
            s.write_str("即将出发").unwrap();
            MINT
        }
        Trip::Waiting => {
            s.write_str("等待调度").unwrap();
            BLUE
        }
        Trip::Departing(_) | Trip::Away(_) => unreachable!(),
    }
}

pub(super) fn marker(g: &Game, i: usize) -> Option<(Vec2, &'static str)> {
    if let Some(event) = fronts::tracked(g, i) {
        return Some((g.fronts.origin, event.name()));
    }
    quest::marker(g, i)
}

pub(super) fn advice(s: &mut String, g: &Game, i: usize, keys: &[String; 4]) -> Color {
    let [_, interact, cycle, eat] = keys;
    let p = &g.players[i];
    let route = g.quest.tracking(i);
    let inside = g.indoors(i);
    let event = fronts::tracked(g, i);
    if !inside
        && event.is_none()
        && !g.is_spy(i)
        && g.escape_ready(route)
        && matches!(g.evac.trip(route), Trip::Docked | Trip::Boarding(_))
    {
        let aboard = g.evac.passengers(route);
        if aboard > 0 {
            write!(s, "已登乘 {aboard} 人").unwrap();
        } else {
            s.push_str("可登乘");
        }
        if g.evac.rallied(route) {
            s.push_str("  ·  已召集");
        }
        return MINT;
    }
    if p.heat <= 25. && p.stance != Stance::Warming {
        write!(s, "失温  ·  靠火按 {interact}").unwrap();
        return AMBER;
    }
    if p.food <= 25. {
        if p.ration().is_some() {
            write!(s, "饥饿  ·  {eat} 进食").unwrap();
        } else {
            s.push_str("饥饿  ·  找口粮或烤肉");
        }
        return AMBER;
    }
    if p.stance == Stance::Warming {
        s.push_str("烤火回血");
        return MINT;
    }
    if p.stance == Stance::Sleeping {
        write!(s, "休息  ·  {interact} 醒来").unwrap();
        return MINT;
    }
    if p.hp <= 25. {
        if winter_sim::cabin::inside(p.pos) {
            write!(s, "重伤  ·  床铺旁按 {interact}").unwrap();
        } else {
            write!(s, "重伤  ·  火源旁按 {interact}").unwrap();
        }
        return RED;
    }
    if inside {
        if (0..2).any(|n| quest::can_read(g, i, n)) {
            write!(s, "任务页  ·  读{}密笺", g.quest.motor_site().name()).unwrap();
            return MINT;
        }
        if route == g.quest.motor_route()
            && let Some(hut) = island::hut_index(p.pos)
            && (0..2).any(|n| !g.quest.notes[n] && usize::from(g.quest.huts[n]) == hut)
        {
            s.push_str("东墙有密笺");
            return MINT;
        }
        s.push_str("室内避寒");
        return ICE;
    }
    if let Some(event) = event {
        if fronts::current(g).is_none() {
            s.push_str("预警  ");
        }
        s.push_str(event.advice());
        return BLUE;
    }
    if g.is_spy(i) {
        if g.evac.passengers(route) > 0 {
            s.push_str("已登乘者无法拦截");
        } else if g.cooldown > 0. {
            s.push_str("避开目击者");
        } else {
            s.push_str(match route {
                Route::Car => "切断电站、电台或信号塔",
                Route::Plane => "到机场破坏飞机",
                Route::Boat => "到西岸破坏船只",
            });
        }
        return AMBER;
    }
    if fault(g, route).is_some() || fronts::leaking(g, route) {
        write!(s, "按住 {interact} 抢修").unwrap();
        return AMBER;
    }
    if route == g.quest.motor_route() && g.quest.motor == quest::Motor::Buried {
        if g.quest.decoded {
            let side = if g.quest.east { "东" } else { "西" };
            write!(s, "红旗{side}侧 3 米  ·  雪铲挖掘").unwrap();
        } else if let Some(n) = g.quest.next_note(p.pos) {
            let hut = winter_sim::explore::landmark(g.quest.huts[n] as usize);
            write!(s, "{hut}南门进  ·  任务页读密笺").unwrap();
        } else {
            s.push_str("任务页  ·  解三位密码");
        }
        return AMBER;
    }
    if g.quest.carrying(i) && g.quest.motor_route() == route {
        if g.built(g.quest.motor_site()) {
            write!(s, "到{}按住 {interact} 安装", route.name()).unwrap();
        } else {
            s.push_str("先维修  ·  任务页可放下马达");
        }
        return AMBER;
    }
    if let Some(site) = project(g, route) {
        let nearby = quest::at_site(g, i, site);
        let missing = g.remaining(site).find(|&(kind, n)| p.count(kind) < n);
        if nearby && g.remaining(site).any(|(kind, _)| p.has(kind)) {
            materials(s, g.remaining(site));
            return MINT;
        }
        if missing.is_none() {
            write!(s, "去{}交料", site.name()).unwrap();
            return MINT;
        }
        let (kind, n) = missing.unwrap();
        let deficit = n - p.count(kind);
        if p.space() == 0 && !(kind.stackable() && p.has(kind)) {
            if g.remaining(site).any(|(k, _)| p.has(k)) {
                write!(s, "背包已满  ·  去{}交料", site.name()).unwrap();
            } else {
                s.push_str("背包已满  ·  拖出丢弃");
            }
            return AMBER;
        }
        write!(s, "缺{}×{deficit}  ·  ", kind.name()).unwrap();
        match kind {
            Supply::Wood if p.equipped() == Some(Supply::Axe) => {
                write!(s, "按住 {interact} 伐木").unwrap();
            }
            Supply::Wood if p.has(Supply::Axe) => {
                write!(s, "{cycle} 换斧").unwrap();
            }
            Supply::Wood => s.push_str("捡树枝或砍树"),
            Supply::Stone if p.equipped() == Some(Supply::Pickaxe) => {
                write!(s, "按住 {interact} 采石").unwrap();
            }
            Supply::Stone => s.push_str("捡碎石或敲岩石"),
            _ => write!(s, "按住 {interact} 搜箱").unwrap(),
        }
        return ICE;
    }
    if route == Route::Car && g.quest.tuned() && g.online() < 2 {
        if g.power
            .iter()
            .zip(g.lock)
            .all(|(&n, t)| n == CAPACITY || t > 0.)
        {
            s.push_str("塔已锁定  ·  先找电池");
        } else {
            write!(s, "每塔电池×2  ·  按住 {interact} 安装").unwrap();
        }
        return ICE;
    }
    if route == Route::Plane && !g.quest.synced && g.quest.aircraft_powered() {
        s.push_str(if g.quest.clamps == [0; 2] {
            "双人同时按  ·  单人锁定后换侧"
        } else {
            "去对侧同步"
        });
        return AMBER;
    }
    if route != Route::Car && route != g.quest.motor_route() && !g.quest.fueled {
        if p.has(Supply::Fuel) {
            write!(s, "按住 {interact} 加油").unwrap();
        } else {
            s.push_str("炼燃料  ·  木材×2 浆果×1");
        }
        return AMBER;
    }
    summary(s, g, route, true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use winter_sim::departure::{Cargo, Departure};

    #[test]
    fn critical_health_prioritizes_recovery_over_harvesting_and_changes_by_location() {
        let mut g = Game::lobby();
        Departure::default().begin(&mut g, None, 7397);
        let keys = ["M", "E", "T", "R"].map(String::from);
        let mut line = String::new();
        g.players[0].hp = 20.;
        assert_eq!(advice(&mut line, &g, 0, &keys), RED);
        assert!(line.contains("火源") && line.contains("E"));
        line.clear();
        g.players[0].pos = BASE;
        advice(&mut line, &g, 0, &keys);
        assert!(line.contains("床铺"));
        line.clear();
        g.players[0].stance = Stance::Sleeping;
        advice(&mut line, &g, 0, &keys);
        assert!(line.contains("醒来"));
    }

    #[test]
    fn training_guides_the_player_from_starter_gear_to_delivery_not_an_already_solved_puzzle() {
        let mut g = Game::lobby();
        let keys = ["M", "F", "T", "R"].map(String::from);
        let trip = Departure {
            route: Route::Boat,
            assisted: true,
            cargo: Cargo::Rescue,
            ..default()
        };
        trip.begin(&mut g, None, 7397);
        let mut line = String::new();
        summary(&mut line, &g, Route::Boat, true);
        assert!(line.contains("木材×6") && line.contains("电池×1"));
        assert!(!line.contains("加油") && !line.contains("密笺"));
        line.clear();
        advice(&mut line, &g, 0, &keys);
        assert!(line.contains("木材×4") && line.contains("T 换斧"));
        g.players[0].pack[3].as_mut().unwrap().count = 6;
        line.clear();
        advice(&mut line, &g, 0, &keys);
        assert!(line.contains("交料") && !line.contains("换斧"));
    }
}
