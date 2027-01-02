//! Capturile de ecran ale jocurilor: câte un dosar de titlu, cu numele jocului și ora în numele fișierului.

use crate::{model::*, write_atomic};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub const MAX: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct Shot {
    pub file: String,
    pub at: u64,
    pub size: u64,
}

pub fn good_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Un nume de captură, fără nicio cale în el.
pub fn good_file(f: &str) -> bool {
    f.len() <= 200 && f.ends_with(".png") && !f.starts_with('.') && !f.chars().any(|c| c.is_control() || "/\\:*?\"<>|".contains(c))
}

pub fn dir(home: &Path, id: &str) -> Result<PathBuf> {
    if good_id(id) { Ok(home.join("capturi").join(id)) } else { err("bad_args", id) }
}

fn file(home: &Path, id: &str, f: &str) -> Result<PathBuf> {
    if good_file(f) { Ok(dir(home, id)?.join(f)) } else { err("bad_args", f) }
}

/// Cele mai noi întâi.
pub fn list(home: &Path, id: &str) -> Result<Vec<Shot>> {
    let mut v: Vec<Shot> = std::fs::read_dir(dir(home, id)?)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let (f, m) = (e.file_name().to_string_lossy().into_owned(), e.metadata().ok()?);
            let at = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
            (m.is_file() && good_file(&f)).then_some(Shot { file: f, at, size: m.len() })
        })
        .collect();
    v.sort_by(|a, b| (b.at, &b.file).cmp(&(a.at, &a.file)));
    Ok(v)
}

pub fn get(home: &Path, id: &str, f: &str) -> Result<Vec<u8>> {
    std::fs::read(file(home, id, f)?).or_else(|_| err("not_found", f))
}

pub fn is_png(b: &[u8]) -> bool {
    b.len() > 60 && b.len() <= MAX && b.starts_with(b"\x89PNG\r\n\x1a\n")
}

/// `when` este ora locală, „2027-01-02 14.33.05”. Întoarce numele fișierului.
pub fn put(home: &Path, id: &str, name: &str, when: &str, png: &[u8]) -> Result<String> {
    if !is_png(png) || when.len() > 30 || !when.bytes().all(|b| b.is_ascii_digit() || b"-. ".contains(&b)) {
        return err("bad_args", "shot");
    }
    let plain: String = name.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).take(60).collect();
    let plain = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let base = format!("{} {when}", plain.trim_matches('.'));
    for n in 1..100 {
        let f = if n == 1 { format!("{}.png", base.trim()) } else { format!("{} ({n}).png", base.trim()) };
        let p = file(home, id, &f)?;
        if !p.exists() {
            write_atomic(&p, png)?;
            return Ok(f);
        }
    }
    err("io", base)
}

pub fn drop(home: &Path, id: &str, f: &str) -> Result<()> {
    let p = file(home, id, f)?;
    std::fs::remove_file(&p)?;
    // Dosarul rămas gol pleacă și el.
    let _ = p.parent().map(std::fs::remove_dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shots_stay_in_their_folder() {
        let t = tempfile::tempdir().unwrap();
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[7; 80]].concat();
        let a = put(t.path(), "00ff", "Ce/joc: \"bun\"?", "2027-01-02 14.33.05", &png).unwrap();
        let b = put(t.path(), "00ff", "Ce/joc: \"bun\"?", "2027-01-02 14.33.05", &png).unwrap();
        assert_eq!((a.as_str(), b.as_str()), ("Ce joc bun 2027-01-02 14.33.05.png", "Ce joc bun 2027-01-02 14.33.05 (2).png"));
        assert_eq!(list(t.path(), "00ff").unwrap().len(), 2);
        assert_eq!(get(t.path(), "00ff", &a).unwrap(), png);
        assert!(put(t.path(), "../x", "a", "2027", &png).is_err() && put(t.path(), "00ff", "a", "..\\..", &png).is_err() && put(t.path(), "00ff", "a", "2027", b"MZ").is_err());
        for f in ["../00ff/a.png", "..\\a.png", "C:a.png", "a.exe", ".png"] {
            assert!(get(t.path(), "00ff", f).is_err() && drop(t.path(), "00ff", f).is_err(), "{f}");
        }
        drop(t.path(), "00ff", &a).unwrap();
        drop(t.path(), "00ff", &b).unwrap();
        assert!(!t.path().join("capturi/00ff").exists() && list(t.path(), "00ff").unwrap().is_empty());
    }
}
