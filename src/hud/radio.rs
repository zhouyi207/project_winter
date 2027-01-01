use super::*;
use crate::radio::{Action as Tune, Contact, Filter, Radio, Room, Section, Tab};

const ROWS: usize = 5;

pub(super) fn show(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    section: Section,
    radio: &Radio,
    desk: &Desk,
    game: &Game,
) {
    match section {
        Section::Friends => friends(ui, k, radio, desk, game),
        Section::Browse | Section::Quick => {
            browse(ui, k, radio, section == Section::Quick, desk.mode)
        }
    }
}

fn pager(ui: &mut ChildSpawnerCommands, k: &Kit, radio: &Radio, count: usize, right: f32) -> usize {
    let pages = count.div_ceil(ROWS).max(1);
    let page = radio.page.min(pages - 1);
    if !radio.notice.is_empty() {
        if !radio.typing() {
            ui.spawn(k.label(36., 563., radio.notice, 17., AMBER));
        }
    } else if radio.scanning && count > 0 {
        ui.spawn(k.label(36., 563., "搜索局域网中", 16., ICE));
    }
    if pages > 1 {
        let x = right - 272.;
        if page > 0 {
            ui.spawn(k.tab(
                rect(x, 550., 90., 46.),
                Menu::Radio(Tune::Page(page - 1)),
                "上一页",
                false,
            ));
        }
        ui.spawn(middle(rect(x + 92., 550., 88., 46.)))
            .with_child(k.text(format!("{} / {pages}", page + 1), 17., ICE));
        if page + 1 < pages {
            ui.spawn(k.tab(
                rect(x + 182., 550., 90., 46.),
                Menu::Radio(Tune::Page(page + 1)),
                "下一页",
                false,
            ));
        }
    }
    page * ROWS
}

fn room_status(ui: &mut ChildSpawnerCommands, k: &Kit, room: Room, x: f32, y: f32) {
    let (status, color) = if room.started {
        ("对局中", ICE)
    } else if room.open() {
        ("招募中", MINT)
    } else {
        ("已满", ICE)
    };
    ui.spawn(k.label(x, y, format!("房间  {}", room.code), 18., WHITE));
    ui.spawn(k.label(
        x,
        y + 31.,
        format!("{} / {SEATS} 人    {status}", room.players),
        16.,
        color,
    ));
}

fn browse(ui: &mut ChildSpawnerCommands, k: &Kit, radio: &Radio, quick: bool, mode: Mode) {
    let rooms = radio.rooms(quick);
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|ui| {
            ui.spawn(k.heading(
                34.,
                24.,
                if quick {
                    "快速加入"
                } else {
                    "局域网房间"
                },
                34.,
                WHITE,
            ));
            if !rooms.is_empty() {
                ui.spawn(k.label(245., 40., format!("{} 间", rooms.len()), 17., ICE));
            }
            ui.spawn(k.tab(
                rect(620., 26., 108., 48.),
                Menu::Radio(Tune::Refresh),
                "刷新",
                false,
            ));
            if quick {
                ui.spawn(k.label(36., 107., "优先加入人数最多的空闲房间", 18., ICE));
                ui.spawn(k.tab(
                    rect(445., 26., 164., 48.),
                    Menu::Open(Panel::Radio(Section::Browse)),
                    "浏览房间",
                    false,
                ));
            } else {
                let filter = match radio.filter {
                    Filter::All => "全部房间",
                    Filter::Open => "可加入",
                    Filter::Saved => "通讯录房主",
                };
                ui.spawn(k.button(
                    rect(36., 96., 190., 46.),
                    Menu::Radio(Tune::Filter),
                    filter,
                    false,
                ));
                ui.spawn(k.button(
                    rect(238., 96., 180., 46.),
                    Menu::Radio(Tune::Sort),
                    if radio.busy_first {
                        "按人数排序"
                    } else {
                        "按房间号排序"
                    },
                    false,
                ));
            }
            if rooms.is_empty() {
                let (title, hint) = if radio.scanning {
                    ("搜索房间中", "和房主连接同一局域网")
                } else if quick || radio.filter == Filter::Open {
                    ("暂无可加入的房间", "开房后刷新")
                } else if radio.filter == Filter::Saved {
                    ("通讯录里无人开房", "切换到全部房间，或先保存联系人")
                } else {
                    ("未找到房间", "检查局域网，或用房主 IP 直连")
                };
                ui.spawn(k.heading(36., 247., title, 30., WHITE));
                ui.spawn(k.label(36., 309., hint, 18., ICE));
                let (to, text) = if mode == Mode::Solo {
                    (Panel::Host, "创建房间")
                } else {
                    (Panel::Room, "返回房间")
                };
                ui.spawn(k.button(
                    rect(36., 378., 198., 56.),
                    Menu::Open(to),
                    text,
                    !radio.typing(),
                ));
            } else {
                ui.spawn((
                    Initial,
                    k.button(
                        rect(558., 94., 170., 50.),
                        Menu::Radio(Tune::Quick),
                        "快速加入",
                        !radio.typing(),
                    ),
                ));
            }
            let start = pager(ui, k, radio, rooms.len(), 728.);
            for (i, &(host, room)) in rooms.iter().skip(start).take(ROWS).enumerate() {
                let y = 173. + i as f32 * 74.;
                ui.spawn(k.label(36., y, host.name(), 20., WHITE));
                ui.spawn(k.label(36., y + 31., host.address_label(), 16., ICE));
                room_status(ui, k, room, 310., y);
                let (cmd, label) = if radio.saved(host) {
                    (Tune::Remove(host), "移出通讯录")
                } else {
                    (Tune::Save(host), "存入通讯录")
                };
                ui.spawn(k.tab(
                    rect(480., y + 4., 125., 46.),
                    Menu::Radio(cmd),
                    label,
                    false,
                ));
                if room.open()
                    && let Some(addr) = host.addr()
                {
                    ui.spawn(k.button(
                        rect(618., y + 4., 110., 46.),
                        Menu::Radio(Tune::Join(addr)),
                        "加入",
                        false,
                    ));
                }
            }
            direct(ui, k, radio);
        });
}

