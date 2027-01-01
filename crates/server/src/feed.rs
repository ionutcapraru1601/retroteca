//! Ce apare pe retrolab.ro: știri, știri din lume, recenzii, revista și jocurile programART.
//! Site-ul nu are un flux de date, deci paginile lui publice se citesc la intervale rare.
//! Ultima variantă bună rămâne pe disc: BBS-ul are ce arăta și când site-ul nu răspunde.

use crate::photo::{self, Photo};
use retroteca_core::model::now;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::Duration;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Story {
    /// Calea pe site sau, la știrile din lume, adresa întreagă a sursei.
    pub link: String,
    pub title: String,
    pub lead: String,
    /// Categoria, felul recenziei sau sursa știrii.
    pub tag: String,
    /// Autorul și data.
    pub by: String,
    pub score: Option<String>,
    pub img: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Chapter {
    pub page: u32,
    pub tag: String,
    pub title: String,
    pub by: String,
    pub text: String,
    pub img: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Magazine {
    pub number: String,
    pub points: Vec<String>,
    pub cover: Option<String>,
    pub pdf: Option<String>,
    pub chapters: Vec<Chapter>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Game {
    pub name: String,
    pub kind: String,
    pub text: String,
    pub tags: Vec<String>,
    pub facts: Vec<(String, String)>,
    pub note: String,
    pub link: String,
    pub color: [u8; 3],
    pub img: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Data {
    pub news: Vec<Story>,
    pub world: Vec<Story>,
    pub reviews: Vec<Story>,
    pub magazine: Magazine,
    pub games: Vec<Game>,
    pub at: u64,
}

/// Textul întreg al unei știri sau recenzii.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Article {
    pub text: String,
    pub notes: Vec<(String, String)>,
    pub plus: Vec<String>,
    pub minus: Vec<String>,
}

type Kept<T> = Mutex<HashMap<String, (u64, Option<Arc<T>>)>>;

pub struct Feed {
    /// Fără adresă, secțiunile rămân goale și nu pleacă nicio cerere.
    base: Option<String>,
    file: PathBuf,
    data: RwLock<[Arc<Data>; 2]>,
    articles: Kept<Article>,
    photos: Kept<Photo>,
    /// Pozele care sunt pe drum.
    coming: Mutex<HashSet<String>>,
    /// Cel mult două cereri deodată către site.
    gate: tokio::sync::Semaphore,
}

const EVERY: Duration = Duration::from_secs(30 * 60);
const KEEP: u64 = 6 * 3600;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn lang(ro: bool) -> &'static str {
    if ro { "ro" } else { "en" }
}

fn get(url: &str, max: u64) -> Option<Vec<u8>> {
    static A: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
    let a = A.get_or_init(|| ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).max_redirects(2).user_agent("BBS-Retrolab/1.0").build().into());
    let mut b = vec![];
    a.get(url).call().ok()?.body_mut().as_reader().take(max + 1).read_to_end(&mut b).ok()?;
    (b.len() as u64 <= max).then_some(b)
}

impl Feed {
    pub fn new(base: Option<String>, file: PathBuf) -> Feed {
        let old: [Data; 2] = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Feed { base, file, data: RwLock::new(old.map(Arc::new)), articles: Default::default(), photos: Default::default(), coming: Default::default(), gate: tokio::sync::Semaphore::new(2) }
    }

    pub fn data(&self, ro: bool) -> Arc<Data> {
        self.data.read().unwrap_or_else(|e| e.into_inner())[usize::from(!ro)].clone()
    }

    /// Adresa întreagă, de arătat cititorului.
    pub fn url(&self, link: &str) -> String {
        if link.starts_with("http") { link.into() } else { format!("{}{link}", self.base.as_deref().unwrap_or("https://retrolab.ro")) }
    }

    /// Numai căile de pe site se cer de aici; restul adreselor doar se arată.
    fn ask(&self, path: &str, ro: Option<bool>) -> Option<String> {
        let base = self.base.as_deref()?;
        if ro.is_none() && commons(path) {
            return path.split(['?', '#']).next().map(String::from);
        }
        if !path.starts_with('/') || path.starts_with("//") {
            return None;
        }
        let path = path.split('#').next().unwrap_or(path);
        Some(match ro {
            Some(ro) => format!("{base}{path}{}lang={}", if path.contains('?') { '&' } else { '?' }, lang(ro)),
            None => format!("{base}{path}"),
        })
    }

    pub async fn run(self: Arc<Self>) {
        if self.base.is_none() {
            return;
        }
        loop {
            let me = self.clone();
            let _ = tokio::task::spawn_blocking(move || me.refresh()).await;
            tokio::time::sleep(EVERY).await;
        }
    }

    /// Ce nu s-a putut citi acum rămâne cum era.
    fn refresh(&self) {
        let fresh = [true, false].map(|ro| {
            let page = |p: &str| {
                std::thread::sleep(Duration::from_millis(300));
                self.ask(p, Some(ro)).and_then(|u| get(&u, 4 << 20)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
            };
            let mut d = (*self.data(ro)).clone();
            fn put<T>(old: &mut Vec<T>, new: Vec<T>) {
                if !new.is_empty() {
                    *old = new;
                }
            }
            put(&mut d.news, news(&page("/noutati.php")));
            put(&mut d.world, world(&page("/stiri-lume.php")));
            put(&mut d.reviews, reviews(&page("/recenzii.php")));
            put(&mut d.games, games(&page("/index.php")));
            let m = magazine(&page("/revista.php"));
            if !m.chapters.is_empty() {
                d.magazine = m;
            }
            d.at = now();
            d
        });
        if fresh.iter().all(|d| d.news.is_empty() && d.world.is_empty()) {
            eprintln!("Știri: nu am putut citi {}", self.base.as_deref().unwrap_or_default());
            return;
        }
        let tmp = self.file.with_extension("nou");
        let saved = serde_json::to_vec(&fresh).map_err(std::io::Error::other).and_then(|b| std::fs::write(&tmp, b)).and_then(|_| std::fs::rename(&tmp, &self.file));
        if let Err(e) = saved {
            eprintln!("Știri: {e}");
        }
        *self.data.write().unwrap_or_else(|e| e.into_inner()) = fresh.map(Arc::new);
    }

    async fn kept<T: Send + Sync + 'static>(&self, all: &Kept<T>, key: String, url: Option<String>, (max, most): (u64, usize), make: fn(&[u8]) -> Option<T>) -> Option<Arc<T>> {
        let old = lock(all).get(&key).cloned();
        if let Some((at, v)) = &old {
            // O pagină care nu a mers se încearcă din nou după un minut.
            if now() < at + if v.is_some() { KEEP } else { 60 } {
                return v.clone();
            }
        }
        let (url, _permit) = (url?, self.gate.acquire().await);
        let new = tokio::task::spawn_blocking(move || get(&url, max).and_then(|b| make(&b))).await.ok().flatten().map(Arc::new);
        let v = new.or(old.and_then(|o| o.1));
        let mut m = lock(all);
        if let Some(k) = m.iter().min_by_key(|e| e.1.0).map(|e| e.0.clone()).filter(|_| m.len() >= most) {
            m.remove(&k);
        }
        m.insert(key, (now(), v.clone()));
        v
    }

    pub async fn article(&self, link: &str, ro: bool) -> Option<Arc<Article>> {
        self.kept(&self.articles, format!("{}|{link}", lang(ro)), self.ask(link, Some(ro)), (4 << 20, 200), |b| article(&String::from_utf8_lossy(b))).await
    }

    /// Poza, dacă a venit deja; altfel o cere și nu așteaptă. `Err` = este încă pe drum.
    pub fn peek(self: &Arc<Self>, img: &str) -> Result<Option<Arc<Photo>>, ()> {
        if let Some((at, v)) = lock(&self.photos).get(img) {
            if v.is_some() || now() < at + 60 {
                return Ok(v.clone());
            }
        }
        if lock(&self.coming).insert(img.into()) {
            let (me, img) = (self.clone(), img.to_string());
            tokio::spawn(async move {
                me.photo(&img).await;
                lock(&me.coming).remove(&img);
            });
        }
        Err(())
    }

    async fn photo(&self, img: &str) -> Option<Arc<Photo>> {
        self.kept(&self.photos, img.into(), self.ask(img, None), (12 << 20, 60), photo::decode).await
    }
}

// ---------- Citirea paginilor ----------

/// Bucățile care încep cu `mark`, fiecare până la următoarea.
fn pieces<'a>(s: &'a str, mark: &str) -> Vec<&'a str> {
    let at: Vec<usize> = s.match_indices(mark).map(|m| m.0).collect();
    at.iter().enumerate().map(|(i, a)| &s[*a..at.get(i + 1).copied().unwrap_or(s.len())]).collect()
}

