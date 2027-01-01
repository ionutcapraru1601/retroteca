//! Terminalul: aceeași pagină ajunge ca ANSI (UTF-8 sau CP437) ori ca PETSCII, pe 80 sau 40 de coloane.

use super::{art::Pix, Line};
use crate::photo::Photo;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::time::timeout;

pub struct Gone;
pub type G<T> = std::result::Result<T, Gone>;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Utf8,
    /// Clienții BBS clasici (SyncTERM, NetRunner) desenează cu setul de caractere al PC-ului.
    Cp437,
    Petscii,
}

/// 0-15 sunt culorile Commodore 64; restul sunt culori adevărate, `TRUE` plus roșu, verde, albastru.
/// Fiecare terminal primește nuanța cea mai apropiată pe care o are.
pub type C = u32;
const TRUE: C = 1 << 24;
pub const BLACK: C = 0;
pub const WHITE: C = 1;
pub const RED: C = 2;
pub const CYAN: C = 3;
pub const PURPLE: C = 4;
pub const GREEN: C = 5;
pub const BLUE: C = 6;
pub const YELLOW: C = 7;
pub const ORANGE: C = 8;
pub const BROWN: C = 9;
pub const PINK: C = 10;
pub const DARK: C = 11;
pub const GREY: C = 12;
pub const LIME: C = 13;
pub const SKY: C = 14;
pub const SILVER: C = 15;

const X256: [u8; 16] = [16, 231, 160, 44, 134, 34, 26, 220, 208, 94, 210, 240, 245, 120, 75, 252];
/// (aprins, culoarea de bază) pentru terminalele cu 16 culori.
const CGA: [(u8, u8); 16] = [(0, 0), (1, 7), (0, 1), (1, 6), (0, 5), (0, 2), (0, 4), (1, 3), (0, 3), (0, 3), (1, 1), (1, 0), (0, 7), (1, 2), (1, 4), (0, 7)];
/// Culorile C64 în roșu, verde și albastru.
const RGB: [[u8; 3]; 16] = [
    [0, 0, 0], [255, 255, 255], [160, 50, 46], [106, 200, 208], [162, 66, 172], [78, 174, 68], [58, 50, 168], [214, 224, 112],
    [168, 104, 42], [110, 84, 10], [214, 124, 118], [96, 96, 96], [138, 138, 138], [158, 232, 148], [120, 112, 224], [178, 178, 178],
];

pub fn rgb(c: C) -> [u8; 3] {
    if c < 16 { RGB[c as usize] } else { [(c >> 16) as u8, (c >> 8) as u8, c as u8] }
}

fn far(a: [f32; 3], b: [f32; 3]) -> f32 {
    // Ochiul deosebește cel mai bine nuanțele de verde.
    (a[0] - b[0]).powi(2) * 0.3 + (a[1] - b[1]).powi(2) * 0.55 + (a[2] - b[2]).powi(2) * 0.15
}

pub fn tint(c: [f32; 3]) -> C {
    // Diferențele care nu se văd nu merită trimise din nou la fiecare cadru.
    c.iter().fold(0, |a, v| a << 8 | (v.clamp(0.0, 255.0) as C & 0xFC)) | TRUE
}

/// Cea mai apropiată dintre culorile C64.
fn plain(c: [f32; 3]) -> C {
    (0..16).min_by(|a, b| far(rgb(*a).map(f32::from), c).total_cmp(&far(rgb(*b).map(f32::from), c))).unwrap_or(WHITE)
}

/// Culoarea 0-15 pentru terminalele care nu au mai multe.
fn base(c: C) -> C {
    if c < 16 {
        return c;
    }
    // O nuanță închisă nu are voie să dispară pe fondul negru.
    match plain(rgb(c).map(f32::from)) { BLACK if c & 0xFF_FFFF != 0 => DARK, x => x }
}

/// Culoarea 16-255 a terminalelor moderne: cubul de culori sau treptele de gri.
fn x256(c: C) -> u8 {
    if c < 16 {
        return X256[c as usize];
    }
    let v = rgb(c).map(f32::from);
    let step = |n: u8| if n == 0 { 0.0 } else { 55.0 + 40.0 * n as f32 };
    let n = v.map(|v| if v < 48.0 { 0 } else if v < 115.0 { 1 } else { (((v - 35.0) / 40.0) as u8).min(5) });
    let grey = (((v[0] + v[1] + v[2]) / 3.0 - 3.0) / 10.0).clamp(0.0, 23.0) as u8;
    // Culorile închise, dar vii, nu au voie să devină gri.
    let vivid = v.iter().cloned().fold(0.0, f32::max) - v.iter().cloned().fold(255.0, f32::min) > 36.0;
    if !vivid && far([8.0 + 10.0 * grey as f32; 3], v) < far(n.map(step), v) { 232 + grey } else { 16 + 36 * n[0] + 6 * n[1] + n[2] }
}

/// Câte o culoare pentru fiecare treaptă dintre două culori.
pub fn blend(a: [u8; 3], b: [u8; 3], t: f32) -> C {
    let t = t.clamp(0.0, 1.0);
    tint([0, 1, 2].map(|i| a[i] as f32 + (b[i] as f32 - a[i] as f32) * t))
}

const PET: [u8; 16] = [144, 5, 28, 159, 156, 30, 31, 158, 129, 149, 150, 151, 152, 153, 154, 155];

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Key {
    Char(char),
    Enter,
    Del,
    Esc,
    Up,
    Down,
    Left,
    Right,
    /// Un clic cu mausul pe un semn din pagină (numai în browser).
    Click(usize, usize),
}

// ---------- Pagina ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cell {
    pub ch: char,
    pub fg: C,
    pub bg: C,
}

const EMPTY: Cell = Cell { ch: ' ', fg: WHITE, bg: BLACK };

impl Cell {
    fn same(self, o: Cell) -> bool {
        self.ch == o.ch && self.bg == o.bg && (self.fg == o.fg || self.ch == ' ')
    }
}

#[derive(Clone)]
pub struct Page {
    pub w: usize,
    pub h: usize,
    /// Patru pixeli pe caracter în loc de doi: pe 40 de coloane, desenele păstrează lățimea.
    quad: bool,
    /// Fundalul unui caracter poate avea altă culoare decât negru.
    duo: bool,
    /// Terminalul are 256 de culori și toate sferturile de caracter.
    pub rich: bool,
    /// Browserul primește pozele adevărate, pe care le așază peste caractere.
    deep: bool,
    shots: Vec<Shot>,
    cells: Vec<Cell>,
}

