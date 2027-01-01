//! The keyboard as a controller, and the player's own arrangement of keys and buttons.
//! Keys are known by their place (Linux key codes), so the same places work on a French or an English board.
use super::*;
/// What a key can do: the sixteen buttons by bit number, then the two sticks.
pub const ACTIONS: usize = 24;
pub const STICKS: [&str; 8] = ["stick_gauche", "stick_droite", "stick_haut", "stick_bas", "vue_gauche", "vue_droite", "vue_haut", "vue_bas"];
/// Names for the settings file and the menu, by key code.
pub const KEYS: &[(u8, &str)] = &[(1, "Échap"), (2, "1"), (3, "2"), (4, "3"), (5, "4"), (6, "5"), (7, "6"), (8, "7"), (9, "8"), (10, "9"), (11, "0"), (12, ")"), (13, "="), (14, "Retour"), (15, "Tab"), (16, "A"), (17, "Z"), (18, "E"), (19, "R"), (20, "T"), (21, "Y"), (22, "U"), (23, "I"), (24, "O"), (25, "P"), (26, "^"), (27, "$"), (28, "Entrée"), (29, "Ctrl G"),
    (30, "Q"), (31, "S"), (32, "D"), (33, "F"), (34, "G"), (35, "H"), (36, "J"), (37, "K"), (38, "L"), (39, "M"), (40, "ù"), (41, "²"), (42, "Maj G"), (43, "*"), (44, "W"), (45, "X"), (46, "C"), (47, "V"), (48, "B"), (49, "N"), (50, "virgule"), (51, "point-virgule"), (52, "deux-points"), (53, "!"), (54, "Maj D"), (55, "Pavé *"), (56, "Alt"), (57, "Espace"), (58, "Verr Maj"),
    (71, "Pavé 7"), (72, "Pavé 8"), (73, "Pavé 9"), (74, "Pavé -"), (75, "Pavé 4"), (76, "Pavé 5"), (77, "Pavé 6"), (78, "Pavé +"), (79, "Pavé 1"), (80, "Pavé 2"), (81, "Pavé 3"), (82, "Pavé 0"), (83, "Pavé ."), (86, "<"), (96, "Pavé Entrée"), (97, "Ctrl D"), (98, "Pavé /"), (100, "Alt Gr"), (102, "Début"), (103, "Haut"), (104, "Page haut"), (105, "Gauche"), (106, "Droite"), (107, "Fin"), (108, "Bas"), (109, "Page bas"), (110, "Inser"), (111, "Suppr")];
