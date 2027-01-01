//! What travels between two players who reach each other directly, made as small as a slow line needs. Nothing of what the
//! game says is changed, delayed by more than a moment nor left out: messages of the same moment leave together, with a head
//! of a few bytes, and a part the other surely has already (the game says things again until they are acknowledged) is only
//! pointed at. A packet that gets lost harms no other: only packets known to have arrived are pointed at.
//!
//! A packet: 11alssss (a: tells what arrived; l: made shorter; s: which life of the sender), its number, then if `a` the last
//! number received and eight bits for those before it, then if `l` a check of 16 bits, then the messages.
//!
//! On a line that loses some (Wi-Fi, 4G, 5G, an old ADSL), what was just sent goes again with what comes next, before the
//! other could even miss it. A bundle: 10000ccc (c: how many old packets), each with its length before it, then the new packet, or
//! nothing. How much is said twice follows the losses the other counts, and stops when the line is merely full.
/// Messages wait for company at the most this long, in nanoseconds.
pub const WAIT: i64 = 2_000_000;
/// What fits in one packet on every line.
const FULL: usize = 1200;
/// How far back a packet may point.
const BACK: u8 = 64;
const SHORTEST: usize = 5;
/// The ports the game uses, told in two bits.
const USUAL: [(u16, u16); 2] = [(3658, 3658), (11100, 11100)];
/// What was sent goes again alone when nothing else has left for this long: later than the hole that took the first one.
const APART: i64 = 20_000_000;
/// Older than this, it is not worth saying again: the game has done so itself.
const STALE: i64 = 400_000_000;
/// One packet in that many decides how the count of the losses moves.
const MEMORY: f32 = 64.0;
use std::collections::VecDeque;
pub fn is_packet(b: &[u8]) -> bool { b.len() > 2 && b[0] >> 6 == 3 }
pub fn is_bundle(b: &[u8]) -> bool { b.len() > 4 && b[0] & 0xf8 == 0x80 }
/// What is found out of a packet: from which port, to which one, and what is said.
pub type Said = (u16, u16, Vec<u8>);
#[derive(PartialEq, Debug)]
pub enum Trouble { Garbage, /// It points at what is not here: the other is to be told.
    Missing }
