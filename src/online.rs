//! The port's page for playing over the Internet: the player's own code, a friend's, and who is there. The game's own
//! screens take over from there, exactly as on a local network.
use crate::game::language::LANGUAGES;
use crate::input::{CIRCLE, CROSS, DOWN, LEFT, PadState, RIGHT, SQUARE, START, TRIANGLE, UP};
use crate::menu::{DIM, GOLD, PALE, VIOLET, YELLOW};
use crate::net::code::{self, LENGTH, LETTERS};
use crate::net::link::Seen;
use crate::net::router::{Door, Way};
use crate::video::overlay::{Color, Sheet};
use std::net::SocketAddrV4;
const BLUE: Color = [0.055, 0.085, 0.15, 0.96];
const GREEN: Color = [0.45, 0.90, 0.50, 1.0];
const RED: Color = [1.0, 0.52, 0.42, 1.0];
const COLUMNS: usize = 8;
/// Texts in the order of `LANGUAGES`: English, French, German, Spanish, Italian, Russian, Portuguese.
type Words = [&'static str; 7];
const TITLE: Words = ["PLAY ONLINE", "JOUER EN LIGNE", "ONLINE SPIELEN", "JUGAR EN LÍNEA", "GIOCA ONLINE", "ИГРА ПО СЕТИ", "JOGAR ONLINE"];
const YOURS: Words = ["Your player code: give it to your friends", "Ton identifiant de joueur : donne-le à tes amis", "Dein Spielercode: Gib ihn deinen Freunden", "Tu código de jugador: dáselo a tus amigos", "Il tuo codice giocatore: dallo ai tuoi amici", "Твой код игрока: сообщи его друзьям", "O teu código de jogador: dá-o aos teus amigos"];
const LOOKING: Words = ["Looking for your Internet address…", "Recherche de ton adresse Internet…", "Deine Internetadresse wird gesucht…", "Buscando tu dirección de Internet…", "Ricerca del tuo indirizzo Internet…", "Поиск твоего адреса в Интернете…", "A procurar o teu endereço de Internet…"];
const OPEN: Words = ["Ready: your friends can join you with this code.", "Prêt : tes amis peuvent te rejoindre avec ce code.", "Bereit: Deine Freunde können dir mit diesem Code beitreten.", "Listo: tus amigos pueden unirse a ti con este código.", "Pronto: i tuoi amici possono raggiungerti con questo codice.", "Готово: друзья могут присоединиться по этому коду.", "Pronto: os teus amigos podem juntar-se a ti com este código."];
const CLOSED: Words = ["Your router blocks calls: you and your friend must each enter the other's code.", "Ta box bloque les appels : ton ami et toi devez entrer chacun le code de l'autre.", "Dein Router blockiert Anrufe: Ihr müsst beide den Code des anderen eingeben.", "Tu router bloquea las llamadas: cada uno debe introducir el código del otro.", "Il tuo router blocca le chiamate: ognuno deve inserire il codice dell'altro.", "Роутер блокирует вызовы: каждый должен ввести код другого.", "O teu router bloqueia as chamadas: cada um deve introduzir o código do outro."];
const STRICT: Words = ["Your connection lets nobody in: enter the code of a friend whose screen says “Ready”.", "Ta connexion ne laisse entrer personne : entre le code d'un ami dont l'écran affiche « Prêt ».", "Deine Verbindung lässt niemanden herein: Gib den Code eines Freundes ein, bei dem „Bereit“ steht.", "Tu conexión no deja entrar a nadie: introduce el código de un amigo cuya pantalla diga «Listo».", "La tua connessione non fa entrare nessuno: inserisci il codice di un amico che vede “Pronto”.", "Твоё соединение никого не впускает: введи код друга, у которого написано «Готово».", "A tua ligação não deixa entrar ninguém: introduz o código de um amigo cujo ecrã diga «Pronto»."];
const NOTHING: Words = ["No Internet connection.", "Pas de connexion à Internet.", "Keine Internetverbindung.", "Sin conexión a Internet.", "Nessuna connessione a Internet.", "Нет подключения к Интернету.", "Sem ligação à Internet."];
const JOIN: Words = ["Join a friend", "Rejoindre un ami", "Einem Freund beitreten", "Unirse a un amigo", "Raggiungi un amico", "Присоединиться к другу", "Juntar-me a um amigo"];
const AGAIN: Words = ["Call again", "Rappeler", "Erneut anrufen", "Volver a llamar", "Richiama", "Вызвать снова", "Ligar de novo a"];
const COPY: Words = ["Copy my code", "Copier mon identifiant", "Meinen Code kopieren", "Copiar mi código", "Copia il mio codice", "Скопировать мой код", "Copiar o meu código"];
const COPIED: Words = ["Copied: paste it into a message.", "Copié : colle-le dans un message.", "Kopiert: Füge ihn in eine Nachricht ein.", "Copiado: pégalo en un mensaje.", "Copiato: incollalo in un messaggio.", "Скопировано: вставь его в сообщение.", "Copiado: cola-o numa mensagem."];
const GO: Words = ["Go on: create or join a race", "Continuer : créer ou joindre une partie", "Weiter: Rennen erstellen oder beitreten", "Continuar: crear una carrera o unirse", "Continua: crea una gara o partecipa", "Дальше: создать гонку или войти в неё", "Continuar: criar uma corrida ou entrar"];
const BACK: Words = ["Back", "Retour", "Zurück", "Volver", "Indietro", "Назад", "Voltar"];
const NOBODY: Words = ["Nobody is connected to you yet.", "Personne n'est encore connecté avec toi.", "Noch ist niemand mit dir verbunden.", "Todavía no hay nadie conectado contigo.", "Nessuno è ancora collegato con te.", "С тобой пока никто не соединён.", "Ainda ninguém está ligado a ti."];
const PRESENT: Words = ["Players connected to you:", "Joueurs connectés avec toi :", "Mit dir verbundene Spieler:", "Jugadores conectados contigo:", "Giocatori collegati con te:", "Соединено игроков:", "Jogadores ligados a ti:"];
const CALLING: Words = ["Calling your friend…", "Appel de ton ami…", "Dein Freund wird angerufen…", "Llamando a tu amigo…", "Chiamata al tuo amico…", "Вызываем друга…", "A ligar ao teu amigo…"];
const SILENT: Words = ["No answer. Is your friend's page “Play online” open? If so, let your friend enter your code too.", "Pas de réponse. Ton ami a-t-il ouvert sa page « En ligne » ? Si oui, qu'il entre aussi ton code.", "Keine Antwort. Ist die Online-Seite deines Freundes offen? Dann soll er auch deinen Code eingeben.", "Sin respuesta. ¿Tu amigo tiene abierta su página en línea? Si es así, que introduzca también tu código.", "Nessuna risposta. Il tuo amico ha aperto la pagina online? Se sì, inserisca anche il tuo codice.", "Нет ответа. У друга открыта эта страница? Если да, пусть он тоже введёт твой код.", "Sem resposta. O teu amigo tem a página online aberta? Se sim, que introduza também o teu código."];
const ENTER: Words = ["YOUR FRIEND'S CODE", "IDENTIFIANT DE TON AMI", "CODE DEINES FREUNDES", "CÓDIGO DE TU AMIGO", "CODICE DEL TUO AMICO", "КОД ДРУГА", "CÓDIGO DO TEU AMIGO"];
const ERASE: Words = ["Erase", "Effacer", "Löschen", "Borrar", "Cancella", "Стереть", "Apagar"];
const PASTE: Words = ["Paste", "Coller", "Einfügen", "Pegar", "Incolla", "Вставить", "Colar"];
const WRONG: Words = ["This code does not exist: check each letter.", "Cet identifiant n'existe pas : vérifie chaque lettre.", "Diesen Code gibt es nicht: Prüfe jeden Buchstaben.", "Este código no existe: comprueba cada letra.", "Questo codice non esiste: controlla ogni lettera.", "Такого кода нет: проверь каждую букву.", "Este código não existe: verifica cada letra."];
const OWN: Words = ["This is your own code: enter your friend's.", "C'est ton propre code : entre celui de ton ami.", "Das ist dein eigener Code: Gib den deines Freundes ein.", "Este es tu propio código: introduce el de tu amigo.", "Questo è il tuo codice: inserisci quello del tuo amico.", "Это твой собственный код: введи код друга.", "Este é o teu próprio código: introduz o do teu amigo."];
const HELP: Words = ["Cross or Enter: accept      Triangle or Escape: back", "Croix ou Entrée : valider      Triangle ou Échap : retour", "Kreuz oder Enter: bestätigen      Dreieck oder Escape: zurück", "Cruz o Intro: aceptar      Triángulo o Escape: volver", "Croce o Invio: conferma      Triangolo o Esc: indietro", "Крест или Enter: выбрать      Треугольник или Escape: назад", "Cruz ou Enter: aceitar      Triângulo ou Escape: voltar"];
const TYPE: Words = ["You can also type it on the keyboard, or paste it with Ctrl+V. Square: erase", "Tu peux aussi le taper au clavier, ou le coller avec Ctrl+V. Carré : effacer", "Auch per Tastatur oder mit Strg+V. Quadrat: löschen", "También con el teclado, o pegándolo con Ctrl+V. Cuadrado: borrar", "Anche con la tastiera, o incollandolo con Ctrl+V. Quadrato: cancella", "Можно набрать на клавиатуре или вставить: Ctrl+V. Квадрат: стереть", "Também com o teclado, ou colando com Ctrl+V. Quadrado: apagar"];
const SHARE: Words = ["This code contains your Internet address: only give it to people you trust.", "Ce code contient ton adresse Internet : ne le donne qu'à des gens de confiance.", "Dieser Code enthält deine Internetadresse: Gib ihn nur Leuten, denen du vertraust.", "Este código contiene tu dirección de Internet: dáselo solo a gente de confianza.", "Questo codice contiene il tuo indirizzo Internet: dallo solo a persone fidate.", "В коде — твой адрес в Интернете: давай его только тем, кому доверяешь.", "Este código contém o teu endereço de Internet: dá-o só a pessoas de confiança."];
/// What the router did; # stands for the port, @ for the language it was asked in.
const BY_ROUTER: Words = ["Port # opened automatically by your router (@).", "Port # ouvert automatiquement par ta box (@).", "Port # automatisch von deinem Router geöffnet (@).", "Puerto # abierto automáticamente por tu router (@).", "Porta # aperta automaticamente dal tuo router (@).", "Порт # открыт роутером автоматически (@).", "Porta # aberta automaticamente pelo teu router (@)."];
const REFUSED: Words = ["Your router opened no port: turn on UPnP in its settings, or send UDP port # to this PC.", "Ta box n'a pas ouvert le port : active l'UPnP dans ses réglages, ou redirige le port UDP # vers ce PC.", "Dein Router hat keinen Port geöffnet: Schalte dort UPnP ein oder leite UDP-Port # an diesen PC weiter.", "Tu router no abrió el puerto: activa UPnP en sus ajustes o redirige el puerto UDP # a este PC.", "Il router non ha aperto la porta: attiva UPnP nelle sue impostazioni o inoltra la porta UDP # a questo PC.", "Роутер не открыл порт: включи UPnP в его настройках или перенаправь UDP-порт # на этот ПК.", "O router não abriu a porta: ativa o UPnP nas definições dele ou encaminha a porta UDP # para este PC."];
const LOSES: Words = ["# % lost", "# % de pertes", "# % Verlust", "# % perdido", "# % persi", "потери # %", "# % perdidos"];
/// What the rest of the program has to do after a step.
#[derive(Clone, PartialEq, Debug)]
pub enum Wish { Nothing, Call(SocketAddrV4, String), Copy(String), Paste, Go, Close }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Row { Join, Again, Copy, Go, Back }
/// What the network says now.
#[derive(Clone, Default)]
pub struct Now { pub door: Door, pub way: Way, pub port: u16, pub players: Vec<Seen>, pub calling: bool }
#[derive(Default)]
pub struct Online { open: bool, at: usize, typed: Option<String>, cursor: usize, held: u16, repeat: u32, note: Option<(&'static Words, Color)>, called: bool, pub last: String, pub language: usize, pub now: Now } // last: the friend called last, as a code; called: a call went out and nobody has answered yet
impl Online {
    pub fn is_open(&self) -> bool { self.open }
    pub fn open(&mut self) { self.open = true; self.at = 0; self.typed = None; self.held = !0; self.note = None; self.called = false; }
    fn w(&self, t: &Words) -> &'static str { t[self.language.min(LANGUAGES.len() - 1)] }
    fn rows(&self) -> Vec<Row> { let mut v = vec![Row::Join]; if self.last.len() == LENGTH { v.push(Row::Again); } v.extend([Row::Copy, Row::Go, Row::Back]); v }
    fn mine(&self) -> Option<String> { self.now.door.at().map(code::of) }
    fn call(&mut self, t: &str) -> Wish {
        let Some(a) = code::read(t) else { self.note = Some((&WRONG, RED)); return Wish::Nothing }; if self.now.door.at() == Some(a) { self.note = Some((&OWN, RED)); return Wish::Nothing; }
        self.typed = None; self.note = None; self.called = true; self.last = code::clean(t); self.at = 0; self.held = !0; Wish::Call(a, self.last.clone())
    }
    /// Letters typed or pasted. Outside of the entry, pasting a whole code opens it.
    pub fn write(&mut self, t: &str) -> Wish {
        if !self.open || t.is_empty() { return Wish::Nothing; } let new = code::clean(t); if self.typed.is_none() { if new.len() < LENGTH { return Wish::Nothing; } self.typed = Some(String::new()); } let all = self.typed.as_mut().unwrap(); if new.len() == LENGTH { all.clear(); } if all.len() == LENGTH { return Wish::Nothing; }
        all.push_str(&new); all.truncate(LENGTH); self.note = None; if all.len() == LENGTH { let t = all.clone(); return self.call(&t); } Wish::Nothing
    }
    fn erase(&mut self) { if let Some(t) = &mut self.typed { t.pop(); self.note = None; } }
    /// A key of the keyboard: only the one that erases means something of its own.
    pub fn key(&mut self, place: u32) { if place == 14 { self.erase(); } }
    /// One picture.
    pub fn step(&mut self, p: &PadState, keys: u16) -> Wish {
        let mut b = p.buttons | keys; if p.lx < 48 { b |= LEFT; } if p.lx > 208 { b |= RIGHT; } if p.ly < 48 { b |= UP; } if p.ly > 208 { b |= DOWN; }
        let mut new = b & !self.held; self.held = if self.held == !0 && b != 0 { !0 } else { b }; let way = b & (UP | DOWN | LEFT | RIGHT); if way != 0 && new & way == 0 { self.repeat += 1; if self.repeat > 24 && self.repeat % 5 == 0 { new |= way; } } else { self.repeat = 0; }
        if self.called { if self.now.players.iter().any(|p| p.direct) { self.called = false; self.note = None; } else { self.note = Some(if self.now.calling { (&CALLING, YELLOW) } else { (&SILENT, RED) }); } }
        if self.typed.is_some() {
            let n = LETTERS.len() + 2; if new & LEFT != 0 { self.cursor = (self.cursor + n - 1) % n; } if new & RIGHT != 0 { self.cursor = (self.cursor + 1) % n; }
            if new & DOWN != 0 { self.cursor = match self.cursor { c if c + COLUMNS < LETTERS.len() => c + COLUMNS, c if c < LETTERS.len() => LETTERS.len() + (c % COLUMNS >= COLUMNS / 2) as usize, c => (c - LETTERS.len()) * COLUMNS / 2 }; }
            if new & UP != 0 { self.cursor = match self.cursor { c if c >= LETTERS.len() => LETTERS.len() - COLUMNS + (c - LETTERS.len()) * COLUMNS / 2, c if c >= COLUMNS => c - COLUMNS, c => LETTERS.len() + (c >= COLUMNS / 2) as usize }; }
            if new & (TRIANGLE | CIRCLE) != 0 { self.typed = None; self.note = None; } else if new & SQUARE != 0 { self.erase(); }
            else if new & CROSS != 0 && keys & CROSS == 0 || new & CROSS != 0 && self.cursor >= LETTERS.len() { match self.cursor { c if c < LETTERS.len() => return self.write(std::str::from_utf8(&LETTERS[c..c + 1]).unwrap()), c if c == LETTERS.len() => self.erase(), _ => return Wish::Paste } }
            else if new & CROSS != 0 { let t = self.typed.clone().unwrap(); if !t.is_empty() { return self.call(&t); } return self.write(std::str::from_utf8(&LETTERS[self.cursor..self.cursor + 1]).unwrap()); } // Enter: what is typed, or the letter under the cursor when nothing is
            return Wish::Nothing;
        }
        let rows = self.rows(); let n = rows.len(); if new & UP != 0 { self.at = (self.at + n - 1) % n; } if new & DOWN != 0 { self.at = (self.at + 1) % n; } self.at = self.at.min(n - 1);
        if new & (TRIANGLE | CIRCLE) != 0 { self.open = false; return Wish::Close; } if new & START != 0 { self.open = false; return Wish::Go; } if new & CROSS == 0 { return Wish::Nothing; }
        match rows[self.at] {
            Row::Join => { self.typed = Some(String::new()); self.cursor = 0; self.note = None; Wish::Nothing } Row::Again => { let t = self.last.clone(); self.call(&t) }
            Row::Copy => match self.mine() { Some(c) => { self.note = Some((&COPIED, GREEN)); self.called = false; Wish::Copy(c) } None => Wish::Nothing },
            Row::Go => { self.open = false; Wish::Go } Row::Back => { self.open = false; Wish::Close }
        }
    }
    pub fn draw(&self, o: &mut Sheet) {
        if !self.open { return; } let (w, h) = (1240.0, 860.0); let (x, y) = (-w / 2.0, 540.0 - h / 2.0);
        o.box_(-2000.0, 0.0, 4000.0, 1080.0, 0.0, [0.0, 0.0, 0.0, 0.45]); o.box_(x - 9.0, y - 9.0, w + 18.0, h + 18.0, 26.0, [0.22, 0.15, 0.02, 1.0]); o.box_(x - 6.0, y - 6.0, w + 12.0, h + 12.0, 24.0, GOLD); o.box_(x, y, w, h, 18.0, [0.02, 0.03, 0.06, 1.0]); o.box_(x + 2.0, y + 2.0, w - 4.0, h - 4.0, 17.0, BLUE);
        o.text(0.0, y + 62.0, 40.0, 0.5, w - 60.0, YELLOW, self.w(if self.typed.is_some() { &ENTER } else { &TITLE })); o.box_(x + 40.0, y + 84.0, w - 80.0, 2.0, 0.0, [0.80, 0.60, 0.14, 0.6]);
        let cells = |o: &mut Sheet, top: f32, size: f32, t: &str, here: usize| { let step = size * 1.14; let gap = size * 0.42; let all = step * LENGTH as f32 + gap * 2.0 - (step - size); for i in 0..LENGTH { let cx = -all / 2.0 + i as f32 * step + (i / 4) as f32 * gap; o.box_(cx, top, size, size * 1.22, 9.0, if i == here { YELLOW } else { [0.80, 0.60, 0.14, 0.75] }); o.box_(cx + 2.0, top + 2.0, size - 4.0, size * 1.22 - 4.0, 8.0, [0.02, 0.03, 0.07, 1.0]); if let Some(c) = t.get(i..i + 1) { o.text(cx + size / 2.0, top + size * 0.88, size * 0.74, 0.5, size, PALE, c); } } };
        if let Some(t) = &self.typed {
            cells(o, y + 124.0, 74.0, t, t.len()); let (cw, ch) = (112.0, 72.0); let left = -cw * COLUMNS as f32 / 2.0; let top = y + 262.0;
            for (i, l) in LETTERS.iter().enumerate() { let (cx, cy) = (left + (i % COLUMNS) as f32 * cw, top + (i / COLUMNS) as f32 * ch); let on = i == self.cursor; o.box_(cx + 4.0, cy + 4.0, cw - 8.0, ch - 8.0, 9.0, if on { [0.48, 0.33, 0.86, 1.0] } else { [0.10, 0.14, 0.24, 1.0] }); o.text(cx + cw / 2.0, cy + 49.0, 38.0, 0.5, cw, if on { YELLOW } else { PALE }, std::str::from_utf8(std::slice::from_ref(l)).unwrap()); }
            for (i, t) in [&ERASE, &PASTE].into_iter().enumerate() { let (cx, cy, half) = (left + i as f32 * cw * 4.0, top + 4.0 * ch, cw * 4.0); let on = self.cursor == LETTERS.len() + i; o.box_(cx + 4.0, cy + 4.0, half - 8.0, ch - 8.0, 9.0, if on { [0.48, 0.33, 0.86, 1.0] } else { [0.10, 0.14, 0.24, 1.0] }); o.text(cx + half / 2.0, cy + 47.0, 30.0, 0.5, half - 20.0, if on { YELLOW } else { PALE }, self.w(t)); }
            if let Some((t, c)) = self.note { o.text(0.0, y + h - 118.0, 28.0, 0.5, w - 80.0, c, self.w(t)); } o.text(0.0, y + h - 66.0, 23.0, 0.5, w - 60.0, DIM, self.w(&TYPE));
        } else {
            o.text(0.0, y + 132.0, 27.0, 0.5, w - 80.0, PALE, self.w(&YOURS)); let mine = self.mine().unwrap_or_default().replace('-', ""); cells(o, y + 158.0, 74.0, &mine, usize::MAX);
            let (t, c) = match self.now.door { Door::Looking => (&LOOKING, YELLOW), Door::Open(_) => (&OPEN, GREEN), Door::Closed { strict: false, .. } => (&CLOSED, YELLOW), Door::Closed { .. } => (&STRICT, YELLOW), Door::Nothing => (&NOTHING, RED) }; o.text(0.0, y + 292.0, 27.0, 0.5, w - 70.0, c, self.w(t));
            match self.now.way { Way::Opened(l, p) => o.text(0.0, y + 324.0, 21.0, 0.5, w - 70.0, GREEN, &self.w(&BY_ROUTER).replace('#', &p.to_string()).replace('@', l)), Way::Refused if matches!(self.now.door, Door::Closed { .. }) => o.text(0.0, y + 324.0, 21.0, 0.5, w - 70.0, YELLOW, &self.w(&REFUSED).replace('#', &self.now.port.to_string())), _ => {} }
            if !mine.is_empty() { o.text(0.0, y + 354.0, 21.0, 0.5, w - 70.0, DIM, self.w(&SHARE)); }
            for (i, r) in self.rows().iter().enumerate() { let ly = y + 420.0 + i as f32 * 56.0; let on = i == self.at; if on { o.box_(x + 180.0, ly - 39.0, w - 360.0, 52.0, 10.0, VIOLET); } let t = match r { Row::Join => self.w(&JOIN).to_string(), Row::Again => format!("{} {}-{}-{}", self.w(&AGAIN), &self.last[..4], &self.last[4..8], &self.last[8..]), Row::Copy => self.w(&COPY).into(), Row::Go => self.w(&GO).into(), Row::Back => self.w(&BACK).into() }; o.text(0.0, ly, 31.0, 0.5, w - 400.0, if on { YELLOW } else if *r == Row::Copy && mine.is_empty() { [0.36, 0.40, 0.50, 1.0] } else { PALE }, &t); }
            let there = &self.now.players; let line = if there.is_empty() { self.w(&NOBODY).to_string() } else { format!("{} {}   ({})", self.w(&PRESENT), there.len(), there.iter().map(|p| if p.direct { if p.lost > 0 { format!("{} ms, {}", p.delay_ms.max(1), self.w(&LOSES).replace('#', &p.lost.to_string())) } else { format!("{} ms", p.delay_ms.max(1)) } } else { "…".into() }).collect::<Vec<_>>().join("   ")) };
            o.text(0.0, y + h - 132.0, 28.0, 0.5, w - 70.0, if there.is_empty() { DIM } else { GREEN }, &line); if let Some((t, c)) = self.note { o.text(0.0, y + h - 88.0, 25.0, 0.5, w - 60.0, c, self.w(t)); } o.text(0.0, y + h - 30.0, 22.0, 0.5, w - 60.0, DIM, self.w(&HELP));
        }
    }
}
