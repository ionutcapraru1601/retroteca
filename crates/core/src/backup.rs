//! Copia de siguranță a bibliotecii: o arhivă zip cu lista titlurilor, setările, jurnalul, salvările, coperțile puse de utilizator,
//! capturile și programele din atelier. Fișierele jocurilor și ROM-urile rămân la locul lor.

use crate::{covers, diary::Diary, err, load_one, lock, media, now, pad, saves, shots, write_atomic, App, Error, Result, Settings, Title, Value};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

const MARK: &str = "retroteca.json";
const TITLES: &str = "library.json";
const SETTINGS: &str = "settings.json";
const DIARY: &str = "jurnal.json";
const PADS: &str = "gamepad.json";
const MAP: &str = "site/raft.json";
const MB: u64 = 1024 * 1024;
/// Copiile făcute singure: una pe zi, ultimele zece.
const EVERY: u64 = 20 * 3600;
const KEEP: usize = 10;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
struct Mark {
    app: String,
    v: u32,
    version: String,
    at: u64,
    /// Dosarul de date din care vine copia: căile de sub el se mută la cel de aici.
    home: String,
    titles: usize,
    notes: usize,
}

type Zip = zip::ZipArchive<std::io::BufReader<std::fs::File>>;

fn bad(e: impl ToString) -> Error {
    Error { code: "bad_backup".into(), detail: e.to_string() }
}

/// Ce are voie să scrie o copie în dosarul de date și cât de mare poate fi fiecare fișier.
fn allowed(name: &str) -> Option<u64> {
    let p = Path::new(name);
    if name.contains(['\\', ':']) || name.chars().any(char::is_control) || !p.components().all(|c| matches!(c, Component::Normal(n) if !n.to_string_lossy().starts_with('.'))) {
        return None;
    }
    let v: Vec<&str> = name.split('/').collect();
    match v.as_slice() {
        ["saves", f] => f.strip_suffix(".sav").is_some_and(saves::good_key).then_some(saves::MAX as u64),
        ["covers", f] => f.rsplit_once('.').is_some_and(|(n, e)| covers::IMAGE_EXT.contains(&e) && n.strip_suffix("-u").is_some_and(shots::good_id)).then_some(20 * MB),
        ["capturi", id, f] => (shots::good_id(id) && shots::good_file(f)).then_some(shots::MAX as u64),
        ["atelier", "spectrum" | "c64", f] => matches!(media::ext(Path::new(f)).as_str(), "bas" | "tap" | "prg").then_some(MB),
        ["site", id, f] => (id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && media::could_be_media(&media::ext(Path::new(f)))).then_some(64 * MB),
        _ => None,
    }
}

fn open(p: &Path) -> Result<(Zip, Mark)> {
    let mut z = zip::ZipArchive::new(std::io::BufReader::new(std::fs::File::open(p)?)).map_err(bad)?;
    let m: Mark = part(&mut z, MARK)?.ok_or_else(|| bad(MARK))?;
    if m.app != "Retroteca" {
        return Err(bad(MARK));
    }
    if m.v > 1 {
        return err("new_backup", &m.version);
    }
    Ok((z, m))
}

fn read(z: &mut Zip, name: &str, max: u64) -> Result<Option<Vec<u8>>> {
    let f = match z.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(e) => return Err(bad(e)),
    };
    // Mărimea scrisă în arhivă nu se crede pe cuvânt.
    let mut b = vec![];
    f.take(max + 1).read_to_end(&mut b)?;
    if b.len() as u64 > max { err("too_big", name) } else { Ok(Some(b)) }
}

fn part<T: serde::de::DeserializeOwned>(z: &mut Zip, name: &str) -> Result<Option<T>> {
    read(z, name, 64 * MB)?.map(|b| serde_json::from_slice(&b).map_err(bad)).transpose()
}

/// Numele din arhivă; cele care nu se pot citi sunt lăsate deoparte.
fn names(z: &Zip) -> Vec<String> {
    z.file_names().filter_map(|n| Some(n.ok()?.into_owned())).collect()
}

