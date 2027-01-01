//! Tablourile galeriei, pictate din cod la mărimea unui ecran VGA. Browserul le arată așa cum sunt,
//! iar celelalte terminale le primesc ca pe orice poză, cu caracterele și culorile lor.

use super::art::{glyph, Rng};
use crate::photo::Photo;
use std::sync::{Arc, Mutex};

type V = [f32; 3];
type P = (f32, f32);

/// (titlu ro, titlu en, pictura). Lățimea și înălțimea se aleg la pictare.
pub type Scene = (&'static str, &'static str, fn(&mut Art));
pub const SCENES: &[Scene] = &[
    ("Apus peste valuri", "Sunset over the waves", sunset),
    ("Planeta cu inel", "The ringed planet", planet),
    ("Castelul de noapte", "The night castle", castle),
    ("Masa din 1985", "The desk of 1985", desk),
    ("Corabia", "The sailing ship", ship),
    ("Orașul la miezul nopții", "City at midnight", city),
];

/// Tabloul `i`, lat de 640 de pixeli și înalt de `h`. Se pictează o singură dată.
pub fn scene(i: usize, h: usize) -> Arc<Photo> {
    static DONE: Mutex<Vec<(usize, usize, Arc<Photo>)>> = Mutex::new(vec![]);
    let i = i % SCENES.len();
    let mut all = DONE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = all.iter().find(|s| (s.0, s.1) == (i, h)) {
        return s.2.clone();
    }
    let mut a = Art::new(640, h);
    SCENES[i].2(&mut a);
    let p = Arc::new(a.done());
    all.push((i, h, p.clone()));
    p
}

/// O pânză de două ori mai fină decât tabloul, ca marginile să iasă netede.
pub struct Art {
    w: f32,
    h: f32,
    nx: usize,
    ny: usize,
    d: Vec<V>,
}

fn hex(c: u32) -> V {
    [(c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32]
}

fn mix(a: V, b: V, t: f32) -> V {
    let t = t.clamp(0.0, 1.0);
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// Culoarea de la înălțimea `t` dintr-un șir de trepte.
fn ramp(s: &[(f32, u32)], t: f32) -> V {
    let i = s.iter().rposition(|k| k.0 <= t).unwrap_or(0);
    match s.get(i + 1) {
        Some(n) => mix(hex(s[i].1), hex(n.1), (t - s[i].0) / (n.0 - s[i].0)),
        None => hex(s[i].1),
    }
}

impl Art {
    fn new(w: usize, h: usize) -> Art {
        Art { w: w as f32, h: h as f32, nx: w * 2, ny: h * 2, d: vec![[0.0; 3]; w * h * 4] }
    }

    fn done(self) -> Photo {
        let (w, h) = (self.nx / 2, self.ny / 2);
        let d = (0..w * h).map(|i| {
            let (x, y) = (i % w * 2, i / w * 2);
            [0, 1, 2].map(|k| {
                let s: f32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(a, b)| self.d[(y + b) * self.nx + x + a][k].clamp(0.0, 255.0)).sum();
                (s / 4.0) as u8
            })
        });
        Photo::new(w, h, d.collect())
    }

    /// Trece prin punctele unui dreptunghi; `f` întoarce culoarea și cât acoperă.
    fn each(&mut self, [x0, y0, x1, y1]: [f32; 4], f: impl Fn(f32, f32) -> Option<(V, f32)>) {
        let c = |v: f32, n: usize| (v * 2.0).clamp(0.0, n as f32) as usize;
        for j in c(y0, self.ny)..c(y1 + 1.0, self.ny) {
            for i in c(x0, self.nx)..c(x1 + 1.0, self.nx) {
                if let Some((v, a)) = f(i as f32 / 2.0 + 0.25, j as f32 / 2.0 + 0.25) {
                    let d = &mut self.d[j * self.nx + i];
                    *d = mix(*d, v, a);
                }
            }
        }
    }

    fn sky(&mut self, to: f32, s: &[(f32, u32)]) {
        self.each([0.0, 0.0, self.w, to], |_, y| Some((ramp(s, y / to), 1.0)));
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: u32) {
        self.each([x, y, x + w, y + h], |a, b| (a >= x && a < x + w && b >= y && b < y + h).then_some((hex(c), 1.0)));
    }

    /// Un dreptunghi cu lumina venind de sus sau dintr-o parte.
    fn slab(&mut self, [x, y, w, h]: [f32; 4], a: u32, b: u32, side: bool) {
        self.each([x, y, x + w, y + h], |i, j| (i >= x && i < x + w && j >= y && j < y + h).then(|| (mix(hex(a), hex(b), if side { (i - x) / w } else { (j - y) / h }), 1.0)));
    }

    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: impl Fn(f32, f32) -> V) {
        self.each([x - rx, y - ry, x + rx, y + ry], |i, j| {
            let (u, v) = ((i - x) / rx, (j - y) / ry);
            (u * u + v * v <= 1.0).then(|| (c(u, v), 1.0))
        });
    }

    /// Lumină care se stinge spre margine.
    fn glow(&mut self, x: f32, y: f32, r: f32, c: u32, k: f32) {
        self.each([x - r, y - r, x + r, y + r], |i, j| {
            let t = 1.0 - ((i - x).powi(2) + (j - y).powi(2)).sqrt() / r;
            (t > 0.0).then(|| (hex(c), t * t * k))
        });
    }

    fn poly(&mut self, p: &[P], c: impl Fn(f32, f32) -> V) {
        let lim = |f: fn(f32, f32) -> f32, k: fn(&P) -> f32| p.iter().map(k).reduce(f).unwrap_or(0.0);
        let b = [lim(f32::min, |p| p.0), lim(f32::min, |p| p.1), lim(f32::max, |p| p.0), lim(f32::max, |p| p.1)];
        self.each(b, |x, y| {
            let mut inside = false;
            for (i, a) in p.iter().enumerate() {
                let b = p[(i + 1) % p.len()];
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    inside = !inside;
                }
            }
            inside.then(|| (c(x, y), 1.0))
        });
    }

    fn shape(&mut self, p: &[P], c: u32) {
        self.poly(p, |_, _| hex(c));
    }

    /// O linie groasă, care se poate subția spre capăt.
    fn line(&mut self, a: P, b: P, (from, to): (f32, f32), c: u32) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let (n, r) = ((dx * dx + dy * dy).max(0.001), from.max(to) / 2.0);
        self.each([a.0.min(b.0) - r, a.1.min(b.1) - r, a.0.max(b.0) + r, a.1.max(b.1) + r], |x, y| {
            let t = (((x - a.0) * dx + (y - a.1) * dy) / n).clamp(0.0, 1.0);
            let d = ((x - a.0 - dx * t).powi(2) + (y - a.1 - dy * t).powi(2)).sqrt();
            (d <= (from + (to - from) * t) / 2.0).then_some((hex(c), 1.0))
        });
    }

    fn stars(&mut self, n: usize, to: f32, seed: u64) {
        let mut g = Rng(seed);
        for _ in 0..n {
            let (x, y, k) = (g.below(self.w as usize) as f32, g.below(to.max(1.0) as usize) as f32, g.below(10));
            let (r, a) = if k == 0 { (1.3, 1.0) } else if k < 4 { (0.9, 0.9) } else { (0.5, 0.7) };
            self.each([x - r, y - r, x + r, y + r], |i, j| ((i - x).abs() + (j - y).abs() <= r).then(|| (hex(if k % 3 == 0 { 0xBFD4FF } else { 0xFFFFFF }), a)));
        }
    }

    /// Un text cu literele BBS-ului; `k` este mărimea unui pixel de literă.
    fn words(&mut self, x: f32, y: f32, k: f32, c: u32, s: &str) {
        for (n, ch) in s.chars().enumerate() {
            let Some(rows) = glyph(ch) else { continue };
            for (j, row) in rows.iter().enumerate() {
                for i in (0..5).filter(|i| row >> (4 - i) & 1 == 1) {
                    self.rect(x + (n * 6 + i) as f32 * k, y + j as f32 * k, k, k, c);
                }
            }
        }
    }

    fn moon(&mut self, x: f32, y: f32, r: f32) {
        self.glow(x, y, r * 3.2, 0xC9D6FF, 0.5);
        self.oval(x, y, r, r, |u, v| mix(hex(0xFFFDF0), hex(0xC9C6B8), (u * 0.6 + v * 0.6 + 0.3).clamp(0.0, 1.0)));
        for (u, v, k) in [(-0.35, -0.3, 0.2), (0.3, -0.05, 0.27), (-0.15, 0.42, 0.17), (0.42, 0.5, 0.12), (-0.62, 0.15, 0.11), (0.1, -0.62, 0.1)] {
            self.oval(x + u * r, y + v * r, k * r, k * r, |_, b| mix(hex(0xB3AF9F), hex(0xD2CEBF), b * 0.5 + 0.5));
        }
    }

    fn cloud(&mut self, x: f32, y: f32, k: f32, top: u32, low: u32) {
        let bits = [(-2.3, 0.15, 0.8), (-1.3, -0.25, 1.1), (0.0, -0.6, 1.4), (1.3, -0.2, 1.1), (2.3, 0.15, 0.75)];
        let under = y + 0.55 * k;
        self.each([x - 3.3 * k, y - 2.1 * k, x + 3.3 * k, under], |i, j| {
            bits.iter().any(|b| ((i - x - b.0 * k).powi(2) + (j - y - b.1 * k).powi(2)).sqrt() < b.2 * k).then(|| (mix(hex(top), hex(low), (j - y + 1.6 * k) / (2.2 * k)), 1.0))
        });
    }
}

