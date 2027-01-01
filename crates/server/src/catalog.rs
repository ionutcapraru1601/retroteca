//! Colecția liberă: titluri pe care autorii lor permit să fie jucate și copiate.
//! `catalog/catalog.json` ține lista, `catalog/files/` ține fișierele și coperțile.
//! `catalog/invitati.json`, dacă există, aduce jocurile altor autori, care au voie numai pe site-uri gratuite:
//! nu intră nici în depozitul de cod, nici în kituri, ci numai pe server.

use retroteca_core::model::*;
use retroteca_core::{covers, media, names};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub year: Option<u16>,
    pub section: Section,
    pub kind: Kind,
    pub machine: String,
    pub files: Vec<String>,
    /// Obligatorii: fără licență și sursă, un titlu nu intră în colecție.
    pub license: String,
    /// Licența scrisă în fiecare limbă, dacă nu este una cu nume.
    #[serde(default)]
    pub license_in: std::collections::BTreeMap<String, String>,
    pub source: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub about: std::collections::BTreeMap<String, String>,
    /// Descrierea mai lungă, pe aliniate, în aceleași limbi ca `about`.
    #[serde(default)]
    pub story: std::collections::BTreeMap<String, String>,
    /// Gen, dată, editor, muzică și celelalte, numai ce s-a putut verifica (vezi `facts` în ui/shelf.js).
    #[serde(default)]
    pub facts: Value,
    #[serde(default)]
    pub cover: Option<String>,
    /// Limba jocului, dacă același joc are și altă variantă: „ro” se arată celor cu interfața în română, „en” tuturor celorlalți.
    #[serde(default)]
    pub lang: Option<String>,
    /// Ce taste vrea jocul pentru săgeți: cursor, sinclair, qaop sau ioqa.
    #[serde(default)]
    pub keys: Option<String>,
    /// Tasta care alege tastatura din meniul jocului sau îl pornește, cu numele ei din browser („Digit1”); pe telefon iese în evidență.
    #[serde(default)]
    pub press: Option<String>,
    /// Unde își ține jocul scorul în memorie (vezi ui/scores.js).
    #[serde(default)]
    pub score: Option<Value>,
    /// Lista de recorduri; variantele unui joc în mai multe limbi au una singură.
    #[serde(default)]
    pub board: Option<String>,
    /// Fișiere pentru calculatorul adevărat, pe lângă cele care se joacă aici.
    #[serde(default)]
    pub extra: Vec<String>,
}

/// Textul în limba cerută, altfel în engleză, altfel în singura limbă în care există.
fn said<'a>(m: &'a std::collections::BTreeMap<String, String>, lang: &str) -> &'a str {
    m.get(lang).or_else(|| m.get("en")).or_else(|| m.values().next()).map_or("", String::as_str)
}

impl Item {
    pub fn board(&self) -> &str {
        self.board.as_deref().unwrap_or(&self.id)
    }

    pub fn max_score(&self) -> Option<i64> {
        self.score.as_ref()?["max"].as_i64()
    }

    fn speaks(&self, lang: &str) -> bool {
        self.lang.as_deref().is_none_or(|l| (l == "ro") == (lang == "ro"))
    }

    pub fn about(&self, lang: &str) -> &str {
        said(&self.about, lang)
    }

    pub fn story(&self, lang: &str) -> &str {
        if self.story.is_empty() { self.about(lang) } else { said(&self.story, lang) }
    }

    /// O informație din `facts`, dacă se știe.
    pub fn fact(&self, name: &str) -> Option<&str> {
        self.facts[name].as_str()
    }
}

/// Săptămânile încep luni, la ora UTC.
pub fn week(now: u64) -> u64 {
    (now / 86400 + 3) / 7
}

pub struct Catalog {
    dir: PathBuf,
    pub items: Vec<Item>,
}

fn plain(f: &str) -> bool {
    !f.is_empty() && !f.starts_with('.') && !f.contains(['/', '\\', ':'])
}

