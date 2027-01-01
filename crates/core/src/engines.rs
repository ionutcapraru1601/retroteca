//! Găsește emulatoarele instalate pe calculator.

use crate::{media, model::*};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Serialize)]
pub struct Engine {
    pub id: &'static str,
    pub name: &'static str,
    /// Ce pornește, pentru interfață.
    pub runs: &'static str,
    #[serde(skip)]
    pub exes: &'static [&'static str],
    #[serde(skip)]
    pub dirs: &'static [&'static str],
    pub site: &'static str,
}

pub const ENGINES: &[Engine] = &[
    Engine { id: "dosbox-staging", name: "DOSBox Staging", runs: "MS-DOS", exes: &["dosbox-staging", "dosbox"], dirs: &["DOSBox Staging", "dosbox-staging"], site: "https://www.dosbox-staging.org" },
    Engine { id: "dosbox-x", name: "DOSBox-X", runs: "MS-DOS, Windows 3.1", exes: &["dosbox-x"], dirs: &["DOSBox-X"], site: "https://dosbox-x.com" },
    Engine { id: "dosbox", name: "DOSBox", runs: "MS-DOS", exes: &["dosbox"], dirs: &["DOSBox-0.74-3", "DOSBox"], site: "https://www.dosbox.com" },
    Engine { id: "86box", name: "86Box", runs: "Windows 3.1 – 98", exes: &["86Box", "86box"], dirs: &["86Box"], site: "https://86box.net" },
    Engine { id: "qemu", name: "QEMU", runs: "Windows 2000, XP", exes: &["qemu-system-i386"], dirs: &["qemu"], site: "https://www.qemu.org" },
    Engine { id: "winevdm", name: "winevdm", runs: "Windows 3.1 (16 biți)", exes: &["otvdmw", "otvdm"], dirs: &["winevdm", "otvdm"], site: "https://github.com/otya128/winevdm" },
    Engine { id: "wine", name: "Wine", runs: "Windows (Linux)", exes: &["wine"], dirs: &[], site: "https://www.winehq.org" },
    Engine { id: "fuse", name: "Fuse", runs: "ZX Spectrum 48K – +3", exes: &["fuse", "fuse-sdl", "fuse-gtk"], dirs: &["Fuse"], site: "https://fuse-emulator.sourceforge.net" },
    Engine { id: "zesarux", name: "ZEsarUX", runs: "ZX Spectrum, Next", exes: &["zesarux"], dirs: &["ZEsarUX", "zesarux"], site: "https://github.com/chernandezba/zesarux" },
    Engine { id: "cspect", name: "CSpect", runs: "ZX Spectrum Next", exes: &["CSpect"], dirs: &["CSpect"], site: "https://mdf200.itch.io/cspect" },
    Engine { id: "vice", name: "VICE", runs: "C64, C128, VIC-20", exes: &["x64sc"], dirs: &["VICE", "GTK3VICE", "SDL2VICE"], site: "https://vice-emu.sourceforge.io" },
    Engine { id: "ue2", name: "UE2 C64U Emulator", runs: "Commodore 64 Ultimate", exes: &["ue2emu"], dirs: &["ue2emu"], site: "https://github.com/Jondalar/UE2-C64U-Emulator" },
    Engine { id: "x16", name: "x16-emulator", runs: "Commander X16", exes: &["x16emu"], dirs: &["x16emu", "x16-emulator"], site: "https://github.com/X16Community/x16-emulator" },
];

pub fn engine(id: &str) -> Option<&'static Engine> {
    ENGINES.iter().find(|e| e.id == id)
}

#[derive(Debug, Clone, Serialize)]
pub struct Found {
    pub id: String,
    pub path: Option<String>,
    /// Ales de utilizator, nu găsit automat.
    pub manual: bool,
}

fn with_exe(name: &str) -> String {
    if cfg!(windows) { format!("{name}.exe") } else { name.to_string() }
}

fn env_dir(k: &str) -> Option<PathBuf> {
    std::env::var_os(k).map(PathBuf::from).filter(|p| p.is_dir())
}

/// Locurile obișnuite: dosarul aplicației, Program Files, PATH, scurtăturile de pe desktop și din Start.
pub struct Finder {
    /// Dosarele din locurile obișnuite, citite o singură dată.
    dirs: Vec<(String, PathBuf)>,
    path: Vec<PathBuf>,
    links: Vec<PathBuf>,
}

