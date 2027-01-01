//! Jocurile BBS-ului. Toate sunt ale casei și merg la fel pe 80 și pe 40 de coloane.

use super::art::{Rng, RAINBOW};
use super::*;
use std::time::Instant;

pub struct Game {
    pub id: &'static str,
    pub ro: &'static str,
    pub en: &'static str,
    title: (&'static str, &'static str),
    /// Numele pe scurt, pentru lista campionilor din meniu.
    pub short: (&'static str, &'static str),
    about: (&'static str, &'static str),
}

pub const LIST: [Game; 6] = [
    Game {
        id: "tower",
        ro: "Turnul ceasornicarului",
        en: "The Clockmaker's Tower",
        title: ("TURNUL", "THE TOWER"),
        short: ("Turn", "Tower"),
        about: (
            "Ceasul orașului a stat. Urcă cele șapte etaje, adună rotițele (*) și ajunge la scară (>) înainte să ți se termine energia. Bateriile (+) te încarcă, roboții de pază (R) te scurtcircuitează. Turnul se schimbă în fiecare zi și este același pentru toți. Te miști cu săgețile sau cu WASD.",
            "The town clock has stopped. Climb the seven floors, gather the cogs (*) and reach the stairs (>) before your energy runs out. Batteries (+) charge you, guard robots (R) short-circuit you. The tower changes every day and is the same for everyone. Move with the arrows or WASD.",
        ),
    },
    Game {
        id: "trader",
        ro: "Negustorul stelelor",
        en: "Star Merchant",
        title: ("NEGUSTORUL", "MERCHANT"),
        short: ("Negustor", "Merchant"),
        about: (
            "Ai o navă mică, 1000 de credite și 30 de zile. Cumpără ieftin pe o lume și vinde scump pe alta. Ascultă zvonurile din port: sunt adevărate. La sfârșit contează banii.",
            "You have a small ship, 1000 credits and 30 days. Buy cheap on one world and sell dear on another. Listen to the port rumours: they are true. At the end only money counts.",
        ),
    },
    Game {
        id: "safe",
        ro: "Codul seifului",
        en: "The Safe",
        title: ("SEIFUL", "THE SAFE"),
        short: ("Seif", "Safe"),
        about: (
            "Seiful are patru cifre diferite. După fiecare încercare afli câte sunt la locul lor și câte sunt bune, dar mutate. Fiecare seif deschis duce la altul, cu o încercare mai puțin.",
            "The safe has four different digits. After each try you learn how many are in place and how many are right but moved. Each opened safe leads to another, with one try less.",
        ),
    },
    Game {
        id: "quiz",
        ro: "Testul retro",
        en: "The Retro Quiz",
        title: ("TESTUL", "THE QUIZ"),
        short: ("Test", "Quiz"),
        about: (
            "Zece întrebări despre calculatoarele de altădată. Cu cât răspunzi mai repede, cu atât primești mai multe puncte.",
            "Ten questions about the computers of old. The faster you answer, the more points you get.",
        ),
    },
    Game {
        id: "meteor",
        ro: "Ploaia de meteoriți",
        en: "Meteor Rain",
        title: ("METEORIȚI", "METEORS"),
        short: ("Meteoriți", "Meteors"),
        about: (
            "Ferește nava de meteoriți și prinde cristalele (+). Te miști cu săgețile stânga și dreapta, sau cu A și D. Ploaia se îndesește.",
            "Keep the ship clear of the meteors and catch the crystals (+). Move with the left and right arrows, or A and D. The rain gets heavier.",
        ),
    },
    Game {
        id: "five",
        ro: "Cinci în linie",
        en: "Five in a Row",
        title: ("CINCI", "FIVE"),
        short: ("Cinci", "Five"),
        about: (
            "Pune cinci semne în linie înaintea celuilalt. Joci cu alt vizitator sau cu calculatorul casei. La recorduri se numără numai victoriile dintre doi membri.",
            "Place five marks in a row before the other. Play another caller or the house computer. Only wins between two members count for the records.",
        ),
    },
];

/// Afirmațiile de la intrare, câte una pe zi.
const FACTS: [(&str, &str); 10] = [
    ("primul BBS public, CBBS, a pornit la Chicago în 1978, după un viscol?", "the first public BBS, CBBS, started in Chicago in 1978, after a blizzard?"),
    ("literele MZ de la începutul programelor DOS sunt inițialele lui Mark Zbikowski?", "the letters MZ at the start of DOS programs are the initials of Mark Zbikowski?"),
    ("cipul SID din Commodore 64 are trei voci și un filtru analogic?", "the SID chip in the Commodore 64 has three voices and an analogue filter?"),
    ("ZX Spectrum 48K își colorează ecranul în pătrate de 8 × 8 pixeli?", "the ZX Spectrum 48K colours its screen in squares of 8 × 8 pixels?"),
    ("HC-85, făcut de ICE Felix la București, rula programe de ZX Spectrum?", "the HC-85, made by ICE Felix in Bucharest, ran ZX Spectrum programs?"),
    ("o unitate CD-ROM cu viteza 1× citea 150 KB pe secundă?", "a 1× CD-ROM drive read 150 KB per second?"),
    ("XMODEM, scris în 1977, trimite fișierele în bucăți de 128 de octeți?", "XMODEM, written in 1977, sends files in pieces of 128 bytes?"),
    ("o dischetă HD de 5,25 inci avea 1,2 MB, iar una de 3,5 inci avea 1,44?", "a 5.25 inch HD floppy held 1.2 MB, and a 3.5 inch one held 1.44?"),
    ("Intel 80386 a adus PC-urile în lumea pe 32 de biți, în 1985?", "the Intel 80386 took PCs into the 32-bit world, in 1985?"),
    ("Commodore 64 arată opt sprite-uri desenate direct de cipul video?", "the Commodore 64 shows eight sprites drawn directly by its video chip?"),
];

pub fn fact(day: u64) -> (&'static str, &'static str) {
    FACTS[(day % FACTS.len() as u64) as usize]
}