impl Catalog {
    pub fn load(dir: &Path) -> std::result::Result<Catalog, Box<dyn std::error::Error>> {
        let mut items: Vec<Item> = vec![];
        for n in ["catalog.json", "invitati.json"] {
            let p = dir.join(n);
            if p.is_file() {
                items.extend(serde_json::from_slice::<Vec<Item>>(&std::fs::read(&p)?)?);
            }
        }
        let mut ids = std::collections::HashSet::new();
        if let Some(i) = items.iter().find(|i| !ids.insert(i.id.as_str())) {
            return Err(format!("{}: id de două ori", i.id).into());
        }
        let files = dir.join("files");
        for i in &items {
            if i.license.trim().is_empty() || i.source.trim().is_empty() {
                return Err(format!("{}: lipsește licența sau sursa", i.id).into());
            }
            if i.id.is_empty() || !i.id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return Err(format!("{}: id greșit", i.id).into());
            }
            for f in i.files.iter().chain(&i.cover).chain(&i.extra) {
                if !plain(f) || !files.join(f).is_file() {
                    return Err(format!("{}: lipsește {f}", i.id).into());
                }
            }
            if i.score.is_some() && i.max_score().is_none() {
                return Err(format!("{}: scorul nu are „max”", i.id).into());
            }
            if !i.story.is_empty() && !i.story.keys().eq(i.about.keys()) {
                return Err(format!("{}: descrierea lungă nu este în aceleași limbi cu cea scurtă", i.id).into());
            }
            if i.files.is_empty() {
                return Err(format!("{}: niciun fișier", i.id).into());
            }
        }
        items.sort_by_cached_key(|i| names::key(&i.name));
        Ok(Catalog { dir: files, items })
    }

    pub fn get(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }

    /// Ce vede cineva cu interfața în limba dată.
    pub fn shown<'a>(&'a self, lang: &'a str) -> impl Iterator<Item = &'a Item> {
        self.items.iter().filter(move |i| i.speaks(lang))
    }

    /// Jocurile cu recorduri, câte unul de listă, în limba celui care întreabă.
    pub fn scored<'a>(&'a self, lang: &'a str) -> Vec<&'a Item> {
        let mut v: Vec<&Item> = self.shown(lang).filter(|i| i.score.is_some()).collect();
        v.sort_by(|a, b| a.board().cmp(b.board()));
        v
    }

    /// Jocul provocării dintr-o săptămână: pe rând, toate cele cu recorduri.
    pub fn challenge<'a>(&'a self, lang: &'a str, week: u64) -> Option<&'a Item> {
        let v = self.scored(lang);
        (!v.is_empty()).then(|| v[week as usize % v.len()])
    }

    pub fn file(&self, f: &str) -> PathBuf {
        self.dir.join(f)
    }

    /// Filmul de prezentare, în română și în engleză.
    pub fn film(&self) -> PathBuf {
        self.dir.with_file_name("film")
    }

    /// Versiunea aplicației de desktop și kiturile ei; se citește la fiecare cerere, ca un kit nou să nu ceară repornire.
    pub fn release(&self) -> Value {
        std::fs::read(self.dir.with_file_name("release.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
    }

    /// Titlul, cu căi absolute, în forma folosită de nucleu.
    pub fn title(&self, i: &Item) -> Title {
        let m: Vec<String> = i.files.iter().map(|f| self.dir.join(f).to_string_lossy().into_owned()).collect();
        Title {
            id: i.id.clone(),
            name: i.name.clone(),
            year: i.year,
            section: i.section,
            kind: i.kind,
            path: m[0].clone(),
            exe: None,
            media: m,
            extra: vec![],
            alts: vec![],
            machine: i.machine.clone(),
            opts: Default::default(),
            engine: None,
            cover: None,
            root: None,
            edited: false,
            added: 0,
            played: 0,
            plays: 0,
        }
    }

    pub fn card(&self, i: &Item, lang: &str) -> Value {
        json!({"id": i.id, "name": i.name, "year": i.year, "section": i.section, "kind": i.kind, "machine": i.machine, "discs": i.files.len(), "free": true,
            "license": i.license_in.get(lang).unwrap_or(&i.license), "source": i.source, "author": i.author, "about": i.about(lang), "story": i.story(lang), "facts": i.facts, "keys": i.keys, "press": i.press, "score": i.score, "board": i.board(), "extra": i.extra,
            "ext": media::ext(Path::new(&i.files[0]))})
    }

    pub fn cover(&self, i: &Item, cache: &Path) -> Option<(Vec<u8>, &'static str)> {
        let p = match &i.cover {
            Some(c) => self.dir.join(c),
            // Ecranul de încărcare din caseta ZX, dacă există.
            None => covers::from_media(&self.title(i), &cache.join("covers"), &cache.join("unpack"))?.into(),
        };
        Some((covers::read(&p).ok()?, covers::mime(&p)))
    }
}
