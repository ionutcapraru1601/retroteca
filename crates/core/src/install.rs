//! Instalarea ca pe vremuri: recunoaște discul sau programul primit, alege mașina și vede ce s-a instalat.

use crate::{disk::Fat, dosweb::{self, Bundle}, host, iso::Iso, launch::{self, Ctx}, lnk, media, model::*, names, pc::{self, ExeKind}, profiles, winbox};
use serde::Serialize;
use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};

/// De unde se instalează.
#[derive(Debug, Clone, PartialEq)]
pub enum Medium {
    /// Un dosar, văzut de mașină ca disc CD (sau dischetă, dacă este mic).
    Dir(PathBuf),
    Cd(PathBuf),
    Floppies(Vec<PathBuf>),
}

/// Un program găsit pe mediu.
#[derive(Debug, Clone)]
struct Item {
    path: String,
    info: pc::ExeInfo,
}

#[derive(Debug, Clone, Serialize)]
pub struct Look {
    pub name: String,
    pub year: Option<u16>,
    /// `dos` sau `windows`.
    pub system: &'static str,
    /// Mașina de epocă potrivită.
    pub machine: String,
    /// `dos` = DOSBox, `vm` = Windows 95/98 emulat, `host` = Windows-ul acestui calculator sau Wine.
    pub way: &'static str,
    /// Celelalte căi posibile.
    pub ways: Vec<&'static str>,
    /// Programul de instalare, față de rădăcina mediului. Lipsește când jocul este gata instalat.
    pub installer: Option<String>,
    /// Lângă instalator stă și jocul: poate fi pus direct pe raft.
    pub playable: bool,
    /// Ce trebuie pregătit întâi: id-ul unui motor sau `windows`.
    pub need: Option<&'static str>,
    /// Fișierul sau dosarul primit.
    #[serde(skip)]
    pub from: PathBuf,
    #[serde(skip)]
    pub medium: Medium,
    #[serde(skip)]
    pub opts: Opts,
    #[serde(skip)]
    pub kind: Kind,
}

const GENERIC: &[&str] = &["disk", "disc", "disc1", "disk1", "cd", "cd1", "cdrom", "setup", "install", "instal", "kit", "game", "joc", "games", "new folder", "downloads", "desktop", "temp", "disk 1", "disk01", "floppy", "windows", "win", "dos", "data", "d", "e", "f"];

fn stem_is(path: &str, list: &[&str]) -> bool {
    let s = media::stem(Path::new(path)).to_lowercase();
    list.iter().any(|x| s.starts_with(x))
}

fn is_installer(path: &str) -> bool {
    stem_is(path, &["install", "instal", "setup", "inst", "dosinst", "wininst"]) || stem_is(path, &["autorun"])
}

/// Semnăturile programelor de instalare cu nume oarecare.
fn packed_installer(p: &Path) -> bool {
    use std::io::Read;
    let mut b = vec![];
    let Ok(f) = File::open(p) else { return false };
    let _ = f.take(3 << 20).read_to_end(&mut b);
    [&b"Inno Setup"[..], b"Nullsoft", b"InstallShield", b"Wise Installation", b"WiseMain", b"GkSetup", b"PackageForTheWeb"].iter().any(|s| b.windows(s.len()).any(|w| w == *s))
}

/// Dischetele aceluiași set: numele diferă numai prin numere.
fn floppy_set(p: &Path) -> Vec<PathBuf> {
    let shape = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase().chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
    let num = |p: &Path| media::stem(p).chars().map(|c| if c.is_ascii_digit() { c } else { ' ' }).collect::<String>().split_whitespace().filter_map(|n| n.parse::<u64>().ok()).collect::<Vec<_>>();
    if num(p).is_empty() {
        return vec![p.to_path_buf()];
    }
    let want = shape(p);
    let mut v: Vec<PathBuf> = p.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|x| x.is_file() && shape(x) == want && is_floppy(x)).collect();
    v.sort_by_key(|x| num(x));
    v.truncate(40);
    if v.contains(&p.to_path_buf()) { v } else { vec![p.to_path_buf()] }
}

fn is_floppy(p: &Path) -> bool {
    matches!(media::ext(p).as_str(), "img" | "ima" | "vfd" | "flp") && p.metadata().is_ok_and(|m| (100_000..=2_949_120).contains(&m.len()))
}

/// Programele de pe o dischetă (FAT12, fără tabelă de partiții).
fn floppy_items(p: &Path) -> Vec<Item> {
    let Ok(f) = Fat::floppy(p) else { return vec![] };
    f.files(&["exe", "com", "bat"]).into_iter().filter_map(|n| Some(Item { info: pc::exe_head(&media::ext(Path::new(&n.path)), &f.read(&n.path)?, None)?, path: n.path })).collect()
}

