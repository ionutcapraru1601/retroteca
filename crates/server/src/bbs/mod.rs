//! BBS-ul: aceleași ecrane prin telnet (xterm, SyncTERM), pe un Commodore (PETSCII) și în browser.

pub mod art;
mod games;
mod paint;
mod retrolab;
mod rooms;
mod term;

use crate::{store::User, Site};
use retrolab::Shelf;
use retroteca_core::model::{now, Error};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use term::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{broadcast, mpsc};
use tokio::time::timeout;

const MAX_LINES: usize = 100;
const PER_IP: usize = 5;
const IDLE: Duration = Duration::from_secs(600);

pub struct Line {
    pub rx: mpsc::Receiver<Vec<u8>>,
    pub tx: mpsc::Sender<Vec<u8>>,
}

pub enum Via {
    Telnet,
    Browser { user: Option<User>, ro: bool, cols: u16 },
}

#[derive(Clone)]
struct Here {
    name: String,
    via: &'static str,
    since: u64,
    user: Option<i64>,
    place: (&'static str, &'static str),
}

/// O replică din chat. `to` = șoaptă pentru un singur om, oriunde s-ar afla.
#[derive(Clone)]
struct Say {
    room: usize,
    from: u64,
    name: String,
    text: String,
    to: Option<String>,
    act: bool,
}

/// Cine este conectat, chatul, mesele de joc și ultimii vizitatori.
pub struct Hall {
    next: AtomicU64,
    here: Mutex<BTreeMap<u64, Here>>,
    ips: Mutex<HashMap<IpAddr, usize>>,
    last: Mutex<VecDeque<(String, &'static str, u64)>>,
    chat: broadcast::Sender<Say>,
    /// Liniile care trebuie închise pe loc.
    out: broadcast::Sender<u64>,
    /// Anunțuri de arătat unei linii la următoarea ocazie.
    notes: Mutex<HashMap<u64, VecDeque<String>>>,
    tables: Mutex<BTreeMap<u64, games::Table>>,
    /// Ultimele replici publice din chat: cine intră vede despre ce se vorbea.
    talk: Mutex<VecDeque<Say>>,
}

impl Default for Hall {
    fn default() -> Self {
        Hall { next: AtomicU64::new(1), here: Default::default(), ips: Default::default(), last: Default::default(), chat: broadcast::channel(64).0, out: broadcast::channel(64).0, notes: Default::default(), tables: Default::default(), talk: Default::default() }
    }
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Eliberează locul oricum s-ar încheia legătura.
struct Seat<'a>(&'a Hall, IpAddr, u64);

impl Hall {
    fn sit(&self, ip: IpAddr) -> Option<Seat<'_>> {
        let mut m = lock(&self.ips);
        if m.values().sum::<usize>() >= MAX_LINES || m.get(&ip).is_some_and(|n| *n >= PER_IP) {
            return None;
        }
        *m.entry(ip).or_default() += 1;
        Some(Seat(self, ip, self.next.fetch_add(1, Relaxed)))
    }

    fn lines(&self, user: i64) -> Vec<u64> {
        lock(&self.here).iter().filter(|h| h.1.user == Some(user)).map(|h| *h.0).collect()
    }

    /// Anunță toate liniile pe care se află un cont.
    fn note(&self, user: i64, text: &str) {
        for s in self.lines(user) {
            self.note_line(s, text);
        }
    }

    /// Închide toate liniile unui cont suspendat sau șters.
    pub fn kick(&self, user: i64) {
        for s in self.lines(user) {
            let _ = self.out.send(s);
        }
    }

    fn note_line(&self, seat: u64, text: &str) {
        let mut m = lock(&self.notes);
        let q = m.entry(seat).or_default();
        q.push_back(text.to_string());
        q.truncate(5);
    }
}

impl Drop for Seat<'_> {
    fn drop(&mut self) {
        let mut m = lock(&self.0.ips);
        if let Some(n) = m.get_mut(&self.1) {
            *n -= 1;
            if *n == 0 {
                m.remove(&self.1);
            }
        }
        lock(&self.0.here).remove(&self.2);
        lock(&self.0.notes).remove(&self.2);
        games::leave(self.0, self.2);
    }
}

pub async fn listen(site: Arc<Site>, l: TcpListener) {
    loop {
        match l.accept().await {
            Ok((s, a)) => {
                let _ = s.set_nodelay(true);
                tokio::spawn(telnet(site.clone(), s, a.ip()));
            }
            Err(e) => {
                eprintln!("BBS: {e}");
                tokio::time::sleep(Duration::from_millis(200)).await;
            }
        }
    }
}

