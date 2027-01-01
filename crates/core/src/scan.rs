//! Scanează un dosar, cu tot cu subdosare, și grupează fișierele în titluri.

use crate::{covers, media, model::*, names, pc, profiles};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;

#[derive(Debug, Default)]
pub struct Progress {
    pub running: AtomicBool,
    pub cancel: AtomicBool,
    pub files: AtomicUsize,
    pub found: AtomicUsize,
    pub result: Mutex<Option<Summary>>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Summary {
    pub files: usize,
    pub titles: usize,
    pub spectrum: usize,
    pub commodore: usize,
    pub pc: usize,
    pub new: usize,
    /// Fișiere de muzică SID, lăsate deoparte.
    pub music: usize,
    pub covers: usize,
    pub cancelled: bool,
}

struct Found {
    path: PathBuf,
    e: String,
    m: media::Media,
    n: names::Parsed,
}

fn skip_dir(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with('.') || n.starts_with('$') || matches!(n.as_str(), "system volume information" | "node_modules" | "windows" | "__macosx")
}

#[derive(Default)]
struct Haul {
    files: Vec<PathBuf>,
    pcs: Vec<PathBuf>,
    images: Vec<PathBuf>,
    music: usize,
}

fn collect(dir: &Path, depth: u8, r: &Root, p: &Progress, h: &mut Haul) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let (mut subs, mut has_program) = (vec![], false);
    for e in rd.flatten() {
        if p.cancel.load(Relaxed) {
            return;
        }
        // Legăturile simbolice nu sunt urmate, ca să nu existe bucle.
        let Ok(t) = e.file_type() else { continue };
        let path = e.path();
        if t.is_dir() {
            if depth > 0 && !skip_dir(&e.file_name().to_string_lossy()) {
                subs.push(path);
            }
        } else if t.is_file() {
            p.files.fetch_add(1, Relaxed);
            let x = media::ext(&path);
            if media::is_music(&x) {
                h.music += 1;
            } else if (r.spectrum || r.commodore) && media::could_be_media(&x) {
                h.files.push(path);
            } else if covers::is_image(&x) {
                h.images.push(path);
            } else if r.pc && pc::is_program(&path) {
                has_program = true;
            }
        }
    }
    // Un dosar cu programe este un titlu PC; subdosarele lui îi aparțin.
    let keep_pc = has_program && r.pc && dir != Path::new(&r.path);
    if keep_pc {
        h.pcs.push(dir.to_path_buf());
    }
    let sub = Root { pc: r.pc && !keep_pc, ..r.clone() };
    for s in subs {
        collect(&s, depth - 1, &sub, p, h);
    }
}

fn path_has(p: &Path, words: &[&str]) -> bool {
    p.ancestors().skip(1).filter_map(|a| a.file_name()).map(|n| names::key(&n.to_string_lossy())).any(|k| k.split(' ').any(|w| words.contains(&w)))
}

fn micro_model(f: &Found) -> (String, Opts) {
    let mut o = Opts::new();
    let mut m = f.m.model.to_string();
    let has = |s: &str| f.n.tags.iter().any(|t| t.split([' ', ',', '-']).any(|w| w == s));
    match f.m.section {
        Section::Spectrum if !f.m.fixed => {
            if has("128k") || has("128") {
                m = "zx128".into();
            } else if has("+3") {
                m = "zxplus3".into();
            } else if has("+2") {
                m = "zxplus2".into();
            } else if path_has(&f.path, &["next", "zxnext"]) {
                m = "zxnext".into();
            }
        }
        Section::Commodore => {
            if !f.m.fixed {
                if path_has(&f.path, &["x16", "commanderx16"]) || has("x16") {
                    m = "x16".into();
                } else if path_has(&f.path, &["vic20"]) || has("vic20") {
                    m = "vic20".into();
                } else if path_has(&f.path, &["c128"]) || has("c128") {
                    m = "c128".into();
                } else if path_has(&f.path, &["c64u", "ultimate"]) || has("reu") || has("ultimate") || has("u64") {
                    m = "c64u".into();
                }
            }
            if has("usa") || has("ntsc") || has("japan") {
                o.insert("video".into(), "ntsc".into());
            }
        }
        _ => {}
    }
    (m, o)
}