fn cd_items(p: &Path) -> Result<(Vec<Item>, String, Option<String>)> {
    let mut i = Iso::open(p)?;
    let all = i.files(2);
    let auto = all.iter().find(|f| f.path.eq_ignore_ascii_case("autorun.inf")).map(|f| i.head(f, 4096)).and_then(|b| autorun(&b));
    let mut v = vec![];
    for f in all.iter().filter(|f| pc::is_program(Path::new(&f.path))).take(400) {
        let h = i.head(f, 1 << 16);
        if let Some(info) = pc::exe_head(&media::ext(Path::new(&f.path)), &h, f.year) {
            v.push(Item { path: f.path.clone(), info });
        }
    }
    Ok((v, i.label.clone(), auto))
}

/// Programul numit de `AUTORUN.INF`, fără parametri.
fn autorun(b: &[u8]) -> Option<String> {
    let t: String = b.iter().map(|c| *c as char).collect();
    let l = t.lines().find(|l| l.trim().to_lowercase().replace(' ', "").starts_with("open="))?;
    let v = l.split_once('=')?.1.trim().trim_matches('"').replace('\\', "/");
    Some(v.split_whitespace().next()?.trim_start_matches("./").trim_start_matches('/').to_string())
}

/// Fișiere care apar numai într-un kit de instalare, nu într-un joc gata instalat.
fn kit_files(d: &Path) -> bool {
    let mut v = vec![];
    pc::walk(d, 1, &mut v);
    v.iter().any(|p| {
        let (n, e) = (p.file_name().unwrap_or_default().to_string_lossy().to_lowercase(), media::ext(p));
        e.ends_with('_') || matches!(e.as_str(), "cab" | "z" | "ins" | "arj" | "lzh" | "red" | "001" | "002" | "pak1") || n.starts_with("_setup") || n.starts_with("_inst") || n == "setup.lst" || n == "autorun.inf"
    })
}

fn dir_items(d: &Path) -> Vec<Item> {
    let mut files = vec![];
    pc::walk(d, 2, &mut files);
    files.iter().filter(|p| pc::is_program(p)).take(400).filter_map(|p| Some(Item { info: pc::exe_info(p)?, path: p.strip_prefix(d).ok()?.to_string_lossy().replace('\\', "/") })).collect()
}

fn dos(k: ExeKind) -> bool {
    matches!(k, ExeKind::Dos | ExeKind::Dos32)
}

/// Instalatorul cel mai probabil: cât mai aproape de rădăcină, DOS înaintea Windows.
fn best_installer<'a>(v: &'a [Item], auto: Option<&str>) -> Option<&'a Item> {
    let score = |i: &Item| {
        let depth = i.path.matches('/').count() as i32;
        let s = media::stem(Path::new(&i.path)).to_lowercase();
        let mut n = -depth * 50;
        if dos(i.info.kind) {
            // Un .bat de instalare pe un CD de Windows este rar, dar un INSTALL.EXE de DOS este sigur.
            n += if media::ext(Path::new(&i.path)) == "bat" { 5 } else { 30 };
        }
        if s.starts_with("instal") {
            n += if dos(i.info.kind) { 12 } else { 4 };
        }
        if s.starts_with("setup") {
            n += 10;
        }
        if auto.is_some_and(|a| a.eq_ignore_ascii_case(&i.path)) {
            n += 8;
        }
        if s.starts_with("autorun") {
            n -= 20;
        }
        n
    };
    v.iter().filter(|i| is_installer(&i.path) || auto.is_some_and(|a| a.eq_ignore_ascii_case(&i.path))).max_by_key(|i| score(i))
}

fn good_name(s: &str) -> Option<names::Parsed> {
    // „winds11a” este un titlu urmat de versiune; „doom2” nu este.
    let t = s.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    let u = t.trim_end_matches(|c: char| c.is_ascii_digit());
    let version = s.len() - t.len() == 1 && t.len() - u.len() >= 2 && u.chars().last().is_some_and(char::is_alphabetic);
    let p = names::parse(if version { u } else { s });
    let k = names::key(&p.title);
    let bare = k.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
    (k.len() > 1 && !GENERIC.contains(&k.as_str()) && !GENERIC.contains(&bare)).then_some(p)
}

/// Dezarhivează un ZIP întreg, numai în dosarul dat.
fn unzip(p: &Path, out: &Path) -> Result<()> {
    let bad = |e: &dyn std::fmt::Display| Error { code: "bad_archive".into(), detail: e.to_string() };
    let mut z = zip::ZipArchive::new(File::open(p)?).map_err(|e| bad(&e))?;
    for i in 0..z.len() {
        let mut f = z.by_index(i).map_err(|e| bad(&e))?;
        let Ok(rel) = f.enclosed_name().map_or_else(|| err::<PathBuf>("bad_archive", "nume"), Ok) else { continue };
        let dst = out.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&dst)?;
            continue;
        }
        if let Some(d) = dst.parent() {
            std::fs::create_dir_all(d)?;
        }
        if dst.metadata().is_ok_and(|m| m.len() == f.size()) {
            continue;
        }
        std::io::copy(&mut f, &mut File::create(&dst)?)?;
    }
    Ok(())
}