/// O poză pentru browser: locul ei în pagină (coloană, rând, lățime, înălțime) și fișierul PNG.
#[derive(Clone)]
struct Shot {
    at: [usize; 4],
    png: Arc<Vec<u8>>,
}

impl PartialEq for Shot {
    fn eq(&self, o: &Shot) -> bool {
        self.at == o.at && Arc::ptr_eq(&self.png, &o.png)
    }
}

impl Page {
    pub fn put(&mut self, x: usize, y: usize, ch: char, fg: C, bg: C) {
        if x < self.w && y < self.h {
            self.cells[y * self.w + x] = Cell { ch, fg, bg };
        }
    }

    /// Scrie un text și întoarce coloana de după el. Ce iese din pagină este tăiat.
    pub fn text(&mut self, x: usize, y: usize, fg: C, s: &str) -> usize {
        self.on(x, y, fg, BLACK, s)
    }

    pub fn on(&mut self, x: usize, y: usize, fg: C, bg: C, s: &str) -> usize {
        let mut i = x;
        for c in s.chars().filter(|c| !c.is_control()) {
            self.put(i, y, c, fg, bg);
            i += 1;
        }
        i
    }

    pub fn mid(&mut self, y: usize, fg: C, s: &str) {
        self.text(self.w.saturating_sub(s.chars().count()) / 2, y, fg, s);
    }

    pub fn right(&mut self, y: usize, fg: C, s: &str) {
        self.text(self.w.saturating_sub(s.chars().count() + 1), y, fg, s);
    }

    pub fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, ch: char, fg: C, bg: C) {
        for j in y..y + h {
            for i in x..x + w {
                self.put(i, j, ch, fg, bg);
            }
        }
    }

    pub fn frame(&mut self, x: usize, y: usize, w: usize, h: usize, c: C, title: &str) {
        let (r, b) = (x + w - 1, y + h - 1);
        self.fill(x + 1, y, w - 2, 1, '─', c, BLACK);
        self.fill(x + 1, b, w - 2, 1, '─', c, BLACK);
        self.fill(x, y + 1, 1, h - 2, '│', c, BLACK);
        self.fill(r, y + 1, 1, h - 2, '│', c, BLACK);
        for (i, j, ch) in [(x, y, '┌'), (r, y, '┐'), (x, b, '└'), (r, b, '┘')] {
            self.put(i, j, ch, c, BLACK);
        }
        if !title.is_empty() {
            let e = self.text(x + 2, y, WHITE, &format!(" {title}"));
            self.put(e, y, ' ', c, BLACK);
        }
    }

    /// Un grafic orizontal, cu jumătăți de caracter la capăt.
    pub fn meter(&mut self, x: usize, y: usize, w: usize, c: C, part: u64, of: u64) {
        let n = (w as u64 * 2 * part).checked_div(of).unwrap_or(0).min(w as u64 * 2) as usize;
        self.fill(x, y, w, 1, '·', DARK, BLACK);
        self.fill(x, y, n / 2, 1, '█', c, BLACK);
        if n % 2 == 1 {
            self.put(x + n / 2, y, '▌', c, BLACK);
        }
    }

    /// Lățimea paginii în pixeli de desen.
    pub fn dots(&self) -> usize {
        if self.quad { self.w * 2 } else { self.w }
    }

    /// Desenează pixelii: două rânduri de pixeli pe un rând de text.
    pub fn pix(&mut self, x: usize, y: usize, p: &Pix) {
        let step = if self.quad { 2 } else { 1 };
        for j in 0..p.h.div_ceil(2) {
            for i in 0..p.w.div_ceil(step) {
                let (ch, fg, bg) = if self.quad {
                    quad([p.at(i * 2, j * 2), p.at(i * 2 + 1, j * 2), p.at(i * 2, j * 2 + 1), p.at(i * 2 + 1, j * 2 + 1)], self.duo)
                } else {
                    half(p.at(i, j * 2), p.at(i, j * 2 + 1))
                };
                self.put(x + i, y + j, ch, fg, bg);
            }
        }
    }
}

impl Page {
    /// O poză pe `w` × `h` caractere. Cele mult prea înalte sau prea late rămân întregi, cu margini.
    pub fn photo(&mut self, x: usize, y: usize, w: usize, h: usize, p: &Photo) {
        // De câte ori este un caracter mai înalt decât lat: pe C64 este pătrat.
        let tall = if self.deep { 2.2 } else if self.duo { 2.0 } else { 1.0 };
        let want = w as f32 / (h as f32 * tall);
        if self.deep {
            self.shots.push(Shot { at: [x, y, w, h], png: p.png((w * 8, h * 16, (tall * 500.0) as usize)) });
        }
        let (nx, ny) = (2 * w, 2 * h);
        let mut px = p.grid(nx, ny, want, self.rich);
        // Puțin mai mult contrast: la mărimea asta pozele par altfel spălăcite.
        let light = |c: &[f32; 3]| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11;
        let mut v: Vec<f32> = px.iter().map(light).collect();
        v.sort_by(f32::total_cmp);
        let (lo, hi) = (v[v.len() / 50].min(60.0), v[v.len() - 1 - v.len() / 50].max(140.0));
        px.iter_mut().for_each(|c| {
            let l = light(c);
            *c = c.map(|k| ((l + (k - l) * 1.25 - lo) * 250.0 / (hi - lo)).clamp(0.0, 255.0));
        });
        if self.rich {
            for j in 0..h {
                for i in 0..w {
                    let at = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| px[(j * 2 + b) * nx + i * 2 + a]);
                    let (ch, f, b) = split(at);
                    self.put(x + i, y + j, ch, f, b);
                }
            }
            return;
        }
        // Cu 16 culori, fiecare caracter primește semnul și culorile care seamănă cel mai bine cu bucata lui de poză.
        let inks = if self.duo { PC } else { PET_INKS };
        for j in 0..h {
            for i in 0..w {
                let at = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| px[(j * 2 + b) * nx + i * 2 + a]);
                self.cells[(y + j) * self.w + x + i] = closest(at, inks);
            }
        }
    }
}