fn sunset(a: &mut Art) {
    let (w, h) = (a.w, a.h);
    let sea = h * 0.64;
    a.sky(sea, &[(0.0, 0x1B0F4A), (0.35, 0x6A1F7C), (0.65, 0xD8456C), (0.88, 0xFF9A4D), (1.0, 0xFFD27A)]);
    a.stars(70, sea * 0.45, 7);
    // Soarele, tăiat în fâșii din ce în ce mai groase.
    let (cx, r) = (w * 0.47, h * 0.33);
    let cy = sea - r * 0.45;
    a.glow(cx, cy, r * 2.2, 0xFFC766, 0.55);
    a.each([cx - r, cy - r, cx + r, sea - 1.0], |x, y| {
        let (u, v) = ((x - cx) / r, (y - cy) / r);
        let cut = v > -0.15 && ((v + 0.15) * 6.5).fract() < 0.12 + (v + 0.15) * 0.45;
        (u * u + v * v <= 1.0 && !cut).then(|| (ramp(&[(0.0, 0xFFF7A8), (0.45, 0xFFC93C), (0.75, 0xFF6F3C), (1.0, 0xF0356B)], (v + 1.0) / 1.5), 1.0))
    });
    // Munții din zare.
    for (side, c) in [(0.0, 0x4A1B63), (1.0, 0x3B1656)] {
        let x = |t: f32| if side == 0.0 { t * w } else { w - t * w };
        a.shape(&[(x(-0.02), sea), (x(-0.02), sea - h * 0.13), (x(0.05), sea - h * 0.2), (x(0.1), sea - h * 0.12), (x(0.16), sea - h * 0.16), (x(0.27), sea)], c);
    }
    // Marea și drumul de lumină.
    a.each([0.0, sea, w, h], |_, y| Some((ramp(&[(0.0, 0x7A2C77), (0.25, 0x3A2377), (1.0, 0x0C1440)], (y - sea) / (h - sea)), 1.0)));
    let mut g = Rng(3);
    let mut y = sea + 1.0;
    while y < h {
        let t = (y - sea) / (h - sea);
        let (tall, half) = (1.2 + t * 3.2, r * (0.55 + 0.6 * t));
        for _ in 0..3 {
            let (x, l) = (cx + (g.below(200) as f32 / 100.0 - 1.0) * half * 0.55, half * (0.25 + g.below(50) as f32 / 100.0));
            a.oval(x, y + tall / 2.0, l, tall / 2.0, |_, _| mix(hex(0xFFE08A), hex(0xFF7A4A), t));
        }
        for _ in 0..5 {
            let (x, l) = (g.below(w as usize) as f32, 8.0 + t * 34.0);
            a.oval(x, y + tall, l, tall * 0.28, |_, _| mix(hex(0xB95A9A), hex(0x3E62B8), t));
        }
        y += tall * 2.1;
    }
    // O barcă cu pânze.
    let (x, y, k) = (w * 0.2, sea + h * 0.07, h * 0.0042);
    a.shape(&[(x - 30.0 * k, y), (x + 32.0 * k, y), (x + 22.0 * k, y + 11.0 * k), (x - 22.0 * k, y + 11.0 * k)], 0x1A0B2E);
    a.line((x, y), (x, y - 62.0 * k), (2.4 * k, 1.6 * k), 0x1A0B2E);
    a.shape(&[(x + 3.0 * k, y - 60.0 * k), (x + 30.0 * k, y - 5.0 * k), (x + 3.0 * k, y - 5.0 * k)], 0xFFF1D6);
    a.shape(&[(x - 3.0 * k, y - 50.0 * k), (x - 24.0 * k, y - 5.0 * k), (x - 3.0 * k, y - 5.0 * k)], 0xFF8C5A);
    // Malul și palmierul din dreapta.
    a.poly(&[(w * 0.68, h), (w * 0.78, h * 0.93), (w * 0.9, h * 0.89), (w, h * 0.9), (w, h)], |_, _| hex(0x12081F));
    let base = (w * 0.87, h * 0.93);
    let trunk = |t: f32| (base.0 - h * 0.13 * t * t + h * 0.02 * t, base.1 - h * 0.68 * t);
    for i in 0..24 {
        let t = i as f32 / 24.0;
        a.line(trunk(t), trunk(t + 1.0 / 24.0), (h * (0.045 - 0.02 * t), h * (0.044 - 0.02 * t)), 0x12081F);
    }
    let top = trunk(1.0);
    for (dx, dy, sag) in [(-0.42, 0.06, 0.16), (-0.36, -0.1, 0.1), (-0.2, -0.2, 0.06), (0.05, -0.22, 0.05), (0.24, -0.16, 0.08), (0.38, -0.04, 0.12), (0.34, 0.14, 0.16), (-0.28, 0.22, 0.12)] {
        // Frunza este arcuită, cu franjuri în jos.
        let at = |t: f32| (top.0 + dx * h * t, top.1 + dy * h * t + sag * h * (t * t - 0.35 * t));
        for i in 0..18 {
            let t = i as f32 / 18.0;
            let (p, q) = (at(t), at(t + 1.0 / 18.0));
            a.line(p, q, (h * 0.014 * (1.15 - t), h * 0.014 * (1.1 - t)), 0x12081F);
            let l = h * 0.085 * (1.0 - (2.0 * t - 0.9).powi(2)).max(0.1);
            a.line(p, (p.0 + dx.signum() * l * 0.35, p.1 + l), (h * 0.011, 0.5), 0x12081F);
        }
    }
    for (x, y) in [(-0.02, 0.025), (0.025, 0.02), (0.0, 0.045)] {
        a.oval(top.0 + x * h, top.1 + y * h, h * 0.02, h * 0.022, |_, _| hex(0x2B1233));
    }
}