/// Coboară prin dosarele care conțin numai alt dosar.
fn descend(mut d: PathBuf) -> PathBuf {
    for _ in 0..6 {
        let v: Vec<PathBuf> = std::fs::read_dir(&d).into_iter().flatten().flatten().map(|e| e.path()).collect();
        match v.as_slice() {
            [one] if one.is_dir() => d = one.clone(),
            _ => break,
        }
    }
    d
}

/// Ce este fișierul sau dosarul primit și cum se instalează.
pub fn look(c: &Ctx, path: &Path, hint: Kind, asked: Option<&str>, direct: bool) -> Result<Look> {
    if !path.exists() {
        return err("file_missing", path.display());
    }
    let named = path.to_path_buf();
    let mut path = path.to_path_buf();
    let mut chosen = None;
    if media::ext(&path) == "zip" {
        let out = c.home.join("cache").join("kit").join(hash_id(&path.to_string_lossy().to_lowercase()));
        unzip(&path, &out)?;
        path = descend(out);
    }
    if path.is_dir() {
        // Un singur CD sau un set de dischete într-un dosar este chiar mediul.
        let v: Vec<PathBuf> = std::fs::read_dir(&path)?.flatten().map(|e| e.path()).collect();
        if !v.iter().any(|p| pc::is_program(p)) {
            if let Some(p) = v.iter().find(|p| media::ext(p) == "cue").or_else(|| v.iter().find(|p| media::ext(p) == "iso")).or_else(|| v.iter().filter(|p| is_floppy(p)).min()) {
                path = p.clone();
            }
        }
    }
    let e = media::ext(&path);
    let (medium, items, mut labels, auto);
    if path.is_dir() {
        let inf = std::fs::read_dir(&path)?.flatten().find(|e| e.file_name().eq_ignore_ascii_case("autorun.inf")).and_then(|e| std::fs::read(e.path()).ok());
        (items, labels, auto) = (dir_items(&path), vec![], inf.and_then(|b| autorun(&b)));
        medium = Medium::Dir(path.clone());
    } else if matches!(e.as_str(), "iso" | "cue") {
        let (i, label, a) = cd_items(&path)?;
        (items, labels, auto) = (i, vec![label.replace('_', " ")], a);
        medium = Medium::Cd(path.clone());
    } else if is_floppy(&path) {
        let set = floppy_set(&path);
        (items, labels, auto) = (floppy_items(&set[0]), vec![], None);
        medium = Medium::Floppies(set);
    } else if pc::is_program(&path) || e == "msi" {
        let root = path.parent().map(Path::to_path_buf).unwrap_or_default();
        // Instalatorul dintr-un subdosar al CD-ului are nevoie de tot CD-ul.
        let root = root.ancestors().take(3).find(|d| ["autorun.inf", "AUTORUN.INF", "Autorun.inf"].iter().any(|f| d.join(f).is_file())).map(Path::to_path_buf).unwrap_or(root);
        let rel = path.strip_prefix(&root).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        let info = if e == "msi" { Some(pc::ExeInfo { kind: ExeKind::Win32, year: Some(2002) }) } else { pc::exe_info(&path) };
        let Some(info) = info else { return err("not_program", path.display()) };
        chosen = Some(Item { path: rel, info });
        (items, labels, auto) = (dir_items(&root), vec![], None);
        medium = Medium::Dir(root);
    } else {
        return err("not_installer", path.display());
    }

    // Instalator sau joc gata instalat?
    let inst = match &chosen {
        Some(i) => (e == "msi" || is_installer(&i.path) || packed_installer(&path)).then(|| i.clone()),
        None => best_installer(&items, auto.as_deref()).cloned(),
    };
    let lower: Vec<String> = items.iter().filter_map(|i| i.path.rsplit('/').next()).map(str::to_lowercase).collect();
    // Un dosar cu jocul și un SETUP (de obicei pentru sunet), fără fișiere de kit, este un joc gata instalat.
    let game = items.iter().find(|i| !is_installer(&i.path) && !pc::NOT_MAIN.iter().any(|n| stem_is(&i.path, &[n])));
    let known = profiles::find_pc("", &lower).is_some_and(|p| p.x.iter().any(|x| lower.contains(x)));
    let playable = matches!(&medium, Medium::Dir(d) if game.is_some() && (known || !kit_files(d)));
    let inst = match inst {
        Some(i) if playable && (direct || chosen.is_none() && (known || stem_is(&i.path, &["setup"]))) => {
            chosen = game.cloned();
            None
        }
        i => i,
    };
    let main = inst.clone().or(chosen.clone()).or_else(|| items.iter().find(|i| !pc::NOT_MAIN.iter().any(|n| stem_is(&i.path, &[n]))).cloned());
    let Some(main) = main else { return err("no_program", named.display()) };

    // Numele: fișierul primit, dosarele de deasupra, eticheta discului.
    let mut tries = vec![];
    if chosen.is_none() || !is_installer(&named.to_string_lossy()) {
        tries.push(media::stem(&named));
    }
    tries.append(&mut labels);
    tries.extend(named.ancestors().skip(1).take(2).filter_map(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()));
    let parsed = tries.iter().find_map(|t| good_name(t));
    let prof = profiles::find_pc(parsed.as_ref().map(|p| p.title.as_str()).unwrap_or_default(), if inst.is_some() { &[] } else { &lower });
    let is_dos = dos(main.info.kind);
    let (mut machine, _) = pc::guess_machine(main.info);
    let mut opts = Opts::new();
    if let Some(p) = prof.filter(|p| (p.os == "dos") == is_dos) {
        machine = p.p.as_str();
        opts = pc::profile_opts(p);
    }
    let name = prof.map(|p| p.n.clone()).or(parsed.as_ref().map(|p| p.title.clone())).unwrap_or_else(|| names::parse(&media::stem(Path::new(&main.path))).title);
    let year = prof.map(|p| p.y).or(parsed.and_then(|p| p.year)).or(main.info.year);

    let has = |id: &str| c.engine(id).is_some();
    let (way, ways, mut need);
    if is_dos {
        (way, ways) = ("dos", vec!["dos"]);
        need = None;
    } else {
        let win16 = main.info.kind == ExeKind::Win16;
        // Programele pe 32 de biți merg direct. Cele pe 16 biți cer winevdm, iar pe Linux le știe Wine.
        let host_ok = if cfg!(windows) { !win16 || has("winevdm") } else { has("wine") };
        let vm = winbox::pick(&c.settings.vms, "win98").is_some() && has("86box");
        ways = ["vm", "host"].into_iter().filter(|w| *w == "vm" || host_ok).collect::<Vec<_>>();
        // Mașina emulată este numai rezerva pentru ce nu merge altfel.
        let auto_way = if host_ok { "host" } else { "vm" };
        way = ways.iter().copied().find(|w| Some(*w) == asked).unwrap_or(auto_way);
        need = match way {
            "vm" if !has("86box") => Some("86box"),
            "vm" if !vm => Some("windows"),
            _ => None,
        };
        if let Some(v) = winbox::pick(&c.settings.vms, "win98").filter(|_| way == "vm" && need.is_none()) {
            // Mașina este creată, dar Windows nu a fost încă instalat în ea.
            if winbox::version(Path::new(&v.path)).is_none() {
                need = Some("windows_setup");
            }
            machine = winbox::preset(Path::new(&v.path));
        }
    }
    Ok(Look { name, year, system: if is_dos { "dos" } else { "windows" }, machine: machine.into(), way, ways, installer: inst.map(|i| i.path), playable, need, from: named, medium, opts, kind: prof.map(|p| p.k).unwrap_or(hint) })
}

