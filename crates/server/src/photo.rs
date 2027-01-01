//! Pozele de pe site, citite la mărimea unui ecran VGA, și drumul lor spre browser ca PNG cu 256 de culori.

use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct Photo {
    pub w: usize,
    pub h: usize,
    pub d: Vec<[u8; 3]>,
    /// Ce a fost deja pregătit pentru browser, după mărime.
    ready: Mutex<Vec<(View, Arc<Vec<u8>>)>>,
}

/// O vedere a pozei: lățimea și înălțimea în pixeli, apoi de câte ori este un pixel mai înalt decât lat (în miimi).
pub type View = (usize, usize, usize);

/// Peste această mărime (în pixeli) o poză este refuzată.
const MAX: usize = 16_000_000;
/// Lățimea păstrată: 80 de coloane a câte 8 pixeli.
const KEEP: usize = 640;

pub fn decode(b: &[u8]) -> Option<Photo> {
    if b.starts_with(&[0xFF, 0xD8]) { jpeg(b) } else { png(b) }.map(|p| p.shrink(KEEP))
}

impl Photo {
    pub fn new(w: usize, h: usize, d: Vec<[u8; 3]>) -> Photo {
        Photo { w, h, d, ready: Default::default() }
    }

    /// Ce bucată din poză se vede într-un loc de proporția `want`: (x, y, lățime, înălțime), în fracțiuni de poză.
    /// O poză prea înaltă sau prea lată rămâne întreagă, iar bucata iese atunci din ea pe margini.
    pub fn window(&self, want: f32) -> [f32; 4] {
        let k = want / (self.w as f32 / self.h as f32);
        let whole = !(0.7..=1.45).contains(&k);
        match (k > 1.0, whole) {
            (true, false) => [0.0, (1.0 - 1.0 / k) / 3.0, 1.0, 1.0 / k],
            (false, false) => [(1.0 - k) / 2.0, 0.0, k, 1.0],
            (true, true) => [(1.0 - k) / 2.0, 0.0, k, 1.0],
            (false, true) => [0.0, (1.0 - 1.0 / k) / 2.0, 1.0, 1.0 / k],
        }
    }

    /// Culorile pentru `w` × `h` puncte. În jurul unei poze care rămâne întreagă se vede chiar ea, mult mărită și stinsă.
    pub fn grid(&self, w: usize, h: usize, want: f32, back: bool) -> Vec<[f32; 3]> {
        let [ox, oy, sx, sy] = self.window(want);
        let dim = if back && (sx > 1.0 || sy > 1.0) { self.haze() } else { vec![] };
        (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let fx = |v: usize| ox + sx * v as f32 / w as f32;
                let fy = |v: usize| oy + sy * v as f32 / h as f32;
                let (mx, my) = ((fx(x) + fx(x + 1)) / 2.0, (fy(y) + fy(y + 1)) / 2.0);
                if (0.0..1.0).contains(&mx) && (0.0..1.0).contains(&my) {
                    return self.mean(fx(x).max(0.0), fy(y).max(0.0), fx(x + 1).min(1.0), fy(y + 1).min(1.0));
                }
                if dim.is_empty() {
                    return [0.0; 3];
                }
                // Între cele 9 × 9 puncte ale fundalului, culorile trec lin una în alta.
                let (u, v) = (x as f32 / w as f32 * 7.99, y as f32 / h as f32 * 7.99);
                let (i, j, a, b) = (u as usize, v as usize, u.fract(), v.fract());
                [0, 1, 2].map(|k| {
                    let at = |i: usize, j: usize| dim[j * 9 + i][k];
                    ((at(i, j) * (1.0 - a) + at(i + 1, j) * a) * (1.0 - b) + (at(i, j + 1) * (1.0 - a) + at(i + 1, j + 1) * a) * b) * 0.3
                })
            })
            .collect()
    }

    fn haze(&self) -> Vec<[f32; 3]> {
        (0..81).map(|i| ((i % 9) as f32 / 9.0, (i / 9) as f32 / 9.0)).map(|(x, y)| self.mean(x, y, x + 1.0 / 9.0, y + 1.0 / 9.0)).collect()
    }

    /// Poza ca PNG cu 256 de culori, cum arăta pe un PC cu VGA. Se face o singură dată pentru fiecare mărime.
    pub fn png(&self, v: View) -> Arc<Vec<u8>> {
        let mut r = self.ready.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, b)) = r.iter().find(|x| x.0 == v) {
            return b.clone();
        }
        let (w, h, tall) = v;
        let b = Arc::new(vga(w, h, self.grid(w, h, w as f32 * 1000.0 / (h * tall) as f32, true)).unwrap_or_default());
        r.push((v, b.clone()));
        b
    }

    /// Media culorilor dintr-un dreptunghi dat în fracțiuni de poză.
    pub fn mean(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> [f32; 3] {
        let (w, h) = (self.w as f32, self.h as f32);
        let (ax, ay) = ((x0 * w) as usize, (y0 * h) as usize);
        let (bx, by) = (((x1 * w).ceil() as usize).clamp(ax + 1, self.w.max(ax + 1)), ((y1 * h).ceil() as usize).clamp(ay + 1, self.h.max(ay + 1)));
        let (mut s, mut n) = ([0f32; 3], 0f32);
        for y in ay..by.min(self.h) {
            for x in ax..bx.min(self.w) {
                let c = self.d[y * self.w + x];
                (0..3).for_each(|i| s[i] += c[i] as f32);
                n += 1.0;
            }
        }
        s.map(|v| v / n.max(1.0))
    }

    fn shrink(self, max: usize) -> Photo {
        if self.w <= max {
            return self;
        }
        let (w, h) = (max, (self.h * max / self.w).max(1));
        let f = |v: usize, n: usize| v as f32 / n as f32;
        let d = (0..w * h).map(|i| self.mean(f(i % w, w), f(i / w, h), f(i % w + 1, w), f(i / w + 1, h)).map(|v| v as u8)).collect();
        Photo::new(w, h, d)
    }
}

