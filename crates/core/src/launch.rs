//! Din titlu rezultă mașina, din mașină rezultă comanda emulatorului.

use crate::{engines::Found, host, install::{self, Medium}, media, model::*, pc, winbox};
use serde::Serialize;
use std::path::{Path, PathBuf};

pub struct Ctx<'a> {
    pub home: &'a Path,
    pub settings: &'a Settings,
    pub engines: &'a [Found],
}

impl Ctx<'_> {
    pub fn engine(&self, id: &str) -> Option<PathBuf> {
        self.engines.iter().find(|e| e.id == id).and_then(|e| e.path.clone()).map(PathBuf::from)
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub engine: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: Vec<(String, String)>,
    /// Fișiere de configurare scrise înainte de pornire.
    #[serde(skip)]
    pub files: Vec<(PathBuf, String)>,
    #[serde(skip)]
    pub ue2: Option<crate::ue2::Job>,
    /// Alte reglaje de compatibilitate, încercate pe rând dacă programul se prăbușește la pornire.
    #[serde(skip)]
    pub tries: Vec<(String, String)>,
    /// CD-ul pus în unitate cât rulează titlul.
    #[serde(skip)]
    pub disc: Option<host::Disc>,
    /// Discul pus deja în unitate de instalare.
    #[serde(skip)]
    pub tray: Option<std::sync::Arc<host::Tray>>,
    /// Dosarul jocului: lansatorul lui poate porni alt program de acolo și ieși.
    #[serde(skip)]
    pub root: Option<PathBuf>,
    /// Fereastra mașinii emulate ocupă tot ecranul, fără rame.
    #[serde(skip)]
    pub full: bool,
}

fn s(p: impl AsRef<Path>) -> String {
    p.as_ref().to_string_lossy().into_owned()
}

fn plan_for(engine: &str, program: PathBuf, args: Vec<String>) -> Plan {
    let cwd = program.parent().map(Path::to_path_buf).unwrap_or_default();
    Plan { engine: engine.into(), program, args, cwd, env: vec![], files: vec![], ue2: None, tries: vec![], disc: None, tray: None, root: None, full: false }
}

pub const DOS: &[&str] = &["dosbox-staging", "dosbox-x", "dosbox"];

/// Motoarele potrivite, în ordinea preferinței.
pub fn candidates(t: &Title) -> Vec<&'static str> {
    let os = t.opts.get("os").map(String::as_str).unwrap_or("dos");
    match (t.section, os) {
        // Instalat în mașina Windows, deci pornește numai acolo.
        (Section::Pc, _) if t.opts.contains_key("vm") => vec!["86box"],
        (Section::Pc, "dos") => [&["builtin"], DOS].concat(),
        (Section::Pc, "win31") if cfg!(windows) => vec!["winevdm", "86box"],
        (Section::Pc, "win31") => vec!["wine", "86box"],
        (Section::Pc, _) if cfg!(windows) => vec!["native", "86box"],
        (Section::Pc, _) => vec!["wine", "86box"],
        (Section::Spectrum, _) => match t.machine.as_str() {
            "zxnext" => vec!["zesarux", "cspect"],
            _ if builtin(t) => vec!["builtin", "fuse", "zesarux"],
            _ => vec!["fuse", "zesarux"],
        },
        (Section::Commodore, _) => match t.machine.as_str() {
            "c64u" => vec!["ue2"],
            "x16" if builtin(t) => vec!["builtin", "x16"],
            "x16" => vec!["x16"],
            _ if builtin(t) => vec!["builtin", "vice"],
            _ => vec!["vice"],
        },
    }
}

/// Titluri pe care le poate porni emulatorul din interfață, fără nimic instalat.
pub fn builtin(t: &Title) -> bool {
    let mut e = media::ext(Path::new(&t.path));
    if e == "zip" {
        let list = media::zip_images(Path::new(&t.path)).unwrap_or_default();
        e = list.first().map(|n| media::ext(Path::new(n))).unwrap_or_default();
    }
    match t.section {
        Section::Spectrum => matches!(t.machine.as_str(), "zx48" | "zx128" | "zxplus2" | "zxpentagon") && matches!(e.as_str(), "tap" | "tzx" | "z80" | "sna" | "szx"),
        Section::Commodore if t.machine == "x16" => cfg!(x16) && matches!(e.as_str(), "prg" | "crt"),
        Section::Commodore => t.machine == "c64" && matches!(e.as_str(), "prg" | "p00" | "t64" | "d64" | "crt"),
        Section::Pc => false,
    }
}