async fn telnet(site: Arc<Site>, s: TcpStream, ip: IpAddr) {
    let (mut r, mut w) = s.into_split();
    let (tx_in, rx_in) = mpsc::channel(32);
    let (tx_out, mut rx_out) = mpsc::channel::<Vec<u8>>(32);
    let reader = tokio::spawn(async move {
        let mut b = [0u8; 512];
        while let Ok(n) = r.read(&mut b).await {
            if n == 0 || tx_in.send(b[..n].to_vec()).await.is_err() {
                break;
            }
        }
    });
    let writer = tokio::spawn(async move {
        while let Some(b) = rx_out.recv().await {
            // Un client care nu mai citește nu poate ține linia ocupată.
            if !matches!(timeout(Duration::from_secs(60), w.write_all(&b)).await, Ok(Ok(()))) {
                break;
            }
        }
        let _ = w.shutdown().await;
    });
    session(site, ip, Line { rx: rx_in, tx: tx_out }, Via::Telnet).await;
    reader.abort();
    let _ = writer.await;
}

/// Ziua, luna și anul, calculate din secunde (algoritmul civil al lui Hinnant).
fn date(t: u64) -> String {
    let z = (t / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{d:02}.{m:02}.{}", yoe + era * 400 + i64::from(m <= 2))
}

// ---------- Sesiunea ----------

struct Bbs<'a> {
    site: &'a Arc<Site>,
    t: Term,
    user: Option<User>,
    name: String,
    ip: IpAddr,
    seat: u64,
    since: u64,
    /// Legătura vine din pagina web.
    web: bool,
}

pub async fn session(site: Arc<Site>, ip: IpAddr, line: Line, via: Via) {
    let t = Term::new(line, IDLE);
    let Some(seat) = site.hall.sit(ip) else {
        let _ = t.raw(b"\r\nBUSY. TRY AGAIN LATER.\r\n".to_vec()).await;
        return;
    };
    let mut out = site.hall.out.subscribe();
    let mut b = Bbs { site: &site, t, user: None, name: String::new(), ip, seat: seat.2, since: now(), web: matches!(via, Via::Browser { .. }) };
    let kicked = async {
        loop {
            match out.recv().await {
                Ok(s) if s == seat.2 => return,
                Err(broadcast::error::RecvError::Closed) => std::future::pending().await,
                _ => {}
            }
        }
    };
    tokio::select! {
        _ = b.run(via) => {}
        _ = kicked => {
            let _ = b.t.clear().await;
            let text = b.t.t("Contul acesta a fost închis. Legătura se oprește aici.", "This account has been closed. The connection ends here.");
            let _ = b.t.say(RED, text).await;
        }
    }
    let _ = b.t.raw(if b.t.pet() { vec![13] } else { b"\x1b[0m\x1b[?25h\r\n".to_vec() }).await;
}

enum Pick {
    Item(usize),
    Key(char),
    Back,
    Left,
    Right,
    /// A trecut timpul cerut fără nicio tastă.
    Tick,
}

/// O intrare de meniu așezată în pagină.
struct Item {
    key: char,
    label: String,
    x: usize,
    y: usize,
    w: usize,
}

/// Un rând dintr-o listă; `more` se vede sub listă cât timp rândul este ales.
#[derive(Default)]
struct Row {
    label: String,
    note: String,
    hot: bool,
    more: String,
}

/// Câte rânduri are o pagină de listă.
const ROWS: usize = 9;

#[derive(Clone, Copy, PartialEq)]
enum Act {
    LabNews,
    World,
    Magazine,
    Reviews,
    Shop,
    Slide,
    Boards,
    Mail,
    Chat,
    Wall,
    Polls,
    Members,
    Games,
    Scores,
    Gallery,
    Files,
    News,
    Online,
    Callers,
    Stats,
    Me,
    Host,
    Help,
    Bye,
}

