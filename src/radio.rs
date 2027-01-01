//! The directory is opt-in. It never supplies TCP state or accepts a match on
//! behalf of a player; the session owns the final connection and handshake.
mod beacon;

use crate::{
    menu::{Desk, Menu, Mode, Panel, options::Draft},
    session::PORT,
};
use bevy::{input::keyboard::KeyboardInput, prelude::*};
use serde::{Deserialize, Serialize};
use std::{
    net::{IpAddr, SocketAddr},
    time::{Duration, Instant},
};
use winter_controls::{ActionState, Key, archive::Archive};
use winter_sim::game::{Game, Phase, SEATS};

use beacon::{Beacon, Signal};

const LIMIT: usize = 64;
const RECENT: usize = 16;
const EXPIRY: Duration = Duration::from_secs(7);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    Browse,
    Quick,
    Friends,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Online,
    Saved,
    Requests,
    Invites,
    Recent,
    Blocked,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Filter {
    #[default]
    All,
    Open,
    Saved,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    Refresh,
    Filter,
    Sort,
    Page(usize),
    Tab(Tab),
    Edit,
    Clear,
    Submit,
    Quick,
    Join(SocketAddr),
    Save(Contact),
    Remove(Contact),
    Forget(Contact),
    Block(Contact),
    Unblock(Contact),
    Request(Contact),
    Accept(Contact),
    Dismiss(Contact),
    Invite(Contact),
    Decline(Contact),
}

/// A callsign is a local bookmark, not a verified account. A direct connection
/// without a beacon is remembered by TCP endpoint until its host is discovered.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Contact {
    id: u64,
    // Only simultaneous instances sharing this machine's profile need a suffix.
    sibling: Option<u64>,
    // Port zero denotes a nearby player with no TCP room.
    address: SocketAddr,
}

fn callsign(id: u64) -> String {
    let names = [
        "白桦", "寒松", "流冰", "雪线", "北辰", "云岭", "林海", "远峰",
    ];
    format!(
        "{} {:04}",
        names[(id / 10000) as usize % names.len()],
        id % 10000
    )
}

impl Contact {
    fn direct(addr: SocketAddr) -> Self {
        Self {
            id: 0,
            sibling: None,
            address: addr,
        }
    }

    pub(crate) fn name(self) -> String {
        if self.id == 0 {
            "直连房主".into()
        } else {
            callsign(self.id)
        }
    }

    pub(crate) fn addr(self) -> Option<SocketAddr> {
        (self.address.port() != 0).then_some(self.address)
    }

    pub(crate) fn address_label(self) -> String {
        match self.addr() {
            Some(addr) => addr.to_string(),
            None => self.address.ip().to_string(),
        }
    }

    fn matches(self, other: Self) -> bool {
        if self.id != 0 && other.id != 0 {
            self.id == other.id && self.sibling == other.sibling
        } else {
            self.address == other.address
        }
    }
}

#[derive(Default, Clone, PartialEq, Serialize, Deserialize)]
struct Book {
    id: u64,
    saved: Vec<Contact>,
    blocked: Vec<Contact>,
    recent: Vec<Contact>,
}

impl Book {
    fn blocked(&self, contact: Contact) -> bool {
        self.blocked.iter().any(|c| c.matches(contact))
    }