pub fn choose(c: &Ctx, t: &Title) -> (&'static str, bool) {
    let list = candidates(t);
    let has = |id: &str| matches!(id, "native" | "builtin") || c.engine(id).is_some();
    if let Some(e) = &t.engine {
        if let Some(id) = list.iter().find(|x| *x == e) {
            return (id, has(id));
        }
    }
    list.iter().find(|id| has(id)).map(|id| (*id, true)).unwrap_or((list[0], false))
}

pub fn plan(c: &Ctx, t: &Title) -> Result<Plan> {
    let (id, ready) = choose(c, t);
    if !ready {
        return err("engine_missing", id);
    }
    if !Path::new(&t.path).exists() {
        return err("file_missing", &t.path);
    }
    if t.section == Section::Pc {
        return match id {
            "native" | "winevdm" => native(c, t),
            "wine" => wine(c, t),
            "86box" => windows_title(c, t),
            _ => dos_title(c, id, t),
        };
    }
    let cache = c.home.join("cache").join(&t.id);
    let mut disks = vec![];
    for m in &t.media {
        disks.extend(media::unpack(Path::new(m), &cache).map_err(|e| Error { code: "bad_archive".into(), detail: e.to_string() })?);
    }
    if disks.is_empty() {
        disks = media::unpack(Path::new(&t.path), &cache)?;
    }
    let prog = c.engine(id).unwrap_or_default();
    let full = c.settings.fullscreen;
    let mut p = match id {
        "fuse" => Ok(fuse(prog, t, &disks[0], full)),
        "zesarux" => Ok(zesarux(prog, t, &disks[0], full)),
        "cspect" => Ok(cspect(prog, &disks[0], full)),
        "vice" => Ok(vice(prog, t, &disks, full, c.home)),
        "x16" => Ok(x16(prog, &disks[0], full)),
        "ue2" => crate::ue2::plan(c, prog, t, &disks),
        _ => err("engine_missing", id),
    }?;
    p.full = full;
    Ok(p)
}

// ---------- MS-DOS ----------

/// Nume 8.3, așa cum îl vede DOS. Coliziunile din același dosar primesc numere crescătoare.
fn dos_name(dir: &Path, name: &str) -> String {
    let short = |n: &str| -> Option<(String, String)> {
        let (b, e) = n.rsplit_once('.').unwrap_or((n, ""));
        let clean = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric() || "_-!#$%&~()@^{}'`".contains(*c)).collect::<String>().to_uppercase();
        let (cb, ce) = (clean(b), clean(e));
        let fits = cb.len() <= 8 && ce.len() <= 3 && cb.len() == b.chars().count() && ce.len() == e.chars().count();
        (!fits).then(|| (cb.chars().take(6).collect(), ce.chars().take(3).collect()))
    };
    let Some((b, e)) = short(name) else { return name.to_uppercase() };
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|x| x.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    let n = names.iter().filter(|x| short(x).is_some_and(|(xb, xe)| xb == b && xe == e)).position(|x| x == name).unwrap_or(0) + 1;
    if e.is_empty() { format!("{b}~{n}") } else { format!("{b}~{n}.{e}") }
}

/// Calea relativă, tradusă dosar cu dosar.
fn dos_path(root: &Path, rel: &str) -> (Vec<String>, String) {
    let mut dir = root.to_path_buf();
    let mut out = vec![];
    for part in rel.split('/').filter(|p| !p.is_empty()) {
        out.push(dos_name(&dir, part));
        dir.push(part);
    }
    let file = out.pop().unwrap_or_default();
    (out, file)
}

/// Comenzile care pornesc un program de pe unitatea dată.
pub fn dos_run(drive: &str, root: &Path, rel: &str, args: &str) -> Vec<String> {
    let (dirs, file) = dos_path(root, rel);
    let mut a = vec![format!("{drive}:")];
    if !dirs.is_empty() {
        a.push(format!("cd \\{}", dirs.join("\\")));
    }
    let call = if media::ext(Path::new(rel)) == "bat" { "call " } else { "" };
    a.push(format!("{call}{file} {args}").trim_end().to_string());
    a
}

