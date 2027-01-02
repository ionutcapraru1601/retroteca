//! Fișa jocului: descriere, manuale, hărți, soluții și coduri.
//! ZX Spectrum: ZXInfo (ZXDB). Commodore și PC: Wikipedia și Internet Archive.
//! Fișierele de lângă joc sunt găsite și fără internet.

use crate::{covers::enc, media, model::*, names};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

const ZX: &str = "https://api.zxinfo.dk/v5";
const ZX_FILES: &str = "https://zxinfo.dk/media";
const WIKI: &str = "https://en.wikipedia.org/w/api.php";
const ARCHIVE: &str = "https://archive.org";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Link {
    /// `manual`, `map`, `walkthrough`, `cheats`, `inlay`, `page`.
    pub kind: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub file: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cheat {
    pub effect: String,
    /// Perechi adresă, valoare; gol pentru coduri tastate.
    pub code: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Info {
    pub about: String,
    /// Descrierea mai lungă și datele jocurilor din colecția noastră.
    pub story: String,
    pub facts: Value,
    pub source: String,
    pub source_url: String,
    pub year: Option<u16>,
    pub publisher: String,
    pub authors: Vec<String>,
    pub genre: String,
    pub controls: Vec<String>,
    /// Starea drepturilor, așa cum o dă ZXDB.
    pub availability: String,
    pub links: Vec<Link>,
    pub cheats: Vec<Cheat>,
    pub cover_url: String,
}

fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(20))).user_agent("Retroteca/0.1 (retro launcher; desktop)").build().into())
}

fn text(url: &str) -> Option<String> {
    let b = agent().get(url).call().ok()?.body_mut().with_config().limit(8 * 1024 * 1024).read_to_vec().ok()?;
    // Arhivele vechi folosesc Latin-1.
    Some(String::from_utf8(b).unwrap_or_else(|e| e.into_bytes().iter().map(|&c| c as char).collect()))
}

fn json(url: &str) -> Option<Value> {
    serde_json::from_str(&text(url)?).ok()
}

fn st(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}

fn same(a: &str, b: &str) -> bool {
    names::group_key(a) == names::group_key(b)
}

/// Fișier POK: `N` nume, `M`/`Z` bancă adresă valoare original, `Y` sfârșit.
pub fn parse_pok(s: &str) -> Vec<Cheat> {
    let mut v: Vec<Cheat> = vec![];
    for l in s.lines() {
        match l.chars().next() {
            Some('N') => v.push(Cheat { effect: l[1..].trim().to_string(), code: String::new() }),
            Some('M') | Some('Z') => {
                let n: Vec<&str> = l[1..].split_whitespace().collect();
                if let (Some(c), true) = (v.last_mut(), n.len() >= 3) {
                    if !c.code.is_empty() {
                        c.code.push_str(" : ");
                    }
                    c.code.push_str(&format!("POKE {},{}", n[1], if n[2] == "256" { "?" } else { n[2] }));
                }
            }
            Some('Y') => break,
            _ => {}
        }
    }
    v.retain(|c| !c.code.is_empty());
    v
}

fn zx_file(path: &str) -> String {
    let p: String = path.split('/').map(enc).collect::<Vec<_>>().join("/");
    format!("{ZX_FILES}{p}")
}

pub fn from_zx(s: &Value) -> Info {
    let mut i = Info {
        about: st(&s["remarks"]),
        source: "ZXInfo / ZXDB".into(),
        year: s["originalYearOfRelease"].as_u64().map(|y| y as u16),
        publisher: st(&s["publishers"][0]["name"]),
        genre: st(&s["genre"]),
        availability: st(&s["availability"]),
        ..Default::default()
    };
    i.authors = s["authors"].as_array().map(|a| a.iter().map(|x| st(&x["name"])).filter(|n| !n.is_empty()).take(6).collect()).unwrap_or_default();
    i.controls = s["controls"].as_array().map(|a| a.iter().map(|x| st(&x["control"])).filter(|n| !n.is_empty()).collect()).unwrap_or_default();
    for d in s["additionalDownloads"].as_array().into_iter().flatten() {
        let (ty, path) = (st(&d["type"]).to_lowercase(), st(&d["path"]));
        if path.is_empty() || path.contains("/denied/") {
            continue;
        }
        let name = path.rsplit('/').next().unwrap_or_default().to_string();
        let kind = if ty.contains("instruction") {
            "manual"
        } else if ty.contains("map") {
            "map"
        } else if ty.contains("solution") || ty.contains("hint") || ty.contains("walkthrough") {
            "walkthrough"
        } else if ty.contains("pok") {
            "cheats"
        } else if ty.contains("inlay") {
            if i.cover_url.is_empty() && ty.contains("front") {
                i.cover_url = zx_file(&path);
            }
            "inlay"
        } else {
            continue;
        };
        i.links.push(Link { kind: kind.into(), title: name, url: zx_file(&path), file: String::new() });
    }
    if i.cover_url.is_empty() {
        i.cover_url = s["screens"].as_array().and_then(|a| a.iter().find(|x| st(&x["type"]) == "Loading screen")).map(|x| zx_file(&st(&x["url"]))).unwrap_or_default();
    }
    i
}