/// (întrebarea ro, en, răspunsuri). Primul răspuns este cel corect; la joc se amestecă.
const QUIZ: [(&str, &str, [&str; 4]); 32] = [
    ("În ce an a apărut ZX Spectrum?", "In which year did the ZX Spectrum appear?", ["1982", "1980", "1984", "1986"]),
    ("Ce cip de sunet are Commodore 64?", "Which sound chip does the Commodore 64 have?", ["SID", "POKEY", "AY-3-8912", "Paula"]),
    ("Ce cip face sunetul pe Amiga?", "Which chip makes the sound on the Amiga?", ["Paula", "SID", "POKEY", "YM3812"]),
    ("Ce procesor are ZX Spectrum?", "Which processor does the ZX Spectrum have?", ["Z80", "6502", "8088", "68000"]),
    ("Ce procesor are Commodore 64?", "Which processor does the Commodore 64 have?", ["6510", "Z80", "8086", "6809"]),
    ("Ce procesor are Amiga 500?", "Which processor does the Amiga 500 have?", ["68000", "80286", "6502", "Z80"]),
    ("Cine a fondat Sinclair Research?", "Who founded Sinclair Research?", ["Clive Sinclair", "Jack Tramiel", "Alan Sugar", "Steve Wozniak"]),
    ("Cine a fondat Commodore?", "Who founded Commodore?", ["Jack Tramiel", "Clive Sinclair", "Nolan Bushnell", "Alan Sugar"]),
    ("Cine a fondat Amstrad?", "Who founded Amstrad?", ["Alan Sugar", "Clive Sinclair", "Jack Tramiel", "Michael Dell"]),
    ("În ce an a apărut IBM PC?", "In which year did the IBM PC appear?", ["1981", "1977", "1984", "1987"]),
    ("Ce procesor avea primul IBM PC?", "Which processor did the first IBM PC have?", ["8088", "80286", "Z80", "6502"]),
    ("Câte culori deodată arată modul VGA 320 × 200?", "How many colours at once does VGA 320 × 200 show?", ["256", "16", "64", "4096"]),
    ("Câte culori deodată arată modul CGA 320 × 200?", "How many colours at once does CGA 320 × 200 show?", ["4", "2", "16", "256"]),
    ("Cât încape pe o dischetă HD de 3,5 inci?", "How much fits on a 3.5 inch HD floppy?", ["1.44 MB", "720 KB", "1.2 MB", "2.88 MB"]),
    ("Cât încape pe o dischetă HD de 5,25 inci?", "How much fits on a 5.25 inch HD floppy?", ["1.2 MB", "360 KB", "720 KB", "1.44 MB"]),
    ("În ce an a apărut Windows 3.1?", "In which year did Windows 3.1 appear?", ["1992", "1990", "1994", "1995"]),
    ("În ce an a apărut Doom?", "In which year did Doom appear?", ["1993", "1991", "1995", "1996"]),
    ("Cine a creat Tetris?", "Who created Tetris?", ["Alexey Pajitnov", "Shigeru Miyamoto", "John Carmack", "Sid Meier"]),
    ("Câtă memorie convențională are un PC sub DOS?", "How much conventional memory does a PC have under DOS?", ["640 KB", "512 KB", "1 MB", "64 KB"]),
    ("Pe câți biți lucrează Intel 80386?", "How many bits does the Intel 80386 work on?", ["32", "8", "16", "64"]),
    ("În ce an a apărut primul Pentium?", "In which year did the first Pentium appear?", ["1993", "1989", "1995", "1997"]),
    ("Cine făcea plăcile Sound Blaster?", "Who made the Sound Blaster cards?", ["Creative", "Roland", "Gravis", "AdLib"]),
    ("Ce cip FM avea placa AdLib?", "Which FM chip did the AdLib card have?", ["YM3812", "SID", "SN76489", "AY-3-8912"]),
    ("Cine a făcut HC-85, compatibil cu ZX Spectrum?", "Who made the HC-85, compatible with the ZX Spectrum?", ["ICE Felix", "Sinclair", "Robotron", "Timex"]),
    ("În ce oraș a fost făcut calculatorul TIM-S?", "In which city was the TIM-S computer made?", ["Timișoara", "Brașov", "Iași", "Cluj"]),
    ("La câți MHz merge procesorul din Spectrum 48K?", "At how many MHz does the Spectrum 48K run?", ["3.5", "1", "8", "4.77"]),
    ("Câte sprite-uri arată deodată cipul video al lui C64?", "How many sprites at once does the C64 video chip have?", ["8", "4", "16", "64"]),
    ("Câte voci are cipul SID?", "How many voices does the SID chip have?", ["3", "1", "4", "9"]),
    ("În ce an a pornit primul BBS public?", "In which year did the first public BBS start?", ["1978", "1969", "1985", "1991"]),
    ("Cine a scris protocolul XMODEM?", "Who wrote the XMODEM protocol?", ["Ward Christensen", "Dennis Ritchie", "Phil Katz", "Mark Zbikowski"]),
    ("Cât citește pe secundă un CD-ROM cu viteza 1×?", "How much does a 1× CD-ROM read per second?", ["150 KB", "75 KB", "300 KB", "1 MB"]),
    ("Cine făcea acceleratoarele Voodoo?", "Who made the Voodoo accelerators?", ["3dfx", "Matrox", "ATI", "S3"]),
];

/// Tastele de mers: săgețile sau WASD.
fn way(k: Key) -> Option<(i32, i32)> {
    match k {
        Key::Up | Key::Char('w' | 'W') => Some((0, -1)),
        Key::Down | Key::Char('s' | 'S') => Some((0, 1)),
        Key::Left | Key::Char('a' | 'A') => Some((-1, 0)),
        Key::Right | Key::Char('d' | 'D') => Some((1, 0)),
        _ => None,
    }
}

fn seed() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

// ---------- Turnul ----------

const TW: usize = 38;
const TH: usize = 15;
const FLOORS: usize = 7;

struct Floor {
    map: Vec<u8>,
    robots: Vec<usize>,
    me: usize,
}

/// Distanța de la `from` la fiecare loc; `u16::MAX` = nu se poate ajunge.
fn walk(map: &[u8], from: usize) -> Vec<u16> {
    let mut d = vec![u16::MAX; map.len()];
    let mut q = VecDeque::from([from]);
    d[from] = 0;
    while let Some(p) = q.pop_front() {
        for n in [p - 1, p + 1, p - TW, p + TW] {
            if map[n] != b'#' && d[n] == u16::MAX {
                d[n] = d[p] + 1;
                q.push_back(n);
            }
        }
    }
    d
}

fn floor(day: u64, n: usize) -> Floor {
    let mut r = Rng(day * 64 + n as u64);
    loop {
        let mut map = vec![b'.'; TW * TH];
        for x in 0..TW {
            (map[x], map[(TH - 1) * TW + x]) = (b'#', b'#');
        }
        for y in 0..TH {
            (map[y * TW], map[y * TW + TW - 1]) = (b'#', b'#');
        }
        for _ in 0..26 {
            let (x, y, len, down) = (1 + r.below(TW - 2), 1 + r.below(TH - 2), 3 + r.below(7), r.below(2) == 0);
            for i in 0..len {
                let (x, y) = if down { (x, y + i) } else { (x + i, y) };
                if x < TW - 1 && y < TH - 1 {
                    map[y * TW + x] = b'#';
                }
            }
        }
        let me = (1 + r.below(TH - 2)) * TW + 1 + r.below(4);
        map[me] = b'.';
        let d = walk(&map, me);
        let mut free: Vec<usize> = (0..map.len()).filter(|i| d[*i] != u16::MAX && *i != me).collect();
        if free.len() < 240 {
            continue;
        }
        free.sort_by_key(|i| (d[*i], *i));
        // Scara stă în locul cel mai îndepărtat; ce nu poate fi atins devine zid.
        let stairs = free.pop().unwrap_or(me + 1);
        for (c, d) in map.iter_mut().zip(&d) {
            if *d == u16::MAX {
                *c = b'#';
            }
        }
        map[stairs] = b'>';
        for (what, count) in [(b'*', 6 + n / 2), (b'+', 2)] {
            for _ in 0..count {
                let i = free.swap_remove(r.below(free.len()));
                map[i] = what;
            }
        }
        let robots = (0..1 + n * 2 / 3).filter_map(|_| { let i = free[r.below(free.len())]; (d[i] > 9).then_some(i) }).collect();
        return Floor { map, robots, me };
    }
}

// ---------- Negustorul ----------

const WORLDS: [(&str, i32, i32, C); 6] = [("Orna", 0, 0, LIME), ("Calda", 3, 1, ORANGE), ("Brumar", 1, 4, SILVER), ("Tihna", 5, 3, CYAN), ("Zarea", 6, 0, YELLOW), ("Pragul", 4, 6, PINK)];
const GOODS: [(&str, &str, i64); 5] = [("Apă", "Water", 12), ("Grâne", "Grain", 34), ("Metale", "Metals", 80), ("Leacuri", "Medicine", 190), ("Cristale", "Crystals", 430)];
const DAYS: u64 = 30;