pub fn dosbox_conf(machine: &str, o: &Opts, full: bool, autoexec: &[String]) -> String {
    let p = pc::preset(machine);
    let get = |k: &str, d: &str| o.get(k).cloned().unwrap_or_else(|| d.to_string());
    let ram = get("ram", &p.ram.to_string()).parse::<u32>().unwrap_or(p.ram).clamp(1, 63);
    let cycles = get("cycles", "");
    let cycles = match cycles.parse::<u32>() {
        Ok(n) => format!("fixed {n}"),
        // Viteza fixă ține jocurile sensibile la ritm; peste Pentium 166 se cere maximul.
        _ if p.cycles > 97_240 => "max".to_string(),
        _ => format!("fixed {}", p.cycles),
    };
    let video = if get("vid", "vga") == "ega" { "ega" } else { "svga_s3" };
    let snd = get("snd", "sb16");
    let (sb, opl) = match snd.as_str() {
        "speaker" => ("none", "none"),
        "adlib" => ("none", "opl2"),
        "sbpro" => ("sbpro2", "auto"),
        "gus" => ("none", "opl2"),
        _ => ("sb16", "auto"),
    };
    let core = if p.cycles >= 60_000 { "dynamic" } else { "auto" };
    let irq = get("irq", "7");
    let dma = get("dma", "1");
    format!(
        "# Scris de Retroteca la fiecare pornire.\n[sdl]\nfullscreen={full}\nfulldouble=true\noutput=opengl\nwindowresolution=1280x960\nautolock=true\n\n\
         [dosbox]\nmachine={video}\nmemsize={ram}\n\n[render]\naspect=true\n\n[cpu]\ncore={core}\ncputype=auto\ncycles={cycles}\n\n\
         [sblaster]\nsbtype={sb}\nsbbase=220\nirq={irq}\ndma={dma}\nhdma=5\noplmode={opl}\n\n[gus]\ngus={}\n\n[speaker]\npcspeaker=true\n\n[autoexec]\n@echo off\n{}\n",
        snd == "gus",
        autoexec.join("\n")
    )
}

fn dos_title(c: &Ctx, engine: &str, t: &Title) -> Result<Plan> {
    let root = Path::new(&t.path);
    let Some(rel) = t.exe.as_deref() else { return err("no_program", &t.name) };
    let mut a = vec![format!("mount c \"{}\"", s(root))];
    let discs: Vec<&String> = t.media.iter().filter(|m| Path::new(m).is_file()).collect();
    if !discs.is_empty() {
        let l: Vec<String> = discs.iter().map(|d| format!("\"{d}\"")).collect();
        a.push(format!("imgmount d {} -t iso", l.join(" ")));
    } else if let Some(d) = t.media.iter().find(|m| Path::new(m).is_dir()) {
        a.push(format!("mount d \"{d}\" -t cdrom"));
    }
    a.extend(dos_run("c", root, rel, t.opts.get("args").map(String::as_str).unwrap_or_default()));
    a.push("exit".into());
    let conf = c.home.join("machines").join(&t.id).join("dosbox.conf");
    let mut p = dosbox(c, engine, &conf);
    p.files.push((conf, dosbox_conf(&t.machine, &t.opts, c.settings.fullscreen, &a)));
    Ok(p)
}

/// Rulează instalatorul cu un C: gol, care devine discul jocului.
pub fn dos_install(c: &Ctx, root: &Path, m: &Medium, installer: &str, machine: &str, o: &Opts) -> Result<Plan> {
    let Some(engine) = DOS.iter().find(|e| c.engine(e).is_some()) else { return err("engine_missing", "dosbox-staging") };
    let mut a = vec![format!("mount c \"{}\" -freesize 1000", s(root))];
    let run = match m {
        Medium::Dir(d) => {
            let small = install::dir_size(d) <= install::FLOPPY;
            a.push(if small { format!("mount a \"{}\" -t floppy", s(d)) } else { format!("mount d \"{}\" -t cdrom", s(d)) });
            dos_run(if small { "a" } else { "d" }, d, installer, "")
        }
        Medium::Cd(p) => {
            a.push(format!("imgmount d \"{}\" -t iso", s(p)));
            dos_run("d", Path::new(""), installer, "")
        }
        Medium::Floppies(v) => {
            a.push(format!("imgmount a {} -t floppy", v.iter().map(|p| format!("\"{}\"", s(p))).collect::<Vec<_>>().join(" ")));
            dos_run("a", Path::new(""), installer, "")
        }
    };
    a.extend(run);
    a.push("exit".into());
    let conf = c.home.join("machines").join("instalare").join("dosbox.conf");
    let mut p = dosbox(c, engine, &conf);
    p.files.push((conf, dosbox_conf(machine, o, c.settings.fullscreen, &a)));
    Ok(p)
}

