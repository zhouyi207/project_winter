use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::fmt::Write;
use winter_controls::Key;
use winter_sim::{evac, explore, fronts, scout};

const SCALE: f32 = 4.;
const MAP: Vec2 = vec2(EDGE.x * 2. * SCALE, EDGE.y * 2. * SCALE);

pub(super) fn coastline() -> Image {
    let width = (2. * EDGE.x) as u32;
    let height = (2. * EDGE.y) as u32;
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for z in 0..height {
        for x in 0..width {
            let pos = vec2(x as f32 + 0.5, z as f32 + 0.5) - EDGE;
            let rgba = if island::walkable(pos) {
                [55, 85, 96, 0]
            } else {
                [18, 43, 60, 0]
            };
            pixels.extend(rgba);
        }
    }
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    )
}

// Preserve the seeded coastline's RGB. A cell reveal flips just its alpha;
// comparing rows also handles observer changes and a rematch in the same room.
fn reveal(image: &mut Image, old: &mut [u32; scout::ROWS], new: &[u32; scout::ROWS]) {
    let pixels = image.data.as_mut().unwrap();
    let width = EDGE.x as usize * 2;
    let tile = scout::TILE as usize;
    for (y, (&before, &after)) in old.iter().zip(new).enumerate() {
        let mut changes = before ^ after;
        while changes != 0 {
            let x = changes.trailing_zeros() as usize;
            changes &= changes - 1;
            let alpha = if after & (1 << x) != 0 { 255 } else { 0 };
            for row in 0..tile {
                let first = ((y * tile + row) * width + x * tile) * 4;
                for pixel in pixels[first..first + tile * 4].chunks_exact_mut(4) {
                    pixel[3] = alpha;
                }
            }
        }
    }
    *old = *new;
}

#[derive(Component, Clone, Copy)]
pub(super) enum Pin {
    Sector,
    Place(Vec2),
    Supply(usize),
    Relay(usize),
    Site(Site),
    Car,
    Actor(usize),
    Flag(usize),
    Distress(usize),
    Objective,
    Incident,
}

fn on_map(p: Vec2, side: f32) -> Node {
    let xy = (p * SCALE + (MAP - Vec2::splat(side)) * 0.5).round();
    rect(xy.x, xy.y, side, side)
}

#[derive(Component, Clone, Copy)]
pub(super) enum Guide {
    Sector,
    Objective,
    Incident,
    Clock,
    Weather,
    Route(Route),
    Site(Site),
    Towers,
}

fn mark(site: Site) -> &'static str {
    match site {
        Site::Generator => "电",
        Site::Radio => "台",
        Site::Bridge => "桥",
        Site::Plane => "机",
        Site::Boat => "船",
    }
}