/// Ce se află în primul element al cărui început este `open`, ținând seama de cele de același fel din el.
fn inner<'a>(s: &'a str, open: &str) -> Option<&'a str> {
    let a = s.find(open)?;
    let s = &s[a..];
    let name: String = s[1..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
    let body = &s[s.find('>')? + 1..];
    let (start, end) = (format!("<{name}"), format!("</{name}>"));
    let (mut depth, mut at) = (1, 0);
    loop {
        let close = at + body[at..].find(&end)?;
        match body[at..close].find(&start) {
            Some(i) if body[at + i + start.len()..].starts_with([' ', '>', '\n']) => {
                depth += 1;
                at += i + start.len();
            }
            Some(i) => at += i + start.len(),
            None => {
                depth -= 1;
                if depth == 0 {
                    return Some(&body[..close]);
                }
                at = close + end.len();
            }
        }
    }
}

fn attr(s: &str, name: &str) -> Option<String> {
    let a = s.find(&format!("{name}=\""))? + name.len() + 2;
    Some(decode(&s[a..a + s[a..].find('"')?]))
}

fn decode(s: &str) -> String {
    let (mut out, mut s) = (String::new(), s);
    while let Some(i) = s.find('&') {
        out += &s[..i];
        s = &s[i..];
        let Some(e) = s.find(';').filter(|e| *e < 12) else {
            out.push('&');
            s = &s[1..];
            continue;
        };
        let c = match &s[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "hellip" => Some('…'),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "bdquo" => Some('„'),
            "rdquo" => Some('”'),
            "ldquo" => Some('“'),
            "rsquo" => Some('’'),
            "euro" => Some('€'),
            x => x.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())).and_then(char::from_u32),
        };
        match c {
            Some(c) => out.push(c),
            None => out += &s[..=e],
        }
        s = &s[e + 1..];
    }
    out + s
}