/// Culorile unui calculator, cum se văd pe ecranul lui, și dacă pot sta în fundal.
type Inks = &'static [(C, [u8; 3], bool)];
/// Un PC în mod text: 16 culori în față, 8 în spate.
const PC: Inks = &[
    (BLACK, [0, 0, 0], true), (BLUE, [0, 0, 170], true), (GREEN, [0, 170, 0], true), (RED, [170, 0, 0], true), (PURPLE, [170, 0, 170], true), (BROWN, [170, 85, 0], true), (GREY, [170, 170, 170], true),
    (DARK, [85, 85, 85], false), (SKY, [85, 85, 255], false), (LIME, [85, 255, 85], false), (CYAN, [85, 255, 255], false), (PINK, [255, 85, 85], false), (YELLOW, [255, 255, 85], false), (WHITE, [255, 255, 255], false),
];
/// Un C64: o culoare de caracter pe fondul negru.
const PET_INKS: Inks = &[
    (BLACK, RGB[0], true), (WHITE, RGB[1], false), (RED, RGB[2], false), (CYAN, RGB[3], false), (PURPLE, RGB[4], false), (GREEN, RGB[5], false), (BLUE, RGB[6], false), (YELLOW, RGB[7], false),
    (ORANGE, RGB[8], false), (BROWN, RGB[9], false), (PINK, RGB[10], false), (DARK, RGB[11], false), (GREY, RGB[12], false), (LIME, RGB[13], false), (SKY, RGB[14], false), (SILVER, RGB[15], false),
];

/// Caracterul care seamănă cel mai bine cu patru puncte. Fiecare se alege singur, ca suprafețele mari să rămână liniștite.
fn closest(p: [[f32; 3]; 4], inks: Inks) -> Cell {
    // Cât din fiecare sfert este acoperit de culoarea din față.
    const PC_SHAPES: &[(char, [f32; 4])] = &[('█', [1.0; 4]), ('▀', [1.0, 1.0, 0.0, 0.0]), ('▄', [0.0, 0.0, 1.0, 1.0]), ('▌', [1.0, 0.0, 1.0, 0.0]), ('▐', [0.0, 1.0, 0.0, 1.0]), ('░', [0.25; 4]), ('▒', [0.5; 4]), ('▓', [0.75; 4])];
    const PET_SHAPES: &[(char, [f32; 4])] = &[
        ('█', [1.0; 4]), ('▒', [0.5; 4]), ('▘', [1.0, 0.0, 0.0, 0.0]), ('▝', [0.0, 1.0, 0.0, 0.0]), ('▀', [1.0, 1.0, 0.0, 0.0]), ('▖', [0.0, 0.0, 1.0, 0.0]), ('▌', [1.0, 0.0, 1.0, 0.0]), ('▞', [0.0, 1.0, 1.0, 0.0]),
        ('▛', [1.0, 1.0, 1.0, 0.0]), ('▗', [0.0, 0.0, 0.0, 1.0]), ('▚', [1.0, 0.0, 0.0, 1.0]), ('▐', [0.0, 1.0, 0.0, 1.0]), ('▜', [1.0, 1.0, 0.0, 1.0]), ('▄', [0.0, 0.0, 1.0, 1.0]), ('▙', [1.0, 0.0, 1.0, 1.0]), ('▟', [0.0, 1.0, 1.0, 1.0]),
    ];
    let pc = inks.len() == PC.len();
    let mut best = (p.iter().map(|c| far(*c, [0.0; 3])).sum::<f32>(), EMPTY);
    for (bg, b, _) in inks.iter().filter(|k| k.2) {
        let b = b.map(f32::from);
        for (fg, f, _) in inks.iter().filter(|k| k.0 != *bg) {
            let f = f.map(f32::from);
            // Două culori foarte diferite, amestecate fin, se văd ca un model, nu ca o nuanță.
            let noise = far(f, b) * 0.05;
            for (ch, m) in if pc { PC_SHAPES } else { PET_SHAPES } {
                let mut e = if m[0] == 1.0 || m[0] == 0.0 { 0.0 } else { noise };
                for i in 0..4 {
                    e += far(p[i], [0, 1, 2].map(|k| b[k] + (f[k] - b[k]) * m[i]));
                }
                if e < best.0 {
                    best = (e, Cell { ch: *ch, fg: *fg, bg: *bg });
                }
            }
        }
    }
    best.1
}

/// Împarte patru puncte în două culori, cu cea mai mică greșeală.
fn split(p: [[f32; 3]; 4]) -> (char, C, C) {
    const SHAPES: [char; 8] = ['█', '▘', '▝', '▀', '▖', '▌', '▞', '▛'];
    let mean = |m: usize, on: bool| {
        let v: Vec<[f32; 3]> = (0..4).filter(|i| (m >> i & 1 == 1) == on).map(|i| p[i]).collect();
        [0, 1, 2].map(|k| v.iter().map(|c| c[k]).sum::<f32>() / v.len().max(1) as f32)
    };
    let mut best = (f32::MAX, 0, [0.0; 3], [0.0; 3]);
    for m in 0..8 {
        let (a, b) = (mean(m, true), mean(m, false));
        let e: f32 = (0..4).map(|i| far(p[i], if m >> i & 1 == 1 { a } else { b })).sum();
        // O singură culoare este de preferat când diferența nu se vede.
        if e + if m == 0 { 0.0 } else { 60.0 } < best.0 {
            best = (e, m, a, b);
        }
    }
    let (_, m, a, b) = best;
    if m == 0 { (' ', WHITE, tint(b)) } else { (SHAPES[m], tint(a), tint(b)) }
}

fn half(t: C, b: C) -> (char, C, C) {
    match (t, b) {
        (BLACK, BLACK) => (' ', WHITE, BLACK),
        (t, b) if t == b => ('█', t, BLACK),
        (BLACK, b) => ('▄', b, BLACK),
        // Fundalurile clasice nu au variantă aprinsă, deci culoarea aprinsă stă în față.
        (t, b) if CGA[base(b) as usize].0 > CGA[base(t) as usize].0 => ('▄', b, t),
        (t, b) => ('▀', t, b),
    }
}

