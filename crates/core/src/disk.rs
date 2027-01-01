//! Discul unei mașini virtuale, citit și scris direct: imagine brută sau VHD, cu o partiție FAT.
//! Se folosește numai pe mașinile din dosarul aplicației și numai când emulatorul este oprit.

use crate::model::*;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;

/// VHD dinamic: blocurile există în fișier numai după prima scriere.
struct Blocks {
    bat_at: u64,
    bat: Vec<u32>,
    size: u64,
    /// Lungimea hărții de sectoare din fața fiecărui bloc.
    map: u64,
    footer: [u8; 512],
    end: u64,
}

pub struct Disk {
    f: File,
    start: u64,
    len: u64,
    pos: u64,
    vhd: Option<Blocks>,
}

fn be32(b: &[u8], o: usize) -> u32 {
    u32::from_be_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}
fn be64(b: &[u8], o: usize) -> u64 {
    (be32(b, o) as u64) << 32 | be32(b, o + 4) as u64
}

impl Disk {
    /// Deschide prima partiție FAT. Fără `write`, fișierul nu poate fi schimbat.
    pub fn open(p: &Path, write: bool) -> Result<Disk> {
        let f = OpenOptions::new().read(true).write(write).open(p)?;
        let size = f.metadata()?.len();
        let mut d = Disk { f, start: 0, len: size, pos: 0, vhd: None };
        let mut foot = [0u8; 512];
        if size > 1024 {
            d.f.seek(SeekFrom::Start(size - 512))?;
            d.f.read_exact(&mut foot)?;
        }
        if &foot[..8] == b"conectix" {
            d.len = be64(&foot, 48);
            match be32(&foot, 60) {
                2 => {}
                3 => {
                    let mut h = [0u8; 1024];
                    d.f.seek(SeekFrom::Start(be64(&foot, 16)))?;
                    d.f.read_exact(&mut h)?;
                    let (bat_at, n, bs) = (be64(&h, 16), be32(&h, 28) as usize, be32(&h, 32) as u64);
                    if &h[..8] != b"cxsparse" || bs < 512 || !bs.is_power_of_two() || n > 1 << 24 {
                        return err("bad_disk", p.display());
                    }
                    let mut raw = vec![0u8; n * 4];
                    d.f.seek(SeekFrom::Start(bat_at))?;
                    d.f.read_exact(&mut raw)?;
                    let bat = raw.chunks(4).map(|c| be32(c, 0)).collect();
                    d.vhd = Some(Blocks { bat_at, bat, size: bs, map: (bs / 512).div_ceil(8).div_ceil(512) * 512, footer: foot, end: size - 512 });
                }
                // Discurile diferențiale depind de alt fișier.
                _ => return err("bad_disk", p.display()),
            }
        }
        let mut mbr = [0u8; 512];
        d.read_exact(&mut mbr)?;
        let part = mbr[446..510].chunks(16).find(|e| matches!(e[4], 1 | 4 | 6 | 0x0B | 0x0C | 0x0E));
        match part {
            Some(e) if mbr[510..] == [0x55, 0xAA] => {
                d.start = u32::from_le_bytes([e[8], e[9], e[10], e[11]]) as u64 * 512;
                d.len = d.len.saturating_sub(d.start);
                d.pos = 0;
                Ok(d)
            }
            _ => err("no_fat", p.display()),
        }
    }

    /// Locul din fișier al poziției `at` și câți octeți urmează în același bloc.
    fn place(&mut self, at: u64, alloc: bool) -> io::Result<(Option<u64>, u64)> {
        let Some(v) = &mut self.vhd else { return Ok((Some(at), u64::MAX)) };
        let (i, off) = ((at / v.size) as usize, at % v.size);
        let left = v.size - off;
        let Some(&b) = v.bat.get(i) else { return Err(io::ErrorKind::UnexpectedEof.into()) };
        if b != u32::MAX {
            return Ok((Some(b as u64 * 512 + v.map + off), left));
        }
        if !alloc {
            return Ok((None, left));
        }
        // Bloc nou la sfârșit: harta plină, datele zero, apoi din nou subsolul.
        let at = v.end;
        self.f.seek(SeekFrom::Start(at))?;
        self.f.write_all(&vec![0xFF; v.map as usize])?;
        self.f.write_all(&vec![0; v.size as usize])?;
        self.f.write_all(&v.footer)?;
        v.end = at + v.map + v.size;
        v.bat[i] = (at / 512) as u32;
        self.f.seek(SeekFrom::Start(v.bat_at + i as u64 * 4))?;
        self.f.write_all(&v.bat[i].to_be_bytes())?;
        Ok((Some(at + v.map + off), left))
    }
}

