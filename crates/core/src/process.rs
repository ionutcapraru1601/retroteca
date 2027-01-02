//! Pornește planul în fundal și ține minte starea lui.

use crate::{host, launch::Plan, model::*, ue2};
use serde::Serialize;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Fără fereastră de consolă pentru uneltele ajutătoare.
pub fn quiet(c: &mut Command) -> &mut Command {
    c.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    c
}

#[derive(Debug, Clone, Serialize)]
pub struct State {
    /// `fetching`, `preparing`, `starting`, `loading`, `running`, `finishing`, `ended`, `error`.
    pub phase: String,
    /// Este o instalare, nu un joc.
    pub install: bool,
    /// Titlurile puse pe raft la sfârșitul instalării.
    pub installed: Vec<String>,
    /// Pornirea și închiderea se petrec în spatele unui ecran Retroteca.
    pub curtain: bool,
    /// Cât la sută din mașina lipsă a fost adusă.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<u8>,
    pub engine: String,
    pub title: String,
    /// Capturi făcute cât a rulat.
    pub shots: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Error>,
}

enum Proc {
    Plain(Child),
    #[cfg(windows)]
    Admin(host::Elevated),
}

#[derive(Clone)]
pub struct Run {
    pub state: Arc<Mutex<State>>,
    child: Arc<Mutex<Option<Proc>>>,
    /// Programele pornite de program, care trebuie închise odată cu el.
    others: Arc<Mutex<Vec<u32>>>,
    /// Cum se opresc toate programele din Wine.
    wine: Option<(std::path::PathBuf, Vec<(String, String)>)>,
}

impl Run {
    pub fn get(&self) -> State {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set(&self, phase: &str, error: Option<Error>) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.phase = phase.into();
        s.error = error;
    }

    pub fn active(&self) -> bool {
        !matches!(self.get().phase.as_str(), "ended" | "error")
    }