fn direct(ui: &mut ChildSpawnerCommands, k: &Kit, radio: &Radio) {
    ui.spawn(k.art(rect(786., 32., 348., 174.), 1));
    ui.spawn(k.heading(786., 226., "直接加入", 27., WHITE));
    ui.spawn(k.label(788., 275., "六位房间号仅限已发现的房间", 17., ICE));
    let entry = match radio.input() {
        None => "输入 IP 或房间号".to_owned(),
        Some(value) if value.len() > 24 => format!("…{}|", &value[value.len() - 24..]),
        Some(value) => format!("{value}|"),
    };
    ui.spawn(k.button(
        rect(786., 321., 348., 54.),
        Menu::Radio(Tune::Edit),
        &entry,
        false,
    ));
    if radio.typing() {
        if radio.notice.is_empty() {
            ui.spawn(k.label(788., 390., "回车加入    Esc 取消", 17., ICE));
        } else {
            ui.spawn(k.label(788., 390., radio.notice, 17., AMBER));
        }
        ui.spawn(k.tab(
            rect(786., 435., 108., 50.),
            Menu::Radio(Tune::Clear),
            "清空",
            false,
        ));
        ui.spawn(k.button(
            rect(906., 435., 228., 50.),
            Menu::Radio(Tune::Submit),
            "加入",
            true,
        ));
    } else {
        let port = crate::session::PORT;
        ui.spawn(k.label(
            788.,
            418.,
            format!("房主 IP 如 192.168.1.8    默认端口 {port}"),
            16.,
            ICE,
        ));
    }
    ui.spawn(k.button(
        rect(786., 500., 348., 48.),
        Menu::Open(Panel::Radio(Section::Friends)),
        "好友与邀请",
        false,
    ));
    ui.spawn(k.label(788., 564., "仅在可信局域网联机", 16., ICE));
}

const TABS: [(Tab, &str); 6] = [
    (Tab::Online, "附近队员"),
    (Tab::Saved, "通讯录"),
    (Tab::Requests, "好友申请"),
    (Tab::Invites, "房间邀请"),
    (Tab::Recent, "最近加入"),
    (Tab::Blocked, "屏蔽名单"),
];

fn friends(ui: &mut ChildSpawnerCommands, k: &Kit, radio: &Radio, desk: &Desk, game: &Game) {
    let contacts = radio.contacts(radio.tab);
    let count = contacts.clone().count();
    ui.spawn(k.plate(rect(56., 106., 1168., 620.)))
        .with_children(|ui| {
            ui.spawn(k.heading(34., 24., "好友", 34., WHITE));
            ui.spawn(k.label(
                162.,
                38.,
                format!("呼号   {}", radio.callsign()),
                18.,
                WHITE,
            ));
            ui.spawn(k.label(420., 40., "仅用可信局域网，核对呼号和地址", 16., ICE));
            if desk.mode == Mode::Solo {
                ui.spawn(k.button(
                    rect(854., 26., 144., 48.),
                    Menu::Open(Panel::Host),
                    "创建房间",
                    false,
                ));
            } else if let Some(code) = radio.code() {
                ui.spawn(k.label(835., 38., format!("房间号  {code}"), 19., MINT));
            }
            ui.spawn(k.tab(
                rect(1024., 26., 110., 48.),
                Menu::Radio(Tune::Refresh),
                "刷新",
                false,
            ));

            for (i, (tab, name)) in TABS.into_iter().enumerate() {
                let pending = if matches!(tab, Tab::Requests | Tab::Invites) {
                    if radio.tab == tab {
                        count
                    } else {
                        radio.contacts(tab).count()
                    }
                } else {
                    0
                };
                let label;
                let name = if pending > 0 {
                    label = format!("{name}  {pending}");
                    label.as_str()
                } else {
                    name
                };
                ui.spawn(k.tab(
                    rect(34. + i as f32 * 186., 94., 170., 48.),
                    Menu::Radio(Tune::Tab(tab)),
                    name,
                    tab == radio.tab,
                ));
            }

            if count == 0 {
                empty_contacts(ui, k, radio);
            }
            let start = pager(ui, k, radio, count, 1134.);
            ui.spawn(k.label(352., 563., "通讯录仅存本机，呼号未认证", 16., ICE));
            let invite = desk.mode == Mode::Host
                && desk.room_addr.is_some_and(|a| a.is_ipv4())
                && game.humans.iter().any(|&v| !v);
            for (i, contact) in contacts.skip(start).take(ROWS).enumerate() {
                contact_row(ui, k, radio, contact, invite, 173. + i as f32 * 74.);
            }
        });
}