impl Read for Disk {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let n = (b.len() as u64).min(self.len.saturating_sub(self.pos));
        if n == 0 {
            return Ok(0);
        }
        let (at, left) = self.place(self.start + self.pos, false)?;
        let n = n.min(left) as usize;
        let n = match at {
            Some(at) => {
                self.f.seek(SeekFrom::Start(at))?;
                self.f.read(&mut b[..n])?
            }
            None => {
                b[..n].fill(0);
                n
            }
        };
        self.pos += n as u64;
        Ok(n)
    }
}

impl Write for Disk {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = (b.len() as u64).min(self.len.saturating_sub(self.pos));
        if n == 0 {
            return Ok(0);
        }
        let (at, left) = self.place(self.start + self.pos, true)?;
        let n = n.min(left) as usize;
        self.f.seek(SeekFrom::Start(at.unwrap_or_default()))?;
        let n = self.f.write(&b[..n])?;
        self.pos += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.f.flush()
    }
}

impl Seek for Disk {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        let n = match p {
            SeekFrom::Start(n) => n as i64,
            SeekFrom::Current(n) => self.pos as i64 + n,
            SeekFrom::End(n) => self.len as i64 + n,
        };
        if n < 0 {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.pos = n as u64;
        Ok(self.pos)
    }
}

// Citirile FAT sunt de câțiva octeți; memoria-tampon le face de zeci de ori mai rapide.
type Fs = fatfs::FileSystem<fscommon::BufStream<Disk>>;

pub struct Fat(Fs);

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    /// Calea lungă, cu `/`, fără litera discului.
    pub path: String,
    /// Aceeași cale în 8.3, pe care o înțelege orice program.
    pub short: String,
    /// Data ultimei schimbări, așa cum este scrisă pe disc.
    pub stamp: String,
}

impl Fat {
    pub fn open(p: &Path, write: bool) -> Result<Fat> {
        let d = fscommon::BufStream::new(Disk::open(p, write)?);
        match fatfs::FileSystem::new(d, fatfs::FsOptions::new().update_accessed_date(false)) {
            Ok(f) => Ok(Fat(f)),
            Err(e) => err("no_fat", format!("{}: {e}", p.display())),
        }
    }

    /// O dischetă: sistemul de fișiere începe de la primul octet.
    pub fn floppy(p: &Path) -> Result<Fat> {
        let f = File::open(p)?;
        let len = f.metadata()?.len();
        let d = fscommon::BufStream::new(Disk { f, start: 0, len, pos: 0, vhd: None });
        match fatfs::FileSystem::new(d, fatfs::FsOptions::new().update_accessed_date(false)) {
            Ok(f) => Ok(Fat(f)),
            Err(e) => err("bad_disc", format!("{}: {e}", p.display())),
        }
    }

    /// Scoate toate fișierele în `dir`. Numele FAT nu pot conține separatori, deci nu ies din dosar.
    pub fn copy_out(&self, dir: &Path) -> Result<()> {
        fn go(d: &fatfs::Dir<'_, fscommon::BufStream<Disk>>, out: &Path, depth: u8) -> Result<()> {
            std::fs::create_dir_all(out)?;
            for e in d.iter() {
                let e = e?;
                let n = e.file_name();
                if n.starts_with('.') || n.contains(['/', '\\', ':']) {
                    continue;
                }
                if e.is_dir() {
                    if depth > 0 {
                        go(&e.to_dir(), &out.join(n), depth - 1)?;
                    }
                } else {
                    io::copy(&mut e.to_file(), &mut File::create(out.join(n))?)?;
                }
            }
            Ok(())
        }
        go(&self.0.root_dir(), dir, 8)
    }

    pub fn read(&self, path: &str) -> Option<Vec<u8>> {
        let mut v = vec![];
        self.0.root_dir().open_file(path).ok()?.take(8 << 20).read_to_end(&mut v).ok()?;
        Some(v)
    }

    pub fn write(&self, path: &str, data: &[u8]) -> Result<()> {
        let root = self.0.root_dir();
        let dirs: Vec<&str> = path.split('/').collect();
        for n in 1..dirs.len() {
            root.create_dir(&dirs[..n].join("/"))?;
        }
        let mut f = root.create_file(path)?;
        f.truncate()?;
        f.write_all(data)?;
        f.flush()?;
        Ok(())
    }

    /// Copiază un fișier de pe calculator, creând dosarele lipsă.
    pub fn copy_in(&self, from: &Path, path: &str) -> Result<()> {
        let root = self.0.root_dir();
        let dirs: Vec<&str> = path.split('/').collect();
        for n in 1..dirs.len() {
            root.create_dir(&dirs[..n].join("/"))?;
        }
        let mut f = root.create_file(path)?;
        f.truncate()?;
        io::copy(&mut io::BufReader::with_capacity(1 << 16, File::open(from)?), &mut f)?;
        f.flush()?;
        Ok(())
    }

    /// Fișierele cu extensiile date, din tot discul.
    pub fn files(&self, exts: &[&str]) -> Vec<Node> {
        let mut out = vec![];
        walk(&self.0.root_dir(), "", "", 8, exts, &mut out);
        out
    }