/// Textul fără marcaje: paragrafele rămân despărțite, listele primesc liniuțe.
fn text(html: &str) -> String {
    let (mut out, mut s, mut pre, mut closed) = (String::new(), html, false, false);
    let add = |out: &mut String, t: &str, pre: bool| {
        if pre {
            return out.push_str(t);
        }
        for c in t.chars() {
            if !c.is_whitespace() {
                out.push(c);
            } else if !out.is_empty() && !out.ends_with([' ', '\n']) {
                out.push(' ');
            }
        }
    };
    let gap = |out: &mut String, n: usize| {
        out.truncate(out.trim_end().len());
        if !out.is_empty() {
            (0..n).for_each(|_| out.push('\n'));
        }
    };
    while let Some(i) = s.find('<') {
        add(&mut out, &decode(&s[..i]), pre);
        let glued = i == 0 && closed;
        let Some(e) = s[i..].find('>') else { return out.trim().into() };
        let tag = s[i + 1..i + e].trim_end_matches('/');
        s = &s[i + e + 1..];
        let name = tag.split([' ', '\n']).next().unwrap_or_default().to_ascii_lowercase();
        closed = name.starts_with('/');
        match name.as_str() {
            "script" | "style" | "button" | "table" | "footer" | "nav" | "select" | "svg" => {
                let end = format!("</{name}");
                s = s.find(&end).and_then(|k| Some(&s[k + s[k..].find('>')? + 1..])).unwrap_or("");
            }
            // Rubrica și autorul se arată deja deasupra textului.
            "p" if tag.contains("class=\"by\"") || tag.contains("class=\"kk\"") => s = s.split_once("</p>").map_or("", |x| x.1),
            "br" if !pre => gap(&mut out, 1),
            "/small" if !pre => add(&mut out, " ", false),
            "pre" | "/pre" => {
                gap(&mut out, 2);
                pre = name == "pre";
            }
            "p" | "/p" | "/ul" | "/ol" | "ul" | "ol" | "h2" | "h3" | "h4" | "blockquote" | "/blockquote" | "article" | "figure" | "/figure" => gap(&mut out, 2),
            "/h2" | "/h3" | "/h4" | "div" | "/div" => gap(&mut out, 1),
            "li" => {
                if !out.ends_with('\n') {
                    gap(&mut out, 1);
                }
                out.push_str("• ");
            }
            // Două elemente lipite, ca <b>HC-85</b><span>1987</span>, se citesc despărțit.
            "span" | "b" | "strong" | "small" | "i" if glued && !pre => add(&mut out, " ", false),
            _ => {}
        }
    }
    add(&mut out, &decode(s), pre);
    out.trim().into()
}