pub fn key_name(code: u8) -> &'static str { KEYS.iter().find(|k| k.0 == code).map_or("?", |k| k.1) }
pub fn key_code(name: &str) -> Option<u8> { KEYS.iter().find(|k| k.1.to_lowercase() == name.to_lowercase()).map(|k| k.0) }
/// The letters that this computer's keyboard bears, by key code; the window learns them from the system. 0: unknown, the names above then serve.
pub static LAYOUT: [std::sync::atomic::AtomicU32; 128] = [const { std::sync::atomic::AtomicU32::new(0) }; 128];
pub fn learn(code: u8, c: char) { if (2..12).contains(&code) { return; } if let Some(l) = LAYOUT.get(code as usize) && !c.is_control() && !c.is_whitespace() { l.store(c.to_uppercase().next().unwrap_or(c) as u32, std::sync::atomic::Ordering::Relaxed); } }
/// What is written on a key, short enough to be drawn on it.
pub fn label(code: u8, french: bool) -> String {
    let two = |f: &'static str, e: &'static str| if french { f } else { e }; let short = match code { 1 => two("Échap", "Esc"), 14 => two("Retour", "Bksp"), 15 => "Tab", 28 => two("Entrée", "Enter"), 29 | 97 => "Ctrl", 42 | 54 => two("Maj", "Shift"), 56 => "Alt", 100 => "AltGr", 57 => two("Espace", "Space"), 58 => two("Verr", "Caps"), 69 => two("Verr", "Num"), 70 => two("Arrêt", "ScrLk"), 87 => "F11", 88 => "F12", 96 => two("Ent", "Ent"), 99 => two("Impr", "PrtSc"), 102 => two("Début", "Home"), 103 => "↑", 104 => two("Pg ↑", "PgUp"), 105 => "←", 106 => "→", 107 => two("Fin", "End"), 108 => "↓", 109 => two("Pg ↓", "PgDn"), 110 => two("Inser", "Ins"), 111 => two("Suppr", "Del"), 119 => "Pause", 125 | 126 => "Win", 127 => "Menu", 55 => "*", 74 => "-", 78 => "+", 83 => ".", 98 => "/", _ => "" }; if !short.is_empty() { return short.into(); }
    if (59..69).contains(&code) { return format!("F{}", code - 58); } if let Some(i) = [82, 79, 80, 81, 75, 76, 77, 71, 72, 73].iter().position(|k| *k == code) { return i.to_string(); }
    match LAYOUT.get(code as usize).and_then(|l| char::from_u32(l.load(std::sync::atomic::Ordering::Relaxed))) { Some(c) if c != '\0' && crate::video::overlay::known(c) => c.into(), _ if !french && code < 54 => {
            const PLAIN: &str = "  1234567890-=  QWERTYUIOP[]  ASDFGHJKL;'` \\ZXCVBNM,./"; PLAIN.chars().nth(code as usize).filter(|c| *c != ' ').map_or(key_name(code).into(), String::from) }
        _ => match code { 50 => ",".into(), 51 => ";".into(), 52 => ":".into(), _ => key_name(code).into() } }
}
pub const ENTER: u8 = 28;
pub const ESCAPE: u8 = 1;
/// `keys[action]`: up to two keys; `pad[button]`: the button of the pad, by place, that acts as this one.
#[derive(Clone, PartialEq, Debug)]
pub struct Bindings { pub keys: [[u8; 2]; ACTIONS], pub pad: [u8; 16] }
impl Default for Bindings { fn default() -> Self { Self::first(0) } }
impl Bindings {
    /// What each player starts with. The second has the numeric pad and the keys above the arrows, so that both can share one keyboard.
    pub fn first(player: usize) -> Self {
        if player == 1 { return Bindings { keys: [[98, 0], [110, 0], [111, 0], [55, 0], [104, 0], [107, 0], [109, 0], [102, 0], [71, 0], [73, 0], [79, 0], [81, 0], [74, 0], [78, 0], [82, 96], [83, 0], [75, 0], [77, 0], [72, 0], [76, 80], [0, 0], [0, 0], [0, 0], [0, 0]], ..Self::first(0) }; }
        Bindings { keys: [[15, 14], [46, 0], [47, 0], [28, 1], [103, 0], [106, 0], [108, 0], [105, 0], [42, 8], [29, 10], [22, 0], [24, 0], [23, 0], [38, 0], [57, 37], [36, 0], [30, 0], [32, 0], [17, 0], [31, 0], [33, 0], [35, 0], [20, 0], [34, 0]], pad: std::array::from_fn(|i| i as u8) }
    }
}
impl Bindings {
    /// The pad as the player arranged it.
    pub fn arrange(&self, p: PadState) -> PadState {
        let mut o = PadState { buttons: 0, l2: 0, r2: 0, press: [0; 16], ..p };
        for (b, &from) in self.pad.iter().enumerate() { if p.buttons >> from & 1 != 0 { o.buttons |= 1 << b; o.press[b] = p.press[from as usize]; let travel = match 1u16 << from { L2 => p.l2, R2 => p.r2, _ => 0 }; match 1u16 << b { L2 => o.l2 = travel, R2 => o.r2 = travel, _ => {} } } }
        o
    }
    /// The two actions swap their buttons, so that none is ever lost.
    pub fn give_button(&mut self, action: usize, from: u8) { if let Some(o) = self.pad.iter().position(|b| *b == from) { self.pad.swap(action, o); } }
}
#[derive(Clone)]
pub struct Keyboard { down: [bool; 256], menu: [bool; 256] } // menu: a menu was on screen when the key went down; it keeps that meaning until released
impl Default for Keyboard { fn default() -> Self { Keyboard { down: [false; 256], menu: [false; 256] } } }
impl Keyboard {
    pub fn key(&mut self, code: u32, down: bool, menu: bool) { let c = code as usize; if c < 256 { if down && !self.down[c] { self.menu[c] = menu; } self.down[c] = down; } }
    pub fn release(&mut self) { self.down = [false; 256]; }
    /// Is one of this player's keys held, or one of those that always work?
    pub fn used(&self, b: &Bindings) -> bool { b.keys.iter().flatten().any(|&k| k != 0 && self.down[k as usize]) || self.menu() != 0 }
    pub fn menu(&self) -> u16 { crate::menu::Menu::keys(|k| self.down[k as usize]) }
    /// `usual`: this player also has the keys that always work in menus, but for those the `other` player at the same keyboard has chosen.
    pub fn apply(&self, b: &Bindings, menu: bool, usual: bool, other: Option<&Bindings>, p: &mut PadState) {
        let on = |a: usize| b.keys[a].iter().any(|&k| k != 0 && self.down[k as usize] && !(usual && self.menu[k as usize] && (k == ENTER || k == ESCAPE)));
        for a in 0..16 { if on(a) { p.buttons |= 1 << a; } }
        // The usual keys, whatever the arrangement. Outside menus Enter is Start, and also accepts: results and messages appear in a race without a pause.
        if usual { p.buttons |= crate::menu::Menu::keys(|k| self.down[k as usize] && !other.is_some_and(|o| o.keys.iter().flatten().any(|x| *x == k)) && if k == ENTER || k == ESCAPE { self.menu[k as usize] } else { menu }); }
        if self.down[ENTER as usize] && !self.menu[ENTER as usize] && b.keys[3].contains(&ENTER) { p.buttons |= CROSS; }
        let stick = |v: &mut u8, a: usize| if on(a) != on(a + 1) { *v = if on(a) { 0 } else { 255 } };
        stick(&mut p.lx, 16); stick(&mut p.ly, 18); stick(&mut p.rx, 20); stick(&mut p.ry, 22);
    }
}