fn micro_title(root: &str, mut group: Vec<Found>) -> Title {
    // Seturile (dosar + variantă + format) se ordonează după format, apoi după cât de complete și curate sunt.
    let mut sets: BTreeMap<(u8, PathBuf, String), Vec<Found>> = BTreeMap::new();
    group.sort_by(|a, b| a.path.cmp(&b.path));
    for f in group {
        let dir = f.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        sets.entry((media::rank(&f.e), dir, f.n.variant())).or_default().push(f);
    }
    let mut sets: Vec<Vec<Found>> = sets.into_values().collect();
    sets.sort_by_key(|s| {
        let bad = s[0].n.tags.iter().filter(|t| t.starts_with('b') && t.len() <= 2 || t.starts_with("cr") || t.starts_with("h ") || *t == "unl").count();
        // Formatele pe care le pornește și emulatorul din aplicație au întâietate.
        let needs_vice = s[0].m.section == Section::Commodore && matches!(s[0].e.as_str(), "tap" | "g64" | "d71" | "d81");
        (needs_vice, bad, media::rank(&s[0].e))
    });
    let mut first = sets.remove(0);
    first.sort_by_key(|f| (f.n.part, f.path.clone()));
    let main = &first[0];
    let (mut model, mut opts) = micro_model(main);
    let prof = profiles::find_micro(main.m.section, &main.n.title);
    let mut kind = if path_has(&main.path, &["software", "softwares", "apps", "applications", "utilities", "utils", "tools", "programs", "aplicatii"]) { Kind::App } else { Kind::Game };
    let (mut name, mut year) = (main.n.title.clone(), main.n.year);
    if let Some(p) = prof {
        kind = p.k;
        year = year.or(Some(p.y));
        if names::group_key(&p.n) == names::group_key(&name) || !name.contains(' ') {
            name = p.n.clone();
        }
        if !main.m.fixed {
            model = p.model.clone();
        }
        for (k, v) in &p.opts {
            opts.entry(k.clone()).or_insert_with(|| v.clone());
        }
    }
    let list = |v: &[Found]| v.iter().map(|f| f.path.to_string_lossy().into_owned()).collect::<Vec<_>>();
    Title {
        id: hash_id(&format!("{}|{}", main.m.section.as_str(), names::group_key(&main.n.title))),
        name,
        year,
        section: main.m.section,
        kind,
        path: main.path.to_string_lossy().into_owned(),
        exe: None,
        media: list(&first),
        extra: vec![],
        alts: sets.iter().filter_map(|s| s.first()).map(|f| f.path.to_string_lossy().into_owned()).take(40).collect(),
        machine: model,
        opts,
        engine: None,
        cover: None,
        root: Some(root.to_string()),
        edited: false,
        added: now(),
        played: 0,
        plays: 0,
    }
}

/// Titlurile dintr-o listă de imagini, grupate după nume.
pub fn micro_titles(root: &str, files: Vec<PathBuf>, r: &Root, p: &Progress) -> Vec<Title> {
    // Citirea antetelor este limitată de disc, deci se împarte pe câteva fire.
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let chunk = files.len().div_ceil(n).max(1);
    let found: Vec<Found> = std::thread::scope(|s| {
        let hs: Vec<_> = files
            .chunks(chunk)
            .map(|c| {
                s.spawn(move || {
                    c.iter()
                        .take_while(|_| !p.cancel.load(Relaxed))
                        .filter_map(|f| {
                            let m = media::inspect(f)?;
                            let wanted = if m.section == Section::Spectrum { r.spectrum } else { r.commodore };
                            wanted.then(|| {
                                p.found.fetch_add(1, Relaxed);
                                Found { e: media::ext(f), n: names::parse(&media::stem(f)), path: f.clone(), m }
                            })
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
    });
    let mut groups: HashMap<(Section, String), Vec<Found>> = HashMap::new();
    for f in found {
        let k = names::group_key(&f.n.title);
        let k = if k.is_empty() { f.path.to_string_lossy().into_owned() } else { k };
        groups.entry((f.m.section, k)).or_default().push(f);
    }
    groups.into_values().map(|g| micro_title(root, g)).collect()
}

fn add_covers(titles: &mut [Title], images: Vec<PathBuf>, home: &Path, p: &Progress) {
    let ix = covers::ImageIndex::new(images);
    let mut per_dir: HashMap<PathBuf, usize> = HashMap::new();
    for t in titles.iter() {
        if let Some(d) = Path::new(&t.path).parent() {
            *per_dir.entry(d.to_path_buf()).or_default() += 1;
        }
    }
    let (dir, cache) = (home.join("covers"), home.join("cache"));
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let chunk = titles.len().div_ceil(n).max(1);
    let (ix, per_dir, dir, cache) = (&ix, &per_dir, &dir, &cache);
    std::thread::scope(|s| {
        for c in titles.chunks_mut(chunk) {
            s.spawn(move || {
                for t in c.iter_mut().take_while(|_| !p.cancel.load(Relaxed)) {
                    let shared = t.section != Section::Pc && Path::new(&t.path).parent().and_then(|d| per_dir.get(d)).is_some_and(|n| *n > 1);
                    t.cover = ix.find(t, shared).or_else(|| covers::from_media(t, dir, cache));
                }
            });
        }
    });
}

pub fn run(r: &Root, p: &Progress, home: &Path) -> (Vec<Title>, Summary) {
    let mut h = Haul::default();
    collect(Path::new(&r.path), 24, r, p, &mut h);
    let mut titles = micro_titles(&r.path, h.files, r, p);
    for d in h.pcs {
        if p.cancel.load(Relaxed) {
            break;
        }
        if let Some(mut t) = pc::title_from(&d, Kind::Game) {
            t.root = Some(r.path.clone());
            p.found.fetch_add(1, Relaxed);
            titles.push(t);
        }
    }
    add_covers(&mut titles, h.images, home, p);
    let count = |s| titles.iter().filter(|t| t.section == s).count();
    let sum = Summary {
        files: p.files.load(Relaxed),
        titles: titles.len(),
        spectrum: count(Section::Spectrum),
        commodore: count(Section::Commodore),
        pc: count(Section::Pc),
        music: h.music,
        covers: titles.iter().filter(|t| t.cover.is_some()).count(),
        cancelled: p.cancel.load(Relaxed),
        ..Default::default()
    };
    (titles, sum)
}
