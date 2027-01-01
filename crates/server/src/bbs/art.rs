//! Desenele BBS-ului: litere mari, tablouri și două animații, toate desenate din cod.

use super::term::*;

/// Un tablou de pixeli. Negrul este și transparent.
#[derive(Clone)]
pub struct Pix {
    pub w: usize,
    pub h: usize,
    d: Vec<C>,
}

/// Numere la întâmplare, mereu aceleași pentru aceeași sămânță.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

impl Pix {
    pub fn new(w: usize, h: usize) -> Pix {
        Pix { w, h, d: vec![BLACK; w * h] }
    }

    pub fn at(&self, x: usize, y: usize) -> C {
        if x < self.w && y < self.h { self.d[y * self.w + x] } else { BLACK }
    }

    pub fn dot(&mut self, x: i32, y: i32, c: C) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
            self.d[y as usize * self.w + x as usize] = c;
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: C) {
        for j in y..y + h {
            for i in x..x + w {
                self.dot(i, j, c);
            }
        }
    }

    pub fn disc(&mut self, cx: i32, cy: i32, r: i32, c: C) {
        for y in -r..=r {
            for x in -r..=r {
                if x * x + y * y <= r * r + r / 2 {
                    self.dot(cx + x, cy + y, c);
                }
            }
        }
    }

    pub fn line(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32), c: C) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=n {
            self.dot(x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n, c);
        }
    }

    /// Un triunghi cu vârful în sus: vârful, jumătatea bazei și înălțimea.
    fn peak(&mut self, x: i32, y: i32, half: i32, h: i32, c: C) {
        for j in 0..h {
            let w = half * j / h.max(1);
            self.rect(x - w, y + j, 2 * w + 1, 1, c);
        }
    }

    fn stars(&mut self, n: usize, below: usize, seed: u64) {
        let mut r = Rng(seed);
        for _ in 0..n {
            let (x, y, c) = (r.below(self.w), r.below(below), [WHITE, SILVER, GREY, SKY][r.below(4)]);
            if self.at(x, y) == BLACK {
                self.dot(x as i32, y as i32, c);
            }
        }
    }
}

// Litere de 5 × 7 pixeli; fiecare număr este un rând.
const FONT: [(char, [u8; 7]); 41] = [
    ('A', [14, 17, 17, 31, 17, 17, 17]), ('B', [30, 17, 17, 30, 17, 17, 30]), ('C', [14, 17, 16, 16, 16, 17, 14]), ('D', [30, 17, 17, 17, 17, 17, 30]),
    ('E', [31, 16, 16, 30, 16, 16, 31]), ('F', [31, 16, 16, 30, 16, 16, 16]), ('G', [14, 17, 16, 23, 17, 17, 15]), ('H', [17, 17, 17, 31, 17, 17, 17]),
    ('I', [14, 4, 4, 4, 4, 4, 14]), ('J', [7, 2, 2, 2, 2, 18, 12]), ('K', [17, 18, 20, 24, 20, 18, 17]), ('L', [16, 16, 16, 16, 16, 16, 31]),
    ('M', [17, 27, 21, 21, 17, 17, 17]), ('N', [17, 25, 25, 21, 19, 19, 17]), ('O', [14, 17, 17, 17, 17, 17, 14]), ('P', [30, 17, 17, 30, 16, 16, 16]),
    ('Q', [14, 17, 17, 17, 21, 18, 13]), ('R', [30, 17, 17, 30, 20, 18, 17]), ('S', [15, 16, 16, 14, 1, 1, 30]), ('T', [31, 4, 4, 4, 4, 4, 4]),
    ('U', [17, 17, 17, 17, 17, 17, 14]), ('V', [17, 17, 17, 17, 17, 10, 4]), ('W', [17, 17, 17, 21, 21, 27, 17]), ('X', [17, 17, 10, 4, 10, 17, 17]),
    ('Y', [17, 17, 10, 4, 4, 4, 4]), ('Z', [31, 1, 2, 4, 8, 16, 31]), ('0', [14, 17, 19, 21, 25, 17, 14]), ('1', [4, 12, 4, 4, 4, 4, 14]),
    ('2', [14, 17, 1, 6, 8, 16, 31]), ('3', [30, 1, 1, 14, 1, 1, 30]), ('4', [2, 6, 10, 18, 31, 2, 2]), ('5', [31, 16, 30, 1, 1, 17, 14]),
    ('6', [6, 8, 16, 30, 17, 17, 14]), ('7', [31, 1, 2, 4, 8, 8, 8]), ('8', [14, 17, 17, 14, 17, 17, 14]), ('9', [14, 17, 17, 15, 1, 2, 12]),
    ('!', [4, 4, 4, 4, 4, 0, 4]), ('?', [14, 17, 1, 6, 4, 0, 4]), ('-', [0, 0, 0, 31, 0, 0, 0]), ('.', [0, 0, 0, 0, 0, 0, 4]), (':', [0, 4, 0, 0, 0, 4, 0]),
];