// ---------- Instalarea ----------

/// Ce se compară după ce mașina s-a închis.
#[derive(Debug, Clone)]
pub enum Before {
    Dos { root: PathBuf },
    Vm { vm: WinVm, files: HashSet<String> },
    Host { links: HashSet<PathBuf>, dirs: HashSet<PathBuf>, os: String, since: std::time::SystemTime },
}

#[derive(Debug, Clone)]
pub struct Pending {
    pub look: Look,
    pub before: Before,
}

fn slug(name: &str) -> String {
    let s = names::key(name).replace(' ', "-");
    if s.is_empty() { "joc".into() } else { s.chars().take(60).collect() }
}

/// Discul C: al unui joc DOS. Un nume deja folosit primește un număr, ca jocurile să nu se amestece.
fn dos_root(home: &Path, name: &str) -> PathBuf {
    let base = home.join("games").join(slug(name));
    (1..).map(|n| if n == 1 { base.clone() } else { base.with_file_name(format!("{}-{n}", slug(name))) }).find(|p| std::fs::read_dir(p).is_ok_and(|mut d| d.next().is_none()) || !p.exists()).unwrap_or(base)
}

/// Unde apar scurtăturile unui instalator și cât de adânc. Pe desktop, numai la suprafață:
/// dosarele utilizatorului de acolo pot fi uriașe.
fn start_menus(c: &Ctx) -> Vec<(PathBuf, u8)> {
    let var = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if cfg!(windows) {
        let mut v: Vec<(PathBuf, u8)> = ["APPDATA", "ProgramData"].iter().filter_map(|k| var(k)).map(|d| (d.join("Microsoft/Windows/Start Menu/Programs"), 4)).collect();
        v.extend(["USERPROFILE", "PUBLIC"].iter().filter_map(|k| var(k)).map(|d| (d.join("Desktop"), 0)));
        v
    } else {
        vec![(c.home.join("wine"), 12)]
    }
}

fn host_links(c: &Ctx) -> HashSet<PathBuf> {
    let mut v = vec![];
    for (d, deep) in start_menus(c) {
        crate::engines::lnk_files(&d, deep, &mut v);
    }
    v.into_iter().collect()
}

