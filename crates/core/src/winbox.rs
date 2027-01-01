//! Mașina Windows 95/98 din 86Box: primește o comandă, o rulează la pornire și spune ce s-a instalat.
//! Totul trece prin discul ei, citit și scris cât timp mașina este oprită.

use crate::{disk::{Fat, Node}, launch::set_cfg, lnk, media, model::*, names, process::Stage};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

const AGENT: &[u8] = include_bytes!("../data/retro.exe");
const RUN: &str = "C:\\RETRO\\RETRO.EXE";
const HDD: &str = "Hard disks";

pub struct Job {
    pub install: bool,
    /// „?:\” înseamnă discul din unitatea CD.
    pub cmd: String,
    pub dir: String,
    pub title: String,
    pub ask: String,
}

pub fn get_cfg(text: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for l in text.lines() {
        let l = l.trim_start_matches('\u{feff}').trim();
        if l.starts_with('[') {
            inside = l == format!("[{section}]");
        } else if inside {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == key {
                    return Some(v.trim().to_string()).filter(|v| !v.is_empty());
                }
            }
        }
    }
    None
}

fn hdd(vm: &Path) -> Result<PathBuf> {
    let t = std::fs::read_to_string(vm.join("86box.cfg"))?;
    match get_cfg(&t, HDD, "hdd_01_fn") {
        // `join` păstrează o cale absolută așa cum este.
        Some(f) => Ok(vm.join(f)),
        None => err("win_not_ready", vm.display()),
    }
}

fn open(vm: &Path, write: bool) -> Result<Fat> {
    Fat::open(&hdd(vm)?, write).map_err(|e| Error { code: "win_not_ready".into(), detail: e.to_string() })
}

fn windir(f: &Fat) -> String {
    let t = f.read("MSDOS.SYS").unwrap_or_default();
    let t = String::from_utf8_lossy(&t).into_owned();
    let d = t.lines().find_map(|l| l.trim().split_once('=').filter(|(k, _)| k.trim().eq_ignore_ascii_case("WinDir")).map(|(_, v)| v.trim().to_string()));
    d.and_then(|d| d.get(3..).map(|d| d.replace('\\', "/"))).filter(|d| !d.is_empty()).unwrap_or_else(|| "WINDOWS".into())
}

/// Versiunea de Windows instalată pe disc.
pub fn version(vm: &Path) -> Option<&'static str> {
    let f = open(vm, false).ok()?;
    f.read(&format!("{}/WIN.INI", windir(&f)))?;
    let t = f.read("MSDOS.SYS").unwrap_or_default();
    let t = String::from_utf8_lossy(&t).to_lowercase();
    Some(if t.contains("winver=4.1") || t.contains("winver=4.9") { "win98" } else if t.contains("windir=") { "win95" } else { "win31" })
}

/// Pune sau scoate ajutorul din linia `run=` a secțiunii `[windows]`, fără să atingă restul.
fn run_line(text: &[u8], on: bool) -> Vec<u8> {
    let (mut out, mut inside, mut done): (Vec<Vec<u8>>, _, _) = (vec![], false, false);
    for l in text.split(|b| *b == b'\n') {
        let l = l.strip_suffix(b"\r").unwrap_or(l);
        let low = String::from_utf8_lossy(l).trim().to_lowercase();
        if low.starts_with('[') {
            if inside && !done && on {
                out.push(format!("run={RUN}").into());
                done = true;
            }
            inside = low == "[windows]";
        } else if inside && low.starts_with("run=") && !done {
            let old: Vec<u8> = l[l.iter().position(|b| *b == b'=').unwrap_or(0) + 1..].to_vec();
            let keep: Vec<&[u8]> = old.split(|b| *b == b' ').filter(|w| !w.is_empty() && !w.eq_ignore_ascii_case(RUN.as_bytes())).collect();
            let mut v = b"run=".to_vec();
            v.extend(keep.iter().copied().chain(on.then_some(RUN.as_bytes())).collect::<Vec<_>>().join(&b' '));
            out.push(v);
            done = true;
            continue;
        }
        out.push(l.to_vec());
    }
    out.join(&b"\r\n"[..])
}