/// Patru pixeli într-un caracter: culoarea cea mai deasă, pe negru sau pe a doua culoare.
fn quad(p: [C; 4], duo: bool) -> (char, C, C) {
    const SHAPES: [char; 16] = [' ', '▘', '▝', '▀', '▖', '▌', '▞', '▛', '▗', '▚', '▐', '▜', '▄', '▙', '▟', '█'];
    let count = |c: C| p.iter().filter(|x| **x == c).count();
    let Some(fg) = p.iter().copied().filter(|c| *c != BLACK).max_by_key(|c| count(*c)) else { return (' ', WHITE, BLACK) };
    let bg = if duo { p.iter().copied().filter(|c| *c != fg).max_by_key(|c| count(*c)).unwrap_or(BLACK) } else { BLACK };
    let bits = (0..4).filter(|i| if duo { p[*i] == fg } else { p[*i] != BLACK }).map(|i| 1 << i).sum::<usize>();
    (SHAPES[bits], fg, bg)
}

// ---------- Codurile de caractere ----------

/// Literele fără diacritice, pentru terminalele care nu le au.
pub fn fold(c: char) -> char {
    match c {
        'ă' | 'â' | 'á' | 'à' | 'ä' | 'ã' => 'a',
        'Ă' | 'Â' | 'Á' | 'À' | 'Ä' => 'A',
        'î' | 'í' | 'ï' | 'ì' => 'i',
        'Î' | 'Í' => 'I',
        'ș' | 'ş' => 's',
        'Ș' | 'Ş' => 'S',
        'ț' | 'ţ' => 't',
        'Ț' | 'Ţ' => 'T',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'É' | 'È' => 'E',
        'ó' | 'ö' | 'ô' | 'ò' => 'o',
        'Ö' | 'Ó' => 'O',
        'ú' | 'ü' | 'û' | 'ù' => 'u',
        'Ü' | 'Ú' => 'U',
        'ç' => 'c',
        'ñ' => 'n',
        'ß' => 's',
        '„' | '”' | '“' | '«' | '»' => '"',
        '’' | '‘' | '`' => '\'',
        '–' | '—' | '·' | '_' => '-',
        '…' => '.',
        '×' => 'x',
        c if c.is_ascii() => c,
        _ => '?',
    }
}

/// Setul cu litere mici al C64. Întoarce codul și dacă trebuie scris invers (negativ).
fn petscii(c: char) -> (u8, bool) {
    let b = match c {
        '█' => return (32, true),
        '▀' => return (0xA2, true),
        '▐' => return (0xA1, true),
        '▞' => return (0xBF, true),
        '▛' => return (0xAC, true),
        '▜' => return (0xBB, true),
        '▙' => return (0xBC, true),
        '▟' => return (0xBE, true),
        '▄' => 0xA2,
        '▌' => 0xA1,
        '▗' => 0xAC,
        '▖' => 0xBB,
        '▝' => 0xBC,
        '▘' => 0xBE,
        '▚' => 0xBF,
        '░' | '▒' | '▓' => 0xA6,
        '─' | '═' => 0xC0,
        '│' | '║' => 0xDD,
        '┌' => 0xB0,
        '┐' => 0xAE,
        '└' => 0xAD,
        '┘' => 0xBD,
        '├' => 0xAB,
        '┤' => 0xB3,
        '┬' => 0xB2,
        '┴' => 0xB1,
        '┼' => 0xDB,
        '✓' => 0xBA,
        '▲' | '↑' => 0x5E,
        '▼' | '↓' => b'V' + 128,
        '►' | '→' => b'>',
        '◄' | '←' => b'<',
        '●' | '♦' | '♥' | '•' | '✶' => b'*',
        '·' => b'.',
        '_' => 0xA4,
        // După un semn de citare, C64 tipărește codurile de culoare în loc să le execute.
        '"' | '„' | '”' | '“' | '«' | '»' => b'\'',
        c => match fold(c) {
            '\n' => 13,
            c @ 'a'..='z' => c as u8 - 32,
            c @ 'A'..='Z' => c as u8 + 128,
            c @ (' '..='@' | '[' | ']') => c as u8,
            '{' => b'(',
            '}' => b')',
            '|' => 0xDD,
            _ => b'?',
        },
    };
    (b, false)
}

fn from_petscii(b: u8) -> Option<char> {
    match b {
        0x41..=0x5A => Some((b + 32) as char),
        0xC1..=0xDA => Some((b - 128) as char),
        0x61..=0x7A => Some((b - 32) as char),
        0x20..=0x40 | 0x5B | 0x5D => Some(b as char),
        0xA0 => Some(' '),
        _ => None,
    }
}

fn cp437(c: char) -> u8 {
    match c {
        '█' => 0xDB, '▀' => 0xDF, '▄' => 0xDC, '▌' => 0xDD, '▐' => 0xDE, '░' => 0xB0, '▒' => 0xB1, '▓' => 0xB2,
        '─' => 0xC4, '│' => 0xB3, '┌' => 0xDA, '┐' => 0xBF, '└' => 0xC0, '┘' => 0xD9, '├' => 0xC3, '┤' => 0xB4, '┬' => 0xC2, '┴' => 0xC1, '┼' => 0xC5,
        '═' => 0xCD, '║' => 0xBA, '·' => 0xFA, '•' | '●' => 0xFE, '✓' => 0xFB, '▲' | '↑' => b'^', '▼' | '↓' => b'v', '►' | '→' => 0xAF, '◄' | '←' => 0xAE,
        '♥' | '♦' | '✶' => b'*', '▘' | '▝' => 0xDF, '▖' | '▗' => 0xDC, '▚' | '▞' => 0xB1, '▛' | '▜' | '▙' | '▟' => 0xDB,
        'â' => 0x83, 'ä' => 0x84, 'é' => 0x82, 'è' => 0x8A, 'ê' => 0x88, 'î' => 0x8C, 'ö' => 0x94, 'ô' => 0x93, 'ü' => 0x81, 'ç' => 0x87, 'Ö' => 0x99, 'Ü' => 0x9A,
        '_' => b'_', '`' => b'`',
        c => fold(c) as u8,
    }
}

/// Ce culori sunt deja setate în terminal.
#[derive(Default)]
struct Ink {
    fg: Option<C>,
    bg: Option<C>,
    rev: bool,
}

// ---------- Terminalul ----------

pub struct Term {
    pub line: Line,
    buf: VecDeque<u8>,
    pub kind: Kind,
    pub telnet: bool,
    after_cr: bool,
    pub ro: bool,
    pub idle: Duration,
    pub wide: bool,
    last_key: Instant,
    /// Pagina aflată pe ecran; `None` = a fost scris și altceva, deci se desenează din nou.
    last: Option<Page>,
    /// Coloana raportată de terminal la întrebarea despre poziția cursorului.
    cpr: Option<u16>,
    pub cols: Option<u16>,
    /// Browserul arată orice culoare, nu numai cele 256 ale terminalelor.
    pub deep: bool,
    /// Pozele pe care le arată acum browserul.
    shown: Vec<Shot>,
}