    /// Procesele ale căror ferestre sunt ale titlului.
    pub fn pids(&self) -> Vec<u32> {
        let mut v = self.others.lock().unwrap_or_else(|e| e.into_inner()).clone();
        match self.child.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            Some(Proc::Plain(c)) => v.push(c.id()),
            #[cfg(windows)]
            Some(Proc::Admin(p)) => v.push(p.pid),
            None => {}
        }
        v
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    pub(crate) fn shot(&self) {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).shots += 1;
    }

    /// Codul de ieșire, dacă procesul s-a încheiat.
    fn exited(&self) -> Option<Option<i32>> {
        let mut c = self.child.lock().unwrap_or_else(|e| e.into_inner());
        match c.as_mut() {
            Some(Proc::Plain(c)) => match c.try_wait() {
                Ok(Some(st)) => Some(st.code()),
                Ok(None) => None,
                Err(_) => Some(None),
            },
            #[cfg(windows)]
            Some(Proc::Admin(p)) => p.exited().map(Some),
            None => Some(None),
        }
    }

    pub fn stop(&self) {
        if self.get().phase == "fetching" {
            self.set("ended", None);
        }
        match self.child.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            Some(Proc::Plain(c)) => drop(c.kill()),
            #[cfg(windows)]
            Some(Proc::Admin(p)) => host::end(&[p.pid]),
            None => {}
        }
        host::end(&std::mem::take(&mut *self.others.lock().unwrap_or_else(|e| e.into_inner())));
        if let Some((p, env)) = &self.wine {
            let _ = quiet(Command::new(p).arg("-k").envs(env.iter().cloned())).status();
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Stage {
    Booting,
    On,
    Closing,
    Off,
}

/// Ce se întâmplă în jurul programului pornit.
#[derive(Default)]
pub struct Hooks {
    /// Unde a ajuns mașina emulată. Cât pornește și cât se închide, utilizatorul vede ecranul Retroteca.
    pub stage: Option<Box<dyn Fn() -> Stage + Send>>,
    /// Rulează după închidere și întoarce titlurile noi. Prezența lui înseamnă instalare.
    pub after: Option<Box<dyn FnMut() -> Result<Vec<String>> + Send>>,
    /// Al câtelea reglaj de compatibilitate a mers, dacă nu a fost primul.
    pub settled: Option<Box<dyn FnOnce(usize) + Send>>,
}

pub fn start(plan: Plan, title: String, hooks: Hooks) -> Run {
    let run = Run {
        state: Arc::new(Mutex::new(State { phase: "starting".into(), install: hooks.after.is_some(), installed: vec![], curtain: hooks.stage.is_some() || plan.ue2.is_some(), progress: None, engine: plan.engine.clone(), title, shots: 0, error: None })),
        child: Default::default(),
        others: Default::default(),
        wine: (plan.engine == "wine").then(|| (host::wineserver(&plan.program), plan.env.clone())),
    };
    let r = run.clone();
    std::thread::spawn(move || {
        if let Err(e) = drive(&plan, &r, hooks) {
            r.stop();
            r.set("error", Some(e));
        }
    });
    run
}

/// Întâi aduce ce lipsește, apoi pornește titlul. `f` primește unde anunță cât la sută este gata.
pub fn start_after(title: String, f: impl FnOnce(&dyn Fn(u8)) -> Result<Plan> + Send + 'static) -> Run {
    let run = Run {
        state: Arc::new(Mutex::new(State { phase: "fetching".into(), install: false, installed: vec![], curtain: false, progress: Some(0), engine: String::new(), title, shots: 0, error: None })),
        child: Default::default(),
        others: Default::default(),
        wine: None,
    };
    let r = run.clone();
    std::thread::spawn(move || {
        let st = |g: &dyn Fn(&mut State)| g(&mut r.state.lock().unwrap_or_else(|e| e.into_inner()));
        let done = f(&|n| st(&|s| s.progress = Some(n))).and_then(|plan| {
            // Oprit de utilizator cât se aducea mașina.
            if !r.active() {
                return Ok(());
            }
            st(&|s| {
                (s.progress, s.engine, s.curtain) = (None, plan.engine.clone(), plan.ue2.is_some());
                s.phase = "starting".into();
            });
            drive(&plan, &r, Hooks::default())
        });
        if let Err(e) = done {
            r.stop();
            r.set("error", Some(e));
        }
    });
    run
}

fn spawn(p: &Plan, r: &Run, layer: Option<&(String, String)>) -> Result<u32> {
    host::quiet_errors();
    let mut c = Command::new(&p.program);
    c.args(&p.args).current_dir(&p.cwd).envs(p.env.iter().cloned()).envs(layer.cloned()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let (pid, child) = match c.spawn() {
        Ok(c) => (c.id(), Proc::Plain(c)),
        // 740: programul cere drepturi de administrator, deci Windows întreabă utilizatorul.
        #[cfg(windows)]
        Err(e) if e.raw_os_error() == Some(740) => {
            let p = host::Elevated::start(&p.program, &p.args, &p.cwd)?;
            (p.pid, Proc::Admin(p))
        }
        Err(e) => return err("start_failed", format!("{}: {e}", p.program.display())),
    };
    *r.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(child);
    Ok(pid)
}

/// Codurile 0xC000… sunt prăbușiri, nu închideri cerute de program.
fn crashed(code: Option<i32>) -> bool {
    cfg!(windows) && code.is_some_and(|c| (c as u32) >> 28 == 0xC)
}

/// Un sfert de secundă. Programele intermediare pot trăi mai puțin, deci se caută mai des.
fn rest(f: &mut host::Family, pid: u32, direct: bool) {
    for _ in 0..5 {
        if direct {
            f.alive(pid);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn drive(p: &Plan, r: &Run, mut hooks: Hooks) -> Result<()> {
    if let Some(j) = &p.ue2 {
        r.set("preparing", None);
        ue2::install(&p.program, j)?;
    }
    for (f, text) in &p.files {
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(f, text)?;
    }
    if p.engine == "wine" {
        r.set("setting_up", None);
        let os = p.env.iter().find(|(k, _)| k == "WINEPREFIX").and_then(|(_, v)| v.rsplit('/').next()).unwrap_or("winxp");
        host::wine_ready(&p.program, &p.env, os)?;
    }
    // Discul iese din unitate la sfârșitul funcției, oricum s-ar termina ea.
    let tray = match &p.disc {
        Some(d) => Some(Arc::new(host::insert(d)?)),
        None => p.tray.clone(),
    };
    if let (Some(t), "wine") = (&tray, p.engine.as_str()) {
        host::wine_disc(&p.env, &t.root)?;
    }
    let install = hooks.after.is_some();
    let (mut t0, mut tries, mut n) = (Instant::now(), p.tries.iter(), 0);
    let mut pid = spawn(p, r, None)?;
    let direct = p.engine == "native";
    let foreign = !matches!(p.engine.as_str(), "native" | "wine" | "winevdm" | "86box" | "qemu");
    let mut family = host::Family::new(pid, p.root.as_deref());
    let (mut left, mut waited) = (None, false);
    // Mașina emulată poartă numele jocului, nu pe al ei.
    let mask = foreign.then(|| host::Mask::new(pid, r.get().title, p.full, p.ue2.is_some()));
    if let Some(j) = &p.ue2 {
        r.set("loading", None);
        ue2::load(j, &|| r.exited().is_none())?;
        if let Some(m) = &mask {
            m.lift();
        }
    }
    let mut seen = Stage::On;
    if hooks.stage.is_none() {
        r.set("running", None);
    }
    let (mut ticks, mut leave) = (0u32, 0);
    loop {
        ticks += 1;
        // O secundă ca mașina să se închidă singură, apoi este oprită.
        leave += mask.as_ref().is_some_and(|m| m.leaving()) as u32;
        if leave == 4 {
            r.stop();
        }
        // Discul mașinii se citește rar, ca să nu o încetinească.
        if ticks % 6 == 0 {
            if let Some(now) = hooks.stage.as_ref().map(|f| f()) {
                if now != seen || ticks == 6 {
                    match now {
                        Stage::On => r.set("running", None),
                        Stage::Closing | Stage::Off => r.set("finishing", None),
                        Stage::Booting => {}
                    }
                }
                seen = now;
                if now == Stage::Off {
                    std::thread::sleep(Duration::from_millis(1200));
                    r.stop();
                    hooks.stage = None;
                }
            }
        }
        if n > 0 && t0.elapsed() > Duration::from_secs(10) {
            if let Some(f) = hooks.settled.take() {
                f(n);
            }
        }
        let code = r.exited();
        // Un lansator sau un instalator pornește alt program și iese: se așteaptă și acela.
        let others = if direct { family.alive(pid) } else { vec![] };
        let busy = !others.is_empty();
        *r.others.lock().unwrap_or_else(|e| e.into_inner()) = others;
        if let Some(code) = code {
            let gone: Instant = *left.get_or_insert_with(Instant::now);
            if busy {
                // Instalatorul poate lăsa deschis chiar jocul: titlul apare oricum pe raft.
                if ticks % 8 == 0 {
                    if let Some(f) = hooks.after.as_mut() {
                        let new = f()?;
                        if !new.is_empty() {
                            r.state.lock().unwrap_or_else(|e| e.into_inner()).installed = new;
                            r.set("ended", None);
                            return Ok(());
                        }
                    }
                }
                rest(&mut family, pid, direct);
                continue;
            }
            if let (Some((server, env)), false) = (&r.wine, waited) {
                // `wine` se întoarce înaintea programelor pornite de instalator.
                waited = true;
                if let Ok(c) = quiet(Command::new(server).arg("-w").envs(env.iter().cloned())).spawn() {
                    *r.child.lock().unwrap_or_else(|e| e.into_inner()) = Some(Proc::Plain(c));
                    continue;
                }
            }
            if let Some(f) = hooks.after.as_mut() {
                r.set("finishing", None);
                let new = f()?;
                // Un instalator care nu a pornit deloc nu este o instalare fără rezultat.
                if new.is_empty() && code.is_some_and(|c| c != 0) && t0.elapsed() < Duration::from_secs(4) {
                    return err("ended_early", format!("{} ({})", p.engine, code.unwrap_or(-1)));
                }
                r.state.lock().unwrap_or_else(|e| e.into_inner()).installed = new;
                r.set("ended", None);
                return Ok(());
            }
            let early = gone - t0 < Duration::from_secs(10);
            if early && !install && crashed(code) {
                // 0xC0000135: îi lipsește o bibliotecă, deci alt reglaj nu ajută.
                if code == Some(0xC000_0135u32 as i32) {
                    return err("missing_dll", "");
                }
                if let Some(l) = tries.next() {
                    (n, t0, left) = (n + 1, Instant::now(), None);
                    pid = spawn(p, r, Some(l))?;
                    family = host::Family::new(pid, p.root.as_deref());
                    continue;
                }
                return err("crashed", format!("{:08X}", code.unwrap_or(0)));
            }
            // O închidere imediată cu eroare înseamnă că emulatorul nu a acceptat ceva.
            if p.engine != "native" && code.is_some_and(|c| c != 0) && t0.elapsed() < Duration::from_secs(4) {
                return err("ended_early", format!("{} ({})", p.engine, code.unwrap_or(-1)));
            }
            if n > 0 {
                if let Some(f) = hooks.settled.take() {
                    f(n);
                }
            }
            r.set("ended", None);
            return Ok(());
        }
        rest(&mut family, pid, direct);
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    fn run(code: &str, tries: usize) -> (State, Option<usize>) {
        let got = Arc::new(Mutex::new(None));
        let g = got.clone();
        let mut p = crate::launch::Plan { engine: "native".into(), program: "cmd.exe".into(), args: ["/c", code].map(String::from).into(), cwd: std::env::temp_dir(), env: vec![("STRAT".into(), "0".into())], files: vec![], ue2: None, tries: vec![], disc: None, tray: None, root: None, full: false };
        p.tries = (1..=tries).map(|n| ("STRAT".to_string(), n.to_string())).collect();
        let r = start(p, "x".into(), Hooks { settled: Some(Box::new(move |n| *g.lock().unwrap() = Some(n))), ..Default::default() });
        while r.active() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let n = *got.lock().unwrap();
        (r.get(), n)
    }

    #[test]
    fn tries_other_layers_after_a_crash() {
        // Se prăbușește cu primele două reglaje și merge cu al treilea.
        let (s, n) = run("if %STRAT%==2 (exit 0) else (exit -1073741819)", 3);
        assert_eq!((s.phase.as_str(), n), ("ended", Some(2)));
        let (s, n) = run("exit -1073741819", 1);
        assert_eq!((s.error.unwrap().code.as_str(), n), ("crashed", None));
        assert_eq!(run("exit -1073741515", 3).0.error.unwrap().code, "missing_dll");
        assert_eq!(run("exit 3", 3).0.phase, "ended");
    }
}