fn guide(ui: &mut ChildSpawnerCommands, k: &Kit, prefs: &Settings, spy: bool) {
    ui.spawn(k.plate(rect(40., 28., MAP.x, 72.)))
        .with_children(|bar| {
            bar.spawn(k.heading(20., 17., "雪岛地图", 25., WHITE));
            bar.spawn(k.label(
                148.,
                9.,
                format!("{} 插旗  ·  附近或同频可见", prefs.binding_label(Key::Mark)),
                17.,
                AMBER,
            ));
            bar.spawn((Guide::Sector, k.label(148., 38., "", 16., ICE)));
        });
    ui.spawn(k.plate(rect(824., 28., 416., 72.)))
        .with_children(|bar| {
            bar.spawn(k.icon(20., 12., 20., Glyph::Clock, ICE));
            bar.spawn((Guide::Clock, k.label(52., 7., "", 18., WHITE)));
            bar.spawn((Guide::Weather, k.label(20., 37., "", 16., ICE)));
        });
    ui.spawn(k.plate(rect(824., 112., 416., MAP.y)))
        .with_children(|panel| {
            panel.spawn(k.heading(22., 16., "撤离路线", 24., WHITE));
            if spy {
                panel.spawn(k.label(284., 22., "阻止撤离", 16., AMBER));
            }
            for (route, y) in mission::ROUTES.into_iter().zip([75., 265., 429.]) {
                panel.spawn(block(22., y - 14., 372., 1., RULE));
                panel.spawn(k.label(22., y, route.name(), 20., AMBER));
                panel.spawn((Guide::Route(route), k.label(126., y + 2., "", 16., ICE)));
            }
            for (site, y) in Site::ALL.into_iter().zip([116., 182., 306., 339., 470.]) {
                panel
                    .spawn(tile(middle(rect(22., y, 24., 24.)), BLUE, 6.))
                    .with_child(k.text(mark(site), 15., INK));
                panel.spawn((Guide::Site(site), k.label(57., y, "", 16., WHITE)));
            }
            panel.spawn(k.icon(22., 150., 23., Glyph::Signal, ICE));
            panel.spawn((Guide::Towers, k.label(57., 149., "", 16., WHITE)));
            panel
                .spawn(tile(middle(rect(22., 215., 24., 24.)), ICE, 6.))
                .with_child(k.text("车", 15., INK));
            panel.spawn(k.label(
                57.,
                215.,
                if spy {
                    "断电可阻止登乘"
                } else {
                    "信号送达后乘车"
                },
                16.,
                WHITE,
            ));
            panel.spawn(k.label(
                22.,
                375.,
                if spy {
                    "飞机修好后可破坏"
                } else {
                    "暴风雪停航"
                },
                16.,
                ICE,
            ));
            panel.spawn(k.label(
                22.,
                510.,
                if spy {
                    "断电不影响船只"
                } else {
                    "西岸码头登船"
                },
                16.,
                ICE,
            ));
        });
    ui.spawn(k.plate(rect(40., 700., MAP.x, 72.)))
        .with_children(|bar| {
            bar.spawn(block(22., 19., 9., 9., AMBER));
            bar.spawn(k.label(41., 11., "补给箱", 16., WHITE));
            bar.spawn(k.icon(122., 13., 21., Glyph::Shelter, BLUE));
            bar.spawn(k.label(150., 11., "暖屋", 16., WHITE));
            bar.spawn(k.icon(222., 13., 21., Glyph::Fish, WHITE));
            bar.spawn(k.label(250., 11., "冰钓点", 16., WHITE));
            bar.spawn(k.label(337., 11., "站：考察站     A / B / C：信号塔", 16., WHITE));
            bar.spawn(k.label(
                21.,
                39.,
                "金框  所在大区      彩点  队友      淡点  上次通联      救  求救信标",
                16.,
                ICE,
            ));
        });
    ui.spawn(k.plate(rect(824., 700., 416., 72.)))
        .with_children(|bar| {
            let action = if spy {
                format!("按住 {} 破坏设施", prefs.binding_label(Key::Sabotage))
            } else {
                format!("按住 {} 交料或登乘", prefs.binding_label(Key::Interact))
            };
            bar.spawn(k.label(20., 22., action, 17., AMBER));
        });
}