impl Finder {
    pub fn new(home: &Path) -> Self {
        // Întâi cele incluse în kitul aplicației.
        let mut roots = vec![];
        if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
            roots.extend([d.join("engines"), d.join("../lib/Retroteca/engines"), d.join("../lib/retroteca/engines")]);
        }
        roots.push(home.join("engines"));
        for k in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(d) = env_dir(k) {
                roots.push(d.join("Programs"));
                roots.push(d);
            }
        }
        if !cfg!(windows) {
            roots.extend(["/opt", "/usr/games", "/usr/local"].map(PathBuf::from));
        }
        let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        let mut links = vec![];
        if cfg!(windows) {
            let mut dirs = vec![];
            for k in ["USERPROFILE", "PUBLIC"] {
                dirs.extend(env_dir(k).map(|d| (d.join("Desktop"), 0)));
            }
            for k in ["APPDATA", "ProgramData"] {
                dirs.extend(env_dir(k).map(|d| (d.join("Microsoft/Windows/Start Menu/Programs"), 2)));
            }
            for (d, deep) in dirs {
                lnk_files(&d, deep, &mut links);
            }
        }
        let links = links.iter().filter_map(|l| crate::lnk::target(l)).filter(|p| p.is_file()).collect();
        let mut dirs = vec![];
        for r in roots {
            let mut v: Vec<(String, PathBuf)> = std::fs::read_dir(&r).into_iter().flatten().flatten().map(|e| (e.file_name().to_string_lossy().to_lowercase(), e.path())).filter(|(_, p)| p.is_dir()).collect();
            v.sort();
            dirs.extend(v);
        }
        Finder { dirs, path, links }
    }

    pub fn find(&self, e: &Engine) -> Option<PathBuf> {
        let exes: Vec<String> = e.exes.iter().map(|x| with_exe(x)).collect();
        let ok = |p: PathBuf| (p.is_file() && belongs(e.id, &p)).then_some(p);
        for d in e.dirs {
            // Numele exact sau cu versiunea adăugată: „GTK3VICE-3.9-win64”, „fuse-1.6.0”.
            let d = d.to_lowercase();
            let places = self.dirs.iter().filter(|(n, _)| n.starts_with(&d)).flat_map(|(_, p)| [p.clone(), p.join("bin")]);
            if let Some(p) = places.flat_map(|p| exes.iter().map(move |x| p.join(x)).collect::<Vec<_>>()).find_map(ok) {
                return Some(p);
            }
        }
        if let Some(p) = self.path.iter().flat_map(|p| exes.iter().map(move |x| p.join(x))).find_map(ok) {
            return Some(p);
        }
        // Proton este Wine-ul din Steam: bun și el, dacă Wine nu este instalat separat.
        if let Some(h) = env_dir("HOME").filter(|_| e.id == "wine") {
            let mut v: Vec<PathBuf> = [".steam/steam/steamapps/common", ".local/share/Steam/steamapps/common", ".steam/root/compatibilitytools.d", ".local/share/Steam/compatibilitytools.d"]
                .iter()
                .flat_map(|d| std::fs::read_dir(h.join(d)).into_iter().flatten().flatten())
                .filter(|d| d.file_name().to_string_lossy().contains("Proton"))
                .flat_map(|d| ["files/bin/wine", "dist/bin/wine"].map(|w| d.path().join(w)))
                .collect();
            v.sort();
            if let Some(p) = v.into_iter().rev().find_map(ok) {
                return Some(p);
            }
        }
        self.links.iter().filter(|p| p.file_name().is_some_and(|n| exes.iter().any(|x| x.eq_ignore_ascii_case(&n.to_string_lossy())))).cloned().find_map(ok)
    }
}

/// `dosbox.exe` este numele mai multor programe: dosarul le deosebește.
fn belongs(id: &str, p: &Path) -> bool {
    let s = p.to_string_lossy().to_lowercase();
    let staging = s.contains("staging");
    match id {
        "dosbox-staging" => staging,
        "dosbox" => !staging && media::stem(p).eq_ignore_ascii_case("dosbox"),
        _ => true,
    }
}

pub fn lnk_files(d: &Path, depth: u8, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() && depth > 0 {
            lnk_files(&p, depth - 1, out);
        } else if media::ext(&p) == "lnk" {
            out.push(p);
        }
    }
}

pub fn detect(home: &Path, s: &Settings) -> Vec<Found> {
    let f = Finder::new(home);
    ENGINES
        .iter()
        .filter(|e| e.id != if cfg!(windows) { "wine" } else { "winevdm" })
        .map(|e| {
            let manual = s.engines.get(e.id).filter(|p| Path::new(p).is_file()).cloned();
            Found { id: e.id.into(), manual: manual.is_some(), path: manual.or_else(|| f.find(e).map(|p| p.to_string_lossy().into_owned())) }
        })
        .collect()
}