/// Instalatorul rulează în Windows-ul acestui calculator sau în Wine.
pub fn host_install(c: &Ctx, exe: &Path, os: &str) -> Result<Plan> {
    if media::ext(exe) == "bat" && !cfg!(windows) {
        return err("needs_vm", s(exe));
    }
    let msi = media::ext(exe) == "msi";
    if cfg!(windows) && pc::exe_info(exe).is_some_and(|i| i.kind == pc::ExeKind::Win16) {
        let Some(vdm) = c.engine("winevdm") else { return err("needs_vm", s(exe)) };
        let mut p = plan_for("winevdm", vdm, vec![s(exe)]);
        p.cwd = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        return Ok(p);
    }
    if cfg!(windows) {
        let bat = matches!(media::ext(exe).as_str(), "bat" | "cmd");
        let (prog, args) = if msi { ("msiexec.exe".into(), vec!["/i".into(), s(exe)]) } else if bat { ("cmd.exe".into(), vec!["/c".into(), s(exe)]) } else { (exe.to_path_buf(), vec![]) };
        let mut p = plan_for("native", prog, args);
        p.cwd = exe.parent().map(Path::to_path_buf).unwrap_or_default();
        return Ok(p);
    }
    let mut args = if msi { vec!["msiexec".to_string(), "/i".into()] } else { vec![] };
    args.push(s(exe));
    let Some(prog) = c.engine("wine") else { return err("engine_missing", "wine") };
    let mut p = plan_for("wine", prog, args);
    p.cwd = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    wine_env(c, &mut p, os)?;
    Ok(p)
}

fn wine_env(c: &Ctx, p: &mut Plan, os: &str) -> Result<()> {
    let prefix = c.home.join("wine").join(os);
    std::fs::create_dir_all(&prefix)?;
    p.env.push(("WINEPREFIX".into(), s(prefix)));
    p.env.push(("WINEDEBUG".into(), "-all".into()));
    // Fără întrebări despre Mono și Gecko și fără scurtături în meniul sistemului.
    p.env.push(("WINEDLLOVERRIDES".into(), "mscoree,mshtml,winemenubuilder.exe=d".into()));
    Ok(())
}

fn dosbox(c: &Ctx, engine: &str, conf: &Path) -> Plan {
    let mut args = vec!["-conf".to_string(), s(conf)];
    // Numai DOSBox clasic pe Windows deschide o fereastră de consolă separată.
    if engine == "dosbox" && cfg!(windows) {
        args.push("-noconsole".into());
    }
    if engine == "dosbox-x" {
        args.push("-fastlaunch".into());
    }
    plan_for(engine, c.engine(engine).unwrap_or_default(), args)
}

/// Terminal DOS liber: C: este al aplicației, D: este dosarul utilizatorului.
pub fn dos_session(c: &Ctx, machine: &str, folder: Option<&str>) -> Result<Plan> {
    let Some(engine) = DOS.iter().find(|e| c.engine(e).is_some()) else { return err("engine_missing", "dosbox-staging") };
    let drive = c.home.join("dos-c");
    std::fs::create_dir_all(&drive)?;
    let mut a = vec![format!("mount c \"{}\"", s(&drive))];
    if let Some(f) = folder {
        if !Path::new(f).is_dir() {
            return err("file_missing", f);
        }
        a.push(format!("mount d \"{f}\""));
    }
    a.push(if folder.is_some() { "d:".into() } else { "c:".into() });
    a.push("prompt $p$g".into());
    let conf = c.home.join("machines").join("dos").join("dosbox.conf");
    let mut p = dosbox(c, engine, &conf);
    p.files.push((conf, dosbox_conf(machine, &Opts::new(), c.settings.fullscreen, &a)));
    Ok(p)
}

// ---------- Programe Windows ----------

fn exe_path(t: &Title) -> Result<PathBuf> {
    match &t.exe {
        Some(e) => Ok(Path::new(&t.path).join(e)),
        None => err("no_program", &t.name),
    }
}

/// Reglajele de compatibilitate din Windows, de la cel mai obișnuit la cel mai prudent.
/// Modurile WIN95, WIN98 și WINXP cer drepturi de administrator la fiecare pornire, chiar și cu
/// RunAsInvoker; acestea nu cer.
pub const LAYERS: [&str; 5] = [
    "WinXPSP3VersionLie RunAsInvoker HIGHDPIAWARE DWM8And16BitMitigation",
    "WIN2000 RunAsInvoker HIGHDPIAWARE DWM8And16BitMitigation",
    "RunAsInvoker HIGHDPIAWARE DWM8And16BitMitigation 640X480",
    "WIN2000 RunAsInvoker HIGHDPIAWARE 16BITCOLOR",
    "WIN2000 RunAsInvoker HIGHDPIAWARE 256COLOR 640X480",
];

/// CD-ul titlului, dacă jocul îl cere și la pornire.
fn disc_of(c: &Ctx, t: &Title) -> Option<host::Disc> {
    let image = t.media.iter().map(PathBuf::from).find(|p| p.exists() && (p.is_dir() || matches!(media::ext(p).as_str(), "iso" | "cue")))?;
    Some(host::Disc { dir: disc_dir(c, &image), image })
}

pub fn disc_dir(c: &Ctx, image: &Path) -> PathBuf {
    c.home.join("cache").join("cd").join(hash_id(&s(image).to_lowercase()))
}