fn base64(b: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as usize) << 16 | (*c.get(1).unwrap_or(&0) as usize) << 8 | *c.get(2).unwrap_or(&0) as usize;
        for i in 0..4 {
            s.push(if i > c.len() { '=' } else { A[n >> (18 - 6 * i) & 63] as char });
        }
    }
    s
}

impl Term {
    pub fn new(line: Line, idle: Duration) -> Term {
        Term { line, buf: VecDeque::new(), kind: Kind::Utf8, telnet: false, after_cr: false, ro: false, idle, wide: true, last_key: Instant::now(), last: None, cpr: None, cols: None, deep: false, shown: vec![] }
    }

    pub fn t<'a>(&self, ro: &'a str, en: &'a str) -> &'a str {
        if self.ro { ro } else { en }
    }

    pub fn pet(&self) -> bool {
        self.kind == Kind::Petscii
    }

    pub fn page(&self) -> Page {
        // Pe ultima coloană, C64 trece singur la rândul următor.
        let (w, h) = (if self.wide { 80 } else { 39 }, 24);
        Page { w, h, quad: !self.wide, duo: !self.pet(), rich: self.kind == Kind::Utf8, deep: self.deep, shots: vec![], cells: vec![EMPTY; w * h] }
    }

    /// Lățimea bună pentru text curgător.
    pub fn width(&self) -> usize {
        if self.wide { 76 } else { 38 }
    }

    pub async fn raw(&self, b: Vec<u8>) -> G<()> {
        self.line.tx.send(b).await.map_err(|_| Gone)
    }

    fn wipe(&self) -> Vec<u8> {
        match self.kind {
            Kind::Petscii => vec![14, 8, 146, 147],
            Kind::Utf8 => b"\x1b[0;48;5;16m\x1b[2J\x1b[H".to_vec(),
            Kind::Cp437 => b"\x1b[0;40m\x1b[2J\x1b[H".to_vec(),
        }
    }

    fn goto(&self, x: usize, y: usize) -> Vec<u8> {
        if self.pet() {
            [vec![19], vec![17; y], vec![29; x]].concat()
        } else {
            format!("\x1b[{};{}H", y + 1, x + 1).into_bytes()
        }
    }

    /// Drumul cel mai scurt de la locul cursorului; un Commodore nu are mutare directă.
    fn hop(&self, from: Option<(usize, usize)>, x: usize, y: usize) -> Vec<u8> {
        match from {
            Some((a, b)) if self.pet() && a.abs_diff(x) + b.abs_diff(y) <= x + y => {
                [vec![if y < b { 145 } else { 17 }; y.abs_diff(b)], vec![if x < a { 157 } else { 29 }; x.abs_diff(a)]].concat()
            }
            Some((a, b)) if !self.pet() && b == y && a < x => format!("\x1b[{}C", x - a).into_bytes(),
            _ => self.goto(x, y),
        }
    }

    fn sgr(&self, n: u8, c: C) -> String {
        match rgb(c) {
            [r, g, b] if self.deep && c >= 16 => format!("{n};2;{r};{g};{b}"),
            _ => format!("{n};5;{}", x256(c)),
        }
    }

    fn cell(&self, out: &mut Vec<u8>, ink: &mut Ink, mut c: Cell) {
        // Un spațiu colorat umple celula în orice font; un bloc desenat poate lăsa dungi.
        if c.ch == '█' && self.kind == Kind::Utf8 {
            c = Cell { ch: ' ', fg: WHITE, bg: c.fg };
        }
        if self.pet() {
            c = Cell { fg: base(c.fg), bg: base(c.bg), ..c };
            let (b, mut rev) = petscii(c.ch);
            let mut col = c.fg;
            if c.bg != BLACK {
                (rev, col) = (!rev, c.bg);
            }
            if rev != ink.rev {
                out.push(if rev { 18 } else { 146 });
                ink.rev = rev;
            }
            if (b != 32 || rev) && ink.fg != Some(col) {
                out.push(PET[col as usize]);
                ink.fg = Some(col);
            }
            return out.push(b);
        }
        if self.kind == Kind::Cp437 {
            c = Cell { fg: base(c.fg), bg: base(c.bg), ..c };
        }
        let fg = (c.ch != ' ' && ink.fg != Some(c.fg)).then_some(c.fg);
        let bg = (ink.bg != Some(c.bg)).then_some(c.bg);
        if fg.is_some() || bg.is_some() {
            if self.kind == Kind::Utf8 {
                let s: Vec<String> = [fg.map(|f| self.sgr(38, f)), bg.map(|b| self.sgr(48, b))].into_iter().flatten().collect();
                out.extend(format!("\x1b[{}m", s.join(";")).bytes());
            } else {
                let (b, n) = CGA[c.fg as usize];
                out.extend(format!("\x1b[0{};{};{}m", if b == 1 { ";1" } else { "" }, 30 + n, 40 + CGA[c.bg as usize].1).bytes());
                ink.fg = Some(c.fg);
            }
            ink.fg = fg.or(ink.fg);
            ink.bg = Some(c.bg);
        }
        if self.kind == Kind::Utf8 {
            out.extend(c.ch.encode_utf8(&mut [0; 4]).as_bytes());
        } else {
            out.push(cp437(c.ch));
        }
    }

    /// Pozele care se schimbă față de ce arată acum browserul: fiecare cu locul ei, sau nimic ca să dispară toate.
    fn overlay(&mut self, now: &[Shot]) -> Vec<u8> {
        if now == self.shown {
            return vec![];
        }
        self.shown = now.to_vec();
        let all: Vec<String> = now.iter().map(|s| format!("{},{},{},{},{}", s.at[0], s.at[1], s.at[2], s.at[3], base64(&s.png))).collect();
        format!("\x1b]778;{}\x07", all.join(";")).into_bytes()
    }

