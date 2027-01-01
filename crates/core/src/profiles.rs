//! Baza de titluri cunoscute: an, fel și mașina potrivită.

use crate::{model::*, names};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Debug, Deserialize)]
pub struct PcProfile {
    pub n: String,
    pub y: u16,
    pub k: Kind,
    pub m: Vec<String>,
    #[serde(default)]
    pub f: Vec<String>,
    #[serde(default)]
    pub x: Vec<String>,
    pub p: String,
    pub os: String,
    pub ram: u32,
    pub snd: String,
    pub vid: String,
}

#[derive(Debug, Deserialize)]
pub struct MicroProfile {
    pub n: String,
    pub y: u16,
    pub k: Kind,
    pub m: Vec<String>,
    pub model: String,
    #[serde(default)]
    pub opts: Opts,
}

#[derive(Debug, Deserialize)]
pub struct Db {
    pub pc: Vec<PcProfile>,
    pub spectrum: Vec<MicroProfile>,
    pub commodore: Vec<MicroProfile>,
}

pub fn db() -> &'static Db {
    static DB: OnceLock<Db> = OnceLock::new();
    DB.get_or_init(|| serde_json::from_str(include_str!("../data/profiles.json")).expect("profiles.json"))
}

/// PC: un fișier distinctiv câștigă, apoi cea mai lungă cheie găsită în numele dosarului.
pub fn find_pc(name: &str, files: &[String]) -> Option<&'static PcProfile> {
    let by_file = db().pc.iter().map(|p| (p.f.iter().filter(|f| files.contains(f)).count(), p)).filter(|(n, _)| *n > 0).max_by_key(|(n, _)| *n);
    if let Some((_, p)) = by_file {
        return Some(p);
    }
    let hay = format!(" {} ", names::key(name));
    db().pc
        .iter()
        .flat_map(|p| p.m.iter().map(move |m| (m, p)))
        .filter(|(m, _)| hay.contains(&format!(" {m} ")))
        .max_by_key(|(m, _)| m.len())
        .map(|(_, p)| p)
}

/// ZX și Commodore: numai potrivire pe titlul întreg, ca „Knights of Doom” să nu devină „Doom”.
pub fn find_micro(section: Section, title: &str) -> Option<&'static MicroProfile> {
    let list = match section {
        Section::Spectrum => &db().spectrum,
        Section::Commodore => &db().commodore,
        Section::Pc => return None,
    };
    let k = names::group_key(title);
    let head = names::group_key(title.split(" - ").next().unwrap_or(title));
    let hit = |k: &str| list.iter().find(|p| names::group_key(&p.n) == k || p.m.iter().any(|m| names::group_key(m) == k));
    hit(&k).or_else(|| hit(&head))
}
