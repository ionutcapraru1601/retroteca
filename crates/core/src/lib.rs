//! Nucleul Retroteca: aceleași comenzi pentru aplicația de desktop și pentru server.

pub mod backup;
pub mod basic;
pub mod cloud;
pub mod covers;
pub mod diary;
pub mod disk;
pub mod dosweb;
pub mod engines;
pub mod gifts;
pub mod info;
pub mod install;
pub mod host;
pub mod iso;
pub mod launch;
pub mod lnk;
pub mod media;
pub mod model;
pub mod names;
pub mod pad;
pub mod parts;
pub mod pc;
pub mod process;
pub mod profiles;
pub mod roms;
pub mod saves;
pub mod scan;
pub mod shots;
pub mod ue2;
pub mod winbox;

use launch::Ctx;
use model::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard};

pub fn home_dir() -> PathBuf {
    if let Some(h) = std::env::var_os("RETROTECA_HOME") {
        return h.into();
    }
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if cfg!(windows) {
        var("APPDATA").unwrap_or_default().join("Retroteca")
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))).unwrap_or_default().join("retroteca")
    }
}

/// Scrie într-un fișier alăturat, apoi îl redenumește: o oprire bruscă nu strică biblioteca.
pub fn write_atomic(p: &Path, data: &[u8]) -> Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    swap_in(&p.with_extension("tmp"), p, data)
}

/// Datele ajung pe disc înainte de redenumire; altfel, la o pană de curent, rămâne un fișier gol.
pub(crate) fn swap_in(tmp: &Path, p: &Path, data: &[u8]) -> Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    Ok(std::fs::rename(tmp, p)?)
}

/// Ca `write_atomic`, dar păstrează alături și varianta dinainte, pentru `load`.
fn write_kept(p: &Path, data: &[u8]) -> Result<()> {
    if p.exists() {
        std::fs::rename(p, p.with_extension("bak"))?;
    }
    write_atomic(p, data)
}

struct Data {
    titles: BTreeMap<String, Title>,
    settings: Settings,
}