    /// Aduce pagina pe ecran, trimițând numai ce s-a schimbat.
    pub async fn show(&mut self, p: &Page) -> G<()> {
        let (mut out, mut ink) = (self.overlay(&p.shots), Ink::default());
        let pictures = out.len();
        if !self.pet() {
            out.extend(b"\x1b[?25l");
        }
        match self.last.take().filter(|l| (l.w, l.h) == (p.w, p.h)) {
            None => {
                out.extend(self.wipe());
                ink.bg = Some(BLACK);
                for (y, row) in p.cells.chunks(p.w).enumerate() {
                    let n = row.iter().rposition(|c| !c.same(EMPTY)).map_or(0, |i| i + 1);
                    row[..n].iter().for_each(|c| self.cell(&mut out, &mut ink, *c));
                    if y + 1 < p.h {
                        out.extend(if self.pet() { &b"\r"[..] } else { b"\r\n" });
                        ink.rev = false;
                    }
                }
            }
            Some(l) => {
                let mut cursor = None;
                for y in 0..p.h {
                    let (a, b) = (&l.cells[y * p.w..][..p.w], &p.cells[y * p.w..][..p.w]);
                    let mut x = 0;
                    while x < p.w {
                        if a[x].same(b[x]) {
                            x += 1;
                            continue;
                        }
                        // Schimbările apropiate pleacă împreună: e mai scurt decât încă o mutare.
                        let mut e = x + 1;
                        while let Some(k) = (e..(e + 5).min(p.w)).find(|k| !a[*k].same(b[*k])) {
                            e = k + 1;
                        }
                        out.extend(self.hop(cursor, x, y));
                        cursor = Some((e, y));
                        b[x..e].iter().for_each(|c| self.cell(&mut out, &mut ink, *c));
                        x = e;
                    }
                }
                if pictures == 0 && out.len() <= 6 {
                    self.last = Some(p.clone());
                    return Ok(());
                }
            }
        }
        if ink.rev && self.pet() {
            out.push(146);
        }
        self.last = Some(p.clone());
        self.raw(out).await
    }

    /// Următoarea pagină se desenează de la zero.
    pub fn stale(&mut self) {
        self.last = None;
    }

    /// Text curgător. Vine și de la utilizatori, deci caracterele de control nu trec niciodată.
    pub async fn say(&mut self, c: C, s: &str) -> G<()> {
        self.last = None;
        let (mut out, mut ink) = (self.overlay(&[]), Ink { bg: Some(BLACK), ..Ink::default() });
        if self.pet() {
            out.push(PET[base(c) as usize]);
        } else if self.kind == Kind::Cp437 {
            ink.bg = None;
        }
        for ch in s.chars() {
            match ch {
                '\n' => {
                    out.extend(if self.pet() { &b"\r"[..] } else { b"\r\n" });
                    ink.rev = false;
                }
                ch if ch.is_control() => {}
                ch => self.cell(&mut out, &mut ink, Cell { ch, fg: c, bg: BLACK }),
            }
        }
        if ink.rev {
            out.push(146);
        }
        self.raw(out).await
    }

    pub async fn clear(&mut self) -> G<()> {
        self.last = None;
        let out = [self.overlay(&[]), self.wipe()].concat();
        self.raw(out).await
    }

    async fn byte(&mut self) -> G<u8> {
        loop {
            if let Some(b) = self.buf.pop_front() {
                return Ok(b);
            }
            match timeout(self.idle, self.line.rx.recv()).await {
                Ok(Some(v)) => self.buf.extend(v),
                _ => return Err(Gone),
            }
        }
    }

    /// Așteaptă să vină ceva de la tastatură. Poate fi întreruptă fără să piardă nimic.
    pub async fn ready(&mut self, d: Duration) -> G<bool> {
        if !self.buf.is_empty() {
            return Ok(true);
        }
        match timeout(d, self.line.rx.recv()).await {
            Ok(Some(v)) => {
                self.buf.extend(v);
                Ok(true)
            }
            Ok(None) => Err(Gone),
            Err(_) => Ok(false),
        }
    }

    /// Un octet de text, fără comenzile protocolului telnet.
    pub async fn clean(&mut self) -> G<u8> {
        loop {
            let b = self.byte().await?;
            if !self.telnet || b != 255 {
                return Ok(b);
            }
            match self.byte().await? {
                255 => return Ok(255),
                250 => {
                    let mut v = vec![];
                    loop {
                        match self.byte().await? {
                            255 => match self.byte().await? {
                                240 => break,
                                b => v.push(b),
                            },
                            b if v.len() < 64 => v.push(b),
                            _ => {}
                        }
                    }
                    // Dimensiunea ferestrei (NAWS).
                    if let [31, a, b, ..] = v[..] {
                        self.cols = Some(u16::from_be_bytes([a, b]));
                    }
                }
                251..=254 => {
                    self.byte().await?;
                }
                _ => {}
            }
        }
    }

    /// O tastă, sau `None` dacă octetul nu înseamnă nimic pentru noi.
    async fn token(&mut self) -> G<Option<Key>> {
        let b = self.clean().await?;
        let cr = std::mem::replace(&mut self.after_cr, b == 13);
        if b == 13 {
            return Ok(Some(Key::Enter));
        }
        if self.pet() {
            return Ok(match b {
                20 => Some(Key::Del),
                17 => Some(Key::Down),
                145 => Some(Key::Up),
                29 => Some(Key::Right),
                157 => Some(Key::Left),
                // F1, săgeata la stânga și RUN/STOP duc înapoi.
                133 | 95 | 3 => Some(Key::Esc),
                _ => from_petscii(b).map(Key::Char),
            });
        }
        Ok(match b {
            10 | 0 if cr => None,
            10 => Some(Key::Enter),
            8 | 127 => Some(Key::Del),
            27 => {
                // Tasta Esc singură nu este urmată imediat de nimic.
                if self.buf.is_empty() && !self.ready(Duration::from_millis(60)).await? {
                    return Ok(Some(Key::Esc));
                }
                if !matches!(self.buf.front(), Some(b'[' | b'O')) {
                    return Ok(Some(Key::Esc));
                }
                self.buf.pop_front();
                let mut par = vec![];
                let end = loop {
                    match self.clean().await? {
                        b @ 0x40..=0x7E => break b,
                        b if par.len() < 32 => par.push(b),
                        _ => {}
                    }
                };
                match end {
                    b'A' => Some(Key::Up),
                    b'B' => Some(Key::Down),
                    b'C' => Some(Key::Right),
                    b'D' => Some(Key::Left),
                    // Mausul: <buton;coloană;rând. Bara de jos înseamnă înapoi.
                    b'M' if par.first() == Some(&b'<') => {
                        let n: Vec<usize> = String::from_utf8_lossy(&par[1..]).split(';').filter_map(|x| x.parse().ok()).collect();
                        match n[..] {
                            [0, _, 24] => Some(Key::Esc),
                            [0, x, y] => Some(Key::Click(x.saturating_sub(1), y.saturating_sub(1))),
                            [64, ..] => Some(Key::Up),
                            [65, ..] => Some(Key::Down),
                            _ => None,
                        }
                    }
                    b'R' => {
                        self.cpr = std::str::from_utf8(&par).ok().and_then(|p| p.split(';').nth(1)?.parse().ok());
                        None
                    }
                    _ => None,
                }
            }
            32..=126 => Some(Key::Char(b as char)),
            0xC2..=0xF4 if self.kind == Kind::Utf8 => {
                let n = if b >= 0xF0 { 3 } else if b >= 0xE0 { 2 } else { 1 };
                let mut v = vec![b];
                for _ in 0..n {
                    v.push(self.clean().await?);
                }
                std::str::from_utf8(&v).ok().and_then(|s| s.chars().next()).filter(|c| !c.is_control()).map(Key::Char)
            }
            _ => None,
        })
    }