pub(super) fn show(ui: &mut ChildSpawnerCommands, k: &Kit, d: &Desk, prefs: &Settings, spy: bool) {
    let land = island::map();
    screens::shade(ui);
    guide(ui, k, prefs, spy);
    ui.spawn((
        rect(40., 112., MAP.x, MAP.y),
        BackgroundColor(INK),
        ImageNode::new(k.chart.clone()),
    ))
    .with_children(|map| {
        let grid = Color::srgba(0.63, 0.84, 0.95, 0.12);
        for n in 1..8 {
            map.spawn(block(n as f32 * MAP.x / 8., 0., 1., MAP.y, grid));
        }
        for n in 1..6 {
            map.spawn(block(0., n as f32 * MAP.y / 6., MAP.x, 1., grid));
        }
        for (n, letter) in ["A", "B", "C", "D", "E", "F", "G", "H"]
            .into_iter()
            .enumerate()
        {
            map.spawn(k.label((n as f32 + 0.45) * MAP.x / 8., 3., letter, 14., ICE));
        }
        for n in 0..6 {
            map.spawn(k.label(
                6.,
                (n as f32 + 0.41) * MAP.y / 6.,
                (n + 1).to_string(),
                14.,
                ICE,
            ));
        }
        map.spawn((
            Pin::Sector,
            Node {
                border: UiRect::all(px(2)),
                ..on_map(Vec2::ZERO, 24. * SCALE)
            },
            BorderColor::all(AMBER.with_alpha(0.9)),
            BackgroundColor(AMBER.with_alpha(0.08)),
        ));
        let gate = island::bridge_gate();
        let corner = MAP * 0.5 + gate.min * SCALE;
        let size_px = gate.size() * SCALE;
        map.spawn((
            Pin::Site(Site::Bridge),
            rect(corner.x, corner.y, size_px.x, size_px.y),
            BackgroundColor(BLUE),
        ));
        for (n, pos) in land.shelters().enumerate() {
            map.spawn((Pin::Place(pos), tile(middle(on_map(pos, 20.)), INK, 4.)))
                .with_children(|hut| {
                    hut.spawn((size(18., 18.), k.image(Glyph::Shelter, BLUE)));
                    let name = explore::landmark(n);
                    hut.spawn(k.label(
                        10. - name.chars().count() as f32 * 6.5,
                        19.,
                        name,
                        13.,
                        ICE,
                    ));
                });
        }
        for pond in land.ponds {
            map.spawn((Pin::Place(pond), tile(middle(on_map(pond, 23.)), INK, 12.)))
                .with_child((size(20., 20.), k.image(Glyph::Fish, WHITE)));
        }
        for (i, &p) in land.boxes.iter().enumerate() {
            map.spawn((Pin::Supply(i), tile(on_map(p, 8.), AMBER, 2.)));
        }
        map.spawn((Pin::Place(BASE), tile(middle(on_map(BASE, 24.)), INK, 5.)))
            .with_child(k.text("站", 15., WHITE));
        map.spawn((Pin::Car, tile(middle(on_map(land.car, 24.)), ICE, 6.)))
            .with_child(k.text("车", 15., INK));
        for site in Site::ALL {
            map.spawn((
                Pin::Site(site),
                tile(middle(on_map(site.position(), 24.)), BLUE, 6.),
            ))
            .with_child(k.text(mark(site), 15., INK));
        }
        for (i, &p) in land.towers.iter().enumerate() {
            map.spawn((Pin::Relay(i), tile(middle(on_map(p, 25.)), ICE, 6.)))
                .with_child(k.text(LETTERS[i], 17., INK));
        }
        for (pin, field, tint) in [
            (Pin::Objective, Guide::Objective, MINT),
            (Pin::Incident, Guide::Incident, AMBER),
        ] {
            map.spawn((pin, tile(on_map(Vec2::ZERO, 9.), tint, 2.)))
                .with_child((field, k.label(13., -6., "", 15., tint)));
        }
        for i in 0..SEATS {
            let color = swatch(d.suits[i]);
            map.spawn((
                Pin::Flag(i),
                tile(middle(on_map(Vec2::ZERO, 20.)), color, 3.),
            ))
            .with_child(k.text("旗", 14., INK));
            map.spawn((
                Pin::Actor(i),
                Node {
                    border: UiRect::all(px(2)),
                    border_radius: BorderRadius::MAX,
                    ..on_map(Vec2::ZERO, 13.)
                },
                BorderColor::all(INK),
                BackgroundColor(color),
            ));
        }
        for i in 0..SEATS {
            map.spawn((
                Pin::Distress(i),
                tile(middle(on_map(Vec2::ZERO, 22.)), RED, 5.),
            ))
            .with_child(k.text("救", 15., INK));
        }
    });
}