fn price(seed: u64, day: u64, world: usize, good: usize) -> i64 {
    // Fiecare lume are ce îi prisosește și ce îi lipsește, iar prețul zilei se mai clatină.
    let bias = 65 + Rng(world as u64 * 31 + good as u64 * 7 + 5).below(71) as i64;
    let today = 75 + Rng(seed ^ (day * 1000 + world as u64 * 10 + good as u64)).below(61) as i64;
    (GOODS[good].2 * bias * today / 10_000).max(1)
}

fn trip(a: usize, b: usize) -> u64 {
    let (a, b) = (WORLDS[a], WORLDS[b]);
    (((a.1 - b.1).pow(2) + (a.2 - b.2).pow(2)) as f32).sqrt().div_euclid(2.0) as u64 + 1
}

// ---------- Cinci în linie ----------

const N: usize = 13;

pub struct Table {
    seats: [Option<u64>; 2],
    names: [String; 2],
    users: [Option<i64>; 2],
    board: Vec<u8>,
    turn: usize,
    last: usize,
    /// Câștigătorul; 2 = remiză.
    over: Option<usize>,
    left: bool,
}

/// O linie s-a închis: partida ei se încheie, iar masa goală dispare.
pub fn leave(hall: &Hall, seat: u64) {
    lock(&hall.tables).retain(|_, t| {
        if let Some(i) = t.seats.iter().position(|s| *s == Some(seat)) {
            t.seats[i] = None;
            if t.over.is_none() {
                (t.over, t.left) = (Some(1 - i), true);
            }
        }
        t.seats.iter().any(|s| s.is_some())
    });
}

/// Câte semne la rând s-ar face punând aici, și câte capete rămân libere.
fn run(b: &[u8], at: usize, (dx, dy): (i32, i32), who: u8) -> (usize, usize) {
    let (mut n, mut open) = (1, 0);
    for s in [1, -1] {
        let (mut x, mut y) = ((at % N) as i32, (at / N) as i32);
        loop {
            (x, y) = (x + dx * s, y + dy * s);
            let inside = (0..N as i32).contains(&x) && (0..N as i32).contains(&y);
            match inside.then(|| b[y as usize * N + x as usize]) {
                Some(c) if c == who => n += 1,
                Some(0) => {
                    open += 1;
                    break;
                }
                _ => break,
            }
        }
    }
    (n, open)
}

const DIRS: [(i32, i32); 4] = [(1, 0), (0, 1), (1, 1), (1, -1)];

fn wins(b: &[u8], at: usize, who: u8) -> bool {
    DIRS.iter().any(|d| run(b, at, *d, who).0 >= 5)
}

fn worth(b: &[u8], at: usize, who: u8) -> i64 {
    DIRS.iter()
        .map(|d| match run(b, at, *d, who) {
            (5.., _) => 100_000,
            (4, 2) => 12_000,
            (4, 1) => 1_200,
            (3, 2) => 1_000,
            (3, 1) => 120,
            (2, 2) => 90,
            (2, 1) => 15,
            (1, 2) => 6,
            _ => 0,
        })
        .sum()
}

/// Mutarea calculatorului: cea mai bună pentru el și cea mai supărătoare pentru celălalt.
fn think(b: &[u8], who: u8, r: &mut Rng) -> usize {
    (0..N * N)
        .filter(|i| b[*i] == 0)
        .max_by_key(|i| {
            let near = 12 - ((i % N).abs_diff(N / 2) + (i / N).abs_diff(N / 2)) as i64;
            worth(b, *i, who) * 11 / 10 + worth(b, *i, 3 - who) + near + r.below(4) as i64
        })
        .unwrap_or(0)
}