fn files(dir: &Path, at: &str, out: &mut Vec<(String, PathBuf)>) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (p, n) = (e.path(), format!("{at}/{}", e.file_name().to_string_lossy()));
        match e.file_type() {
            Ok(t) if t.is_dir() => files(&p, &n, out),
            Ok(t) if t.is_file() && allowed(&n).is_some() => out.push((n, p)),
            _ => {}
        }
    }
}

/// O cale de sub dosarul de date al copiei devine una de sub cel de aici.
fn moved(p: &str, from: &str, to: &Path) -> String {
    let same = |a: &str, b: &str| if cfg!(windows) { a.eq_ignore_ascii_case(b) } else { a == b };
    match (p.get(..from.len()), p.get(from.len()..)) {
        (Some(a), Some(rest)) if !from.is_empty() && same(a, from) && rest.starts_with(['/', '\\']) => to.join(rest.trim_start_matches(['/', '\\']).replace('\\', "/")).to_string_lossy().replace('/', std::path::MAIN_SEPARATOR_STR),
        _ => p.to_string(),
    }
}

impl App {
    fn copies(&self) -> PathBuf {
        self.home.join("copii")
    }

    /// Scrie copia întreagă; cea făcută singură nu ia și capturile.
    pub fn backup(&self, out: &Path, whole: bool) -> Result<Value> {
        let (titles, settings, diary) = {
            let (d, j) = (lock(&self.data), lock(&self.diary));
            (serde_json::to_vec(&d.titles.values().collect::<Vec<_>>())?, serde_json::to_vec_pretty(&d.settings)?, serde_json::to_vec(&*j)?)
        };
        let mark = Mark { app: "Retroteca".into(), v: 1, version: env!("CARGO_PKG_VERSION").into(), at: now(), home: self.home.to_string_lossy().into(), titles: lock(&self.data).titles.len(), notes: lock(&self.diary).notes.len() };
        let mut list = vec![];
        for d in ["saves", "covers", "atelier"].into_iter().chain(["capturi", "site"].into_iter().filter(|_| whole)) {
            files(&self.home.join(d), d, &mut list);
        }
        if let Some(d) = out.parent() {
            std::fs::create_dir_all(d)?;
        }
        // Întâi lângă, apoi schimbate: o oprire la jumătate nu strică o copie veche cu același nume.
        let tmp = out.with_extension("zip.tmp");
        let write = || -> Result<()> {
            let mut z = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?));
            let (small, raw) = (zip::write::SimpleFileOptions::default(), zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored));
            let map = whole.then(|| std::fs::read(self.home.join(MAP)).ok()).flatten();
            for (n, b) in [(MARK, Some(serde_json::to_vec_pretty(&mark)?)), (TITLES, Some(titles)), (SETTINGS, Some(settings)), (DIARY, Some(diary)), (PADS, std::fs::read(self.home.join(PADS)).ok()), (MAP, map)] {
                if let Some(b) = b {
                    z.start_file(n, small).map_err(bad)?;
                    z.write_all(&b)?;
                }
            }
            for (n, p) in &list {
                // Un fișier șters între timp lipsește și din copie.
                let Ok(mut f) = std::fs::File::open(p) else { continue };
                z.start_file(n.as_str(), if n.starts_with("atelier") { small } else { raw }).map_err(bad)?;
                std::io::copy(&mut f, &mut z)?;
            }
            let f = z.finish().map_err(bad)?.into_inner().map_err(bad)?;
            Ok(f.sync_all()?)
        };
        let done = write().and_then(|_| Ok(std::fs::rename(&tmp, out)?));
        if let Err(e) = done {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(json!({"path": out, "size": out.metadata()?.len(), "titles": mark.titles}))
    }

    /// Copiile făcute singure, cea mai nouă întâi: (ora, calea).
    fn own_copies(&self) -> Vec<(u64, PathBuf)> {
        let mut v: Vec<(u64, PathBuf)> = std::fs::read_dir(self.copies())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| Some((e.file_name().to_string_lossy().strip_prefix("copie-")?.strip_suffix(".zip")?.parse().ok()?, e.path())))
            .collect();
        v.sort_by(|a, b| b.cmp(a));
        v
    }

    fn backup_here(&self) -> Result<()> {
        self.backup(&self.copies().join(format!("copie-{}.zip", now())), false)?;
        for (_, p) in self.own_copies().into_iter().skip(KEEP) {
            std::fs::remove_file(p)?;
        }
        Ok(())
    }

    /// La pornire: o copie nouă, dacă ultima are mai mult de o zi și există ce copia.
    pub fn backup_daily(&self) -> Result<()> {
        let last = self.own_copies().first().map_or(0, |x| x.0);
        // Un ceas dat înapoi nu oprește copiile.
        if (last <= now() && now() - last < EVERY) || (lock(&self.data).titles.is_empty() && lock(&self.diary).notes.is_empty()) {
            return Ok(());
        }
        self.backup_here()
    }

    pub(crate) fn backups(&self) -> Value {
        json!(self.own_copies().into_iter().map(|(at, p)| json!({"at": at, "path": p, "size": p.metadata().map(|m| m.len()).unwrap_or(0)})).collect::<Vec<_>>())
    }

    /// Ce este într-o copie, înainte de a o pune la loc.
    pub(crate) fn backup_look(&self, p: &Path) -> Result<Value> {
        let (mut z, m) = open(p)?;
        let titles: Vec<Title> = part(&mut z, TITLES)?.unwrap_or_default();
        let diary: Diary = part(&mut z, DIARY)?.unwrap_or_default();
        let all = names(&z);
        let count = |d: &str| all.iter().filter(|n| n.starts_with(d) && allowed(n).is_some()).count();
        let here = lock(&self.data);
        Ok(json!({"at": m.at, "version": m.version, "titles": titles.len(), "new": titles.iter().filter(|t| !here.titles.contains_key(&t.id)).count(),
            "notes": diary.notes.len(), "saves": count("saves/"), "shots": count("capturi/")}))
    }

    /// `all` = lista, jurnalul și setările devin cele din copie; altfel se adaugă numai ce lipsește. Nimic de pe disc nu este șters,
    /// iar starea de acum rămâne într-o copie nouă.
    pub(crate) fn backup_restore(&self, p: &Path, all: bool) -> Result<Value> {
        self.idle()?;
        let (mut z, m) = open(p)?;
        let titles: Vec<Title> = part(&mut z, TITLES)?.ok_or_else(|| bad(TITLES))?;
        let settings: Option<Settings> = part(&mut z, SETTINGS)?;
        let diary: Diary = part(&mut z, DIARY)?.unwrap_or_default();
        let pads = part::<Value>(&mut z, PADS)?.map(|v| pad::sane(&v)).unwrap_or_default();
        let map: BTreeMap<String, Value> = part(&mut z, MAP)?.unwrap_or_default();
        self.backup_here()?;

        // Fișierele: salvările mai noi de aici nu sunt înlocuite decât la cerere.
        let names = names(&z);
        let mut n = 0;
        for name in &names {
            let Some(max) = allowed(name) else { continue };
            let to = self.home.join(name);
            let save = name.starts_with("saves/");
            if to.exists() && !save && !(all && name.starts_with("covers/")) {
                continue;
            }
            let Some(b) = read(&mut z, name, max)? else { continue };
            if save {
                let Some(at) = saves::stamp(&b) else { continue };
                if !all && std::fs::read(&to).ok().and_then(|o| saves::stamp(&o)).is_some_and(|o| o >= at) {
                    continue;
                }
            } else if name.starts_with("capturi/") && !shots::is_png(&b) {
                continue;
            }
            write_atomic(&to, &b)?;
            n += 1;
        }

        let titles: Vec<Title> = titles
            .into_iter()
            .map(|mut t| {
                let mv = |p: &str| moved(p, &m.home, &self.home);
                t.path = mv(&t.path);
                t.media = t.media.iter().map(|p| mv(p)).collect();
                t.alts = t.alts.iter().map(|p| mv(p)).collect();
                t.cover = t.cover.map(|p| mv(&p));
                t.root = t.root.map(|p| mv(&p));
                t
            })
            .filter(|t| shots::good_id(&t.id))
            .collect();
        let mut came = 0;
        {
            let (mut d, mut j) = (lock(&self.data), lock(&self.diary));
            if all {
                d.titles.clear();
                if let Some(mut s) = settings {
                    // Programele de pe alt calculator nu se află aici; rămân cele găsite deja.
                    s.engines.retain(|_, p| Path::new(p).exists());
                    s.vms.retain(|v| Path::new(&v.path).exists());
                    for (k, p) in &d.settings.engines {
                        s.engines.entry(k.clone()).or_insert_with(|| p.clone());
                    }
                    for v in &d.settings.vms {
                        if !s.vms.iter().any(|x| x.version == v.version) {
                            s.vms.push(v.clone());
                        }
                    }
                    d.settings = s;
                }
            }
            for t in titles {
                if !d.titles.contains_key(&t.id) {
                    d.titles.insert(t.id.clone(), t);
                    came += 1;
                }
            }
            if all {
                *j = diary;
            } else {
                j.join(diary, now())?;
            }
            self.save_titles(&d)?;
            self.save_settings(&d)?;
            crate::write_kept(&self.home.join(DIARY), &serde_json::to_vec(&*j)?)?;
        }
        *lock(&self.engines) = None;
        let mut mine = if all { Default::default() } else { pad::all(&self.home) };
        for (k, v) in pads {
            mine.entry(k).or_insert(v);
        }
        pad::save(&self.home, &mine)?;
        if !map.is_empty() {
            let mut mine: BTreeMap<String, Value> = load_one(&self.home.join(MAP))?.unwrap_or_default();
            for (k, v) in map {
                // Un titlu al cărui fișier nu a venit se aduce din nou de pe site.
                if v["title"].as_str().and_then(|t| self.title(t).ok()).is_some_and(|t| Path::new(&t.path).exists()) {
                    mine.entry(k).or_insert(v);
                }
            }
            write_atomic(&self.home.join(MAP), &serde_json::to_vec_pretty(&mine)?)?;
        }
        Ok(json!({"titles": came, "files": n}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(dir: &Path, games: &[&str]) -> App {
        let a = App::open(dir.join("date")).unwrap();
        for g in games {
            let p = dir.join(format!("{g}.tap"));
            std::fs::write(&p, crate::basic::build("spectrum", g, "10 PRINT 1").unwrap().0).unwrap();
            a.add(&json!({"path": p})).unwrap();
        }
        a
    }
    fn save(at: u32) -> Vec<u8> {
        [b"RTSV".as_slice(), &at.to_le_bytes(), &[0x1f, 0x8b], &[0; 20]].concat()
    }
    const KEY: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn a_library_comes_back() {
        let t = tempfile::tempdir().unwrap();
        let (one, two) = (t.path().join("unu"), t.path().join("doi"));
        std::fs::create_dir_all(&one).unwrap();
        std::fs::create_dir_all(&two).unwrap();
        let a = app(&one, &["NAVA", "LIVADA"]);
        let id = a.titles(|t| t.path.contains("NAVA"))[0].id.clone();
        lock(&a.diary).notes.entry(id.clone()).or_default().patch(&json!({"fav": true, "cheats": [{"effect": "Vieți", "code": "POKE 1,2"}]}), 100).unwrap();
        let png = [b"\x89PNG\r\n\x1a\n".as_slice(), &[7; 80]].concat();
        shots::put(&a.home, &id, "Nava", "2027-01-02 10.00.00", &png).unwrap();
        saves::put(&a.home, KEY, &save(50)).unwrap();
        pad::set(&a.home, &id, &json!({"0": "Space"})).unwrap();
        write_atomic(&a.home.join("roms/basic.bin"), b"al lui").unwrap();
        let out = t.path().join("copie.zip");
        assert_eq!(a.backup(&out, true).unwrap()["titles"], 2);
        assert!(!names(&open(&out).unwrap().0).iter().any(|n| n.starts_with("roms") || n.contains(".bak")));

        // Pe alt calculator, cu un joc și o salvare mai nouă ale lui.
        let b = app(&two, &["STELE"]);
        saves::put(&b.home, KEY, &save(90)).unwrap();
        let look = b.backup_look(&out).unwrap();
        assert_eq!((look["titles"].as_u64(), look["new"].as_u64(), look["saves"].as_u64(), look["shots"].as_u64()), (Some(2), Some(2), Some(1), Some(1)));
        assert_eq!(b.backup_restore(&out, false).unwrap()["titles"], 2);
        assert_eq!((b.titles(|_| true).len(), lock(&b.diary).notes[&id].cheats.len(), shots::list(&b.home, &id).unwrap().len()), (3, 1, 1));
        assert_eq!((saves::stamp(&saves::get(&b.home, KEY).unwrap().unwrap()), pad::all(&b.home)[&id]["0"].as_str()), (Some(90), "Space"));
        // Încă o dată: nimic nou. Apoi înlocuire cu totul.
        assert_eq!(b.backup_restore(&out, false).unwrap()["titles"], 0);
        b.backup_restore(&out, true).unwrap();
        assert_eq!((b.titles(|_| true).len(), saves::stamp(&saves::get(&b.home, KEY).unwrap().unwrap())), (2, Some(50)));
        // Starea dinainte se află în copiile făcute singure, iar biblioteca se citește la fel după repornire.
        assert!(!b.own_copies().is_empty());
        assert_eq!(App::open(two.join("date")).unwrap().titles(|_| true).len(), 2);
    }

    #[test]
    fn a_strange_archive_changes_nothing() {
        for n in ["../x.sav", "saves/../../x.sav", "capturi/00ff/../x.png", "C:/x.png", "engines/fuse/fuse.exe", "atelier/c64/x.exe", "site/a/x.exe", "covers/00ff.png", "saves\\x.sav", "capturi/00ff/.png", "roms/basic.bin"] {
            assert!(allowed(n).is_none(), "{n}");
        }
        assert!(allowed("covers/00ff-u.jpg").is_some() && allowed("atelier/spectrum/Joc.bas").is_some() && allowed("site/livada/livada.tap").is_some());
        let t = tempfile::tempdir().unwrap();
        let a = app(t.path(), &["NAVA"]);
        let p = t.path().join("x.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&p).unwrap());
        z.start_file("library.json", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(b"[]").unwrap();
        z.finish().unwrap();
        for all in [false, true] {
            assert_eq!(a.backup_restore(&p, all).unwrap_err().code, "bad_backup");
        }
        std::fs::write(&p, "nu este o arhivă").unwrap();
        assert_eq!(a.backup_look(&p).unwrap_err().code, "bad_backup");
        assert!(a.titles(|_| true).len() == 1 && a.own_copies().is_empty());
    }

    #[test]
    fn paths_follow_the_data_folder() {
        let to = Path::new("/nou");
        let s = std::path::MAIN_SEPARATOR;
        assert_eq!(moved("/vechi/site/a/x.tap", "/vechi", to).replace(s, "/"), "/nou/site/a/x.tap");
        assert_eq!(moved("/vechime/x.tap", "/vechi", to), "/vechime/x.tap");
        assert_eq!(moved("D:\\Jocuri\\x.tap", "C:\\Date", to), "D:\\Jocuri\\x.tap");
    }

    #[test]
    fn daily_copies_do_not_pile_up() {
        let t = tempfile::tempdir().unwrap();
        let a = app(t.path(), &["NAVA"]);
        std::fs::create_dir_all(a.copies()).unwrap();
        for i in 0..14 {
            std::fs::write(a.copies().join(format!("copie-{}.zip", 1_700_000_000 + i * 86400)), "x").unwrap();
        }
        std::fs::write(a.copies().join("a mea.zip"), "x").unwrap();
        a.backup_daily().unwrap();
        a.backup_daily().unwrap();
        assert_eq!((a.own_copies().len(), a.copies().join("a mea.zip").exists()), (KEEP, true));
        assert!(now() - a.own_copies()[0].0 < 60);
    }
}