/// Un singur rând, fără simboluri pe care un terminal vechi nu le are.
fn line(html: &str) -> String {
    let t = text(html).replace('\n', " ");
    t.trim_start_matches(|c: char| !c.is_alphanumeric() && !"„\"'(".contains(c)).replace("**", "").trim().into()
}

fn part(s: &str, open: &str) -> String {
    inner(s, open).map(line).unwrap_or_default()
}

/// Pozele libere din recenzii vin de la Wikimedia Commons. Ale publicațiilor străine rămân la ele.
const COMMONS: [&str; 2] = ["https://thumb.wikimedia.org/wikipedia/commons/", "https://upload.wikimedia.org/wikipedia/commons/"];

pub fn commons(img: &str) -> bool {
    COMMONS.iter().any(|c| img.starts_with(c))
}

/// Poza, dacă este de pe site sau de pe Commons și într-un format pe care îl citim.
fn image(s: &str) -> Option<String> {
    let u = attr(&s[s.find("<img")?..], "src")?;
    local(u)
}

fn local(u: String) -> Option<String> {
    let p = u.split(['?', '#']).next()?.to_ascii_lowercase();
    ((u.starts_with('/') && !u.starts_with("//") || commons(&u)) && [".jpg", ".jpeg", ".png"].iter().any(|e| p.ends_with(e))).then_some(u)
}

fn news(s: &str) -> Vec<Story> {
    let f = |c: &&str| {
        let by = inner(c, "<div class=\"meta\"").map(|m| line(m.split_once("</span>").map_or(m, |x| x.1)));
        Story { link: attr(c, "href").unwrap_or_default(), title: part(c, "<h3"), lead: part(c, "<p"), tag: part(c, "<span class=\"cat-tag\""), by: by.unwrap_or_default(), score: None, img: image(c) }
    };
    pieces(s, "<a class=\"news-card").iter().map(f).filter(|x| !x.title.is_empty() && x.link.starts_with("/noutate.php")).collect()
}

fn world(s: &str) -> Vec<Story> {
    let f = |c: &&str| {
        let b = inner(c, "<span class=\"wn-b\"")?;
        let small = part(b, "<small");
        let (tag, by) = small.rsplit_once(" · ").unwrap_or((&small, ""));
        let link = attr(c, "href").filter(|l| l.starts_with("https://") || l.starts_with("http://"))?;
        Some(Story { link, title: part(b, "<b"), lead: part(b, "<span"), tag: tag.into(), by: by.into(), score: None, img: image(c) })
    };
    pieces(s, "<a class=\"wn-i").iter().filter_map(f).filter(|x| !x.title.is_empty()).collect()
}

fn reviews(s: &str) -> Vec<Story> {
    let f = |c: &&str| Story {
        link: attr(c, "href").unwrap_or_default(),
        title: part(c, "<h3"),
        lead: part(c, "<p"),
        tag: part(c, "<span class=\"rd-k\""),
        by: part(c, "<p class=\"rd-by\""),
        score: inner(c, "<span class=\"rd-sc").map(line).filter(|x| !x.is_empty()),
        img: image(c),
    };
    pieces(s, "<a class=\"rd-card").iter().map(f).filter(|x| !x.title.is_empty() && x.link.starts_with("/recenzii.php")).collect()
}

fn article(s: &str) -> Option<Article> {
    let body = inner(s, "<div class=\"prose\"").or_else(|| inner(s, "<div class=\"rd-text\""))?;
    let notes = pieces(s, "<div class=\"rd-nt\"").iter().map(|n| (part(n, "<span"), part(n, "<b"))).filter(|n| !n.0.is_empty()).collect();
    let list = |c: &str| inner(s, c).map(|u| pieces(u, "<li").iter().map(|l| part(l, "<li")).collect()).unwrap_or_default();
    Some(Article { text: text(body), notes, plus: list("<ul class=\"plus\""), minus: list("<ul class=\"minus\"") })
}

