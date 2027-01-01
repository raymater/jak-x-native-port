//! The private network between the players. Each one has an address of its own (10.x.y.z), made at random; messages travel
//! inside ordinary UDP ones, directly between computers. On a local network players find each other by calling out to
//! everybody; over the Internet one of them enters the other's code, and learns from him who else is there. When two
//! players cannot reach each other directly, one they both know passes their messages on.
use crate::core::locks::Hold;
use super::pack::{self, Pack, Trouble};
use super::router::{self, Door, Places, Way};
use super::{PLAYERS, PORT, PORTS};
use crate::core::stop::env;
use crate::sys;
use std::collections::{BTreeMap, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::*};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
const MAGIC: &[u8; 4] = b"JXN1";
const HELLO: u8 = 1;                             // who I am; asks for a WELCOME
const WELCOME: u8 = 2;                           // who I am, where I see you, and the others I know
const DATA: u8 = 3;                              // one message of the game
const BYE: u8 = 4;
const AGAIN: u8 = 5;                             // a packet pointed at what is not here: say it in full
const WHO: u8 = 6;                               // someone speaks from a place unknown here, and one of the players has gone silent: is it he, on another network?
const PACKS: u8 = 2;                             // said in a HELLO: the messages may come as packets (see pack.rs); earlier versions of the port say 0
const BUNDLES: u8 = 3;                           // the same, and packets may be said twice
const SECOND: i64 = 1_000_000_000;
const LOST: i64 = 20 * SECOND;                   // a silence as long as that is a departure
const SHAKY: i64 = 3 * SECOND;                   // after this one, messages go round by another player
const MOVED: i64 = SECOND;                       // after this one, a player heard from another place is answered there: a phone that leaves the Wi-Fi, an operator that changes an address
const ROOM: usize = 512;                         // messages kept for a game that does not read them
pub const EVERYBODY: u32 = !0;
const PADDED: usize = 160;                       // a HELLO is never shorter than its answer: nobody can use us to flood others
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Reach { Local, Internet }
#[derive(Clone, Debug)]
pub struct Message { pub from: (u32, u16), pub to: (u32, u16), pub data: Vec<u8> }
#[derive(Clone, Debug)]
struct Peer { at: Option<SocketAddrV4>, good: i64, doors: Vec<SocketAddrV4>, heard: i64, tries: Vec<SocketAddrV4>, via: Option<u32>, asked: i64, delay: i64, pack: Option<Box<Pack>>, busy: i64, least: i64, named: i64 } // delay: there and back, least: when the line is free; named: when we last told him who we are because he asked; pack: he understands packets; busy: when he last sent one; at: where it answers, last heard from there when `good`; doors: everywhere it was heard from (a computer has one address per network card, and may answer from another than the one called); via: who told us of it
struct State { peers: BTreeMap<u32, Peer>, calls: Vec<(SocketAddrV4, i64)>, inbox: VecDeque<Message>, seen_at: Option<SocketAddrV4>, mirrors: Vec<(SocketAddrV4, SocketAddrV4)>, door: Door, way: Way, dropped: u64 } // mirrors: servers that said where they see us, and where
struct Inner { me: u32, reach: Reach, socket: UdpSocket, port: u16, local: Mutex<Vec<Ipv4Addr>>, moves: AtomicU64, state: Mutex<State>, id: u64, later: Mutex<VecDeque<(i64, Vec<u8>, SocketAddrV4)>>, line: Mutex<i64>, leave: Condvar, plain: bool, bytes: AtomicU64, packets: AtomicU64, stop: AtomicBool, fault: Fault, /// moves: how many times this computer changed network; leave: something waits to be sent; plain: PS2RT_NET_PLAIN, as versions before 3.3 did; bytes, packets: sent so far, with what the network adds; line: until when the slow line is taken
    record: Option<Mutex<std::fs::File>> } // record: PS2RT_NET_RECORD=file, all that the game sends, to study it
/// Tests only: a share of the messages lost, a delay added to all, and a slow line.
#[derive(Clone, Copy, Default)]
pub struct Fault { pub lost: u32, pub delay_ms: u32, pub deaf_to: u16, /// Kilobits per second that leave, all told.
    pub rate: u32, /// Up to that many milliseconds more, never the same: packets overtake each other.
    pub uneven: u32 }