fn native(c: &Ctx, t: &Title) -> Result<Plan> {
    let exe = exe_path(t)?;
    let args: Vec<String> = t.opts.get("args").map(|a| a.split_whitespace().map(String::from).collect()).unwrap_or_default();
    match pc::exe_info(&exe).map(|i| i.kind) {
        Some(pc::ExeKind::Win32) => {}
        // Windows pe 64 de biți nu mai știe programe pe 16 biți; winevdm le traduce.
        Some(pc::ExeKind::Win16) => {
            let Some(vdm) = c.engine("winevdm") else { return err("needs_vm", s(&exe)) };
            let mut p = plan_for("winevdm", vdm, std::iter::once(s(&exe)).chain(args).collect());
            p.cwd = exe.parent().map(Path::to_path_buf).unwrap_or_default();
            return Ok(p);
        }
        _ => return err("needs_vm", s(&exe)),
    }
    let mut p = plan_for("native", exe, args);
    let mut l = LAYERS;
    // Reglajul care a mers data trecută este primul.
    if let Some(n) = t.opts.get("compat").and_then(|n| n.parse::<usize>().ok()).filter(|n| *n < l.len()) {
        l.rotate_left(n);
    }
    let mut l = l.into_iter().map(|x| ("__COMPAT_LAYER".to_string(), x.to_string()));
    p.env.extend(l.next());
    p.tries = l.collect();
    p.root = Some(PathBuf::from(&t.path));
    p.disc = disc_of(c, t);
    Ok(p)
}

fn wine(c: &Ctx, t: &Title) -> Result<Plan> {
    let exe = exe_path(t)?;
    let os = t.opts.get("os").cloned().unwrap_or_else(|| "winxp".into());
    let mut args = vec![s(&exe)];
    args.extend(t.opts.get("args").iter().flat_map(|a| a.split_whitespace().map(String::from)));
    let mut p = plan_for("wine", c.engine("wine").unwrap_or_default(), args);
    p.cwd = exe.parent().map(Path::to_path_buf).unwrap_or_default();
    wine_env(c, &mut p, &os)?;
    p.disc = disc_of(c, t);
    Ok(p)
}

/// Pornește mașina Windows direct în titlu. Un titlu neinstalat rulează de pe discul din unitatea CD.
fn windows_title(c: &Ctx, t: &Title) -> Result<Plan> {
    let os = t.opts.get("vm").or(t.opts.get("os")).map(String::as_str).unwrap_or("win98");
    let Some(vm) = winbox::pick(&c.settings.vms, os) else { return err("vm_missing", if os == "win95" { os } else { "win98" }) };
    let Some(exe) = &t.exe else { return err("no_program", &t.name) };
    let args = t.opts.get("args").map(|a| format!(" {a}")).unwrap_or_default();
    let (cmd, dir, cd) = if t.opts.contains_key("vm") {
        let cd = t.media.first().map(PathBuf::from).filter(|p| p.exists());
        (format!("{exe}{args}"), t.opts.get("dir").cloned().unwrap_or_default(), cd)
    } else {
        let p = exe.replace('/', "\\");
        let dir = p.rsplit_once('\\').map(|x| x.0).unwrap_or_default();
        (format!("?:\\{p}{args}"), format!("?:\\{dir}"), Some(PathBuf::from(&t.path)))
    };
    winbox::arm(Path::new(&vm.path), Some(&winbox::Job { install: false, cmd, dir, title: t.name.clone(), ask: String::new() }))?;
    windows_with_disc(c, vm, cd.as_deref())
}

/// Mașina Windows cu un disc (imagine sau dosar) în unitatea CD.
pub fn windows_with_disc(c: &Ctx, vm: &WinVm, cd: Option<&Path>) -> Result<Plan> {
    let mut p = box_plan(c, vm, true)?;
    let cfg = Path::new(&vm.path).join("86box.cfg");
    let text = std::fs::read_to_string(&cfg)?;
    p.files.push((cfg, set_cfg(&text, "Floppy and CD-ROM drives", "cdrom_01_image_path", &cd.map(|d| s(d).replace('\\', "/")).unwrap_or_default())));
    Ok(p)
}

/// Schimbă o singură cheie dintr-un `86box.cfg`, fără să atingă restul.
pub fn set_cfg(text: &str, section: &str, key: &str, value: &str) -> String {
    let (mut out, mut inside, mut done) = (vec![], false, false);
    for l in text.lines() {
        if l.trim_start_matches('\u{feff}').starts_with('[') {
            if inside && !done {
                out.push(format!("{key} = {value}"));
                done = true;
            }
            inside = l.trim().ends_with(&format!("[{section}]"));
        } else if inside && l.split('=').next().map(str::trim) == Some(key) {
            if !done {
                out.push(format!("{key} = {value}"));
                done = true;
            }
            continue;
        }
        out.push(l.to_string());
    }
    if !done {
        if !inside {
            out.push(format!("[{section}]"));
        }
        out.push(format!("{key} = {value}"));
    }
    out.join("\n") + "\n"
}