fn magazine(s: &str) -> Magazine {
    let hero = inner(s, "<section class=\"mg-hero\"").unwrap_or_default();
    let pages: Vec<(u32, &str)> = pieces(s, "<section class=\"pg")
        .iter()
        .filter_map(|p| Some((attr(p, "id")?.strip_prefix('p')?.parse().ok()?, inner(p, "<section")?)))
        .collect();
    let toc: Vec<(u32, &str)> = s
        .find("<section class=\"pg cup\"")
        .and_then(|i| inner(&s[i..], "<ol"))
        .map(|o| pieces(o, "<li").into_iter().filter_map(|l| Some((attr(l, "href")?.strip_prefix("#p")?.parse().ok()?, l))).collect())
        .unwrap_or_default();
    let chapters = toc.iter().enumerate().map(|(i, (page, l))| {
        // Un articol ține până la pagina la care începe următorul.
        let end = toc.get(i + 1).map_or(u32::MAX, |n| n.0);
        let mut mine: Vec<&str> = pages.iter().filter(|p| (*page..end.max(page + 1)).contains(&p.0)).map(|p| p.1).collect();
        let span = inner(l, "<span").unwrap_or_default();
        let (tag, by) = (part(span, "<small"), part(span, "<i"));
        let title = span.split_once("</small>").map_or(span, |x| x.1);
        let title = line(title.split("<i").next().unwrap_or_default());
        let art = mine.first().and_then(|p| p.split_once("background-image:url('")).and_then(|x| x.1.split('\'').next()).map(decode).and_then(local);
        if let Some(p) = mine.first_mut() {
            *p = p.split_once("</h2>").map_or(*p, |x| x.1);
        }
        Chapter { page: *page, tag, title, by, text: mine.iter().map(|p| text(p)).collect::<Vec<_>>().join("\n\n"), img: art.or_else(|| image(l)) }
    });
    Magazine {
        number: part(hero, "<p class=\"nr\""),
        points: inner(hero, "<ul").map(|u| pieces(u, "<li").iter().map(|l| part(l, "<li")).collect()).unwrap_or_default(),
        cover: image(hero),
        pdf: hero.split("href=\"").skip(1).filter_map(|h| h.split('"').next()).find(|h| h.contains(".pdf")).map(|h| h.split('?').next().unwrap_or(h).into()),
        chapters: chapters.filter(|c| !c.title.is_empty() && !c.text.is_empty()).collect(),
    }
}

