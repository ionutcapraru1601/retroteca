//! Citește conținutul unui CD (ISO 9660, cu sau fără Joliet; și imagini brute cu .cue), fără să îl monteze.

use crate::{media, model::*};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

pub struct Iso {
    f: File,
    sector: u64,
    skip: u64,
    root: (u32, u32),
    joliet: bool,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct Item {
    /// Calea cu `/`, față de rădăcină.
    pub path: String,
    pub size: u64,
    pub year: Option<u16>,
    at: u32,
}

/// Fișierul de date al unui `.cue`.
pub fn cue_data(p: &Path) -> Option<PathBuf> {
    let t = String::from_utf8_lossy(&std::fs::read(p).ok()?).into_owned();
    let l = t.lines().find(|l| l.trim_start().to_uppercase().starts_with("FILE"))?;
    let name = if l.contains('"') { l.split('"').nth(1)?.to_string() } else { l.split_whitespace().nth(1)?.to_string() };
    Some(p.parent()?.join(name))
}

impl Iso {
    pub fn open(p: &Path) -> Result<Iso> {
        let data = if media::ext(p) == "cue" { cue_data(p).map_or_else(|| err("bad_disc", p.display()), Ok)? } else { p.to_path_buf() };
        let mut f = File::open(&data)?;
        let mut id = [0u8; 5];
        for (sector, skip) in [(2048u64, 0u64), (2352, 16), (2352, 24)] {
            if f.seek(SeekFrom::Start(16 * sector + skip + 1)).is_ok() && f.read_exact(&mut id).is_ok() && &id == b"CD001" {
                let mut i = Iso { f, sector, skip, root: (0, 0), joliet: false, label: String::new() };
                for n in 16..32 {
                    let d = i.read_at(n, 2048)?;
                    match d[0] {
                        1 if i.root.0 == 0 => {
                            i.root = (le32(&d, 158), le32(&d, 166));
                            i.label = String::from_utf8_lossy(&d[40..72]).trim().to_string();
                        }
                        // Joliet are numele lungi, așa cum le vede Windows 95.
                        2 if matches!(&d[88..91], b"%/@" | b"%/C" | b"%/E") => {
                            i.root = (le32(&d, 158), le32(&d, 166));
                            i.joliet = true;
                        }
                        255 => break,
                        _ => {}
                    }
                }
                return Ok(i);
            }
        }
        err("bad_disc", p.display())
    }

    fn read_at(&mut self, lba: u32, len: usize) -> Result<Vec<u8>> {
        let mut out = vec![0u8; len];
        for (n, c) in out.chunks_mut(2048).enumerate() {
            self.f.seek(SeekFrom::Start((lba as u64 + n as u64) * self.sector + self.skip))?;
            self.f.read_exact(c)?;
        }
        Ok(out)
    }

    /// Fișierele până la adâncimea dată (0 = numai rădăcina).
    pub fn files(&mut self, depth: u8) -> Vec<Item> {
        let mut out = vec![];
        let root = self.root;
        let _ = self.walk(root, "", depth, &mut out);
        out
    }