/// La prima pornire, Windows ar opri totul cu un mesaj despre ora de vară. REGEDIT merge și în DOS,
/// deci setarea ajunge în registru înainte ca Windows să pornească.
fn quiet_start(f: &Fat) -> Result<()> {
    let old = f.read("AUTOEXEC.BAT").unwrap_or_default();
    if String::from_utf8_lossy(&old).contains("RETRO.REG") {
        return Ok(());
    }
    let w = guest(&windir(f));
    let reg = "REGEDIT4\r\n\r\n[HKEY_LOCAL_MACHINE\\System\\CurrentControlSet\\control\\TimeZoneInformation]\r\n\"DisableAutoDaylightTimeSet\"=dword:00000001\r\n\r\n";
    f.write("RETRO/RETRO.REG", reg.as_bytes())?;
    let head = format!("@IF EXIST C:\\RETRO\\RETRO.REG {w}\\REGEDIT.EXE /L:{w}\\SYSTEM.DAT /R:{w}\\USER.DAT C:\\RETRO\\RETRO.REG >NUL\r\n@IF EXIST C:\\RETRO\\RETRO.REG DEL C:\\RETRO\\RETRO.REG\r\n");
    f.write("AUTOEXEC.BAT", &[head.as_bytes(), &old].concat())
}

/// Pregătește discul pentru următoarea pornire. Fără `job`, Windows pornește obișnuit.
pub fn arm(vm: &Path, job: Option<&Job>) -> Result<()> {
    let f = open(vm, true)?;
    let ini = format!("{}/WIN.INI", windir(&f));
    let Some(text) = f.read(&ini) else { return err("win_not_ready", &ini) };
    let new = run_line(&text, job.is_some());
    if new != text {
        f.write(&ini, &new)?;
    }
    if let Some(j) = job {
        quiet_start(&f)?;
        if f.read("RETRO/RETRO.EXE").as_deref() != Some(AGENT) {
            f.write("RETRO/RETRO.EXE", AGENT)?;
        }
        let t = format!("[job]\r\nmode={}\r\ncmd={}\r\ndir={}\r\ntitle={}\r\nask={}\r\n", if j.install { "install" } else { "run" }, j.cmd, j.dir, names::ascii(&j.title), names::ascii(&j.ask));
        f.write("RETRO/JOB.INI", t.as_bytes())?;
        // Fără ScanDisk la pornire după o închidere din butonul ferestrei.
        if let Some(sys) = f.read("MSDOS.SYS") {
            let t = String::from_utf8_lossy(&sys).to_lowercase();
            if t.contains("[options]") && !t.contains("autoscan") {
                let at = t.find("[options]").unwrap_or(0) + 9;
                f.write("MSDOS.SYS", &[&sys[..at], b"\r\nAutoScan=0", &sys[at..]].concat())?;
            }
        }
    }
    f.close()
}

/// Unde a ajuns mașina, citit de pe discul ei.
pub fn stage(vm: &Path) -> Stage {
    let Ok(f) = open(vm, false) else { return Stage::Booting };
    let t = f.read("RETRO/JOB.INI").map(|t| String::from_utf8_lossy(&t).to_lowercase()).unwrap_or_default();
    match () {
        // Windows s-a închis corect, deci fereastra se poate închide.
        _ if t.contains("done=1") && f.clean() => Stage::Off,
        _ if t.contains("done=1") => Stage::Closing,
        _ if t.contains("started=1") => Stage::On,
        _ => Stage::Booting,
    }
}

/// O scurtătură rescrisă de o reinstalare este nouă, deci la ea contează și data.
fn mark(n: &Node) -> String {
    let p = n.path.to_lowercase();
    if p.ends_with(".lnk") || p.ends_with(".pif") { format!("{p}|{}", n.stamp) } else { p }
}

/// Fișierele după care se vede ce a adus o instalare.
pub fn snapshot(vm: &Path) -> Result<HashSet<String>> {
    Ok(open(vm, false)?.files(&["lnk", "pif", "exe", "com", "bat"]).iter().map(mark).collect())
}

#[derive(Debug, Clone, PartialEq)]
pub struct Prog {
    pub name: String,
    /// Grupul din meniul Start.
    pub group: String,
    /// Căi 8.3, ca să nu depindă de ghilimele.
    pub exe: String,
    pub dir: String,
    pub args: String,
}

fn guest(p: &str) -> String {
    format!("C:\\{}", p.replace('/', "\\"))
}

