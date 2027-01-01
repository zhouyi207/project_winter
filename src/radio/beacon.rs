use super::*;
use std::{
    io,
    net::{Ipv4Addr, UdpSocket},
};

// Separate receive channels let a browser and a host coexist on one machine.
// Extra instances use an ephemeral reply port, never a range of probes.
const BEACON: u16 = 47633;
const DIRECTORY: u16 = 47634;
const MAGIC: &[u8] = b"WINTER-LAN\x03";
const INTERVAL: Duration = Duration::from_secs(2);
const MAX_PACKET: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Signal {
    Probe,
    Present,
    Request,
    Accepted,
    Dismissed,
    Invite,
}

// Fixed fields only. No strings, collections, world state or credentials.
#[derive(Clone, Copy, Serialize, Deserialize)]
struct Packet {
    id: u64,
    instance: u64,
    binding: Ipv4Addr,
    room: Option<Room>,
    signal: Signal,
}

impl Packet {
    fn decode(bytes: &[u8], from: SocketAddr) -> Option<Self> {
        let IpAddr::V4(ip) = from.ip() else {
            return None;
        };
        if !(ip.is_private() || ip.is_loopback() || ip.is_link_local())
            || from.port() == 0
            || bytes.len() > MAX_PACKET
        {
            return None;
        }
        let (packet, rest) = postcard::take_from_bytes::<Self>(bytes.strip_prefix(MAGIC)?).ok()?;
        if !rest.is_empty() || packet.id == 0 || packet.instance == 0 {
            return None;
        }
        // The UDP source determines the TCP host, not a supplied redirect.
        if !packet.binding.is_unspecified() && packet.binding != ip {
            return None;
        }
        if let Some(r) = packet.room
            && (!(100000..1000000).contains(&r.code)
                || r.port == 0
                || !(1..=SEATS).contains(&usize::from(r.players)))
        {
            return None;
        }
        Some(packet)
    }

    fn send(self, socket: &UdpSocket, target: SocketAddr) -> bool {
        if self.binding.is_loopback() && !target.ip().is_loopback() {
            return false;
        }
        let mut bytes = [0; MAX_PACKET];
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        let Ok(payload) = postcard::to_slice(&self, &mut bytes[MAGIC.len()..]) else {
            return false;
        };
        let len = MAGIC.len() + payload.len();
        socket.send_to(&bytes[..len], target).is_ok()
    }
}

fn bind(port: u16) -> io::Result<UdpSocket> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, port))?;
    socket.set_nonblocking(true)?;
    socket.set_broadcast(true)?;
    socket.set_ttl(1)?;
    Ok(socket)
}

pub(super) struct Beacon {
    socket: Option<UdpSocket>,
    packet: Packet,
    next: Instant,
    scan_end: Instant,
    section: Option<Section>,
    connected: Option<SocketAddr>,
}

impl Default for Beacon {
    fn default() -> Self {
        Self {
            socket: None,
            packet: Packet {
                id: 0,
                instance: fastrand::u64(1..),
                binding: Ipv4Addr::UNSPECIFIED,
                room: None,
                signal: Signal::Present,
            },
            next: Instant::now(),
            scan_end: Instant::now(),
            section: None,
            connected: None,
        }
    }
}

impl Beacon {
    pub(super) fn send(&self, to: SocketAddr, signal: Signal) -> bool {
        if signal == Signal::Invite && !self.packet.room.is_some_and(Room::open) {
            return false;
        }
        self.socket.as_ref().is_some_and(|socket| {
            Packet {
                signal,
                ..self.packet
            }
            .send(socket, to)
        })
    }

    pub(super) fn refresh(&mut self, radio: &mut Radio) {
        self.next = Instant::now();
        self.scan_end = self.next + Duration::from_secs(1);
        radio.scanning = true;
        radio.page = 0;
        radio.notice = "";
    }