pub struct App {
    pub home: PathBuf,
    data: Mutex<Data>,
    engines: Mutex<Option<Vec<engines::Found>>>,
    progress: Mutex<Arc<scan::Progress>>,
    run: Mutex<Option<process::Run>>,
    /// Ultima instalare, ca să poată fi căutată încă o dată.
    pending: Mutex<Option<install::Pending>>,
    /// Discurile jocului DOS deschis în fereastra aplicației.
    dos: Mutex<Option<dosweb::Bundle>>,
    /// Se închide mereu după `data`.
    diary: Mutex<diary::Diary>,
    pub cloud: cloud::Cloud,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Citește un fișier de date; dacă lipsește sau este stricat, ia varianta salvată înaintea lui.
fn load<T: serde::de::DeserializeOwned>(p: &Path) -> Result<Option<T>> {
    if let Some(v) = load_one(p)? {
        return Ok(Some(v));
    }
    let bak = p.with_extension("bak");
    let v = load_one(&bak)?;
    if v.is_some() {
        write_atomic(p, &std::fs::read(&bak)?)?;
    }
    Ok(v)
}

fn load_one<T: serde::de::DeserializeOwned>(p: &Path) -> Result<Option<T>> {
    match std::fs::read(p) {
        Ok(b) => match serde_json::from_slice(&b) {
            Ok(v) => Ok(Some(v)),
            Err(e) => {
                // Fișierul stricat este păstrat, nu suprascris.
                let _ = std::fs::copy(p, p.with_extension(format!("stricat-{}", now())));
                eprintln!("{}: {e}", p.display());
                Ok(None)
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn arg<'a>(a: &'a Value, k: &str) -> Result<&'a str> {
    a[k].as_str().filter(|s| !s.is_empty()).map_or_else(|| err("bad_args", k), Ok)
}

fn opt(a: &Value, k: &str) -> Option<String> {
    a[k].as_str().filter(|s| !s.is_empty()).map(String::from)
}

fn section_of(s: &str) -> Option<Section> {
    serde_json::from_value(json!(s)).ok()
}

/// Filtrul „128K” cuprinde și modelele compatibile.
fn family(machine: &str) -> &str {
    match machine {
        "zxplus2" | "zxplus3" | "zxpentagon" => "zx128",
        m => m,
    }
}

impl App {
    pub fn open(home: PathBuf) -> Result<App> {
        std::fs::create_dir_all(&home)?;
        let titles: Vec<Title> = load(&home.join("library.json"))?.unwrap_or_default();
        let settings: Settings = load(&home.join("settings.json"))?.unwrap_or_default();
        let diary = load(&home.join("jurnal.json"))?.unwrap_or_default();
        Ok(App {
            home,
            data: Mutex::new(Data { titles: titles.into_iter().map(|t| (t.id.clone(), t)).collect(), settings }),
            engines: Mutex::new(None),
            progress: Default::default(),
            run: Mutex::new(None),
            pending: Mutex::new(None),
            dos: Mutex::new(None),
            diary: Mutex::new(diary),
            cloud: Default::default(),
        })
    }

    /// Jocurile noastre, pe raft de la prima pornire a aplicației de desktop.
    /// `lang` gol = limba nu se știe încă, deci vin numai jocurile fără text într-o anumită limbă.
    pub fn welcome(&self, lang: &str) -> Result<()> {
        let mut d = lock(&self.data);
        let Data { titles, settings } = &mut *d;
        if gifts::put(&self.home, titles, &mut settings.gifts, lang)? {
            self.save_titles(&d)?;
            self.save_settings(&d)?;
        }
        Ok(())
    }

    fn save_titles(&self, d: &Data) -> Result<()> {
        write_kept(&self.home.join("library.json"), &serde_json::to_vec(&d.titles.values().collect::<Vec<_>>())?)
    }

    fn save_settings(&self, d: &Data) -> Result<()> {
        write_kept(&self.home.join("settings.json"), &serde_json::to_vec_pretty(&d.settings)?)
    }

    pub fn settings(&self) -> Settings {
        lock(&self.data).settings.clone()
    }

    /// Titlurile care îndeplinesc o condiție.
    fn titles(&self, f: impl Fn(&Title) -> bool) -> Vec<Title> {
        lock(&self.data).titles.values().filter(|t| f(t)).cloned().collect()
    }

    pub fn title(&self, id: &str) -> Result<Title> {
        lock(&self.data).titles.get(id).cloned().map_or_else(|| err("not_found", id), Ok)
    }

    pub fn found(&self) -> Vec<engines::Found> {
        let s = self.settings();
        lock(&self.engines).get_or_insert_with(|| engines::detect(&self.home, &s)).clone()
    }

    fn with_ctx<T>(&self, f: impl FnOnce(&Ctx) -> Result<T>) -> Result<T> {
        let (settings, found) = (self.settings(), self.found());
        f(&Ctx { home: &self.home, settings: &settings, engines: &found })
    }

    fn covers(&self) -> PathBuf {
        self.home.join("covers")
    }

    // ---------- Bibliotecă ----------

    fn card(&self, t: &Title) -> Value {
        json!({"id": t.id, "name": t.name, "year": t.year, "section": t.section, "kind": t.kind, "machine": t.machine,
            "cover": t.cover.is_some(), "discs": t.media.len(), "alts": t.alts.len(), "played": t.played, "plays": t.plays, "added": t.added})
    }

    fn list(&self, a: &Value) -> Result<Value> {
        let q = names::key(a["q"].as_str().unwrap_or_default());
        let (section, kind) = (a["section"].as_str().and_then(section_of), a["kind"].as_str());
        let machine = a["machine"].as_str().filter(|m| !m.is_empty());
        let mark = a["mark"].as_str().filter(|m| !m.is_empty());
        let (d, diary) = (lock(&self.data), lock(&self.diary));
        let mut v: Vec<&Title> = d
            .titles
            .values()
            .filter(|t| section.is_none_or(|s| t.section == s))
            .filter(|t| kind.is_none_or(|k| (t.kind == Kind::Game) == (k == "game")))
            .filter(|t| machine.is_none_or(|m| family(&t.machine) == m))
            .filter(|t| mark.is_none_or(|m| diary.notes.get(&t.id).is_some_and(|n| n.is(m))))
            .filter(|t| q.is_empty() || names::key(&t.name).contains(&q))
            .collect();
        match a["sort"].as_str().unwrap_or("name") {
            "year" => v.sort_by_cached_key(|t| (t.year.unwrap_or(9999), names::key(&t.name))),
            "played" => v.sort_by_key(|t| (std::cmp::Reverse(t.played), t.name.clone())),
            "added" => v.sort_by_key(|t| (std::cmp::Reverse(t.added), t.name.clone())),
            "time" => {
                let time = diary.time();
                v.sort_by_cached_key(|t| (std::cmp::Reverse(time.get(t.id.as_str()).map_or(0, |x| x.0)), names::key(&t.name)));
            }
            "stars" => v.sort_by_cached_key(|t| (std::cmp::Reverse(diary.notes.get(&t.id).map_or(0, |n| n.stars)), names::key(&t.name))),
            // Amestecate, pentru „Ce joc azi?”.
            "any" => {
                use std::hash::BuildHasher;
                let dice = std::collections::hash_map::RandomState::new();
                v.sort_by_cached_key(|t| dice.hash_one(&t.id));
            }
            _ => v.sort_by_cached_key(|t| names::key(&t.name)),
        }
        let total = v.len();
        let (from, n) = (a["offset"].as_u64().unwrap_or(0) as usize, a["limit"].as_u64().unwrap_or(200).min(1000) as usize);
        Ok(json!({"total": total, "items": v.into_iter().skip(from).take(n).map(|t| self.card(t)).collect::<Vec<_>>()}))
    }

    fn detail(&self, id: &str) -> Result<Value> {
        let t = self.title(id)?;
        let exists = Path::new(&t.path).exists();
        let programs: Vec<String> = if t.opts.contains_key("vm") {
            t.exe.iter().chain(&t.extra).cloned().collect()
        } else if t.section == Section::Pc && exists {
            let dir = Path::new(&t.path);
            pc::programs(dir, &[]).iter().filter_map(|p| p.strip_prefix(dir).ok()).map(|p| p.to_string_lossy().replace('\\', "/")).take(30).collect()
        } else {
            vec![]
        };
        self.with_ctx(|c| {
            let (engine, ready) = launch::choose(c, &t);
            Ok(json!({"title": t, "engine": engine, "ready": ready, "exists": exists, "programs": programs,
                "engines": launch::candidates(&t), "parts": if ready && engine != "ue2" { None } else { parts::needed(c, engine).map(|v| v.iter().map(|p| p.size).sum::<u64>()) },
                "ue2_missing": if engine == "ue2" { ue2::missing(c) } else { None }}))
        })
    }

    fn state(&self) -> Result<Value> {
        let found = self.found();
        let lacks = self.with_ctx(|c| Ok(ue2::missing(c)))?;
        let d = lock(&self.data);
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for t in d.titles.values() {
            let k = if t.section == Section::Pc { if t.kind == Kind::Game { "games" } else { "apps" } } else { t.section.as_str() };
            *counts.entry(k.into()).or_default() += 1;
        }
        let engines: Vec<Value> = engines::ENGINES
            .iter()
            .filter_map(|e| found.iter().find(|f| f.id == e.id).map(|f| json!({"id": e.id, "name": e.name, "runs": e.runs, "site": e.site, "path": f.path, "manual": f.manual})))
            .collect();
        Ok(json!({"version": env!("CARGO_PKG_VERSION"), "os": std::env::consts::OS, "settings": d.settings, "counts": counts,
            "engines": engines, "presets": pc::PRESETS, "ue2_missing": lacks, "c64_roms": roms::status(&self.home), "site": self.site_state()}))
    }

    fn add(&self, a: &Value) -> Result<Value> {
        let p = PathBuf::from(arg(a, "path")?);
        if !p.exists() {
            return err("file_missing", p.display());
        }
        let kind = if a["kind"].as_str() == Some("app") { Kind::App } else { Kind::Game };
        let micro = p.is_file() && media::could_be_media(&media::ext(&p)) && media::inspect(&p).is_some();
        let mut t = if micro {
            let all = Root { path: String::new(), spectrum: true, commodore: true, pc: false };
            let mut t = scan::micro_titles("", vec![p.clone()], &all, &scan::Progress::default()).pop().map_or_else(|| err("unknown_format", p.display()), Ok)?;
            t.root = None;
            if a["kind"].as_str() == Some("app") {
                t.kind = Kind::App;
            }
            t
        } else {
            match pc::title_from(&p, kind) {
                Some(t) => t,
                None => return err("no_program", p.display()),
            }
        };
        t.cover = covers::near(&t).or_else(|| covers::from_media(&t, &self.covers(), &self.home.join("cache")));
        let mut d = lock(&self.data);
        if let Some(old) = d.titles.get(&t.id) {
            t = merged(old, t);
        }
        let id = t.id.clone();
        d.titles.insert(id.clone(), t);
        self.save_titles(&d)?;
        Ok(json!({"id": id}))
    }

    /// Schimbările utilizatorului; titlul nu mai este rescris la scanare.
    fn update(&self, a: &Value) -> Result<Value> {
        let id = arg(a, "id")?;
        let mut d = lock(&self.data);
        let Some(t) = d.titles.get_mut(id) else { return err("not_found", id) };
        if let Some(n) = opt(a, "name") {
            t.name = n.trim().chars().take(120).collect();
        }
        if !a["year"].is_null() {
            t.year = a["year"].as_u64().filter(|y| (1970..2100).contains(y)).map(|y| y as u16);
        }
        if let Some(k) = opt(a, "kind") {
            t.kind = if k == "app" { Kind::App } else { Kind::Game };
        }
        if let Some(m) = opt(a, "machine") {
            t.machine = m;
        }
        if let Some(e) = a["engine"].as_str() {
            t.engine = (!e.is_empty() && e != "auto").then(|| e.to_string());
        }
        if let Some(e) = opt(a, "exe") {
            // Programul rămâne în dosarul titlului.
            if let Some(i) = t.extra.iter().position(|x| *x == e) {
                t.opts.insert("dir".into(), e.rsplit_once('\\').map(|x| x.0).unwrap_or_default().into());
                if let Some(old) = t.exe.replace(e) {
                    t.extra[i] = old;
                }
            } else if t.exe.as_ref() != Some(&e) {
                if t.opts.contains_key("vm") || e.split('/').any(|p| p == "..") || !Path::new(&t.path).join(&e).is_file() {
                    return err("file_missing", e);
                }
                t.exe = Some(e);
            }
        }
        if let Some(o) = a["opts"].as_object() {
            for (k, v) in o {
                match v.as_str().map(|s| s.replace(['\r', '\n'], " ")) {
                    Some(s) if !s.trim().is_empty() => t.opts.insert(k.clone(), s.trim().into()),
                    _ => t.opts.remove(k),
                };
            }
        }
        if let Some(p) = opt(a, "copy") {
            if let Some(i) = t.alts.iter().position(|x| *x == p) {
                let old = std::mem::replace(&mut t.path, p.clone());
                t.alts[i] = old;
                t.media = vec![p];
            }
        }
        t.edited = true;
        self.save_titles(&d)?;
        Ok(json!({"ok": true}))
    }

    fn cover_set(&self, a: &Value) -> Result<Value> {
        let id = self.title(arg(a, "id")?)?.id;
        let src = PathBuf::from(arg(a, "path")?);
        let bytes = covers::read(&src)?;
        self.drop_covers(&id);
        let out = self.covers().join(format!("{id}-u.{}", media::ext(&src)));
        write_atomic(&out, &bytes)?;
        let mut d = lock(&self.data);
        if let Some(t) = d.titles.get_mut(&id) {
            t.cover = Some(out.to_string_lossy().into_owned());
        }
        self.save_titles(&d)?;
        Ok(json!({"ok": true}))
    }

    /// Șterge numai coperți din dosarul aplicației.
    fn drop_covers(&self, id: &str) {
        for e in covers::IMAGE_EXT.iter().chain(&["none"]) {
            let _ = std::fs::remove_file(self.covers().join(format!("{id}.{e}")));
            let _ = std::fs::remove_file(self.covers().join(format!("{id}-u.{e}")));
        }
    }

    /// Coperta unui titlu. Prima cerere o poate aduce de pe internet, dacă e permis.
    pub fn cover(&self, id: &str) -> Result<(Vec<u8>, &'static str)> {
        let t = self.title(id)?;
        if let Some(p) = &t.cover {
            if let Ok(b) = covers::read(Path::new(p)) {
                return Ok((b, covers::mime(Path::new(p))));
            }
        }
        let p = self.online_cover(&t).map_or_else(|| err("no_cover", id), Ok)?;
        let p = PathBuf::from(p);
        Ok((covers::read(&p)?, covers::mime(&p)))
    }

    fn online_cover(&self, t: &Title) -> Option<String> {
        let dir = self.covers();
        if let Some(p) = covers::IMAGE_EXT.iter().map(|e| dir.join(format!("{}.{e}", t.id))).find(|p| p.is_file()) {
            return Some(p.to_string_lossy().into_owned());
        }
        if !self.settings().online {
            return None;
        }
        let none = dir.join(format!("{}.none", t.id));
        let recent = none.metadata().and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|a| a.as_secs() < 30 * 86400);
        if recent {
            return None;
        }
        match covers::fetch(t, &dir) {
            Ok(Some(p)) => Some(p),
            Ok(None) => {
                let i = info::get(t, &self.home.join("info"), true, false);
                let p = info::cover(&i, t, &dir);
                if p.is_none() {
                    let _ = std::fs::write(none, "");
                }
                p
            }
            Err(()) => None,
        }
    }

    /// Fișierele unui titlu, pentru emulatorul din interfață.
    pub fn media(&self, id: &str, n: usize) -> Result<(String, Vec<u8>)> {
        let t = self.title(id)?;
        let src = t.media.get(n).cloned().unwrap_or_else(|| t.path.clone());
        if t.machine == "x16" {
            return Ok((t.name, media::x16_pack(Path::new(&src))?));
        }
        media::for_player(Path::new(&src), &self.home.join("cache").join(&t.id))
    }

    /// ROM-urile C64 ale utilizatorului, pentru emulatorul din interfață.
    pub fn c64_roms(&self) -> Vec<u8> {
        roms::pack(&self.home)
    }

    // ---------- Scanare ----------

    pub fn scan_start(self: &Arc<Self>, a: &Value) -> Result<Value> {
        let path = arg(a, "path")?.to_string();
        if !Path::new(&path).is_dir() {
            return err("file_missing", path);
        }
        let known = self.settings().roots.into_iter().find(|r| r.path == path);
        let flag = |k: &str, old: Option<bool>| a[k].as_bool().or(old).unwrap_or(true);
        let r = Root {
            spectrum: flag("spectrum", known.as_ref().map(|r| r.spectrum)),
            commodore: flag("commodore", known.as_ref().map(|r| r.commodore)),
            pc: a["pc"].as_bool().or(known.as_ref().map(|r| r.pc)).unwrap_or(false),
            path,
        };
        let mut slot = lock(&self.progress);
        if slot.running.load(Relaxed) {
            return err("scan_running", "");
        }
        let p = Arc::new(scan::Progress::default());
        p.running.store(true, Relaxed);
        *slot = p.clone();
        drop(slot);
        let app = self.clone();
        std::thread::spawn(move || {
            let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let (titles, sum) = scan::run(&r, &p, &app.home);
                app.merge(&r, titles, sum)
            }));
            if let Ok(Ok(s)) = out {
                *lock(&p.result) = Some(s);
            }
            p.running.store(false, Relaxed);
        });
        Ok(json!({"ok": true}))
    }

    fn merge(&self, r: &Root, titles: Vec<Title>, mut sum: scan::Summary) -> Result<scan::Summary> {
        let mut d = lock(&self.data);
        if !sum.cancelled {
            // Titlurile dispărute din dosar ies din listă; fișierele nu sunt atinse niciodată.
            let seen: std::collections::HashSet<&String> = titles.iter().map(|t| &t.id).collect();
            d.titles.retain(|id, t| t.root.as_deref() != Some(r.path.as_str()) || seen.contains(id));
            match d.settings.roots.iter_mut().find(|x| x.path == r.path) {
                Some(x) => *x = r.clone(),
                None => d.settings.roots.push(r.clone()),
            }
        }
        for t in titles {
            let t = match d.titles.get(&t.id) {
                Some(old) => merged(old, t),
                None => {
                    sum.new += 1;
                    t
                }
            };
            d.titles.insert(t.id.clone(), t);
        }
        self.save_titles(&d)?;
        self.save_settings(&d)?;
        Ok(sum)
    }

    fn scan_status(&self) -> Value {
        let p = lock(&self.progress).clone();
        let r = lock(&p.result).clone();
        json!({"running": p.running.load(Relaxed), "files": p.files.load(Relaxed), "found": p.found.load(Relaxed), "result": r})
    }

    // ---------- Pornire ----------

    fn start(&self, plan: launch::Plan, title: String, hooks: process::Hooks) -> Result<Value> {
        self.begin(|| process::start(plan, title, hooks))
    }

    fn begin(&self, f: impl FnOnce() -> process::Run) -> Result<Value> {
        let mut r = lock(&self.run);
        if r.as_ref().is_some_and(|r| r.active()) {
            return err("already_running", r.as_ref().map(|r| r.get().title).unwrap_or_default());
        }
        let run = f();
        let s = run.get();
        *r = Some(run);
        Ok(json!({"mode": "process", "status": s}))
    }

    fn idle(&self) -> Result<()> {
        // Discul unei mașini pornite nu poate fi schimbat.
        match lock(&self.run).as_ref().filter(|r| r.active()) {
            Some(r) => err("already_running", r.get().title),
            None => Ok(()),
        }
    }

    /// Mașina Windows se închide singură după ce jocul sau instalatorul s-a terminat.
    fn vm_hooks(plan: &launch::Plan) -> process::Hooks {
        let vm = (plan.engine == "86box").then(|| plan.args.iter().skip_while(|a| *a != "--vmpath").nth(1).map(PathBuf::from)).flatten();
        process::Hooks { stage: vm.map(|v| Box::new(move || winbox::stage(&v)) as Box<dyn Fn() -> process::Stage + Send>), ..Default::default() }
    }

    fn inside(&self, b: dosweb::Bundle, name: &str, install: bool) -> Value {
        let v = json!({"mode": "builtin", "core": "dos", "conf": b.conf, "name": name, "install": install, "floppies": b.floppies, "full": lock(&self.data).settings.fullscreen});
        *lock(&self.dos) = Some(b);
        v
    }

    /// Arhiva cu discurile, cerută de motorul din interfață.
    pub fn dos_disks(&self) -> Result<Vec<u8>> {
        let b = lock(&self.dos).clone();
        b.map_or_else(|| err("not_found", ""), |b| b.zip())
    }

    /// Fișierele schimbate de joc ajung înapoi pe disc.
    pub fn dos_save(&self, zip: &[u8]) -> Result<usize> {
        let b = lock(&self.dos).clone();
        b.map_or_else(|| err("not_found", ""), |b| b.save(zip))
    }

    fn launch(self: &Arc<Self>, id: &str, exe: Option<String>) -> Result<Value> {
        let mut t = self.title(id)?;
        self.idle()?;
        if let Some(e) = exe {
            // Un program alăturat: configurarea sunetului, un editor.
            if t.opts.contains_key("vm") {
                if !t.extra.contains(&e) {
                    return err("file_missing", e);
                }
                t.opts.insert("dir".into(), e.rsplit_once('\\').map(|x| x.0).unwrap_or_default().into());
            } else if e.split('/').any(|p| p == "..") || !Path::new(&t.path).join(&e).is_file() {
                return err("file_missing", e);
            }
            t.opts.remove("args");
            t.exe = Some(e);
        }
        // Mașina care lipsește se aduce întâi, apoi titlul pornește de la sine.
        let need = self.with_ctx(|c| {
            let (e, ready) = launch::choose(c, &t);
            Ok(if (ready && e != "ue2") || !Path::new(&t.path).exists() { None } else { parts::needed(c, e).filter(|v| !v.is_empty()) })
        })?;
        if let Some(need) = need {
            let (app, t2) = (self.clone(), t.clone());
            let r = self.begin(|| {
                process::start_after(t.name.clone(), move |tell| {
                    parts::fetch(&need, &app.home, tell)?;
                    *lock(&app.engines) = None;
                    app.with_ctx(|c| launch::plan(c, &t2))
                })
            })?;
            self.follow(id);
            self.played(id)?;
            return Ok(r);
        }
        let out = self.with_ctx(|c| {
            if !Path::new(&t.path).exists() {
                return err("file_missing", &t.path);
            }
            if launch::choose(c, &t) != ("builtin", true) {
                return launch::plan(c, &t).map(|p| (None, Some(p)));
            }
            if t.section != Section::Pc {
                return Ok((None, None));
            }
            let b = dosweb::title(&t)?;
            // Un CD prea mare pentru memorie merge cu un DOSBox instalat, dacă există.
            if b.size() > dosweb::LIMIT {
                let mut big = t.clone();
                big.engine = Some(launch::DOS.iter().find(|e| c.engine(e).is_some()).unwrap_or(&"dosbox-staging").to_string());
                return launch::plan(c, &big).map(|p| (None, Some(p)));
            }
            Ok((Some(b), None))
        })?;
        // Jocurile din colecția noastră spun ce taste vor și unde își țin scorul.
        let ours = gifts::card(id).or_else(|| self.site_card(id)).unwrap_or_default();
        let r = match out {
            (Some(b), _) => self.inside(b, &t.name, false),
            (None, None) => json!({"mode": "builtin", "core": if t.section == Section::Spectrum { "zx" } else if t.machine == "x16" { "x16" } else { "c64" }, "machine": t.machine, "discs": t.media.len().max(1), "name": t.name, "full": lock(&self.data).settings.fullscreen,
                "keys": ours["keys"], "score": ours["score"]}),
            (None, Some(p)) => {
                let mut h = Self::vm_hooks(&p);
                // Reglajul care a mers este ținut minte pentru data viitoare.
                let (app, id) = (self.clone(), id.to_string());
                let who = id.clone();
                h.settled = Some(Box::new(move |n| {
                    let mut d = lock(&app.data);
                    if let Some(t) = d.titles.get_mut(&who) {
                        let old: usize = t.opts.get("compat").and_then(|x| x.parse().ok()).unwrap_or(0);
                        t.opts.insert("compat".into(), ((old + n) % launch::LAYERS.len()).to_string());
                    }
                    let _ = app.save_titles(&d);
                }));
                let r = self.start(p, t.name.clone(), h)?;
                self.follow(id.as_str());
                r
            }
        };
        self.played(id)?;
        Ok(r)
    }

    fn played(&self, id: &str) -> Result<()> {
        let mut d = lock(&self.data);
        if let Some(t) = d.titles.get_mut(id) {
            t.played = now();
            t.plays += 1;
        }
        self.save_titles(&d)
    }

    // ---------- Jurnal ----------

    fn diary_change<T>(&self, f: impl FnOnce(&mut diary::Diary) -> Result<(bool, T)>) -> Result<T> {
        let mut d = lock(&self.diary);
        let (changed, r) = f(&mut d)?;
        if changed {
            write_kept(&self.home.join("jurnal.json"), &serde_json::to_vec(&*d)?)?;
        }
        Ok(r)
    }

    /// Tot jurnalul: însemnările, timpul pe titluri, cele mai noi partide și numele lor.
    fn diary(&self) -> Value {
        let (data, d) = (lock(&self.data), lock(&self.diary));
        let log: Vec<&diary::Play> = d.log.iter().rev().take(1500).collect();
        let mut names = serde_json::Map::new();
        for p in &d.log {
            names.insert(p.id.clone(), json!({"name": p.name}));
        }
        for t in names.keys().chain(d.notes.keys()).filter_map(|i| data.titles.get(i)).cloned().collect::<Vec<_>>() {
            names.insert(t.id.clone(), json!({"id": t.id, "name": t.name, "section": t.section, "kind": t.kind, "machine": t.machine}));
        }
        json!({"notes": d.notes, "time": d.time(), "log": log.iter().map(|p| json!([p.id, p.at, p.secs])).collect::<Vec<_>>(), "names": names})
    }

    fn note(self: &Arc<Self>, id: &str, v: &Value) -> Result<Value> {
        self.title(id)?;
        let n = self.diary_change(|d| {
            let n = d.notes.entry(id.into()).or_default();
            Ok((n.patch(&json!({"fav": v["fav"], "state": v["state"], "stars": v["stars"], "text": v["text"], "cheats": v["cheats"], "guides": v["guides"]}), now())?, n.clone()))
        })?;
        self.diary_send(id);
        Ok(json!(n))
    }

    /// Documentul a fost pus chiar de utilizator la ghidurile titlului.
    pub fn own_guide(&self, id: &str, file: &str) -> bool {
        let doc = diary::DOCS.contains(&media::ext(Path::new(file)).as_str());
        doc && lock(&self.diary).notes.get(id).is_some_and(|n| n.guides.iter().any(|g| g.file == file))
    }

    fn session(self: &Arc<Self>, id: &str, at: u64, secs: u64) -> Result<()> {
        let name = self.title(id)?.name;
        let new = self.diary_change(|d| {
            let c = d.tick(id, &name, at, secs, now());
            Ok((c, c))
        })?;
        if new {
            self.diary_send(id);
        }
        Ok(())
    }

    /// Numără cât rulează un joc pornit în fereastra lui.
    fn follow(self: &Arc<Self>, id: &str) {
        let Some(run) = lock(&self.run).clone() else { return };
        let (app, id) = (self.clone(), id.to_string());
        let (home, who, name) = (self.home.clone(), id.clone(), run.get().title);
        pad::follow(run.clone(), pad::all(&self.home).remove(&id), move |png, when| shots::put(&home, &who, &name, when, png).is_ok());
        std::thread::spawn(move || {
            let (mut at, mut secs, mut sent, mut last) = (0, 0.0, 0, std::time::Instant::now());
            loop {
                std::thread::sleep(std::time::Duration::from_millis(250));
                // Cât a dormit calculatorul nu este timp jucat.
                let step = last.elapsed().as_secs_f64().min(5.0);
                last = std::time::Instant::now();
                if run.get().phase == "running" {
                    if at == 0 {
                        at = now();
                    }
                    secs += step;
                }
                let (over, n) = (!run.active(), secs as u64);
                if n >= diary::SHORT && n > sent && (over || n >= sent + 60) {
                    sent = n;
                    if let Err(e) = app.session(&id, at, n) {
                        eprintln!("Jurnal: {e}");
                    }
                }
                if over {
                    return;
                }
            }
        });
    }

    // ---------- Instalare ----------

    fn kind_arg(a: &Value) -> Kind {
        if a["kind"].as_str() == Some("app") { Kind::App } else { Kind::Game }
    }

    /// Pune pe raft titlurile noi și întoarce id-urile lor.
    fn shelve(&self, v: Vec<Title>) -> Result<Vec<String>> {
        let mut ids = vec![];
        let mut d = lock(&self.data);
        for mut t in v {
            t.cover = covers::near(&t);
            if let Some(old) = d.titles.get(&t.id) {
                t = merged(old, t);
            }
            ids.push(t.id.clone());
            d.titles.insert(t.id.clone(), t);
        }
        self.save_titles(&d)?;
        Ok(ids)
    }

    fn install_look(&self, a: &Value) -> Result<Value> {
        let p = PathBuf::from(arg(a, "path")?);
        let l = self.with_ctx(|c| install::look(c, &p, Self::kind_arg(a), a["way"].as_str(), a["direct"].as_bool().unwrap_or(false)))?;
        let mut v = serde_json::to_value(&l)?;
        if l.need == Some("windows") {
            v["seen"] = json!(winbox::seen());
        }
        Ok(v)
    }

    /// Un singur pas: instalatorul pornește, iar la sfârșit jocul este pe raft.
    fn install_start(self: &Arc<Self>, a: &Value) -> Result<Value> {
        self.idle()?;
        let p = PathBuf::from(arg(a, "path")?);
        let ask = a["ask"].as_str().unwrap_or_default().to_string();
        let look = self.with_ctx(|c| install::look(c, &p, Self::kind_arg(a), a["way"].as_str(), a["direct"].as_bool().unwrap_or(false)))?;
        if look.installer.is_none() {
            let t = self.with_ctx(|c| install::ready(c, &look))?;
            return Ok(json!({"mode": "ready", "installed": self.shelve(vec![t])?}));
        }
        let name = look.name.clone();
        let (step, pending) = self.with_ctx(|c| install::start(c, look, &ask))?;
        *lock(&self.pending) = Some(pending);
        let plan = match step {
            install::Step::Inside(b) => return Ok(self.inside(b, &name, true)),
            install::Step::Process(p) => p,
        };
        let app = self.clone();
        let mut h = Self::vm_hooks(&plan);
        h.after = Some(Box::new(move || app.install_rescan()));
        self.start(plan, name, h)
    }

    fn install_rescan(&self) -> Result<Vec<String>> {
        let Some(p) = lock(&self.pending).clone() else { return Ok(vec![]) };
        let v = self.with_ctx(|c| install::finish(c, &p))?;
        self.shelve(v)
    }

    fn session_windows(&self, version: &str) -> Result<Value> {
        self.idle()?;
        let plan = self.with_ctx(|c| match c.settings.vms.iter().find(|v| v.version == version) {
            Some(vm) => launch::windows_session(c, vm),
            None => err("vm_missing", version),
        })?;
        self.start(plan, version.into(), Default::default())
    }

    fn set_vm(&self, vm: WinVm) -> Result<Value> {
        let mut d = lock(&self.data);
        d.settings.vms.retain(|v| v.version != vm.version);
        d.settings.vms.push(vm);
        self.save_settings(&d)?;
        Ok(json!({"ok": true}))
    }

    fn windows_attach(&self, a: &Value) -> Result<Value> {
        let p = PathBuf::from(arg(a, "path")?);
        let dir = if p.is_file() { p.parent().map(Path::to_path_buf).unwrap_or_default() } else { p };
        let vm = winbox::adopt(&dir, &self.home, &lock(&self.data).settings.vms.clone())?;
        let version = vm.version.clone();
        self.set_vm(vm)?;
        Ok(json!({"version": version}))
    }

    fn settings_set(&self, a: &Value) -> Result<Value> {
        let mut d = lock(&self.data);
        let mut v = serde_json::to_value(&d.settings)?;
        // Căile motoarelor, mașinile și dosarele au comenzile lor.
        const KEYS: &[&str] = &["lang", "theme", "layout", "fullscreen", "dos_folder", "dos_preset", "ue2_firmware", "online", "ai_provider", "ai_url", "ai_model"];
        for (k, x) in a.as_object().into_iter().flatten() {
            if !KEYS.contains(&k.as_str()) {
                return err("bad_args", k);
            }
            v[k] = x.clone();
        }
        d.settings = serde_json::from_value(v)?;
        self.save_settings(&d)?;
        Ok(json!(d.settings))
    }

    fn engine_set(&self, a: &Value) -> Result<Value> {
        let id = arg(a, "id")?;
        let Some(e) = engines::engine(id) else { return err("bad_args", id) };
        let path = opt(a, "path");
        if let Some(p) = &path {
            let name = media::stem(Path::new(p)).to_lowercase();
            if !Path::new(p).is_file() || !e.exes.iter().any(|x| name.starts_with(&x.to_lowercase())) {
                return err("wrong_engine", format!("{} / {}", e.exes.join(", "), p));
            }
        }
        let mut d = lock(&self.data);
        match path {
            Some(p) => d.settings.engines.insert(id.into(), p),
            None => d.settings.engines.remove(id),
        };
        self.save_settings(&d)?;
        drop(d);
        *lock(&self.engines) = None;
        self.state()
    }

    /// Fișierul atelierului: programul BASIC devine casetă ZX sau PRG de C64.
    fn studio_build(&self, a: &Value) -> Result<Value> {
        let (sys, code) = (arg(a, "system")?, arg(a, "code")?);
        let name = opt(a, "name").unwrap_or_else(|| "JOC NOU".into());
        let r = basic::build(sys, &name, code);
        let (bytes, e) = match r {
            Ok(x) => x,
            Err(p) => return Ok(json!({"ok": false, "problems": p})),
        };
        let dir = self.home.join("atelier").join(sys);
        let safe: String = name.chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { '_' }).take(60).collect();
        let base = dir.join(safe.trim());
        let file = base.with_file_name(format!("{}.{e}", safe.trim()));
        write_atomic(&file, &bytes)?;
        write_atomic(&base.with_file_name(format!("{}.bas", safe.trim())), code.as_bytes())?;
        let r = self.add(&json!({"path": file}))?;
        let id = r["id"].as_str().unwrap_or_default().to_string();
        self.update(&json!({"id": id, "name": name}))?;
        Ok(json!({"ok": true, "id": id, "bytes": bytes.len(), "file": file}))
    }

    /// Comenzile interfeței de desktop.
    pub fn dispatch(self: &Arc<Self>, cmd: &str, a: &Value) -> Result<Value> {
        match cmd {
            "state" => self.state(),
            "list" => self.list(a),
            "title" => self.detail(arg(a, "id")?),
            "add" => self.add(a),
            "update" => self.update(a),
            "remove" => {
                let id = arg(a, "id")?;
                let mut d = lock(&self.data);
                d.titles.remove(id);
                self.save_titles(&d)?;
                drop(d);
                self.drop_covers(id);
                Ok(json!({"ok": true}))
            }
            "cover_set" => self.cover_set(a),
            "info" => {
                let t = self.title(arg(a, "id")?)?;
                if let Some(i) = gifts::info(&t, a["lang"].as_str().unwrap_or_default()) {
                    let mut v = serde_json::to_value(i)?;
                    v["ours"] = json!(true);
                    return Ok(v);
                }
                let i = info::get(&t, &self.home.join("info"), self.settings().online, a["refresh"].as_bool().unwrap_or(false));
                if t.year.is_none() && i.year.is_some() {
                    let mut d = lock(&self.data);
                    if let Some(t) = d.titles.get_mut(&t.id) {
                        t.year = i.year;
                    }
                    self.save_titles(&d)?;
                }
                Ok(serde_json::to_value(i)?)
            }
            "scan_start" => self.scan_start(a),
            "scan_status" => Ok(self.scan_status()),
            "scan_cancel" => {
                lock(&self.progress).cancel.store(true, Relaxed);
                Ok(json!({"ok": true}))
            }
            "root_remove" => {
                let p = arg(a, "path")?;
                let mut d = lock(&self.data);
                d.settings.roots.retain(|r| r.path != p);
                d.titles.retain(|_, t| t.root.as_deref() != Some(p));
                self.save_titles(&d)?;
                self.save_settings(&d)?;
                Ok(json!({"ok": true}))
            }
            "launch" => self.launch(arg(a, "id")?, opt(a, "exe")),
            "install_look" => self.install_look(a),
            "install_start" => self.install_start(a),
            "install_rescan" => Ok(json!({"installed": self.install_rescan()?})),
            "path_kind" => Ok(json!(if Path::new(arg(a, "path")?).is_dir() { "folder" } else { "file" })),
            "windows_seen" => Ok(json!(winbox::seen())),
            "diary" => Ok(self.diary()),
            "note" => self.note(arg(a, "id")?, a),
            "pads" => Ok(json!(pad::all(&self.home))),
            "pad_set" => Ok(json!(pad::set(&self.home, arg(a, "id")?, &a["map"])?)),
            "shots" => Ok(json!(shots::list(&self.home, arg(a, "id")?)?)),
            "shot_drop" => shots::drop(&self.home, arg(a, "id")?, arg(a, "file")?).map(|_| json!({"ok": true})),
            "shot_cover" => {
                let (id, f) = (arg(a, "id")?, arg(a, "file")?);
                shots::get(&self.home, id, f)?;
                self.cover_set(&json!({"id": id, "path": shots::dir(&self.home, id)?.join(f)}))
            }
            "backup" => self.backup(Path::new(arg(a, "path")?), true),
            "backups" => Ok(self.backups()),
            "backup_look" => self.backup_look(Path::new(arg(a, "path")?)),
            "backup_restore" => self.backup_restore(Path::new(arg(a, "path")?), a["all"] == true),
            "played" => self.session(arg(a, "id")?, a["at"].as_u64().unwrap_or(0), a["secs"].as_u64().unwrap_or(0)).map(|_| json!({"ok": true})),
            "launch_status" => Ok(json!(lock(&self.run).as_ref().map(|r| r.get()))),
            "launch_stop" => {
                if let Some(r) = lock(&self.run).as_ref() {
                    r.stop();
                }
                Ok(json!({"ok": true}))
            }
            "session_dos" => {
                let s = self.settings();
                let preset = opt(a, "preset").unwrap_or(s.dos_preset);
                let folder = opt(a, "folder").or(s.dos_folder);
                let b = dosweb::session(&self.home, &preset, folder.as_deref())?;
                // Un dosar uriaș nu este copiat în memorie.
                if b.size() <= dosweb::LIMIT / 3 {
                    let mut v = self.inside(b, "MS-DOS", false);
                    v["shell"] = json!(true);
                    return Ok(v);
                }
                let plan = self.with_ctx(|c| launch::dos_session(c, &preset, folder.as_deref())).map_err(|e| if e.code == "engine_missing" { Error { code: "dos_big".into(), detail: String::new() } } else { e })?;
                self.start(plan, "MS-DOS".into(), Default::default())
            }
            "session_windows" => self.session_windows(arg(a, "version")?),
            "windows_prepare" => {
                let vm = self.with_ctx(|c| launch::prepare_windows(c, arg(a, "version")?, opt(a, "iso"), opt(a, "floppy")))?;
                self.set_vm(vm)
            }
            "windows_attach" => self.windows_attach(a),
            "windows_forget" => {
                // Mașina rămâne pe disc; dispare numai din listă.
                let v = arg(a, "version")?;
                let mut d = lock(&self.data);
                d.settings.vms.retain(|m| m.version != v);
                self.save_settings(&d)?;
                Ok(json!({"ok": true}))
            }
            "settings_set" => self.settings_set(a),
            "engine_set" => self.engine_set(a),
            "c64_roms_add" => roms::add(&self.home, Path::new(arg(a, "path")?)),
            "c64_roms_forget" => roms::forget(&self.home),
            "engine_detect" => {
                *lock(&self.engines) = None;
                self.state()
            }
            "welcome" => self.welcome(arg(a, "lang")?).map(|_| json!({"ok": true})),
            "site_sync" => self.site_sync(a["lang"].as_str().unwrap_or_default()),
            "site_send" => self.site_send(arg(a, "id")?),
            "score" => self.score(arg(a, "id")?, a["score"].as_i64().unwrap_or(0)),
            "release" => self.release(),
            "studio_check" => Ok(json!({"problems": basic::build(arg(a, "system")?, "TEST", arg(a, "code")?).err().unwrap_or_default()})),
            "studio_build" => self.studio_build(a),
            _ => err("unknown_command", cmd),
        }
    }
}

