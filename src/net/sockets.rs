//! The game's own network sockets, on top of the players' private network. Error numbers are those of the console's library.
use super::link::{EVERYBODY, Link, Message};
use std::collections::{BTreeMap, VecDeque};
pub const AGAIN: i32 = 11;
pub const BAD_SOCKET: i32 = 9;
pub const INVALID: i32 = 22;
pub const NOT_OFFERED: i32 = 95;
pub const TOO_LONG: i32 = 122;
pub const IN_USE: i32 = 112;
pub const REFUSED: i32 = 111;
pub const NOT_CONNECTED: i32 = 128;
const ROOM: usize = 256;                         // messages waiting in one socket
const LONGEST: usize = 9000;
pub type Place = (u32, u16);                     // address and port
#[derive(Default)]
struct Socket { port: u16, to: Option<Place>, inbox: VecDeque<Message> }
#[derive(Default)]
pub struct Sockets { pub link: Option<Link>, open: BTreeMap<u32, Socket>, next: u16 }
type Answer<T> = Result<T, i32>;
impl Sockets {
    pub fn open(&mut self) -> u32 { let n = (3..).find(|n| !self.open.contains_key(n)).unwrap(); self.open.insert(n, Socket::default()); n }
    pub fn close(&mut self, n: u32) -> Answer<()> { self.open.remove(&n).map(|_| ()).ok_or(BAD_SOCKET) }
    pub fn close_all(&mut self) { self.open.clear(); }
    fn get(&mut self, n: u32) -> Answer<&mut Socket> { self.open.get_mut(&n).ok_or(BAD_SOCKET) }
    pub fn known(&self, n: u32) -> bool { self.open.contains_key(&n) }
    fn free_port(&mut self) -> u16 { loop { self.next = if self.next < 1024 || self.next >= 4999 { 1024 } else { self.next + 1 }; if self.open.values().all(|s| s.port != self.next) { return self.next; } } }
    pub fn bind(&mut self, n: u32, port: u16) -> Answer<()> { self.get(n)?; let port = if port == 0 { self.free_port() } else if self.open.iter().any(|(m, s)| *m != n && s.port == port) { return Err(IN_USE); } else { port }; self.get(n)?.port = port; Ok(()) }
    pub fn connect(&mut self, n: u32, to: Place) -> Answer<()> { if self.get(n)?.port == 0 { self.bind(n, 0)?; } self.get(n)?.to = Some(to); Ok(()) }
    pub fn name(&mut self, n: u32) -> Answer<Place> { let me = self.address(); Ok((me, self.get(n)?.port)) }
    pub fn peer(&mut self, n: u32) -> Answer<Place> { self.get(n)?.to.ok_or(NOT_CONNECTED) }
    pub fn address(&self) -> u32 { self.link.as_ref().map_or(0, |l| l.address()) }
    pub fn send(&mut self, n: u32, to: Option<Place>, data: &[u8]) -> Answer<usize> {
        let to = to.or(self.get(n)?.to).ok_or(NOT_CONNECTED)?; if data.len() > LONGEST { return Err(TOO_LONG); } if self.get(n)?.port == 0 { self.bind(n, 0)?; } let from = self.get(n)?.port; let to = if to.0 == 0x7f000001 { (self.address(), to.1) } else { to };
        if let Some(l) = &self.link { l.send(from, to, data); } Ok(data.len())
    }
    /// Hands what has arrived to the sockets it is for.
    pub fn deliver(&mut self) { while let Some(m) = self.link.as_ref().and_then(|l| l.receive()) { if let Some(s) = self.open.values_mut().find(|s| s.port == m.to.1 && s.to.is_none_or(|t| t == m.from || t.0 == EVERYBODY)) && s.inbox.len() < ROOM { s.inbox.push_back(m); } } }
    pub fn receive(&mut self, n: u32, keep: bool) -> Answer<Message> { self.deliver(); let s = self.get(n)?; if keep { s.inbox.front().cloned() } else { s.inbox.pop_front() }.ok_or(AGAIN) }
    pub fn waiting(&mut self, n: u32) -> bool { self.deliver(); self.open.get(&n).is_some_and(|s| !s.inbox.is_empty()) }
    /// How long the next message is.
    pub fn next_size(&mut self, n: u32) -> usize { self.deliver(); self.open.get(&n).and_then(|s| s.inbox.front()).map_or(0, |m| m.data.len()) }
}