    pub(super) fn poll(
        &mut self,
        radio: &mut ResMut<Radio>,
        section: Option<Section>,
        desk: &Desk,
        game: &Game,
    ) {
        let guest = desk.room_addr.filter(|_| desk.mode == Mode::Guest);
        if self.connected != guest {
            self.connected = guest;
            if let Some(addr) = guest {
                let contact = radio
                    .peer(Contact::direct(addr))
                    .map_or(Contact::direct(addr), |p| p.contact);
                if !radio.book.blocked(contact) {
                    let r = &mut **radio;
                    r.book.remember(contact);
                    r.archive.save(&r.book);
                }
            }
        }
        if self.section != section {
            self.section = section;
            if section.is_some() {
                self.refresh(radio);
            }
        }
        let host = radio
            .host
            .filter(|(addr, _)| desk.mode == Mode::Host && addr.is_ipv4());
        if section.is_none() && host.is_none() {
            self.socket = None;
            self.packet.room = None;
            if !radio.peers.is_empty() {
                radio.peers.clear();
            }
            return;
        }
        let now = Instant::now();
        let room = host.map(|(addr, code)| Room {
            code,
            port: addr.port(),
            players: game.humans.iter().filter(|&&human| human).count() as u8,
            started: game.phase != Phase::Lobby,
        });
        if room != self.packet.room {
            if room.is_some() != self.packet.room.is_some() {
                self.socket = None;
            }
            self.next = now;
            self.packet.room = room;
        }
        self.packet.id = radio.book.id;
        self.packet.binding = match host.map(|h| h.0.ip()) {
            Some(IpAddr::V4(ip)) => ip,
            _ => Ipv4Addr::UNSPECIFIED,
        };
        if radio.scanning && now >= self.scan_end {
            radio.scanning = false;
        }
        if now >= self.next {
            self.next = now + INTERVAL;
            if radio
                .peers
                .iter()
                .any(|p| now.duration_since(p.seen) >= EXPIRY)
            {
                radio.peers.retain(|p| now.duration_since(p.seen) < EXPIRY);
            }
            let port = if host.is_some() { BEACON } else { DIRECTORY };
            if self.socket.is_none() {
                self.socket = bind(port)
                    .or_else(|e| match e.kind() {
                        io::ErrorKind::AddrInUse => bind(0),
                        _ => Err(e),
                    })
                    .ok();
            }
            let Some(socket) = &self.socket else {
                if radio.notice != "无法打开局域网电台，请使用直连" {
                    radio.notice = "无法打开局域网电台，请使用直连";
                }
                return;
            };
            for ip in [Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST] {
                if section.is_some() {
                    let probe = Packet {
                        signal: Signal::Probe,
                        ..self.packet
                    };
                    probe.send(socket, (ip, BEACON).into());
                    probe.send(socket, (ip, DIRECTORY).into());
                } else {
                    self.packet.send(socket, (ip, DIRECTORY).into());
                }
            }
        }
        let Some(socket) = &self.socket else { return };
        let mut bytes = [0; MAX_PACKET + 1];
        // A flooded socket must not starve input or the simulation.
        for _ in 0..32 {
            let Ok((size, from)) = socket.recv_from(&mut bytes) else {
                break;
            };
            let Some(packet) = Packet::decode(&bytes[..size], from) else {
                continue;
            };
            if packet.instance == self.packet.instance
                || (self.packet.binding.is_loopback() && !from.ip().is_loopback())
            {
                continue;
            }
            if packet.signal == Signal::Probe {
                self.packet.send(socket, from);
            }
            if section.is_none()
                && !matches!(
                    packet.signal,
                    Signal::Request | Signal::Accepted | Signal::Dismissed
                )
            {
                continue;
            }
            // Only visible state invalidates the page; an unchanged heartbeat
            // updates its expiry without rewriting the entire UI every 2 s.
            if radio.bypass_change_detection().hear(packet, from, now) {
                radio.set_changed();
            }
        }
    }
}

impl Radio {
    fn hear(&mut self, packet: Packet, from: SocketAddr, now: Instant) -> bool {
        // Two processes can share the same configuration file on loopback.
        let contact = Contact {
            id: packet.id,
            sibling: (packet.id == self.book.id).then_some(packet.instance),
            address: SocketAddr::new(from.ip(), packet.room.map_or(0, |r| r.port)),
        };
        if self.book.blocked(contact) {
            return false;
        }
        let changed;
        let peer = if let Some(peer) = self.peers.iter_mut().find(|p| p.contact.matches(contact)) {
            if peer.endpoint.ip().is_loopback() && !from.ip().is_loopback() {
                return false;
            }
            if peer.room.map(|r| r.code) != packet.room.map(|r| r.code) {
                peer.invited = false;
            }
            changed = peer.contact != contact || peer.room != packet.room;
            peer.seen = now;
            peer.endpoint = from;
            peer.contact = contact;
            peer.room = packet.room;
            peer
        } else {
            if self.peers.len() >= LIMIT {
                return false;
            }
            changed = true;
            self.peers.push(Peer {
                contact,
                room: packet.room,
                endpoint: from,
                seen: now,
                sent: false,
                request: false,
                invited: false,
            });
            self.peers.last_mut().unwrap()
        };
        match packet.signal {
            Signal::Request if !peer.request => {
                peer.request = true;
                true
            }
            Signal::Invite if !peer.invited && peer.room.is_some_and(Room::open) => {
                peer.invited = true;
                true
            }
            Signal::Accepted | Signal::Dismissed if peer.sent => {
                peer.sent = false;
                if packet.signal == Signal::Dismissed {
                    self.notice = "对方已婉拒申请";
                } else if self.book.saved.len() == LIMIT {
                    self.notice = "申请已通过，但通讯录已满";
                } else {
                    self.save(contact);
                    self.notice = "申请已通过，已存入通讯录";
                }
                true
            }
            _ => changed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unrelated_truncated_or_redirected_beacons_are_not_rooms() {
        let source = SocketAddr::from(([192, 168, 1, 2], BEACON));
        let mut packet = Packet {
            id: u64::MAX,
            instance: u64::MAX - 1,
            binding: Ipv4Addr::UNSPECIFIED,
            room: Some(Room {
                code: 999999,
                port: u16::MAX,
                players: 3,
                started: false,
            }),
            signal: Signal::Present,
        };
        let encode = |p: &Packet| {
            let mut bytes = MAGIC.to_vec();
            bytes.extend(postcard::to_stdvec(p).unwrap());
            bytes
        };
        let mut bytes = encode(&packet);
        assert_eq!(
            Packet::decode(&bytes, source).unwrap().room.unwrap().code,
            999999
        );
        for end in 0..bytes.len() {
            assert!(Packet::decode(&bytes[..end], source).is_none());
        }
        bytes[0] ^= 1;
        assert!(Packet::decode(&bytes, source).is_none());
        bytes[0] ^= 1;
        bytes.push(0);
        assert!(Packet::decode(&bytes, source).is_none());
        packet.binding = Ipv4Addr::LOCALHOST;
        assert!(Packet::decode(&encode(&packet), source).is_none());
        packet.binding = Ipv4Addr::UNSPECIFIED;
        packet.room.as_mut().unwrap().players = 5;
        assert!(Packet::decode(&encode(&packet), source).is_none());
    }
}