pub const RAINBOW: [C; 6] = [RED, ORANGE, YELLOW, GREEN, CYAN, SKY];
/// Nuanțele titlurilor de pagină, de sus în jos.
pub const TONES: [[C; 4]; 5] = [[YELLOW, ORANGE, RED, RED], [WHITE, LIME, GREEN, GREEN], [WHITE, CYAN, SKY, BLUE], [WHITE, PINK, PURPLE, PURPLE], [WHITE, YELLOW, LIME, GREEN]];

impl Pix {
    /// Scrie cu litere mari de `h` pixeli înălțime. `fat` îngroașă literele cu un pixel.
    pub fn words(&mut self, x: i32, y: i32, s: &str, h: i32, fat: bool, color: impl Fn(i32, usize) -> C) -> i32 {
        let mut at = x;
        for (n, ch) in s.chars().map(|c| fold(c).to_ascii_uppercase()).enumerate() {
            if let Some((_, rows)) = FONT.iter().find(|f| f.0 == ch) {
                for j in 0..h {
                    let bits = rows[(j * 7 / h) as usize];
                    for i in (0..5).filter(|i| bits >> (4 - i) & 1 == 1) {
                        self.rect(at + i, y + j, 1 + i32::from(fat), 1, color(j, n));
                    }
                }
            }
            at += if fat { 8 } else { 6 };
        }
        at
    }
}

/// Cele cinci culori ale RetroLab.
pub const STRIPE: [C; 5] = [CYAN, SKY, YELLOW, ORANGE, RED];
const BRIGHT: [[u8; 3]; 5] = [[53, 214, 242], [47, 107, 255], [255, 210, 63], [255, 138, 42], [240, 64, 46]];

/// Culoarea dungii RetroLab în punctul `x` din `w`.
pub fn stripe(x: usize, w: usize, rich: bool) -> C {
    let i = (x * 5 / w.max(1)).min(4);
    if rich { blend(BRIGHT[i], BRIGHT[i], 0.0) } else { STRIPE[i] }
}

const INVADER: [u16; 8] = [0b00100000100, 0b00010001000, 0b00111111100, 0b01101110110, 0b11111111111, 0b10111111101, 0b10100000101, 0b00011011000];

impl Pix {
    /// Invadatorul din sigla RetroLab, de 11 × 8 pixeli. Mișcă din picioare.
    pub fn invader(&mut self, x: i32, y: i32, c: C, step: bool) {
        for (j, row) in INVADER.iter().enumerate() {
            let row = match (j, step) { (1, true) => 0b10010001001, (7, true) => 0b01000000010, _ => *row };
            for i in (0..11).filter(|i| row >> (10 - i) & 1 == 1) {
                self.dot(x + i, y + j as i32, c);
            }
        }
    }

    /// Un cer în degrade în spatele desenului, pentru terminalele cu multe culori.
    pub fn sky(mut self, top: [u8; 3], low: [u8; 3]) -> Pix {
        for y in 0..self.h {
            for x in 0..self.w {
                if self.at(x, y) == BLACK {
                    // Treptele se întrepătrund, ca să nu se vadă dungi.
                    let d = if (x + y) % 2 == 0 { 0.0 } else { 0.5 };
                    self.d[y * self.w + x] = blend(top, low, (y as f32 + d) / self.h as f32);
                }
            }
        }
        self
    }
}