impl Fault { fn asked() -> Fault { let t = env("PS2RT_NET_FAULT").unwrap_or_default(); let mut n = t.split(',').map(crate::core::stop::number); Fault { lost: n.next().unwrap_or(0) as u32, delay_ms: n.next().unwrap_or(0) as u32, deaf_to: 0, rate: n.next().unwrap_or(0) as u32, uneven: n.next().unwrap_or(0) as u32 } } } // PS2RT_NET_FAULT=percentage,milliseconds,kilobits per second,milliseconds more or less
pub struct Link { inner: Arc<Inner>, threads: Vec<std::thread::JoinHandle<()>> }
/// What the port shows of a player.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen { pub address: u32, pub direct: bool, pub delay_ms: u32, /// Out of a hundred of his messages, those that got lost on the way.
    pub lost: u32 }
fn v4(a: SocketAddr) -> Option<SocketAddrV4> { match a { SocketAddr::V4(a) => Some(a), SocketAddr::V6(a) => a.ip().to_ipv4_mapped().map(|i| SocketAddrV4::new(i, a.port())) } }
fn put_at(b: &mut Vec<u8>, a: Option<SocketAddrV4>) { let (i, p) = a.map_or(([0; 4], 0), |a| (a.ip().octets(), a.port())); b.extend_from_slice(&i); b.extend_from_slice(&p.to_be_bytes()); }
struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> { let (a, b) = self.0.split_at_checked(N)?; self.0 = b; a.try_into().ok() }
    fn u8(&mut self) -> Option<u8> { Some(self.take::<1>()?[0]) } fn u16(&mut self) -> Option<u16> { Some(u16::from_be_bytes(self.take()?)) } fn u32(&mut self) -> Option<u32> { Some(u32::from_be_bytes(self.take()?)) } fn i64(&mut self) -> Option<i64> { Some(i64::from_be_bytes(self.take()?)) }
    fn at(&mut self) -> Option<Option<SocketAddrV4>> { let i: [u8; 4] = self.take()?; let p = self.u16()?; Some((p != 0 && i != [0; 4]).then(|| SocketAddrV4::new(i.into(), p))) }
}
fn head(kind: u8) -> Vec<u8> { let mut b = MAGIC.to_vec(); b.push(kind); b }
/// An address nobody else is likely to have: 24 random bits, never those of a whole network.
fn random_address() -> u32 { use std::hash::{BuildHasher, Hasher}; let mut h = std::collections::hash_map::RandomState::new().build_hasher(); h.write_i64(sys::now()); let r = h.finish() as u32; 10 << 24 | r % 0xfffc02 + 0x101 & 0xffffff }
fn chance() -> u32 { random_address().wrapping_mul(0x9e3779b1) >> 8 }
/// The computer's own addresses on its networks, best first.
pub fn own_addresses() -> Vec<Ipv4Addr> {
    let ask = |to: [u8; 4]| { let s = UdpSocket::bind("0.0.0.0:0").ok()?; s.connect((Ipv4Addr::from(to), 9)).ok()?; match s.local_addr().ok()?.ip() { IpAddr::V4(i) if !i.is_loopback() && !i.is_unspecified() => Some(i), _ => None } }; // nothing is sent: the system only says which way it would go
    let mut v = vec![]; for to in [[192, 0, 2, 1], [192, 168, 1, 1], [192, 168, 0, 1], [10, 0, 0, 1], [172, 16, 0, 1]] { if let Some(i) = ask(to) && !v.contains(&i) { v.push(i); } } v
}
pub fn is_near(i: Ipv4Addr) -> bool { i.is_private() || i.is_loopback() || i.is_link_local() }
impl Inner {
    fn state(&self) -> MutexGuard<'_, State> { self.state.hold() }
    fn post(&self, b: &[u8], to: SocketAddrV4) { if self.fault.deaf_to != 0 && to.port() == self.fault.deaf_to { return; } if self.fault.lost > 0 && sys::now() as u64 / 64 % 100 < self.fault.lost as u64 { return; } self.bytes.fetch_add(b.len() as u64 + 28, Relaxed); self.packets.fetch_add(1, Relaxed);
        if self.fault.delay_ms > 0 || self.fault.rate > 0 { let mut at = sys::now(); if self.fault.rate > 0 { let mut l = self.line.hold(); if *l > at + SECOND { return; } *l = at.max(*l) + (b.len() as i64 + 28) * 8_000_000 / self.fault.rate as i64; at = *l; } at += self.fault.delay_ms as i64 * 1_000_000; if self.fault.uneven > 0 { at += (sys::now() / 32 % (self.fault.uneven as i64 * 1000)) * 1000; } let mut l = self.later.hold(); let i = l.partition_point(|m| m.0 <= at); l.insert(i, (at, b.to_vec(), to)); return; } let _ = self.socket.send_to(b, to); }
    fn mine(&self) -> Option<SocketAddrV4> { self.local.hold().first().map(|i| SocketAddrV4::new(*i, self.port)) }
    fn hello(&self, to: SocketAddrV4, short: bool, lost: Option<f32>) { let mut b = head(HELLO); b.extend_from_slice(&self.me.to_be_bytes()); b.push(self.reach as u8); put_at(&mut b, self.mine()); b.extend_from_slice(&sys::now().to_be_bytes()); b.push(if self.plain { 0 } else { BUNDLES }); b.push(lost.map_or(0, |l| 1 + (l * 200.0).min(254.0) as u8)); if !short { b.resize(PADDED, 0); } self.post(&b, to); }
    fn welcome(&self, s: &State, to: SocketAddrV4, who: u32, time: i64) {
        let mut b = head(WELCOME); b.extend_from_slice(&self.me.to_be_bytes()); put_at(&mut b, Some(to)); b.extend_from_slice(&time.to_be_bytes()); let now = sys::now();
        let others: Vec<_> = s.peers.iter().filter(|(a, p)| **a != who && p.at.is_some() && now - p.heard < LOST).take(PLAYERS).collect(); b.push(others.len() as u8);
        for (a, p) in others { b.extend_from_slice(&a.to_be_bytes()); put_at(&mut b, p.at); put_at(&mut b, p.tries.first().copied()); } self.post(&b, to);
    }
    /// Someone answered from there.
    fn heard(&self, s: &mut State, who: u32, at: SocketAddrV4) -> bool {
        if who == self.me || who >> 24 != 10 { return false; } let now = sys::now(); if !s.peers.contains_key(&who) && s.peers.len() >= PLAYERS * 2 { return false; } // more than any race holds: not players
        let p = s.peers.entry(who).or_insert_with(|| { eprintln!("[net] player {} at {}", Ipv4Addr::from(who), if is_near(*at.ip()) { "a local address" } else { "an Internet address" }); Peer { at: None, good: 0, doors: vec![], heard: 0, tries: vec![], via: None, asked: 0, delay: 0, pack: None, busy: 0, least: 0, named: 0 } });
        if p.at.is_none_or(|a| a == at || now - p.good > if is_near(*a.ip()) { SHAKY } else { 2 * MOVED } || is_near(*at.ip()) && !is_near(*a.ip())) { p.at = Some(at); p.good = now; } if !p.doors.contains(&at) { p.doors.insert(0, at); p.doors.truncate(8); } p.heard = now; true
    }
    fn receive(&self, b: &[u8], from: SocketAddrV4) -> Option<()> {
        if self.fault.deaf_to != 0 && from.port() == self.fault.deaf_to { return None; } if let Some(a) = router::mirror_answer(b, self.id) { let mut s = self.state(); if let Some(m) = s.mirrors.iter_mut().find(|m| m.0 == from) { m.1 = a; } return None; } if pack::is_packet(b) || pack::is_bundle(b) { return self.packet(b, from); } let mut r = Reader(b); if r.take::<4>()? != *MAGIC { return None; } if self.reach == Reach::Local && !is_near(*from.ip()) { return None; } let mut s = self.state();
        match r.u8()? {
            HELLO => { let who = r.u32()?; let reach = r.u8()?; let own = r.at()?; let time = r.i64()?; let version = r.u8().unwrap_or(0); let told = r.u8().unwrap_or(0); let packs = version >= PACKS && !self.plain; let known = s.peers.get(&who).is_some_and(|p| p.doors.contains(&from)); if b.len() < PADDED && !known || reach != self.reach as u8 || !self.heard(&mut s, who, from) { return None; } if let (Some(o), Some(p)) = (own, s.peers.get_mut(&who)) && !p.tries.contains(&o) { p.tries.insert(0, o); p.tries.truncate(4); } if packs && let Some(p) = s.peers.get_mut(&who) && p.pack.is_none() { p.pack = Some(Box::new(Pack::new(chance()))); } if let Some(p) = s.peers.get_mut(&who) { let full = p.delay - p.least > SECOND / 4; if let Some(k) = &mut p.pack { k.bundles = version >= BUNDLES; if told > 0 { k.line((told - 1) as f32 / 200.0, full); } } } self.welcome(&s, from, who, time); }
            WELCOME => {
                let who = r.u32()?; let me_at = r.at()?; let time = r.i64()?; if !self.heard(&mut s, who, from) { return None; } let now = sys::now(); if let Some(p) = s.peers.get_mut(&who) { p.delay = if (0..LOST).contains(&(now - time)) { now - time } else { p.delay }; p.least = if p.least == 0 { p.delay } else { p.delay.min(p.least + (p.delay - p.least) / 64) }; }
                s.calls.retain(|c| c.0 != from); if let Some(a) = me_at && !is_near(*a.ip()) { s.seen_at = Some(a); }
                for _ in 0..r.u8()?.min(PLAYERS as u8) { let (a, x, y) = (r.u32()?, r.at()?, r.at()?); if a == self.me || a >> 24 != 10 || !s.peers.contains_key(&a) && s.peers.len() >= PLAYERS * 2 { continue; } let p = s.peers.entry(a).or_insert(Peer { at: None, good: 0, doors: vec![], heard: now, tries: vec![], via: None, asked: 0, delay: 0, pack: None, busy: 0, least: 0, named: 0 }); p.via = Some(who); for t in [x, y].into_iter().flatten() { if !p.tries.contains(&t) && p.tries.len() < 4 { p.tries.push(t); } } if p.at.is_none() || now - p.good > SHAKY { p.at = None; p.heard = now; } } // still there, says the other: messages go round by him
            }
            DATA => {
                let (a, b2, x, y, turned) = (r.u32()?, r.u32()?, r.u16()?, r.u16()?, r.u8()?); let known = s.peers.values().any(|p| p.doors.contains(&from)); if !known || a == self.me { return None; }
                if let Some(p) = s.peers.get_mut(&a) { if turned == 0 && p.doors.contains(&from) { p.heard = sys::now(); if p.at == Some(from) { p.good = p.heard; } } } else { return None; }
                if b2 != self.me && b2 != EVERYBODY { if turned == 0 && let Some(t) = s.peers.get(&b2).and_then(|p| p.at) { let mut c = b.to_vec(); c[17] = 1; drop(s); self.post(&c, t); } return None; } // for another player who cannot be reached from there
                if s.inbox.len() >= ROOM { s.inbox.pop_front(); s.dropped += 1; } s.inbox.push_back(Message { from: (a, x), to: (b2, y), data: r.0.to_vec() });
            }
            BYE => { let who = r.u32()?; if s.peers.get(&who).is_some_and(|p| p.doors.contains(&from)) { s.peers.remove(&who); eprintln!("[net] player {} left", Ipv4Addr::from(who)); } }
            AGAIN => { let who = r.u32()?; if let Some(p) = s.peers.get_mut(&who) && p.doors.contains(&from) && let Some(k) = &mut p.pack { k.forget(); } }
            WHO => { let now = sys::now(); let p = s.peers.values_mut().find(|p| p.doors.contains(&from))?; if now - p.named > SECOND / 4 { p.named = now; self.hello(from, false, p.pack.as_ref().map(|k| k.lost())); } }
            _ => {}
        }
        Some(())
    }
    /// Messages of a player who reaches us directly.
    fn packet(&self, b: &[u8], from: SocketAddrV4) -> Option<()> {
        if self.plain { return None; } let mut s = self.state(); let s = &mut *s; let now = sys::now(); if !s.peers.values().any(|p| p.doors.contains(&from)) { if s.peers.values().any(|p| p.pack.is_some() && now - p.good > SECOND / 2) { self.post(&head(WHO), from); } return None; } // never more than what came
        let (who, p) = s.peers.iter_mut().find(|(_, p)| p.doors.contains(&from))?; let k = p.pack.get_or_insert_with(|| Box::new(Pack::new(chance())));
        match k.read(b) {
            Ok(v) => { p.heard = now; p.busy = now; if p.at == Some(from) { p.good = now; } else if p.at.is_none() || now - p.good > MOVED { p.at = Some(from); p.good = now; } for (x, y, data) in v { if s.inbox.len() >= ROOM { s.inbox.pop_front(); s.dropped += 1; } s.inbox.push_back(Message { from: (*who, x), to: (self.me, y), data }); } }
            Err(Trouble::Missing) => { let mut c = head(AGAIN); c.extend_from_slice(&self.me.to_be_bytes()); self.post(&c, from); } Err(Trouble::Garbage) => {}
        } Some(())
    }
    /// Sends the messages that have waited long enough for others to go with them, as long as the network is open.
    fn leave(&self) {
        let mut s = self.state(); while !self.stop.load(Relaxed) {
            let now = sys::now(); let mut next = now + SECOND / 10; let mut go = vec![]; for p in s.peers.values_mut() { if let Some(k) = &mut p.pack && let Some(t) = k.due() { if t <= now && let (Some(b), Some(a)) = (k.leave(now), p.at) { go.push((b, a)); } if let Some(t) = k.due() { next = next.min(t.max(now + 1_000_000)); } } }
            for (b, a) in go { self.post(&b, a); } s = self.leave.wait_timeout(s, Duration::from_nanos((next - now) as u64)).unwrap_or_else(|e| e.into_inner()).0;
        }
    }
    /// Keeps the network together, twice per second.
    fn tend(&self, round: u64) {
        let now = sys::now(); let mut to = vec![]; let mut s = self.state();
        let mut again = vec![]; s.peers.retain(|a, p| { let stay = now - p.heard < LOST; if !stay { eprintln!("[net] player {} lost", Ipv4Addr::from(*a)); again.extend(p.at); } stay }); if self.reach == Reach::Internet { for a in again { if !s.calls.iter().any(|c| c.0 == a) { s.calls.push((a, now)); } } } // called for one more minute: a line that comes back brings him back
        if round % 6 == 5 { let new = own_addresses(); let mut l = self.local.hold(); if !new.is_empty() && *l != new { eprintln!("[net] this computer is on another network"); *l = new; self.moves.fetch_add(1, Relaxed); for p in s.peers.values_mut() { p.asked = 0; p.good = p.good.min(now - SECOND * 3 / 2); } } } // the others are told at once
        let mut known = vec![]; for p in s.peers.values_mut() { let talks = p.pack.is_some() && now - p.busy < SECOND && now - p.good < SECOND; let lost = p.pack.as_ref().map(|k| k.lost()); if now - p.asked < if talks && lost.is_none_or(|l| l < 0.003) { 3 * SECOND } else { SECOND } { continue; } p.asked = now; match p.at { Some(a) => { if p.pack.is_some() { known.push((a, now - p.good < SECOND * 3 / 2, lost)); } else { to.push(a); } if now - p.good > SHAKY { to.extend(p.tries.iter()); } } None => to.extend(p.tries.iter()) } }
        s.calls.retain(|c| now - c.1 < 60 * SECOND); to.extend(s.calls.iter().map(|c| c.0)); let house = s.door.at().is_some_and(|d| s.calls.iter().any(|c| c.0.ip() == d.ip())); drop(s); // house: the other one has our own public address: he is on the same network, where few routers let us call him from outside
        if (self.reach == Reach::Local || house) && round % 2 == 0 {
            let mut all = vec![Ipv4Addr::BROADCAST, Ipv4Addr::LOCALHOST]; all.extend(self.local.hold().iter().map(|i| { let o = i.octets(); Ipv4Addr::new(o[0], o[1], o[2], 255) }));
            for i in all { for p in PORT..PORT + PORTS { if i != Ipv4Addr::LOCALHOST || p != self.port { to.push(SocketAddrV4::new(i, p)); } } }
        }
        to.sort(); to.dedup(); to.retain(|t| !known.iter().any(|k| k.0 == *t)); for t in to { self.hello(t, false, None); } for (t, short, lost) in known { self.hello(t, short, lost); } // said in full to one who has gone silent: he may not know us at the place we speak from now
    }
}
impl Inner {
    /// Waits, and says whether to go on.
    fn nap(&self, seconds: u32) -> bool { for _ in 0..seconds * 10 { if self.stop.load(Relaxed) { return false; } std::thread::sleep(Duration::from_millis(100)); } !self.stop.load(Relaxed) }
    /// Gets the router to let the others in, and keeps it so; gives everything back at the end.
    fn watch_door(&self, mut p: Places) {
        let tell = |d: Door| { let mut s = self.state(); if s.door != d { eprintln!("[net] {}", match d { Door::Looking => "looking for the way in", Door::Open(_) => "others can call this computer", Door::Closed { .. } => "the router stops calls from outside", Door::Nothing => "no access to the Internet" }); s.door = d; } };
        let ask = |w: Way| { let mut s = self.state(); if s.way != w { match w { Way::Opened(l, port) => eprintln!("[net] the router opened port {port} ({l})"), Way::Refused => eprintln!("[net] the router opens no port by itself"), _ => {} } s.way = w; } };
        if p.pretend { tell(Door::Open(SocketAddrV4::new(Ipv4Addr::LOCALHOST, self.port))); return; }
        const RETRY: [i64; 4] = [30, 120, 300, 900]; const LEASED: i64 = 1200; let on = || !self.stop.load(Relaxed); let mut passage: Option<router::Passage> = None; let mut moves = self.moves.load(Relaxed); let (mut again, mut tries, mut renew, mut look) = (0, 0, 0, 0); let mut round = 0u32; if p.asks() { ask(Way::Looking); }
        while on() {
            let m = self.moves.load(Relaxed); if m != moves { moves = m; p.moved(); if let Some(p) = passage.take() { p.close(); } (again, tries, round) = (0, 0, 0); let mut s = self.state(); s.mirrors.clear(); s.seen_at = None; }
            let now = sys::now(); if let Some(p) = &mut passage { if now >= renew { if p.renew() { renew = now + LEASED * SECOND; } else { eprintln!("[net] the router closed the port"); passage = None; again = 0; tries = 0; } } else if now >= look { p.look(); look = now + 120 * SECOND; } }
            if passage.is_none() && p.asks() && now >= again { passage = router::open(&p, self.port, &on); let now = sys::now(); again = now + RETRY[tries.min(3)] * SECOND; tries += 1; renew = now + LEASED * SECOND; look = now + 120 * SECOND; ask(match &passage { Some(p) => Way::Opened(p.language(), p.at.port()), None => Way::Refused }); } // a box that starts, or that was busy, is asked once more
            if let Some(a) = passage.as_ref().map(|p| p.at).filter(|a| router::is_public(*a.ip())) { tell(Door::Open(a)); } else { // the outside of the router is not the Internet, or the router said nothing: others have to say where we are seen
                if round % 60 == 0 { let at: Vec<_> = p.mirrors.iter().filter_map(|m| router::resolve(m)).collect(); let mut s = self.state(); for a in at { if !s.mirrors.iter().any(|m| m.0 == a) { s.mirrors.push((a, SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))); } } }
                let to: Vec<_> = self.state().mirrors.iter().map(|m| m.0).collect(); for _ in 0..if round == 0 { 3 } else { 1 } { for a in &to { let _ = self.socket.send_to(&router::mirror_ask(self.id), a); } if !self.nap(1) { break; } } // asked from the game's own port, and often enough for the router not to forget it
                let s = self.state(); let mut seen: Vec<_> = s.mirrors.iter().map(|m| m.1).filter(|a| a.port() != 0).collect(); if seen.is_empty() && let Some(a) = s.seen_at { seen.push(a); } drop(s);
                match seen.first() { Some(a) => tell(match &passage { Some(p) if p.at.ip().is_unspecified() || p.at.ip() == a.ip() => Door::Open(SocketAddrV4::new(*a.ip(), p.at.port())), _ => Door::Closed { at: *a, strict: seen.iter().any(|b| b != a) } }), None => tell(Door::Nothing) }
            }
            round += 1; for _ in 0..14 { if !self.nap(1) || self.moves.load(Relaxed) != moves { break; } }
        }
        if let Some(p) = &passage { p.close(); }
    }
}
impl Link {
    pub fn open(reach: Reach, open_port: bool) -> std::io::Result<Link> { Link::with(reach, PORT, Fault::asked(), (reach == Reach::Internet).then(|| Places::real(open_port))) }
    pub fn with(reach: Reach, first: u16, fault: Fault, places: Option<Places>) -> std::io::Result<Link> {
        let mut socket = Err(std::io::ErrorKind::AddrInUse.into()); for p in first..first + PORTS { socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, p)); if socket.is_ok() { break; } } let socket = socket.or_else(|_: std::io::Error| UdpSocket::bind("0.0.0.0:0"))?;
        socket.set_broadcast(true)?; socket.set_read_timeout(Some(Duration::from_millis(100)))?; sys::hurry_messages(&socket); let port = socket.local_addr()?.port(); let me = random_address();
        let inner = Arc::new(Inner { me, reach, socket, port, local: Mutex::new(own_addresses()), moves: AtomicU64::new(0), state: Mutex::new(State { peers: BTreeMap::new(), calls: vec![], inbox: VecDeque::new(), seen_at: None, mirrors: vec![], door: Door::Looking, way: Way::Off, dropped: 0 }), id: sys::now() as u64 ^ (me as u64) << 32, later: Default::default(), line: Mutex::new(0), leave: Condvar::new(), plain: crate::core::stop::env_on("PS2RT_NET_PLAIN"), bytes: AtomicU64::new(0), packets: AtomicU64::new(0), stop: AtomicBool::new(false), fault, record: env("PS2RT_NET_RECORD").and_then(|f| std::fs::File::create(f).ok()).map(Mutex::new) }); eprintln!("[net] {reach:?} network open, port {port}, address {}", Ipv4Addr::from(me));
        let mut threads = vec![]; let i = inner.clone(); threads.push(std::thread::Builder::new().name("network".into()).spawn(move || {
            let mut b = vec![0u8; 65536]; let (mut next, mut round) = (0, 0u64); let trace = crate::core::stop::env_on("PS2RT_TRACE_NET");
            while !i.stop.load(Relaxed) { if sys::now() >= next { i.tend(round); round += 1; next = sys::now() + SECOND / 2; if trace && round % 20 == 0 { let (b, p) = (i.bytes.swap(0, Relaxed), i.packets.swap(0, Relaxed)); let d: Vec<_> = i.state().peers.values().map(|p| (p.delay / 2_000_000, p.pack.as_ref().map_or(0, |k| (k.lost() * 100.0) as u32))).collect(); eprintln!("[net] sent {} bytes and {} packets per second, delays in ms and losses in %: {d:?}", b / 10, p / 10); } } if let Ok((n, a)) = i.socket.recv_from(&mut b) && let Some(a) = v4(a) { i.receive(&b[..n], a); } }
        })?);
        let i = inner.clone(); threads.push(std::thread::Builder::new().name("messages".into()).spawn(move || i.leave())?);
        if fault.delay_ms > 0 || fault.rate > 0 { let i = inner.clone(); threads.push(std::thread::spawn(move || while !i.stop.load(Relaxed) { std::thread::sleep(Duration::from_millis(1)); loop { let mut l = i.later.hold(); if l.front().is_none_or(|m| m.0 > sys::now()) { break; } let (_, b, to) = l.pop_front().unwrap(); drop(l); let _ = i.socket.send_to(&b, to); } })); }
        if let Some(p) = places { let i = inner.clone(); threads.push(std::thread::Builder::new().name("router".into()).spawn(move || i.watch_door(p))?); }
        Ok(Link { inner, threads })
    }
    pub fn address(&self) -> u32 { self.inner.me }
    pub fn port(&self) -> u16 { self.inner.port }
    pub fn reach(&self) -> Reach { self.inner.reach }
    /// Calls a player at that place, for a minute or until he answers.
    pub fn call(&self, at: SocketAddrV4) { self.inner.state().calls.push((at, sys::now())); self.inner.hello(at, false, None); }
    pub fn calling(&self) -> bool { !self.inner.state().calls.is_empty() }
    /// Where others on the Internet can call this computer.
    pub fn door(&self) -> Door { self.inner.state().door }
    /// What the router said when it was asked to open the port.
    pub fn way(&self) -> Way { self.inner.state().way }
    pub fn players(&self) -> Vec<Seen> { let now = sys::now(); self.inner.state().peers.iter().filter(|(_, p)| p.at.is_some() || p.via.is_some()).map(|(a, p)| Seen { address: *a, direct: p.at.is_some() && now - p.good < SHAKY, delay_ms: (p.delay / 2_000_000) as u32, lost: p.pack.as_ref().map_or(0, |k| (k.lost() * 100.0).round() as u32) }).collect() }
    pub fn send(&self, from: u16, to: (u32, u16), data: &[u8]) {
        if let Some(f) = &self.inner.record { use std::io::Write; let mut b = sys::now().to_le_bytes().to_vec(); for v in [to.0, (from as u32) << 16 | to.1 as u32, data.len() as u32] { b.extend(v.to_le_bytes()); } b.extend_from_slice(data); let _ = f.hold().write_all(&b); }
        let i = &self.inner; let mut b = head(DATA); b.extend_from_slice(&i.me.to_be_bytes()); let everybody = to.0 == EVERYBODY || to.0 == (10 << 24 | 0xffffff); let now = sys::now();
        let go = |s: &State, p: &Peer| match p.at { Some(a) if now - p.good < SHAKY => Some(a), a => p.via.and_then(|v| s.peers.get(&v)).and_then(|v| v.at).or(a) };
        let mut list = vec![]; let mut full = vec![]; let mut wake = false; { let mut s = i.state(); for (a, p) in s.peers.iter() { if (everybody || *a == to.0) && let Some(at) = go(&s, p) { list.push((*a, at)); } }
            list.retain(|(a, at)| { let Some(p) = s.peers.get_mut(a) else { return false }; if p.at != Some(*at) { return true; } let Some(k) = &mut p.pack else { return true }; wake |= k.due().is_none_or(|t| t > now + pack::WAIT); if let Some(b) = k.add(from, to.1, data, now) { full.push((b, *at)); } false }); } // those reached directly, by a version that knows packets
        for (b, at) in full { i.post(&b, at); } if wake { i.leave.notify_one(); }
        for (a, at) in list { let mut c = b.clone(); c.extend_from_slice(&a.to_be_bytes()); c.extend_from_slice(&from.to_be_bytes()); c.extend_from_slice(&to.1.to_be_bytes()); c.push(0); c.extend_from_slice(data); i.post(&c, at); }
        if everybody || to.0 == i.me { let mut s = i.state(); if s.inbox.len() < ROOM { s.inbox.push_back(Message { from: (i.me, from), to: (i.me, to.1), data: data.to_vec() }); } } // a network card hears its own calls to everybody
    }
    pub fn receive(&self) -> Option<Message> { self.inner.state().inbox.pop_front() }
}
impl Drop for Link {
    fn drop(&mut self) {
        let mut b = head(BYE); b.extend_from_slice(&self.inner.me.to_be_bytes()); let mut last = vec![]; for p in self.inner.state().peers.values_mut() { if let Some(a) = p.at { if let Some(m) = p.pack.as_mut().and_then(|k| k.take()) { last.push((m, a)); } last.push((b.clone(), a)); } } for (m, a) in last { self.inner.post(&m, a); }
        self.inner.stop.store(true, Relaxed); self.inner.leave.notify_all(); for t in self.threads.drain(..) { let _ = t.join(); }
    }
}
