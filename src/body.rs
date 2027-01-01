//! What kind of computer this is: one that stays on its desk, a laptop, or a console held in the hands. From what the maker wrote in its firmware, as the
//! system tells it (`sys::plate`). The installer says it, the game chooses its way of working by it (`settings::Work`), and the built-in controls get their picture.
use crate::core::stop::env;
use crate::input::gamepad::Model;
use std::sync::OnceLock;
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Shape { #[default] Desk, Laptop, Hand }
/// The maker's plate. chassis: its kind, by the numbers of the SMBIOS standard, 0 if unknown; battery: it has one.
#[derive(Clone, Default, Debug)]
pub struct Plate { pub vendor: String, pub product: String, pub family: String, pub board_vendor: String, pub board: String, pub chassis: u8, pub battery: bool }
/// hand: what its built-in controls look like, if they are known; boards: which of `BOARDS` made the motherboard.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Body { pub shape: Shape, pub hand: Option<Model>, pub name: String, pub board: Option<usize> }
/// The makers of motherboards whose setup the installer explains.
pub const BOARDS: [&str; 4] = ["ASUS", "Gigabyte", "MSI", "ASRock"];
/// Firmware left as the factory of the board made it says nothing of the computer.
fn told(t: &str) -> bool { let t = t.trim().to_lowercase(); !t.is_empty() && !["to be filled", "system product", "system manufacturer", "system version", "default string", "not applicable", "not specified", "o.e.m", "unknown", "none", "invalid"].iter().any(|w| t.contains(w)) }
impl Body {
    pub fn of(p: &Plate) -> Body {
        let all = format!("{} {} {}", p.vendor, p.product, p.family).to_lowercase(); let has = |w: &str| all.contains(w);
        let hand = if has("valve") && (has("jupiter") || has("galileo")) || has("steam deck") { Some(Some((Model::SteamDeck, "Steam Deck"))) } else if has("rog") && has("ally") { Some(Some((Model::RogAlly, if has("xbox ally x") { "ROG Xbox Ally X" } else if has("xbox ally") { "ROG Xbox Ally" } else if has("ally x") { "ROG Ally X" } else { "ROG Ally" }))) }
            else if has("legion go") || has("lenovo") && ["83e1", "83l3", "83n6", "83q2", "83q3", "83n0", "83n1"].iter().any(|n| has(n)) { Some(Some((Model::LegionGo, "Legion Go"))) } else if has("gpd") && (has("g1618") || has("win 4")) { Some(Some((Model::GpdWin4, "GPD Win 4"))) }
            else if ["ayaneo", "onexplayer", "one-netbook", "ayn loki", "claw a1m", "claw 7", "claw 8", "claw a8", "zotac gaming zone", "gpd g1617", "gpd g1619"].iter().any(|n| has(n)) || p.chassis == 11 { Some(None) } else { None };
        let vendor = |v: &str| { let v = v.to_lowercase(); [v.contains("asus"), v.contains("gigabyte"), v.contains("micro-star") || v.starts_with("msi"), v.contains("asrock")].iter().position(|b| *b) };
        let full = if told(&p.product) { let v = p.vendor.trim(); let first = v.split([' ', ',']).next().unwrap_or(""); if !told(v) || p.product.to_lowercase().starts_with(&first.to_lowercase()) { p.product.trim().into() } else { format!("{first} {}", p.product.trim()) } } else { String::new() };
        let shape = if hand.is_some() { Shape::Hand } else { match p.chassis { 8 | 9 | 10 | 14 | 30 | 31 | 32 => Shape::Laptop, 3..=7 | 13 | 15 | 16 | 17 | 23 | 24 | 34..=36 => Shape::Desk, _ => if p.battery { Shape::Laptop } else { Shape::Desk } } };
        Body { shape, name: hand.flatten().map_or(full, |h| h.1.into()), hand: hand.flatten().map(|h| h.0), board: vendor(&p.board_vendor) }
    }
    pub fn portable(&self) -> bool { self.shape != Shape::Desk }
}
/// This one. PS2RT_BODY=deck, ally, win4, legion, laptop or desk: diagnosis.
pub fn mine() -> &'static Body {
    static MINE: OnceLock<Body> = OnceLock::new(); MINE.get_or_init(|| { let hand = |m: Model, n: &str| Body { shape: Shape::Hand, hand: Some(m), name: n.into(), board: None }; match env("PS2RT_BODY").as_deref() {
        Some("deck") => hand(Model::SteamDeck, "Steam Deck"), Some("ally") => hand(Model::RogAlly, "ROG Ally X"), Some("win4") => hand(Model::GpdWin4, "GPD Win 4"), Some("legion") => hand(Model::LegionGo, "Legion Go"), Some("laptop") => Body { shape: Shape::Laptop, ..Default::default() }, Some("desk") => Body::default(), _ => Body::of(&crate::sys::plate()) } })
}
/// The kind of chassis in the raw tables of the firmware (the third sort of them), as Windows hands them over.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn chassis(raw: &[u8]) -> u8 {
    let mut t = raw.get(8..).unwrap_or(&[]); while t.len() > 5 && t[1] >= 4 { if t[0] == 3 { return t[5] & 0x7f; } let mut at = t[1] as usize; while at + 1 < t.len() && t[at..at + 2] != [0, 0] { at += 1; } t = t.get(at + 2..).unwrap_or(&[]); } 0
}