pub(super) fn markers(
    game: Res<Game>,
    desk: Res<Desk>,
    kit: Res<Kit>,
    mut images: ResMut<Assets<Image>>,
    mut rows: Local<[u32; scout::ROWS]>,
    mut pins: Query<(&Pin, &mut Node, &mut BackgroundColor)>,
    mut labels: Query<(&Guide, &mut Text, &mut TextColor)>,
    mut scratch: Local<String>,
) {
    if !desk.map_open {
        return;
    }
    let me = evac::watch(&game, desk.me);
    let outside = !game.indoors(me);
    let known = game.scout.rows(me);
    if *rows != *known
        && let Some(mut image) = images.get_mut(&kit.chart)
    {
        reveal(&mut image, &mut rows, known);
    }
    let discovered = |p| game.discovered(me, p);
    let cell = ((game.players[me].pos + EDGE) / 24.)
        .floor()
        .clamp(Vec2::ZERO, vec2(7., 5.));
    let goal = if outside {
        mission::marker(&game, me)
    } else {
        None
    };
    let objective = goal.filter(|&(p, _)| discovered(p));
    let incident = fronts::marker(&game)
        .filter(|&(p, _)| outside && discovered(p) && fronts::tracked(&game, me).is_none());
    let s = &mut *scratch;
    for (&field, mut text, mut color) in &mut labels {
        s.clear();
        let tint = match field {
            Guide::Sector => {
                if outside {
                    write!(s, "{}{}", (b'A' + cell.x as u8) as char, 1 + cell.y as u8).unwrap();
                    if let Some((point, label)) = goal {
                        write!(
                            s,
                            "    {}",
                            mission::destination(point - game.players[me].pos, label)
                        )
                        .unwrap();
                    }
                    if game.storm() || fronts::interference(&game) {
                        s.push_str("  ·  无线电定位受阻");
                    }
                } else {
                    s.push_str("室内  ·  暂停定位");
                }
                ICE
            }
            Guide::Objective => {
                if let Some((_, name)) = objective {
                    s.push_str(name);
                }
                MINT
            }
            Guide::Incident => {
                if let Some((_, name)) = incident {
                    s.push_str(name);
                }
                AMBER
            }
            Guide::Clock => {
                mission::clock(s, &game);
                WHITE
            }
            Guide::Weather if outside => mission::forecast(s, &game),
            Guide::Weather => {
                s.push_str("室内仅显示总用料");
                ICE
            }
            Guide::Route(route)
                if outside
                    && mission::project(&game, route).is_some()
                    && mission::fault(&game, route).is_none()
                    && !fronts::leaking(&game, route) =>
            {
                s.push_str("待维修");
                AMBER
            }
            Guide::Route(route) => mission::summary(s, &game, route, outside),
            Guide::Towers => {
                if outside {
                    s.push_str("两塔供电  ·  电池");
                    for (n, letter) in LETTERS.into_iter().enumerate() {
                        if discovered(island::map().towers[n]) {
                            write!(s, "  {letter} {}/{CAPACITY}", game.power[n]).unwrap();
                        } else {
                            write!(s, "  {letter} ?").unwrap();
                        }
                    }
                } else {
                    write!(s, "任选两座信号塔  ·  每座动力电池×{CAPACITY}").unwrap();
                }
                WHITE
            }
            Guide::Site(site) => {
                s.push_str(site.name());
                let known = outside && discovered(site.position());
                if known && game.fault[site as usize] > 0. {
                    write!(s, "  ·  故障 {:.0} 秒", game.fault[site as usize].ceil()).unwrap();
                    RED
                } else if known && game.built(site) {
                    s.push_str(if site == Site::Radio {
                        "  ·  已启动"
                    } else {
                        "  ·  已修好"
                    });
                    MINT
                } else {
                    if site == Site::Radio {
                        s.push_str("  ·  电站、双塔供电后发报");
                    } else if known {
                        s.push_str("  ·  还缺");
                        mission::materials(s, game.remaining(site));
                    } else {
                        s.push_str("  ·  共需");
                        mission::materials(s, site.cost().iter().copied());
                    }
                    WHITE
                }
            }
        };
        if text.0 != *s {
            text.0.clone_from(s);
        }
        color.set_if_neq(TextColor(tint));
    }
    let land = island::map();
    for (&pin, mut node, mut color) in &mut pins {
        let marker = match pin {
            // The current 24 m sector is public to this observer; do not
            // reveal a precise player pin or unmask unexplored landmarks.
            Pin::Sector => outside.then_some(((cell + Vec2::splat(0.5)) * 24. - EDGE, 24. * SCALE)),
            Pin::Place(p) => Some((p, 0.)),
            Pin::Supply(i) => {
                let p = land.boxes[i];
                let empty_here = p.distance_squared(game.players[me].pos) <= 25.
                    && game.loot[i].refill(&game) > 0.;
                (outside && game.scout.found_box(me, i) && !empty_here).then_some((p, 0.))
            }
            Pin::Relay(i) => {
                let tint = if !outside {
                    ICE
                } else if game.lock[i] > 0. {
                    RED
                } else if game.powered(i) {
                    MINT
                } else if game.power[i] == 1 {
                    AMBER
                } else {
                    ICE
                };
                color.set_if_neq(BackgroundColor(tint));
                Some((land.towers[i], 0.))
            }
            Pin::Site(site) => {
                color.set_if_neq(BackgroundColor(
                    if outside && game.fault[site as usize] > 0. {
                        RED
                    } else if outside && game.built(site) {
                        MINT
                    } else {
                        BLUE
                    },
                ));
                Some((site.position(), 0.))
            }
            Pin::Car => {
                color.set_if_neq(BackgroundColor(
                    if outside && game.escape_ready(Route::Car) {
                        MINT
                    } else {
                        ICE
                    },
                ));
                Some((land.car, 0.))
            }
            Pin::Actor(i) if i == me => None,
            Pin::Actor(i) if game.visible_to(me, i) => {
                let other = &game.players[i];
                color.set_if_neq(BackgroundColor(if other.hp <= 0. {
                    RED
                } else {
                    swatch(desk.suits[i])
                }));
                Some((other.pos, 13.))
            }
            Pin::Actor(i) => {
                color.set_if_neq(BackgroundColor(swatch(desk.suits[i]).with_alpha(0.45)));
                scout::last_radio(&game, me, i).map(|p| (p, 13.))
            }
            Pin::Flag(i) => scout::flag(&game, me, i).map(|p| (p, 20.)),
            Pin::Distress(i) => game.evac.calling(i).then_some((game.players[i].pos, 22.)),
            Pin::Objective => objective.map(|(p, _)| (p, 9.)),
            Pin::Incident => incident.map(|(p, _)| (p, 9.)),
        }
        .filter(|&(p, _)| matches!(pin, Pin::Sector | Pin::Distress(_)) || discovered(p));
        let display = if marker.is_some() {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != display {
            node.display = display;
        }
        let Some((p, side)) = marker else {
            continue;
        };
        if side == 0. {
            continue;
        }
        let at = on_map(p, side);
        if (node.left, node.top) != (at.left, at.top) {
            node.left = at.left;
            node.top = at.top;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_observers_re_masks_the_previous_coastline() {
        let mut chart = coastline();
        let mut old = [0; scout::ROWS];
        let mut mask = old;
        mask[0] = 1;
        reveal(&mut chart, &mut old, &mask);
        let rgba = chart.data.as_ref().unwrap();
        assert_eq!(rgba[3], 255);
        assert_eq!(rgba.last(), Some(&0));
        mask[0] = 0;
        mask[scout::ROWS - 1] = 1 << 31;
        reveal(&mut chart, &mut old, &mask);
        let rgba = chart.data.as_ref().unwrap();
        assert_eq!(rgba[3], 0);
        assert_eq!(rgba.last(), Some(&255));
    }
}