/// Programele noi: din scurtăturile create de instalator, altfel din fișierele apărute pe disc.
pub fn installed(vm: &Path, before: &HashSet<String>) -> Result<Vec<Prog>> {
    let f = open(vm, false)?;
    let win = windir(&f).to_lowercase();
    let all = f.files(&["lnk", "pif", "exe", "com", "bat"]);
    let fresh = |n: &&Node| !before.contains(&mark(n));
    let find = |p: &str| {
        let p = p.get(3..).unwrap_or_default().replace('\\', "/").to_lowercase();
        all.iter().find(|n| n.path.to_lowercase() == p || n.short.to_lowercase() == p)
    };
    let mut out: Vec<Prog> = vec![];
    let links = all.iter().filter(fresh).filter(|n| matches!(media::ext(Path::new(&n.path)).as_str(), "lnk" | "pif"));
    for n in links {
        let Some(l) = f.read(&n.path).and_then(|d| lnk::parse(&d)) else { continue };
        let Some(exe) = find(&l.target) else { continue };
        if !matches!(media::ext(Path::new(&exe.path)).as_str(), "exe" | "com" | "bat") || exe.path.to_lowercase().starts_with(&format!("{win}/")) {
            continue;
        }
        let parts: Vec<&str> = n.path.split('/').collect();
        // …/Start Menu/Programs/<grup>/<nume>.lnk; pe desktop nu există grup.
        let group = if parts.len() > 4 { parts[parts.len() - 2].to_string() } else { String::new() };
        let exe_s = guest(&exe.short);
        let p = Prog { name: media::stem(Path::new(&n.path)), group, dir: exe_s.rsplit_once('\\').map(|x| x.0.to_string()).unwrap_or_default(), exe: exe_s, args: l.args };
        match out.iter_mut().find(|o| o.exe == p.exe && o.args == p.args) {
            Some(o) if o.group.is_empty() => *o = p,
            Some(_) => {}
            None => out.push(p),
        }
    }
    if out.is_empty() {
        for n in all.iter().filter(fresh) {
            let low = n.path.to_lowercase();
            if media::ext(Path::new(&low)) == "exe" && !low.starts_with(&format!("{win}/")) && !low.starts_with("retro/") {
                let exe = guest(&n.short);
                let dir = n.path.rsplit_once('/').map(|x| x.0).unwrap_or_default();
                out.push(Prog { name: media::stem(Path::new(&n.path)), group: dir.rsplit('/').next().unwrap_or_default().into(), dir: exe.rsplit_once('\\').map(|x| x.0.to_string()).unwrap_or_default(), exe, args: String::new() });
            }
        }
    }
    Ok(out)
}

/// Copiază pe discul mașinii un joc gata instalat. Întoarce dosarul lui, în forma 8.3.
pub fn put_dir(vm: &Path, src: &Path, name: &str) -> Result<String> {
    let f = open(vm, true)?;
    let mut files = vec![];
    crate::pc::walk(src, 12, &mut files);
    let total: u64 = files.iter().filter_map(|p| p.metadata().ok()).map(|m| m.len()).sum();
    if total + (8 << 20) > f.free() {
        return err("disk_full", format!("{} MB", total >> 20));
    }
    let short: String = names::ascii(name).to_uppercase().chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    let short = if short.is_empty() { "JOC".to_string() } else { short };
    for p in &files {
        let rel = p.strip_prefix(src).unwrap_or(p).to_string_lossy().replace('\\', "/");
        f.copy_in(p, &format!("JOCURI/{short}/{rel}"))?;
    }
    f.close()?;
    Ok(format!("C:\\JOCURI\\{short}"))
}

#[derive(Debug, Clone, Serialize)]
pub struct Seen {
    pub name: String,
    pub path: String,
    pub version: &'static str,
}

/// Mașinile 86Box deja făcute de utilizator, în dosarul obișnuit al programului.
pub fn seen() -> Vec<Seen> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).unwrap_or_default();
    let mut v: Vec<Seen> = std::fs::read_dir(home.join("86Box VMs")).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.join("86box.cfg").is_file())
        .filter_map(|p| Some(Seen { name: p.file_name()?.to_string_lossy().into_owned(), version: version(&p)?, path: p.to_string_lossy().into_owned() })).filter(|s| s.version != "win31").collect();
    v.sort_by(|a, b| b.version.cmp(a.version).then(a.name.cmp(&b.name)));
    v
}

