//! Jurnalul jucătorului: favorite, starea jocului, nota, însemnările și timpul jucat.
//! Stă separat de bibliotecă, deci un titlu scos de pe raft și pus la loc își regăsește însemnările.

use crate::{info::Cheat, model::*};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// O partidă mai scurtă nu intră în jurnal: jocul a fost numai deschis.
pub const SHORT: u64 = 20;
const LONG: u64 = 2 * 86400;
const TEXT: usize = 4000;
const CHEATS: usize = 60;
const GUIDES: usize = 30;
const STATES: [&str; 4] = ["", "todo", "now", "done"];

/// Un ghid pus de jucător: o adresă, un document de pe calculatorul lui sau un text scris de el.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guide {
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// Documente și imagini; un program nu este un ghid.
pub const DOCS: [&str; 15] = ["pdf", "txt", "htm", "html", "md", "doc", "docx", "rtf", "odt", "epub", "png", "jpg", "jpeg", "gif", "webp"];

/// Un rând de text, fără semne de control, cel mult `n` litere.
fn line(v: &Value, n: usize) -> String {
    v.as_str().unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).take(n).collect()
}

/// Mai multe rânduri, fără semne de control.
fn page(s: &str, n: usize) -> String {
    s.trim_end().chars().filter(|c| !c.is_control() || *c == '\n').take(n).collect()
}

fn cheats(v: &[Value]) -> Vec<Cheat> {
    v.iter().map(|c| Cheat { effect: line(&c["effect"], 160), code: line(&c["code"], 400) }).filter(|c| !c.effect.is_empty() || !c.code.is_empty()).take(CHEATS).collect()
}

fn guides(v: &[Value]) -> Vec<Guide> {
    v.iter()
        .map(|g| {
            let (url, file) = (line(&g["url"], 600), g["file"].as_str().unwrap_or_default());
            Guide {
                title: line(&g["title"], 160),
                url: if url.starts_with("https://") || url.starts_with("http://") { url } else { String::new() },
                file: if DOCS.contains(&crate::media::ext(std::path::Path::new(file)).as_str()) { file.chars().take(1000).collect() } else { String::new() },
                text: page(g["text"].as_str().unwrap_or_default(), 12000),
            }
        })
        .filter(|g| !g.url.is_empty() || !g.file.is_empty() || !g.text.is_empty())
        .take(GUIDES)
        .collect()
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub fav: bool,
    /// Gol, `todo` (de jucat), `now` (în curs) sau `done` (terminat).
    pub state: String,
    /// De la 1 la 5; 0 = fără notă.
    pub stars: u8,
    pub text: String,
    /// Codurile și ghidurile puse de jucător. Se scriu și goale: altfel ștergerea ultimului nu ar ajunge la cont.
    pub cheats: Vec<Cheat>,
    pub guides: Vec<Guide>,
    /// Când a fost schimbată ultima dată; între două calculatoare câștigă cea mai nouă.
    pub at: u64,
}

impl Note {
    /// Schimbă numai ce este trimis. O însemnare cu ora ei, venită din altă parte, o înlocuiește pe cea mai veche.
    pub fn patch(&mut self, v: &Value, now: u64) -> Result<bool> {
        let sent = v["at"].as_u64().map(|a| a.min(now));
        if sent.is_some_and(|a| a <= self.at) {
            return Ok(false);
        }
        // O aplicație mai veche nu știe de coduri și ghiduri: ce nu trimite rămâne cum era.
        let mut n = if sent.is_some() { Note { cheats: self.cheats.clone(), guides: self.guides.clone(), ..Default::default() } } else { self.clone() };
        if let Some(x) = v["fav"].as_bool() {
            n.fav = x;
        }
        if let Some(x) = v["state"].as_str() {
            if !STATES.contains(&x) {
                return err("bad_args", "state");
            }
            n.state = x.into();
        }
        if let Some(x) = v["stars"].as_u64() {
            if x > 5 {
                return err("bad_args", "stars");
            }
            n.stars = x as u8;
        }
        if let Some(x) = v["text"].as_str() {
            n.text = page(x, TEXT);
        }
        if let Some(x) = v["cheats"].as_array() {
            n.cheats = cheats(x);
        }
        if let Some(x) = v["guides"].as_array() {
            n.guides = guides(x);
            // Documentele de pe acest calculator nu pleacă nicăieri, deci nici nu lipsesc dintr-o însemnare venită din altă parte.
            if sent.is_some() {
                let here = self.guides.iter().filter(|g| !g.file.is_empty() && !n.guides.contains(g)).cloned().collect::<Vec<_>>();
                n.guides.extend(here);
            }
        }
        n.at = self.at;
        if n == *self && sent.is_none() {
            return Ok(false);
        }
        n.at = sent.unwrap_or(now);
        *self = n;
        Ok(true)
    }

