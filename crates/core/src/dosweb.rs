//! Jocurile DOS rulează chiar în fereastra aplicației. Motorul primește o arhivă cu discurile
//! și întoarce la sfârșit numai fișierele schimbate.

use crate::{install::{self, Medium}, launch, media, model::*, pc};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

/// Peste atât, discurile nu mai încap în memoria motorului.
pub const LIMIT: u64 = 900 << 20;
/// Program care nu face nimic: când el rulează, jocul s-a terminat.
const FIN: &[u8] = &[0xFB, 0xF4, 0xEB, 0xFC];

#[derive(Debug, Clone)]
pub struct Bundle {
    pub conf: String,
    /// (sursa de pe calculator, locul din arhivă)
    parts: Vec<(PathBuf, String)>,
    /// Dosarele în care se scriu înapoi fișierele schimbate: (locul din arhivă, dosarul real).
    pub back: Vec<(String, PathBuf)>,
    /// Câte dischete are setul din unitatea A:.
    pub floppies: usize,
}

pub fn size(p: &Path) -> u64 {
    if p.is_file() {
        return p.metadata().map(|m| m.len()).unwrap_or(0);
    }
    let mut v = vec![];
    pc::walk(p, 16, &mut v);
    v.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum()
}

/// Proporția 4:3 o face interfața: întinsă de motor, imaginea ar pierde linii.
fn new(machine: &str, o: &Opts, mounts: Vec<String>, run: Vec<String>, parts: Vec<(PathBuf, String)>, back: Vec<(String, PathBuf)>) -> Bundle {
    let a: Vec<String> = mounts.into_iter().chain(["mount x x".into(), "cls".into()]).chain(run).chain(["x:\\fin.com".into()]).collect();
    Bundle { floppies: parts.iter().filter(|(_, at)| at.starts_with("a/")).count(), conf: launch::dosbox_conf(machine, o, false, &a).replace("aspect=true", "aspect=false"), parts, back }
}

/// Montează un CD (imagine sau dosar) ca unitatea D:.
fn cd(p: &Path, mounts: &mut Vec<String>, parts: &mut Vec<(PathBuf, String)>) {
    if p.is_dir() {
        mounts.push("mount d d -t cdrom".into());
        parts.push((p.to_path_buf(), "d".into()));
        return;
    }
    let ext = media::ext(p);
    mounts.push(format!("imgmount d d/cd.{ext} -t iso"));
    parts.push((p.to_path_buf(), format!("d/cd.{ext}")));
    if ext == "cue" {
        // Pistele numite de .cue stau lângă el, cu numele lor.
        let t = std::fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
        for l in t.lines().filter(|l| l.trim_start().to_uppercase().starts_with("FILE")) {
            let n = l.split('"').nth(1).map(str::to_string).or_else(|| l.split_whitespace().nth(1).map(str::to_string)).unwrap_or_default();
            if let (Some(d), true) = (p.parent(), !n.is_empty() && !n.contains(['/', '\\'])) {
                parts.push((d.join(&n), format!("d/{n}")));
            }
        }
    }
}

pub fn title(t: &Title) -> Result<Bundle> {
    let root = Path::new(&t.path);
    if !root.is_dir() {
        return err("file_missing", &t.path);
    }
    let Some(rel) = t.exe.as_deref() else { return err("no_program", &t.name) };
    let (mut m, mut parts) = (vec!["mount c c".to_string()], vec![(root.to_path_buf(), "c".to_string())]);
    if let Some(d) = t.media.iter().map(Path::new).find(|p| p.exists()) {
        cd(d, &mut m, &mut parts);
    }
    let run = launch::dos_run("c", root, rel, t.opts.get("args").map(String::as_str).unwrap_or_default());
    Ok(new(&t.machine, &t.opts, m, run, parts, vec![("c".into(), root.to_path_buf())]))
}

