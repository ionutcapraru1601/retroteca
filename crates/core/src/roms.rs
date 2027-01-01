//! ROM-urile Commodore 64 aduse de utilizator. Retroteca pleacă la drum cu Open ROMs; programele în BASIC
//! și dischetele au nevoie de cele originale, pe care le pune fiecare, din colecția lui.

use crate::media::ext;
use crate::model::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Pachetul pentru emulator: BASIC, litere, KERNAL și unitatea 1541 (de două ori, cum o vede procesorul ei).
/// Aceeași ordine ca în scripts/c64rom.mjs. O parte care lipsește are numai zerouri.
const PARTS: [(&str, usize, usize); 4] = [("basic", 0, 8192), ("chargen", 8192, 4096), ("kernal", 12288, 8192), ("dos", 20480, 32768)];
const SIZE: usize = 53248;

/// Cele mai răspândite ROM-uri; sunt alese înaintea altor variante găsite în același dosar.
const KNOWN: [&str; 3] = [
    "89878cea0a268734696de11c4bae593eaaa506465d2029d619c0e0cbccdfa62d",
    "fd0d53b8480e86163ac98998976c72cc58d5dd8eb824ed7b829774e74213b420",
    "83c60d47047d7beab8e5b7bf6f67f80daa088b7a6a27de0d7e016f6484042721",
];

#[derive(Default, Clone)]
struct Found {
    parts: [Option<(bool, Vec<u8>)>; 4],
    /// Unitatea 1541 în două jumătăți de câte 8 KB.
    halves: [Option<Vec<u8>>; 2],
}

fn drive(b: &[u8]) -> bool {
    b.len() == 16384 && b[0x3ffc..0x3ffe] == [0xa0, 0xea]
}

impl Found {
    fn put(&mut self, i: usize, b: Vec<u8>) {
        let known = KNOWN.contains(&format!("{:x}", Sha256::digest(&b)).as_str());
        if self.parts[i].as_ref().is_none_or(|(k, _)| known && !k) {
            self.parts[i] = Some((known, b));
        }
    }

    /// Recunoaște un ROM după conținut, nu după nume.
    fn look(&mut self, b: &[u8]) {
        // Unele copii au în față doi octeți cu adresa de încărcare.
        let b = if b.len() % 4096 == 2 { &b[2..] } else { b };
        match b.len() {
            4096 if b.starts_with(&[0x3c, 0x66, 0x6e, 0x6e, 0x60, 0x62, 0x3c, 0x00]) => self.put(1, b.to_vec()),
            8192 if b[4..12] == *b"CBMBASIC" => self.put(0, b.to_vec()),
            8192 if b[8186..] == [0x43, 0xfe, 0xe2, 0xfc, 0x48, 0xff] => self.put(2, b.to_vec()),
            8192 if b[0x1ffc..0x1ffe] == [0xa0, 0xea] => self.halves[1] = Some(b.to_vec()),
            8192 if b[0] == 0x97 && b[8186..] == [0x20, 0xc8, 0xd4, 0xa1, 0x99, 0x85] => self.halves[0] = Some(b.to_vec()),
            16384 if drive(b) => self.put(3, [b, b].concat()),
            // BASIC și KERNAL într-un singur cip, ca la ultimele C64.
            16384 => b.chunks(8192).for_each(|h| self.look(h)),
            32768 if drive(&b[..16384]) && drive(&b[16384..]) => self.put(3, b.to_vec()),
            _ => {}
        }
    }

    fn zip(&mut self, p: &Path) -> Option<()> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(p).ok()?).ok()?;
        for i in 0..z.len().min(5000) {
            let Ok(mut f) = z.by_index(i) else { continue };
            if f.size() <= 32770 {
                let mut b = vec![];
                if f.by_ref().take(32770).read_to_end(&mut b).is_ok() {
                    self.look(&b);
                }
            }
        }
        Some(())
    }

    fn walk(&mut self, p: &Path, deep: usize, left: &mut usize) {
        if p.is_dir() {
            let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
            v.sort();
            for f in v {
                if *left == 0 || (deep == 0 && f.is_dir()) {
                    continue;
                }
                *left -= 1;
                self.walk(&f, deep.saturating_sub(1), left);
            }
        } else if ext(p) == "zip" {
            self.zip(p);
        } else if std::fs::metadata(p).is_ok_and(|m| (4096..=32770).contains(&m.len())) {
            if let Ok(b) = std::fs::read(p) {
                self.look(&b);
            }
        }
    }
}

/// Caută ROM-urile într-un fișier, într-o arhivă zip sau într-un dosar, cu subdosarele lui.
fn find(p: &Path) -> Found {
    let mut f = Found::default();
    f.walk(p, 4, &mut 20_000);
    if let (None, [Some(a), Some(b)]) = (&f.parts[3], &f.halves) {
        let b = [&a[..], b].concat();
        f.put(3, [&b[..], &b].concat());
    }
    f
}

fn file(home: &Path) -> PathBuf {
    home.join("roms").join("c64.rom")
}

fn part(pack: &[u8], i: usize) -> bool {
    let (_, at, n) = PARTS[i];
    pack[at..at + n].iter().any(|b| *b != 0)
}

/// Pachetul gata de emulator. BASIC și KERNAL merg numai împreună: unul original lângă unul liber nu pornește.
fn usable(mut pack: Vec<u8>) -> Vec<u8> {
    if part(&pack, 0) != part(&pack, 2) {
        for i in [0, 2] {
            let (_, at, n) = PARTS[i];
            pack[at..at + n].fill(0);
        }
    }
    if pack.iter().all(|b| *b == 0) { vec![] } else { pack }
}