/// Alege 256 de culori pentru poză și scrie PNG-ul. Ce nu se potrivește trece la punctele vecine.
fn vga(w: usize, h: usize, mut px: Vec<[f32; 3]>) -> Option<Vec<u8>> {
    // Culorile se adună în cutii de 32 de trepte, iar cutia cu cea mai mare întindere se taie mereu în două.
    let mut count = std::collections::HashMap::<[u8; 3], (u32, [f32; 3])>::new();
    for c in &px {
        let e = count.entry(c.map(|v| v as u8 >> 3)).or_default();
        e.0 += 1;
        (0..3).for_each(|i| e.1[i] += c[i]);
    }
    let mut first: Vec<_> = count.into_iter().collect();
    first.sort_by_key(|c| c.0);
    let spread = |b: &[([u8; 3], (u32, [f32; 3]))]| (0..3).map(|i| (b.iter().map(|c| c.0[i]).max().unwrap_or(0) - b.iter().map(|c| c.0[i]).min().unwrap_or(0), i)).max().unwrap_or((0, 0));
    let weight = |b: &[([u8; 3], (u32, [f32; 3]))]| (b.iter().map(|c| c.1.0 as f32).sum::<f32>()).sqrt() * spread(b).0 as f32;
    let mut boxes = vec![(weight(&first), first)];
    while boxes.len() < 256 {
        let (i, most) = boxes.iter().enumerate().map(|(i, b)| (i, b.0)).max_by(|a, b| a.1.total_cmp(&b.1))?;
        if most <= 0.0 {
            break;
        }
        let mut b = boxes.swap_remove(i).1;
        let axis = spread(&b).1;
        b.sort_by_key(|c| (c.0[axis], c.0));
        let half = b.iter().map(|c| c.1.0).sum::<u32>() / 2;
        let mut n = 0;
        let cut = b.iter().position(|c| { n += c.1.0; n >= half })?.clamp(1, b.len() - 1);
        let rest = b.split_off(cut);
        boxes.extend([(weight(&b), b), (weight(&rest), rest)]);
    }
    let pal: Vec<[f32; 3]> = boxes.iter().map(|(_, b)| { let n = b.iter().map(|c| c.1.0).sum::<u32>().max(1) as f32; [0, 1, 2].map(|i| b.iter().map(|c| c.1.1[i]).sum::<f32>() / n) }).collect();
    let mut near = vec![u16::MAX; 1 << 15];
    let mut out = Vec::with_capacity(w * h);
    for i in 0..w * h {
        let c = px[i].map(|v| v.clamp(0.0, 255.0));
        let key = c.iter().fold(0, |a, v| a << 5 | (*v as usize >> 3));
        if near[key] == u16::MAX {
            let d = |p: &[f32; 3]| (p[0] - c[0]).powi(2) * 0.3 + (p[1] - c[1]).powi(2) * 0.55 + (p[2] - c[2]).powi(2) * 0.15;
            near[key] = (0..pal.len()).min_by(|a, b| d(&pal[*a]).total_cmp(&d(&pal[*b])))? as u16;
        }
        let k = near[key] as usize;
        out.push(k as u8);
        for (dx, dy, t) in [(1i32, 0, 7.0), (-1, 1, 3.0), (0, 1, 5.0), (1, 1, 1.0)] {
            let (x, y) = ((i % w) as i32 + dx, i / w + dy);
            if x >= 0 && (x as usize) < w && y < h {
                (0..3).for_each(|n| px[y * w + x as usize][n] += (c[n] - pal[k][n]) * t * 0.75 / 16.0);
            }
        }
    }
    let mut b = vec![];
    let mut e = png::Encoder::new(&mut b, w as u32, h as u32);
    e.set_color(png::ColorType::Indexed);
    e.set_depth(png::BitDepth::Eight);
    e.set_palette(pal.iter().flat_map(|c| c.map(|v| v.round() as u8)).collect::<Vec<u8>>());
    let mut f = e.write_header().ok()?;
    f.write_image_data(&out).ok()?;
    f.finish().ok()?;
    Some(b)
}