/// Dosarele în care se instalează de obicei, pentru programele care nu lasă nicio scurtătură.
fn host_dirs(c: &Ctx, os: &str) -> HashSet<PathBuf> {
    let drive = if cfg!(windows) { PathBuf::from(std::env::var_os("SystemDrive").unwrap_or_else(|| "C:".into())).join("\\") } else { c.home.join("wine").join(os).join("drive_c") };
    let sub = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    let mut v = sub(&drive);
    for d in ["Program Files", "Program Files (x86)", "Games", "GAMES", "Sierra"] {
        for p in sub(&drive.join(d)) {
            v.extend(sub(&p));
            v.push(p);
        }
    }
    v.into_iter().collect()
}

/// Dosarele și discurile date mașinii ca CD.
fn disc(m: &Medium) -> Option<PathBuf> {
    match m {
        Medium::Dir(p) | Medium::Cd(p) => Some(p.clone()),
        Medium::Floppies(_) => None,
    }
}

/// Dischetele pentru Windows: conținutul lor, într-un singur dosar.
fn merge_floppies(c: &Ctx, v: &[PathBuf]) -> Result<PathBuf> {
    let out = c.home.join("cache").join("kit").join(hash_id(&v[0].to_string_lossy()));
    std::fs::create_dir_all(&out)?;
    for p in v {
        Fat::floppy(p)?.copy_out(&out)?;
    }
    Ok(out)
}

/// Instalarea rulează în fereastra aplicației sau într-un program separat.
pub enum Step {
    Inside(Bundle),
    Process(launch::Plan),
}

pub fn start(c: &Ctx, l: Look, ask: &str) -> Result<(Step, Pending)> {
    if let Some(n) = l.need {
        return err(match n { "windows" => "vm_missing", "windows_setup" => "win_not_ready", _ => "engine_missing" }, n);
    }
    let Some(inst) = l.installer.clone() else { return err("no_installer", &l.name) };
    match l.way {
        "dos" => {
            let root = dos_root(c.home, &l.name);
            std::fs::create_dir_all(&root)?;
            let b = dosweb::install(&root, &l.medium, &inst, &l.machine, &l.opts)?;
            let step = if b.size() > dosweb::LIMIT { Step::Process(launch::dos_install(c, &root, &l.medium, &inst, &l.machine, &l.opts)?) } else { Step::Inside(b) };
            Ok((step, Pending { before: Before::Dos { root }, look: l }))
        }
        "vm" => {
            let want = l.opts.get("os").map(String::as_str).unwrap_or(if l.year.is_some_and(|y| y <= 1996) { "win95" } else { "win98" });
            let Some(vm) = winbox::pick(&c.settings.vms, want).cloned() else { return err("vm_missing", want) };
            let dir = Path::new(&vm.path);
            let files = winbox::snapshot(dir)?;
            let cd = match &l.medium {
                Medium::Floppies(v) => merge_floppies(c, v)?,
                m => disc(m).unwrap_or_default(),
            };
            let (cmd, at) = cd_cmd(&inst);
            winbox::arm(dir, Some(&winbox::Job { install: true, cmd, dir: at, title: "Retroteca".into(), ask: ask.into() }))?;
            let p = launch::windows_with_disc(c, &vm, Some(&cd))?;
            Ok((Step::Process(p), Pending { look: l, before: Before::Vm { vm, files } }))
        }
        _ => {
            // Un CD se pune în unitate; dischetele se adună într-un dosar.
            let image = match &l.medium {
                Medium::Floppies(v) => merge_floppies(c, v)?,
                Medium::Dir(p) | Medium::Cd(p) => p.clone(),
            };
            let tray = host::insert(&host::Disc { dir: launch::disc_dir(c, &image), image })?;
            let exe = tray.root.join(&inst);
            let os = l.opts.get("os").cloned().unwrap_or_else(|| if l.year.is_some_and(|y| y <= 2000) { "win98" } else { "winxp" }.into());
            let before = Before::Host { links: host_links(c), dirs: host_dirs(c, &os), os: os.clone(), since: std::time::SystemTime::now() };
            let mut p = launch::host_install(c, &exe, &os)?;
            p.tray = Some(tray.into());
            Ok((Step::Process(p), Pending { look: l, before }))
        }
    }
}

fn cd_cmd(rel: &str) -> (String, String) {
    let p = rel.replace('/', "\\");
    let dir = p.rsplit_once('\\').map(|x| x.0).unwrap_or_default();
    let bat = media::ext(Path::new(rel)) == "bat";
    (format!("{}?:\\{p}", if bat { "C:\\COMMAND.COM /C " } else { "" }), format!("?:\\{dir}"))
}