/// Instalatorul pornește cu un C: gol, care devine discul jocului.
pub fn install(root: &Path, src: &Medium, installer: &str, machine: &str, o: &Opts) -> Result<Bundle> {
    let (mut m, mut parts) = (vec!["mount c c -freesize 1000".to_string()], vec![(root.to_path_buf(), "c".to_string())]);
    let run = match src {
        // Un kit mic venea pe dischetă, iar multe instalatoare caută chiar unitatea A:.
        Medium::Dir(d) if install::dir_size(d) <= install::FLOPPY => {
            m.push("mount a a -t floppy".into());
            parts.push((d.clone(), "a".into()));
            launch::dos_run("a", d, installer, "")
        }
        Medium::Dir(d) => {
            cd(d, &mut m, &mut parts);
            launch::dos_run("d", d, installer, "")
        }
        Medium::Cd(p) => {
            cd(p, &mut m, &mut parts);
            launch::dos_run("d", Path::new(""), installer, "")
        }
        Medium::Floppies(v) => {
            let names: Vec<String> = (1..=v.len()).map(|n| format!("a/{n}.img")).collect();
            m.push(format!("imgmount a {} -t floppy", names.join(" ")));
            parts.extend(v.iter().cloned().zip(names));
            launch::dos_run("a", Path::new(""), installer, "")
        }
    };
    // Despachetarea nu are nevoie de ritmul mașinii de epocă, numai de viteză.
    let mut o = o.clone();
    o.insert("cycles".into(), pc::preset(machine).cycles.clamp(60_000, 97_000).to_string());
    Ok(new(machine, &o, m, run, parts, vec![("c".into(), root.to_path_buf())]))
}

/// Terminal liber. `exit` închide numai shell-ul dinăuntru, deci fișierele se pot salva.
pub fn session(home: &Path, machine: &str, folder: Option<&str>) -> Result<Bundle> {
    let c = home.join("dos-c");
    std::fs::create_dir_all(&c)?;
    let (mut m, mut parts, mut back) = (vec!["mount c c".to_string()], vec![(c.clone(), "c".to_string())], vec![("c".to_string(), c)]);
    if let Some(f) = folder {
        let f = PathBuf::from(f);
        if !f.is_dir() {
            return err("file_missing", f.display());
        }
        m.push("mount d d".into());
        parts.push((f.clone(), "d".into()));
        back.push(("d".into(), f));
    }
    let run = vec![if folder.is_some() { "d:" } else { "c:" }.to_string(), "z:\\command.com".into()];
    Ok(new(machine, &Opts::new(), m, run, parts, back))
}

impl Bundle {
    pub fn size(&self) -> u64 {
        self.parts.iter().map(|(p, _)| size(p)).sum()
    }