fn png(b: &[u8]) -> Option<Photo> {
    let mut d = png::Decoder::new(std::io::Cursor::new(b));
    d.set_transformations(png::Transformations::normalize_to_color8());
    let mut r = d.read_info().ok()?;
    let (w, h) = (r.info().width as usize, r.info().height as usize);
    if w * h > MAX {
        return None;
    }
    let mut px = vec![0; r.output_buffer_size()?];
    let i = r.next_frame(&mut px).ok()?;
    let n = i.color_type.samples();
    let row = i.line_size;
    let d = (0..h).flat_map(|y| px[y * row..][..w * n].chunks(n)).map(|c| {
        let a = if n % 2 == 0 { c[n - 1] as u16 } else { 255 };
        let c = if n < 3 { [c[0]; 3] } else { [c[0], c[1], c[2]] };
        c.map(|v| (v as u16 * a / 255) as u8)
    });
    Some(Photo::new(w, h, d.collect()))
}

// ---------- JPEG ----------

#[derive(Default, Clone)]
struct Huff {
    /// Pentru fiecare lungime de cod: primul cod, câte sunt și de unde încep valorile.
    len: [(i32, i32, usize); 17],
    val: Vec<u8>,
}

#[derive(Default)]
struct Part {
    id: u8,
    h: usize,
    v: usize,
    q: usize,
    /// Mărimea în blocuri, cu cele de la margine.
    w: usize,
    tall: usize,
    /// Câte 64 de numere pentru fiecare bloc, în ordinea rândurilor.
    co: Vec<i16>,
    pred: i32,
}

/// Ordinea în zigzag a numerelor dintr-un bloc.
const ZIG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53,
    60, 61, 54, 47, 55, 62, 63,
];

struct Bits<'a> {
    b: &'a [u8],
    at: usize,
    acc: u32,
    n: u32,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<i32> {
        if self.n == 0 {
            let v = *self.b.get(self.at)?;
            if v == 0xFF {
                // Un FF din date este urmat de 00; altfel este un marcaj și datele s-au terminat.
                if *self.b.get(self.at + 1)? != 0 {
                    return None;
                }
                self.at += 1;
            }
            self.at += 1;
            (self.acc, self.n) = (v as u32, 8);
        }
        self.n -= 1;
        Some((self.acc >> self.n & 1) as i32)
    }

    fn take(&mut self, n: u8) -> Option<i32> {
        (0..n).try_fold(0, |a, _| Some(a << 1 | self.bit()?))
    }

    fn code(&mut self, h: &Huff) -> Option<u8> {
        let mut c = 0;
        for l in 1..17 {
            c = c << 1 | self.bit()?;
            let (first, n, at) = h.len[l];
            if c - first < n && c >= first {
                return h.val.get(at + (c - first) as usize).copied();
            }
        }
        None
    }

    fn diff(&mut self, h: &Huff) -> Option<i32> {
        let s = self.code(h)?;
        if s > 15 { None } else { self.value(s) }
    }

    fn value(&mut self, s: u8) -> Option<i32> {
        let v = self.take(s)?;
        Some(if s > 0 && v < 1 << (s - 1) { v - (1 << s) + 1 } else { v })
    }
}

