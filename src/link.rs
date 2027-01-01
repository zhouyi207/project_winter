use std::{
    io::{self, ErrorKind, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    ops::Range,
    time::Duration,
};

use serde::{Serialize, de::DeserializeOwned};
use winter_sim::{crafting, island};

// The guest needs both the map and the recipe order before Startup.
const WORLD: &[u8; 4] = b"ISL4";
const PLAYING: &[u8; 4] = b"PLAY";
const FULL: &[u8; 4] = b"FULL";

#[derive(Debug)]
pub(crate) enum JoinError {
    Denied(&'static str),
    Network(io::Error),
}

impl From<io::Error> for JoinError {
    fn from(error: io::Error) -> Self {
        Self::Network(error)
    }
}

// Each frame is a big-endian u16 length followed by exactly one postcard value.
const HEADER: usize = 2;
// Include depleted terrain nodes, their drops, campfires and all crate loot.
const FRAME: usize = HEADER + 32 * 1024;
const SEND_BUFFER: usize = FRAME * 8;

pub(crate) struct Host {
    listener: TcpListener,
    // Indexed by player id. Slot zero is local and never has a stream.
    peers: [Option<Client>; 4],
}

impl Host {
    pub(crate) fn bind(addr: SocketAddr) -> io::Result<Self> {
        let listener = TcpListener::bind(addr)?;
        listener.set_nonblocking(true)?;
        Ok(Self {
            listener,
            peers: std::array::from_fn(|_| None),
        })
    }

    pub(crate) fn address(&self) -> io::Result<SocketAddr> {
        self.listener.local_addr()
    }

    pub(crate) fn accept(&mut self, in_lobby: bool) -> io::Result<Option<usize>> {
        let mut stream = match self.listener.accept() {
            Ok((stream, _)) => stream,
            Err(e) if transient(&e) => return Ok(None),
            Err(e) => return Err(e),
        };
        let seat = (1..self.peers.len()).find(|&id| self.peers[id].is_none());
        let Some(id) = seat.filter(|_| in_lobby) else {
            // Refuse before loading the island or claiming a seat. A failed
            // reply to this peer must not interrupt the host's live game.
            if stream.set_nonblocking(true).is_ok() {
                let _ = stream.write_all(if in_lobby { FULL } else { PLAYING });
            }
            return Ok(None);
        };
        let mut peer = Client::from_stream(stream)?;
        peer.tx[..4].copy_from_slice(WORLD);
        peer.pending = 0..WORLD.len();
        // Queue the greeting before the first snapshot even on short writes.
        if peer
            .send(&(island::map().seed, crafting::recipes()))
            .is_err()
        {
            return Ok(None);
        }
        self.peers[id] = Some(peer);
        Ok(Some(id))
    }

    pub(crate) fn connected(&self, id: usize) -> bool {
        self.peers.get(id).is_some_and(Option::is_some)
    }

    fn peer(&mut self, id: usize) -> io::Result<&mut Client> {
        self.peers
            .get_mut(id)
            .and_then(Option::as_mut)
            .ok_or_else(|| ErrorKind::NotConnected.into())
    }

    pub(crate) fn receive<T: DeserializeOwned>(&mut self, id: usize) -> io::Result<Option<T>> {
        self.peer(id)?.receive()
    }

    pub(crate) fn send<T: Serialize>(&mut self, id: usize, value: &T) -> io::Result<()> {
        self.peer(id)?.send(value)
    }

    pub(crate) fn disconnect(&mut self, id: usize) {
        if let Some(slot) = self.peers.get_mut(id) {
            *slot = None;
        }
    }
}

pub(crate) struct Client {
    stream: TcpStream,
    rx: Box<[u8; FRAME]>,
    filled: usize,
    tx: Box<[u8; SEND_BUFFER]>,
    pending: Range<usize>,
}

fn read_world(stream: &mut TcpStream) -> Result<u32, JoinError> {
    let mut header = [0; 4];
    stream.read_exact(&mut header)?;
    match &header {
        PLAYING => return Err(JoinError::Denied("对局已开始，请等房主返回房间")),
        FULL => return Err(JoinError::Denied("房间已满，请等空位")),
        WORLD => {}
        _ => return Err(io::Error::new(ErrorKind::InvalidData, "房主地图版本不兼容").into()),
    }
    let mut size = [0; HEADER];
    stream.read_exact(&mut size)?;
    let mut greeting = vec![0; frame_size(size)?];
    stream.read_exact(&mut greeting)?;
    let (seed, book) = decode(&greeting)?;
    crafting::select_recipes(book).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    Ok(seed)
}

fn frame_size(header: [u8; HEADER]) -> io::Result<usize> {
    let size = usize::from(u16::from_be_bytes(header));
    if size > FRAME - HEADER {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "oversized LAN frame",
        ));
    }
    Ok(size)
}