type Entry = (Act, char, char, &'static str, &'static str);
type Group = (&'static str, &'static str, C, &'static [Entry]);
const MENU: [Group; 4] = [
    ("RetroLab", "RetroLab", CYAN, &[
        (Act::LabNews, '1', '1', "Știri RetroLab", "RetroLab news"),
        (Act::World, '2', '2', "Știri retro din lume", "World retro news"),
        (Act::Magazine, '3', '3', "Revista RetroLab", "RetroLab magazine"),
        (Act::Reviews, '4', '4', "Recenziile fondatorilor", "The founders' reviews"),
        (Act::Shop, '5', '5', "Jocuri programART", "programART games"),
    ]),
    ("Comunitate", "Community", LIME, &[
        (Act::Boards, 'M', 'M', "Mesaje", "Messages"),
        (Act::Mail, 'P', 'P', "Poșta mea", "Private mail"),
        (Act::Chat, 'C', 'C', "Chat", "Chat"),
        (Act::Wall, 'Z', 'W', "Zidul", "The wall"),
        (Act::Polls, 'S', 'V', "Sondaje", "Polls"),
        (Act::Members, 'L', 'L', "Membri", "Members"),
    ]),
    ("Distracție", "Fun", ORANGE, &[
        (Act::Games, 'J', 'G', "Jocuri", "Games"),
        (Act::Scores, 'R', 'H', "Recorduri", "High scores"),
        (Act::Gallery, 'G', 'A', "Galeria", "Gallery"),
        (Act::Files, 'F', 'F', "Fișiere", "Files"),
    ]),
    ("Stația", "The station", SKY, &[
        (Act::News, 'A', 'B', "Avizier", "Bulletins"),
        (Act::Online, 'O', 'O', "Cine e aici", "Who is on"),
        (Act::Callers, 'U', 'U', "Ultimii veniți", "Last callers"),
        (Act::Stats, 'T', 'T', "Statistici", "Statistics"),
        (Act::Me, 'E', 'E', "Eu și setările", "My settings"),
        (Act::Host, 'Y', 'Y', "Scrie gazdei", "Write the host"),
        (Act::Help, '?', '?', "Ajutor", "Help"),
        (Act::Bye, '0', '0', "Ieșire", "Log off"),
    ]),
];

/// Deschide știrea sau reclama din banda de jos.
const SLIDE: char = '6';

impl Bbs<'_> {
    async fn run(&mut self, via: Via) -> G<()> {
        let kind = match via {
            Via::Browser { user, ro, cols } => {
                (self.t.ro, self.user) = (ro, user);
                self.t.wide = cols == 0 || cols >= 80;
                self.t.deep = true;
                // Pagina trimite și clicurile, ca meniurile să meargă cu mausul.
                self.t.raw(b"\x1b[?1000h\x1b[?1006h".to_vec()).await?;
                "browser"
            }
            Via::Telnet => self.hello().await?,
        };
        if self.t.kind == Kind::Utf8 {
            self.intro().await?;
        }
        if self.user.is_none() {
            self.login().await?;
        }
        self.name = match &self.user {
            Some(u) => u.name.clone(),
            None => format!("{}{}", self.t.t("vizitator", "guest"), self.seat),
        };
        let user = self.user.as_ref().map(|u| u.id);
        lock(&self.site.hall.here).insert(self.seat, Here { name: self.name.clone(), via: kind, since: now(), user, place: ("Meniu", "Menu") });
        {
            let mut l = lock(&self.site.hall.last);
            l.push_front((self.name.clone(), kind, now()));
            l.truncate(15);
        }
        let s = &self.site.store;
        for k in ["calls".to_string(), format!("hour|{}", now() / 3600 % 24), format!("via|{kind}"), format!("day|{}", now() / 86400)] {
            let _ = s.count(&k);
        }
        if let Some(id) = user {
            let _ = s.enter(id);
            self.welcome(id).await?;
        }
        self.advert().await?;
        self.menu().await
    }

    /// Un Commodore și un terminal modern trimit coduri diferite pentru aceeași tastă.
    async fn hello(&mut self) -> G<&'static str> {
        self.t.telnet = true;
        self.t.raw(b"\r\n*** BBS RETROLAB ***\r\n\r\nCOMMODORE: PRESS DEL\r\nOTHERS: PRESS ENTER\r\n".to_vec()).await?;
        self.t.idle = Duration::from_secs(60);
        let b = loop {
            match self.t.clean().await? {
                b @ (20 | 13 | 10 | 8 | 127 | 32) => break b,
                _ => {}
            }
        };
        if b == 20 {
            (self.t.kind, self.t.telnet, self.t.wide) = (Kind::Petscii, false, false);
        } else {
            // Clientul telnet trece la trimiterea fiecărei taste, fără ecou local, și își spune mărimea.
            self.t.raw(vec![255, 251, 1, 255, 251, 3, 255, 253, 31]).await?;
            self.t.probe().await?;
        }
        self.t.idle = IDLE;
        let mut p = self.t.page();
        let w = p.dots();
        p.pix(0, 0, &art::logo(w, p.rich, 0));
        p.photo(0, 7, p.w, 13, &paint::scene(0, 208));
        p.mid(21, WHITE, "1 Română    2 English");
        foot(&mut p, self.t.pet(), "");
        self.t.show(&p).await?;
        loop {
            match self.t.key().await? {
                Key::Char('1') | Key::Enter => self.t.ro = true,
                Key::Char('2') => self.t.ro = false,
                _ => continue,
            }
            break;
        }
        Ok(match self.t.kind {
            Kind::Petscii => "Commodore",
            Kind::Cp437 => "ANSI",
            Kind::Utf8 => "terminal",
        })
    }

    /// Zbor printre stele, apoi apare numele casei. Orice tastă sare peste.
    async fn intro(&mut self) -> G<()> {
        let mut p = self.t.page();
        let d = p.dots();
        let mut stars = art::Stars::new();
        let says = ["ATDT RETROLAB", "RINGING...", "CONNECT 57600/ARQ/V.34", self.t.t("Retro înseamnă acasă.", "Retro feels like home.")];
        for f in 0..46usize {
            p.pix(0, 0, &stars.frame(d, 48));
            // Numele coboară și se oprește la mijloc.
            let y = if f < 16 { None } else { Some((f - 16).min(7)) };
            if let Some(y) = y {
                p.pix(0, y, &art::logo(d, true, (f - 16) * 2));
            }
            let (n, k) = (f / 12, f % 12);
            if let Some(s) = says.get(n) {
                let s: String = s.chars().take(if n == 0 || n == 3 { k * 3 } else { 99 }).collect();
                p.mid(18, if n == 3 { YELLOW } else { LIME }, &s);
            }
            self.t.show(&p).await?;
            if self.t.key_in(Duration::from_millis(70)).await?.is_some() {
                break;
            }
        }
        Ok(())
    }

    // ---------- Pagini ----------

    /// Pagină nouă cu titlu mare. Conținutul începe pe rândul 5.
    fn head(&self, title: &str, tone: usize) -> Page {
        let mut p = self.t.page();
        let h = art::heading(p.dots(), title, tone, p.rich);
        p.pix(0, 0, &h);
        let (w, rich) = (p.w, p.rich);
        (0..w).for_each(|x| p.put(x, 4, '▀', art::stripe(x, w, rich), BLACK));
        p
    }

    fn foot(&self, p: &mut Page, s: &str) {
        foot(p, self.t.pet(), s);
    }

    fn place(&self, ro: &'static str, en: &'static str) {
        if let Some(h) = lock(&self.site.hall.here).get_mut(&self.seat) {
            h.place = (ro, en);
        }
    }

    /// Meniu cu bară luminoasă: săgeți și ENTER, sau direct litera.
    async fn pick(&mut self, base: &Page, items: &[Item], sel: &mut usize, tick: Option<Duration>) -> G<Pick> {
        loop {
            let mut p = base.clone();
            for (i, it) in items.iter().enumerate() {
                let on = i == *sel;
                let (k, l, bg) = if on { (BLACK, BLACK, YELLOW) } else { (YELLOW, WHITE, BLACK) };
                p.fill(it.x, it.y, it.w, 1, ' ', WHITE, bg);
                p.put(it.x + 1, it.y, it.key, k, bg);
                p.on(it.x + 3, it.y, l, bg, &cut(&it.label, it.w - 3));
            }
            self.t.show(&p).await?;
            let k = match tick {
                Some(d) => match self.t.key_in(d).await? {
                    Some(k) => k,
                    None => return Ok(Pick::Tick),
                },
                None => self.t.key().await?,
            };
            let n = items.len().max(1);
            match k {
                Key::Up => *sel = (*sel + n - 1) % n,
                Key::Down => *sel = (*sel + 1) % n,
                Key::Left | Key::Right => {
                    // Coloana vecină, la aceeași înălțime.
                    let Some(me) = items.get(*sel) else { continue };
                    let left = k == Key::Left;
                    let to = items.iter().enumerate().filter(|(_, i)| if left { i.x < me.x } else { i.x > me.x }).min_by_key(|(_, i)| (i.x.abs_diff(me.x), i.y.abs_diff(me.y)));
                    match to {
                        Some((i, _)) => *sel = i,
                        None => return Ok(if left { Pick::Left } else { Pick::Right }),
                    }
                }
                Key::Enter if !items.is_empty() => return Ok(Pick::Item(*sel)),
                Key::Esc => return Ok(Pick::Back),
                Key::Click(x, y) => {
                    if let Some(i) = items.iter().position(|i| i.y == y && (i.x..i.x + i.w).contains(&x)) {
                        *sel = i;
                        return Ok(Pick::Item(i));
                    }
                }
                Key::Char(c) => {
                    if let Some(i) = items.iter().position(|i| i.key.eq_ignore_ascii_case(&c)) {
                        *sel = i;
                        return Ok(Pick::Item(i));
                    }
                    return Ok(if c == '0' { Pick::Back } else { Pick::Key(c.to_ascii_lowercase()) });
                }
                _ => {}
            }
        }
    }

    /// O listă de cel mult nouă rânduri, cu detaliile celui ales dedesubt.
    async fn list(&mut self, title: &str, tone: usize, rows: &[Row], sel: &mut usize, empty: &str, keys: &str) -> G<Pick> {
        *sel = (*sel).min(rows.len().saturating_sub(1));
        loop {
            let mut p = self.head(title, tone);
            let w = p.w;
            if rows.is_empty() {
                p.mid(8, GREY, empty);
            }
            for (i, r) in rows.iter().enumerate() {
                let (y, on) = (5 + i, i == *sel);
                let (k, l, n, bg) = if on { (BLACK, BLACK, BLACK, YELLOW) } else { (YELLOW, if r.hot { LIME } else { WHITE }, GREY, BLACK) };
                p.fill(0, y, w, 1, ' ', WHITE, bg);
                p.put(1, y, (b'1' + i as u8) as char, k, bg);
                let nl = r.note.chars().count();
                p.on(3, y, l, bg, &cut(&r.label, w - 5 - nl));
                p.on(w - 1 - nl, y, n, bg, &r.note);
            }
            if let Some(m) = rows.get(*sel).map(|r| r.more.as_str()).filter(|m| !m.is_empty()) {
                p.fill(0, 15, w, 1, '─', DARK, BLACK);
                for (i, l) in wrap(m, w - 2).iter().take(5).enumerate() {
                    p.text(1, 16 + i, SILVER, l);
                }
            }
            self.foot(&mut p, keys);
            self.t.show(&p).await?;
            let n = rows.len().max(1);
            match self.t.key().await? {
                Key::Up if *sel == 0 => return Ok(Pick::Left),
                Key::Up => *sel -= 1,
                Key::Down if *sel + 1 == n => return Ok(Pick::Right),
                Key::Down => *sel += 1,
                Key::Left => return Ok(Pick::Left),
                Key::Right => return Ok(Pick::Right),
                Key::Enter if !rows.is_empty() => return Ok(Pick::Item(*sel)),
                Key::Enter | Key::Esc | Key::Char('0') => return Ok(Pick::Back),
                Key::Char(c @ '1'..='9') => {
                    let i = c as usize - 49;
                    if i < rows.len() {
                        *sel = i;
                        return Ok(Pick::Item(i));
                    }
                }
                Key::Click(_, y) if (5..5 + rows.len()).contains(&y) => {
                    *sel = y - 5;
                    return Ok(Pick::Item(y - 5));
                }
                Key::Char(c) => return Ok(Pick::Key(c.to_ascii_lowercase())),
                Key::Del | Key::Click(..) => {}
            }
        }
    }

    /// Arată un text lung, pagină cu pagină. Întoarce tasta cu care s-a ieșit (`0` = înapoi).
    async fn read(&mut self, title: &str, tone: usize, top: &[(C, String)], body: &str, keys: &str, extra: &str) -> G<char> {
        let mut at = 0;
        loop {
            let mut p = self.head(title, tone);
            let w = p.w;
            for (i, (c, s)) in top.iter().enumerate() {
                p.text(1, 5 + i, *c, &cut(s, w - 2));
            }
            let (y, l) = (6 + top.len(), wrap(body, w - 2));
            let room = 22 - y;
            for (i, s) in l.iter().skip(at).take(room).enumerate() {
                p.text(1, y + i, WHITE, s);
            }
            let more = at + room < l.len();
            let hint = match (more, at > 0) {
                (true, _) => self.t.t("ENTER mai jos  ", "ENTER more  "),
                _ => "",
            };
            self.foot(&mut p, &format!("{hint}{keys}"));
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Enter | Key::Char(' ') | Key::Down | Key::Click(..) if more => at += room,
                Key::Up if at > 0 => at = at.saturating_sub(room),
                Key::Enter | Key::Esc | Key::Char('0') => return Ok('0'),
                Key::Left if extra.contains('<') => return Ok('<'),
                Key::Right if extra.contains('>') => return Ok('>'),
                Key::Char(c) if extra.contains(c.to_ascii_lowercase()) => return Ok(c.to_ascii_lowercase()),
                _ => {}
            }
        }
    }

    /// Un mesaj scurt peste pagină, până la o tastă.
    async fn tell(&mut self, c: C, s: &str) -> G<()> {
        let mut p = self.t.page();
        let l = wrap(s, p.w.min(56) - 6);
        let w = l.iter().map(|x| x.chars().count()).max().unwrap_or(0).max(16) + 6;
        let (x, y) = ((p.w - w) / 2, 9 - l.len() / 2);
        p.frame(x, y, w, l.len() + 4, c, "");
        for (i, s) in l.iter().enumerate() {
            p.mid(y + 2 + i, WHITE, s);
        }
        self.foot(&mut p, self.t.t("Orice tastă continuă", "Any key goes on"));
        self.t.show(&p).await?;
        self.t.key().await.map(|_| ())
    }

    async fn sure(&mut self, s: &str) -> G<bool> {
        let mut p = self.t.page();
        p.mid(9, WHITE, s);
        p.mid(11, YELLOW, self.t.t("D da     N nu", "Y yes     N no"));
        self.t.show(&p).await?;
        loop {
            match self.t.key().await? {
                Key::Char('d' | 'D' | 'y' | 'Y') => return Ok(true),
                Key::Char('n' | 'N' | '0') | Key::Esc | Key::Enter => return Ok(false),
                Key::Click(x, 11) => return Ok(x < self.t.page().w / 2),
                _ => {}
            }
        }
    }

    /// Contul sau, pentru vizitatori, explicația că le trebuie unul.
    async fn member(&mut self) -> G<Option<User>> {
        if self.user.is_none() {
            self.tell(RED, self.t.t("Ai nevoie de un cont pentru asta. Ieși și scrie NOU în loc de nume: durează un minut.", "You need an account for this. Log off and type NEW as your name: it takes a minute.")).await?;
        }
        Ok(self.user.clone())
    }

    async fn limited(&mut self, what: &str, max: u32) -> G<bool> {
        let who = self.user.as_ref().map_or(0, |u| u.id);
        if self.site.allow(&format!("{what}|{who}"), max) {
            return Ok(false);
        }
        self.oops(&Error { code: "slow_down".into(), detail: String::new() }).await?;
        Ok(true)
    }

    fn admin(&self) -> bool {
        self.user.as_ref().is_some_and(|u| u.admin)
    }

    // ---------- Intrarea ----------

    async fn login(&mut self) -> G<()> {
        let mut p = self.t.page();
        let d = p.dots();
        p.pix(0, 0, &art::logo(d, p.rich, 0));
        let (w, x) = (p.w, if self.t.wide { 14 } else { 1 });
        p.frame(x - 1, 7, w - 2 * (x - 1), 7, SKY, self.t.t("Bine ai venit", "Welcome"));
        let s = self.t.t("Scrie numele contului tău. ENTER te lasă ca vizitator, iar NOU îți face un cont.", "Type your account name. ENTER lets you in as a guest, and NEW makes you an account.");
        for (i, l) in wrap(s, w - 2 * x - 2).iter().enumerate() {
            p.text(x + 1, 9 + i, WHITE, l);
        }
        for _ in 0..4 {
            let n = self.t.ask_at(&p, x + 1, 16, self.t.t("Nume: ", "Name: "), 20, false).await?;
            if n.is_empty() {
                return Ok(());
            }
            if ["nou", "new"].contains(&n.to_lowercase().as_str()) {
                if self.signup(&p, x + 1).await? {
                    return Ok(());
                }
                continue;
            }
            let mut q = p.clone();
            q.text(x + 1, 16, GREEN, &n);
            let host = self.site.url.as_deref().and_then(|u| u.split("://").nth(1)).unwrap_or("site");
            let s = match self.t.ro {
                true => format!("Codul nu este parola. Îl primești pe {host}, în Contul meu, cu butonul Cod nou."),
                false => format!("The code is not your password. You get it at {host}, in My account, with the New code button."),
            };
            for (i, l) in wrap(&s, w - 2 * x - 2).iter().enumerate() {
                q.text(x + 1, 20 + i, SKY, l);
            }
            let c = self.t.ask_at(&q, x + 1, 18, self.t.t("Cod BBS: ", "BBS code: "), 40, true).await?;
            match self.site.check(self.ip, &n, &c, true).await {
                Ok(u) => {
                    self.user = Some(u);
                    return Ok(());
                }
                Err(e) => self.oops(&e).await?,
            }
        }
        Err(Gone)
    }

    async fn signup(&mut self, p: &Page, x: usize) -> G<bool> {
        let mut p = p.clone();
        for (i, l) in wrap(self.t.t("Legătura telnet nu este criptată. Nu folosi aici o parolă de la alt cont.", "Telnet is not encrypted. Do not use a password from another account here."), p.w - 2 * x).iter().enumerate() {
            p.text(x, 20 + i, ORANGE, l);
        }
        let n = self.t.ask_at(&p, x, 16, self.t.t("Nume nou: ", "New name: "), 20, false).await?;
        if !crate::store::good_name(&n) {
            self.oops(&Error { code: "bad_name".into(), detail: String::new() }).await?;
            return Ok(false);
        }
        p.text(x, 16, GREEN, &n);
        let c = self.t.ask_at(&p, x, 17, self.t.t("Alege un cod (minim 8): ", "Choose a code (min 8): "), 40, true).await?;
        let c2 = self.t.ask_at(&p, x, 18, self.t.t("Încă o dată: ", "Once more: "), 40, true).await?;
        if c != c2 || c.chars().count() < 8 {
            self.tell(RED, self.t.t("Codurile diferă sau sunt prea scurte.", "The codes differ or are too short.")).await?;
            return Ok(false);
        }
        if !self.site.allow(&format!("new|{}", self.ip), 5) {
            self.oops(&Error { code: "slow_down".into(), detail: String::new() }).await?;
            return Ok(false);
        }
        let r = match self.site.hash(&c).await {
            Ok(h) => self.site.store.create(&n, None, Some(&h)),
            Err(e) => Err(e),
        };
        match r {
            Ok(id) => {
                self.user = Some(User { id, admin: self.site.admin(&n), name: n });
                Ok(true)
            }
            Err(e) => {
                self.oops(&e).await?;
                Ok(false)
            }
        }
    }

    async fn oops(&mut self, e: &Error) -> G<()> {
        let s = match e.code.as_str() {
            "login" => self.t.t("Numele sau codul nu se potrivesc.", "The name or code does not match."),
            "name_taken" => self.t.t("Numele este deja folosit.", "The name is taken."),
            "bad_name" => self.t.t("Numele are 3-20 litere, cifre, - sau _.", "Names have 3-20 letters, digits, - or _."),
            "slow_down" => self.t.t("Prea multe într-un timp scurt. Revino peste câteva minute.", "Too much in a short time. Come back in a few minutes."),
            _ => self.t.t("Ceva nu a mers.", "Something went wrong."),
        };
        self.tell(RED, s).await
    }

    /// Ce e nou de la ultima vizită, înainte de meniu.
    async fn welcome(&mut self, id: i64) -> G<()> {
        let s = self.site.clone();
        let boards: u64 = (1..=rooms::BOARDS.len() as i64).map(|b| s.store.fresh(id, b)).sum();
        let (mail, news) = (s.store.unread(id), s.store.fresh(id, 0));
        let mut p = self.t.page();
        let d = p.dots();
        p.pix(0, 0, &art::logo(d, p.rich, 0));
        let calls = s.store.member(&self.name).ok().flatten().map_or(1, |m| m.calls);
        p.mid(7, LIME, &format!("{}, {}!", self.t.t("Salut", "Hello"), self.name));
        p.mid(8, GREY, &format!("{} {calls}", self.t.t("vizita numărul", "call number")));
        let x = if self.t.wide { 26 } else { 5 };
        for (i, (n, ro, en, c)) in [(mail, "scrisori noi", "new letters", YELLOW), (boards, "mesaje noi", "new messages", LIME), (news, "anunțuri noi", "new bulletins", SKY)].into_iter().enumerate() {
            p.text(x, 11 + i, if n > 0 { c } else { DARK }, &format!("{n:>4}  {}", self.t.t(ro, en)));
        }
        let (ro, en) = games::fact(now() / 86400);
        for (i, l) in wrap(&format!("{} {}", self.t.t("Știai că…", "Did you know…"), self.t.t(ro, en)), p.w.min(60) - 2).iter().enumerate() {
            p.mid(17 + i, CYAN, l);
        }
        self.foot(&mut p, self.t.t("Orice tastă deschide meniul", "Any key opens the menu"));
        self.t.show(&p).await?;
        self.t.key().await?;
        if news > 0 {
            self.news().await?;
        }
        Ok(())
    }

    // ---------- Meniul ----------

    async fn menu(&mut self) -> G<()> {
        let (mut sel, mut note, mut step) = (0, String::new(), 0usize);
        // Terminalele rapide văd raza trecând peste nume; pe celelalte se schimbă numai banda de jos.
        let rich = self.t.page().rich;
        let (tick, every) = if rich { (Duration::from_millis(160), 6) } else { (Duration::from_secs(4), 1) };
        let d = self.t.page().dots();
        loop {
            self.place("Meniu", "Menu");
            let slides = self.slides();
            let slide = (now() - self.since) as usize / if rich { 8 } else { 12 } % slides.len().max(1);
            let (mut p, items, acts) = self.menu_page(&mut note, slides.get(slide));
            let pick = loop {
                p.pix(0, 0, &art::logo(d, rich, step));
                step += 1;
                match self.pick(&p, &items, &mut sel, Some(tick)).await? {
                    Pick::Tick if step % every != 0 => {}
                    x => break x,
                }
            };
            let act = match pick {
                Pick::Item(i) => acts[i],
                Pick::Back => Act::Bye,
                _ => continue,
            };
            note.clear();
            match act {
                Act::LabNews => self.stories(Shelf::News).await?,
                Act::World => self.stories(Shelf::World).await?,
                Act::Magazine => self.magazine().await?,
                Act::Reviews => self.stories(Shelf::Reviews).await?,
                Act::Shop => self.games_shop(None).await?,
                Act::Slide => self.follow(slides[slide].to.clone()).await?,
                Act::Boards => self.boards().await?,
                Act::Mail => self.mail().await?,
                Act::Chat => self.chat().await?,
                Act::Wall => self.wall().await?,
                Act::Polls => self.polls().await?,
                Act::Members => self.members().await?,
                Act::Games => self.games().await?,
                Act::Scores => self.scores().await?,
                Act::Gallery => self.gallery().await?,
                Act::Files => self.files().await?,
                Act::News => self.news().await?,
                Act::Online => self.online().await?,
                Act::Callers => self.callers().await?,
                Act::Stats => self.stats().await?,
                Act::Me => self.me().await?,
                Act::Host => self.host().await?,
                Act::Help => self.help().await?,
                Act::Bye => {
                    if self.bye().await? {
                        return Ok(());
                    }
                }
            }
        }
    }

    fn menu_page(&self, note: &mut String, slide: Option<&retrolab::Slide>) -> (Page, Vec<Item>, Vec<Act>) {
        let mut p = self.t.page();
        let (w, wide) = (p.w, self.t.wide);
        // Patru rame una lângă alta, cât tot ecranul.
        const FRAMES: [(usize, usize); 4] = [(0, 28), (28, 17), (45, 16), (61, 19)];
        let (mut items, mut acts, mut n) = (vec![], vec![], 0);
        for (g, (ro, en, c, list)) in MENU.iter().enumerate() {
            let (fx, fw) = FRAMES[g];
            if wide {
                p.frame(fx, 7, fw, 10, *c, self.t.t(ro, en));
            }
            for (i, (a, kr, ke, ro, en)) in list.iter().enumerate() {
                // Pe 40 de coloane, cele 23 de intrări stau pe două coloane de câte douăsprezece.
                let (x, y, w) = if wide { (fx + 1, 8 + i, fw - 2) } else { (n / 12 * 20, 7 + n % 12, if n < 12 { 20 } else { 19 }) };
                let mut label = self.t.t(ro, en).to_string();
                if !wide {
                    label = [" fondatorilor", " retro", "The founders' "].iter().fold(label, |l, x| l.replace(x, ""));
                }
                items.push(Item { key: if self.t.ro { *kr } else { *ke }, label, x, y, w });
                acts.push(*a);
                n += 1;
            }
        }
        if wide {
            p.text(2, 14, DARK, self.t.t("Se împrospătează singure", "They refresh themselves"));
            p.text(2, 15, DARK, self.t.t("de pe retrolab.ro", "from retrolab.ro"));
            // Locul liber de sub jocuri arată campionii.
            let first = |v: retroteca_core::model::Result<Vec<(String, i64, u64)>>| v.ok()?.pop().map(|s| s.0);
            let week = crate::catalog::week(now());
            let site = self.site.catalog.challenge(if self.t.ro { "ro" } else { "en" }, week).and_then(|i| Some((i.name.split(' ').next_back()?.to_string(), first(self.site.store.week_scores(i.board(), week, 1))?)));
            let ours = games::LIST.iter().filter_map(|g| Some((self.t.t(g.short.0, g.short.1).to_string(), first(self.site.store.scores(g.id, 1))?)));
            for (i, (game, who)) in site.into_iter().chain(ours).take(3).enumerate() {
                p.text(47, 13 + i, DARK, &cut(&format!("{game} {who}"), 13));
            }
        }
        if let Some(s) = lock(&self.site.hall.notes).get_mut(&self.seat).and_then(|q| q.pop_front()) {
            *note = s;
        }
        if !note.is_empty() {
            p.mid(if wide { 19 } else { 20 }, YELLOW, &cut(&format!("► {note}"), w - 2));
        } else if let Some(s) = slide {
            self.banner(&mut p, s);
            let (x, y) = match (wide, s.img.is_some() || s.to == retrolab::To::Wall) { (true, true) => (23, 17), (true, false) => (0, 17), _ => (0, 19) };
            items.push(Item { key: SLIDE, label: s.title.clone(), x, y, w: w - x });
            acts.push(Act::Slide);
        }
        let mail = self.user.as_ref().map_or(0, |u| self.site.store.unread(u.id));
        let here = lock(&self.site.hall.here).len();
        let mut s = format!("{} │ {} min │ {here} {}", self.name, (now() - self.since) / 60, self.t.t("pe linie", "online"));
        if mail > 0 {
            s += &format!(" │ {mail} {}", self.t.t("scrisori noi", "new letters"));
        } else if wide {
            s += self.t.t(" │ săgeți + ENTER sau tasta", " │ arrows + ENTER or the key");
        }
        self.foot(&mut p, &s);
        (p, items, acts)
    }

    async fn bye(&mut self) -> G<bool> {
        if !self.sure(self.t.t("Închizi legătura?", "Hang up?")).await? {
            return Ok(false);
        }
        let mut p = self.t.page();
        p.photo(0, 0, p.w, 20, &paint::scene(2, 352));
        p.mid(21, LIME, &format!("{}, {}!", self.t.t("Pe curând", "See you soon"), self.name));
        p.mid(22, GREY, &format!("{} min · BBS Retrolab", (now() - self.since) / 60));
        self.t.show(&p).await?;
        let y = if self.t.pet() { vec![13] } else { b"\x1b[24;1H".to_vec() };
        self.t.raw(y).await?;
        Ok(true)
    }
}

/// Bara de jos. Pe Commodore literele sunt negre pe fond colorat, deci fondul este deschis.
fn foot(p: &mut Page, pet: bool, s: &str) {
    let (w, y, bg) = (p.w, p.h - 1, if pet { SKY } else { BLUE });
    p.fill(0, y, w, 1, ' ', WHITE, bg);
    p.on(1, y, WHITE, bg, &cut(s, w - 2));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates() {
        assert_eq!(date(1_798_761_600), "01.01.2027");
        assert_eq!(date(951_782_400), "29.02.2000");
    }

    #[test]
    fn menu_keys_are_unique() {
        for ro in [true, false] {
            let mut k: Vec<char> = MENU.iter().flat_map(|g| g.3).map(|e| if ro { e.1 } else { e.2 }).chain([SLIDE]).collect();
            let n = k.len();
            k.sort();
            k.dedup();
            assert_eq!((n, k.len()), (24, 24));
        }
    }
}