fn planet(a: &mut Art) {
    let (w, h) = (a.w, a.h);
    a.sky(h, &[(0.0, 0x05030F), (0.6, 0x0B0726), (1.0, 0x1C0B38)]);
    a.glow(w * 0.22, h * 0.3, h * 0.75, 0x5B1E8C, 0.5);
    a.glow(w * 0.85, h * 0.9, h * 0.6, 0x0E5C8A, 0.45);
    a.stars(260, h, 11);
    let (cx, cy, r) = (w * 0.6, h * 0.48, h * 0.3);
    let (sin, cos) = (-0.34f32).sin_cos();
    let ring = move |x: f32, y: f32| {
        let (dx, dy) = ((x - cx) / r, (y - cy) / r);
        let (u, v) = (dx * cos + dy * sin, -dx * sin + dy * cos);
        let d = (u * u + (v / 0.25) * (v / 0.25)).sqrt();
        let gap = (1.72..1.78).contains(&d) || (2.06..2.09).contains(&d);
        ((1.3..2.2).contains(&d) && !gap).then(|| {
            let band = 0.5 + 0.5 * (d * 37.0).sin();
            (mix(mix(hex(0xE8D2A0), hex(0xB98E5C), band), hex(0xFFF3D0), (1.9 - d).clamp(0.0, 0.5)), v)
        })
    };
    let all = [cx - r * 2.3, cy - r * 1.4, cx + r * 2.3, cy + r * 1.4];
    a.each(all, |x, y| ring(x, y).filter(|k| k.1 <= 0.0).map(|k| (k.0, 0.95)));
    a.glow(cx, cy, r * 1.35, 0xFFB066, 0.5);
    a.oval(cx, cy, r, r, |u, v| {
        let (p, q) = (u * cos + v * sin, -u * sin + v * cos);
        let c = ramp(&[(0.0, 0xC9744A), (0.16, 0xF2C083), (0.3, 0xD98A4E), (0.42, 0xFFE2AE), (0.5, 0xE59A58), (0.6, 0xFBD095), (0.74, 0xBD6A42), (0.86, 0xE9AC6C), (1.0, 0x9C5138)], (q + 0.03 * (p * 9.0).sin() + 1.0) / 2.0);
        let light = (-(u * 0.62 + v * 0.45) + 0.6 * (1.0 - u * u - v * v).max(0.0).sqrt() + 0.28).clamp(0.05, 1.12);
        let spot = ((p - 0.25) / 0.2).powi(2) + ((q - 0.3) / 0.1).powi(2) < 1.0;
        (if spot { hex(0xB8432E) } else { c }).map(|k| k * light)
    });
    a.each(all, |x, y| ring(x, y).filter(|k| k.1 > 0.0).map(|k| (k.0, 1.0)));
    // O lună mică.
    a.oval(w * 0.33, h * 0.16, h * 0.06, h * 0.06, |u, v| hex(0xD8DCE8).map(|k| k * (0.75 - u * 0.4 - v * 0.35).clamp(0.12, 1.0)));
    // Racheta, în drum spre planetă: desenată cu vârful în sus, apoi rotită.
    let (ox, oy, k, t) = (w * 0.195, h * 0.64, h / 352.0 * 1.18, 0.75f32);
    let at = |x: f32, y: f32| (ox + (x * t.cos() - y * t.sin()) * k, oy + (x * t.sin() + y * t.cos()) * k);
    let turn = |p: &[P]| p.iter().map(|p| at(p.0, p.1)).collect::<Vec<P>>();
    let flame = at(0.0, 66.0);
    a.glow(flame.0, flame.1, 62.0 * k, 0xFF8A2A, 0.8);
    a.shape(&turn(&[(-11.0, 46.0), (11.0, 46.0), (15.0, 62.0), (6.0, 78.0), (0.0, 104.0), (-6.0, 78.0), (-15.0, 62.0)]), 0xFF7A1F);
    a.shape(&turn(&[(-6.0, 46.0), (6.0, 46.0), (7.0, 60.0), (0.0, 82.0), (-7.0, 60.0)]), 0xFFF0A0);
    for s in [-1.0, 1.0] {
        a.shape(&turn(&[(s * 15.0, 10.0), (s * 36.0, 42.0), (s * 36.0, 58.0), (s * 13.0, 42.0)]), if s < 0.0 { 0xE53A3A } else { 0xA81F2C });
    }
    let hull: Vec<P> = (0..=40).map(|i| { let v = i as f32 / 20.0; let (y, s) = if v <= 1.0 { (v, 1.0) } else { (2.0 - v, -1.0) }; (s * 21.0 * (1.0 - (1.0 - y * 1.25).clamp(0.0, 1.0).powf(2.2)).max(0.0) * (1.0 - (y - 0.75).max(0.0) * 1.1), -62.0 + y * 108.0) }).collect();
    a.poly(&turn(&hull), |x, y| { let s = ((x - ox) * t.cos() + (y - oy) * t.sin()) / k / 21.0; mix(hex(0xFFFFFF), hex(0x8C95AE), s * 0.5 + 0.45) });
    a.poly(&turn(&hull.iter().copied().filter(|p| p.1 < -30.0).collect::<Vec<P>>()), |_, _| hex(0xE53A3A));
    let eye = at(0.0, -8.0);
    a.oval(eye.0, eye.1, 11.0 * k, 11.0 * k, |_, _| hex(0x5A6480));
    a.oval(eye.0, eye.1, 8.0 * k, 8.0 * k, |u, v| mix(hex(0xB8F2FF), hex(0x1F78C8), (u + v + 1.0) / 2.0));
    a.shape(&turn(&[(-4.0, 20.0), (4.0, 20.0), (4.0, 56.0), (-4.0, 56.0)]), 0xC92A35);
}