fn games(s: &str) -> Vec<Game> {
    let f = |c: &&str| {
        let hex = c.split_once("--gc:#")?.1;
        let n = u32::from_str_radix(hex.get(..6)?, 16).ok()?;
        let list = |open: &str, each: &str| inner(c, open).map(|t| pieces(t, each).iter().map(|x| part(x, each)).collect::<Vec<_>>()).unwrap_or_default();
        let facts = inner(c, "<div class=\"zn-facts\"").map(|t| pieces(t, "<div").iter().map(|x| (part(x, "<b"), part(x, "<span"))).collect()).unwrap_or_default();
        Some(Game {
            name: part(c, "<h3"),
            kind: part(c, "<p class=\"kicker\""),
            text: part(c, "<p class=\"zn-desc\""),
            tags: list("<span class=\"zn-tags\"", "<span"),
            facts,
            // „Pornesc aici, în pagină” este adevărat pe site, nu și într-un terminal.
            note: part(c, "<small").split(" · ").filter(|n| !["aici", "here"].iter().any(|w| n.contains(w))).collect::<Vec<_>>().join(" · "),
            link: attr(c, "href")?,
            color: [(n >> 16) as u8, (n >> 8) as u8, n as u8],
            img: image(c),
        })
    };
    pieces(s, "<article class=\"zn-card").iter().filter_map(f).filter(|g| !g.name.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_text() {
        assert_eq!(text("<p>Unu &amp; <b>doi</b></p>\n <p>trei<br>patru</p><ul><li>a</li><li>b</li></ul><script>x()</script>"), "Unu & doi\n\ntrei\npatru\n\n• a\n• b");
        assert_eq!(text("<pre>10 PRINT &quot;A&quot;\n20  GO TO 10</pre>"), "10 PRINT \"A\"\n20  GO TO 10");
        assert_eq!(line("⭐ Recenzie · SNES"), "Recenzie · SNES");
        assert_eq!(decode("a&#039;b&#x41;&zz;&"), "a'bA&zz;&");
        // Un marcaj neterminat nu oprește citirea și nu dă peste cap textul.
        assert_eq!(text("abc <b"), "abc");
    }

    #[test]
    fn only_known_pictures() {
        let free = "https://thumb.wikimedia.org/wikipedia/commons/a.JPG?x=1";
        assert!(local("/a.png".into()).is_some() && local(free.into()).is_some());
        for bad in ["//x.ro/a.png", "https://x.ro/a.png", "https://thumb.wikimedia.org.x.ro/wikipedia/commons/a.png", "http://thumb.wikimedia.org/wikipedia/commons/a.png", "/a.svg"] {
            assert_eq!(local(bad.into()), None, "{bad}");
        }
        let f = Feed::new(Some("https://retrolab.ro".into()), PathBuf::from("nu-exista"));
        assert_eq!(f.ask(free, None).as_deref(), Some("https://thumb.wikimedia.org/wikipedia/commons/a.JPG"));
        assert_eq!((f.ask(free, Some(true)), f.ask("https://x.ro/a.png", None)), (None, None));
    }

    #[test]
    fn nested_elements() {
        let s = "<div class=\"a\">1<div>2</div>3<divider>x</divider></div>4";
        assert_eq!(inner(s, "<div class=\"a\""), Some("1<div>2</div>3<divider>x</divider>"));
        assert_eq!(inner("<p>fără sfârșit", "<p"), None);
    }

    #[test]
    fn cards() {
        let n = news("<a class=\"news-card x\" href=\"/noutate.php?id=7\"><div><img src=\"/a/b.jpg\" alt=\"\"><span class=\"cat-tag\">JOCURI</span></div><h3>Titlu</h3><p>Pe scurt</p><div class=\"meta\"><span class=\"avatar\">🕹️</span>Echipa · 1 ian.</div></a>");
        assert_eq!((n[0].title.as_str(), n[0].by.as_str(), n[0].img.as_deref(), n[0].tag.as_str()), ("Titlu", "Echipa · 1 ian.", Some("/a/b.jpg"), "JOCURI"));
        let w = world("<a class=\"wn-i\" href=\"https://x.org/1\"><span class=\"wn-b\"><small>Hackaday · Retro · ieri</small><b>Știre</b><span>Text</span></span></a><a class=\"wn-i\" href=\"javascript:1\"><span class=\"wn-b\"><b>Rea</b></span></a>");
        assert_eq!((w.len(), w[0].tag.as_str(), w[0].by.as_str()), (1, "Hackaday · Retro", "ieri"));
        let g = games("<article class=\"zn-card\" style=\"--gc:#F2B33D\"><a class=\"zn-shot\" href=\"https://x.ro/\"><img src=\"/g.jpg\"><span class=\"zn-tags\"><span>NOU</span><span>DOS</span></span></a><p class=\"kicker\">Aventură</p><h3>Joc</h3><p class=\"zn-desc\">Despre</p><div class=\"zn-facts\"><div><b>29</b><span>locuri</span></div><div><b>3</b><span>finaluri</span></div></div><small>Gratuit</small></article>");
        assert_eq!((g[0].tags.len(), g[0].facts[1].clone(), g[0].color), (2, ("3".into(), "finaluri".into()), [0xF2, 0xB3, 0x3D]));
    }

    /// Cu RETROTECA_PAGES se citesc paginile salvate de pe site.
    #[test]
    fn saved_pages() {
        let Ok(dir) = std::env::var("RETROTECA_PAGES") else { return };
        let p = |n: &str| std::fs::read_to_string(format!("{dir}/{n}.html")).unwrap();
        let (n, w, r, g, m) = (news(&p("noutati")), world(&p("stiri-lume")), reviews(&p("recenzii")), games(&p("home")), magazine(&p("revista")));
        println!("{:#?}\n{:#?}\n{:#?}\n{:#?}", n[0], w[0], r[1], g[0]);
        println!("{} {:?} {:?} {:?}", m.number, m.points, m.cover, m.pdf);
        m.chapters.iter().for_each(|c| println!("{} | {} | {} | {} | {:?} | {} | {:?}", c.page, c.tag, c.title, c.by, c.img, c.text.len(), c.text.chars().take(160).collect::<String>()));
        assert_eq!((n.len(), w.len(), r.len(), g.len()), (9, 30, 21, 5));
        let a = article(&p("rec1")).unwrap();
        println!("{:?} {:?} {:?}\n{}", a.notes, a.plus, a.minus, a.text.chars().take(900).collect::<String>());
        assert!(a.notes.len() == 5 && a.plus.len() == 3 && a.minus.len() == 3);
        assert!(article(&p("n16")).unwrap().text.len() > 800);
    }
}