fn zx(name: &str) -> Option<Info> {
    let r = json(&format!("{ZX}/search/{}?mode=tiny&size=10&contenttype=SOFTWARE", enc(name)))?;
    let hits = r["hits"]["hits"].as_array()?;
    // Titlul trebuie să coincidă și să fie pentru Spectrum, nu pentru SAM Coupé.
    let h = hits.iter().filter(|h| same(&st(&h["_source"]["title"]), name)).find(|h| {
        let m = st(&h["_source"]["machineType"]);
        m.contains("Spectrum") || m.contains("Next") || m.contains("Pentagon")
    })?;
    let id = st(&h["_id"]);
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let mut i = from_zx(&json(&format!("{ZX}/entries/{id}?mode=full"))?["_source"]);
    i.source_url = format!("https://zxinfo.dk/details/{id}");
    if let Some(p) = i.links.iter().find(|l| l.kind == "cheats") {
        i.cheats = text(&p.url).map(|t| parse_pok(&t)).unwrap_or_default();
    }
    Some(i)
}

fn wiki(name: &str, kind: Kind) -> Option<Info> {
    let what = if kind == Kind::Game { "video game" } else { "software" };
    let r = json(&format!(
        "{WIKI}?action=query&generator=search&gsrsearch={}&gsrlimit=5&prop=extracts%7Cpageimages%7Cinfo&exintro=1&explaintext=1&exlimit=5&inprop=url&pithumbsize=500&pilicense=any&format=json",
        enc(&format!("{name} {what}"))
    ))?;
    let p = r["query"]["pages"].as_object()?.values().find(|p| {
        let t = st(&p["title"]);
        same(t.split(" (").next().unwrap_or(&t), name)
    })?;
    let about: String = st(&p["extract"]).chars().take(1200).collect();
    let cover = st(&p["thumbnail"]["source"]);
    Some(Info {
        source: "Wikipedia (CC BY-SA)".into(),
        source_url: st(&p["fullurl"]),
        cover_url: if cover.to_lowercase().contains(".svg") { String::new() } else { cover },
        about,
        ..Default::default()
    })
}

fn archive_manuals(name: &str, section: Section) -> Vec<Link> {
    let q = format!("title:(\"{}\") AND mediatype:texts AND (title:(manual OR instructions))", name.replace('"', ""));
    let r = json(&format!("{ARCHIVE}/advancedsearch.php?q={}&fl%5B%5D=identifier&fl%5B%5D=title&rows=6&output=json", enc(&q)));
    let k = names::group_key(name);
    let _ = section;
    r.and_then(|r| r["response"]["docs"].as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter(|d| names::group_key(&st(&d["title"])).starts_with(&k))
        .map(|d| Link { kind: "manual".into(), title: st(&d["title"]), url: format!("{ARCHIVE}/details/{}", enc(&st(&d["identifier"]))), file: String::new() })
        .collect()
}

/// Manuale și ghiduri aflate deja lângă joc.
pub fn local_docs(t: &Title) -> Vec<Link> {
    let p = Path::new(&t.path);
    let dir: PathBuf = if t.section == Section::Pc { p.into() } else { p.parent().map(Into::into).unwrap_or_default() };
    let mut dirs = vec![dir.clone()];
    let mut files = vec![];
    let keys = [names::group_key(&t.name), names::group_key(&names::parse(&media::stem(p)).title)];
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        let n = names::key(&e.file_name().to_string_lossy());
        if e.path().is_dir() && ["doc", "docs", "manual", "manuals", "manuale", "extras", "help"].contains(&n.as_str()) {
            dirs.push(e.path());
        }
    }
    for d in dirs {
        files.extend(std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).take(3000));
    }
    let skip = ["license", "eula", "copying", "changelog", "credits", "file id", "vendor", "order"];
    files
        .into_iter()
        .filter(|f| matches!(media::ext(f).as_str(), "pdf" | "txt" | "doc" | "htm" | "html" | "md" | "me"))
        .filter_map(|f| {
            let n = names::key(&media::stem(&f));
            if skip.iter().any(|s| n.starts_with(s)) {
                return None;
            }
            // Într-un dosar comun contează numai documentele cu numele jocului.
            let mine = keys.iter().any(|k| k.len() > 2 && n.contains(k.as_str()));
            if t.section != Section::Pc && !mine {
                return None;
            }
            let has = |w: &[&str]| w.iter().any(|x| n.contains(x));
            let kind = if has(&["walk", "solution", "hint", "guide", "solutie"]) {
                "walkthrough"
            } else if has(&["cheat", "poke", "coduri"]) {
                "cheats"
            } else {
                "manual"
            };
            Some(Link { kind: kind.into(), title: f.file_name()?.to_string_lossy().into_owned(), url: String::new(), file: f.to_string_lossy().into_owned() })
        })
        .take(12)
        .collect()
}