fn castle(a: &mut Art) {
    let (w, h) = (a.w, a.h);
    a.sky(h, &[(0.0, 0x070B2E), (0.45, 0x24205E), (0.75, 0x6C3A86), (1.0, 0xB05A8C)]);
    a.stars(150, h * 0.55, 5);
    a.moon(w * 0.79, h * 0.24, h * 0.14);
    a.cloud(w * 0.69, h * 0.33, h * 0.035, 0x5B4E93, 0x3B3474);
    a.cloud(w * 0.14, h * 0.2, h * 0.04, 0x4A4286, 0x2C2A66);
    let hill = |x0: f32, x1: f32, y: f32, top: f32| (0..=30).map(move |i| { let t = i as f32 / 30.0; (x0 + (x1 - x0) * t, y - (y - top) * (t * std::f32::consts::PI).sin()) }).collect::<Vec<P>>();
    a.shape(&hill(-w * 0.2, w * 0.55, h, h * 0.62), 0x3A2A66);
    a.shape(&hill(w * 0.45, w * 1.25, h, h * 0.66), 0x33265E);
    a.poly(&hill(-w * 0.05, w * 1.05, h * 1.12, h * 0.69), |_, y| mix(hex(0x2C6B45), hex(0x0D2A26), (y - h * 0.68) / (h * 0.3)));
    let (cx, base, k) = (w * 0.46, h * 0.78, h / 352.0);
    // Turnul: trunchi luminat dinspre lună, creneluri sau acoperiș, steag.
    let tower = |a: &mut Art, x: f32, wide: f32, top: f32, roof: f32, flag: u32| {
        let (x, wide, top) = (cx + x * k, wide * k, base - top * k);
        a.slab([x - wide / 2.0, top, wide, base - top + 6.0 * k], 0x5E6488, 0xB9BDD6, true);
        for j in 0..((base - top) / (13.0 * k)) as usize {
            let y = top + (j as f32 + 0.8) * 13.0 * k;
            for i in 0..3 {
                a.rect(x - wide / 2.0 + (i as f32 * 0.34 + if j % 2 == 0 { 0.06 } else { 0.2 }) * wide, y, wide * 0.15, 1.5 * k, 0x7A80A4);
            }
        }
        a.slab([x - wide * 0.6, top - 5.0 * k, wide * 1.2, 9.0 * k], 0x4B5175, 0xA5AAC8, true);
        a.poly(&[(x - wide * 0.68, top - 4.0 * k), (x, top - roof * k), (x + wide * 0.68, top - 4.0 * k)], |i, _| mix(hex(0x8E1F35), hex(0xF0555A), (i - x) / wide + 0.5));
        let tip = top - roof * k;
        a.line((x, tip + 2.0), (x, tip - 20.0 * k), (1.6 * k, 1.6 * k), 0xD8DAE8);
        a.shape(&[(x, tip - 20.0 * k), (x + 20.0 * k, tip - 14.0 * k), (x, tip - 8.0 * k)], flag);
    };
    let window = |a: &mut Art, x: f32, y: f32, s: f32| {
        let (x, y, s) = (cx + x * k, base - y * k, s * k);
        a.glow(x, y, s * 4.0, 0xFFB13B, 0.5);
        a.oval(x, y - s * 0.9, s * 0.62, s * 0.8, |_, _| hex(0xFFE27A));
        a.rect(x - s * 0.62, y - s * 0.9, s * 1.24, s * 1.9, 0xFFD24A);
        a.rect(x - s * 0.08, y - s * 1.5, s * 0.16, s * 2.5, 0x6B3A1E);
    };
    tower(a, -42.0, 40.0, 150.0, 58.0, 0xFFC53D);
    tower(a, 44.0, 34.0, 122.0, 50.0, 0x53D6F2);
    // Zidul cu creneluri și poarta.
    a.slab([cx - 104.0 * k, base - 66.0 * k, 208.0 * k, 72.0 * k], 0x565C80, 0x9EA3C2, true);
    for i in 0..11 {
        a.slab([cx + (-104.0 + i as f32 * 19.4) * k, base - 78.0 * k, 12.0 * k, 13.0 * k], 0x666C90, 0xA8ADCB, true);
    }
    for j in 0..5 {
        for i in 0..11 {
            a.rect(cx + (-98.0 + i as f32 * 19.0 + (j % 2) as f32 * 8.0) * k, base - (56.0 - j as f32 * 12.0) * k, 9.0 * k, 1.6 * k, 0x6E7499);
        }
    }
    tower(a, -106.0, 38.0, 104.0, 46.0, 0xFF6B6B);
    tower(a, 108.0, 38.0, 96.0, 46.0, 0x8CF06A);
    a.glow(cx, base - 18.0 * k, 52.0 * k, 0xFFA53B, 0.45);
    a.oval(cx, base - 32.0 * k, 23.0 * k, 23.0 * k, |_, _| hex(0x3E4262));
    a.rect(cx - 23.0 * k, base - 32.0 * k, 46.0 * k, 38.0 * k, 0x3E4262);
    a.oval(cx, base - 31.0 * k, 18.0 * k, 18.0 * k, |_, _| hex(0x7A4520));
    a.rect(cx - 18.0 * k, base - 31.0 * k, 36.0 * k, 37.0 * k, 0x7A4520);
    for i in -2..=2 {
        a.rect(cx + (i as f32 * 7.4 - 0.7) * k, base - 46.0 * k, 1.4 * k, 52.0 * k, 0x4A2810);
    }
    for (x, y, s) in [(-42.0, 118.0, 7.0), (-42.0, 90.0, 7.0), (44.0, 96.0, 6.5), (-106.0, 74.0, 6.5), (-106.0, 40.0, 6.5), (108.0, 68.0, 6.5), (108.0, 36.0, 6.5), (-62.0, 34.0, 6.0), (62.0, 34.0, 6.0)] {
        window(a, x, y, s);
    }
    // Drumul spre poartă, din ce în ce mai lat.
    let road = |t: f32| (cx + (t * 5.0).sin() * 46.0 * k * t, base + 5.0 * k + t * (h - base));
    let mut left = vec![];
    let mut right = vec![];
    for i in 0..=20 {
        let t = i as f32 / 20.0;
        let (p, half) = (road(t), (15.0 + 42.0 * t) * k);
        left.push((p.0 - half, p.1));
        right.push((p.0 + half, p.1));
    }
    right.reverse();
    left.extend(right);
    a.poly(&left, |_, y| mix(hex(0xD9B27A), hex(0x8A6240), (y - base) / (h - base)));
    // Brazii din față și liliecii.
    for (x, y, s) in [(0.05, 1.0, 1.15), (0.14, 1.02, 0.85), (0.9, 1.02, 1.2), (0.99, 1.0, 0.95), (0.81, 1.03, 0.7)] {
        for j in 0..4 {
            let (y, half) = (h * y - (16.0 + j as f32 * 21.0) * k * s, (34.0 - j as f32 * 7.0) * k * s);
            a.shape(&[(w * x - half, y), (w * x, y - 36.0 * k * s), (w * x + half, y)], 0x0A1A20);
        }
    }
    for (x, y, s) in [(0.64, 0.14, 1.0), (0.71, 0.09, 0.75), (0.24, 0.27, 0.8)] {
        let (x, y, s) = (w * x, h * y, s * k);
        a.shape(&[(x - 17.0 * s, y - 5.0 * s), (x - 7.0 * s, y - 3.0 * s), (x - 3.0 * s, y - 6.0 * s), (x, y - 3.0 * s), (x + 3.0 * s, y - 6.0 * s), (x + 7.0 * s, y - 3.0 * s), (x + 17.0 * s, y - 5.0 * s), (x + 9.0 * s, y + 4.0 * s), (x, y + 7.0 * s), (x - 9.0 * s, y + 4.0 * s)], 0x080A1C);
    }
}

