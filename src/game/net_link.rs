//! The game's network functions, answered here. On the console they lead to a network library and to the drivers of an
//! adapter; their first instructions are replaced, once the program is in memory, by a call to the port.
use super::{BASE, TRUE};
use crate::core::memory::Memory;
use crate::core::stop::env_on;
use crate::ee::kernel::{Kernel, NET_CALL};
use crate::net::link::{Link, Reach};
use crate::net::sockets::*;
use crate::stop;
/// Where each function starts, with its first instruction as the disc has it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Call { Socket, Bind, Listen, Accept, Connect, Send, SendTo, Recv, RecvFrom, Shutdown, SetOption, GetOption, Name, Peer, Select, Poll, Close, ErrorAt, HostByName, Interfaces, Interface, Start, Started, Stop, Stopped, Mac, Present, DnsStart, DnsPoll, Used, Clock }
use Call::*;
const TAKEN: [(u32, Call); 31] = [
    (0x1a9e68, Socket), (0x1a9f38, Bind), (0x1a9ff8, Listen), (0x1aa088, Accept), (0x1aa338, Connect), (0x1aa4a8, Send), (0x1aa558, SendTo), (0x1aa8f0, Recv), (0x1aa9a0, RecvFrom), (0x1aae28, Shutdown), (0x1aaeb8, SetOption), (0x1aafc8, GetOption),
    (0x1ab1f8, Name), (0x1ab300, Peer), (0x1ab560, Select), (0x1abbc8, Poll), (0x1ac1f8, Close), (0x1a9b68, ErrorAt), (0x1b05f8, HostByName), (0x1ad6b0, Interfaces), (0x1ad788, Interface),
    (0x27b61c, Start), (0x27b6e8, Started), (0x27b9b4, Stop), (0x27ba80, Stopped), (0x27bb8c, Mac), (0x27a26c, Present), (0x27a650, DnsStart), (0x27a714, DnsPoll), (0x27a594, Used), (0x163108, Clock),
];
const ERROR: u32 = 0x1f58cc;                     // where the library keeps the last error
const CARD: &[u8; 5] = b"smap0";                 // the adapter's name
const RETURN: u32 = 0x03e00008;
/// The saved network settings the game offers to choose from: how many, the usual one, then 200 bytes for each.
const SETTINGS: u32 = 0x2d5840;
/// "Take the usual settings without asking": what the game's own quick connection sets.
const NO_QUESTION: u32 = BASE - 2857;
#[derive(Default)]
pub struct NetLink { done: bool, pub sockets: Sockets, pub reach: Option<Reach>, open_port: bool, polls: u32, asks: Option<u32>, trace: bool } // asks: what the game had in NO_QUESTION
/// The game keeps small things in the processor's fast memory, which only goes word by word here.
fn put(m: &mut Memory, a: u32, d: &[u8]) { if a >> 28 == 7 { for (i, b) in d.iter().enumerate() { m.write(a + i as u32, *b); } } else { m.copy_in(a & 0x1fffffff, d); } }
fn take(m: &mut Memory, a: u32, n: u32) -> Vec<u8> { if a >> 28 == 7 { (0..n).map(|i| m.read(a + i)).collect() } else { m.bytes(a & 0x1fffffff, n as usize).map(|b| b.to_vec()).unwrap_or_default() } }
fn error(m: &mut Memory, e: i32) -> i64 { m.write(ERROR, e as u32); -1 }
fn place(m: &mut Memory, a: u32) -> Place { (m.read::<u32>(a + 4).swap_bytes(), m.read::<u16>(a + 2).swap_bytes()) }
fn put_place(m: &mut Memory, a: u32, size: u32, p: Place) { if a == 0 { return; } let room = if size != 0 { m.read::<u32>(size) } else { 16 }; let mut b = [0u8; 16]; b[0] = 16; b[1] = 2; b[2..4].copy_from_slice(&p.1.to_be_bytes()); b[4..8].copy_from_slice(&p.0.to_be_bytes()); put(m, a, &b[..room.min(16) as usize]); if size != 0 { m.write(size, 16u32); } }
fn inside(a: u32, n: u32) -> bool { a >> 28 != 7 && (a & 0x1fffffff) as u64 + n as u64 <= Memory::RAM_SIZE as u64 || (0x70000000..0x70004000).contains(&a) && n <= 0x70004000 - a }
impl NetLink {
    fn connect(s: &mut Sockets, reach: Reach, open_port: bool) -> bool {
        if s.link.as_ref().is_some_and(|l| l.reach() == reach) { return true; } if let Some(old) = s.link.take() { std::thread::spawn(move || drop(old)); } // giving a port back to the router takes a moment
        match Link::open(reach, open_port) { Ok(l) => { s.link = Some(l); true } Err(e) => { eprintln!("[net] no network: {e}"); false } }
    }
    /// The player's choice in the game's menu: over the Internet, the network opens at once.
    pub fn choose(&mut self, reach: Reach, open_port: bool) { self.reach = Some(reach); self.open_port = open_port; if reach == Reach::Internet { Self::connect(&mut self.sockets, reach, open_port); } else if self.sockets.link.as_ref().is_some_and(|l| l.reach() != reach) { let old = self.sockets.link.take(); std::thread::spawn(move || drop(old)); } }
    /// Takes its place as soon as the program has unpacked itself.
    pub fn vblank(&mut self, k: &mut Kernel) {
        if self.done { return; } let m = &mut k.ee.mem; if m.read::<u32>(0x1a9e68) >> 16 != 0x27bd || m.read::<u32>(0x27b61c) >> 16 != 0x27bd || m.read::<u32>(0x1ab560) >> 16 != 0x27bd { return; } self.trace = env_on("PS2RT_TRACE_NET");
        for (i, (at, _)) in TAKEN.iter().enumerate() { for (o, v) in [0x24030000 | (NET_CALL + i as u32), 0x0000000c, RETURN, 0].into_iter().enumerate() { m.write(at + o as u32 * 4, v); } } k.flush(); self.done = true;
    }
    pub fn call(&mut self, k: &mut Kernel, n: u32) {
        let a: [u32; 8] = std::array::from_fn(|i| k.ee.s.r[4 + i].w[0]); let what = TAKEN[n as usize].1; let r = self.answer(k, what, &a);
        if self.trace && !(matches!(what, Poll | Select) && r == 0) && !(matches!(what, Recv | RecvFrom) && r < 0) && what != ErrorAt && what != Clock { eprintln!("[net] {:.3} {what:?} {:x?} -> {r:x}", k.ee.time() as f64 / 294.912e6, &a[..6]); }
        k.ee.s.r[2].set_d0(r as i32 as i64 as u64);
    }
    fn answer(&mut self, k: &mut Kernel, what: Call, a: &[u32; 8]) -> i64 {
        let m = &mut k.ee.mem; let s = &mut self.sockets;
        let done = |m: &mut Memory, r: Result<(), i32>| match r { Ok(()) => 0, Err(e) => error(m, e) };
        match what {
            Clock => k.ee.time() as i64, // the processor's counter, from which the library makes its milliseconds: it must follow the time, not the work, which the port allows more of (see Ee::time); the race's own clock is set by it
            Present => 1, Used | HostByName => 0, DnsStart | DnsPoll => -3,
            Start => { let reach = self.reach.unwrap_or(Reach::Local); if !Self::connect(s, reach, self.open_port) { return -1; }
                m.write(SETTINGS, 1u32); m.write(SETTINGS + 4, 0u32); if let Some(b) = m.bytes(SETTINGS + 8, 200) { b.fill(0); } m.copy_in(SETTINGS + 120, b"Jak X");
                if self.asks.is_none() { self.asks = Some(m.read(NO_QUESTION)); } m.write(NO_QUESTION, TRUE); self.polls = 0; 0
            }
            Started => { self.polls += 1; if a[0] as i32 >= 0 && let Some(v) = self.asks.take() { m.write(NO_QUESTION, v); } if s.link.is_none() { -1 } else if self.polls < 20 { 1 } else if a[0] as i32 == -1 { 2 } else { 0 } } // 1: not yet; 2: the adapter is ready, which settings? 0: done
            Stop => { s.close_all(); if self.reach != Some(Reach::Internet) { s.link = None; } 0 } // friends stay together between two races
            Stopped => 0,
            Mac => { let b = s.address().to_be_bytes(); if !inside(a[0], 6) { return -1; } put(m, a[0], &[2, 0x58, b[0], b[1], b[2], b[3]]); 0 } // an address of the kind anyone may make up
            ErrorAt => ERROR as i64,
            Socket => { if a[0] != 2 || a[1] != 2 { eprintln!("[net] socket of kind {} refused", a[1]); return error(m, NOT_OFFERED); } s.open() as i64 }
            Bind => { let p = place(m, a[1]); let r = s.bind(a[0], p.1); done(m, r) }
            Listen | Accept => error(m, NOT_OFFERED),
            Connect => { let p = place(m, a[1]); let r = s.connect(a[0], p); done(m, r) }
            Send | SendTo => {
                if !inside(a[1], a[2]) { return error(m, INVALID); } let to = (what == SendTo && a[4] != 0).then(|| place(m, a[4])); let d = take(m, a[1], a[2]);
                if self.trace { eprintln!("[net]   {} bytes to {to:x?}: {:02x?}", d.len(), &d[..d.len().min(48)]); } match s.send(a[0], to, &d) { Ok(n) => n as i64, Err(e) => error(m, e) }
            }
            Recv | RecvFrom => {
                if !inside(a[1], a[2]) { return error(m, INVALID); }
                match s.receive(a[0], a[3] & 2 != 0) {
                    Ok(d) => { let n = d.data.len().min(a[2] as usize); if self.trace { eprintln!("[net]   {n} bytes from {:x?}: {:02x?}", d.from, &d.data[..n.min(48)]); } put(m, a[1], &d.data[..n]); if what == RecvFrom { put_place(m, a[4], a[5], d.from); } n as i64 }
                    Err(e) => error(m, e),
                }
            }
            Shutdown | SetOption => if s.known(a[0]) { 0 } else { error(m, BAD_SOCKET) },
            GetOption => { if !s.known(a[0]) { return error(m, BAD_SOCKET); } let v = match a[2] { 0x1007 | 0x1008 => if a[2] == 0x1008 { 2 } else { 0 }, 0x1001 | 0x1002 => 0x10000, _ => 0 }; if a[3] != 0 { m.write(a[3], v as u32); } if a[4] != 0 { m.write(a[4], 4u32); } 0 }
            Name | Peer => match if what == Name { s.name(a[0]) } else { s.peer(a[0]) } { Ok(p) => { put_place(m, a[1], a[2], p); 0 } Err(e) => error(m, e) },
            Close => { let r = s.close(a[0]); done(m, r) }
            Select => { // sets of bits: can be read, can be written, in error
                let n = a[0].min(256); let mut total = 0; let read = |m: &mut Memory, p: u32, i: u32| p != 0 && m.read::<u32>(p + i / 32 * 4) >> (i % 32) & 1 != 0; let mut out = [[0u32; 8]; 3];
                for i in 0..n { if read(m, a[1], i) && s.waiting(i) { out[0][i as usize / 32] |= 1 << (i % 32); total += 1; } if read(m, a[2], i) && s.known(i) { out[1][i as usize / 32] |= 1 << (i % 32); total += 1; } }
                if total == 0 && a[4] != 0 && (m.read::<u64>(a[4]) != 0 || m.read::<u64>(a[4] + 8) != 0) && self.trace { eprintln!("[net] select would wait"); }
                for (i, o) in out.iter().enumerate() { if a[1 + i] != 0 { for w in 0..n.div_ceil(32) { m.write(a[1 + i] + w * 4, o[w as usize]); } } } total
            }
            Poll => { // descriptor, what is asked (16 bits), what is so
                let mut total = 0; for i in 0..a[1].min(256) { let p = a[0] + i * 8; let (n, asked) = (m.read::<u32>(p), m.read::<u16>(p + 4)); let mut r = 0u16; if n as i32 >= 0 { if !s.known(n) { r = 0x20; } else { if s.waiting(n) { r |= 0x41; } r |= 4; r &= asked | 0x38; } } m.write(p + 6, r); total += (r != 0) as i64; }
                if total == 0 && a[2] != 0 && self.trace { eprintln!("[net] poll would wait {}", a[2] as i32); } total
            }
            Interfaces => { let up = s.link.is_some(); if a[0] != 0 && up && m.read::<u32>(a[1]) as i32 > 0 { let mut b = [0u8; 16]; b[..5].copy_from_slice(CARD); put(m, a[0], &b); } m.write(a[1], up as u32); 0 } // names of 16 letters, and how many
            Interface => { // name, question, where to answer, room there
                if s.link.is_none() { return -28; } let me = s.address(); let v: Vec<u8> = match a[1] { 3 => vec![1, 0, 0, 0], 4 => 0x8043u16.to_le_bytes().to_vec(), 5 => { let b = me.to_be_bytes(); vec![2, 0x58, b[0], b[1], b[2], b[3]] } 6 => 0x20u16.to_le_bytes().to_vec(), 7 => 1500u32.to_le_bytes().to_vec(), 8 => me.to_be_bytes().to_vec(), 9 => vec![255, 0, 0, 0], 10 => vec![10, 255, 255, 255], q => stop!("unknown question {q} about the network adapter") };
                if a[2] != 0 { if (m.read::<u32>(a[3]) as usize) < v.len() { return -27; } put(m, a[2], &v); } m.write(a[3], v.len() as u32); 0
            }
        }
    }
}
