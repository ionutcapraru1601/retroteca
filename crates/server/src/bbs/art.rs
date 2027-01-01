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

/// Cele șapte rânduri ale unei litere.
pub fn glyph(c: char) -> Option<&'static [u8; 7]> {
    FONT.iter().find(|f| f.0 == c).map(|f| &f.1)
}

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

pub const INVADER: [u16; 8] = [0b00100000100, 0b00010001000, 0b00111111100, 0b01101110110, 0b11111111111, 0b10111111101, 0b10100000101, 0b00011011000];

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
