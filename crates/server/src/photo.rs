//! Pozele de pe site, micșorate cât un ecran de BBS. Dintr-un JPEG se citește numai
//! media fiecărui pătrat de 8 × 8 pixeli: atât încape pe ecran, deci restul se sare.

pub struct Photo {
    pub w: usize,
    pub h: usize,
    pub d: Vec<[u8; 3]>,
}

/// Peste această mărime (în pixeli) o poză este refuzată.
const MAX: usize = 40_000_000;
/// Lățimea păstrată: un ecran are 80 de coloane a câte două puncte.
const KEEP: usize = 200;

pub fn decode(b: &[u8]) -> Option<Photo> {
    if b.starts_with(&[0xFF, 0xD8]) { jpeg(b) } else { png(b) }.map(|p| p.shrink(KEEP))
}

impl Photo {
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
        Photo { w, h, d }
    }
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
    Some(Photo { w, h, d: d.collect() })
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
    dc: Vec<i32>,
    pred: i32,
}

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
        if s > 15 {
            return None;
        }
        let v = self.take(s)?;
        Some(if s > 0 && v < 1 << (s - 1) { v - (1 << s) + 1 } else { v })
    }
}

fn jpeg(b: &[u8]) -> Option<Photo> {
    let word = |i: usize| Some((*b.get(i)? as usize) << 8 | *b.get(i + 1)? as usize);
    let (mut w, mut h, mut every, mut rgb) = (0, 0, 0, false);
    let (mut dc, mut ac, mut quant) = (vec![Huff::default(); 4], vec![Huff::default(); 4], [1i32; 4]);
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
                    *quant.get_mut((t & 15) as usize)? = if wide { (*r.first()? as i32) << 8 | *r.get(1)? as i32 } else { *r.first()? as i32 };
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
                    p.dc = vec![0; p.w * p.tall];
                }
            }
            // Celelalte feluri de compresie nu se întâlnesc pe web.
            0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return None,
            0xDD => every = (*s.first()? as usize) << 8 | *s.get(1)? as usize,
            0xEE if s.starts_with(b"Adobe") => rgb = s.get(11) == Some(&0),
            0xDA => {
                let n = *s.first()? as usize;
                let (from, to, shift) = (*s.get(1 + 2 * n)?, *s.get(2 + 2 * n)?, *s.get(3 + 2 * n)?);
                if from == 0 {
                    let list: Vec<(usize, usize, usize)> = s[1..1 + 2 * n].chunks(2).map(|c| Some((parts.iter().position(|p| p.id == c[0])?, (c[1] >> 4 & 3) as usize, (c[1] & 3) as usize))).collect::<Option<_>>()?;
                    let mut r = Bits { b, at: i, acc: 0, n: 0 };
                    scan(&mut r, &mut parts, &list, (w, h), (&dc, &ac), (to > 0, shift >> 4 > 0, shift & 15), every);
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
    let (ow, oh) = (w.div_ceil(8).max(1), h.div_ceil(8).max(1));
    let level = |p: &Part, x: usize, y: usize| {
        let (x, y) = ((x * p.h / hm).min(p.w - 1), (y * p.v / vm).min(p.tall - 1));
        p.dc[y * p.w + x] as f32 * quant[p.q] as f32 / 8.0
    };
    let d = (0..ow * oh).map(|i| {
        let (x, y) = (i % ow, i / ow);
        let v: Vec<f32> = parts.iter().map(|p| level(p, x, y)).collect();
        let c = match v[..] {
            [y, cb, cr] if !rgb => [y + 1.402 * cr, y - 0.344 * cb - 0.714 * cr, y + 1.772 * cb],
            [r, g, b] => [r, g, b],
            _ => [v[0]; 3],
        };
        c.map(|v| (v + 128.0).clamp(0.0, 255.0) as u8)
    });
    Some(Photo { w: ow, h: oh, d: d.collect() })
}

/// Citește o trecere. O poză ruptă la mijloc se vede până unde a ajuns.
fn scan(r: &mut Bits, parts: &mut [Part], list: &[(usize, usize, usize)], (w, h): (usize, usize), (dc, ac): (&[Huff], &[Huff]), (full, fine, shift): (bool, bool, u8), every: usize) -> Option<()> {
    let (hm, vm) = (parts.iter().map(|p| p.h).max()?, parts.iter().map(|p| p.v).max()?);
    parts.iter_mut().for_each(|p| p.pred = 0);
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
        }
        for &(c, d, a) in list {
            let (bw, bh) = if alone { (1, 1) } else { (parts[c].h, parts[c].v) };
            for k in 0..bw * bh {
                let p = &mut parts[c];
                let at = (m / mw * bh + k / bw) * p.w + m % mw * bw + k % bw;
                if fine {
                    *p.dc.get_mut(at)? |= r.bit()? << shift;
                    continue;
                }
                p.pred += r.diff(&dc[d])?;
                *p.dc.get_mut(at)? = p.pred << shift;
                let mut n = 1;
                while full && n < 64 {
                    let s = r.code(&ac[a])?;
                    match (s >> 4, s & 15) {
                        (15, 0) => n += 16,
                        (_, 0) => break,
                        (z, s) => {
                            r.take(s)?;
                            n += z as usize + 1;
                        }
                    }
                }
            }
        }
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
