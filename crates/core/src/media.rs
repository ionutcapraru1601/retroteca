//! Recunoaște imaginile de casetă, dischetă și cartuș după extensie și conținut.

use crate::model::{err, Error, Result, Section};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub struct Media {
    pub section: Section,
    /// Modelul cerut de format; titlul cunoscut sau etichetele îl pot schimba.
    pub model: &'static str,
    /// Formatul impune modelul (de exemplu `.nex`).
    pub fixed: bool,
}

pub fn ext(p: &Path) -> String {
    p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn stem(p: &Path) -> String {
    p.file_stem().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Jocul de Commander X16 cu fișierele lui, pentru emulatorul din interfață. Fiecare fișier:
/// lungimea numelui (u16), numele, mărimea (u32), conținutul. Primul este programul.
pub fn x16_pack(p: &Path) -> Result<Vec<u8>> {
    const MOST: usize = 32 << 20;
    let program = |n: &str| matches!(ext(Path::new(n)).as_str(), "prg" | "crt");
    let mut v: Vec<(String, Vec<u8>)> = vec![];
    if ext(p) == "zip" {
        let mut z = zip::ZipArchive::new(File::open(p)?).map_err(|e| Error { code: "bad_archive".into(), detail: e.to_string() })?;
        let mut left = MOST as u64;
        for i in 0..z.len().min(2000) {
            let Ok(f) = z.by_index(i) else { continue };
            let Some(n) = f.enclosed_name().filter(|_| f.is_file()).map(|n| n.to_string_lossy().replace('\\', "/")) else { continue };
            let mut b = vec![];
            f.take(left + 1).read_to_end(&mut b)?;
            left = left.checked_sub(b.len() as u64).map_or_else(|| err("too_big", p.display()), Ok)?;
            v.push((n, b));
        }
    } else {
        v.push((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), std::fs::read(p)?));
        // Fișierele de lângă program sunt ale lui numai dacă dosarul nu este o colecție.
        let (root, mut dirs, mut rest, mut size) = (p.parent().unwrap_or(Path::new(".")), vec![p.parent().unwrap_or(Path::new(".")).to_path_buf()], vec![], 0u64);
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d)?.flatten().map(|e| e.path()) {
                if e.is_dir() {
                    dirs.push(e);
                } else if e != p {
                    size += e.metadata().map_or(0, |m| m.len());
                    rest.push(e);
                }
            }
            if rest.len() > 300 || size > MOST as u64 || dirs.len() > 100 {
                break;
            }
        }
        let own = rest.len() <= 300 && size <= MOST as u64 && dirs.is_empty() && !rest.iter().any(|f| f.parent() == Some(root) && program(&f.to_string_lossy()));
        for f in rest.iter().filter(|_| own) {
            v.push((f.strip_prefix(root).unwrap_or(f).to_string_lossy().replace('\\', "/"), std::fs::read(f)?));
        }
    }
    // Programul din rădăcină merge înaintea celor din subdosare.
    let first = v.iter().enumerate().filter(|(_, f)| program(&f.0)).min_by_key(|(_, f)| f.0.matches('/').count()).map(|x| x.0);
    let Some(first) = first else { return err("no_program", p.display()) };
    v.swap(0, first);
    let mut out = vec![];
    for (n, b) in v.iter().filter(|f| f.0.len() < 65536) {
        out.extend((n.len() as u16).to_le_bytes());
        out.extend(n.as_bytes());
        out.extend((b.len() as u32).to_le_bytes());
        out.extend(b);
    }
    Ok(out)
}

pub fn is_music(e: &str) -> bool {
    matches!(e, "sid" | "mus" | "str" | "wds" | "psid")
}

pub fn could_be_media(e: &str) -> bool {
    matches!(
        e,
        "tap" | "tzx" | "z80" | "sna" | "szx" | "nex" | "trd" | "scl" | "dsk" | "d64" | "g64" | "d71" | "d81" | "t64" | "prg" | "p00" | "crt" | "zip"
    )
}

/// Ordinea de preferință când același titlu există în mai multe formate.
pub fn rank(e: &str) -> u8 {
    match e {
        "crt" | "nex" => 0,
        "d64" | "tzx" => 1,
        "g64" | "tap" => 2,
        "d81" | "d71" | "dsk" | "z80" => 3,
        "prg" | "p00" | "sna" | "szx" => 4,
        "t64" | "trd" | "scl" => 5,
        _ => 6,
    }
}