    fn remember(&mut self, contact: Contact) {
        self.recent.retain(|c| !c.matches(contact));
        self.recent.insert(0, contact);
        self.recent.truncate(RECENT);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Room {
    pub(crate) code: u32,
    port: u16,
    pub(crate) players: u8,
    pub(crate) started: bool,
}

impl Room {
    pub(crate) fn open(self) -> bool {
        !self.started && usize::from(self.players) < SEATS
    }
}

pub(crate) struct Peer {
    pub(crate) contact: Contact,
    pub(crate) room: Option<Room>,
    pub(crate) sent: bool,
    pub(crate) request: bool,
    pub(crate) invited: bool,
    endpoint: SocketAddr,
    seen: Instant,
}

#[derive(Resource)]
pub(crate) struct Radio {
    book: Book,
    archive: Archive<Book>,
    name: String,
    host: Option<(SocketAddr, u32)>,
    peers: Vec<Peer>,
    input: Option<String>,
    pub(crate) tab: Tab,
    pub(crate) filter: Filter,
    pub(crate) busy_first: bool,
    pub(crate) page: usize,
    pub(crate) notice: &'static str,
    pub(crate) scanning: bool,
}

pub(crate) fn plugin(app: &mut App) {
    let (mut archive, mut book) = Archive::<Book>::open("radio.ron");
    if book.id == 0 {
        book.id = fastrand::u64(1..);
        archive.save(&book);
    }
    book.saved.truncate(LIMIT);
    book.blocked.truncate(LIMIT);
    book.recent.truncate(RECENT);
    app.insert_resource(Radio {
        name: callsign(book.id),
        book,
        archive,
        host: None,
        peers: Vec::new(),
        input: None,
        tab: default(),
        filter: default(),
        busy_first: true,
        page: 0,
        notice: "",
        scanning: false,
    })
    .add_systems(
        Update,
        update
            .after(crate::hud::navigate)
            .before(crate::session::update),
    );
}

impl Radio {
    pub(crate) fn announce(&mut self, addr: Option<SocketAddr>) {
        if self.host.map(|h| h.0) != addr {
            self.host = addr.map(|addr| (addr, fastrand::u32(100000..1000000)));
        }
    }

    pub(crate) fn callsign(&self) -> &str {
        &self.name
    }

    pub(crate) fn code(&self) -> Option<u32> {
        self.host.filter(|h| h.0.is_ipv4()).map(|h| h.1)
    }

    pub(crate) fn typing(&self) -> bool {
        self.input.is_some()
    }

    pub(crate) fn input(&self) -> Option<&str> {
        self.input.as_deref()
    }

    pub(crate) fn saved(&self, contact: Contact) -> bool {
        self.book.saved.iter().any(|c| c.matches(contact))
    }

    pub(crate) fn peer(&self, contact: Contact) -> Option<&Peer> {
        self.peers.iter().find(|p| p.contact.matches(contact))
    }

    pub(crate) fn contacts(&self, tab: Tab) -> impl Iterator<Item = Contact> + Clone {
        let list = match tab {
            Tab::Saved => self.book.saved.as_slice(),
            Tab::Recent => self.book.recent.as_slice(),
            Tab::Blocked => self.book.blocked.as_slice(),
            _ => &[],
        };
        list.iter()
            .copied()
            .chain(self.peers.iter().filter_map(move |p| match tab {
                Tab::Online => Some(p.contact),
                Tab::Requests if p.request => Some(p.contact),
                Tab::Invites if p.invited => Some(p.contact),
                _ => None,
            }))
    }

    pub(crate) fn rooms(&self, quick: bool) -> Vec<(Contact, Room)> {
        let mut rows: Vec<_> = self
            .peers
            .iter()
            .filter_map(|p| {
                let room = p.room?;
                let show = if quick {
                    room.open()
                } else {
                    match self.filter {
                        Filter::All => true,
                        Filter::Open => room.open(),
                        Filter::Saved => self.saved(p.contact),
                    }
                };
                show.then_some((p.contact, room))
            })
            .collect();
        rows.sort_unstable_by_key(|(c, r)| {
            (
                !r.open(),
                if self.busy_first || quick {
                    u8::MAX - r.players
                } else {
                    0
                },
                r.code,
                c.id,
            )
        });
        rows
    }

    fn save(&mut self, contact: Contact) {
        if !self.saved(contact) {
            self.book.saved.push(contact);
            self.archive.save(&self.book);
        }
    }

    fn join(&mut self, addr: SocketAddr) -> Option<Menu> {
        if self.book.blocked(Contact::direct(addr)) {
            self.notice = "已屏蔽此房主，请先解除屏蔽";
            return None;
        }
        self.input = None;
        Some(Menu::Join(addr))
    }

    fn command(&mut self, action: Action, net: &mut Beacon) -> Option<Menu> {
        use Action::*;
        self.notice = "";
        if !matches!(action, Submit | Clear | Edit) {
            self.input = None;
        }
        match action {
            Refresh => net.refresh(self),
            Filter => {
                self.filter = match self.filter {
                    self::Filter::All => self::Filter::Open,
                    self::Filter::Open => self::Filter::Saved,
                    self::Filter::Saved => self::Filter::All,
                };
                self.page = 0;
            }
            Sort => {
                self.busy_first = !self.busy_first;
                self.page = 0;
            }
            Page(page) => self.page = page,
            Tab(tab) => {
                self.tab = tab;
                self.page = 0;
            }
            Edit => {
                self.input.get_or_insert_with(String::new);
            }
            Clear => self.input = Some(String::new()),
            Submit => match resolve(self.input.as_deref().unwrap_or_default(), &self.peers) {
                Ok(addr) => return self.join(addr),
                Err(message) => self.notice = message,
            },
            Quick => {
                let first = self
                    .peers
                    .iter()
                    .filter_map(|p| {
                        let room = p.room.filter(|r| r.open())?;
                        Some((
                            u8::MAX - room.players,
                            room.code,
                            p.contact.id,
                            p.contact.addr()?,
                        ))
                    })
                    .min();
                if let Some((_, _, _, addr)) = first {
                    return self.join(addr);
                }
                self.notice = "暂时没有可加入的房间";
            }
            Join(addr) => return self.join(addr),
            Save(c) | Accept(c) => {
                if !self.saved(c) && self.book.saved.len() == LIMIT {
                    self.notice = "通讯录已满，请先移除联系人";
                    return None;
                }
                self.save(c);
                self.notice = "已存入本机通讯录";
                if action == Accept(c)
                    && let Some(p) = self.peers.iter_mut().find(|p| p.contact.matches(c))
                {
                    p.request = false;
                    if !net.send(p.endpoint, Signal::Accepted) {
                        self.notice = "已保存，未能通知对方";
                    }
                }
            }
            Remove(c) | Block(c) | Forget(c) | Unblock(c) => {
                if action == Block(c) {
                    if self.book.blocked.len() == LIMIT {
                        self.notice = "屏蔽名单已满";
                        return None;
                    }
                    self.peers.retain(|p| !p.contact.matches(c));
                    self.book.blocked.push(c);
                }
                if matches!(action, Remove(_) | Block(_)) {
                    self.book.saved.retain(|old| !old.matches(c));
                }
                if matches!(action, Forget(_) | Block(_)) {
                    self.book.recent.retain(|old| !old.matches(c));
                }
                if action == Unblock(c) {
                    self.book.blocked.retain(|old| !old.matches(c));
                }
                self.archive.save(&self.book);
            }
            Request(c) | Invite(c) | Dismiss(c) | Decline(c) => {
                let Some(p) = self.peers.iter_mut().find(|p| p.contact.matches(c)) else {
                    self.notice = "对方已离线";
                    return None;
                };
                if action == Decline(c) {
                    p.invited = false;
                } else if action == Dismiss(c) {
                    p.request = false;
                    net.send(p.endpoint, Signal::Dismissed);
                } else if action == Request(c) {
                    p.sent = net.send(p.endpoint, Signal::Request);
                    self.notice = if p.sent {
                        "已发出好友申请"
                    } else {
                        "未能发送申请"
                    };
                } else {
                    self.notice = if net.send(p.endpoint, Signal::Invite) {
                        "已发出房间邀请"
                    } else {
                        "未能发送邀请，请检查房间状态"
                    };
                }
            }
        }
        None
    }
}

fn resolve(text: &str, peers: &[Peer]) -> Result<SocketAddr, &'static str> {
    if text.len() == 6 && text.bytes().all(|b| b.is_ascii_digit()) {
        let code = text.parse::<u32>().map_err(|_| "房间号无效")?;
        let mut found = peers
            .iter()
            .filter(|p| p.room.is_some_and(|r| r.code == code));
        let host = found.next().ok_or("未发现此房间号，请刷新或输入 IP")?;
        if found.next().is_some() {
            return Err("房间号重复，请按地址加入");
        }
        if !host.room.is_some_and(Room::open) {
            return Err("该房间已满或对局已开始");
        }
        return host.contact.addr().ok_or("房间地址无效");
    }
    text.parse::<SocketAddr>()
        .or_else(|_| text.parse::<IpAddr>().map(|ip| SocketAddr::new(ip, PORT)))
        .ok()
        .filter(|addr| {
            addr.port() != 0
                && !addr.ip().is_unspecified()
                && !addr.ip().is_multicast()
                && !matches!(addr.ip(), IpAddr::V4(ip) if ip.is_broadcast())
        })
        .ok_or("请输入有效 IP、IP:端口或六位房间号")
}

fn update(
    mut radio: ResMut<Radio>,
    mut net: Local<Beacon>,
    mut desk: ResMut<Desk>,
    game: Res<Game>,
    draft: Option<Res<Draft>>,
    keys: Single<&ActionState<Key>>,
    mut input: MessageReader<KeyboardInput>,
) {
    let section = match desk.panel {
        Panel::Radio(section) if game.phase == Phase::Lobby => Some(section),
        _ => None,
    };
    net.poll(&mut radio, section, &desk, &game);
    if section.is_none() || draft.is_some() || desk.dialog.is_some() {
        input.clear();
        if radio.typing() {
            radio.input = None;
        }
        return;
    }
    if let Some(Menu::Radio(action)) = desk.click {
        input.clear();
        desk.editing = true;
        desk.click = radio.command(action, &mut net);
        return;
    }
    if !radio.typing() {
        input.clear();
        return;
    }
    desk.editing = true;
    if keys.just_pressed(&Key::Back) || desk.click.is_some() {
        radio.input = None;
        radio.notice = "";
        if desk.click == Some(Menu::Back) {
            desk.click = None;
        }
        input.clear();
        return;
    }
    for event in input.read().filter(|e| e.state.is_pressed()) {
        match event.key_code {
            KeyCode::Escape => {
                radio.input = None;
                radio.notice = "";
                break;
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                desk.click = radio.command(Action::Submit, &mut net);
                break;
            }
            KeyCode::Backspace => {
                if let Some(text) = &mut radio.input {
                    text.pop();
                }
            }
            _ => {
                let Some(text) = &event.text else { continue };
                if let Some(addr) = &mut radio.input {
                    addr.extend(
                        text.chars()
                            .filter(|c| c.is_ascii_hexdigit() || ".:[]%".contains(*c))
                            .take(64 - addr.len()),
                    );
                }
            }
        }
        radio.notice = "";
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_address_or_unambiguous_open_room_only() {
        let addr = SocketAddr::from(([127, 0, 0, 1], PORT));
        let mut peers = Vec::new();
        assert_eq!(resolve("127.0.0.1", &peers), Ok(addr));
        assert_eq!(
            resolve("[::1]:51000", &peers),
            Ok("[::1]:51000".parse().unwrap())
        );
        for bad in [
            "127.0.0.1:0",
            "0.0.0.0",
            "255.255.255.255",
            "123456",
            "localhost",
        ] {
            assert!(resolve(bad, &peers).is_err());
        }
        let peer = |players: u8| Peer {
            contact: Contact::direct(addr),
            room: Some(Room {
                code: 123456,
                port: PORT,
                players,
                started: false,
            }),
            sent: false,
            request: false,
            invited: false,
            endpoint: addr,
            seen: Instant::now(),
        };
        peers.push(peer(1));
        assert_eq!(resolve("123456", &peers), Ok(addr));
        peers.push(peer(SEATS as u8));
        assert!(resolve("123456", &peers).is_err());
        peers.remove(0);
        assert!(resolve("123456", &peers).is_err());
    }

    #[test]
    fn a_recent_host_that_moves_is_not_duplicated() {
        let mut book = Book::default();
        let mut host = Contact::direct(([192, 168, 1, 4], PORT).into());
        book.remember(host);
        host.id = 23;
        book.remember(host);
        host.address.set_port(50000);
        book.remember(host);
        assert!(book.recent == [host]);
        for n in 1..=RECENT {
            book.remember(Contact::direct(([10, 0, 0, n as u8], PORT).into()));
        }
        assert!(!book.recent.contains(&host));
    }
}