    /// Arhiva fără comprimare: fișierele sunt pe același calculator.
    pub fn zip(&self) -> Result<Vec<u8>> {
        let bad = |e: zip::result::ZipError| Error { code: "io".into(), detail: e.to_string() };
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::with_capacity(self.size() as usize + 65536)));
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        // Motorul nu creează singur dosarele: fiecare are intrarea lui, înaintea fișierelor.
        for d in std::iter::once("x").chain(self.parts.iter().map(|(_, at)| at.split('/').next().unwrap_or(at))).collect::<std::collections::BTreeSet<_>>() {
            z.add_directory(d, o).map_err(bad)?;
        }
        z.start_file("x/FIN.COM", o).map_err(bad)?;
        z.write_all(FIN)?;
        for (src, at) in &self.parts {
            if src.is_file() {
                z.start_file(at.as_str(), o).map_err(bad)?;
                std::io::copy(&mut std::fs::File::open(src)?, &mut z)?;
                continue;
            }
            let mut dirs = vec![(src.clone(), at.clone(), 0)];
            while let Some((d, at, depth)) = dirs.pop() {
                for e in std::fs::read_dir(&d)?.flatten() {
                    let (p, n) = (e.path(), format!("{at}/{}", e.file_name().to_string_lossy()));
                    if e.file_type()?.is_dir() {
                        if depth < 16 {
                            z.add_directory(n.as_str(), o).map_err(bad)?;
                            dirs.push((p, n, depth + 1));
                        }
                    } else if p.is_file() {
                        z.start_file(n.as_str(), o).map_err(bad)?;
                        std::io::copy(&mut std::fs::File::open(&p)?, &mut z)?;
                    }
                }
            }
        }
        Ok(z.finish().map_err(bad)?.into_inner())
    }

    /// Scrie înapoi fișierele schimbate. Ce iese din dosarele permise este ignorat.
    pub fn save(&self, body: &[u8]) -> Result<usize> {
        let mut z = zip::ZipArchive::new(Cursor::new(body)).map_err(|e| Error { code: "bad_archive".into(), detail: e.to_string() })?;
        let mut n = 0;
        for i in 0..z.len() {
            let mut f = z.by_index(i).map_err(|e| Error { code: "bad_archive".into(), detail: e.to_string() })?;
            let Some(rel) = f.enclosed_name() else { continue };
            let Some((dst, top)) = self.back.iter().find_map(|(at, real)| rel.strip_prefix(at).ok().filter(|r| !r.as_os_str().is_empty()).map(|r| (real.join(r), real))) else { continue };
            // O legătură simbolică din dosar nu poate duce scrierea în altă parte.
            let parent = dst.parent().unwrap_or(top);
            if f.is_dir() {
                std::fs::create_dir_all(&dst)?;
                continue;
            }
            std::fs::create_dir_all(parent)?;
            if !parent.canonicalize()?.starts_with(top.canonicalize()?) || dst.is_symlink() {
                continue;
            }
            let mut b = Vec::with_capacity(f.size() as usize);
            f.read_to_end(&mut b)?;
            if std::fs::read(&dst).is_ok_and(|old| old == b) {
                continue;
            }
            // Întâi lângă, apoi schimbate: o oprire la jumătate nu strică salvarea veche.
            let tmp = parent.join(format!("~retro{n}.tmp"));
            crate::swap_in(&tmp, &dst, &b)?;
            n += 1;
        }
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        let t = tempfile::tempdir().unwrap();
        let (c, d) = (t.path().join("joc"), t.path().join("kit"));
        std::fs::create_dir_all(c.join("DATE")).unwrap();
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(c.join("DATE/SCOR.DAT"), "vechi").unwrap();
        std::fs::write(d.join("INSTALL.EXE"), vec![0; 4 << 20]).unwrap();
        let b = install(&c, &Medium::Dir(d.clone()), "INSTALL.EXE", "486dx2-66", &Opts::new()).unwrap();
        assert!(b.conf.contains("mount d d -t cdrom\nmount x x\ncls\nd:\nINSTALL.EXE\nx:\\fin.com"), "{}", b.conf);
        let mut z = zip::ZipArchive::new(Cursor::new(b.zip().unwrap())).unwrap();
        for n in ["x/FIN.COM", "c/DATE/SCOR.DAT", "d/INSTALL.EXE"] {
            assert!(z.by_name(n).is_ok(), "{n}");
        }
        let o = zip::write::SimpleFileOptions::default();
        let mut w = zip::ZipWriter::new(Cursor::new(vec![]));
        for (n, x) in [("c/DATE/SCOR.DAT", "nou"), ("c/NOU/A.TXT", "a"), ("c/../../afara.txt", "x"), ("d/INSTALL.EXE", "stricat"), ("altul.txt", "x")] {
            w.start_file(n, o).unwrap();
            w.write_all(x.as_bytes()).unwrap();
        }
        let body = w.finish().unwrap().into_inner();
        assert_eq!(b.save(&body).unwrap(), 2);
        assert_eq!(std::fs::read_to_string(c.join("DATE/SCOR.DAT")).unwrap(), "nou");
        assert!(c.join("NOU/A.TXT").exists() && !t.path().join("afara.txt").exists());
        assert_eq!(d.join("INSTALL.EXE").metadata().unwrap().len(), 4 << 20);
    }
}
