//! PC: profilurile de mașini, analiza executabilelor și importul unui dosar.

use crate::{media, model::*, names, profiles};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// O mașină de epocă. `cycles` este viteza echivalentă în DOSBox.
#[derive(Debug, Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub cpu: &'static str,
    pub mhz: u32,
    pub cycles: u32,
    pub ram: u32,
    /// Perioada, pentru culoarea din interfață (0–5).
    pub era: u8,
}

pub const PRESETS: &[Preset] = &[
    Preset { id: "286-12", cpu: "Intel 286", mhz: 12, cycles: 1510, ram: 1, era: 0 },
    Preset { id: "386sx-16", cpu: "Intel 386 SX", mhz: 16, cycles: 2500, ram: 2, era: 1 },
    Preset { id: "386dx-33", cpu: "Intel 386 DX", mhz: 33, cycles: 6075, ram: 4, era: 1 },
    Preset { id: "386dx-40", cpu: "AMD 386 DX", mhz: 40, cycles: 7400, ram: 4, era: 1 },
    Preset { id: "486dx-33", cpu: "Intel 486 DX", mhz: 33, cycles: 12010, ram: 8, era: 2 },
    Preset { id: "486dx2-66", cpu: "Intel 486 DX2", mhz: 66, cycles: 23880, ram: 8, era: 2 },
    Preset { id: "486dx4-100", cpu: "Intel 486 DX4", mhz: 100, cycles: 33445, ram: 16, era: 2 },
    Preset { id: "p75", cpu: "Intel Pentium", mhz: 75, cycles: 43500, ram: 16, era: 3 },
    Preset { id: "p100", cpu: "Intel Pentium", mhz: 100, cycles: 60000, ram: 16, era: 3 },
    Preset { id: "p133", cpu: "Intel Pentium", mhz: 133, cycles: 80000, ram: 32, era: 3 },
    Preset { id: "p166mmx", cpu: "Intel Pentium MMX", mhz: 166, cycles: 97240, ram: 32, era: 3 },
    Preset { id: "p200mmx", cpu: "Intel Pentium MMX", mhz: 200, cycles: 118000, ram: 64, era: 3 },
    Preset { id: "p2-300", cpu: "Intel Pentium II", mhz: 300, cycles: 200000, ram: 128, era: 4 },
    Preset { id: "p2-450", cpu: "Intel Pentium II", mhz: 450, cycles: 300000, ram: 128, era: 4 },
    Preset { id: "p3-600", cpu: "Intel Pentium III", mhz: 600, cycles: 400000, ram: 256, era: 4 },
    Preset { id: "p3-1000", cpu: "Intel Pentium III", mhz: 1000, cycles: 500000, ram: 256, era: 4 },
    Preset { id: "p4-1600", cpu: "Intel Pentium 4", mhz: 1600, cycles: 500000, ram: 512, era: 5 },
    Preset { id: "p4-2400", cpu: "Intel Pentium 4", mhz: 2400, cycles: 500000, ram: 512, era: 5 },
];

pub fn preset(id: &str) -> &'static Preset {
    PRESETS.iter().find(|p| p.id == id).unwrap_or(&PRESETS[5])
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExeKind {
    Dos,
    /// Extensor pe 32 de biți (DOS/4GW): cere cel puțin un 386.
    Dos32,
    Win16,
    Win32,
}

#[derive(Debug, Clone, Copy)]
pub struct ExeInfo {
    pub kind: ExeKind,
    pub year: Option<u16>,
}

pub fn exe_info(p: &Path) -> Option<ExeInfo> {
    let (head, _) = media::read_head(p, 1 << 16).ok()?;
    exe_head(&media::ext(p), &head, mtime_year(p))
}

/// Felul programului după primii octeți; `year` este anul fișierului.
pub fn exe_head(ext: &str, h: &[u8], year: Option<u16>) -> Option<ExeInfo> {
    if matches!(ext, "com" | "bat") {
        return Some(ExeInfo { kind: ExeKind::Dos, year });
    }
    if !(h.starts_with(b"MZ") || h.starts_with(b"ZM")) || h.len() < 28 {
        return None;
    }
    let off = h.get(60..64).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).filter(|o| *o >= 64).unwrap_or(usize::MAX);
    let sig = h.get(off..off.saturating_add(12)).unwrap_or_default();
    let kind = match sig.get(..2) {
        Some(b"PE") => {
            let y = unix_year(u32::from_le_bytes([sig[8], sig[9], sig[10], sig[11]]) as u64);
            return Some(ExeInfo { kind: ExeKind::Win32, year: (1993..=2012).contains(&y).then_some(y).or(year) });
        }
        Some(b"NE") => ExeKind::Win16,
        Some(b"LE" | b"LX") => ExeKind::Dos32,
        _ => ExeKind::Dos,
    };
    Some(ExeInfo { kind, year })
}