/// Desktopul Windows, fără nicio comandă la pornire.
pub fn windows_session(c: &Ctx, vm: &WinVm) -> Result<Plan> {
    if vm.engine == "86box" && !vm.attached && winbox::version(Path::new(&vm.path)).is_some() {
        winbox::arm(Path::new(&vm.path), None)?;
    }
    box_plan(c, vm, c.settings.fullscreen)
}

fn box_plan(c: &Ctx, vm: &WinVm, full: bool) -> Result<Plan> {
    let Some(prog) = c.engine(&vm.engine) else { return err("engine_missing", &vm.engine) };
    if !Path::new(&vm.path).is_dir() {
        return err("file_missing", &vm.path);
    }
    if vm.engine == "86box" {
        let mut args = vec!["--vmpath".to_string(), vm.path.clone()];
        if full {
            args.push("--fullscreen".into());
        }
        return Ok(plan_for("86box", prog, args));
    }
    Ok(qemu(prog, vm, full))
}

fn qemu(prog: PathBuf, vm: &WinVm, full: bool) -> Plan {
    let xp = vm.version == "winxp";
    let audio = if cfg!(windows) { "dsound" } else { "sdl" };
    let mut a: Vec<String> = vec!["-name", if xp { "Windows XP" } else { "Windows 2000" }, "-machine", "pc"].into_iter().map(String::from).collect();
    for x in if cfg!(windows) { ["whpx", "tcg"] } else { ["kvm", "tcg"] } {
        a.extend(["-accel".into(), x.into()]);
    }
    let rest = [
        "-cpu", "pentium3", "-m", if xp { "512" } else { "256" }, "-vga", "cirrus", "-rtc", "base=localtime", "-usb", "-device", "usb-tablet",
        "-nic", "user,model=rtl8139", "-boot", "order=cd", "-device", if xp { "AC97,audiodev=a0" } else { "ES1370,audiodev=a0" },
    ];
    a.extend(rest.into_iter().map(String::from));
    a.extend(["-audiodev".into(), format!("{audio},id=a0")]);
    // Virgulele din cale se dublează în sintaxa QEMU.
    a.extend(["-drive".into(), format!("file={},if=ide,index=0,format=qcow2", s(Path::new(&vm.path).join("disk.qcow2")).replace(',', ",,"))]);
    if let Some(iso) = vm.iso.as_ref().filter(|i| Path::new(i).is_file()) {
        a.extend(["-drive".into(), format!("file={},media=cdrom,index=2", iso.replace(',', ",,"))]);
    }
    if full {
        a.push("-full-screen".into());
    }
    plan_for("qemu", prog, a)
}

/// Pregătește o mașină Windows nouă: discul gol și configurația potrivită versiunii.
pub fn prepare_windows(c: &Ctx, version: &str, iso: Option<String>, floppy: Option<String>) -> Result<WinVm> {
    let engine = if matches!(version, "win2000" | "winxp") { "qemu" } else { "86box" };
    let Some(prog) = c.engine(engine) else { return err("engine_missing", engine) };
    let dir = c.home.join("machines").join(version);
    std::fs::create_dir_all(&dir)?;
    if engine == "qemu" {
        let disk = dir.join("disk.qcow2");
        if !disk.exists() {
            let img = prog.with_file_name(if cfg!(windows) { "qemu-img.exe" } else { "qemu-img" });
            let mut cmd = std::process::Command::new(img);
            cmd.args(["create", "-f", "qcow2"]).arg(&disk).arg("20G");
            let o = crate::process::quiet(&mut cmd).output()?;
            if !o.status.success() {
                return err("disk_create", String::from_utf8_lossy(&o.stderr));
            }
        }
    } else {
        let cfg = dir.join("86box.cfg");
        // O mașină deja instalată își păstrează configurația.
        if !cfg.exists() {
            std::fs::write(&cfg, box_cfg(version, iso.as_deref(), floppy.as_deref()))?;
        } else if let Some(i) = &iso {
            let t = std::fs::read_to_string(&cfg)?;
            std::fs::write(&cfg, set_cfg(&t, "Floppy and CD-ROM drives", "cdrom_01_image_path", &i.replace('\\', "/")))?;
        }
    }
    Ok(WinVm { version: version.into(), engine: engine.into(), path: s(dir), attached: false, iso })
}