/// O scanare nouă păstrează istoricul și alegerile utilizatorului.
fn merged(old: &Title, mut t: Title) -> Title {
    (t.added, t.played, t.plays) = (old.added, old.played, old.plays);
    if old.cover.as_ref().is_some_and(|c| Path::new(c).is_file()) {
        t.cover = old.cover.clone();
    }
    t.year = t.year.or(old.year);
    if old.edited {
        t.edited = true;
        t.name = old.name.clone();
        t.year = old.year;
        t.kind = old.kind;
        t.machine = old.machine.clone();
        t.opts = old.opts.clone();
        t.engine = old.engine.clone();
        if old.exe.as_ref().is_some_and(|e| Path::new(&t.path).join(e).is_file()) {
            t.exe = old.exe.clone();
        }
        if t.alts.contains(&old.path) && Path::new(&old.path).is_file() {
            t.alts.retain(|a| *a != old.path);
            t.alts.push(std::mem::replace(&mut t.path, old.path.clone()));
            t.media = old.media.clone();
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shelf_survives_a_power_cut() {
        let t = tempfile::tempdir().unwrap();
        let a = Arc::new(App::open(t.path().into()).unwrap());
        a.dispatch("settings_set", &json!({"lang": "fr"})).unwrap();
        a.dispatch("settings_set", &json!({"theme": "matrix"})).unwrap();
        drop(a);
        // După o pană de curent, fișierul are lungimea bună, dar numai zerouri.
        let f = t.path().join("settings.json");
        let n = std::fs::metadata(&f).unwrap().len() as usize;
        std::fs::write(&f, vec![0; n]).unwrap();
        let s = Arc::new(App::open(t.path().into()).unwrap()).dispatch("state", &json!({})).unwrap()["settings"].clone();
        assert_eq!(s["lang"], "fr");
        // Lipsă cu totul: la fel, iar fișierul este refăcut.
        std::fs::remove_file(&f).unwrap();
        App::open(t.path().into()).unwrap();
        assert!(std::fs::read_to_string(&f).unwrap().contains("fr"));
    }

    #[test]
    fn diary_outlives_the_shelf() {
        let t = tempfile::tempdir().unwrap();
        let a = Arc::new(App::open(t.path().into()).unwrap());
        a.welcome("ro").unwrap();
        let ids = |a: &Arc<App>, q: Value| a.dispatch("list", &q).unwrap()["items"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        let all = ids(&a, json!({}));
        let (one, two) = (all[0].as_str(), all[1].as_str());
        a.dispatch("note", &json!({"id": one, "fav": true, "state": "todo", "stars": 2})).unwrap();
        a.dispatch("note", &json!({"id": two, "stars": 5, "text": "nivelul 3"})).unwrap();
        assert_eq!((ids(&a, json!({"mark": "fav"})), ids(&a, json!({"sort": "stars"}))[..2].to_vec()), (vec![one.to_string()], vec![two.to_string(), one.to_string()]));
        // Numai câmpurile cunoscute trec, iar un titlu care nu există nu primește însemnări.
        a.dispatch("note", &json!({"id": two, "at": 1})).unwrap();
        assert_eq!(a.dispatch("note", &json!({"id": "altul", "fav": true})).unwrap_err().code, "not_found");
        let at = now();
        for secs in [60, 90] {
            a.dispatch("played", &json!({"id": one, "at": at, "secs": secs})).unwrap();
        }
        assert_eq!((ids(&a, json!({"sort": "time"}))[0].as_str(), ids(&a, json!({"mark": "now"}))), (one, vec![one.to_string()]));
        let mut mix = ids(&a, json!({"sort": "any"}));
        mix.sort();
        let mut want = all.clone();
        want.sort();
        assert_eq!(mix, want);
        a.dispatch("remove", &json!({"id": one})).unwrap();
        drop(a);
        // Scos de pe raft și după repornire: partida și însemnarea lui rămân, cu numele lui.
        let d = Arc::new(App::open(t.path().into()).unwrap()).dispatch("diary", &json!({})).unwrap();
        assert_eq!((&d["log"], &d["time"][one], d["notes"][one]["fav"].as_bool()), (&json!([[one, at, 90]]), &json!([90, 1]), Some(true)));
        assert!(d["names"][one]["name"].is_string() && d["names"][one]["section"].is_null() && d["names"][two]["section"].is_string());
    }

    #[test]
    fn our_games_come_once() {
        let t = tempfile::tempdir().unwrap();
        let open = |d: &Path| {
            let a = Arc::new(App::open(d.into()).unwrap());
            a.welcome("").unwrap();
            a
        };
        let list = |a: &Arc<App>| a.dispatch("list", &json!({})).unwrap()["items"].as_array().unwrap().clone();
        let a = open(t.path());
        let v = list(&a);
        assert_eq!(v.iter().map(|x| (x["name"].as_str().unwrap(), x["section"].as_str().unwrap())).collect::<Vec<_>>(), [("Livada", "spectrum"), ("Stele", "commodore")]);
        for x in &v {
            let t = a.title(x["id"].as_str().unwrap()).unwrap();
            assert!(media::inspect(Path::new(&t.path)).is_some_and(|m| m.section == t.section));
            assert!(a.cover(&t.id).unwrap().0.starts_with(b"\x89PNG"));
            for l in ["ro", "en", "de", "fr", "es", "zh"] {
                assert!(a.dispatch("info", &json!({"id": t.id, "lang": l})).unwrap()["about"].as_str().unwrap().len() > 40);
            }
        }
        // Jocul scos rămâne scos, iar celuilalt i se pune la loc fișierul pierdut.
        let (livada, stele) = (v[0]["id"].as_str().unwrap(), v[1]["id"].as_str().unwrap());
        a.dispatch("remove", &json!({"id": livada})).unwrap();
        let f = a.title(stele).unwrap().path;
        std::fs::remove_file(&f).unwrap();
        drop(a);
        let a = open(t.path());
        assert_eq!(list(&a).len(), 1);
        assert!(Path::new(&f).is_file());
        // Cel cu text vine o dată, în limba aplicației, și nu se dublează la schimbarea limbii.
        a.welcome("fr").unwrap();
        a.welcome("ro").unwrap();
        let names: Vec<String> = list(&a).iter().map(|x| x["name"].as_str().unwrap().into()).collect();
        assert_eq!(names, ["Bitu's Tape", "Stele"]);
    }
}