/// Un joc gata instalat ajunge pe raft fără nicio pornire.
pub fn ready(c: &Ctx, l: &Look) -> Result<Title> {
    let Medium::Dir(src) = &l.medium else { return err("no_installer", &l.name) };
    if l.way == "vm" {
        if let Some(n) = l.need {
            return err(match n { "windows" => "vm_missing", "windows_setup" => "win_not_ready", _ => "engine_missing" }, n);
        }
        let Some(vm) = winbox::pick(&c.settings.vms, l.opts.get("os").map(String::as_str).unwrap_or("win95")) else { return err("vm_missing", "win95") };
        let dir = Path::new(&vm.path);
        let before = winbox::snapshot(dir)?;
        winbox::put_dir(dir, src, &l.name)?;
        return vm_title(l, vm, &before).map_or_else(|| err("nothing_new", &l.name), Ok);
    }
    // Dosarul utilizatorului rămâne pe loc; numai ce vine dintr-o arhivă este ținut de aplicație.
    let kits = c.home.join("cache").join("kit");
    let dir = if src.starts_with(&kits) {
        let root = dos_root(c.home, &l.name);
        std::fs::create_dir_all(root.parent().unwrap_or(&root))?;
        let _ = std::fs::remove_dir(&root);
        std::fs::rename(src, &root)?;
        root
    } else {
        src.clone()
    };
    let Some(mut t) = pc::title_from(&dir, l.kind) else { return err("no_program", dir.display()) };
    t.name = l.name.clone();
    t.year = t.year.or(l.year);
    Ok(t)
}

/// Titlurile apărute după instalare. Gol înseamnă că nu s-a instalat nimic.
pub fn finish(c: &Ctx, p: &Pending) -> Result<Vec<Title>> {
    Ok(match &p.before {
        Before::Dos { root } => dos_finish(&p.look, root).into_iter().collect(),
        Before::Vm { vm, files } => vm_title(&p.look, vm, files).into_iter().collect(),
        Before::Host { links, dirs, os, since } => host_finish(c, &p.look, links, dirs, os, *since).into_iter().collect(),
    })
}

fn dos_finish(l: &Look, root: &Path) -> Option<Title> {
    let mut files = vec![];
    pc::walk(root, 8, &mut files);
    if files.is_empty() {
        // Instalarea a fost întreruptă: dosarele goale nu rămân în urmă.
        let _ = std::fs::remove_dir_all(root);
        return None;
    }
    // Dosarul jocului: cel cu cele mai multe programe, nu neapărat singurul.
    let tops: Vec<PathBuf> = std::fs::read_dir(root).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    let loose = files.iter().any(|f| f.parent() == Some(root) && pc::is_program(f));
    let dir = if loose || tops.is_empty() { root.to_path_buf() } else { descend(tops.into_iter().max_by_key(|d| files.iter().filter(|f| f.starts_with(d)).count())?) };
    let mut t = pc::title_from(&dir, l.kind)?;
    let known = profiles::find_pc("", &files.iter().filter_map(|f| f.file_name()).map(|n| n.to_string_lossy().to_lowercase()).collect::<Vec<_>>()).is_some();
    let rel = dir.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
    if !rel.is_empty() {
        t.exe = t.exe.map(|e| format!("{rel}/{e}"));
    }
    t.path = root.to_string_lossy().into_owned();
    t.id = hash_id(&format!("pc|{}|", t.path.to_lowercase()));
    if !known {
        t.name = l.name.clone();
        t.year = l.year.or(t.year);
        t.machine = l.machine.clone();
        t.opts.extend(l.opts.clone());
    }
    t.opts.insert("os".into(), "dos".into());
    // Jocul poate cere CD-ul și la pornire.
    t.media = match &l.medium {
        Medium::Cd(p) => vec![p.to_string_lossy().into_owned()],
        Medium::Dir(p) if dir_size(p) > FLOPPY => vec![p.to_string_lossy().into_owned()],
        _ => vec![],
    };
    Some(t)
}

pub const FLOPPY: u64 = 3 << 20;

pub fn dir_size(d: &Path) -> u64 {
    let mut v = vec![];
    pc::walk(d, 3, &mut v);
    v.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum()
}

/// Cât de mult pare un program jocul însuși, nu o unealtă de lângă el.
fn main_score(name: &str, exe: &str, group: &str, want: &str) -> i32 {
    let (n, g, w, s) = (names::key(name), names::key(group), names::key(want), media::stem(Path::new(&exe.replace('\\', "/"))).to_lowercase());
    let mut v = 0;
    if pc::NOT_MAIN.iter().any(|x| s.starts_with(x)) || ["uninstall", "readme", "read me", "help", "manual", "register", "remove", "web site", "editor", "setup", "config", "support", "dezinstal"].iter().any(|x| n.contains(x)) {
        v -= 100;
    }
    if !w.is_empty() && (n == w || n.contains(&w)) {
        v += 30;
    }
    if n == g {
        v += 20;
    }
    if n.starts_with("play ") || n.starts_with("launch ") {
        v += 15;
    }
    v - n.len() as i32 / 8
}

fn clean_name(l: &str, group: &str, want: &str) -> String {
    let n = l.trim_start_matches("Play ").trim_start_matches("Launch ").trim_start_matches("Shortcut to ").trim();
    let dull = |s: &str| good_name(s).is_none() || matches!(names::key(s).as_str(), "play" | "start" | "run" | "launch");
    [n, group, want].into_iter().find(|s| !dull(s)).unwrap_or(n).to_string()
}