/// Linkuri de căutare: aplicația nu copiază soluțiile, ci le deschide la sursă.
fn searches(t: &Title) -> Vec<Link> {
    let sys = match t.section {
        Section::Pc => "PC DOS",
        Section::Spectrum => "ZX Spectrum",
        Section::Commodore => "Commodore 64",
    };
    let go = |kind: &str, title: &str, base: &str, q: String| Link { kind: kind.into(), title: title.into(), url: format!("{base}{}", enc(&q)), file: String::new() };
    let mut v = vec![
        go("walkthrough", "Walkthrough · DuckDuckGo", "https://duckduckgo.com/?q=", format!("{} {sys} walkthrough", t.name)),
        go("walkthrough", "Longplay · YouTube", "https://www.youtube.com/results?search_query=", format!("{} {sys} longplay", t.name)),
        go("cheats", "Cheats · DuckDuckGo", "https://duckduckgo.com/?q=", format!("{} {sys} cheats codes pokes", t.name)),
    ];
    if t.section == Section::Pc {
        v.push(go("page", "PCGamingWiki", "https://www.pcgamingwiki.com/w/index.php?search=", t.name.clone()));
    }
    v
}

fn cache_file(t: &Title, dir: &Path) -> PathBuf {
    dir.join(format!("{}.json", t.id))
}

/// `online` = utilizatorul a pornit căutarea pe internet; se trimite numai numele titlului.
pub fn get(t: &Title, dir: &Path, online: bool, refresh: bool) -> Info {
    let f = cache_file(t, dir);
    let cached: Option<Info> = if refresh { None } else { std::fs::read(&f).ok().and_then(|b| serde_json::from_slice(&b).ok()) };
    let mut i = match cached {
        Some(i) => i,
        None if online => {
            let found = if t.section == Section::Spectrum { zx(&t.name).or_else(|| wiki(&t.name, t.kind)) } else { wiki(&t.name, t.kind) };
            let mut i = found.clone().unwrap_or_default();
            if !i.links.iter().any(|l| l.kind == "manual") {
                i.links.extend(archive_manuals(&t.name, t.section));
            }
            if found.is_some() || !i.links.is_empty() {
                let _ = std::fs::create_dir_all(dir);
                let _ = serde_json::to_vec(&i).map(|b| std::fs::write(&f, b));
            }
            i
        }
        None => Info::default(),
    };
    let mut links = local_docs(t);
    links.append(&mut i.links);
    links.extend(searches(t));
    i.links = links;
    i
}

/// Descarcă imaginea de copertă indicată de fișă.
pub fn cover(i: &Info, t: &Title, dir: &Path) -> Option<String> {
    if !i.cover_url.starts_with("https://") {
        return None;
    }
    let d = agent().get(&i.cover_url).call().ok()?.body_mut().with_config().limit(20 * 1024 * 1024).read_to_vec().ok()?;
    let e = match d.get(..4)? {
        [0x89, b'P', b'N', b'G'] => "png",
        [0xFF, 0xD8, ..] => "jpg",
        b"GIF8" => "gif",
        b"RIFF" => "webp",
        _ => return None,
    };
    std::fs::create_dir_all(dir).ok()?;
    let out = dir.join(format!("{}.{e}", t.id));
    std::fs::write(&out, d).ok()?;
    Some(out.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pok_file() {
        let c = parse_pok("NInfinite lives\nZ  8 35136 0 53\nNNo guardians\nM  8 34 1 0\nZ  8 35 256 0\nY\nNdupa\n");
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].effect.as_str(), c[0].code.as_str()), ("Infinite lives", "POKE 35136,0"));
        assert_eq!(c[1].code, "POKE 34,1 : POKE 35,?");
    }

    #[test]
    fn zx_entry() {
        let v = serde_json::json!({"remarks":"Famous.","originalYearOfRelease":1983,"availability":"Distribution denied - still for sale",
            "publishers":[{"name":"Bug-Byte"}],"authors":[{"name":"Matthew Smith"}],
            "additionalDownloads":[{"type":"Instructions","path":"/pub/a b.txt"},{"type":"Inlay - Front","path":"/x/f.jpg"},{"type":"Game map","path":"/denied/m.gif"}]});
        let i = from_zx(&v);
        assert_eq!(i.links.len(), 2);
        assert_eq!(i.links[0].url, "https://zxinfo.dk/media/pub/a%20b.txt");
        assert_eq!(i.cover_url, "https://zxinfo.dk/media/x/f.jpg");
    }
}