/// Copiază mașina utilizatorului în dosarul aplicației. Originalul este numai citit.
pub fn adopt(src: &Path, home: &Path, known: &[WinVm]) -> Result<WinVm> {
    let Ok(mut cfg) = std::fs::read_to_string(src.join("86box.cfg")) else { return err("no_vm", src.display()) };
    let Some(v) = version(src) else { return err("win_not_ready", src.display()) };
    let dir = home.join("machines").join(v);
    let vm = WinVm { version: v.into(), engine: "86box".into(), path: dir.to_string_lossy().into_owned(), attached: false, iso: None };
    if dir.join("86box.cfg").exists() {
        // O copie scoasă din listă are poate jocuri instalate: se întoarce ea, nu se pierde.
        return if known.iter().any(|k| k.version == v) { err("vm_exists", v) } else { Ok(vm) };
    }
    // Se lucrează într-un dosar temporar, ca o copiere întreruptă să nu pară o mașină bună.
    let tmp = home.join("machines").join(format!("{v}.nou"));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("nvr"))?;
    for n in 1..=8 {
        let key = format!("hdd_0{n}_fn");
        let Some(f) = get_cfg(&cfg, HDD, &key) else { continue };
        let name = format!("disc{n}.{}", media::ext(Path::new(&f)));
        std::fs::copy(src.join(&f), tmp.join(&name))?;
        cfg = set_cfg(&cfg, HDD, &key, &name);
    }
    for e in std::fs::read_dir(src.join("nvr")).into_iter().flatten().flatten().filter(|e| e.path().is_file()) {
        std::fs::copy(e.path(), tmp.join("nvr").join(e.file_name()))?;
    }
    // `uuid` ar face 86Box să întrebe dacă mașina a fost mutată; discurile rămase în unități nu sunt ale jocului.
    cfg = cfg.lines().filter(|l| !["uuid", "fdd_01_fn", "fdd_02_fn", "cdrom_01_image_path"].contains(&l.split('=').next().unwrap_or_default().trim())).collect::<Vec<_>>().join("\n") + "\n";
    // Ceasul propriu evită mesajele despre ora de vară.
    cfg = set_cfg(&set_cfg(&cfg, "General", "time_sync", "disabled"), "General", "confirm_exit", "0");
    std::fs::write(tmp.join("86box.cfg"), cfg)?;
    if dir.exists() {
        std::fs::remove_dir(&dir)?;
    }
    std::fs::rename(&tmp, &dir)?;
    Ok(vm)
}

/// Mașina potrivită pentru un titlu: versiunea cerută, altfel cealaltă din familia 9x.
pub fn pick<'a>(vms: &'a [WinVm], want: &str) -> Option<&'a WinVm> {
    let ok = |v: &&WinVm| v.engine == "86box" && !v.attached;
    vms.iter().filter(ok).find(|v| v.version == want).or_else(|| ["win98", "win95"].iter().find_map(|w| vms.iter().filter(ok).find(|v| v.version == *w)))
}