fn jpeg(b: &[u8]) -> Option<Photo> {
    let word = |i: usize| Some((*b.get(i)? as usize) << 8 | *b.get(i + 1)? as usize);
    let (mut w, mut h, mut every, mut rgb) = (0, 0, 0, false);
    let (mut dc, mut ac, mut quant) = (vec![Huff::default(); 4], vec![Huff::default(); 4], [[1f32; 64]; 4]);
    let mut parts: Vec<Part> = vec![];
    let (mut i, mut done) = (2, false);
    while let Some(&m) = b.get(i + 1) {
        if b[i] != 0xFF || m == 0xFF || m == 0 || (0xD0..=0xD8).contains(&m) {
            i += 1;
            continue;
        }
        if m == 0xD9 {
            break;
        }
        let n = word(i + 2)?;
        let s = b.get(i + 4..(i + 2 + n).max(i + 4))?;
        i += 2 + n;
        match m {
            0xDB => {
                let mut s = s;
                while let [t, r @ ..] = s {
                    let wide = t >> 4 > 0;
                    let q = quant.get_mut((t & 15) as usize)?;
                    for (k, z) in ZIG.iter().enumerate() {
                        q[*z as usize] = if wide { (*r.get(2 * k)? as u32) << 8 | *r.get(2 * k + 1)? as u32 } else { *r.get(k)? as u32 } as f32;
                    }
                    s = r.get(if wide { 128 } else { 64 }..)?;
                }
            }
            0xC4 => {
                let mut s = s;
                while !s.is_empty() {
                    let (t, counts) = (s[0], s.get(1..17)?);
                    let (mut f, mut code, mut at) = (Huff::default(), 0, 0);
                    for l in 1..17 {
                        let n = counts[l - 1] as i32;
                        f.len[l] = (code, n, at);
                        code = (code + n) << 1;
                        at += n as usize;
                    }
                    f.val = s.get(17..17 + at)?.to_vec();
                    s = &s[17 + at..];
                    *if t >> 4 == 0 { &mut dc } else { &mut ac }.get_mut((t & 15) as usize)? = f;
                }
            }
            0xC0..=0xC2 => {
                (h, w) = ((*s.get(1)? as usize) << 8 | *s.get(2)? as usize, (*s.get(3)? as usize) << 8 | *s.get(4)? as usize);
                parts = s.get(6..)?.chunks_exact(3).take(4).map(|c| Part { id: c[0], h: (c[1] >> 4) as usize, v: (c[1] & 15) as usize, q: (c[2] & 3) as usize, ..Part::default() }).collect();
                if w == 0 || h == 0 || w * h > MAX || parts.is_empty() || parts.iter().any(|p| !(1..=4).contains(&p.h) || !(1..=4).contains(&p.v)) {
                    return None;
                }
                let (hm, vm) = (parts.iter().map(|p| p.h).max()?, parts.iter().map(|p| p.v).max()?);
                for p in &mut parts {
                    (p.w, p.tall) = (w.div_ceil(8 * hm) * p.h, h.div_ceil(8 * vm) * p.v);
                    p.co = vec![0; p.w * p.tall * 64];
                }
            }
            // Celelalte feluri de compresie nu se întâlnesc pe web.
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDD => every = (*s.first()? as usize) << 8 | *s.get(1)? as usize,
            0xEE if s.starts_with(b"Adobe") => rgb = s.get(11) == Some(&0),
            0xDA => {
                let n = *s.first()? as usize;
                let (from, to, shift) = (*s.get(1 + 2 * n)?, *s.get(2 + 2 * n)?, *s.get(3 + 2 * n)?);
                {
                    let list: Vec<(usize, usize, usize)> = s[1..1 + 2 * n].chunks(2).map(|c| Some((parts.iter().position(|p| p.id == c[0])?, (c[1] >> 4 & 3) as usize, (c[1] & 3) as usize))).collect::<Option<_>>()?;
                    let mut r = Bits { b, at: i, acc: 0, n: 0 };
                    scan(&mut r, &mut parts, &list, (w, h), (&dc, &ac), (from as usize, to.min(63) as usize, shift >> 4 > 0, shift & 15), every);
                    i = r.at;
                    done = true;
                }
            }
            _ => {}
        }
    }
    if !done {
        return None;
    }
    let (hm, vm) = (parts.iter().map(|p| p.h).max()?, parts.iter().map(|p| p.v).max()?);
    // Poza se citește direct la o optime, un sfert, jumătate sau toată mărimea, cât să ajungă pentru un ecran.
    let n = [1, 2, 4, 8].into_iter().find(|n| w.div_ceil(8) * n >= KEEP).unwrap_or(8);
    let planes: Vec<Vec<f32>> = parts.iter().map(|p| plane(p, &quant[p.q], n)).collect();
    let (ow, oh) = ((w * n).div_ceil(8), (h * n).div_ceil(8));
    let d = (0..ow * oh).map(|i| {
        let (x, y) = (i % ow, i / ow);
        let mut v = [0f32; 4];
        for ((v, p), f) in v.iter_mut().zip(&parts).zip(&planes) {
            *v = f[(y * p.v / vm).min(p.tall * n - 1) * p.w * n + (x * p.h / hm).min(p.w * n - 1)];
        }
        let [a, b, c, _] = v;
        let c = if parts.len() < 3 { [a; 3] } else if rgb { [a, b, c] } else { [a + 1.402 * c, a - 0.344 * b - 0.714 * c, a + 1.772 * b] };
        c.map(|v| (v + 128.0).clamp(0.0, 255.0) as u8)
    });
    Some(Photo::new(ow, oh, d.collect()))
}