fn empty_contacts(ui: &mut ChildSpawnerCommands, k: &Kit, radio: &Radio) {
    let (title, hint) = match radio.tab {
        Tab::Online => (
            if radio.scanning {
                "搜索队员中"
            } else {
                "附近暂无队员"
            },
            "让队友在同一局域网打开好友页或开房",
        ),
        Tab::Saved => ("通讯录为空", "保存附近队员，或接受好友申请"),
        Tab::Requests => ("暂无好友申请", "可向附近队员申请"),
        Tab::Invites => ("暂无邀请", "保持好友页打开以接收邀请"),
        Tab::Recent => ("暂无记录", "加入后自动保存房主地址"),
        Tab::Blocked => ("屏蔽名单为空", "被屏蔽的队员不会出现在列表中"),
    };
    ui.spawn(k.art(rect(36., 201., 488., 268.), 1));
    ui.spawn(k.heading(596., 229., title, 30., WHITE));
    ui.spawn(k.label(598., 298., hint, 18., ICE));
    let (cmd, label) = if radio.tab == Tab::Online {
        (Menu::Open(Panel::Radio(Section::Browse)), "查找房间")
    } else {
        (Menu::Radio(Tune::Tab(Tab::Online)), "附近队员")
    };
    ui.spawn(k.button(rect(598., 375., 196., 54.), cmd, label, true));
}

fn contact_row(
    ui: &mut ChildSpawnerCommands,
    k: &Kit,
    radio: &Radio,
    contact: Contact,
    invite: bool,
    y: f32,
) {
    let peer = radio.peer(contact);
    let live = peer.map_or(contact, |p| p.contact);
    let room = peer.and_then(|p| p.room);
    let blocked = radio.tab == Tab::Blocked;
    ui.spawn(k.label(36., y, live.name(), 20., WHITE));
    let address = live.address_label();
    let size = text_size(&address, 426., 16.);
    ui.spawn(k.label(36., y + 31., address, size, ICE));
    if let Some(room) = room {
        room_status(ui, k, room, 492., y);
    } else {
        let (status, color) = if blocked {
            ("已屏蔽", ICE)
        } else if peer.is_some() {
            ("在线", MINT)
        } else {
            ("未发现", ICE)
        };
        ui.spawn(k.label(492., y + 15., status, 17., color));
    }
    let mut x = 1134.;
    let mut button = |cmd, label: &str, action| {
        x -= 104.;
        let node = rect(x, y + 4., 104., 46.);
        if action {
            ui.spawn(k.button(node, Menu::Radio(cmd), label, false));
        } else {
            ui.spawn(k.tab(node, Menu::Radio(cmd), label, false));
        }
        x -= 8.;
    };
    if blocked {
        button(Tune::Unblock(contact), "解除屏蔽", true);
        return;
    }
    match radio.tab {
        Tab::Requests => {
            button(Tune::Accept(live), "接受", true);
            button(Tune::Dismiss(live), "忽略", false);
        }
        Tab::Invites => {
            if room.is_some_and(Room::open)
                && let Some(addr) = live.addr()
            {
                button(Tune::Join(addr), "加入", true);
            }
            button(Tune::Decline(live), "忽略", false);
        }
        _ => {
            if invite && peer.is_some() {
                button(Tune::Invite(live), "邀请", true);
            } else if let Some(addr) = live.addr()
                && room.is_none_or(Room::open)
            {
                button(
                    Tune::Join(addr),
                    if peer.is_some() { "加入" } else { "直连" },
                    true,
                );
            }
            let saved = radio.saved(live);
            if radio.tab == Tab::Recent {
                button(Tune::Forget(contact), "清除记录", false);
            } else if saved {
                button(Tune::Remove(live), "移出通讯录", false);
            } else if let Some(p) = peer {
                button(
                    Tune::Request(live),
                    if p.sent { "再次申请" } else { "加好友" },
                    false,
                );
            }
            if !saved {
                button(Tune::Save(live), "存入通讯录", false);
            }
        }
    }
    button(Tune::Block(live), "屏蔽", false);
}
