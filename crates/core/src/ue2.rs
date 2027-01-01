//! Commodore 64 Ultimate prin UE2-C64U-Emulator (https://github.com/Jondalar/UE2-C64U-Emulator).
//!
//! UE2 rulează firmware-ul oficial, adus de pe pagina Commodore la prima pornire (`parts`). KERNAL,
//! BASIC și unitatea 1541 sunt chiar în el, deci nu mai trebuie niciun ROM. Titlul se încarcă prin
//! interfața REST a firmware-ului, după pornire.

use crate::{launch::Ctx, launch::Plan, media, model::*, parts, process};
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Job {
    pub web: u16,
    pub control: u16,
    pub disks: Vec<PathBuf>,
    /// Prima pornire: actualizarea firmware-ului este instalată în imaginea flash.
    pub install: Option<Vec<String>>,
    pub flash: PathBuf,
}

fn s(p: impl AsRef<Path>) -> String {
    p.as_ref().to_string_lossy().into_owned()
}

fn free_port() -> Result<u16> {
    Ok(TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

/// Firmware-ul ales de utilizator sau cel adus de aplicație.
pub fn firmware(c: &Ctx) -> Option<PathBuf> {
    if let Some(f) = c.settings.ue2_firmware.as_ref().map(PathBuf::from).filter(|f| f.is_file()) {
        return Some(f);
    }
    let mut dirs = vec![parts::dir(c.home, "c64u-firmware")?];
    while let Some(d) = dirs.pop() {
        for p in std::fs::read_dir(d).ok()?.flatten().map(|e| e.path()) {
            if p.is_dir() {
                dirs.push(p);
            } else if media::ext(&p) == "ue2" {
                return Some(p);
            }
        }
    }
    None
}

/// Ce lipsește ca UE2 să poată porni.
pub fn missing(c: &Ctx) -> Option<&'static str> {
    firmware(c).is_none().then_some("firmware")
}

/// Reglajele scrise în memoria aparatului înainte de pornire. Serviciul web prin care se încarcă
/// titlul este oprit din fabrică. UE2 refuză o valoare pe care firmware-ul nu o știe, iar numele
/// registrelor turbo diferă între versiuni.
fn settings(firmware: &[u8], reu_kb: u32) -> String {
    let has = |x: &str| firmware.windows(x.len()).any(|w| w == x.as_bytes());
    let size = if reu_kb >= 1024 { format!("{} MB", reu_kb / 1024) } else { format!("{reu_kb} KB") };
    let mut s = format!("[Network Settings]\nWeb Remote Control Service=Enabled\n\n[C64 and Cartridge Settings]\nRAM Expansion Unit=Enabled\nREU Size={size}\nCommand Interface=Enabled\n");
    if let Some(t) = ["C64U Turbo Registers", "U64 Turbo Registers"].into_iter().find(|t| has(t)) {
        s += &format!("\n[U64 Specific Settings]\nTurbo Control={t}\n");
    }
    s
}

pub fn plan(c: &Ctx, prog: PathBuf, t: &Title, disks: &[PathBuf]) -> Result<Plan> {
    let Some(fw) = firmware(c) else { return err("ue2_firmware", "") };
    let reu_kb = t.opts.get("reu").and_then(|r| r.parse().ok()).unwrap_or(16384);
    let cfg = settings(&std::fs::read(&fw)?, reu_kb);
    let fw = s(fw);
    let dir = c.home.join("machines").join("c64u");
    let (flash, set) = (dir.join("flash.bin"), dir.join("settings.cfg"));
    // UE2 cere un fișier cu litere pentru meniul lui; sunt ale noastre (scripts/pixel.mjs).
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("chars.bin"), include_bytes!("../data/chars.bin"))?;
    let (web, control) = (free_port()?, free_port()?);
    let install = (!flash.exists() && media::ext(Path::new(&fw)) == "ue2")
        .then(|| ["install", "--update", &fw, "--flash", &s(dir.join("flash.tmp")), "--roms", &s(&dir), "--board", "c64u", "--yes"].map(String::from).to_vec());
    let args = vec![
        "run".to_string(),
        "--firmware".into(), fw,
        "--flash".into(), s(&flash),
        "--roms".into(), s(&dir),
        "--settings".into(), s(&set),
        // Meniul aparatului se desenează pe ecranul C64, cu literele lui.
        "--no-overlay-ui".into(),
        "--board".into(), "c64u".into(),
        "--net".into(), "user".into(),
        "--web-port".into(), web.to_string(),
        // Fără redirecționările implicite (telnet, ftp), care ar ocupa porturi fixe.
        "--hostfwd".into(), format!("tcp:127.0.0.1:{}:64", free_port()?),
        "--control".into(), format!("127.0.0.1:{control}"),
    ];
    Ok(Plan {
        engine: "ue2".into(),
        cwd: dir,
        program: prog,
        args,
        env: vec![],
        files: vec![(set, cfg)],
        ue2: Some(Job { web, control, disks: disks.to_vec(), install, flash }),
        tries: vec![],
        disc: None,
        tray: None,
        root: None,
        full: false,
    })
}