const ZX: fn(&'static str, bool) -> Option<Media> = |m, f| Some(Media { section: Section::Spectrum, model: m, fixed: f });
const CBM: fn(&'static str, bool) -> Option<Media> = |m, f| Some(Media { section: Section::Commodore, model: m, fixed: f });

/// `head` = primii octeți ai fișierului, `len` = lungimea totală.
pub fn classify(e: &str, head: &[u8], len: u64) -> Option<Media> {
    match e {
        "tzx" => head.starts_with(b"ZXTape!").then(|| ZX("zx48", false)).flatten(),
        "tap" => {
            if head.starts_with(b"C64-TAPE-RAW") {
                CBM("c64", false)
            } else if head.len() > 3 && head[0] == 0x13 && head[1] == 0 && head[2] == 0 {
                ZX("zx48", false)
            } else {
                None
            }
        }
        "z80" => {
            if head.len() < 35 {
                return None;
            }
            // PC != 0 înseamnă versiunea 1, numai 48K.
            if head[6] != 0 || head[7] != 0 {
                return ZX("zx48", true);
            }
            let v2 = head[30] == 23;
            match head[34] {
                0 | 1 => ZX("zx48", true),
                3 if !v2 => ZX("zx48", true),
                7 | 8 => ZX("zxplus3", true),
                9 | 10 => ZX("zxpentagon", true),
                12 => ZX("zxplus2", true),
                _ => ZX("zx128", true),
            }
        }
        "sna" => match len {
            49179 => ZX("zx48", true),
            131103 | 147487 => ZX("zx128", true),
            _ => None,
        },
        "szx" => head.starts_with(b"ZXST").then(|| ZX(if head.get(6).copied().unwrap_or(1) <= 1 { "zx48" } else { "zx128" }, true)).flatten(),
        "nex" => head.starts_with(b"Next").then(|| ZX("zxnext", true)).flatten(),
        "trd" | "scl" => ZX("zxpentagon", true),
        "dsk" => (head.starts_with(b"MV - CPC") || head.starts_with(b"EXTENDED CPC")).then(|| ZX("zxplus3", true)).flatten(),
        "d64" => (174_000..=210_000).contains(&len).then(|| CBM("c64", false)).flatten(),
        "g64" => head.starts_with(b"GCR-1541").then(|| CBM("c64", false)).flatten(),
        "d71" | "d81" => CBM("c64", false),
        "t64" => head.starts_with(b"C64").then(|| CBM("c64", false)).flatten(),
        "p00" => head.starts_with(b"C64File").then(|| CBM("c64", false)).flatten(),
        "prg" => (len > 2).then(|| CBM("c64", false)).flatten(),
        "crt" => {
            if head.starts_with(b"C64 CARTRIDGE") {
                CBM("c64", false)
            } else if head.starts_with(b"C128 CARTRIDGE") {
                CBM("c128", true)
            } else if head.starts_with(b"VIC20 CARTRIDGE") {
                CBM("vic20", true)
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn read_head(p: &Path, n: usize) -> std::io::Result<(Vec<u8>, u64)> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let mut buf = Vec::with_capacity(n);
    f.by_ref().take(n as u64).read_to_end(&mut buf)?;
    Ok((buf, len))
}

/// Clasifică un fișier; pentru `.zip` se uită la prima imagine din arhivă.
pub fn inspect(p: &Path) -> Option<Media> {
    let e = ext(p);
    if e == "zip" {
        let entries = zip_images(p).ok()?;
        let mut z = zip::ZipArchive::new(File::open(p).ok()?).ok()?;
        for name in entries {
            let mut f = z.by_name(&name).ok()?;
            let len = f.size();
            let mut head = vec![];
            f.by_ref().take(64).read_to_end(&mut head).ok()?;
            if let Some(m) = classify(&ext(Path::new(&name)), &head, len) {
                return Some(m);
            }
        }
        return None;
    }
    // Extensiile care nu au nevoie de conținut nu ating discul.
    let (head, len) = match e.as_str() {
        "trd" | "scl" | "d71" | "d81" => (vec![], 0),
        _ => read_head(p, 64).ok()?,
    };
    classify(&e, &head, len)
}

pub fn zip_images(p: &Path) -> std::io::Result<Vec<String>> {
    let mut z = zip::ZipArchive::new(File::open(p)?).map_err(std::io::Error::other)?;
    let mut v = vec![];
    for i in 0..z.len().min(400) {
        let f = z.by_index_raw(i).map_err(std::io::Error::other)?;
        let Ok(name) = f.name() else { continue };
        let e = ext(Path::new(name.as_ref()));
        if e != "zip" && could_be_media(&e) {
            v.push(name.into_owned());
        }
    }
    v.sort_by_key(|n| (rank(&ext(Path::new(n))), n.to_lowercase()));
    Ok(v)
}

/// Emulatoarele primesc mereu un fișier simplu: din arhive se extrage în `cache`.
pub fn unpack(p: &Path, cache: &Path) -> std::io::Result<Vec<PathBuf>> {
    if ext(p) != "zip" {
        return Ok(vec![p.to_path_buf()]);
    }
    let names = zip_images(p)?;
    let Some(best) = names.first().map(|n| rank(&ext(Path::new(n)))) else {
        return Err(std::io::Error::other("arhiva nu conține o imagine cunoscută"));
    };
    std::fs::create_dir_all(cache)?;
    let mut z = zip::ZipArchive::new(File::open(p)?).map_err(std::io::Error::other)?;
    let mut out = vec![];
    for n in names.iter().filter(|n| rank(&ext(Path::new(n))) == best) {
        // Numai numele de fișier: o arhivă nu poate scrie în afara dosarului de cache.
        let Some(base) = Path::new(n).file_name() else { continue };
        let dst = cache.join(base);
        let mut src = z.by_name(n).map_err(std::io::Error::other)?;
        if !dst.exists() || dst.metadata()?.len() != src.size() {
            std::io::copy(&mut src, &mut File::create(&dst)?)?;
        }
        out.push(dst);
    }
    Ok(out)
}

/// Primul program dintr-o arhivă de casetă T64, ca PRG.
/// Conținutul unei imagini, în forma citită de emulatoarele din browser.
pub fn for_player(src: &Path, cache: &Path) -> Result<(String, Vec<u8>)> {
    let list = unpack(src, cache)?;
    let Some(f) = list.first() else { return err("bad_archive", stem(src)) };
    if f.metadata()?.len() > 64 * 1024 * 1024 {
        return err("too_big", stem(f));
    }
    let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // Nucleul C64 citește PRG, nu arhive de casetă.
    Ok(match ext(f).as_str() {
        "t64" => (format!("{}.prg", stem(f)), t64_first_prg(f)?),
        "p00" => {
            let b = std::fs::read(f)?;
            (format!("{}.prg", stem(f)), b.get(26..).unwrap_or_default().to_vec())
        }
        _ => (name, std::fs::read(f)?),
    })
}

pub fn t64_first_prg(p: &Path) -> std::io::Result<Vec<u8>> {
    let mut f = File::open(p)?;
    let len = f.metadata()?.len();
    let mut h = [0u8; 96];
    f.read_exact(&mut h)?;
    let e = &h[64..96];
    let start = u16::from_le_bytes([e[2], e[3]]);
    let end = u16::from_le_bytes([e[4], e[5]]);
    let off = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as u64;
    if off < 96 || off >= len {
        return Err(std::io::Error::other("T64 fără program"));
    }
    f.seek(SeekFrom::Start(off))?;
    // Multe T64 au adresa finală greșită (0xC3C6), deci lungimea reală e cea din fișier.
    let declared = end.wrapping_sub(start) as u64;
    let n = if declared == 0 { len - off } else { declared.min(len - off) };
    let mut out = start.to_le_bytes().to_vec();
    f.take(n).read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn x16_games_travel_with_their_files() {
        let names = |b: &[u8]| {
            let (mut at, mut v) = (0, vec![]);
            while at < b.len() {
                let n = u16::from_le_bytes([b[at], b[at + 1]]) as usize;
                let l = u32::from_le_bytes(b[at + 2 + n..at + 6 + n].try_into().unwrap()) as usize;
                v.push(String::from_utf8(b[at + 2..at + 2 + n].to_vec()).unwrap());
                at += 6 + n + l;
            }
            v
        };
        let d = tempfile::tempdir().unwrap();
        let g = d.path().join("JOC.PRG");
        std::fs::create_dir(d.path().join("DATE")).unwrap();
        std::fs::write(&g, [1, 8]).unwrap();
        std::fs::write(d.path().join("DATE/HARTA.BIN"), [9; 5]).unwrap();
        assert_eq!(names(&x16_pack(&g).unwrap()), ["JOC.PRG", "DATE/HARTA.BIN"]);
        // Într-o colecție cu mai multe programe, fiecare merge singur.
        std::fs::write(d.path().join("ALT.PRG"), [1, 8]).unwrap();
        assert_eq!(names(&x16_pack(&g).unwrap()), ["JOC.PRG"]);
    }

    #[test]
    fn tap_is_told_apart() {
        assert_eq!(classify("tap", b"C64-TAPE-RAW\x01", 9000).unwrap().section, Section::Commodore);
        assert_eq!(classify("tap", &[0x13, 0, 0, 0, b'M'], 9000).unwrap().section, Section::Spectrum);
        assert!(classify("tap", b"altceva", 9000).is_none());
    }

    #[test]
    fn snapshots_pick_the_model() {
        assert_eq!(classify("sna", &[0; 30], 49179).unwrap().model, "zx48");
        assert_eq!(classify("sna", &[0; 30], 131103).unwrap().model, "zx128");
        assert!(classify("sna", b"MV - SNA", 65792).is_none());
        let mut z = [0u8; 40];
        z[30] = 54;
        z[34] = 4;
        assert_eq!(classify("z80", &z, 1).unwrap().model, "zx128");
        assert_eq!(classify("nex", b"NextV1.2", 1).unwrap().model, "zxnext");
    }
}