/// O componentă a pozei, cu `n` × `n` pixeli din fiecare bloc.
fn plane(p: &Part, q: &[f32; 64], n: usize) -> Vec<f32> {
    let wave: Vec<f32> = (0..n * n).map(|i| {
        let (x, u) = (i / n, i % n);
        ((2 * x + 1) as f32 * u as f32 * std::f32::consts::PI / (2 * n) as f32).cos() * if u == 0 { std::f32::consts::FRAC_1_SQRT_2 / 2.0 } else { 0.5 }
    }).collect();
    let mut out = vec![0f32; p.w * n * p.tall * n];
    for (i, b) in p.co.chunks_exact(64).enumerate() {
        let (bx, by) = (i % p.w * n, i / p.w * n);
        let mut half = [0f32; 64];
        for v in 0..n {
            for x in 0..n {
                half[v * n + x] = (0..n).map(|u| wave[x * n + u] * b[v * 8 + u] as f32 * q[v * 8 + u]).sum();
            }
        }
        for y in 0..n {
            for x in 0..n {
                out[(by + y) * p.w * n + bx + x] = (0..n).map(|v| wave[y * n + v] * half[v * n + x]).sum();
            }
        }
    }
    out
}

/// Citește o trecere. O poză ruptă la mijloc se vede până unde a ajuns.
fn scan(r: &mut Bits, parts: &mut [Part], list: &[(usize, usize, usize)], (w, h): (usize, usize), (dc, ac): (&[Huff], &[Huff]), pass: (usize, usize, bool, u8), every: usize) -> Option<()> {
    let (hm, vm) = (parts.iter().map(|p| p.h).max()?, parts.iter().map(|p| p.v).max()?);
    parts.iter_mut().for_each(|p| p.pred = 0);
    let mut zeros = 0;
    // O singură componentă vine bloc cu bloc, fără cele adăugate la margine.
    let alone = list.len() == 1;
    let (mw, mh) = if alone {
        let p = &parts[list[0].0];
        ((w * p.h).div_ceil(hm * 8), (h * p.v).div_ceil(vm * 8))
    } else {
        (w.div_ceil(8 * hm), h.div_ceil(8 * vm))
    };
    for m in 0..mw * mh {
        if every > 0 && m > 0 && m % every == 0 {
            r.n = 0;
            while !(*r.b.get(r.at)? == 0xFF && (0xD0..=0xD7).contains(r.b.get(r.at + 1)?)) {
                r.at += 1;
            }
            r.at += 2;
            parts.iter_mut().for_each(|p| p.pred = 0);
            zeros = 0;
        }
        for &(c, d, a) in list {
            let (bw, bh) = if alone { (1, 1) } else { (parts[c].h, parts[c].v) };
            for k in 0..bw * bh {
                let p = &mut parts[c];
                let at = ((m / mw * bh + k / bw) * p.w + m % mw * bw + k % bw) * 64;
                block(r, p.co.get_mut(at..at + 64)?, &mut p.pred, (&dc[d], &ac[a]), pass, &mut zeros)?;
            }
        }
    }
    Some(())
}