#[derive(Clone, Debug)]
struct Sent { body: Vec<u8>, arrived: bool }
#[derive(Clone, Debug)]
struct Again { number: u8, packet: Vec<u8>, at: i64, left: u8 } // at: when it last left; left: how many times it may still go
#[derive(Clone, Debug)]
pub struct Pack { pub bundles: bool, copies: u8, alone: bool, again: VecDeque<Again>, lost: f32, first: u8, life: u8, number: u8, sent: Vec<Option<Sent>>, places: Vec<[(u8, u16); 4]>, waiting: Vec<u8>, last: usize, since: i64, their_life: Option<u8>, high: u8, got: Vec<Option<Vec<u8>>>, owe: bool } // bundles: the other understands them; copies: how many times a packet goes again, alone: even when nothing follows; lost: the share of his packets that did not come; first: the last number that came the first time it was sent; places: where groups of four bytes were in what was sent; last: where the last waiting message begins
fn put(o: &mut Vec<u8>, mut n: usize) { while n > 127 { o.push(n as u8 | 128); n >>= 7; } o.push(n as u8); }
fn get(b: &mut &[u8]) -> Option<usize> { let mut n = 0; for i in 0..3 { let (x, r) = b.split_first()?; *b = r; n |= (*x as usize & 127) << (7 * i); if *x < 128 { return Some(n); } } None }
fn check(b: &[u8]) -> u16 { let h = b.iter().fold(0x811c9dc5u32, |h, x| (h ^ *x as u32).wrapping_mul(0x01000193)); (h ^ h >> 16) as u16 }
fn place(b: &[u8]) -> usize { (u32::from_le_bytes(b[..4].try_into().unwrap()).wrapping_mul(0x9e3779b1) >> 21) as usize }
impl Pack {
    pub fn new(chance: u32) -> Pack { Pack { bundles: false, copies: 0, alone: false, again: VecDeque::new(), lost: 0.0, first: 0, life: chance as u8 & 15, number: (chance >> 8) as u8, sent: vec![None; 256], places: vec![[(0, u16::MAX); 4]; 2048], waiting: vec![], last: 0, since: 0, their_life: None, high: 0, got: vec![None; 256], owe: false } }
    /// Adds a message to those that wait; what must leave first, if there is no more room.
    pub fn add(&mut self, from: u16, to: u16, data: &[u8], now: i64) -> Option<Vec<u8>> {
        let before = if !self.waiting.is_empty() && self.waiting.len() + data.len() + 8 > FULL { self.take() } else { None }; if self.waiting.is_empty() { self.since = now; } else { // the former last one gets a length
            let head = self.waiting[self.last]; let usual = head & 3 < 2; let at = self.last + if usual { 1 } else { 5 }; let mut n = vec![]; put(&mut n, self.waiting.len() - at); self.waiting[self.last] = head & 3; self.waiting.splice(at..at, n);
        }
        self.last = self.waiting.len(); match USUAL.iter().position(|p| *p == (from, to)) { Some(i) => self.waiting.push(i as u8 | 4), None => { self.waiting.push(2 | 4); self.waiting.extend(from.to_be_bytes()); self.waiting.extend(to.to_be_bytes()); } } self.waiting.extend_from_slice(data); before
    }
    /// When what waits must leave.
    pub fn due(&self) -> Option<i64> { let new = (!self.waiting.is_empty()).then(|| self.since + WAIT); let old = if self.alone { self.again.iter().filter(|a| self.useful(a)).map(|a| a.at + APART).min() } else { None }; match (new, old) { (Some(a), Some(b)) => Some(a.min(b)), (a, b) => a.or(b) } }
    fn useful(&self, a: &Again) -> bool { a.left > 0 && self.sent[a.number as usize].as_ref().is_some_and(|s| !s.arrived) }
    /// What the other says of the line: the share of our packets that did not reach him, and whether the line is full (then more would only make it worse).
    pub fn line(&mut self, lost: f32, full: bool) { self.copies = if full || !self.bundles { 0 } else { match lost { l if l >= 0.12 => 3, l if l >= 0.05 => 2, l if l >= 0.003 => 1, _ => 0 } }; self.alone = self.copies > 0 && lost >= 0.02; if self.copies == 0 { self.again.clear(); } }
    /// The share of the other's packets that did not come here.
    pub fn lost(&self) -> f32 { self.lost }
    /// What to send now: what waits, and what is worth saying again.
    pub fn leave(&mut self, now: i64) -> Option<Vec<u8>> {
        let new = if self.waiting.is_empty() { None } else { self.take() }; let mine = new.is_some() as usize; while self.again.front().is_some_and(|a| a.left == 0 || now - a.at > STALE) { self.again.pop_front(); }
        let mut old = vec![]; let mut size = new.as_ref().map_or(0, |n| n.len()); let n = self.again.len(); for i in 0..n.saturating_sub(if self.copies > 0 { mine } else { 0 }) { if old.len() == 7 || !self.useful(&self.again[i]) || size + self.again[i].packet.len() + 3 > FULL { continue; } if new.is_none() && now < self.again[i].at + APART { continue; } let a = &mut self.again[i]; a.left -= 1; a.at = now; size += a.packet.len() + 3; old.push(a.packet.clone()); }
        if old.is_empty() { return new; } let mut o = vec![0x80 | old.len() as u8]; for p in old { put(&mut o, p.len()); o.extend(p); } if let Some(n) = new { o.extend(n); } Some(o)
    }
    /// The packet to send now.
    pub fn take(&mut self) -> Option<Vec<u8>> {
        if self.waiting.is_empty() { return None; } let body = std::mem::take(&mut self.waiting); self.number = self.number.wrapping_add(1); let n = self.number; self.sent[n.wrapping_sub(BACK + 1) as usize] = None; self.sent[n as usize] = None;
        let mut o = vec![0xc0 | self.life, n]; if self.owe { o[0] |= 32; self.owe = false; o.push(self.high); o.push((0..8).filter(|i| self.got[self.high.wrapping_sub(i + 1) as usize].is_some()).fold(0, |m, i| m | 1 << i)); }
        let small = self.shorten(&body, n); if small.len() + 2 < body.len() { o[0] |= 16; o.extend(check(&body).to_be_bytes()); o.extend(small); } else { o.extend_from_slice(&body); } if body.len() <= FULL + 300 { self.sent[n as usize] = Some(Sent { body, arrived: false }); if self.copies > 0 { if self.again.len() > 15 { self.again.pop_front(); } self.again.push_back(Again { number: n, packet: o.clone(), at: self.since + WAIT, left: self.copies }); } } Some(o)
    }
    /// Runs of bytes as they are (0nnnnnnn: n + 1 of them), or already there (1nnnnnnn: n + 5 of them, how many packets back, where).
    fn shorten(&mut self, b: &[u8], n: u8) -> Vec<u8> {
        let mut o = vec![]; let mut plain = 0; let mut i = 0; let flush = |o: &mut Vec<u8>, r: &[u8]| for c in r.chunks(128) { o.push(c.len() as u8 - 1); o.extend_from_slice(c); };
        while i < b.len() {
            let mut best = (0, 0, 0); if i + SHORTEST <= b.len() { for (k, at) in self.places[place(&b[i..])] { let back = n.wrapping_sub(k); let at = at as usize; let there = if back == 0 { &b[..i] } else { match &self.sent[k as usize] { Some(s) if s.arrived && back <= BACK => &s.body[..], _ => continue } }; if at >= there.len() { continue; } let l = there[at..].iter().zip(&b[i..]).take(127 + SHORTEST).take_while(|(x, y)| x == y).count(); if l > best.0 { best = (l, back as usize, at); } } }
            let step = if best.0 >= SHORTEST { flush(&mut o, &b[plain..i]); o.push(128 | (best.0 - SHORTEST) as u8); o.push(best.1 as u8); put(&mut o, best.2); plain = i + best.0; best.0 } else { 1 };
            for j in i..i + step { if j + 4 <= b.len() && j < u16::MAX as usize { let p = &mut self.places[place(&b[j..])]; p.rotate_right(1); p[0] = (n, j as u16); } } i += step;
        } flush(&mut o, &b[plain..]); o
    }
    fn restore(&self, mut b: &[u8], n: u8) -> Result<Vec<u8>, Trouble> {
        use Trouble::*; let mut o: Vec<u8> = vec![]; while let Some((c, r)) = b.split_first() {
            b = r; if *c < 128 { let (x, r) = b.split_at_checked(*c as usize + 1).ok_or(Garbage)?; o.extend_from_slice(x); b = r; } else {
                let l = (*c & 127) as usize + SHORTEST; let (back, r) = b.split_first().ok_or(Garbage)?; b = r; let at = get(&mut b).ok_or(Garbage)?; if *back > BACK { return Err(Garbage); }
                let part = if *back == 0 { o.get(at..at + l).ok_or(Garbage)?.to_vec() } else { self.got[n.wrapping_sub(*back) as usize].as_ref().and_then(|g| g.get(at..at + l)).ok_or(Missing)?.to_vec() }; o.extend(part);
            } if o.len() > 65536 { return Err(Garbage); }
        } Ok(o)
    }
    /// The messages of whatever came, in the order they were said, each of them once.
    pub fn read(&mut self, b: &[u8]) -> Result<Vec<Said>, Trouble> {
        if !is_bundle(b) { return self.open(b, true); } let mut r = &b[1..]; let mut v = vec![]; for _ in 0..b[0] & 7 { let l = get(&mut r).ok_or(Trouble::Garbage)?; let (p, x) = r.split_at_checked(l).ok_or(Trouble::Garbage)?; r = x; if let Ok(s) = self.open(p, false) { v.extend(s); } }
        if !r.is_empty() { match self.open(r, true) { Ok(s) => v.extend(s), Err(e) if v.is_empty() => return Err(e), Err(_) => {} } } Ok(v)
    }
    /// The messages of a packet received; `new`: it is said for the first time, and tells how good the line is.
    fn open(&mut self, b: &[u8], new: bool) -> Result<Vec<Said>, Trouble> {
        use Trouble::*; if b.len() < 2 || !is_packet(b) { return Err(Garbage); } let (life, n) = (b[0] & 15, b[1]); let mut r = &b[2..];
        if self.their_life != Some(life) { self.their_life = Some(life); self.got.fill(None); self.high = n.wrapping_sub(1); self.first = self.high; } // someone new, or back from a silence
        let told = if b[0] & 32 != 0 { let (x, y) = r.split_at_checked(2).ok_or(Garbage)?; r = y; Some((x[0], x[1])) } else { None };
        let body = if b[0] & 16 != 0 { let (c, y) = r.split_at_checked(2).ok_or(Garbage)?; let o = self.restore(y, n)?; if check(&o).to_be_bytes() != *c { return Err(Missing); } o } else { r.to_vec() };
        if let Some((high, before)) = told { for i in 0..9u8 { if i == 0 || before >> (i - 1) & 1 != 0 { let index = high.wrapping_sub(i) as usize; if let Some(s) = self.sent.get_mut(index).and_then(Option::as_mut) { s.arrived = true; } } } }
        let ahead = n.wrapping_sub(self.high); if new { match n.wrapping_sub(self.first) { a @ 1..128 => { for _ in 1..a.min(16) { self.lost += (1.0 - self.lost) / MEMORY; } self.lost -= self.lost / MEMORY; self.first = n; } 240.. => self.lost = (self.lost - 1.0 / MEMORY).max(0.0), _ => {} } } // late is not lost
        if !(1..128).contains(&ahead) && self.got[n as usize].as_ref() == Some(&body) { self.owe = true; return Ok(vec![]); } if ahead < 128 { for i in 1..=ahead { self.got[self.high.wrapping_add(i) as usize] = None; } self.high = n; } self.owe = true;
        let mut v = vec![]; let mut r = &body[..]; loop {
            let (h, x) = r.split_first().ok_or(Garbage)?; r = x; let (from, to) = match h & 3 { i @ (0 | 1) => USUAL[i as usize], 2 => { let (p, x) = r.split_at_checked(4).ok_or(Garbage)?; r = x; (u16::from_be_bytes([p[0], p[1]]), u16::from_be_bytes([p[2], p[3]])) } _ => return Err(Garbage) };
            if h & 4 != 0 { v.push((from, to, r.to_vec())); break; } let l = get(&mut r).ok_or(Garbage)?; let (d, x) = r.split_at_checked(l).ok_or(Garbage)?; v.push((from, to, d.to_vec())); r = x;
        } self.got[n as usize] = Some(body); Ok(v)
    }
    /// The other has forgotten all.
    pub fn forget(&mut self) { for s in self.sent.iter_mut().flatten() { s.arrived = false; } }
}
