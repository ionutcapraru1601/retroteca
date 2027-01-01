//! Jurnalul jucătorului: favorite, starea jocului, nota, însemnările și timpul jucat.
//! Stă separat de bibliotecă, deci un titlu scos de pe raft și pus la loc își regăsește însemnările.

use crate::model::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

/// O partidă mai scurtă nu intră în jurnal: jocul a fost numai deschis.
pub const SHORT: u64 = 20;
const LONG: u64 = 2 * 86400;
const TEXT: usize = 4000;
const STATES: [&str; 4] = ["", "todo", "now", "done"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub fav: bool,
    /// Gol, `todo` (de jucat), `now` (în curs) sau `done` (terminat).
    pub state: String,
    /// De la 1 la 5; 0 = fără notă.
    pub stars: u8,
    pub text: String,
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
        let mut n = if sent.is_some() { Note::default() } else { self.clone() };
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
            n.text = x.trim_end().chars().filter(|c| !c.is_control() || *c == '\n').take(TEXT).collect();
        }
        n.at = self.at;
        if n == *self && sent.is_none() {
            return Ok(false);
        }
        n.at = sent.unwrap_or(now);
        *self = n;
        Ok(true)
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
        assert_eq!(n, Note { fav: true, state: "todo".into(), stars: 4, text: "parola: LIVADA".into(), at: 110 });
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
}