fn unix_year(secs: u64) -> u16 {
    (1970.0 + secs as f64 / 31_556_952.0) as u16
}

fn mtime_year(p: &Path) -> Option<u16> {
    let t = p.metadata().ok()?.modified().ok()?;
    let y = unix_year(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs());
    (1980..=2005).contains(&y).then_some(y)
}

pub const NOT_MAIN: &[&str] = &[
    "setup", "install", "instal", "uninst", "unins", "uninstall", "config", "setsound", "sndsetup", "setmain", "readme", "register", "order", "dos4gw", "dos32a",
    "cwsdpmi", "pmodew", "vesa", "univbe", "uvconfig", "loadpats", "patch", "update", "autorun", "dxsetup", "directx", "editor", "help", "catalog", "vendor",
    "fixsave", "drvspace", "regedit", "ipxsetup", "sersetup", "modem", "smartdrv", "unzip", "pkunzip", "crash", "redist", "vcredist",
];

pub fn walk(dir: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        if out.len() > 6000 {
            return;
        }
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() && depth > 0 {
            walk(&e.path(), depth - 1, out);
        } else if t.is_file() {
            out.push(e.path());
        }
    }
}

pub fn is_program(p: &Path) -> bool {
    matches!(media::ext(p).as_str(), "exe" | "com" | "bat")
}

