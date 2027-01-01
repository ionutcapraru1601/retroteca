//! Salvările din jocurile de Spectrum și C64: câte un fișier de joc, scris de interfață (ui/saves.js).
//! Fișierul începe cu „RTSV” și ora la care a fost făcut; restul este gzip.

use crate::{model::*, write_atomic};
use std::path::{Path, PathBuf};

pub const MAX: usize = 1024 * 1024;

/// Ora salvării, dacă fișierul chiar este o salvare.
pub fn stamp(b: &[u8]) -> Option<u64> {
    (b.len() > 18 && b.len() <= MAX && b.starts_with(b"RTSV") && b[8..10] == [0x1f, 0x8b]).then(|| u32::from_le_bytes([b[4], b[5], b[6], b[7]]) as u64)
}

pub fn good_key(k: &str) -> bool {
    k.len() == 32 && k.bytes().all(|b| b.is_ascii_hexdigit())
}

fn file(home: &Path, key: &str) -> Result<PathBuf> {
    if good_key(key) { Ok(home.join("saves").join(format!("{key}.sav"))) } else { err("bad_args", key) }
}

pub fn get(home: &Path, key: &str) -> Result<Option<Vec<u8>>> {
    Ok(std::fs::read(file(home, key)?).ok().filter(|b| stamp(b).is_some()))
}

pub fn put(home: &Path, key: &str, b: &[u8]) -> Result<()> {
    if stamp(b).is_none() {
        return err("bad_args", "save");
    }
    write_atomic(&file(home, key)?, b)
}