/// Titlul unei pagini, cu litere mari în degrade și umbră.
pub fn heading(w: usize, s: &str, tone: usize, rich: bool) -> Pix {
    let mut p = Pix::new(w, 8);
    let t = TONES[tone % TONES.len()];
    if rich {
        let (a, b) = (rgb(t[0]), rgb(t[2]));
        p.words(2, 1, s, 7, false, |_, _| blend(b, [0, 0, 40], 0.66));
        p.words(1, 0, s, 7, false, |j, _| blend(a, b, j as f32 / 6.0));
    } else {
        p.words(1, 0, s, 7, false, |j, _| t[(j / 2) as usize]);
    }
    p
}

/// Numele casei, BBS RETROLAB, cu dunga în cinci culori. O rază trece din când în când peste litere.
pub fn logo(w: usize, rich: bool, t: usize) -> Pix {
    let mut p = Pix::new(w, 14);
    let (x0, ray) = ((w as i32 - 78) / 2, (t * 5 % 260) as i32);
    let mut at = x0;
    for (n, ch) in "BBS RETROLAB".chars().enumerate() {
        let Some((_, rows)) = FONT.iter().find(|f| f.0 == ch) else {
            at += 2;
            continue;
        };
        for j in 0..11 {
            let bits = rows[(j * 7 / 11) as usize];
            for i in (0..5).filter(|i| bits >> (4 - i) & 1 == 1) {
                let k = j as f32 / 10.0;
                for x in at + i..at + i + 2 {
                    let c = match (n < 3, rich) {
                        _ if rich && (x - j + 12 - ray).abs() < 3 => WHITE,
                        (true, true) => blend([255, 244, 150], [255, 106, 24], k),
                        (false, true) => blend([236, 255, 255], [34, 96, 255], k * 0.9 + 0.1),
                        (true, false) => [YELLOW, YELLOW, ORANGE, ORANGE][j as usize / 3],
                        (false, false) => [WHITE, CYAN, CYAN, SKY][j as usize / 3],
                    };
                    p.dot(x, j, c);
                    if rich && p.at((x + 1).max(0) as usize, j as usize + 1) == BLACK {
                        p.dot(x + 1, j + 1, if n < 3 { blend([96, 20, 0], [96, 20, 0], 0.0) } else { blend([6, 14, 92], [6, 14, 92], 0.0) });
                    }
                }
            }
        }
        at += 7;
    }
    for x in 0..w {
        p.rect(x as i32, 12, 1, 2, stripe(x, w, rich));
    }
    p
}

// ---------- Tablourile ----------

/// (titlu ro, titlu en, desen, culorile cerului). Toate au 78 de pixeli lățime, cât ecranul unui C64.
pub type Scene = (&'static str, &'static str, fn(usize, usize) -> Pix, [[u8; 3]; 2]);
pub const SCENES: &[Scene] = &[
    ("Apus peste valuri", "Sunset over the waves", sunset, [[24, 10, 70], [255, 110, 90]]),
    ("Planeta cu inel", "The ringed planet", planet, [[4, 2, 24], [70, 16, 96]]),
    ("Castelul de noapte", "The night castle", castle, [[6, 8, 40], [110, 50, 130]]),
    ("Masa din 1985", "The desk of 1985", desk, [[20, 16, 44], [74, 42, 60]]),
    ("Corabia", "The sailing ship", ship, [[30, 90, 180], [255, 214, 170]]),
    ("Orașul la miezul nopții", "City at midnight", city, [[6, 6, 36], [190, 50, 130]]),
];

/// Un tablou gata de arătat, cu cer în degrade unde se poate.
pub fn scene(i: usize, w: usize, h: usize, rich: bool) -> Pix {
    let s = &SCENES[i % SCENES.len()];
    let p = s.2(w, h);
    if rich { p.sky(s.3[0], s.3[1]) } else { p }
}