fn decode<T: DeserializeOwned>(frame: &[u8]) -> io::Result<T> {
    let (value, rest) =
        postcard::take_from_bytes(frame).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))?;
    if !rest.is_empty() {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "trailing LAN frame data",
        ));
    }
    Ok(value)
}

fn transient(error: &io::Error) -> bool {
    matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

impl Client {
    pub(crate) fn connect(addr: SocketAddr) -> Result<Self, JoinError> {
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(3))?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        let seed = read_world(&mut stream)?;
        stream.set_read_timeout(None)?;
        if !island::select_seed(seed) {
            return Err(io::Error::new(ErrorKind::InvalidData, "地图与房主不一致").into());
        }
        Ok(Self::from_stream(stream)?)
    }

    fn from_stream(stream: TcpStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        stream.set_nodelay(true)?;
        Ok(Self {
            stream,
            rx: Box::new([0; FRAME]),
            filled: 0,
            tx: Box::new([0; SEND_BUFFER]),
            pending: 0..0,
        })
    }

    pub(crate) fn send<T: Serialize>(&mut self, value: &T) -> io::Result<()> {
        // Compact only when the tail cannot hold a maximum-size frame. Fail a
        // stalled peer rather than dropping messages or growing the queue.
        if self.pending.end + FRAME > SEND_BUFFER {
            self.flush_pending()?;
            if self.pending.len() + FRAME > SEND_BUFFER {
                return Err(io::Error::new(ErrorKind::WouldBlock, "LAN send queue full"));
            }
            self.tx.copy_within(self.pending.clone(), 0);
            self.pending = 0..self.pending.len();
        }
        let start = self.pending.end;
        let frame = &mut self.tx[start..start + FRAME];
        let len = postcard::to_slice(value, &mut frame[HEADER..])
            .map_err(|e| io::Error::new(ErrorKind::InvalidInput, e))?
            .len();
        frame[..HEADER].copy_from_slice(&(len as u16).to_be_bytes());
        self.pending.end += HEADER + len;
        self.flush_pending()
    }

    fn flush_pending(&mut self) -> io::Result<()> {
        if !self.pending.is_empty() {
            match self.stream.write(&self.tx[self.pending.clone()]) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(n) => self.pending.start += n,
                Err(e) if transient(&e) => return Ok(()),
                Err(e) => return Err(e),
            }
            if self.pending.is_empty() {
                self.pending = 0..0;
            }
        }
        Ok(())
    }

    // Stop exactly at the requested boundary so the next frame stays in TCP.
    fn fill_to(&mut self, end: usize) -> io::Result<bool> {
        while self.filled < end {
            match self.stream.read(&mut self.rx[self.filled..end]) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.filled += n,
                Err(e) if transient(&e) => return Ok(false),
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }

    pub(crate) fn receive<T: DeserializeOwned>(&mut self) -> io::Result<Option<T>> {
        self.flush_pending()?;
        if !self.fill_to(HEADER)? {
            return Ok(None);
        }
        let end = HEADER + frame_size([self.rx[0], self.rx[1]])?;
        if !self.fill_to(end)? {
            return Ok(None);
        }
        let value = decode(&self.rx[HEADER..end])?;
        self.filled = 0;
        Ok(Some(value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{net::Ipv4Addr, thread, time::Instant};

    fn lobby() -> io::Result<(Host, SocketAddr)> {
        let host = Host::bind((Ipv4Addr::LOCALHOST, 0).into())?;
        let addr = host.listener.local_addr()?;
        Ok((host, addr))
    }

    fn poll<T>(mut step: impl FnMut() -> io::Result<Option<T>>) -> io::Result<T> {
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            if let Some(value) = step()? {
                return Ok(value);
            }
            assert!(Instant::now() < deadline, "loopback timed out");
            thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn fragmented_header_body_and_truncated_next_frame() -> io::Result<()> {
        let (mut host, addr) = lobby()?;
        let mut raw = TcpStream::connect(addr)?;
        let id = poll(|| host.accept(true))?;
        assert_eq!(read_world(&mut raw).unwrap(), island::map().seed);
        for (part, count) in [(&[0][..], 1), (&[3, 7][..], 3)] {
            raw.write_all(part)?;
            poll(|| {
                assert_eq!(host.receive::<[u8; 3]>(id)?, None);
                Ok((host.peer(id)?.filled == count).then_some(()))
            })?;
        }
        raw.write_all(&[8, 9, 0, 1, 10, 0, 2, 11])?;
        drop(raw);
        assert_eq!(poll(|| host.receive::<[u8; 3]>(id))?, [7, 8, 9]);
        assert_eq!(poll(|| host.receive::<u8>(id))?, 10);
        assert_eq!(
            poll(|| host.receive::<[u8; 2]>(id)).unwrap_err().kind(),
            ErrorKind::UnexpectedEof
        );
        Ok(())
    }

    #[test]
    fn rejects_oversized_and_malformed_frames() -> io::Result<()> {
        let (mut host, addr) = lobby()?;
        for frame in [&[0xff, 0xff][..], &[0, 1, 2], &[0, 2, 1, 0]] {
            let mut raw = TcpStream::connect(addr)?;
            let id = poll(|| host.accept(true))?;
            assert_eq!(read_world(&mut raw).unwrap(), island::map().seed);
            raw.write_all(frame)?;
            assert_eq!(
                poll(|| host.receive::<bool>(id)).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
            host.disconnect(id);
        }
        Ok(())
    }

    fn join(host: &mut Host, addr: SocketAddr, seat: usize) -> io::Result<Client> {
        thread::scope(|scope| {
            let guest = scope.spawn(|| Client::connect(addr));
            assert_eq!(poll(|| host.accept(true))?, seat);
            Ok(guest.join().unwrap().unwrap())
        })
    }

    #[test]
    fn a_late_round_of_unclaimed_supplies_fits_one_snapshot() -> io::Result<()> {
        use winter_sim::game::{Game, GroundItem, LOOSE_SUPPLIES, SEATS, Supply};

        let (mut host, addr) = lobby()?;
        let mut guest = join(&mut host, addr, 1)?;
        let mut game = Game::lobby();
        game.begin(2, 7397);
        game.start_if_confirmed(&[true; SEATS]);
        let map = island::map();
        game.animals[0].hp = 0;
        game.animals[1].pos += bevy::prelude::Vec2::X;
        game.fires = vec![map.car; winter_sim::game::MAX_FIRES].into();
        game.ground = (0..LOOSE_SUPPLIES + map.trees.len() + map.rocks.len() + game.animals.len())
            .map(|i| GroundItem {
                pos: game.players[i % SEATS].pos,
                count: 1,
                kind: if i % 2 == 0 {
                    Supply::Meal
                } else {
                    Supply::Cell
                },
            })
            .collect::<Vec<_>>()
            .into();
        host.send(1, &(1usize, [0usize, 1, 2, 3], &game))?;
        let (_, _, received) = poll(|| guest.receive::<(usize, [usize; SEATS], Game)>())?;
        assert_eq!(received.ground, game.ground);
        assert_eq!(received.fires, game.fires);
        assert_eq!(received.animals[0].hp, 0);
        assert_eq!(received.animals[1].pos, game.animals[1].pos);
        assert_eq!(received.storm_in(), game.storm_in());
        assert_eq!(received.minute(), game.minute());
        assert_eq!(received.weather(), game.weather());
        Ok(())
    }

    #[test]
    fn late_join_gets_a_reason_then_can_retry_after_the_round() -> io::Result<()> {
        let (mut host, addr) = lobby()?;
        let mut late = TcpStream::connect(addr)?;
        late.set_read_timeout(Some(Duration::from_secs(2)))?;
        assert_eq!(host.accept(false)?, None);
        assert!(matches!(
            read_world(&mut late),
            Err(JoinError::Denied(reason)) if reason.contains("返回房间")
        ));
        let _guest = join(&mut host, addr, 1)?;
        Ok(())
    }

    #[test]
    fn loopback_exchange_and_slot_reuse() -> io::Result<()> {
        let (mut host, addr) = lobby()?;
        let mut clients = Vec::new();
        for id in 1..=3 {
            clients.push(join(&mut host, addr, id)?);
        }
        let mut extra = TcpStream::connect(addr)?;
        assert_eq!(host.accept(true)?, None);
        extra.set_read_timeout(Some(Duration::from_secs(2)))?;
        assert!(matches!(
            read_world(&mut extra),
            Err(JoinError::Denied(reason)) if reason.contains("满")
        ));

        clients[1].send(&("ridge", 312u16))?;
        assert_eq!(
            poll(|| host.receive::<(String, u16)>(2))?,
            ("ridge".into(), 312)
        );
        host.disconnect(2);
        assert!(!host.connected(2));
        assert_eq!(
            host.send(2, &1u8).unwrap_err().kind(),
            ErrorKind::NotConnected
        );
        let mut replacement = join(&mut host, addr, 2)?;
        assert!(host.connected(1) && host.connected(2) && host.connected(3));
        host.send(2, &42u32)?;
        assert_eq!(poll(|| replacement.receive::<u32>())?, 42);
        Ok(())
    }
}
