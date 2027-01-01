//! The way in from the Internet. A house's router lets nobody in unless asked: it is asked here to pass one port on to this
//! computer, for as long as the player plays online, by the two languages routers understand (NAT-PMP and UPnP). When it
//! refuses, a public server that only answers "this is where I see you" still tells the address, and two players who call
//! each other at the same moment usually get through.
use super::link::is_near;
use crate::core::stop::env;
use crate::sys;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::Duration;
/// What the outside looks like. Open: others can call there. Closed: they are seen there, but the router stops their calls; strict: it even changes port for each of them.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Door { #[default] Looking, Open(SocketAddrV4), Closed { at: SocketAddrV4, strict: bool }, Nothing }
impl Door { pub fn at(&self) -> Option<SocketAddrV4> { match self { Door::Open(a) | Door::Closed { at: a, .. } => Some(*a), _ => None } } }
/// What came of asking the router: nobody asked it, it is being looked for, it opened that port in the language told, or it did not.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Way { #[default] Off, Looking, Opened(&'static str, u16), Refused }
/// Whom to ask; tests put their own servers there.
#[derive(Clone, Debug, PartialEq)]
pub struct Places { pub upnp: Option<SocketAddrV4>, pub pmp: Option<SocketAddrV4>, pub mirrors: Vec<String>, pub pretend: bool }
impl Places {
    /// PS2RT_ROUTER: "test" pretends that this computer alone is the Internet; "none" leaves the router alone.
    pub fn real(open_port: bool) -> Places {
        let what = env("PS2RT_ROUTER").unwrap_or_default(); let ask = open_port && what.is_empty();
        Places { upnp: ask.then_some(SocketAddrV4::new(Ipv4Addr::new(239, 255, 255, 250), 1900)), pmp: if ask { crate::sys::gateway().map(|g| SocketAddrV4::new(g, 5351)) } else { None }, mirrors: if what == "test" { vec![] } else { vec!["stun.cloudflare.com:3478".into(), "stun.l.google.com:19302".into()] }, pretend: what == "test" }
    }
    pub fn asks(&self) -> bool { self.upnp.is_some() || self.pmp.is_some() }
    /// This computer is on another network: its router is another one too.
    pub fn moved(&mut self) { if self.upnp.is_some_and(|u| u.ip().is_multicast()) { self.pmp = crate::sys::gateway().map(|g| SocketAddrV4::new(g, 5351)); } }
}
/// An address the whole Internet can reach: not one of a house, nor one an operator shares between its customers.
pub fn is_public(i: Ipv4Addr) -> bool { let o = i.octets(); !(is_near(i) || i.is_unspecified() || i.is_broadcast() || i.is_multicast() || i.is_documentation() || o[0] == 0 || o[0] == 100 && o[1] & 0xc0 == 64) }
/// A port the router passes on to us, until it is given back.
pub struct Passage { pub at: SocketAddrV4, inside: u16, by: By }
enum By { Pmp(SocketAddrV4), Upnp(Service) }
#[derive(Clone, Debug)]
struct Service { host: SocketAddrV4, path: String, kind: String, me: Ipv4Addr }
const LEASE: u32 = 3600;                         // seconds; asked again half way, so that nothing stays open if the computer stops
const SOON: Duration = Duration::from_millis(1500);
/// `on`: whether to go on looking.
pub fn open(p: &Places, inside: u16, on: &dyn Fn() -> bool) -> Option<Passage> {
    if let Some(g) = p.pmp && let Some(at) = pmp_open(g, inside, inside) { return Some(Passage { at, inside, by: By::Pmp(g) }); }
    let all: Vec<_> = find(p.upnp?, p.pmp.map(|g| *g.ip()), on).into_iter().map(|s| (s.outside(), s)).collect(); // a box for ADSL often has two of these services, and only one that is connected
    for connected in [true, false] { for (ip, s) in &all { if ip.is_some() == connected && on() && let Some(port) = s.open(inside) { return Some(Passage { at: SocketAddrV4::new(ip.unwrap_or(Ipv4Addr::UNSPECIFIED), port), inside, by: By::Upnp(s.clone()) }); } } } None
}
impl Passage {
    /// Asks for one more lease.
    pub fn renew(&self) -> bool { match &self.by { By::Pmp(g) => pmp_open(*g, self.inside, self.at.port()).is_some(), By::Upnp(s) => s.map(self.at.port(), self.inside).is_ok() } }
    pub fn language(&self) -> &'static str { match self.by { By::Pmp(_) => "NAT-PMP", By::Upnp(_) => "UPnP" } }
    /// The address of the router on the Internet may change at any time, on ADSL above all.
    pub fn look(&mut self) { let ip = match &self.by { By::Pmp(g) => pmp(*g, &[0, 0]).map(|r| Ipv4Addr::new(r[8], r[9], r[10], r[11])), By::Upnp(s) => s.outside() }; if let Some(i) = ip.filter(|i| !i.is_unspecified()) { self.at.set_ip(i); } }
    pub fn close(&self) { match &self.by { By::Pmp(g) => { pmp_map(*g, self.inside, 0, 0); } By::Upnp(s) => s.unmap(self.at.port()) } }
}
fn pmp(g: SocketAddrV4, ask: &[u8]) -> Option<Vec<u8>> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?; s.connect(g).ok()?; let mut b = [0u8; 64];
    for wait in [250, 500, 500] { s.set_read_timeout(Some(Duration::from_millis(wait))).ok()?; s.send(ask).ok()?; if let Ok(n) = s.recv(&mut b) && n >= 12 && b[0] == 0 && b[1] == ask[1] | 128 { return (b[2..4] == [0, 0]).then(|| b[..n].to_vec()); } } None
}
fn pmp_map(g: SocketAddrV4, inside: u16, outside: u16, seconds: u32) -> Option<u16> { let mut a = vec![0, 1, 0, 0]; a.extend(inside.to_be_bytes()); a.extend(outside.to_be_bytes()); a.extend(seconds.to_be_bytes()); let r = pmp(g, &a)?; (r.len() >= 16).then(|| u16::from_be_bytes([r[10], r[11]])) }
fn pmp_open(g: SocketAddrV4, inside: u16, outside: u16) -> Option<SocketAddrV4> { let r = pmp(g, &[0, 0])?; let port = pmp_map(g, inside, outside, LEASE)?; Some(SocketAddrV4::new(Ipv4Addr::new(r[8], r[9], r[10], r[11]), port)) }
/// Routers that answer the call, and the services of theirs that open ports. They are called on every network of this computer, and
/// the one we know of by its own address too: a Wi-Fi often loses calls to everybody.
fn find(at: SocketAddrV4, gate: Option<Ipv4Addr>, on: &dyn Fn() -> bool) -> Vec<Service> {
    let mut v: Vec<Service> = vec![]; let mut from = vec![Ipv4Addr::UNSPECIFIED]; if at.ip().is_multicast() { from.extend(super::link::own_addresses()); }
    let list: Vec<UdpSocket> = from.into_iter().filter_map(|i| UdpSocket::bind((i, 0)).ok()).collect(); for s in &list { let _ = s.set_multicast_ttl_v4(2); let _ = s.set_nonblocking(true); }
    let kinds = ["device:InternetGatewayDevice:1", "device:InternetGatewayDevice:2", "service:WANIPConnection:1", "service:WANPPPConnection:1"]; let mut b = [0u8; 2048]; let mut seen = vec![];
    for wait in [800, 1200, 1500] {
        for s in &list { for k in kinds { let m = format!("M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: urn:schemas-upnp-org:{k}\r\n\r\n"); let _ = s.send_to(m.as_bytes(), at); if let Some(g) = gate { let _ = s.send_to(m.as_bytes(), (g, 1900)); } } }
        if let Some(g) = gate && let Some(s) = list.first() { let _ = s.send_to(b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 1\r\nST: upnp:rootdevice\r\n\r\n", (g, 1900)); } // some only answer to that
        let end = sys::now() + wait * 1_000_000; while sys::now() < end && on() {
            let mut some = false; for s in &list {
                let Ok((n, SocketAddr::V4(from))) = s.recv_from(&mut b) else { continue }; some = true; let t = String::from_utf8_lossy(&b[..n]).into_owned();
                let Some(url) = t.lines().find_map(|l| { let (k, v) = l.split_once(':')?; k.trim().eq_ignore_ascii_case("location").then(|| v.trim().to_string()) }) else { continue }; if seen.contains(&url) { continue; } seen.push(url.clone());
                let Some((host, path)) = split(&url) else { continue }; if host.ip() != from.ip() || !is_near(*host.ip()) { continue; } // only a router of this house, speaking for itself
                v.extend(services(&url, host, &path)); if !v.is_empty() { return v; }
            } if !some { std::thread::sleep(Duration::from_millis(20)); }
        } if !on() { break; }
    } v
}
/// "http://1.2.3.4:80/x" -> address and path.
fn split(url: &str) -> Option<(SocketAddrV4, String)> { let r = url.strip_prefix("http://")?; let (h, p) = r.split_at(r.find('/').unwrap_or(r.len())); let h = if h.contains(':') { h.to_string() } else { format!("{h}:80") }; Some((h.parse().ok()?, if p.is_empty() { "/".into() } else { p.into() })) }
fn between<'a>(t: &'a str, tag: &str) -> Option<&'a str> { let a = t.find(&format!("<{tag}>"))? + tag.len() + 2; let n = t[a..].find(&format!("</{tag}>"))?; Some(t[a..a + n].trim()) }
fn services(url: &str, host: SocketAddrV4, path: &str) -> Vec<Service> { described(url, host, path).unwrap_or_default() }
fn described(url: &str, host: SocketAddrV4, path: &str) -> Option<Vec<Service>> {
    let me = match TcpStream::connect_timeout(&host.into(), SOON).ok()?.local_addr().ok()?.ip() { IpAddr::V4(i) => i, _ => return None }; let mut v: Vec<Service> = vec![]; let t = web(host, &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"))?.1; let base = between(&t, "URLBase").filter(|b| split(b).is_some_and(|s| s.0.ip() == host.ip())).unwrap_or(url);
    for want in ["WANIPConnection:2", "WANIPConnection:1", "WANPPPConnection:1"] {
        let kind = format!("urn:schemas-upnp-org:service:{want}"); for s in t.split("<service>").skip(1).filter(|s| between(s, "serviceType") == Some(&kind)) { let Some(to) = between(s, "controlURL") else { continue };
        let (host, path) = if to.starts_with("http://") { let Some(x) = split(to) else { continue }; x } else { let (h, _) = split(base)?; (h, format!("/{}", to.trim_start_matches('/'))) }; if is_near(*host.ip()) && v.len() < 6 { v.push(Service { host, path, kind: kind.clone(), me }); } }
    }
    Some(v)
}
/// One exchange with a web server: its answer's number, and its text.
fn web(to: SocketAddrV4, ask: &str) -> Option<(u16, String)> {
    let mut s = TcpStream::connect_timeout(&to.into(), SOON).ok()?; s.set_read_timeout(Some(SOON)).ok()?; s.set_write_timeout(Some(SOON)).ok()?; s.write_all(ask.as_bytes()).ok()?; let mut b = vec![]; let mut part = [0u8; 4096]; let end = sys::now() + 4_000_000_000;
    let whole = |b: &[u8]| { let t = String::from_utf8_lossy(b).to_ascii_lowercase(); let Some((h, _)) = t.split_once("\r\n\r\n") else { return false }; h.lines().find_map(|l| l.strip_prefix("content-length:")?.trim().parse::<usize>().ok()).is_some_and(|n| b.len() >= h.len() + 4 + n) };
    while b.len() < 1 << 18 && sys::now() < end && !whole(&b) { match s.read(&mut part) { Ok(0) | Err(_) => break, Ok(n) => b.extend_from_slice(&part[..n]) } }
    let t = String::from_utf8_lossy(&b).into_owned(); let (head, body) = t.split_once("\r\n\r\n")?; let n = head.split_whitespace().nth(1)?.parse().ok()?; let mut body = body.to_string();
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") { let mut o = String::new(); let mut r = body.as_str(); while let Some((n, t)) = r.split_once("\r\n") { let Ok(n) = usize::from_str_radix(n.split(';').next().unwrap_or("").trim(), 16) else { break }; if n == 0 { break; } let Some(p) = t.get(..n) else { o.push_str(t); break }; o.push_str(p); r = t[n..].trim_start_matches("\r\n"); } body = o; }
    Some((n, body))
}
impl Service {
    fn ask(&self, action: &str, with: &str) -> Result<String, u32> {
        let k = &self.kind; let b = format!("<?xml version=\"1.0\"?>\r\n<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{k}\">{with}</u:{action}></s:Body></s:Envelope>\r\n");
        match web(self.host, &format!("POST {} HTTP/1.1\r\nHost: {}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPAction: \"{k}#{action}\"\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}", self.path, self.host, b.len())) { Some((200, t)) => Ok(t), Some((_, t)) => Err(between(&t, "errorCode").and_then(|c| c.parse().ok()).unwrap_or(1)), None => Err(0) }
    }
    fn map(&self, outside: u16, inside: u16) -> Result<(), u32> {
        let with = |lease: u32| format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{outside}</NewExternalPort><NewProtocol>UDP</NewProtocol><NewInternalPort>{inside}</NewInternalPort><NewInternalClient>{}</NewInternalClient><NewEnabled>1</NewEnabled><NewPortMappingDescription>Jak X</NewPortMappingDescription><NewLeaseDuration>{lease}</NewLeaseDuration>", self.me);
        match self.ask("AddPortMapping", &with(LEASE)) { Err(e) if !matches!(e, 0 | 718 | 606) => self.ask("AddPortMapping", &with(0)), r => r }.map(|_| ()) // some only know "for ever": it is given back at the end
    }
    fn unmap(&self, outside: u16) { let _ = self.ask("DeletePortMapping", &format!("<NewRemoteHost></NewRemoteHost><NewExternalPort>{outside}</NewExternalPort><NewProtocol>UDP</NewProtocol>")); }
    fn outside(&self) -> Option<Ipv4Addr> { self.ask("GetExternalIPAddress", "").ok().and_then(|t| between(&t, "NewExternalIPAddress")?.parse().ok()).filter(|i: &Ipv4Addr| !i.is_unspecified()) }
    fn open(&self, inside: u16) -> Option<u16> {
        for i in 0..8 { match self.map(inside.wrapping_add(i * 10).max(1024), inside) { Ok(()) => return Some(inside.wrapping_add(i * 10).max(1024)), Err(718) => {} Err(_) => return None } } None // 718: that port is already someone else's
    }
}
/// The question for a mirror server ("where do you see me?"), and what its answer says.
pub fn mirror_ask(id: u64) -> Vec<u8> { let mut b = vec![0, 1, 0, 0, 0x21, 0x12, 0xa4, 0x42]; b.extend(b"JakX"); b.extend(id.to_be_bytes()); b }
pub fn mirror_answer(b: &[u8], id: u64) -> Option<SocketAddrV4> {
    if b.len() < 20 || b[..2] != [1, 1] || b[4..8] != [0x21, 0x12, 0xa4, 0x42] || b[8..12] != *b"JakX" || b[12..20] != id.to_be_bytes() { return None; } let mut r = &b[20..]; let mut plain = None;
    while r.len() >= 4 { let (kind, n) = (u16::from_be_bytes([r[0], r[1]]), u16::from_be_bytes([r[2], r[3]]) as usize); let v = r.get(4..4 + n)?; if n >= 8 && v[1] == 1 { let (p, i) = (u16::from_be_bytes([v[2], v[3]]), u32::from_be_bytes([v[4], v[5], v[6], v[7]])); match kind { 0x20 => return Some(SocketAddrV4::new((i ^ 0x2112a442).into(), p ^ 0x2112)), 1 => plain = Some(SocketAddrV4::new(i.into(), p)), _ => {} } } r = r.get(4 + n.div_ceil(4) * 4..).unwrap_or(&[]); } plain
}
pub fn resolve(name: &str) -> Option<SocketAddrV4> { name.to_socket_addrs().ok()?.find_map(|a| match a { SocketAddr::V4(a) => Some(a), _ => None }) }