fn sunset(w: usize, h: usize) -> Pix {
    let mut p = Pix::new(w, h);
    let (sea, cx) = (h as i32 * 3 / 5 / 2 * 2, w as i32 / 2);
    p.stars(w / 5, sea as usize / 2, 7);
    // Soarele, tăiat în fâșii din ce în ce mai groase.
    let r = sea * 4 / 5;
    for y in -r..r {
        let (row, half) = (sea - r / 4 + y, ((r * r - y * y) as f32).sqrt() as i32);
        if row >= sea || row < 0 || (y > -r / 5 && row % 4 == 3) {
            continue;
        }
        let k = (y + r) * 5 / (r * 3 / 2).max(1);
        p.rect(cx - half, row, 2 * half + 1, 1, [WHITE, YELLOW, YELLOW, ORANGE, RED][k.clamp(0, 4) as usize]);
    }
    // Marea, cu drumul de lumină.
    let mut g = Rng(3);
    for y in sea..h as i32 {
        for x in 0..w as i32 {
            let near = (x - cx).abs() < r / 2 + (y - sea);
            let c = match (near, g.below(5)) { (true, 0..=1) => ORANGE, (true, 2) => YELLOW, (_, 3) => BLACK, (_, 4) => SKY, _ => BLUE };
            p.dot(x, y / 2 * 2 + (x + y) % 2, c);
        }
    }
    // Un palmier în dreapta.
    let (bx, top) = (w as i32 - 12, sea / 3);
    for y in top..h as i32 {
        p.rect(bx - (y - top) / 7, y, 2, 1, BROWN);
    }
    for (dx, dy) in [(-9, 1), (-8, 5), (-5, -4), (5, -4), (9, 1), (8, 5)] {
        p.line((bx, top), (bx + dx, top + dy), GREEN);
        p.line((bx, top + 1), (bx + dx, top + dy + 1), GREEN);
    }
    p
}

fn planet(w: usize, h: usize) -> Pix {
    let mut p = Pix::new(w, h);
    let (cx, cy, r) = (w as i32 * 3 / 5, h as i32 / 2, h as i32 * 3 / 10);
    p.stars(w, h, 11);
    for y in -r..=r {
        for x in -r..=r {
            if x * x + y * y <= r * r {
                let c = if x + y > r { DARK } else { [ORANGE, YELLOW, BROWN, ORANGE, PINK, YELLOW, BROWN][((y + r) / 2 % 7) as usize] };
                p.dot(cx + x, cy + y, c);
            }
        }
    }
    // Inelul trece prin față jos și prin spate sus.
    for a in 0..720 {
        let t = a as f32 * std::f32::consts::PI / 360.0;
        for (k, c) in [(1.55f32, SILVER), (1.75, SKY), (1.95, GREY)] {
            let (x, y) = (t.cos() * r as f32 * k, t.sin() * r as f32 * k * 0.28);
            let inside = (x * x + y * y) < (r * r) as f32;
            if y > 0.0 || !inside {
                p.dot(cx + x as i32, cy + y as i32 - (x / 7.0) as i32, c);
            }
        }
    }
    p.disc(9, 8, 4, SILVER);
    p.disc(11, 7, 3, BLACK);
    // O navă mică, cu motorul aprins.
    let (x, y) = (14, h as i32 * 3 / 4);
    p.rect(x, y, 9, 2, WHITE);
    p.rect(x + 9, y, 3, 1, CYAN);
    p.rect(x + 1, y - 2, 4, 2, GREY);
    p.rect(x - 4, y, 4, 2, ORANGE);
    p.rect(x - 7, y, 3, 1, RED);
    p
}

fn castle(w: usize, h: usize) -> Pix {
    let mut p = Pix::new(w, h);
    let (w, h) = (w as i32, h as i32);
    p.stars(w as usize, h as usize / 2, 5);
    p.disc(w - 14, 9, 7, YELLOW);
    p.disc(w - 11, 7, 2, ORANGE);
    p.peak(w / 2, h - 16, w / 2 + 6, 16, GREEN);
    p.peak(8, h - 9, 22, 9, GREEN);
    let (x, y) = (w / 2 - 16, h - 24);
    p.rect(x, y + 4, 32, 12, GREY);
    for (i, top) in [(0, -4), (12, -10), (26, -2)] {
        p.rect(x + i, y + top, 8, 18, SILVER);
        p.peak(x + i + 4, y + top - 6, 6, 6, RED);
        p.rect(x + i + 3, y + top + 4, 2, 4, YELLOW);
    }
    for i in (1..32).step_by(4) {
        p.rect(x + i, y + 2, 2, 2, GREY);
    }
    p.rect(x + 14, y + 10, 4, 6, BROWN);
    p.line((x + 16, y - 20), (x + 16, y - 16), SILVER);
    p.rect(x + 17, y - 20, 5, 2, ORANGE);
    // Drumul spre poartă.
    for j in 0..h - (y + 16) {
        p.rect(x + 14 - j / 2, y + 16 + j, 4 + j, 1, BROWN);
    }
    p
}