pub fn box_cfg(version: &str, iso: Option<&str>, floppy: Option<&str>) -> String {
    struct M {
        machine: &'static str,
        family: &'static str,
        speed: u32,
        multi: &'static str,
        ram: u32,
        gfx: &'static str,
        voodoo: bool,
        cyl: u32,
        ps2: bool,
    }
    let m = match version {
        "win31" => M { machine: "ami495", family: "i486dx2", speed: 66_666_666, multi: "2", ram: 16384, gfx: "et4000w32p_vlb", voodoo: false, cyl: 1023, ps2: false },
        "win95" => M { machine: "p55tvp4", family: "pentium_p54c", speed: 133_333_333, multi: "2", ram: 65536, gfx: "s3_trio64v2_dx_pci", voodoo: false, cyl: 4161, ps2: true },
        _ => M { machine: "p2bls", family: "pentium2_deschutes", speed: 300_000_000, multi: "4.5", ram: 131072, gfx: "voodoo3_3k_agp", voodoo: false, cyl: 16383, ps2: true },
    };
    let win31 = version == "win31";
    let path = |p: Option<&str>| p.unwrap_or_default().replace('\\', "/");
    let mut c = format!(
        "[General]\nconfirm_exit = 0\n\n[Machine]\nmachine = {}\ncpu_family = {}\ncpu_speed = {}\ncpu_multi = {}\ncpu_use_dynarec = 1\nfpu_type = internal\nmem_size = {}\n\n[Video]\ngfxcard = {}\n{}\n",
        m.machine, m.family, m.speed, m.multi, m.ram, m.gfx, if m.voodoo { "voodoo = 1\n" } else { "" }
    );
    c += &format!("[Input devices]\nmouse_type = {}\n\n[Sound]\nsndcard = sb16\n\n", if m.ps2 { "ps2" } else { "msserial" });
    if win31 {
        c += "[Storage controllers]\nhdc = ide_vlb\n\n";
    } else {
        c += "[Network]\nnet_01_card = rtl8139c+\nnet_01_net_type = slirp\n\n";
    }
    c += &format!("[Hard disks]\nhdd_01_parameters = 63, 16, {}, 0, ide\nhdd_01_fn = c.img\nhdd_01_ide_channel = 0:0\nhdd_01_speed = ramdisk\n\n", m.cyl);
    c += "[Floppy and CD-ROM drives]\nfdd_01_type = 35_2hd\n";
    if floppy.is_some() {
        c += &format!("fdd_01_fn = {}\n", path(floppy));
    }
    c += &format!("cdrom_01_parameters = 1, atapi\ncdrom_01_ide_channel = {}\ncdrom_01_speed = 24\n", if win31 { "0:1" } else { "1:0" });
    if iso.is_some() {
        c += &format!("cdrom_01_image_path = {}\n", path(iso));
    }
    c
}

// ---------- ZX Spectrum ----------

fn fuse(prog: PathBuf, t: &Title, f: &Path, full: bool) -> Plan {
    let m = match t.machine.as_str() {
        "zx128" => "128",
        "zxplus2" => "plus2",
        "zxplus3" => "plus3",
        "zxpentagon" => "pentagon",
        _ => "48",
    };
    let mut a = vec!["--machine".to_string(), m.into(), "--auto-load".into(), "--traps".into(), "--fastload".into(), "--accelerate-loader".into(), "--no-confirm-actions".into()];
    if full {
        a.push("--full-screen".into());
    }
    a.push(s(f));
    plan_for("fuse", prog, a)
}

fn zesarux(prog: PathBuf, t: &Title, f: &Path, full: bool) -> Plan {
    let m = match t.machine.as_str() {
        "zx128" => "128k",
        "zxplus2" => "P2",
        "zxplus3" => "P340",
        "zxpentagon" => "Pentagon",
        "zxnext" => "TBBlue",
        _ => "48k",
    };
    // Se vede numai ecranul calculatorului: fără meniu, subsol și mesaje. Tasta care ar deschide
    // meniul închide jocul.
    let mut a: Vec<String> = ["--noconfigfile", "--nosplash", "--nowelcomemessage", "--quickexit", "--disablefooter", "--disablemenuandexit", "--stats-send-already-asked", "--stats-disable-check-updates", "--stats-disable-check-yesterday-users", "--machine", m].map(String::from).into();
    if m == "TBBlue" {
        // Direct în modul Next, fără card SD; fișierele de lângă joc se citesc din dosarul lui.
        a.extend(["--tbblue-fast-boot-mode", "--tbblue-autoconfigure-sd-already-asked", "--realvideo", "--enable-divmmc", "--enable-esxdos-handler", "--esxdos-root-dir"].map(String::from));
        a.push(s(f.parent().unwrap_or(Path::new("."))));
    }
    if full {
        a.push("--fullscreen".into());
    }
    a.push(s(f));
    plan_for("zesarux", prog, a)
}