/// Un bloc dintr-o trecere. Pozele progresive vin în mai multe: întâi cifrele mari, apoi câte un bit de finețe.
fn block(r: &mut Bits, co: &mut [i16], pred: &mut i32, (dc, ac): (&Huff, &Huff), (from, to, fine, shift): (usize, usize, bool, u8), zeros: &mut i32) -> Option<()> {
    if from == 0 {
        if fine {
            co[0] |= (r.bit()? << shift) as i16;
        } else {
            *pred = pred.wrapping_add(r.diff(dc)?);
            co[0] = (*pred << shift) as i16;
        }
    }
    let (mut k, one) = (from.max(1), (1i32 << shift) as i16);
    if !fine {
        if *zeros > 0 {
            *zeros -= 1;
            return Some(());
        }
        while k <= to {
            match r.code(ac)? {
                0xF0 => k += 16,
                // Blocul se termină, poate împreună cu următoarele.
                s if s & 15 == 0 => {
                    *zeros = (1 << (s >> 4)) - 1 + r.take(s >> 4)?;
                    break;
                }
                s => {
                    k += (s >> 4) as usize;
                    let v = r.value(s & 15)?;
                    co[*ZIG.get(k)? as usize] = (v << shift) as i16;
                    k += 1;
                }
            }
        }
        return Some(());
    }
    let better = |r: &mut Bits, c: &mut i16| {
        if r.bit()? == 1 && *c & one == 0 {
            *c = c.wrapping_add(if *c > 0 { one } else { one.wrapping_neg() });
        }
        Some(())
    };
    if *zeros == 0 {
        while k <= to {
            let s = r.code(ac)?;
            let (mut skip, mut new) = (s >> 4, 0);
            if s & 15 > 0 {
                new = if r.bit()? == 1 { one } else { one.wrapping_neg() };
            } else if skip < 15 {
                *zeros = (1 << skip) + r.take(skip)?;
                break;
            }
            while k <= to {
                let c = &mut co[ZIG[k] as usize];
                k += 1;
                if *c != 0 {
                    better(r, c)?;
                } else if skip == 0 {
                    *c = new;
                    break;
                } else {
                    skip -= 1;
                }
            }
        }
    }
    if *zeros > 0 {
        for z in &ZIG[k.min(to + 1)..=to] {
            if co[*z as usize] != 0 {
                better(r, &mut co[*z as usize])?;
            }
        }
        *zeros -= 1;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Aceeași poză (roșu, verde, albastru și alb, în patru sferturi) în patru feluri de fișier.
    #[test]
    fn four_kinds_of_files() {
        for (name, b) in [("base", &include_bytes!("../tests/base.jpg")[..]), ("prog", include_bytes!("../tests/prog.jpg")), ("full", include_bytes!("../tests/full.jpg")), ("png", include_bytes!("../tests/four.png"))] {
            let p = decode(b).expect(name);
            for (x, y, want) in [(0.2, 0.2, [220, 30, 30]), (0.7, 0.2, [30, 200, 40]), (0.2, 0.7, [30, 40, 220]), (0.7, 0.7, [250, 250, 250])] {
                let c = p.mean(x, y, x + 0.1, y + 0.1);
                assert!((0..3).all(|i| (c[i] - want[i] as f32).abs() < 14.0), "{name} {x} {y}: {c:?} în loc de {want:?}");
            }
        }
    }

    #[test]
    fn broken_files_are_refused_or_cut() {
        let b = include_bytes!("../tests/prog.jpg");
        for n in 0..b.len() {
            let _ = decode(&b[..n]);
        }
        let mut r = crate::bbs::art::Rng(5);
        for _ in 0..3000 {
            let mut c = b.to_vec();
            for _ in 0..4 {
                let i = r.below(c.len());
                c[i] = r.next() as u8;
            }
            let _ = decode(&c);
        }
    }
}