/// Procesorul mașinii, ca profil cunoscut de interfață.
pub fn preset(vm: &Path) -> &'static str {
    let t = std::fs::read_to_string(vm.join("86box.cfg")).unwrap_or_default();
    let mhz = get_cfg(&t, "Machine", "cpu_speed").and_then(|s| s.parse::<u32>().ok()).unwrap_or(200_000_000) / 1_000_000;
    let family = get_cfg(&t, "Machine", "cpu_family").unwrap_or_default();
    match () {
        _ if family.starts_with("pentium3") => "p3-600",
        _ if family.starts_with("pentium2") || family.starts_with("pentiumpro") => if mhz > 375 { "p2-450" } else { "p2-300" },
        _ if family.contains("486") => if mhz > 80 { "486dx4-100" } else { "486dx2-66" },
        _ => match mhz {
            0..=87 => "p75",
            88..=116 => "p100",
            117..=150 => "p133",
            151..=183 => "p166mmx",
            _ => "p200mmx",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vm(dir: &Path) {
        std::fs::create_dir_all(dir.join("nvr")).unwrap();
        std::fs::write(dir.join("86box.cfg"), "\u{feff}[General]\nuuid = a-b\n\n[Machine]\ncpu_family = pentium_p55c\ncpu_speed = 233333333\n\n[Hard disks]\nhdd_01_fn = w.vhd\n\n[Floppy and CD-ROM drives]\nfdd_01_fn = D:/boot.img\n").unwrap();
        crate::disk::tests::image(&dir.join("w.vhd"), true);
        let f = Fat::open(&dir.join("w.vhd"), true).unwrap();
        f.write("MSDOS.SYS", b"[Paths]\r\nWinDir=C:\\WINDOWS\r\n[Options]\r\nBootGUI=1\r\n").unwrap();
        f.write("WINDOWS/WIN.INI", b"[windows]\r\nload=\r\nrun=alt.exe\r\n[Desktop]\r\nx=1\r\n").unwrap();
        f.write("WINDOWS/NOTEPAD.EXE", b"MZ").unwrap();
        f.close().unwrap();
    }

    fn link(target: &str) -> Vec<u8> {
        let mut d = vec![0u8; 76];
        d[0] = 0x4C;
        d[20] = 2;
        let mut i = vec![0u8; 28];
        i[8] = 1;
        i[16] = 28;
        i.extend(target.bytes().chain([0]));
        i[0] = i.len() as u8;
        d.extend(i);
        d
    }

    #[test]
    fn whole_cycle_on_a_copy() {
        let t = tempfile::tempdir().unwrap();
        let (src, home) = (t.path().join("a mea"), t.path().join("home"));
        vm(&src);
        let orig = std::fs::read(src.join("w.vhd")).unwrap();
        let v = adopt(&src, &home, &[]).unwrap();
        let dir = PathBuf::from(&v.path);
        assert_eq!((v.version.as_str(), preset(&dir)), ("win95", "p200mmx"));
        let cfg = std::fs::read_to_string(dir.join("86box.cfg")).unwrap();
        assert!(!cfg.contains("uuid") && !cfg.contains("boot.img") && cfg.contains("hdd_01_fn = disc1.vhd") && cfg.contains("time_sync = disabled"), "{cfg}");
        let before = snapshot(&dir).unwrap();
        arm(&dir, Some(&Job { install: true, cmd: "?:\\SETUP.EXE".into(), dir: "?:\\".into(), title: "Știri".into(), ask: "Gata?".into() })).unwrap();
        // Ce ar face instalatorul în mașină.
        let f = open(&dir, true).unwrap();
        assert!(String::from_utf8_lossy(&f.read("WINDOWS/WIN.INI").unwrap()).contains("run=alt.exe C:\\RETRO\\RETRO.EXE\r\n[Desktop]"));
        assert!(String::from_utf8_lossy(&f.read("RETRO/JOB.INI").unwrap()).contains("title=Stiri"));
        let auto = f.read("AUTOEXEC.BAT").unwrap();
        assert!(String::from_utf8_lossy(&auto).contains("C:\\WINDOWS\\REGEDIT.EXE /L:C:\\WINDOWS\\SYSTEM.DAT"));
        quiet_start(&f).unwrap();
        assert_eq!(f.read("AUTOEXEC.BAT").unwrap(), auto);
        f.write("Program Files/Joc Mare/Joc.exe", b"MZ").unwrap();
        f.write("Program Files/Joc Mare/Uninst.exe", b"MZ").unwrap();
        f.write("WINDOWS/Start Menu/Programs/Joc Mare/Joc Mare.lnk", &link("C:\\Program Files\\Joc Mare\\Joc.exe")).unwrap();
        f.write("WINDOWS/Start Menu/Programs/Joc Mare/Readme.lnk", &link("C:\\WINDOWS\\NOTEPAD.EXE")).unwrap();
        f.close().unwrap();
        let p = installed(&dir, &before).unwrap();
        assert_eq!(p.len(), 1, "{p:?}");
        assert_eq!((p[0].name.as_str(), p[0].group.as_str()), ("Joc Mare", "Joc Mare"));
        assert!(p[0].exe.starts_with("C:\\PROGRA~1\\") && !p[0].exe.contains(' '), "{}", p[0].exe);
        arm(&dir, None).unwrap();
        assert!(String::from_utf8_lossy(&open(&dir, false).unwrap().read("WINDOWS/WIN.INI").unwrap()).contains("run=alt.exe\r\n"));
        assert!(std::fs::read(src.join("w.vhd")).unwrap() == orig, "originalul a fost schimbat");
        assert_eq!(adopt(&src, &home, &[v.clone()]).unwrap_err().code, "vm_exists");
        assert_eq!(adopt(&src, &home, &[]).unwrap().path, v.path);
    }
}