    pub async fn key(&mut self) -> G<Key> {
        loop {
            if let Some(k) = self.token().await? {
                self.last_key = Instant::now();
                return Ok(k);
            }
        }
    }

    /// O tastă, dacă vine în timpul dat. Cine nu apasă nimic mult timp este deconectat.
    pub async fn key_in(&mut self, d: Duration) -> G<Option<Key>> {
        let end = Instant::now() + d;
        loop {
            if self.last_key.elapsed() > self.idle {
                return Err(Gone);
            }
            if !self.ready(end.saturating_duration_since(Instant::now())).await? {
                return Ok(None);
            }
            if let Some(k) = self.token().await? {
                self.last_key = Instant::now();
                return Ok(Some(k));
            }
        }
    }

    /// Află singur ce știe terminalul: scrie un semn de trei octeți și întreabă unde a ajuns cursorul.
    pub async fn probe(&mut self) -> G<()> {
        self.raw("\r█\x1b[6n".as_bytes().to_vec()).await?;
        // Limita cuprinde și așteptarea de după comenzile telnet, care nu sunt taste.
        let answer = timeout(Duration::from_millis(1500), async {
            while self.cpr.is_none() {
                self.token().await?;
            }
            Ok(())
        });
        if let Ok(r) = answer.await {
            r?;
        }
        if self.cpr.is_some_and(|c| c > 2) {
            self.kind = Kind::Cp437;
        } else if self.cpr.is_none() {
            // Un program de pe vremea Pentium nu știe întrebarea; alege omul.
            self.raw(b"\r \r\n1 DOS / WINDOWS 95-XP (ANSI)\r\n2 LINUX / MAC / XTERM (UTF-8)\r\n".to_vec()).await?;
            loop {
                match self.key().await? {
                    Key::Char('1') | Key::Enter => self.kind = Kind::Cp437,
                    Key::Char('2') => {}
                    _ => continue,
                }
                break;
            }
        }
        self.wide = self.cols.is_none_or(|c| c == 0 || c >= 80);
        Ok(())
    }

    pub async fn rub(&self, n: usize) -> G<()> {
        self.raw(if self.pet() { vec![20; n] } else { b"\x08 \x08".repeat(n) }).await
    }

    /// Un răspuns de cel mult `max` semne, din care se văd ultimele `room`.
    async fn field(&mut self, room: usize, max: usize, hide: bool) -> G<Option<String>> {
        if !self.pet() {
            self.raw(b"\x1b[?25h".to_vec()).await?;
        }
        let mut s: Vec<char> = vec![];
        loop {
            let old = s.len();
            match self.key().await? {
                Key::Enter => return Ok(Some(s.iter().collect::<String>().trim().to_string())),
                Key::Esc => return Ok(None),
                Key::Del => {
                    s.pop();
                }
                Key::Char(c) if old < max => s.push(c),
                _ => {}
            }
            if old > room || s.len() > room {
                // Textul a trecut de marginea câmpului: fereastra alunecă peste el.
                self.raw(if self.pet() { vec![157; room] } else { format!("\x1b[{room}D").into_bytes() }).await?;
                let tail: String = s[s.len() - room..].iter().map(|c| if hide { '*' } else { *c }).collect();
                self.say(WHITE, &tail).await?;
            } else if s.len() < old {
                self.rub(1).await?;
            } else if s.len() > old {
                self.say(WHITE, &if hide { '*' } else { s[old] }.to_string()).await?;
            }
        }
    }

    /// O întrebare într-un loc anume al paginii, cu un câmp vizibil.
    pub async fn ask_at(&mut self, p: &Page, x: usize, y: usize, prompt: &str, max: usize, hide: bool) -> G<String> {
        let mut q = p.clone();
        q.fill(0, y, q.w, 1, ' ', WHITE, BLACK);
        let e = q.text(x, y, CYAN, prompt);
        let room = max.min(q.w.saturating_sub(e + 1));
        q.fill(e, y, room, 1, '·', DARK, BLACK);
        self.show(&q).await?;
        self.raw(self.goto(e, y)).await?;
        let s = self.field(room, max, hide).await?;
        // Câmpul a schimbat numai rândul lui: restul paginii este încă pe ecran.
        q.fill(0, y, q.w, 1, '▒', BLACK, BLACK);
        self.last = Some(q);
        Ok(s.unwrap_or_default())
    }

    pub async fn pause(&mut self) -> G<()> {
        self.say(GREY, self.t("\nApasă ENTER ", "\nPress ENTER ").to_string().as_str()).await?;
        while !matches!(self.key().await?, Key::Enter | Key::Esc | Key::Char(' ')) {}
        Ok(())
    }