fn desk(a: &mut Art) {
    let (w, h) = (a.w, a.h);
    let (k, top) = (h / 352.0, h * 0.77);
    a.sky(h, &[(0.0, 0x2B2450), (0.7, 0x4A3468), (1.0, 0x4A3468)]);
    for i in 0..16 {
        a.rect(i as f32 * w / 16.0, 0.0, w / 32.0, top, if i % 2 == 0 { 0x352B5C } else { 0x3A2E61 });
    }
    // Afișul de pe perete, cu invadatorul.
    let (x, y) = (w * 0.73, h * 0.08);
    a.rect(x - 4.0 * k, y - 4.0 * k, 116.0 * k, 104.0 * k, 0xF2E6C8);
    a.slab([x, y, 108.0 * k, 96.0 * k], 0x101A4A, 0x5A1E6E, false);
    for (j, row) in super::art::INVADER.iter().enumerate() {
        for i in (0..11).filter(|i| row >> (10 - i) & 1 == 1) {
            a.rect(x + (15.0 + i as f32 * 7.1) * k, y + (12.0 + j as f32 * 7.1) * k, 7.2 * k, 7.2 * k, 0x7CF25A);
        }
    }
    a.words(x + 19.0 * k, y + 78.0 * k, 2.0 * k, 0xFFD23F, "HI 1985");
    // Lumina lămpii.
    let lamp = (w * 0.195, h * 0.3);
    a.poly(&[(lamp.0 - 26.0 * k, lamp.1 + 10.0 * k), (lamp.0 + 30.0 * k, lamp.1 + 10.0 * k), (w * 0.37, top), (w * 0.04, top)], |_, y| mix(hex(0xA98A62), hex(0x6B4F66), (y - lamp.1) / (top - lamp.1)));
    // Masa.
    a.slab([0.0, top, w, h - top], 0xB5713A, 0x6B3A1C, false);
    a.rect(0.0, top, w, 4.0 * k, 0xE09A55);
    for i in 0..5 {
        a.rect(0.0, top + (16.0 + i as f32 * 14.0) * k, w, 1.2 * k, 0x8A5026);
    }
    // Monitorul.
    let (x, y) = (w * 0.5 - 118.0 * k, h * 0.07);
    a.slab([x + 60.0 * k, y + 186.0 * k, 116.0 * k, 22.0 * k], 0x9A9078, 0x6E664F, false);
    a.slab([x, y, 236.0 * k, 192.0 * k], 0xEFE6CC, 0xB5AB8C, false);
    a.rect(x + 14.0 * k, y + 12.0 * k, 208.0 * k, 152.0 * k, 0x2A2822);
    a.glow(x + 118.0 * k, y + 88.0 * k, 170.0 * k, 0x7C8CFF, 0.25);
    a.rect(x + 20.0 * k, y + 18.0 * k, 196.0 * k, 140.0 * k, 0x8C86F0);
    a.slab([x + 32.0 * k, y + 28.0 * k, 172.0 * k, 120.0 * k], 0x4038C0, 0x332CA0, false);
    for (j, s) in ["10 PRINT RETRO", "20 GOTO 10", "RUN", "RETRO", "RETRO", "RETRO"].iter().enumerate() {
        a.words(x + 39.0 * k, y + (35.0 + j as f32 * 18.0) * k, 1.9 * k, if j > 2 { 0xFFF07A } else { 0xC9C6FF }, s);
    }
    a.rect(x + 104.0 * k, y + 125.0 * k, 9.5 * k, 13.3 * k, 0xC9C6FF);
    for i in 0..3 {
        a.oval(x + (176.0 + i as f32 * 14.0) * k, y + 178.0 * k, 4.5 * k, 4.5 * k, |_, _| hex(0x6E664F));
    }
    a.rect(x + 20.0 * k, y + 175.0 * k, 9.0 * k, 5.0 * k, 0xFF4A3A);
    // Calculatorul, cu tastele lui.
    let (x, y) = (w * 0.5 - 136.0 * k, top - 8.0 * k);
    a.shape(&[(x + 14.0 * k, y), (x + 258.0 * k, y), (x + 276.0 * k, y + 54.0 * k), (x - 4.0 * k, y + 54.0 * k)], 0xD9CDAA);
    a.slab([x - 4.0 * k, y + 54.0 * k, 280.0 * k, 10.0 * k], 0xA89C78, 0x7E7455, false);
    for j in 0..4 {
        for i in 0..14 {
            let (kx, ky) = (x + (20.0 - j as f32 * 4.0 + i as f32 * (15.6 + j as f32 * 0.5)) * k, y + (8.0 + j as f32 * 9.6) * k);
            a.slab([kx, ky, 13.4 * k, 8.0 * k], 0x7A5E48, 0x4A3628, false);
        }
        a.slab([x + (243.0 + j as f32 * 3.0) * k, y + (8.0 + j as f32 * 9.6) * k, 16.0 * k, 8.0 * k], 0xC9B48A, 0x96835E, false);
    }
    a.slab([x + 64.0 * k, y + 46.5 * k, 130.0 * k, 6.5 * k], 0x7A5E48, 0x4A3628, false);
    // Maneta de joc.
    let (x, y) = (w * 0.855, h * 0.84);
    a.slab([x - 34.0 * k, y, 68.0 * k, 34.0 * k], 0x3A3A44, 0x17171D, false);
    a.line((x + 4.0 * k, y + 4.0 * k), (x + 10.0 * k, y - 48.0 * k), (9.0 * k, 7.0 * k), 0x26262E);
    a.oval(x + 11.0 * k, y - 54.0 * k, 14.0 * k, 14.0 * k, |u, v| mix(hex(0xFF8A7A), hex(0xC01522), (u + v + 1.2) / 2.0));
    a.oval(x - 20.0 * k, y + 4.0 * k, 9.0 * k, 6.0 * k, |_, v| mix(hex(0xFF6A5A), hex(0xB51220), v * 0.5 + 0.5));
    // Caseta.
    let (x, y) = (w * 0.665, h * 0.945);
    a.slab([x, y - 34.0 * k, 64.0 * k, 40.0 * k], 0x2C2C36, 0x17171E, false);
    a.rect(x + 6.0 * k, y - 29.0 * k, 52.0 * k, 21.0 * k, 0xF7E9C2);
    a.rect(x + 6.0 * k, y - 29.0 * k, 52.0 * k, 6.0 * k, 0xE5484D);
    for dx in [20.0, 44.0] {
        a.oval(x + dx * k, y - 15.0 * k, 6.0 * k, 6.0 * k, |_, _| hex(0x17171E));
        a.oval(x + dx * k, y - 15.0 * k, 2.6 * k, 2.6 * k, |_, _| hex(0xF7E9C2));
    }
    // Cana cu abur.
    let (x, y) = (w * 0.265, h * 0.9);
    for i in 0..2 {
        let x = x + (i as f32 * 14.0 - 6.0) * k;
        for j in 0..10 {
            let f = |t: f32| (x + (t * 0.9).sin() * 4.0 * k, y - (34.0 + t * 4.0) * k);
            a.line(f(j as f32), f(j as f32 + 1.0), (2.4 * k, 2.2 * k), 0x9A86A8);
        }
    }
    a.oval(x + 21.0 * k, y - 8.0 * k, 13.0 * k, 13.0 * k, |_, _| hex(0x2E8FB8));
    a.oval(x + 21.0 * k, y - 8.0 * k, 7.5 * k, 7.5 * k, |_, _| hex(0x9A5E30));
    a.slab([x - 20.0 * k, y - 28.0 * k, 40.0 * k, 44.0 * k], 0x53D6F2, 0x1E6F96, true);
    a.oval(x, y - 28.0 * k, 20.0 * k, 5.0 * k, |_, _| hex(0x3A1E10));
    // Lampa.
    let foot = (w * 0.14, h * 0.86);
    a.oval(foot.0, foot.1, 34.0 * k, 9.0 * k, |_, v| mix(hex(0xF0555A), hex(0x8E1F35), v * 0.5 + 0.5));
    a.line(foot, (w * 0.095, h * 0.5), (7.0 * k, 7.0 * k), 0xD63A45);
    a.line((w * 0.095, h * 0.5), (lamp.0 - 4.0 * k, lamp.1 - 24.0 * k), (7.0 * k, 7.0 * k), 0xD63A45);
    a.oval(w * 0.095, h * 0.5, 7.0 * k, 7.0 * k, |_, _| hex(0xFFD24A));
    a.glow(lamp.0 + 2.0 * k, lamp.1 + 12.0 * k, 60.0 * k, 0xFFE9A0, 0.9);
    a.poly(&[(lamp.0 - 15.0 * k, lamp.1 - 32.0 * k), (lamp.0 + 15.0 * k, lamp.1 - 32.0 * k), (lamp.0 + 38.0 * k, lamp.1 + 10.0 * k), (lamp.0 - 34.0 * k, lamp.1 + 10.0 * k)], |x, _| mix(hex(0xFF7A70), hex(0xA81F35), (x - lamp.0) / (76.0 * k) + 0.5));
    a.oval(lamp.0 + 2.0 * k, lamp.1 + 11.0 * k, 24.0 * k, 5.0 * k, |_, _| hex(0xFFF6C8));
}