fn desk(w: usize, h: usize) -> Pix {
    let mut p = Pix::new(w, h);
    let (w, h) = (w as i32, h as i32);
    let floor = h - 8;
    p.rect(0, floor, w, 2, ORANGE);
    p.rect(0, floor + 2, w, 6, BROWN);
    // Monitorul, cu câteva rânduri pe ecran.
    let (x, y) = (w / 2 - 20, floor - 32);
    p.rect(x, y, 34, 24, SILVER);
    p.rect(x + 3, y + 2, 26, 18, BLUE);
    for (j, n, c) in [(4, 16, WHITE), (6, 20, SKY), (8, 9, SKY), (10, 14, YELLOW), (12, 6, WHITE)] {
        for i in 0..n {
            if (i * 7 + j) % 5 != 0 {
                p.dot(x + 5 + i, y + j, c);
            }
        }
    }
    p.rect(x + 5, y + 16, 2, 2, WHITE);
    p.rect(x + 30, y + 4, 2, 2, LIME);
    p.rect(x + 30, y + 8, 2, 8, DARK);
    p.rect(x + 11, y + 24, 12, 2, GREY);
    // Calculatorul cu tastatura lui.
    p.rect(x - 3, floor - 6, 40, 6, GREY);
    for j in 0..2 {
        for i in 0..17 {
            p.rect(x - 1 + i * 2 + j % 2, floor - 6 + j * 2, 1, 2, if i == 16 { ORANGE } else { WHITE });
        }
    }
    p.rect(x + 8, floor - 2, 16, 2, WHITE);
    // Casetofonul.
    let c = x + 42;
    p.rect(c, floor - 10, 17, 10, DARK);
    p.rect(c + 2, floor - 8, 13, 4, SILVER);
    p.disc(c + 5, floor - 6, 1, BLACK);
    p.disc(c + 11, floor - 6, 1, BLACK);
    for i in 0..5 {
        p.rect(c + 2 + i * 3, floor - 2, 2, 2, if i == 0 { RED } else { GREY });
    }
    // Lampa și lumina ei.
    p.rect(6, floor - 2, 9, 2, RED);
    p.line((10, floor - 3), (5, floor - 16), RED);
    p.line((5, floor - 16), (12, floor - 24), RED);
    p.peak(14, floor - 26, 5, 6, RED);
    for j in 0..8 {
        for i in -(5 + j)..(5 + j) {
            if (i + j) % 2 == 0 {
                p.dot(14 + i, floor - 20 + j, YELLOW);
            }
        }
    }
    p
}

fn ship(w: usize, h: usize) -> Pix {
    let mut p = Pix::new(w, h);
    let (w, h) = (w as i32, h as i32);
    let sea = h - 12;
    for (x, y, r) in [(12, 8, 4), (18, 6, 5), (24, 8, 4), (w - 20, 12, 3), (w - 15, 11, 4)] {
        p.disc(x, y, r, SILVER);
    }
    let cx = w / 2;
    for m in [-13, 2, 15] {
        let top = if m == 2 { 2 } else { 7 };
        p.rect(cx + m, top, 1, sea - top - 4, BROWN);
        for (k, half) in [(0, 4), (1, 6), (2, 7)] {
            let y = top + 2 + k * 8;
            if y + 6 < sea - 4 {
                for j in 0..6 {
                    // Pânzele se umflă la mijloc.
                    let b = if (1..5).contains(&j) { 2 } else { 0 };
                    p.rect(cx + m - half + b, y + j, half * 2, 1, if k == 1 && m == 2 { RED } else { WHITE });
                }
            }
        }
        p.rect(cx + m + 1, top - 2, 4, 2, YELLOW);
    }
    for j in 0..8 {
        p.rect(cx - 24 + j * 3 / 2, sea - 5 + j, 48 - j * 2, 1, if j < 2 { ORANGE } else { BROWN });
    }
    p.line((cx + 23, sea - 5), (cx + 33, sea - 11), BROWN);
    for i in 0..7 {
        p.dot(cx - 15 + i * 5, sea - 2, YELLOW);
    }
    let mut g = Rng(9);
    for y in sea + 2..h {
        for x in 0..w {
            let crest = (x + y * 3) % 9 < 3 && g.below(3) > 0;
            p.dot(x, y, if crest && y % 2 == 0 { CYAN } else { BLUE });
        }
    }
    p
}