    /// Scrie un text pe mai multe rânduri; cuvântul care nu încape trece singur pe rândul următor.
    pub async fn write_up(&mut self, lines: usize) -> G<String> {
        let w = self.width() - 2;
        if !self.pet() {
            self.raw(b"\x1b[?25h".to_vec()).await?;
        }
        let (mut out, mut l) = (Vec::<String>::new(), String::new());
        self.say(DARK, "> ").await?;
        while out.len() < lines {
            match self.key().await? {
                Key::Enter => {
                    if l.trim().is_empty() {
                        break;
                    }
                    out.push(std::mem::take(&mut l));
                    self.say(DARK, "\n> ").await?;
                }
                Key::Esc => return Ok(String::new()),
                Key::Del => {
                    if l.pop().is_some() {
                        self.rub(1).await?;
                    }
                }
                Key::Char(c) => {
                    if l.chars().count() >= w {
                        let rest: String = match l.rfind(' ') {
                            Some(i) if c != ' ' && l.len() - i < 20 => l.split_off(i),
                            _ => String::new(),
                        };
                        self.rub(rest.chars().count()).await?;
                        out.push(std::mem::replace(&mut l, rest.trim_start().to_string()));
                        self.say(DARK, "\n> ").await?;
                        let again = l.clone();
                        self.say(WHITE, &again).await?;
                        if c == ' ' {
                            continue;
                        }
                    }
                    l.push(c);
                    self.say(WHITE, &c.to_string()).await?;
                }
                _ => {}
            }
        }
        Ok(out.join("\n").trim().to_string())
    }
}

pub fn wrap(s: &str, w: usize) -> Vec<String> {
    let mut out = vec![];
    for p in s.lines() {
        let mut l = String::new();
        for word in p.split(' ') {
            let mut word: Vec<char> = word.chars().collect();
            if !l.is_empty() && l.chars().count() + 1 + word.len() > w {
                out.push(std::mem::take(&mut l));
            } else if !l.is_empty() {
                l.push(' ');
            }
            while word.len() > w {
                out.push(word.drain(..w).collect());
            }
            l.extend(word);
        }
        out.push(l);
    }
    out
}

pub fn cut(s: &str, n: usize) -> String {
    let v: Vec<char> = s.chars().collect();
    if v.len() <= n { s.to_string() } else { v[..n.saturating_sub(1)].iter().collect::<String>() + "." }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_forms() {
        assert_eq!("Ană ș\n".chars().map(|c| petscii(c).0).collect::<Vec<_>>(), [0xC1, 0x4E, 0x41, 0x20, 0x53, 13]);
        assert_eq!([0x41u8, 0xC1, 0x31].map(from_petscii), [Some('a'), Some('A'), Some('1')]);
        // Semnul de citare ar bloca un C64, iar codurile de control nu au voie să treacă.
        assert_eq!(petscii('"').0, b'\'');
        assert_eq!(cp437('█'), 0xDB);
        assert_eq!(wrap("unu doi trei patru", 8), ["unu doi", "trei", "patru"]);
        assert_eq!(wrap("abcdefghij kl", 4), ["abcd", "efgh", "ij", "kl"]);
        assert_eq!(cut("calculator", 5), "calc.");
    }

    #[test]
    fn pixels_become_characters() {
        assert_eq!(half(RED, BLACK), ('▀', RED, BLACK));
        assert_eq!(half(RED, RED), ('█', RED, BLACK));
        assert_eq!(quad([RED, BLACK, BLACK, RED], false), ('▚', RED, BLACK));
        // Un C64 nu poate avea două culori într-un caracter.
        assert_eq!(quad([RED, RED, RED, BLUE], false), ('█', RED, BLACK));
        assert_eq!(quad([RED, RED, RED, BLUE], true), ('▛', RED, BLUE));
    }

    #[tokio::test]
    async fn the_browser_gets_whole_pictures() {
        let (tx, mut out) = tokio::sync::mpsc::channel(9);
        let (_keep, rx) = tokio::sync::mpsc::channel(9);
        let mut t = Term::new(Line { rx, tx }, Duration::from_secs(1));
        t.deep = true;
        let f = Photo::new(2, 2, vec![[200, 30, 30]; 4]);
        let mut p = t.page();
        p.photo(2, 3, 10, 5, &f);
        let mut sent = async |t: &mut Term, p: &Page| {
            assert!(t.show(p).await.is_ok());
            String::from_utf8_lossy(&out.try_recv().unwrap_or_default()).into_owned()
        };
        let a = sent(&mut t, &p).await;
        assert!(a.starts_with("\x1b]778;2,3,10,5,iVBORw0KGgo") && a.contains('\x07'), "{}", &a[..60]);
        // Aceeași poză nu pleacă de două ori, iar pagina următoare o scoate.
        p.text(0, 20, WHITE, "altceva");
        assert!(!sent(&mut t, &p).await.contains("778"));
        let empty = t.page();
        assert!(sent(&mut t, &empty).await.starts_with("\x1b]778;\x07"));
    }

    #[test]
    fn sixteen_colours_keep_the_shape() {
        // Un pătrat alb pe albastru, în colțul din stânga sus: rămâne acolo pe orice calculator.
        let f = Photo::new(16, 8, (0..128).map(|i| if i % 16 < 8 && i / 16 < 4 { [255; 3] } else { [0, 0, 170] }).collect());
        for (pc, w) in [(true, 16), (false, 8)] {
            let mut p = Page { w, h: 4, quad: false, duo: pc, rich: false, deep: false, shots: vec![], cells: vec![EMPTY; w * 4] };
            p.photo(0, 0, w, 4, &f);
            let (a, b) = (p.cells[0], p.cells[w * 4 - 1]);
            assert!(a.fg == WHITE && a.ch == '█' && p.shots.is_empty(), "{:?}", (a.ch, a.fg, a.bg));
            assert!(b.fg != WHITE || b.ch == ' ', "{:?}", (b.ch, b.fg, b.bg));
        }
    }

    #[tokio::test]
    async fn sends_only_the_changes() {
        let (tx, mut out) = tokio::sync::mpsc::channel(9);
        let (_keep, rx) = tokio::sync::mpsc::channel(9);
        let mut t = Term::new(Line { rx, tx }, Duration::from_secs(1));
        let mut p = t.page();
        p.text(3, 2, LIME, "Salut");
        assert!(t.show(&p).await.is_ok());
        let first = out.recv().await.unwrap();
        assert!(first.windows(5).any(|w| w == b"Salut"));
        p.text(7, 2, LIME, "!");
        assert!(t.show(&p).await.is_ok());
        let second = out.recv().await.unwrap();
        assert!(second.len() < 40 && second.ends_with(b"!"), "{second:?}");
        // Nimic schimbat, nimic trimis.
        assert!(t.show(&p).await.is_ok() && out.try_recv().is_err());
    }
}