fn ship(a: &mut Art) {
    let (w, h) = (a.w, a.h);
    let (sea, k) = (h * 0.74, h / 352.0);
    a.sky(sea, &[(0.0, 0x2F7FD6), (0.55, 0x86C5F2), (0.85, 0xFFE3B8), (1.0, 0xFFD09A)]);
    a.glow(w * 0.16, h * 0.2, h * 0.3, 0xFFF6C0, 0.9);
    a.oval(w * 0.16, h * 0.2, h * 0.07, h * 0.07, |_, _| hex(0xFFF3A0));
    a.cloud(w * 0.33, h * 0.13, h * 0.045, 0xFFFFFF, 0xC9DDF0);
    a.cloud(w * 0.87, h * 0.2, h * 0.06, 0xFFFFFF, 0xC9DDF0);
    a.cloud(w * 0.08, h * 0.47, h * 0.035, 0xFFFFFF, 0xDDE4EE);
    // Insula din zare.
    a.shape(&[(w * 0.8, sea), (w * 0.86, sea - 20.0 * k), (w * 0.92, sea - 30.0 * k), (w * 0.97, sea - 16.0 * k), (w * 1.02, sea)], 0x5E9A6A);
    a.each([0.0, sea, w, h], |_, y| Some((ramp(&[(0.0, 0x3E9BD0), (0.4, 0x1F6DB0), (1.0, 0x0B3A78)], (y - sea) / (h - sea)), 1.0)));
    let cx = w * 0.49;
    let p = |x: f32, y: f32| (cx + x * k, sea + y * k);
    // Catargele, apoi pânzele umflate de vânt.
    for (x, top) in [(-78.0, -190.0), (2.0, -236.0), (80.0, -182.0)] {
        a.line(p(x, -10.0), p(x, top), (6.0 * k, 3.5 * k), 0x5A3418);
        let wave: Vec<P> = [(0.0, 0.0), (14.0, -4.0), (28.0, 2.0), (44.0, -3.0), (38.0, 6.0), (44.0, 15.0), (28.0, 19.0), (14.0, 13.0), (0.0, 17.0)].iter().map(|q| p(x + q.0, top + q.1)).collect();
        a.shape(&wave, if x == 2.0 { 0xFFC53D } else { 0xE5383B });
    }
    a.line(p(118.0, -36.0), p(196.0, -76.0), (7.0 * k, 3.0 * k), 0x5A3418);
    let sail = |a: &mut Art, x: f32, y: f32, up: f32, low: f32, tall: f32, cross: bool| {
        let edge = |t: f32| (t * std::f32::consts::PI).sin();
        let mut v: Vec<P> = vec![];
        (0..=10).for_each(|i| { let t = i as f32 / 10.0; v.push(p(x - up + 2.0 * up * t, y)) });
        (0..=10).for_each(|i| { let t = i as f32 / 10.0; v.push(p(x + up + (low - up) * t + 11.0 * edge(t), y + tall * t)) });
        (0..=10).for_each(|i| { let t = 1.0 - i as f32 / 5.0; v.push(p(x + low * t, y + tall - 10.0 * (1.0 - t * t))) });
        (0..=10).for_each(|i| { let t = 1.0 - i as f32 / 10.0; v.push(p(x - up - (low - up) * t + 7.0 * edge(t), y + tall * t)) });
        let (mid, half) = (cx + x * k, low * k);
        a.poly(&v, |i, _| mix(hex(0xFFFDF2), hex(0xBFB59A), ((i - mid) / half * 0.5 + 0.35).clamp(0.0, 1.0)));
        a.line(p(x - up - 5.0, y), p(x + up + 5.0, y), (4.0 * k, 4.0 * k), 0x5A3418);
        if cross {
            a.slab([cx + (x - 1.0) * k, sea + (y + 10.0) * k, 10.0 * k, (tall - 24.0) * k], 0xE5383B, 0xB3202A, false);
            a.slab([cx + (x - 20.0) * k, sea + (y + tall * 0.4) * k, 48.0 * k, 10.0 * k], 0xE5383B, 0xB3202A, false);
        }
    };
    sail(a, -78.0, -166.0, 24.0, 32.0, 48.0, false);
    sail(a, -78.0, -110.0, 33.0, 41.0, 62.0, false);
    sail(a, 80.0, -160.0, 24.0, 32.0, 46.0, false);
    sail(a, 80.0, -106.0, 32.0, 40.0, 58.0, false);
    sail(a, 2.0, -212.0, 26.0, 36.0, 50.0, false);
    sail(a, 2.0, -152.0, 38.0, 50.0, 92.0, true);
    a.poly(&[p(112.0, -126.0), p(188.0, -72.0), p(120.0, -44.0)], |x, _| mix(hex(0xFFFDF2), hex(0xCFC6AC), (x - cx) / (190.0 * k)));
    // Corpul corăbiei.
    a.poly(&[p(-152.0, -62.0), p(-104.0, -58.0), p(-98.0, -30.0), p(86.0, -28.0), p(94.0, -46.0), p(140.0, -50.0), p(122.0, -6.0), p(98.0, 22.0), p(-116.0, 22.0), p(-140.0, -10.0)], |_, y| mix(hex(0xA8642E), hex(0x4E2810), (y - sea + 62.0 * k) / (84.0 * k)));
    a.poly(&[p(-150.0, -52.0), p(-103.0, -48.0), p(-97.0, -20.0), p(90.0, -18.0), p(97.0, -37.0), p(135.0, -41.0), p(132.0, -33.0), p(100.0, -29.0), p(93.0, -10.0), p(-99.0, -12.0), p(-106.0, -40.0), p(-148.0, -44.0)], |_, _| hex(0xFFC53D));
    for i in 0..7 {
        let (x, y) = p(-82.0 + i as f32 * 25.0, 1.0);
        a.rect(x - 7.0 * k, y - 6.0 * k, 14.0 * k, 12.0 * k, 0x2A1408);
        a.oval(x, y, 4.0 * k, 4.0 * k, |_, _| hex(0xE0B060));
    }
    for i in 0..3 {
        let (x, y) = p(-140.0 + i as f32 * 13.0, -32.0);
        a.rect(x, y, 8.0 * k, 11.0 * k, 0xFFE98A);
    }
    // Valurile: fiecare șir este mai mare decât cel din spate.
    for (row, c) in [(0.1, 0x2F86C4), (0.34, 0x2374B4), (0.6, 0x185C9C), (0.84, 0x0F4582)] {
        let (y, s) = (sea + (h - sea) * row, 14.0 + row * 16.0);
        let crest = move |x: f32| y + ((x / (s * 1.7) + row * 9.0).sin() * 0.5 + (x / (s * 0.9) + row * 4.0).sin() * 0.25) * s * 0.42;
        a.each([0.0, y - s, w, h], |x, j| (j >= crest(x)).then(|| (if j < crest(x) + 1.6 + row * 1.6 { hex(0xE8F8FF) } else { hex(c) }, 1.0)));
    }
    a.oval(cx + 118.0 * k, sea + 16.0 * k, 24.0 * k, 6.0 * k, |_, _| hex(0xFFFFFF));
    a.oval(cx - 126.0 * k, sea + 17.0 * k, 20.0 * k, 4.0 * k, |_, _| hex(0xE8F8FF));
    for (x, y, s) in [(0.72, 0.1, 1.0), (0.78, 0.15, 0.7), (0.22, 0.38, 0.8)] {
        let (x, y, s) = (w * x, h * y, 11.0 * k * s);
        for d in [-1.0, 1.0] {
            a.line((x, y), (x + d * s * 0.6, y - s * 0.5), (2.6 * k, 2.2 * k), 0x2A3444);
            a.line((x + d * s * 0.6, y - s * 0.5), (x + d * s * 1.4, y - s * 0.15), (2.2 * k, 1.0 * k), 0x2A3444);
        }
    }
}