fn saved(home: &Path) -> Vec<u8> {
    std::fs::read(file(home)).ok().filter(|b| b.len() == SIZE).unwrap_or_else(|| vec![0; SIZE])
}

/// Ce are utilizatorul: {"basic": true, …}.
pub fn status(home: &Path) -> Value {
    let b = saved(home);
    Value::Object(PARTS.iter().enumerate().map(|(i, p)| (p.0.to_string(), part(&b, i).into())).collect())
}

/// Ce primește emulatorul; gol = rămân ROM-urile libere.
pub fn pack(home: &Path) -> Vec<u8> {
    usable(saved(home))
}

/// Pentru server: ROM-urile dintr-un dosar al lui.
pub fn from_folder(p: &Path) -> Vec<u8> {
    let mut b = vec![0; SIZE];
    fill(&mut b, find(p));
    usable(b)
}

fn fill(pack: &mut [u8], f: Found) -> usize {
    let mut n = 0;
    for (i, x) in f.parts.into_iter().enumerate() {
        if let Some((_, b)) = x {
            pack[PARTS[i].1..PARTS[i].1 + b.len()].copy_from_slice(&b);
            n += 1;
        }
    }
    n
}

/// Păstrează o copie a ROM-urilor găsite; cele de dinainte rămân, dacă nu a venit altceva în loc.
pub fn add(home: &Path, from: &Path) -> Result<Value> {
    if !from.exists() {
        return err("file_missing", from.display());
    }
    let mut b = saved(home);
    if fill(&mut b, find(from)) == 0 {
        return err("no_roms", "");
    }
    crate::write_atomic(&file(home), &b)?;
    Ok(status(home))
}

pub fn forget(home: &Path) -> Result<Value> {
    match std::fs::remove_file(file(home)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(status(home)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    // ROM-uri de probă, cu semnele după care sunt recunoscute și umplute cu altceva.
    fn basic(x: u8) -> Vec<u8> {
        let mut b = vec![x; 8192];
        b[4..12].copy_from_slice(b"CBMBASIC");
        b
    }
    fn kernal(x: u8) -> Vec<u8> {
        let mut b = vec![x; 8192];
        b[8186..].copy_from_slice(&[0x43, 0xfe, 0xe2, 0xfc, 0x48, 0xff]);
        b
    }
    fn dos(x: u8) -> Vec<u8> {
        let mut b = vec![x; 16384];
        b[0] = 0x97;
        b[8186..8192].copy_from_slice(&[0x20, 0xc8, 0xd4, 0xa1, 0x99, 0x85]);
        b[0x3ffc..0x3ffe].copy_from_slice(&[0xa0, 0xea]);
        b
    }

    #[test]
    fn finds_roms_by_content() {
        let (home, from) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (h, f) = (home.path(), from.path());
        assert!(pack(h).is_empty());
        assert_eq!(add(h, f).unwrap_err().code, "no_roms");
        // BASIC singur este ținut minte, dar emulatorul îl primește abia împreună cu KERNAL.
        std::fs::create_dir_all(f.join("C64/vechi")).unwrap();
        std::fs::write(f.join("C64/vechi/un nume oarecare.dat"), basic(1)).unwrap();
        std::fs::write(f.join("C64/altceva.bin"), vec![7; 8192]).unwrap();
        let s = add(h, f).unwrap();
        assert!(s["basic"] == true && s["kernal"] == false && s["dos"] == false);
        assert!(pack(h).is_empty());
        // KERNAL vine dintr-o arhivă, iar unitatea 1541 din două fișiere.
        let z = f.join("rom.zip");
        let mut w = zip::ZipWriter::new(std::fs::File::create(&z).unwrap());
        w.start_file("dosar/kernal.rom", zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(&kernal(2)).unwrap();
        w.finish().unwrap();
        assert_eq!(add(h, &z).unwrap()["kernal"], true);
        let d = f.join("1541");
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("c000.bin"), &dos(3)[..8192]).unwrap();
        std::fs::write(d.join("e000.bin"), &dos(3)[8192..]).unwrap();
        assert_eq!(add(h, &d).unwrap()["dos"], true);
        let p = pack(h);
        assert_eq!(p.len(), SIZE);
        assert_eq!(p[..8192], basic(1));
        assert!(p[8192..12288].iter().all(|b| *b == 0));
        assert_eq!(p[12288..20480], kernal(2));
        assert_eq!(p[20480..36864], dos(3));
        assert_eq!(p[36864..], dos(3));
        // Serverul citește direct din dosar.
        assert_eq!(from_folder(f), p);
        assert_eq!(forget(h).unwrap()["basic"], false);
        assert!(pack(h).is_empty() && forget(h).is_ok());
    }

    #[test]
    fn reads_combined_and_prefixed_dumps() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("16k.bin"), t.path().join("cu adresa.prg"));
        std::fs::write(&a, [basic(1), kernal(2)].concat()).unwrap();
        std::fs::write(&b, [vec![0, 0xa0], basic(5)].concat()).unwrap();
        assert_eq!(from_folder(&a)[..20480], [basic(1), vec![0; 4096], kernal(2)].concat());
        let h = t.path().join("casa");
        assert_eq!(add(&h, &b).unwrap()["basic"], true);
        assert_eq!(saved(&h)[..8192], basic(5));
        // ROM-ul unui 1571 are 32 KB, dar nu este pentru 1541.
        let mut x = vec![9; 32768];
        x[0x7ffc..0x7ffe].copy_from_slice(&[0xa0, 0xea]);
        let c = t.path().join("1571.bin");
        std::fs::write(&c, x).unwrap();
        assert_eq!(add(&h, &c).unwrap_err().code, "no_roms");
    }
}