    /// Windows pune un semn pe disc la închiderea corectă; lipsește cât timp rulează.
    pub fn clean(&self) -> bool {
        self.0.read_status_flags().is_ok_and(|f| !f.dirty())
    }

    pub fn free(&self) -> u64 {
        self.0.stats().map(|s| s.free_clusters() as u64 * s.cluster_size() as u64).unwrap_or(0)
    }

    pub fn close(self) -> Result<()> {
        Ok(self.0.unmount()?)
    }
}

fn walk(d: &fatfs::Dir<'_, fscommon::BufStream<Disk>>, long: &str, short: &str, depth: u8, exts: &[&str], out: &mut Vec<Node>) {
    for e in d.iter().flatten() {
        let n = e.file_name();
        if n.starts_with('.') || out.len() > 50_000 {
            continue;
        }
        let (l, s) = (format!("{long}{n}"), format!("{short}{}", e.short_file_name()));
        if e.is_dir() {
            if depth > 0 {
                walk(&e.to_dir(), &format!("{l}/"), &format!("{s}/"), depth - 1, exts, out);
            }
        } else if n.rsplit_once('.').is_some_and(|(_, x)| exts.iter().any(|e| x.eq_ignore_ascii_case(e))) {
            let m = e.modified();
            let stamp = format!("{}-{}-{} {}:{}:{}", m.date.year, m.date.month, m.date.day, m.time.hour, m.time.min, m.time.sec);
            out.push(Node { path: l, short: s, stamp });
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// O imagine cu MBR și o partiție FAT16; `dynamic` o pune într-un VHD gol, cu blocuri de 4096.
    pub fn image(p: &Path, dynamic: bool) {
        let size = 20u64 << 20;
        if dynamic {
            let n = size.div_ceil(4096) as usize;
            let mut foot = [0u8; 512];
            foot[..8].copy_from_slice(b"conectix");
            foot[16..24].copy_from_slice(&512u64.to_be_bytes());
            foot[48..56].copy_from_slice(&size.to_be_bytes());
            foot[60..64].copy_from_slice(&3u32.to_be_bytes());
            let mut h = [0u8; 1024];
            h[..8].copy_from_slice(b"cxsparse");
            h[16..24].copy_from_slice(&1536u64.to_be_bytes());
            h[28..32].copy_from_slice(&(n as u32).to_be_bytes());
            h[32..36].copy_from_slice(&4096u32.to_be_bytes());
            let mut v = [&foot[..], &h].concat();
            v.resize(1536 + (n * 4).div_ceil(512) * 512, 0xFF);
            v.extend(foot);
            std::fs::write(p, v).unwrap();
        } else {
            File::create(p).unwrap().set_len(size).unwrap();
        }
        let f = OpenOptions::new().read(true).write(true).open(p).unwrap();
        let vhd = dynamic.then(|| {
            let b = std::fs::read(p).unwrap();
            Blocks { bat_at: 1536, bat: vec![u32::MAX; size.div_ceil(4096) as usize], size: 4096, map: 512, footer: b[..512].try_into().unwrap(), end: b.len() as u64 - 512 }
        });
        let mut d = Disk { f, start: 0, len: size, pos: 0, vhd };
        let mut mbr = [0u8; 512];
        mbr[450] = 6;
        mbr[454..458].copy_from_slice(&63u32.to_le_bytes());
        mbr[510..].copy_from_slice(&[0x55, 0xAA]);
        d.write_all(&mbr).unwrap();
        (d.start, d.len, d.pos) = (63 * 512, size - 63 * 512, 0);
        fatfs::format_volume(&mut d, fatfs::FormatVolumeOptions::new()).unwrap();
    }

    #[test]
    fn reads_and_writes_both_kinds() {
        let t = tempfile::tempdir().unwrap();
        for dynamic in [false, true] {
            let p = t.path().join(if dynamic { "a.vhd" } else { "a.img" });
            image(&p, dynamic);
            let big: Vec<u8> = (0..200_000u32).map(|i| (i * 7) as u8).collect();
            let f = Fat::open(&p, true).unwrap();
            f.write("RETRO/JOB.BAT", b"@echo off\r\n").unwrap();
            f.write("Program Files/Un joc lung.exe", &big).unwrap();
            f.close().unwrap();
            let f = Fat::open(&p, true).unwrap();
            f.write("RETRO/JOB.BAT", b"x").unwrap();
            f.close().unwrap();
            let f = Fat::open(&p, false).unwrap();
            assert_eq!(f.read("RETRO/JOB.BAT").unwrap(), b"x");
            assert!(f.read("program files/un joc lung.exe").unwrap() == big);
            let v = f.files(&["exe"]);
            assert_eq!((v.len(), v[0].path.as_str()), (1, "Program Files/Un joc lung.exe"));
            assert!(v[0].short.len() <= 21 && !v[0].short.contains(' '), "{}", v[0].short);
        }
    }
}