fn vm_title(l: &Look, vm: &WinVm, before: &HashSet<String>) -> Option<Title> {
    let dir = Path::new(&vm.path);
    let v = winbox::installed(dir, before).ok()?;
    let p = v.iter().max_by_key(|p| main_score(&p.name, &p.exe, &p.group, &l.name))?;
    let raw = clean_name(&p.name, &p.group, &l.name);
    // Numele recunoscut din baza de titluri este mai bun decât eticheta scurtăturii.
    let prof = profiles::find_pc(&raw, &[]).or_else(|| profiles::find_pc(&l.name, &[])).filter(|p| p.os != "dos");
    let mut opts: Opts = prof.map(pc::profile_opts).unwrap_or_default();
    for (k, v) in [("os", vm.version.as_str()), ("vm", vm.version.as_str()), ("dir", p.dir.as_str()), ("vid", "svga")] {
        opts.insert(k.into(), v.into());
    }
    if !p.args.is_empty() {
        opts.insert("args".into(), p.args.clone());
    }
    opts.remove("ram");
    Some(Title {
        id: hash_id(&format!("vm|{}|{}", vm.version, p.exe.to_lowercase())),
        name: prof.map(|p| p.n.clone()).unwrap_or(raw),
        year: prof.map(|p| p.y).or(l.year),
        section: Section::Pc,
        kind: prof.map(|p| p.k).unwrap_or(l.kind),
        path: vm.path.clone(),
        exe: Some(p.exe.clone()),
        media: disc(&l.medium).filter(|_| l.installer.is_some()).map(|p| p.to_string_lossy().into_owned()).into_iter().collect(),
        extra: v.iter().filter(|x| x.exe != p.exe).map(|x| x.exe.clone()).take(20).collect(),
        alts: vec![],
        machine: winbox::preset(dir).into(),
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

fn host_finish(c: &Ctx, l: &Look, before: &HashSet<PathBuf>, dirs: &HashSet<PathBuf>, os: &str, since: std::time::SystemTime) -> Option<Title> {
    let drive = c.home.join("wine").join(os).join("drive_c");
    let real = |t: &str| {
        if cfg!(windows) {
            return PathBuf::from(t);
        }
        // Căile din Wine nu țin cont de litere mari, iar Linux ține.
        t.get(3..).unwrap_or_default().split('\\').fold(drive.clone(), |d, part| {
            std::fs::read_dir(&d).into_iter().flatten().flatten().find(|e| e.file_name().to_string_lossy().eq_ignore_ascii_case(part)).map(|e| e.path()).unwrap_or_else(|| d.join(part))
        })
    };
    // O reinstalare rescrie scurtăturile vechi, deci contează și data lor.
    let fresh = |p: &PathBuf| !before.contains(p) || p.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since);
    let mut v: Vec<(String, String, PathBuf, String)> = host_links(c)
        .iter()
        .filter(|p| fresh(p))
        .filter_map(|p| {
            let k = lnk::parse(&std::fs::read(p).ok()?)?;
            let exe = real(&k.target);
            (exe.is_file() && media::ext(&exe) == "exe").then(|| (media::stem(p), p.parent().and_then(|d| d.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), exe, k.args))
        })
        .collect();
    v.sort();
    let Some((name, group, exe, args)) = v.iter().max_by_key(|(n, g, e, _)| main_score(n, &e.to_string_lossy(), g, &l.name)) else {
        // Fără scurtături: dosarul nou apărut, cel mai de sus.
        let mut new: Vec<PathBuf> = host_dirs(c, os).difference(dirs).cloned().collect();
        new.sort_by_key(|p| p.components().count());
        let mut t = new.iter().find_map(|d| pc::title_from(d, l.kind))?;
        t.name = l.name.clone();
        return Some(host_title(l, t, os));
    };
    let mut t = pc::title_from(exe, l.kind)?;
    t.name = clean_name(name, if group == "Programs" || group == "Desktop" { "" } else { group }, &l.name);
    if !args.is_empty() {
        t.opts.insert("args".into(), args.clone());
    }
    Some(host_title(l, t, os))
}

fn host_title(l: &Look, mut t: Title, os: &str) -> Title {
    t.opts.insert("os".into(), os.into());
    // De aici se poate reinstala în mașina de rezervă, dacă jocul nu merge direct.
    t.opts.insert("src".into(), l.from.to_string_lossy().into_owned());
    t.year = l.year.or(t.year);
    if matches!(l.medium, Medium::Cd(_)) {
        t.media = disc(&l.medium).map(|p| p.to_string_lossy().into_owned()).into_iter().collect();
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{engines::Found, iso};

    fn exe(sig: &[u8]) -> Vec<u8> {
        let mut v = vec![0u8; 64];
        v[..2].copy_from_slice(b"MZ");
        v[60] = 64;
        v.extend_from_slice(sig);
        v.resize(200, 0);
        v
    }

    fn ctx<T>(home: &Path, f: impl FnOnce(&Ctx) -> T) -> T {
        let engines = ["dosbox", "86box"].map(|id| Found { id: id.into(), path: Some(format!("{id}.exe")), manual: false });
        f(&Ctx { home, settings: &Settings::default(), engines: &engines })
    }

    #[test]
    fn recognises_sources() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Nava Albastra (1993)");
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("INSTALL.EXE"), exe(b"xx")).unwrap();
        std::fs::write(d.join("SETUP.EXE"), exe(b"xx")).unwrap();
        // Joc gata instalat, cu SETUP pentru sunet.
        let g = t.path().join("Vulturul11a");
        std::fs::create_dir(&g).unwrap();
        std::fs::write(g.join("VULTUR.EXE"), exe(b"xx")).unwrap();
        std::fs::write(g.join("SETUP.EXE"), exe(b"xx")).unwrap();
        // Un CD cu instalator de Windows pornit prin autorun.
        let cd = t.path().join("Castelul.iso");
        std::fs::write(&cd, iso::tests::image(&[("PORNIRE.EXE", &exe(b"PE\0\0\x4c\x01\x01\x00\x00\x00\x00\x38")), ("AUTORUN.INF", b"[autorun]\r\nOPEN = pornire.exe /x\r\n")])).unwrap();
        ctx(t.path(), |c| {
            // Dublu-click pe instalator sau dosarul întreg: același rezultat.
            for p in [d.join("INSTALL.EXE"), d.clone()] {
                let l = look(c, &p, Kind::Game, None, false).unwrap();
                assert_eq!((l.name.as_str(), l.year, l.way, l.installer.as_deref(), l.need), ("Nava Albastra", Some(1993), "dos", Some("INSTALL.EXE"), None));
            }
            let l = look(c, &g, Kind::Game, None, false).unwrap();
            assert_eq!((l.name.as_str(), l.installer.as_deref(), l.playable), ("Vulturul", None, true));
            assert_eq!(look(c, &g.join("SETUP.EXE"), Kind::Game, None, false).unwrap().installer.as_deref(), Some("SETUP.EXE"));
            std::fs::write(g.join("DATA.Z"), "x").unwrap();
            assert_eq!(look(c, &g, Kind::Game, None, false).unwrap().installer.as_deref(), Some("SETUP.EXE"));
            let l = look(c, &cd, Kind::Game, None, false).unwrap();
            assert_eq!((l.name.as_str(), l.system, l.way, l.installer.as_deref(), l.need), ("Castelul", "windows", if cfg!(windows) { "host" } else { l.way }, Some("PORNIRE.EXE"), if cfg!(windows) { None } else { l.need }));
            assert_eq!(look(c, &t.path().join("lipsa.exe"), Kind::Game, None, false).unwrap_err().code, "file_missing");
            std::fs::write(t.path().join("poza.jpg"), "x").unwrap();
            assert_eq!(look(c, &t.path().join("poza.jpg"), Kind::Game, None, false).unwrap_err().code, "not_installer");
        });
    }

    #[test]
    fn dos_install_becomes_a_title() {
        let t = tempfile::tempdir().unwrap();
        let d = t.path().join("Nava Albastra");
        std::fs::create_dir(&d).unwrap();
        std::fs::write(d.join("INSTALL.EXE"), exe(b"xx")).unwrap();
        let home = t.path().join("home");
        ctx(&home, |c| {
            let (Step::Inside(b), p) = start(c, look(c, &d.join("INSTALL.EXE"), Kind::Game, None, false).unwrap(), "").unwrap() else { panic!() };
            let conf = &b.conf;
            assert!(conf.contains("mount a a -t floppy") && conf.contains("\na:\n") && conf.contains("INSTALL.EXE"), "{conf}");
            let Before::Dos { root } = &p.before else { panic!() };
            assert!(finish(c, &p).unwrap().is_empty() && !root.exists());
            // Instalatorul a creat C:\JOCURI\NAVA.
            let g = root.join("JOCURI").join("NAVA");
            std::fs::create_dir_all(&g).unwrap();
            std::fs::write(g.join("SETUP.EXE"), exe(b"xx")).unwrap();
            std::fs::write(g.join("NAVA.EXE"), exe(b"xx")).unwrap();
            let v = finish(c, &p).unwrap();
            assert_eq!((v[0].name.as_str(), v[0].exe.as_deref()), ("Nava Albastra", Some("JOCURI/NAVA/NAVA.EXE")));
            assert_eq!(launch::choose(c, &v[0]), ("builtin", true));
            let conf = dosweb::title(&v[0]).unwrap().conf;
            assert!(conf.contains("cd \\JOCURI\\NAVA\nNAVA.EXE\nx:\\fin.com"), "{conf}");
            // Același nume, instalat încă o dată, nu se amestecă.
            assert_ne!(&dos_root(c.home, "Nava Albastra"), root);
        });
    }

    #[test]
    fn floppies_in_order() {
        let t = tempfile::tempdir().unwrap();
        for n in ["Disk10.img", "Disk2.img", "Disk1.img", "Alt1.img"] {
            std::fs::write(t.path().join(n), vec![0; 360_000]).unwrap();
        }
        let v: Vec<String> = floppy_set(&t.path().join("Disk2.img")).iter().map(|p| media::stem(p)).collect();
        assert_eq!(v, ["Disk1", "Disk2", "Disk10"]);
    }
}