fn cspect(prog: PathBuf, f: &Path, full: bool) -> Plan {
    let dir = s(f.parent().unwrap_or(Path::new(".")));
    let mut a = vec!["-zxnext".to_string(), "-nextrom".into(), "-w3".into()];
    if full {
        a.push("-fullscreen".into());
    }
    a.push(format!("-mmc={dir}{}", std::path::MAIN_SEPARATOR));
    a.push(s(f));
    if cfg!(windows) {
        plan_for("cspect", prog, a)
    } else {
        // Pe Linux CSpect rulează prin Mono.
        let mut p = plan_for("cspect", prog.clone(), vec![]);
        p.program = "mono".into();
        p.args = std::iter::once(s(prog)).chain(a).collect();
        p
    }
}

// ---------- Commodore ----------

fn vice(prog: PathBuf, t: &Title, disks: &[PathBuf], full: bool, home: &Path) -> Plan {
    let exe = match t.machine.as_str() {
        "c128" => "x128",
        "vic20" => "xvic",
        _ => "x64sc",
    };
    let prog = prog.with_file_name(if cfg!(windows) { format!("{exe}.exe") } else { exe.into() });
    let ntsc = t.opts.get("video").is_some_and(|v| v == "ntsc");
    let mut a: Vec<String> = vec!["+confirmonexit".into(), "+saveres".into()];
    a.push(if ntsc { "-ntsc" } else { "-pal" }.into());
    if exe != "xvic" {
        if let Some(sid) = t.opts.get("sid") {
            a.extend(["-sidmodel".into(), if sid == "8580" { "1" } else { "0" }.into()]);
        }
        if let Some(r) = t.opts.get("reu").filter(|r| *r != "0") {
            a.extend(["-reu".into(), "-reusize".into(), r.clone()]);
        }
    }
    if full {
        a.push("-fullscreen".into());
    }
    let mut files = vec![];
    if disks.len() > 1 {
        let l = home.join("machines").join(&t.id).join("discuri.vfl");
        files.push((l.clone(), format!("# Vice fliplist file\n\nUNIT 8\n{}\n", disks.iter().map(s).collect::<Vec<_>>().join("\n"))));
        a.extend(["-flipname".into(), s(l)]);
    }
    a.extend(["-autostart-warp".into(), "-autostart".into(), s(&disks[0])]);
    let mut p = plan_for("vice", prog, a);
    p.files = files;
    p
}

fn x16(prog: PathBuf, f: &Path, full: bool) -> Plan {
    let mut a = vec!["-scale".to_string(), "2".into()];
    if full {
        a.push("-fullscreen".into());
    }
    if media::ext(f) == "crt" {
        a.extend(["-cart".into(), s(f)]);
    } else {
        a.extend(["-fsroot".into(), s(f.parent().unwrap_or(Path::new("."))), "-prg".into(), s(f), "-run".into()]);
    }
    plan_for("x16", prog, a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eight_dot_three() {
        let d = tempfile::tempdir().unwrap();
        for n in ["DOOM.EXE", "Long Game Name.exe", "LongGame2.exe"] {
            std::fs::write(d.path().join(n), "").unwrap();
        }
        assert_eq!(dos_name(d.path(), "doom.exe"), "DOOM.EXE");
        assert_eq!(dos_name(d.path(), "Long Game Name.exe"), "LONGGA~1.EXE");
        assert_eq!(dos_name(d.path(), "LongGame2.exe"), "LONGGA~2.EXE");
    }

    #[test]
    fn cfg_edit_keeps_the_rest() {
        let t = "[A]\nx = 1\n[Floppy and CD-ROM drives]\ncdrom_01_image_path = vechi\ny = 2\n";
        let r = set_cfg(t, "Floppy and CD-ROM drives", "cdrom_01_image_path", "nou");
        assert_eq!(r, "[A]\nx = 1\n[Floppy and CD-ROM drives]\ncdrom_01_image_path = nou\ny = 2\n");
        assert!(set_cfg("[A]\n", "B", "k", "v").ends_with("[B]\nk = v\n"));
    }

    #[test]
    fn dos_speed_and_sound() {
        let mut o = Opts::new();
        o.insert("snd".into(), "adlib".into());
        o.insert("ram".into(), "128".into());
        let c = dosbox_conf("286-12", &o, false, &["dir".into()]);
        assert!(c.contains("cycles=fixed 1510") && c.contains("oplmode=opl2") && c.contains("memsize=63") && c.ends_with("dir\n"));
        assert!(dosbox_conf("p4-2400", &Opts::new(), true, &[]).contains("cycles=max"));
    }
}