/// Programele din dosar, cel mai probabil primul.
pub fn programs(dir: &Path, prefer: &[String]) -> Vec<PathBuf> {
    let mut files = vec![];
    walk(dir, 2, &mut files);
    let folder = names::key(&dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).replace(' ', "");
    let mut v: Vec<(i64, PathBuf)> = files
        .into_iter()
        .filter(|p| is_program(p))
        .map(|p| {
            let s = media::stem(&p).to_lowercase();
            let file = p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
            let depth = p.strip_prefix(dir).map(|r| r.components().count()).unwrap_or(1) as i64;
            let size = p.metadata().map(|m| m.len()).unwrap_or(0) as i64;
            let mut score = (size / 20_000).min(40) - depth * 12;
            if let Some(i) = prefer.iter().position(|x| *x == file) {
                score += 1000 - i as i64;
            }
            if NOT_MAIN.iter().any(|n| s.starts_with(n)) {
                score -= 300;
            }
            if s.len() >= 2 && (folder == s || folder.starts_with(&s) || s.starts_with(&folder)) {
                score += 80;
            }
            if matches!(s.as_str(), "play" | "start" | "run" | "go" | "game" | "main") {
                score += 60;
            }
            (score, p)
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    v.into_iter().map(|x| x.1).collect()
}

pub fn guess_machine(info: ExeInfo) -> (&'static str, &'static str) {
    let y = info.year.unwrap_or(match info.kind {
        ExeKind::Dos => 1991,
        ExeKind::Dos32 | ExeKind::Win16 => 1994,
        ExeKind::Win32 => 1998,
    });
    match info.kind {
        ExeKind::Dos if y <= 1988 => ("286-12", "dos"),
        ExeKind::Dos if y <= 1991 => ("386dx-33", "dos"),
        ExeKind::Dos if y <= 1993 => ("486dx-33", "dos"),
        ExeKind::Dos | ExeKind::Dos32 if y <= 1995 => ("486dx2-66", "dos"),
        ExeKind::Dos | ExeKind::Dos32 => ("p133", "dos"),
        ExeKind::Win16 => ("486dx2-66", "win31"),
        ExeKind::Win32 if y <= 1997 => ("p133", "win95"),
        ExeKind::Win32 if y <= 2000 => ("p2-450", "win98"),
        ExeKind::Win32 => ("p4-1600", "winxp"),
    }
}

/// Opțiunile mașinii cerute de un titlu cunoscut.
pub fn profile_opts(p: &profiles::PcProfile) -> Opts {
    [("os", p.os.clone()), ("ram", p.ram.to_string()), ("snd", p.snd.clone()), ("vid", p.vid.clone())].into_iter().map(|(k, v)| (k.to_string(), v)).collect()
}

/// Construiește un titlu dintr-un dosar sau dintr-un program. `None` dacă nu există nimic de pornit.
pub fn title_from(path: &Path, hint: Kind) -> Option<Title> {
    let (dir, chosen) = if path.is_dir() { (path.to_path_buf(), None) } else { (path.parent()?.to_path_buf(), Some(path.to_path_buf())) };
    let mut files = vec![];
    walk(&dir, 1, &mut files);
    let lower: Vec<String> = files.iter().filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().to_lowercase()).collect();
    let folder = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let parsed = names::parse(&folder);
    let prof = profiles::find_pc(&parsed.title, &lower).or_else(|| chosen.as_ref().and_then(|c| profiles::find_pc(&media::stem(c), &[])));
    let exe = chosen.or_else(|| programs(&dir, prof.map(|p| p.x.as_slice()).unwrap_or(&[])).into_iter().next())?;
    let info = exe_info(&exe).unwrap_or(ExeInfo { kind: ExeKind::Dos, year: None });

    let mut opts: Opts = BTreeMap::new();
    let (name, year, kind, machine);
    if let Some(p) = prof {
        (name, year, kind, machine) = (p.n.clone(), Some(p.y), p.k, p.p.clone());
        opts.extend(profile_opts(p));
        // Ediția găsită poate fi alta decât cea din profil: executabilul decide sistemul.
        let real = match info.kind {
            ExeKind::Dos | ExeKind::Dos32 => "dos",
            ExeKind::Win16 => "win31",
            ExeKind::Win32 if matches!(p.os.as_str(), "dos" | "win31") => "win95",
            ExeKind::Win32 => p.os.as_str(),
        };
        opts.insert("os".into(), real.into());
    } else {
        let (m, os) = guess_machine(info);
        let t = if folder.is_empty() { names::parse(&media::stem(&exe)) } else { parsed };
        (name, year, kind, machine) = (t.title, t.year.or(info.year), hint, m.to_string());
        let y = year.unwrap_or(1994);
        opts.insert("os".into(), os.into());
        opts.insert("ram".into(), preset(m).ram.to_string());
        opts.insert("snd".into(), if y <= 1988 { "adlib" } else { "sb16" }.into());
        opts.insert("vid".into(), if os == "dos" { "vga" } else { "svga" }.into());
    }
    let rel = exe.strip_prefix(&dir).unwrap_or(&exe).to_string_lossy().replace('\\', "/");
    let p = dir.to_string_lossy().into_owned();
    Some(Title {
        id: hash_id(&format!("pc|{}|{}", p.to_lowercase(), if path.is_dir() { "" } else { rel.as_str() })),
        name,
        year,
        section: Section::Pc,
        kind,
        path: p,
        exe: Some(rel),
        media: files.iter().filter(|f| matches!(media::ext(f).as_str(), "iso" | "cue")).map(|f| f.to_string_lossy().into_owned()).collect(),
        extra: vec![],
        alts: vec![],
        machine,
        opts,
        engine: None,
        cover: None,
        root: None,
        edited: false,
        added: now(),
        played: 0,
        plays: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(sig: &[u8]) -> Vec<u8> {
        let mut v = vec![0u8; 64];
        v[..2].copy_from_slice(b"MZ");
        v[60] = 64;
        v.extend_from_slice(sig);
        v.resize(200, 0);
        v
    }

    #[test]
    fn exe_kinds() {
        let d = tempfile::tempdir().unwrap();
        for (sig, want) in [(&b"NE"[..], ExeKind::Win16), (b"LE", ExeKind::Dos32), (b"xx", ExeKind::Dos), (b"PE\0\0\x4c\x01\x01\x00\x00\x00\x00\x38", ExeKind::Win32)] {
            let p = d.path().join("a.exe");
            std::fs::write(&p, exe(sig)).unwrap();
            let i = exe_info(&p).unwrap();
            assert_eq!(i.kind, want);
            if want == ExeKind::Win32 {
                assert_eq!(i.year, Some(1999));
            }
        }
    }

    #[test]
    fn main_program_beats_setup() {
        let d = tempfile::tempdir().unwrap();
        let g = d.path().join("MYGAME");
        std::fs::create_dir(&g).unwrap();
        std::fs::write(g.join("SETUP.EXE"), vec![0; 900_000]).unwrap();
        std::fs::write(g.join("MYGAME.EXE"), vec![0; 40_000]).unwrap();
        assert!(programs(&g, &[])[0].ends_with("MYGAME.EXE"));
        assert!(programs(&g, &["setup.exe".into()])[0].ends_with("SETUP.EXE"));
    }
}
