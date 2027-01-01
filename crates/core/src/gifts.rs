//! Jocurile noastre, puse pe raft la prima pornire. Vin în program, din `catalog/`.

use crate::{info::Info, model::*, write_atomic};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const LIST: &str = include_str!("../../../catalog/catalog.json");
const FILES: &[(&str, &[u8])] = &[
    ("CasetaLuiBitu-ZX48K-RO.tap", include_bytes!("../../../catalog/files/CasetaLuiBitu-ZX48K-RO.tap")),
    ("BitusTape-ZX48K-EN.tap", include_bytes!("../../../catalog/files/BitusTape-ZX48K-EN.tap")),
    ("bitu.jpg", include_bytes!("../../../catalog/files/bitu.jpg")),
    ("livada.tap", include_bytes!("../../../catalog/files/livada.tap")),
    ("livada.png", include_bytes!("../../../catalog/files/livada.png")),
    ("stele.prg", include_bytes!("../../../catalog/files/stele.prg")),
    ("stele.png", include_bytes!("../../../catalog/files/stele.png")),
];

#[derive(Deserialize)]
struct Gift {
    id: String,
    name: String,
    year: Option<u16>,
    section: Section,
    kind: Kind,
    machine: String,
    files: Vec<String>,
    author: String,
    cover: String,
    about: BTreeMap<String, String>,
    #[serde(default)]
    story: BTreeMap<String, String>,
    #[serde(default)]
    facts: Value,
    #[serde(default)]
    lang: Option<String>,
    #[serde(default)]
    board: Option<String>,
    #[serde(default)]
    keys: Option<String>,
    #[serde(default)]
    score: Option<Value>,
}

impl Gift {
    /// Alt id decât cel dat de scanare, ca un joc al utilizatorului cu același nume să rămână al lui.
    fn title_id(&self) -> String {
        hash_id(&format!("retroteca|{}", self.id))
    }
}

/// Titlurile din colecție ale căror fișiere vin în program.
fn all() -> Vec<Gift> {
    let has = |f: &String| FILES.iter().any(|(n, _)| n == f);
    let v: Vec<Gift> = serde_json::from_str(LIST).unwrap_or_default();
    v.into_iter().filter(|g| !g.files.is_empty() && g.files.iter().chain([&g.cover]).all(has)).collect()
}

/// Jocul din colecție vine în program.
pub fn has(item: &str) -> bool {
    all().iter().any(|g| g.id == item)
}

/// Id-ul din colecție al unui titlu de pe raft.
pub fn item(title: &str) -> Option<String> {
    all().into_iter().find(|g| g.title_id() == title).map(|g| g.id)
}

/// Tastele și locul scorului, pentru jucător.
pub fn card(title: &str) -> Option<Value> {
    all().into_iter().find(|g| g.title_id() == title).map(|g| json!({"keys": g.keys, "score": g.score}))
}

fn dir(home: &Path) -> PathBuf {
    home.join("retroteca")
}

/// Pune pe raft jocurile care nu au mai fost puse și le împrospătează fișierele pe cele rămase.
/// `given` ține minte ce a fost pus: un joc scos de utilizator nu se întoarce.
/// Întoarce `true` dacă s-a schimbat ceva în bibliotecă.
/// Un joc cu variante în mai multe limbi vine o singură dată, în limba interfeței.
pub fn put(home: &Path, titles: &mut BTreeMap<String, Title>, given: &mut Vec<String>, lang: &str) -> Result<bool> {
    let (dir, mut changed) = (dir(home), false);
    let at = |f: &str| dir.join(f).to_string_lossy().into_owned();
    for g in all() {
        let id = g.title_id();
        let once = g.board.as_ref().unwrap_or(&g.id);
        let new = !given.contains(once) && g.lang.as_deref().is_none_or(|l| !lang.is_empty() && (l == "ro") == (lang == "ro"));
        if !new && !titles.contains_key(&id) {
            continue;
        }
        std::fs::create_dir_all(&dir)?;
        for (n, b) in FILES.iter().filter(|(n, _)| g.cover == *n || g.files.iter().any(|f| f == n)) {
            if std::fs::read(dir.join(n)).ok().as_deref() != Some(*b) {
                write_atomic(&dir.join(n), b)?;
            }
        }
        if new {
            given.push(once.clone());
            changed = true;
        }
        let media: Vec<String> = g.files.iter().map(|f| at(f)).collect();
        let t = titles.entry(id.clone()).or_insert_with(|| Title {
            id,
            name: g.name,
            year: g.year,
            section: g.section,
            kind: g.kind,
            path: String::new(),
            exe: None,
            media: vec![],
            extra: vec![],
            alts: vec![],
            machine: g.machine,
            opts: Opts::new(),
            engine: None,
            cover: Some(at(&g.cover)),
            root: None,
            edited: false,
            added: now(),
            played: 0,
            plays: 0,
        });
        // Dosarul de date poate fi mutat.
        if t.path != media[0] {
            t.path = media[0].clone();
            t.media = media;
            changed = true;
        }
    }
    Ok(changed)
}

/// Descrierea unui joc de-al nostru, fără nicio căutare pe internet.
pub fn info(t: &Title, lang: &str) -> Option<Info> {
    let g = all().into_iter().find(|g| g.title_id() == t.id)?;
    let said = |m: &BTreeMap<String, String>| m.get(lang).or_else(|| m.get("en")).or_else(|| m.values().next()).cloned().unwrap_or_default();
    Some(Info { about: said(&g.about), story: said(&g.story), facts: g.facts, year: g.year, authors: vec![g.author], ..Default::default() })
}
