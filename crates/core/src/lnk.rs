//! Scurtăturile Windows: .lnk din meniul Start și .pif pentru programele DOS.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Link {
    pub target: String,
    pub dir: String,
    pub args: String,
}

fn u16_at(d: &[u8], o: usize) -> Option<usize> {
    Some(u16::from_le_bytes([*d.get(o)?, *d.get(o + 1)?]) as usize)
}
fn u32_at(d: &[u8], o: usize) -> Option<usize> {
    d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}
fn zstr(d: &[u8], o: usize) -> Option<String> {
    let b = d.get(o..)?;
    Some(b[..b.iter().position(|c| *c == 0)?].iter().map(|c| *c as char).collect())
}

pub fn parse(d: &[u8]) -> Option<Link> {
    if d.get(..4)? != [0x4C, 0, 0, 0] {
        return pif(d);
    }
    let flags = u32_at(d, 20)?;
    let mut o = 76;
    let mut l = Link::default();
    if flags & 1 != 0 {
        let n = u16_at(d, o)?;
        l.target = id_list(d.get(o + 2..o + 2 + n)?);
        o += 2 + n;
    }
    if flags & 2 != 0 {
        let n = u32_at(d, o)?;
        // Volum local: LocalBasePath. Altfel rămâne calea din lista de elemente.
        if u32_at(d, o + 8)? & 1 != 0 {
            l.target = zstr(d, o + u32_at(d, o + 16)?)?;
        }
        o += n;
    }
    // Nume, cale relativă, dosar, argumente, pictogramă: fiecare numai dacă există.
    for bit in [4, 8, 16, 32] {
        if flags & bit == 0 {
            continue;
        }
        let n = u16_at(d, o)?;
        o += 2;
        let s: String = if flags & 0x80 != 0 {
            let b = d.get(o..o + n * 2)?;
            o += n * 2;
            String::from_utf16_lossy(&b.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
        } else {
            let b = d.get(o..o + n)?;
            o += n;
            b.iter().map(|c| *c as char).collect()
        };
        match bit {
            16 => l.dir = s,
            32 => l.args = s,
            _ => {}
        }
    }
    (l.target.len() > 3).then_some(l)
}

/// „My Computer” → disc → dosare → fișier, cu numele scurte pe care le scriu instalatoarele vechi.
fn id_list(d: &[u8]) -> String {
    let (mut o, mut out) = (0, String::new());
    while let Some(n) = u16_at(d, o).filter(|n| *n >= 3) {
        let Some(i) = d.get(o + 2..o + n) else { break };
        o += n;
        match i[0] & 0x70 {
            0x20 => out = zstr(i, 1).unwrap_or_default(),
            0x30 if i.len() > 12 => {
                // Numele lung, apoi, dacă există, cel scurt.
                let long = if i[0] & 4 != 0 { String::from_utf16_lossy(&i[12..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>()) } else { zstr(i, 12).unwrap_or_default() };
                if !out.is_empty() && !out.ends_with('\\') {
                    out.push('\\');
                }
                out += &long;
            }
            _ => {}
        }
    }
    out
}

fn pif(d: &[u8]) -> Option<Link> {
    if d.len() < 0x171 {
        return None;
    }
    let l = Link { target: zstr(d, 0x24)?, dir: zstr(d, 0x65)?, args: zstr(d, 0xA5).unwrap_or_default() };
    (l.target.len() > 3 && l.target.is_ascii() && l.target.contains('.')).then_some(l)
}

/// Programul de pe acest calculator spre care duce o scurtătură.
pub fn target(p: &Path) -> Option<PathBuf> {
    parse(&std::fs::read(p).ok()?).map(|l| PathBuf::from(l.target))
}