fn city(w: usize, h: usize) -> Pix {
    let mut p = Pix::new(w, h);
    let (wi, hi) = (w as i32, h as i32);
    p.stars(w, h / 2, 21);
    p.disc(13, 9, 6, WHITE);
    p.disc(16, 7, 5, BLACK);
    let mut g = Rng(77);
    let street = hi - 6;
    for (far, c) in [(true, DARK), (false, BLUE)] {
        let mut x = if far { -3 } else { 2 };
        while x < wi {
            let (bw, bh) = (6 + g.below(5) as i32, if far { 16 + g.below(12) } else { 8 + g.below(14) } as i32 / 2 * 2);
            p.rect(x, street - bh, bw, bh, c);
            if !far {
                for y in (street - bh + 2..street - 1).step_by(4) {
                    for i in (x + 1..x + bw - 1).step_by(2) {
                        if g.below(5) > 1 {
                            p.rect(i, y, 1, 2, [YELLOW, YELLOW, ORANGE, CYAN][g.below(4)]);
                        }
                    }
                }
            }
            x += bw + if far { 0 } else { 3 };
        }
    }
    p.rect(0, street, wi, 6, DARK);
    for x in (2..wi).step_by(8) {
        p.rect(x, street + 2, 4, 1, YELLOW);
    }
    p.rect(wi / 3, street, 8, 2, RED);
    p.rect(wi / 3 + 8, street, 1, 1, WHITE);
    p
}

// ---------- Animațiile ----------

pub struct Stars(Vec<(f32, f32, f32)>, Rng);

impl Stars {
    pub fn new() -> Stars {
        let mut r = Rng(42);
        Stars((0..60).map(|_| Self::star(&mut r, None)).collect(), r)
    }

    fn star(r: &mut Rng, z: Option<f32>) -> (f32, f32, f32) {
        (r.below(200) as f32 - 100.0, r.below(120) as f32 - 60.0, z.unwrap_or(1.0 + r.below(90) as f32 / 10.0))
    }

    pub fn frame(&mut self, w: usize, h: usize) -> Pix {
        let mut p = Pix::new(w, h);
        for s in &mut self.0 {
            s.2 -= 0.35;
            let (x, y) = (w as f32 / 2.0 + s.0 / s.2, h as f32 / 2.0 + s.1 / s.2);
            if s.2 < 0.6 || x < 0.0 || y < 0.0 || x >= w as f32 || y >= h as f32 {
                *s = Self::star(&mut self.1, Some(10.0));
                continue;
            }
            p.dot(x as i32, y as i32, if s.2 < 3.0 { WHITE } else if s.2 < 6.0 { SILVER } else { GREY });
            if s.2 < 1.6 {
                p.dot(x as i32 + 1, y as i32, SKY);
            }
        }
        p
    }
}

/// Flăcări: fiecare pixel ia căldura celui de sub el, puțin mai slabă și puțin mai în lături.
pub struct Fire(Vec<u8>, Rng, usize);

impl Fire {
    pub fn new(w: usize, h: usize) -> Fire {
        let mut f = Fire(vec![0; w * (h + 1)], Rng(8), w);
        for _ in 0..h {
            f.frame(h);
        }
        f
    }

    pub fn frame(&mut self, h: usize) -> Pix {
        let w = self.2;
        for x in 0..w {
            // Vatra arde mai tare la mijloc.
            let edge = (x.min(w - 1 - x) * 60 / w) as u8;
            self.0[h * w + x] = (16 + edge).min(40).saturating_sub(self.1.below(10) as u8);
        }
        for y in 0..h {
            for x in 0..w {
                let r = self.1.below(6);
                let from = self.0[(y + 1) * w + (x + w + r % 3 - 1) % w];
                self.0[y * w + x] = from.saturating_sub(if r < 4 { 1 } else { 0 });
            }
        }
        let mut p = Pix::new(w, h);
        for y in 0..h {
            for x in 0..w {
                p.dot(x as i32, y as i32, match self.0[y * w + x] { 0..=3 => BLACK, 4..=12 => RED, 13..=21 => ORANGE, 22..=31 => YELLOW, _ => WHITE });
            }
        }
        p
    }
}