    fn walk(&mut self, (lba, len): (u32, u32), base: &str, depth: u8, out: &mut Vec<Item>) -> Result<()> {
        let d = self.read_at(lba, (len as usize).min(4 << 20))?;
        let mut o = 0;
        while o < d.len() && out.len() < 20_000 {
            let n = d[o] as usize;
            if n < 34 || o + n > d.len() {
                // Înregistrările nu trec peste sfârșitul sectorului.
                o = (o / 2048 + 1) * 2048;
                continue;
            }
            let r = &d[o..o + n];
            o += n;
            let raw = &r[33..(33 + r[32] as usize).min(n)];
            if raw.len() <= 1 && raw.first().is_none_or(|b| *b < 2) {
                continue;
            }
            let name = if self.joliet { String::from_utf16_lossy(&raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8_lossy(raw).into_owned() };
            let name = name.split(';').next().unwrap_or_default().trim_end_matches('.').to_string();
            if name.is_empty() || name.contains(['/', '\\']) || name == ".." {
                continue;
            }
            let (at, size) = (le32(r, 2), le32(r, 10));
            if r[25] & 2 != 0 {
                if depth > 0 {
                    let _ = self.walk((at, size), &format!("{base}{name}/"), depth - 1, out);
                }
            } else {
                let y = 1900 + r[18] as u16;
                out.push(Item { path: format!("{base}{name}"), size: size as u64, year: (1980..=2012).contains(&y).then_some(y), at });
            }
        }
        Ok(())
    }

    /// Copiază tot discul într-un dosar. Fișierele deja copiate rămân.
    pub fn copy_out(&mut self, to: &Path) -> Result<()> {
        std::fs::create_dir_all(to)?;
        for i in self.files(16) {
            // „:” ar deschide pe Windows un flux ascuns, nu un fișier.
            if i.path.contains(':') || i.path.split('/').any(|p| p == "..") {
                continue;
            }
            let dst = to.join(&i.path);
            if dst.metadata().is_ok_and(|m| m.len() == i.size) {
                continue;
            }
            if let Some(d) = dst.parent() {
                std::fs::create_dir_all(d)?;
            }
            let mut f = std::io::BufWriter::new(File::create(&dst)?);
            let (mut at, mut left) = (i.at, i.size);
            while left > 0 {
                let n = left.min(1 << 20);
                std::io::Write::write_all(&mut f, &self.read_at(at, n as usize)?)?;
                (at, left) = (at + (n / 2048) as u32, left - n);
            }
            std::io::Write::flush(&mut f)?;
        }
        Ok(())
    }

    pub fn head(&mut self, i: &Item, n: usize) -> Vec<u8> {
        self.read_at(i.at, n.min(i.size as usize)).unwrap_or_default()
    }
}

fn le32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Un CD minim: fișiere numai în rădăcină.
    pub fn image(files: &[(&str, &[u8])]) -> Vec<u8> {
        let rec = |name: &[u8], at: u32, size: u32, dir: bool| {
            let n = (33 + name.len()).next_multiple_of(2);
            let mut r = vec![0u8; n];
            r[0] = n as u8;
            r[2..6].copy_from_slice(&at.to_le_bytes());
            r[10..14].copy_from_slice(&size.to_le_bytes());
            r[18] = 95;
            r[25] = if dir { 2 } else { 0 };
            r[32] = name.len() as u8;
            r[33..33 + name.len()].copy_from_slice(name);
            r
        };
        let mut dir = [rec(&[0], 18, 2048, true), rec(&[1], 18, 2048, true)].concat();
        let (mut body, mut at) = (vec![], 19u32);
        for (n, d) in files {
            dir.extend(rec(format!("{n};1").as_bytes(), at, d.len() as u32, false));
            let mut d = d.to_vec();
            d.resize(d.len().next_multiple_of(2048).max(2048), 0);
            at += (d.len() / 2048) as u32;
            body.extend(d);
        }
        dir.resize(2048, 0);
        let mut pvd = vec![0u8; 2048];
        pvd[0] = 1;
        pvd[1..6].copy_from_slice(b"CD001");
        pvd[40..72].copy_from_slice(format!("{:<32}", "JOCUL_MEU").as_bytes());
        pvd[156..190].copy_from_slice(&rec(&[0], 18, 2048, true));
        let mut end = vec![0u8; 2048];
        end[0] = 255;
        end[1..6].copy_from_slice(b"CD001");
        [vec![0; 16 * 2048], pvd, end, dir, body].concat()
    }

    #[test]
    fn plain_and_raw_discs() {
        let t = tempfile::tempdir().unwrap();
        let iso = image(&[("INSTALL.EXE", b"MZ123"), ("AUTORUN.INF", b"[autorun]\r\nopen=setup.exe\r\n")]);
        let p = t.path().join("a.iso");
        std::fs::write(&p, &iso).unwrap();
        // Aceeași imagine, cu sectoare brute de 2352 de octeți și fișier .cue.
        let raw: Vec<u8> = iso.chunks(2048).flat_map(|s| [vec![0; 16], s.to_vec(), vec![0; 288]].concat()).collect();
        std::fs::write(t.path().join("Joc mare.bin"), raw).unwrap();
        let c = t.path().join("a.cue");
        std::fs::write(&c, "FILE \"Joc mare.bin\" BINARY\n  TRACK 01 MODE1/2352\n").unwrap();
        for p in [p, c] {
            let mut i = Iso::open(&p).unwrap();
            let f = i.files(2);
            assert_eq!((i.label.as_str(), f.len(), f[0].path.as_str(), f[0].year), ("JOCUL_MEU", 2, "INSTALL.EXE", Some(1995)));
            assert_eq!(i.head(&f[0], 4096), b"MZ123");
        }
    }
}