    /// Ce poate pleca la cont: fără documentele de pe acest calculator.
    pub fn shared(&self) -> Note {
        let mut n = self.clone();
        n.guides.retain_mut(|g| {
            g.file.clear();
            !g.url.is_empty() || !g.text.is_empty()
        });
        n
    }

    /// Filtrul raftului: `fav` sau una dintre stări.
    pub fn is(&self, mark: &str) -> bool {
        if mark == "fav" { self.fav } else { self.state == mark }
    }
}

/// O partidă adevărată: nici din viitor, nici mai lungă decât timpul trecut de la începutul ei.
pub fn sane(at: u64, secs: u64, now: u64) -> bool {
    at > 1_600_000_000 && (1..=LONG).contains(&secs) && at + secs <= now + 120
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Play {
    pub id: String,
    pub name: String,
    pub at: u64,
    pub secs: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Diary {
    pub notes: BTreeMap<String, Note>,
    pub log: Vec<Play>,
}

impl Diary {
    /// Timpul unei partide, trimis din când în când cât ține ea; `at` este începutul.
    pub fn tick(&mut self, id: &str, name: &str, at: u64, secs: u64, now: u64) -> bool {
        if !sane(at, secs, now) {
            return false;
        }
        if let Some(p) = self.log.iter_mut().rev().find(|p| p.at == at && p.id == id) {
            let more = secs > p.secs;
            p.secs = p.secs.max(secs);
            return more;
        }
        let i = self.log.partition_point(|p| p.at <= at);
        self.log.insert(i, Play { id: id.into(), name: name.into(), at, secs });
        // Un joc de pe lista „De jucat” tocmai a fost început.
        if let Some(n) = self.notes.get_mut(id).filter(|n| n.state == "todo" && n.at <= at) {
            (n.state, n.at) = ("now".into(), now);
        }
        true
    }

    /// Adaugă ce lipsește aici dintr-un alt jurnal; între două însemnări rămâne cea mai nouă.
    pub fn join(&mut self, other: Diary, now: u64) -> Result<()> {
        for (id, n) in other.notes {
            self.notes.entry(id).or_default().patch(&serde_json::to_value(n)?, now)?;
        }
        for p in other.log.into_iter().filter(|p| sane(p.at, p.secs, now)) {
            match self.log.iter_mut().find(|x| x.at == p.at && x.id == p.id) {
                Some(x) => x.secs = x.secs.max(p.secs),
                None => self.log.insert(self.log.partition_point(|x| x.at <= p.at), p),
            }
        }
        Ok(())
    }

    /// Secunde și partide, pentru fiecare titlu.
    pub fn time(&self) -> HashMap<&str, (u64, u32)> {
        let mut m: HashMap<&str, (u64, u32)> = HashMap::new();
        for p in &self.log {
            let e = m.entry(&p.id).or_default();
            *e = (e.0 + p.secs, e.1 + 1);
        }
        m
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn notes_change_only_what_is_sent() {
        let mut n = Note::default();
        assert!(n.patch(&json!({"fav": true, "text": "parola: \u{7}LIVADA\n\n"}), 100).unwrap());
        assert!(n.patch(&json!({"stars": 4, "state": "todo"}), 110).unwrap());
        assert_eq!(n, Note { fav: true, state: "todo".into(), stars: 4, text: "parola: LIVADA".into(), at: 110, ..Default::default() });
        // Nimic nou: ora rămâne.
        assert!(!n.patch(&json!({"fav": true}), 120).unwrap() && n.at == 110);
        assert!(n.patch(&json!({"state": "altceva"}), 130).is_err() && n.patch(&json!({"stars": 6}), 130).is_err() && n.at == 110);
        // De pe alt calculator: cea mai veche nu o strică pe cea de aici, cea mai nouă o înlocuiește cu totul.
        assert!(!n.patch(&json!({"fav": false, "at": 105}), 200).unwrap());
        assert!(n.patch(&json!({"state": "done", "at": 150}), 200).unwrap());
        assert_eq!(n, Note { state: "done".into(), at: 150, ..Default::default() });
        // Un ceas dat înainte nu blochează schimbările de mai târziu.
        assert!(n.patch(&json!({"fav": true, "at": 9_999_999_999u64}), 210).unwrap() && n.at == 210);
        assert!(n.is("fav") && !n.is("done"));
    }

    #[test]
    fn own_cheats_and_guides() {
        let mut n = Note::default();
        let g = json!([{"title": "Harta", "url": "https://example.com/harta"}, {"title": "Carte", "file": "D:\\Ghiduri\\carte.PDF"}, {"title": "Notițe", "text": "1. sus\n2. jos\n\n"}, {"title": "Rău", "url": "javascript:alert(1)"}, {"title": "Rău", "file": "C:\\x.exe"}]);
        assert!(n.patch(&json!({"cheats": [{"effect": "Vieți", "code": "POKE 35136,0"}, {"effect": " ", "code": ""}], "guides": g}), 100).unwrap());
        assert_eq!((n.cheats.len(), n.guides.len(), n.guides[2].text.as_str()), (1, 3, "1. sus\n2. jos"));
        let s = n.shared();
        assert_eq!((s.guides.len(), s.cheats.len()), (2, 1));
        assert!(!serde_json::to_string(&s).unwrap().contains("Ghiduri"));
        // O aplicație mai veche trimite numai ce știe; documentul de aici rămâne și când vine o listă nouă.
        assert!(n.patch(&json!({"fav": true, "state": "", "stars": 0, "text": "", "at": 150}), 200).unwrap() && n.cheats.len() == 1 && n.guides.len() == 3);
        assert!(n.patch(&json!({"cheats": [], "guides": [{"title": "Nou", "url": "http://example.com"}], "at": 160}), 200).unwrap());
        assert_eq!((n.cheats.len(), n.guides.iter().map(|g| g.title.as_str()).collect::<Vec<_>>()), (0, vec!["Nou", "Carte"]));
    }

    #[test]
    fn two_diaries_become_one() {
        let t0 = 1_800_000_000;
        let (mut a, mut b) = (Diary::default(), Diary::default());
        a.notes.insert("x".into(), Note { stars: 2, at: 10, ..Default::default() });
        b.notes.insert("x".into(), Note { stars: 5, at: 5, ..Default::default() });
        b.notes.insert("y".into(), Note { fav: true, at: 5, ..Default::default() });
        a.tick("x", "X", t0, 60, t0 + 900);
        b.tick("x", "X", t0, 90, t0 + 900);
        b.tick("y", "Y", t0 - 50, 40, t0 + 900);
        a.join(b, t0 + 900).unwrap();
        assert_eq!((a.notes["x"].stars, a.notes["y"].fav), (2, true));
        assert_eq!(a.log.iter().map(|p| (p.id.as_str(), p.secs)).collect::<Vec<_>>(), [("y", 40), ("x", 90)]);
    }

    #[test]
    fn a_game_session_is_counted_once() {
        let (mut d, t0) = (Diary::default(), 1_800_000_000);
        d.notes.insert("a".into(), Note { state: "todo".into(), at: 5, ..Default::default() });
        for s in [60, 120, 90] {
            d.tick("a", "A", t0, s, t0 + 130);
        }
        assert_eq!((d.log.len(), d.log[0].secs, d.notes["a"].state.as_str()), (1, 120, "now"));
        assert!(!d.tick("a", "A", t0, 4000, t0 + 130), "mai mult decât a trecut");
        assert!(!d.tick("a", "A", t0 + 9000, 60, t0 + 130), "din viitor");
        // Una mai veche, adusă de pe site, intră la locul ei.
        assert!(d.tick("b", "B", t0 - 500, 40, t0 + 130));
        assert_eq!(d.log.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
        d.tick("a", "A", t0 + 200, 30, t0 + 300);
        assert_eq!(d.time()["a"], (150, 2));
    }

    #[test]
    fn a_deleted_cheat_stays_deleted_everywhere() {
        let (mut here, mut there) = (Note::default(), Note::default());
        here.patch(&json!({"cheats": [{"effect": "Vieți", "code": "POKE 1,0"}], "guides": [{"title": "Harta", "text": "sus"}]}), 10).unwrap();
        there.patch(&json!(here.shared()), 11).unwrap();
        assert_eq!((there.cheats.len(), there.guides.len()), (1, 1));
        here.patch(&json!({"cheats": [], "guides": []}), 20).unwrap();
        there.patch(&json!(here.shared()), 21).unwrap();
        assert!(there.cheats.is_empty() && there.guides.is_empty());
        // O aplicație 1.5, care nu știe de ele, nu le șterge.
        here.patch(&json!({"cheats": [{"effect": "Vieți", "code": "POKE 1,0"}]}), 30).unwrap();
        here.patch(&json!({"fav": true, "state": "", "stars": 0, "text": "", "at": 40}), 41).unwrap();
        assert!(here.fav && here.cheats.len() == 1);
    }
}