fn city(a: &mut Art) {
    let (w, h) = (a.w, a.h);
    let (k, road) = (h / 352.0, h * 0.8);
    a.sky(road, &[(0.0, 0x080A2C), (0.5, 0x2E1C60), (0.85, 0xA03A86), (1.0, 0xF0708C)]);
    a.stars(130, h * 0.45, 21);
    a.moon(w * 0.2, h * 0.2, h * 0.11);
    let mut g = Rng(77);
    // Clădirile din spate, apoi cele din față, cu ferestre aprinse.
    let mut x = -10.0;
    while x < w {
        let (bw, bh) = ((34 + g.below(34)) as f32 * k, (110 + g.below(95)) as f32 * k);
        a.slab([x, road - bh, bw, bh], 0x3A2466, 0x6A2F78, false);
        for j in 0..(bh / (11.0 * k)) as usize {
            for i in 0..(bw / (9.0 * k)) as usize {
                if g.below(7) == 0 {
                    a.rect(x + (4.0 + i as f32 * 9.0) * k, road - bh + (5.0 + j as f32 * 11.0) * k, 3.0 * k, 4.0 * k, 0xD88A9A);
                }
            }
        }
        x += bw;
    }
    let houses = [(-0.01, 74.0, 150.0), (0.125, 60.0, 196.0), (0.245, 84.0, 122.0), (0.4, 66.0, 232.0), (0.53, 96.0, 142.0), (0.705, 62.0, 204.0), (0.825, 110.0, 128.0)];
    for (n, (x, bw, bh)) in houses.into_iter().enumerate() {
        let (x, bw, bh) = (x * w, bw * k, bh * k);
        let y = road - bh;
        a.slab([x, y, bw, bh], 0x1C2350, 0x0C1030, true);
        a.rect(x - 2.0 * k, y - 4.0 * k, bw + 4.0 * k, 5.0 * k, 0x39427E);
        if bh > 180.0 * k {
            // Turnurile au o treaptă și o antenă cu bec roșu.
            a.slab([x + bw * 0.2, y - 22.0 * k, bw * 0.6, 20.0 * k], 0x232B5E, 0x12173C, true);
            a.line((x + bw / 2.0, y - 20.0 * k), (x + bw / 2.0, y - 52.0 * k), (3.0 * k, 1.6 * k), 0x4A5390);
            a.glow(x + bw / 2.0, y - 53.0 * k, 14.0 * k, 0xFF3A3A, 0.9);
            a.oval(x + bw / 2.0, y - 53.0 * k, 3.0 * k, 3.0 * k, |_, _| hex(0xFF8A8A));
        }
        let (cols, rows) = ((bw / (15.0 * k)) as usize, ((bh - 20.0 * k) / (17.0 * k)) as usize);
        let side = (bw - cols as f32 * 15.0 * k + 6.0 * k) / 2.0;
        for j in 0..rows {
            for i in 0..cols {
                let c = [0xFFD75A, 0xFFC23A, 0xFFE99A, 0x7FD8FF, 0x2A3264, 0x2A3264][g.below(6)];
                a.rect(x + side + i as f32 * 15.0 * k, y + (9.0 + j as f32 * 17.0) * k, 9.0 * k, 10.0 * k, c);
            }
        }
        if n == 4 {
            // Firma de neon.
            a.rect(x + 5.0 * k, y + 22.0 * k, bw - 10.0 * k, 40.0 * k, 0x080A1E);
            a.glow(x + bw / 2.0, y + 42.0 * k, 78.0 * k, 0xFF3AA0, 0.5);
            a.words(x + 11.0 * k, y + 31.5 * k, 2.6 * k, 0xFF7AC8, "RETRO");
        }
    }
    // Strada udă, cu luminile orașului în ea.
    a.slab([0.0, road, w, h - road], 0x2A2450, 0x0D0E26, false);
    a.slab([0.0, road, w, 7.0 * k], 0x6A6690, 0x3E3A68, false);
    for _ in 0..46 {
        let (x, y, l) = (g.below(w as usize) as f32, road + 12.0 * k + g.below((h - road) as usize) as f32, (10 + g.below(28)) as f32 * k);
        let c = [0xFFC23A, 0xFF7AC8, 0x7FD8FF][g.below(3)];
        a.each([x - l, y - 1.5 * k, x + l, y + 1.5 * k], |i, _| Some((hex(c), 0.26 * (1.0 - ((i - x) / l).abs()))));
    }
    for i in 0..9 {
        a.slab([(i as f32 * 0.125 - 0.03) * w, h * 0.925, 40.0 * k, 5.0 * k], 0xF2E6C8, 0xB5AB8C, false);
    }
    // Felinarele.
    for x in [0.33, 0.93] {
        let (x, y) = (w * x, road - 84.0 * k);
        a.line((x, road + 6.0 * k), (x, y), (4.5 * k, 3.5 * k), 0x05060F);
        a.line((x, y), (x - 20.0 * k, y - 4.0 * k), (3.5 * k, 3.5 * k), 0x05060F);
        a.poly(&[(x - 30.0 * k, y), (x - 12.0 * k, y), (x + 14.0 * k, road + 6.0 * k), (x - 56.0 * k, road + 6.0 * k)], |_, _| hex(0x7A5A78));
        a.glow(x - 21.0 * k, y, 30.0 * k, 0xFFE9A0, 1.0);
    }
    // Mașina, cu farurile aprinse.
    let p = |x: f32, y: f32| (w * 0.5 + x * k, h * 0.915 + y * k);
    a.each([w * 0.5 + 62.0 * k, h * 0.915 - 34.0 * k, w * 0.5 + 250.0 * k, h * 0.915 + 24.0 * k], |x, y| {
        let t = (x - w * 0.5 - 62.0 * k) / (188.0 * k);
        ((y - h * 0.915 + 7.0 * k).abs() < (5.0 + 22.0 * t) * k).then(|| (hex(0xFFF0B0), 0.6 * (1.0 - t)))
    });
    a.oval(w * 0.5, h * 0.915 + 15.0 * k, 78.0 * k, 6.0 * k, |_, _| hex(0x05060F));
    a.poly(&[p(-72.0, 10.0), p(-72.0, -12.0), p(-62.0, -18.0), p(-38.0, -20.0), p(-22.0, -40.0), p(20.0, -40.0), p(38.0, -19.0), p(64.0, -14.0), p(72.0, -6.0), p(72.0, 10.0)], |_, y| mix(hex(0xFF5A4A), hex(0x9C1426), (y - h * 0.915 + 40.0 * k) / (50.0 * k)));
    a.shape(&[p(-31.0, -20.0), p(-19.0, -35.0), p(-3.0, -35.0), p(-3.0, -20.0)], 0xA8E4FF);
    a.shape(&[p(2.0, -20.0), p(2.0, -35.0), p(17.0, -35.0), p(30.0, -20.0)], 0xA8E4FF);
    a.slab([w * 0.5 - 72.0 * k, h * 0.915 - 2.0 * k, 144.0 * k, 3.0 * k], 0xFFB0A0, 0xE05A50, false);
    for x in [-42.0, 42.0] {
        let c = p(x, 10.0);
        a.oval(c.0, c.1, 15.0 * k, 15.0 * k, |_, _| hex(0x0A0A12));
        a.oval(c.0, c.1, 8.0 * k, 8.0 * k, |u, v| mix(hex(0xF0F2FA), hex(0x7A80A0), (u + v + 1.0) / 2.0));
    }
    let (front, back) = (p(69.0, -6.0), p(-71.0, -8.0));
    a.glow(front.0, front.1, 20.0 * k, 0xFFF6C8, 1.0);
    a.oval(back.0, back.1, 3.5 * k, 5.0 * k, |_, _| hex(0xFF2A3A));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scene_is_painted() {
        for i in 0..SCENES.len() {
            let all = scene(i, 120).grid(64, 12, 640.0 / 120.0, false);
            let mut seen: Vec<[u8; 3]> = all.iter().map(|c| c.map(|k| k as u8 / 32)).collect();
            seen.sort();
            seen.dedup();
            assert!(seen.len() > 20, "{}: {} culori", SCENES[i].1, seen.len());
        }
        assert!(Arc::ptr_eq(&scene(1, 120), &scene(1 + SCENES.len(), 120)));
    }
}