/// Instalarea firmware-ului, o singură dată. Imaginea devine valabilă numai după un final reușit.
pub fn install(prog: &Path, j: &Job) -> Result<()> {
    let Some(args) = &j.install else { return Ok(()) };
    let tmp = j.flash.with_file_name("flash.tmp");
    if let Some(d) = j.flash.parent() {
        std::fs::create_dir_all(d)?;
    }
    let _ = std::fs::remove_file(&tmp);
    let mut cmd = std::process::Command::new(prog);
    cmd.args(args);
    let o = process::quiet(&mut cmd).output()?;
    if !o.status.success() {
        let e = String::from_utf8_lossy(&o.stderr);
        return err("ue2_install", e.lines().rev().take(3).collect::<Vec<_>>().join(" / "));
    }
    std::fs::rename(&tmp, &j.flash)?;
    Ok(())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).build().into()
}

fn fail<T>(what: &str, e: impl ToString) -> Result<T> {
    err("ue2_load", format!("{what}: {}", e.to_string()))
}

/// Trimite titlul către C64 Ultimate după ce firmware-ul răspunde. `alive` oprește așteptarea
/// dacă emulatorul s-a închis între timp.
pub fn load(j: &Job, alive: &dyn Fn() -> bool) -> Result<()> {
    let a = agent();
    let base = format!("http://127.0.0.1:{}/v1", j.web);
    let t0 = Instant::now();
    while a.get(&format!("{base}/version")).call().is_err() {
        if !alive() {
            return err("ue2_closed", "");
        }
        if t0.elapsed() > Duration::from_secs(90) {
            return fail("REST", "timeout");
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    let f = &j.disks[0];
    let e = media::ext(f);
    let post = |path: &str, body: &[u8]| a.post(&format!("{base}/{path}")).header("Content-Type", "application/octet-stream").send(body);
    match e.as_str() {
        "prg" => post("runners:run_prg", &std::fs::read(f)?).map(|_| ()).or_else(|e| fail("run_prg", e)),
        "p00" => post("runners:run_prg", std::fs::read(f)?.get(26..).unwrap_or(&[])).map(|_| ()).or_else(|e| fail("run_prg", e)),
        "t64" => post("runners:run_prg", &media::t64_first_prg(f)?).map(|_| ()).or_else(|e| fail("run_prg", e)),
        "crt" => post("runners:run_crt", &std::fs::read(f)?).map(|_| ()).or_else(|e| fail("run_crt", e)),
        "d64" | "g64" | "d71" | "d81" => {
            post(&format!("drives/a:mount?type={e}&mode=readwrite"), &std::fs::read(f)?).or_else(|e| fail("mount", e))?;
            type_load(j)
        }
        _ => err("format", e),
    }
}

/// `LOAD"*",8,1` și `RUN`, ca la tastatură.
fn type_load(j: &Job) -> Result<()> {
    use std::io::{BufRead, BufReader};
    let c = TcpStream::connect(("127.0.0.1", j.control))?;
    c.set_read_timeout(Some(Duration::from_secs(120)))?;
    let mut w = c.try_clone()?;
    let mut r = BufReader::new(c);
    let mut run = |line: &str| -> Result<()> {
        writeln!(w, "{line}")?;
        loop {
            let mut l = String::new();
            if r.read_line(&mut l)? == 0 {
                return err("ue2_closed", line);
            }
            if l.starts_with("ok") {
                return Ok(());
            }
            if l.starts_with("error") {
                return fail(line, l.trim());
            }
        }
    };
    run("expect-c64 \"READY.\" 30000")?;
    run("type load\"*\",8,1")?;
    run("key return")?;
    run("expect-c64 \"LOADING\" 30000")?;
    // Tastele intră în tamponul C64 și sunt citite când se termină încărcarea.
    run("type run")?;
    run("key return")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read};
    use std::sync::{Arc, Mutex};

    /// Un UE2 fals: răspunde la REST și la protocolul de control și notează ce primește.
    fn fake() -> (u16, u16, Arc<Mutex<Vec<String>>>) {
        let log = Arc::new(Mutex::new(vec![]));
        let web = TcpListener::bind("127.0.0.1:0").unwrap();
        let ctl = TcpListener::bind("127.0.0.1:0").unwrap();
        let ports = (web.local_addr().unwrap().port(), ctl.local_addr().unwrap().port());
        let l = log.clone();
        std::thread::spawn(move || {
            for c in web.incoming().flatten() {
                let mut r = BufReader::new(c.try_clone().unwrap());
                let (mut first, mut len) = (String::new(), 0);
                r.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap() == 0 || h.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = h.to_lowercase().strip_prefix("content-length:") {
                        len = v.trim().parse().unwrap();
                    }
                }
                let mut b = vec![0; len];
                r.read_exact(&mut b).unwrap();
                l.lock().unwrap().push(format!("{} [{len}]", first.trim().trim_end_matches(" HTTP/1.1")));
                let mut c = c;
                c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 14\r\nConnection: close\r\n\r\n{\"errors\": []}").unwrap();
            }
        });
        let l = log.clone();
        std::thread::spawn(move || {
            for c in ctl.incoming().flatten() {
                let mut w = c.try_clone().unwrap();
                for line in BufReader::new(c).lines().map_while(|x| x.ok()) {
                    l.lock().unwrap().push(line);
                    w.write_all(b"ok\n").unwrap();
                }
            }
        });
        (ports.0, ports.1, log)
    }

    #[test]
    fn settings_use_the_names_of_the_firmware() {
        let a = settings(b"..C64U Turbo Registers..", 16384);
        assert!(a.contains("REU Size=16 MB\n") && a.contains("Turbo Control=C64U Turbo Registers\n"), "{a}");
        let b = settings(b"..U64 Turbo Registers..", 512);
        assert!(b.contains("REU Size=512 KB\n") && b.contains("Turbo Control=U64 Turbo Registers\n"), "{b}");
        assert!(!settings(b"", 512).contains("Turbo"));
    }

    #[test]
    fn prg_and_disk_reach_the_machine() {
        let d = tempfile::tempdir().unwrap();
        let (web, control, log) = fake();
        for (name, data) in [("a.prg", vec![1, 8, 0]), ("b.d64", vec![0; 1000])] {
            let f = d.path().join(name);
            std::fs::write(&f, data).unwrap();
            let j = Job { web, control, disks: vec![f], install: None, flash: PathBuf::new() };
            load(&j, &|| true).unwrap();
        }
        let l = log.lock().unwrap().join("\n");
        assert!(l.contains("POST /v1/runners:run_prg [3]"), "{l}");
        assert!(l.contains("POST /v1/drives/a:mount?type=d64&mode=readwrite [1000]"), "{l}");
        assert!(l.contains("type load\"*\",8,1\nkey return\nexpect-c64 \"LOADING\" 30000\ntype run\nkey return"), "{l}");
    }
}