impl Bbs<'_> {
    fn on(&self, g: &Game) -> String {
        self.t.t(g.ro, g.en).to_string()
    }

    pub(super) async fn games(&mut self) -> G<()> {
        let mut sel = 0;
        loop {
            self.place("Jocuri", "Games");
            let rows: Vec<Row> = LIST
                .iter()
                .map(|g| {
                    let best = self.site.store.scores(g.id, 1).ok().and_then(|mut v| v.pop());
                    Row { label: self.on(g), note: best.map_or(String::new(), |b| if self.t.wide { format!("{} {}", b.0, b.1) } else { b.1.to_string() }), more: self.t.t(g.about.0, g.about.1).into(), ..Row::default() }
                })
                .collect();
            match self.list(self.t.t("JOCURI", "GAMES"), 0, &rows, &mut sel, "", self.t.t("1-6 alege  0 înapoi", "1-6 choose  0 back")).await? {
                Pick::Item(i) => self.play(i).await?,
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    async fn play(&mut self, i: usize) -> G<()> {
        let g = &LIST[i];
        self.place(g.ro, g.en);
        let mut p = self.head(self.t.t(g.title.0, g.title.1), i);
        let w = p.w;
        let l = wrap(self.t.t(g.about.0, g.about.1), w - 2);
        for (i, s) in l.iter().enumerate() {
            p.text(1, 5 + i, WHITE, s);
        }
        self.top(&mut p, g, 7 + l.len(), 5);
        self.foot(&mut p, self.t.t("ENTER începe  0 înapoi", "ENTER starts  0 back"));
        loop {
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Enter | Key::Char(' ') | Key::Click(..) => {}
                Key::Char('0') | Key::Esc => return Ok(()),
                _ => continue,
            }
            let _ = self.site.store.count(&format!("game|{}", g.id));
            let score = match i {
                0 => self.tower().await?,
                1 => self.trader().await?,
                2 => self.safe().await?,
                3 => self.quiz().await?,
                4 => self.meteors().await?,
                _ => return self.five().await,
            };
            let Some(score) = score else { return Ok(()) };
            if !self.result(g, score).await? {
                return Ok(());
            }
        }
    }

    /// Cei mai buni jucători, sub un titlu.
    fn top(&self, p: &mut Page, g: &Game, y: usize, n: usize) {
        let v = self.site.store.scores(g.id, n as i64).unwrap_or_default();
        self.rows(p, &v, y, if g.id == "five" { self.t.t("Cele mai multe victorii", "Most wins") } else { self.t.t("Cei mai buni", "The best") });
    }

    fn rows(&self, p: &mut Page, v: &[(String, i64, u64)], y: usize, head: &str) {
        if v.is_empty() {
            p.text(1, y, GREY, self.t.t("Niciun record încă. Primul e al tău!", "No records yet. The first is yours!"));
            return;
        }
        p.text(1, y, SILVER, head);
        for (i, (who, s, at)) in v.iter().enumerate().take(22usize.saturating_sub(y + 1)) {
            let (y, c) = (y + 1 + i, if *who == self.name { LIME } else { RAINBOW[(i + 2) % 6] });
            p.text(1, y, GREY, &format!("{:>2}", i + 1));
            p.text(4, y, c, who);
            p.text(26, y, WHITE, &format!("{s:>7}"));
            if self.t.wide {
                p.text(38, y, DARK, &date(*at));
            }
        }
    }

    async fn result(&mut self, g: &Game, score: i64) -> G<bool> {
        let (note, c) = match &self.user {
            Some(u) => match self.site.store.score(g.id, u.id, score) {
                Ok(true) if score > 0 => (self.t.t("Record personal!", "Personal best!"), LIME),
                _ => (self.t.t("Recordul tău rămâne mai mare.", "Your record stays higher."), GREY),
            },
            None => (self.t.t("Cu un cont, scorul ar fi rămas pe listă.", "With an account the score would stay on the list."), ORANGE),
        };
        let mut p = self.t.page();
        let d = p.dots();
        let mut art = art::Pix::new(d, 20);
        let s = score.to_string();
        art.words((d as i32 - s.len() as i32 * 8) / 2, 3, &s, 14, true, |j, _| RAINBOW[(j / 3).min(5) as usize]);
        p.pix(0, 0, &art);
        p.mid(10, c, note);
        self.top(&mut p, g, 12, 8);
        self.foot(&mut p, self.t.t("ENTER încă o dată  0 înapoi", "ENTER once more  0 back"));
        self.t.show(&p).await?;
        loop {
            match self.t.key().await? {
                Key::Enter | Key::Click(..) => return Ok(true),
                Key::Char('0') | Key::Esc => return Ok(false),
                _ => {}
            }
        }
    }

    /// Recordurile: întâi provocarea săptămânii, apoi jocurile de pe site, apoi cele ale BBS-ului.
    pub(super) async fn scores(&mut self) -> G<()> {
        self.place("Recorduri", "High scores");
        let site = self.site.clone();
        let lang = if self.t.ro { "ro" } else { "en" };
        let week = crate::catalog::week(now());
        // (numele, lista din baza de date, săptămâna)
        let mut all: Vec<(String, String, Option<u64>)> = site.catalog.challenge(lang, week).map(|i| (i.name.clone(), i.board().to_string(), Some(week))).into_iter().collect();
        all.extend(site.catalog.scored(lang).iter().map(|i| (i.name.clone(), i.board().to_string(), None)));
        all.extend(LIST.iter().map(|g| (self.on(g), g.id.to_string(), None)));
        let mut i = 0;
        loop {
            let (name, board, week) = &all[i];
            let mut p = self.head(self.t.t("RECORDURI", "RECORDS"), 0);
            p.text(1, 5, YELLOW, &cut(name, p.w - 10));
            p.right(5, GREY, &format!("{}/{}", i + 1, all.len()));
            match week {
                Some(w) => {
                    p.text(1, 7, ORANGE, self.t.t("PROVOCAREA SĂPTĂMÂNII", "CHALLENGE OF THE WEEK"));
                    p.text(1, 8, GREY, &cut(self.t.t("Pe site, până duminică noaptea.", "On the site, until Sunday night."), p.w - 2));
                    let v = site.store.week_scores(board, *w, 11).unwrap_or_default();
                    self.rows(&mut p, &v, 10, self.t.t("Cei mai buni săptămâna asta", "The best this week"));
                }
                None => {
                    let v = site.store.scores(board, 14).unwrap_or_default();
                    self.rows(&mut p, &v, 7, if board == "five" { self.t.t("Cele mai multe victorii", "Most wins") } else { self.t.t("Cei mai buni", "The best") });
                }
            }
            self.foot(&mut p, self.t.t("←→ alt joc  0 înapoi", "←→ other game  0 back"));
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Right | Key::Down | Key::Enter | Key::Char(' ') => i = (i + 1) % all.len(),
                Key::Left | Key::Up => i = (i + all.len() - 1) % all.len(),
                Key::Char('0') | Key::Esc => return Ok(()),
                _ => {}
            }
        }
    }

    // ---------- Turnul ----------

    async fn tower(&mut self) -> G<Option<i64>> {
        let day = now() / 86400;
        let (mut n, mut energy, mut cogs, mut turn) = (0, 150i64, 0i64, 0u32);
        let mut note = self.t.t("Găsește scara.", "Find the stairs.").to_string();
        let mut f = floor(day, n);
        let mut seen = vec![false; TW * TH];
        loop {
            for (i, s) in seen.iter_mut().enumerate() {
                let (dx, dy) = ((i % TW).abs_diff(f.me % TW), (i / TW).abs_diff(f.me / TW));
                *s |= dx * dx + 3 * dy * dy <= 42;
            }
            let mut p = self.head(&format!("{} {}", self.t.t("ETAJUL", "FLOOR"), n + 1), n);
            p.text(1, 5, GREY, self.t.t("Energie", "Energy"));
            p.meter(9, 5, 15, if energy > 40 { LIME } else { RED }, energy.min(200) as u64, 200);
            p.text(25, 5, WHITE, &format!("{energy}"));
            p.text(30, 5, YELLOW, &format!("* {cogs}"));
            for (i, c) in f.map.iter().enumerate().filter(|(i, _)| seen[*i]) {
                let (ch, c) = match c {
                    b'#' => ('█', BROWN),
                    b'*' => ('*', YELLOW),
                    b'+' => ('+', CYAN),
                    b'>' => ('>', WHITE),
                    _ => ('·', DARK),
                };
                p.put(i % TW, 6 + i / TW, ch, c, BLACK);
            }
            for r in f.robots.iter().filter(|r| seen[**r]) {
                p.put(r % TW, 6 + r / TW, 'R', RED, BLACK);
            }
            p.put(f.me % TW, 6 + f.me / TW, '@', LIME, BLACK);
            p.text(1, 21, SILVER, &cut(&note, p.w - 2));
            if self.t.wide {
                p.frame(42, 6, 36, 9, SKY, self.t.t("Semne", "Signs"));
                for (i, (ch, c, ro, en)) in [('@', LIME, "tu", "you"), ('*', YELLOW, "rotiță: 10 puncte", "cog: 10 points"), ('+', CYAN, "baterie: 25 energie", "battery: 25 energy"), ('R', RED, "robot: îți ia 15 energie", "robot: takes 15 energy"), ('>', WHITE, "scara: 50 puncte", "stairs: 50 points")].into_iter().enumerate() {
                    p.put(44, 8 + i, ch, c, BLACK);
                    p.text(47, 8 + i, WHITE, self.t.t(ro, en));
                }
            }
            self.foot(&mut p, self.t.t("Săgeți sau WASD  0 renunță", "Arrows or WASD  0 give up"));
            self.t.show(&p).await?;
            let Some((dx, dy)) = (match self.t.key().await? {
                Key::Char('0') | Key::Esc => break,
                k => way(k),
            }) else { continue };
            let to = (f.me as i32 + dx + dy * TW as i32) as usize;
            if f.map[to] == b'#' {
                continue;
            }
            (f.me, turn) = (to, turn + 1);
            energy -= 1;
            note.clear();
            match std::mem::replace(&mut f.map[to], b'.') {
                b'*' => {
                    cogs += 1;
                    note = self.t.t("O rotiță în plus.", "One more cog.").into();
                }
                b'+' => {
                    energy += 25;
                    note = self.t.t("Baterie nouă: +25.", "Fresh battery: +25.").into();
                }
                b'>' if n + 1 == FLOORS => {
                    let bonus = 200 + energy * 2;
                    self.tell(YELLOW, &format!("{} +{bonus}", self.t.t("Ai ajuns în vârf și ceasul bate din nou!", "You reached the top and the clock strikes again!"))).await?;
                    return Ok(Some(cogs * 10 + (FLOORS as i64) * 50 + bonus));
                }
                b'>' => {
                    (n, energy) = (n + 1, energy + 40);
                    f = floor(day, n);
                    seen.fill(false);
                    note = self.t.t("Un etaj mai sus: +40 energie.", "One floor up: +40 energy.").into();
                    continue;
                }
                _ => {}
            }
            // Roboții vin spre tine la fiecare a doua mutare, mai des la etajele de sus.
            if turn % 2 == 0 || (n > 3 && turn % 3 == 0) {
                let d = walk(&f.map, f.me);
                let old = f.robots.clone();
                for (i, r) in f.robots.iter_mut().enumerate().filter(|(_, r)| d[**r] < 10 && d[**r] > 0) {
                    let to = [*r - 1, *r + 1, *r - TW, *r + TW].into_iter().filter(|x| d[*x] < d[*r]).find(|x| !old.iter().enumerate().any(|(j, o)| j != i && o == x));
                    *r = to.unwrap_or(*r);
                }
            }
            let before = f.robots.len();
            f.robots.retain(|r| *r != f.me);
            let hit = (before - f.robots.len()) as i64;
            if hit > 0 {
                energy -= 15 * hit;
                note = self.t.t("Bzzzt! Un robot te-a atins: -15.", "Bzzzt! A robot touched you: -15.").into();
            }
            if energy <= 0 {
                self.tell(ORANGE, self.t.t("Ți s-a terminat energia. Paznicul te conduce afară.", "You are out of energy. The keeper walks you out.")).await?;
                break;
            }
        }
        Ok(Some(cogs * 10 + n as i64 * 50))
    }

    // ---------- Negustorul ----------

    async fn trader(&mut self) -> G<Option<i64>> {
        let seed = seed();
        let (mut day, mut at, mut money, mut hold) = (1u64, 0usize, 1000i64, 30i64);
        let mut own = [0i64; 5];
        let mut sel = 0usize;
        let mut note = self.t.t("Magazia e goală și punga plină. Spor la treabă!", "The hold is empty and the purse is full. Good luck!").to_string();
        while day < DAYS {
            let mut p = self.head(WORLDS[at].0, at);
            let (w, free) = (p.w, hold - own.iter().sum::<i64>());
            p.text(1, 5, YELLOW, &format!("{money} cr"));
            p.text(14, 5, WHITE, &format!("{} {day}/{DAYS}", self.t.t("Ziua", "Day")));
            p.right(5, CYAN, &format!("{} {free}/{hold}", self.t.t("Loc", "Room")));
            p.text(1, 7, GREY, self.t.t("Marfă", "Goods"));
            p.text(17, 7, GREY, &format!("{:>6}", self.t.t("Preț", "Price")));
            p.text(25, 7, GREY, &format!("{:>6}", self.t.t("Ai", "Own")));
            for (i, (ro, en, _)) in GOODS.iter().enumerate() {
                let (y, on) = (8 + i, i == sel);
                let (fg, bg) = if on { (BLACK, YELLOW) } else { (WHITE, BLACK) };
                p.fill(0, y, 33, 1, ' ', WHITE, bg);
                p.on(1, y, fg, bg, self.t.t(ro, en));
                p.on(17, y, fg, bg, &format!("{:>6}", price(seed, day, at, i)));
                p.on(25, y, if on { BLACK } else if own[i] > 0 { LIME } else { DARK }, bg, &format!("{:>6}", own[i]));
            }
            // Lumile, cu drumul până la ele.
            for (i, x) in WORLDS.iter().enumerate() {
                let (x0, y) = if self.t.wide { (44, 8 + i) } else { (1 + i % 2 * 19, 14 + i / 2) };
                p.put(x0, y, (b'A' + i as u8) as char, if i == at { DARK } else { YELLOW }, BLACK);
                let days = trip(at, i);
                p.text(x0 + 2, y, if i == at { DARK } else { x.3 }, &if i == at { format!("{} ({})", x.0, self.t.t("aici", "here")) } else { format!("{} {days} {}", x.0, if days == 1 { self.t.t("zi", "day") } else { self.t.t("zile", "days") }) });
            }
            // Zvonul zilei: prețul adevărat la sosire, pe lumea unde diferența e cea mai mare.
            let r = Rng(seed ^ day).below(5);
            if let Some((x, v)) = (0..6).filter(|x| *x != at).map(|x| (x, price(seed, day + trip(at, x), x, r))).max_by_key(|x| x.1) {
                let s = format!("{} {}: {} {v} cr.", self.t.t("Zvon: pe", "Rumour: on"), WORLDS[x].0, self.t.t(GOODS[r].0, GOODS[r].1).to_lowercase());
                p.text(1, 18, PINK, &cut(&s, w - 2));
            }
            for (i, l) in wrap(&note, w - 2).iter().take(2).enumerate() {
                p.text(1, 20 + i, SILVER, l);
            }
            self.foot(&mut p, if self.t.wide { self.t.t("+ cumpără  - vinde  A-F pleacă spre o lume  M magazie mai mare (500 cr)  0 gata", "+ buy  - sell  A-F fly to a world  M more room (500 cr)  0 finish") } else { self.t.t("+ cumpără - vinde A-F zbor M loc 0", "+ buy - sell A-F fly M room 0") });
            self.t.show(&p).await?;
            match self.t.key().await? {
                Key::Up => sel = (sel + 4) % 5,
                Key::Down => sel = (sel + 1) % 5,
                Key::Char(c @ '1'..='5') => sel = c as usize - 49,
                Key::Click(_, y @ 8..=12) => sel = y - 8,
                Key::Char('0') | Key::Esc => {
                    if self.sure(self.t.t("Închei călătoria acum?", "End the journey now?")).await? {
                        break;
                    }
                }
                Key::Char('m' | 'M') => {
                    if money >= 500 {
                        (money, hold) = (money - 500, hold + 10);
                        note = self.t.t("Magazia are zece locuri în plus.", "The hold has ten more places.").into();
                    } else {
                        note = self.t.t("Nu ai destui bani.", "You do not have enough money.").into();
                    }
                }
                Key::Char(c @ ('+' | '-')) => {
                    let buying = c == '+';
                    let cost = price(seed, day, at, sel);
                    let max = if buying { free.min(money / cost) } else { own[sel] };
                    if max == 0 {
                        note = if buying { self.t.t("Nu ai loc sau bani pentru asta.", "No room or money for that.") } else { self.t.t("Nu ai așa ceva în magazie.", "You have none of that in the hold.") }.into();
                        continue;
                    }
                    let name = self.t.t(GOODS[sel].0, GOODS[sel].1).to_lowercase();
                    let q = format!("{} {name}? (ENTER = {max}) ", if buying { self.t.t("Cumperi cât", "Buy how much") } else { self.t.t("Vinzi cât", "Sell how much") });
                    p.fill(0, 20, w, 2, ' ', WHITE, BLACK);
                    let a = self.t.ask_at(&p, 1, 20, &q, 5, false).await?;
                    let n = if a.is_empty() { max } else { a.parse::<i64>().unwrap_or(0).clamp(0, max) };
                    let sum = n * cost;
                    if buying {
                        (money, own[sel]) = (money - sum, own[sel] + n);
                        note = format!("{} {n} × {name}: -{sum} cr", self.t.t("Ai cumpărat", "You bought"));
                    } else {
                        (money, own[sel]) = (money + sum, own[sel] - n);
                        note = format!("{} {n} × {name}: +{sum} cr", self.t.t("Ai vândut", "You sold"));
                    }
                }
                Key::Char(c) => {
                    let to = (c.to_ascii_lowercase() as usize).wrapping_sub(97);
                    if to < 6 && to != at {
                        day += trip(at, to);
                        at = to;
                        note = self.voyage(&mut Rng(seed ^ (day * 77 + to as u64)), &mut own, &mut money, hold);
                    }
                }
                _ => {}
            }
        }
        let rest: i64 = own.iter().enumerate().map(|(i, n)| n * price(seed, day.min(DAYS), at, i)).sum();
        self.tell(YELLOW, &format!("{} {money} cr, {} {rest} cr.", self.t.t("Călătoria s-a încheiat. În pungă ai", "The journey is over. In the purse you have"), self.t.t("iar marfa rămasă s-a vândut cu", "and the goods left were sold for"))).await?;
        Ok(Some(money + rest))
    }

    /// Ce se întâmplă pe drum.
    fn voyage(&self, r: &mut Rng, own: &mut [i64; 5], money: &mut i64, hold: i64) -> String {
        match r.below(8) {
            0 if own.iter().sum::<i64>() > 3 => {
                let i = (0..5).max_by_key(|i| own[*i] * GOODS[*i].2).unwrap_or(0);
                let n = (own[i] / 4).max(1);
                own[i] -= n;
                format!("{} {n} × {}.", self.t.t("Pirații ți-au luat", "Pirates took"), self.t.t(GOODS[i].0, GOODS[i].1).to_lowercase())
            }
            1 if own.iter().sum::<i64>() + 3 <= hold => {
                let i = r.below(4);
                own[i] += 3;
                format!("{} 3 × {}.", self.t.t("Ai găsit un container plutind:", "You found a drifting container:"), self.t.t(GOODS[i].0, GOODS[i].1).to_lowercase())
            }
            2 => {
                let n = (*money / 20).clamp(10, 400);
                *money -= n.min(*money);
                format!("{} {n} cr.", self.t.t("Ai reparat motorul cu", "You repaired the engine for"))
            }
            3 => {
                *money += 120;
                self.t.t("Ai dus un călător grăbit: +120 cr.", "You carried a traveller in a hurry: +120 cr.").into()
            }
            _ => self.t.t("Drum liniștit.", "A quiet flight.").into(),
        }
    }

    // ---------- Seiful ----------

    async fn safe(&mut self) -> G<Option<i64>> {
        let mut r = Rng(seed());
        let (mut level, mut score) = (1usize, 0i64);
        loop {
            let mut d: Vec<u8> = (0..10).collect();
            let code: Vec<u8> = (0..4).map(|_| d.swap_remove(r.below(d.len()))).collect();
            let tries = 10usize.saturating_sub(level).max(5);
            let mut log: Vec<([u8; 4], usize, usize)> = vec![];
            let open = loop {
                let mut p = self.head(&format!("{} {level}", self.t.t("SEIFUL", "SAFE")), level);
                p.text(1, 5, YELLOW, &format!("{} {score}", self.t.t("Puncte", "Points")));
                p.right(5, WHITE, &format!("{} {}", self.t.t("Încercări rămase", "Tries left"), tries - log.len()));
                p.text(1, 7, GREY, self.t.t("Cod       La loc   Mutate", "Code      In place Moved"));
                for (i, (g, a, b)) in log.iter().enumerate() {
                    p.text(1, 8 + i, WHITE, &g.iter().map(|x| format!("{x} ")).collect::<String>());
                    p.text(13, 8 + i, if *a > 0 { LIME } else { DARK }, &a.to_string());
                    p.text(22, 8 + i, if *b > 0 { ORANGE } else { DARK }, &b.to_string());
                }
                self.foot(&mut p, self.t.t("Patru cifre diferite, apoi ENTER. 0 singur renunță.", "Four different digits, then ENTER. A lone 0 gives up."));
                let a = self.t.ask_at(&p, 1, 19, self.t.t("Codul: ", "The code: "), 4, false).await?;
                if a == "0" {
                    return Ok(Some(score));
                }
                let g: Vec<u8> = a.bytes().filter(u8::is_ascii_digit).map(|b| b - 48).collect();
                let Ok(g) = <[u8; 4]>::try_from(g) else { continue };
                if (0..4).any(|i| g[..i].contains(&g[i])) {
                    continue;
                }
                let exact = (0..4).filter(|i| g[*i] == code[*i]).count();
                log.push((g, exact, g.iter().filter(|x| code.contains(x)).count() - exact));
                if exact == 4 {
                    break true;
                }
                if log.len() == tries {
                    break false;
                }
            };
            let s: String = code.iter().map(|x| x.to_string()).collect();
            if !open {
                self.tell(RED, &format!("{} {s}.", self.t.t("Alarma! Codul era", "The alarm! The code was"))).await?;
                return Ok(Some(score));
            }
            let won = ((tries - log.len() + 1) * 10 * level) as i64;
            score += won;
            level += 1;
            self.tell(LIME, &format!("{} +{won}", self.t.t("Clic! Seiful s-a deschis. Înăuntru e alt seif.", "Click! The safe is open. Inside is another safe."))).await?;
        }
    }

    // ---------- Testul ----------

    async fn quiz(&mut self) -> G<Option<i64>> {
        let mut r = Rng(seed());
        let mut left: Vec<usize> = (0..QUIZ.len()).collect();
        let (mut score, mut good) = (0i64, 0);
        const TIME: u64 = 20;
        for n in 1..=10 {
            let q = &QUIZ[left.swap_remove(r.below(left.len()))];
            let mut o: Vec<usize> = (0..4).collect();
            for i in (1..4).rev() {
                o.swap(i, r.below(i + 1));
            }
            let start = Instant::now();
            let answer = loop {
                let t = TIME.saturating_sub(start.elapsed().as_secs());
                let p = self.ask_page(n, score, q, &o, t, None);
                self.t.show(&p).await?;
                if t == 0 {
                    break None;
                }
                match self.t.key_in(Duration::from_millis(1000)).await? {
                    Some(Key::Char(c @ '1'..='4')) => break Some(c as usize - 49),
                    Some(Key::Click(_, y @ (11 | 13 | 15 | 17))) => break Some((y - 11) / 2),
                    Some(Key::Char('0') | Key::Esc) => return Ok(Some(score)),
                    _ => {}
                }
            };
            let t = TIME.saturating_sub(start.elapsed().as_secs());
            let right = answer.is_some_and(|a| o[a] == 0);
            if right {
                (score, good) = (score + 10 + t as i64, good + 1);
            }
            let mut p = self.ask_page(n, score, q, &o, t, Some(answer));
            let (c, s) = match (right, answer) {
                (true, _) => (LIME, format!("{} +{}", self.t.t("Corect!", "Correct!"), 10 + t)),
                (_, None) => (ORANGE, self.t.t("Timpul a trecut.", "Time is up.").into()),
                _ => (RED, self.t.t("Nu chiar.", "Not quite.").into()),
            };
            p.text(1, 19, c, &s);
            self.foot(&mut p, self.t.t("Orice tastă continuă", "Any key goes on"));
            self.t.show(&p).await?;
            self.t.key().await?;
        }
        self.tell(YELLOW, &format!("{good}/10 {}", self.t.t("răspunsuri bune", "right answers"))).await?;
        Ok(Some(score))
    }

    fn ask_page(&self, n: usize, score: i64, q: &(&str, &str, [&str; 4]), o: &[usize], time: u64, shown: Option<Option<usize>>) -> Page {
        let mut p = self.head(&format!("{} {n}", self.t.t("TEST", "QUIZ")), n);
        let w = p.w;
        p.text(1, 5, YELLOW, &format!("{} {score}", self.t.t("Puncte", "Points")));
        p.meter(w - 22, 5, 20, if time > 6 { LIME } else { RED }, time, 20);
        for (i, l) in wrap(self.t.t(q.0, q.1), w - 2).iter().enumerate() {
            p.text(1, 7 + i, WHITE, l);
        }
        for (i, a) in o.iter().enumerate() {
            let c = match shown {
                Some(_) if *a == 0 => LIME,
                Some(Some(x)) if x == i => RED,
                Some(_) => DARK,
                None => SILVER,
            };
            p.text(2, 11 + i * 2, YELLOW, &(i + 1).to_string());
            p.text(5, 11 + i * 2, c, q.2[*a]);
            if shown.is_some() && *a == 0 {
                p.text(3, 11 + i * 2, LIME, "✓");
            }
        }
        self.foot(&mut p, self.t.t("1-4 răspunde  0 renunță", "1-4 answer  0 give up"));
        p
    }

    // ---------- Meteoriții ----------

    async fn meteors(&mut self) -> G<Option<i64>> {
        const H: usize = 18;
        let w = self.t.page().w.min(60);
        let mut r = Rng(seed());
        // (coloană, rând, cristal)
        let mut sky: Vec<(usize, usize, bool)> = vec![];
        let (mut x, mut score, mut lives, mut safe) = (w / 2, 0i64, 3, 0u32);
        for step in 0u64.. {
            let (slow, fast) = if self.t.pet() { (190, 120) } else { (150, 65) };
            let pause = Duration::from_millis(u64::max(fast, slow - (step / 12).min(slow)));
            let end = Instant::now() + pause;
            // Mai multe apăsări într-un cadru mută nava de mai multe ori.
            while let Some(k) = self.t.key_in(end.saturating_duration_since(Instant::now())).await? {
                match way(k) {
                    Some((-1, 0)) => x = x.saturating_sub(1),
                    Some((1, 0)) => x = (x + 1).min(w - 1),
                    _ if matches!(k, Key::Char('0') | Key::Esc) => return Ok(Some(score)),
                    _ => {}
                }
                if end <= Instant::now() {
                    break;
                }
            }
            for m in &mut sky {
                m.1 += 1;
            }
            sky.retain(|m| m.1 < H);
            let heavy = 2 + (step / 150).min(6) as usize;
            for _ in 0..heavy {
                if r.below(100) < w * 2 / 3 {
                    sky.push((r.below(w), 0, r.below(14) == 0));
                }
            }
            (score, safe) = (score + 1, safe.saturating_sub(1));
            let hit: Vec<bool> = sky.iter().filter(|m| m.1 == H - 1 && m.0 == x).map(|m| m.2).collect();
            score += 25 * hit.iter().filter(|c| **c).count() as i64;
            if hit.contains(&false) && safe == 0 {
                (lives, safe) = (lives - 1, 12);
            }
            sky.retain(|m| !(m.1 == H - 1 && m.0 == x));
            let mut p = self.t.page();
            let x0 = (p.w - w) / 2;
            p.text(1, 0, YELLOW, &format!("{} {score}", self.t.t("Puncte", "Points")));
            p.right(0, RED, &"♥ ".repeat(lives));
            p.fill(x0, 1, w, 1, '─', DARK, BLACK);
            for (mx, my, gem) in &sky {
                let (ch, c) = if *gem { ('+', CYAN) } else { ('●', [BROWN, ORANGE, GREY][mx % 3]) };
                p.put(x0 + mx, 2 + my, ch, c, BLACK);
            }
            if safe % 2 == 0 {
                p.put(x0 + x, 2 + H - 1, '▲', WHITE, BLACK);
            }
            p.fill(x0, 2 + H, w, 1, '▀', DARK, BLACK);
            self.foot(&mut p, self.t.t("← → sau A D  0 oprește", "← → or A D  0 stop"));
            self.t.show(&p).await?;
            if lives == 0 {
                self.tell(ORANGE, self.t.t("Nava n-a mai rezistat.", "The ship could take no more.")).await?;
                break;
            }
        }
        Ok(Some(score))
    }

    // ---------- Cinci în linie ----------

    async fn five(&mut self) -> G<()> {
        let mut sel = 0;
        loop {
            let open: Vec<(u64, String)> = lock(&self.site.hall.tables).iter().filter(|(_, t)| t.seats[1].is_none() && t.over.is_none() && t.seats[0] != Some(self.seat)).map(|(k, t)| (*k, t.names[0].clone())).collect();
            let p = self.head(self.t.t("CINCI", "FIVE"), 5);
            let w = p.w - 2;
            let mut items = vec![
                Item { key: '1', label: self.t.t("Joacă împotriva calculatorului", "Play against the computer").into(), x: 1, y: 6, w },
                Item { key: '2', label: self.t.t("Deschide o masă și așteaptă pe cineva", "Open a table and wait for someone").into(), x: 1, y: 8, w },
            ];
            for (i, (_, n)) in open.iter().take(5).enumerate() {
                items.push(Item { key: (b'3' + i as u8) as char, label: format!("{} {n}", self.t.t("Așază-te la masa lui", "Sit at the table of")), x: 1, y: 10 + i * 2, w });
            }
            items.push(Item { key: '0', label: self.t.t("Înapoi", "Back").into(), x: 1, y: 21, w });
            // Lista meselor se împrospătează singură.
            match self.pick(&p, &items, &mut sel, Some(Duration::from_secs(3))).await? {
                Pick::Item(0) => self.five_house().await?,
                Pick::Item(1) => {
                    let id = self.seat;
                    lock(&self.site.hall.tables).insert(id, Table { seats: [Some(id), None], names: [self.name.clone(), String::new()], users: [self.user.as_ref().map(|u| u.id), None], board: vec![0; N * N], turn: 0, last: N * N, over: None, left: false });
                    let r = self.five_table(id, 0).await;
                    leave(&self.site.hall, self.seat);
                    r?;
                }
                Pick::Item(i) if items[i].key == '0' => return Ok(()),
                Pick::Item(i) => {
                    let id = open[i - 2].0;
                    let sat = {
                        let mut m = lock(&self.site.hall.tables);
                        match m.get_mut(&id).filter(|t| t.seats[1].is_none() && t.over.is_none()) {
                            Some(t) => {
                                (t.seats[1], t.names[1], t.users[1]) = (Some(self.seat), self.name.clone(), self.user.as_ref().map(|u| u.id));
                                true
                            }
                            None => false,
                        }
                    };
                    if sat {
                        let r = self.five_table(id, 1).await;
                        leave(&self.site.hall, self.seat);
                        r?;
                    }
                }
                Pick::Back => return Ok(()),
                _ => {}
            }
        }
    }

    fn five_page(&self, b: &[u8], cur: usize, last: usize, names: [&str; 2], turn: usize, note: &str) -> Page {
        let mut p = self.head(self.t.t("CINCI", "FIVE"), 5);
        let x0 = if self.t.wide { 27 } else { 6 };
        for (i, c) in b.iter().enumerate() {
            let (ch, fg) = match c { 1 => ('X', LIME), 2 => ('O', ORANGE), _ => ('·', DARK) };
            let (x, y) = (x0 + i % N * 2, 7 + i / N);
            let (fg, bg) = if i == cur { (BLACK, YELLOW) } else if i == last { (WHITE, BLACK) } else { (fg, BLACK) };
            p.put(x, y, ch, fg, bg);
        }
        let a = p.text(1, 5, LIME, &format!("X {}", names[0]));
        let w = p.w;
        p.text(w - 3 - names[1].chars().count(), 5, ORANGE, &format!("O {}", names[1]));
        if turn == 0 {
            p.put(a + 1, 5, '◄', WHITE, BLACK);
        } else if turn == 1 {
            p.put(w - 5 - names[1].chars().count(), 5, '►', WHITE, BLACK);
        }
        p.mid(21, WHITE, note);
        self.foot(&mut p, self.t.t("Săgeți + ENTER  0 pleacă", "Arrows + ENTER  0 leave"));
        p
    }

    /// Mută cursorul; întoarce `true` dacă s-a apăsat pentru așezare.
    fn five_move(&self, cur: &mut usize, k: Key) -> bool {
        if let Key::Click(x, y) = k {
            let x0 = if self.t.wide { 27 } else { 6 };
            if x >= x0 && (x - x0) / 2 < N && (7..7 + N).contains(&y) {
                *cur = (y - 7) * N + (x - x0) / 2;
                return true;
            }
        }
        if let Some((dx, dy)) = way(k) {
            let (x, y) = ((*cur % N) as i32 + dx, (*cur / N) as i32 + dy);
            *cur = y.rem_euclid(N as i32) as usize * N + x.rem_euclid(N as i32) as usize;
        }
        matches!(k, Key::Enter | Key::Char(' '))
    }

    async fn five_house(&mut self) -> G<()> {
        let (mut b, mut cur, mut last, mut r) = (vec![0u8; N * N], N * N / 2, N * N, Rng(seed()));
        let (house, me) = (self.t.t("casa", "house").to_string(), self.name.clone());
        let names = [me.as_str(), house.as_str()];
        let end = loop {
            let p = self.five_page(&b, cur, last, names, 0, self.t.t("Rândul tău", "Your move"));
            self.t.show(&p).await?;
            let k = self.t.key().await?;
            if matches!(k, Key::Char('0') | Key::Esc) {
                return Ok(());
            }
            if !self.five_move(&mut cur, k) || b[cur] != 0 {
                continue;
            }
            b[cur] = 1;
            if wins(&b, cur, 1) {
                break self.t.t("Ai câștigat!", "You won!");
            }
            if !b.contains(&0) {
                break self.t.t("Remiză", "A draw");
            }
            last = think(&b, 2, &mut r);
            b[last] = 2;
            if wins(&b, last, 2) {
                break self.t.t("Casa a câștigat.", "The house won.");
            }
        };
        let p = self.five_page(&b, N * N, last, names, 2, end);
        self.t.show(&p).await?;
        self.t.key().await.map(|_| ())
    }

    async fn five_table(&mut self, id: u64, me: usize) -> G<()> {
        let mut cur = N * N / 2;
        loop {
            let Some((b, names, turn, last, over, left, full)) = lock(&self.site.hall.tables).get(&id).map(|t| (t.board.clone(), t.names.clone(), t.turn, t.last, t.over, t.left, t.seats[1].is_some())) else { return Ok(()) };
            let note = match over {
                Some(w) if w == me && left => self.t.t("Celălalt a plecat. Ai câștigat!", "The other one left. You won!"),
                Some(w) if w == me => self.t.t("Ai câștigat!", "You won!"),
                Some(2) => self.t.t("Remiză", "A draw"),
                Some(_) => self.t.t("De data asta, nu.", "Not this time."),
                None if !full && names[1].is_empty() => self.t.t("Aștept un adversar…", "Waiting for an opponent…"),
                None if turn == me => self.t.t("Rândul tău", "Your move"),
                None => self.t.t("Mută celălalt…", "The other one moves…"),
            };
            let playing = over.is_none() && !names[1].is_empty();
            let p = self.five_page(&b, if playing { cur } else { N * N }, last, [&names[0], &names[1]], if playing { turn } else { 2 }, note);
            self.t.show(&p).await?;
            let Some(k) = self.t.key_in(Duration::from_millis(400)).await? else { continue };
            if over.is_some() || matches!(k, Key::Char('0') | Key::Esc) {
                return Ok(());
            }
            // Cursorul se poate pregăti și cât mută celălalt.
            if playing && self.five_move(&mut cur, k) && turn == me && b[cur] == 0 {
                let won = {
                    let mut m = lock(&self.site.hall.tables);
                    let Some(t) = m.get_mut(&id).filter(|t| t.over.is_none()) else { continue };
                    (t.board[cur], t.last, t.turn) = (me as u8 + 1, cur, 1 - me);
                    if wins(&t.board, cur, me as u8 + 1) {
                        t.over = Some(me);
                    } else if !t.board.contains(&0) {
                        t.over = Some(2);
                    }
                    (t.over == Some(me)).then_some(t.users)
                };
                // Contează numai partidele dintre doi membri diferiți.
                if let Some([Some(a), Some(b)]) = won.filter(|u| u[0] != u[1]) {
                    let _ = self.site.store.win("five", if me == 0 { a } else { b });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn towers_can_be_climbed() {
        for day in 20_000..20_060 {
            for n in 0..FLOORS {
                let f = floor(day, n);
                let d = walk(&f.map, f.me);
                let stairs = f.map.iter().position(|c| *c == b'>').unwrap();
                assert!(d[stairs] != u16::MAX && d[stairs] < 120, "{day} {n}: {}", d[stairs]);
                assert!(f.map.iter().zip(&d).all(|(c, d)| *c == b'#' || *d != u16::MAX));
            }
        }
    }

    #[test]
    fn trade_has_profit_and_no_free_lunch() {
        for s in 0..50 {
            for (w, g) in (0..6).flat_map(|w| (0..5).map(move |g| (w, g))) {
                assert!(price(s, 3, w, g) > 0);
            }
            assert!((0..5).any(|g| (1..6).any(|w| price(s, 1 + trip(0, w), w, g) > price(s, 1, 0, g))));
        }
        // Un negustor cu cap, care știe numai ce vede în port și ce lume plătește de obicei bine, iese pe plus.
        let usual = |w: usize, g: usize| (0..40).map(|d| price(999, d, w, g)).sum::<i64>() / 40;
        let mut ends: Vec<i64> = (0..40)
            .map(|s| {
                let (mut day, mut at, mut money) = (1, 0, 1000i64);
                while day < DAYS {
                    let best = (0..6).filter(|w| *w != at && day + trip(at, *w) <= DAYS).flat_map(|w| (0..5).map(move |g| (w, g)));
                    let gain = |(w, g): (usize, usize)| (30.min(money / price(s, day, at, g)) * (usual(w, g) - price(s, day, at, g))) / trip(at, w) as i64;
                    let Some((w, g)) = best.max_by_key(|x| gain(*x)) else { break };
                    let n = if gain((w, g)) > 0 { 30.min(money / price(s, day, at, g)) } else { 0 };
                    money -= n * price(s, day, at, g);
                    (day, at) = (day + trip(at, w), w);
                    money += n * price(s, day, at, g);
                }
                money
            })
            .collect();
        ends.sort();
        assert!(ends[5] > 1500 && ends[20] > 3000 && ends[39] < 200_000, "{ends:?}");
        assert!((0..6).all(|a| (0..6).filter(|b| *b != a).all(|b| (1..=4).contains(&trip(a, b)) && trip(a, b) == trip(b, a))));
    }

    #[test]
    fn house_blocks_and_wins() {
        let mut b = vec![0u8; N * N];
        for x in 3..7 {
            b[5 * N + x] = 1;
        }
        b[5 * N + 2] = 2;
        // Patru la rând: trebuie oprit.
        assert_eq!(think(&b, 2, &mut Rng(1)), 5 * N + 7);
        for x in 3..7 {
            b[9 * N + x] = 2;
        }
        // Dacă poate câștiga, câștigă.
        let m = think(&b, 2, &mut Rng(1));
        assert!(wins(&b, m, 2) && m / N == 9);
        assert!(!wins(&b, 0, 1));
    }

    #[test]
    fn quiz_is_whole() {
        for q in QUIZ {
            let mut a = q.2.to_vec();
            a.sort();
            a.dedup();
            assert!(a.len() == 4 && q.0.ends_with('?') && q.1.ends_with('?'), "{}", q.0);
        }
    }
}
