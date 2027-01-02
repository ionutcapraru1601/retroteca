//! Legătura cu contul de pe site: același raft, aceleași salvări și aceeași listă de recorduri.
//! Fără cont, de aici pleacă o singură întrebare: dacă a apărut o versiune nouă.

use crate::{model::*, saves, write_atomic, App};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const SITE: &str = "https://retroteca.retrolab.ro";
const COOKIE: &str = "retroteca=";
const LIMIT: u64 = 16 * 1024 * 1024;

pub struct Cloud {
    pub site: String,
    /// (numele, sesiunea)
    who: Mutex<Option<(String, String)>>,
}

struct Answer {
    status: u16,
    body: Vec<u8>,
    session: Option<String>,
    name: Option<String>,
}

impl Default for Cloud {
    fn default() -> Self {
        let site = std::env::var("RETROTECA_SITE").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| SITE.into());
        Cloud { site: site.trim_end_matches('/').into(), who: Mutex::new(None) }
    }
}

/// „0.10.0” este mai nouă decât „0.9.3”.
fn newer(a: &str, b: &str) -> bool {
    let n = |s: &str| s.split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    n(a) > n(b)
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => {
                out.push(c);
                i += 3;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn escape(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Un nume de fișier venit de pe rețea rămâne un simplu nume.
fn plain(n: &str) -> String {
    let n = Path::new(&n.replace('\\', "/")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let n: String = n.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).take(120).collect();
    n.trim_matches(['.', ' ']).to_string()
}

impl Cloud {
    pub fn name(&self) -> Option<String> {
        self.who.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|w| w.0.clone())
    }

    fn token(&self) -> Option<String> {
        self.who.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|w| w.1.clone())
    }

    /// Sesiunea păstrată de aplicație în seiful sistemului.
    pub fn set(&self, who: Option<(String, String)>) {
        *self.who.lock().unwrap_or_else(|e| e.into_inner()) = who;
    }

    fn ask(&self, method: &str, path: &str, body: Option<(&str, &[u8])>, secs: u64) -> Result<Answer> {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(secs)))
            .http_status_as_error(false)
            .max_redirects(0)
            .user_agent("Retroteca (desktop)")
            .build()
            .into();
        let url = format!("{}/{path}", self.site);
        let token = self.token();
        let net = |e: ureq::Error| Error { code: "net".into(), detail: e.to_string() };
        let mut r = match body {
            None => {
                let mut q = agent.get(&url);
                if let Some(t) = &token {
                    q = q.header("Cookie", format!("{COOKIE}{t}"));
                }
                q.call().map_err(net)?
            }
            Some((kind, b)) => {
                let mut q = if method == "PUT" { agent.put(&url) } else { agent.post(&url) };
                q = q.header("Origin", &self.site).header("Content-Type", kind);
                if let Some(t) = &token {
                    q = q.header("Cookie", format!("{COOKIE}{t}"));
                }
                q.send(b).map_err(net)?
            }
        };
        let head = |k: &str| r.headers().get(k).and_then(|v| v.to_str().ok()).map(String::from);
        let session = head("set-cookie").and_then(|c| Some(c.split(';').next()?.strip_prefix(COOKIE)?.to_string())).filter(|t| !t.is_empty());
        let name = head("content-disposition").and_then(|d| Some(unescape(d.split_once("filename*=UTF-8''")?.1)));
        let status = r.status().as_u16();
        let body = r.body_mut().with_config().limit(LIMIT + 1024).read_to_vec().map_err(net)?;
        Ok(Answer { status, body, session, name })
    }

    fn good(&self, a: Answer) -> Result<Answer> {
        if a.status < 300 {
            return Ok(a);
        }
        let v: Value = serde_json::from_slice(&a.body).unwrap_or_default();
        let code = v["code"].as_str().unwrap_or("net");
        // Sesiunea închisă de pe site: aplicația uită de cont.
        if code == "need_login" {
            self.set(None);
        }
        err(code, v["detail"].as_str().unwrap_or_default())
    }

    fn json(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value> {
        let b = body.map(|v| v.to_string());
        let a = self.ask(method, path, b.as_ref().map(|b| ("application/json", b.as_bytes())), 20)?;
        Ok(serde_json::from_slice(&self.good(a)?.body)?)
    }

    /// Întoarce sesiunea, ca să fie păstrată.
    pub fn login(&self, name: &str, pass: &str) -> Result<(String, String)> {
        self.set(None);
        let b = json!({"name": name, "pass": pass}).to_string();
        let a = self.good(self.ask("POST", "api/login", Some(("application/json", b.as_bytes())), 20)?)?;
        let Some(t) = a.session else { return err("net", "") };
        self.set(Some((name.into(), t.clone())));
        // Numele așa cum este scris în cont, nu cum a fost tastat.
        let name = self.json("GET", "api/me", None)?["user"]["name"].as_str().unwrap_or(name).to_string();
        self.set(Some((name.clone(), t.clone())));
        Ok((name, t))
    }

    pub fn logout(&self) {
        let _ = self.ask("POST", "api/logout", Some(("application/json", b"{}")), 8);
        self.set(None);
    }

    fn download(&self, path: &str) -> Result<(String, Vec<u8>)> {
        let a = self.good(self.ask("GET", path, None, 120)?)?;
        Ok((a.name.unwrap_or_default(), a.body))
    }
}

type Map = BTreeMap<String, Value>;

impl App {
    fn site_dir(&self) -> PathBuf {
        self.home.join("site")
    }

    /// Ce a venit sau a plecat deja: id-ul de pe site → titlul de aici și, la jocurile libere, fișa lor.
    fn site_map(&self) -> Map {
        std::fs::read(self.site_dir().join("raft.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn site_map_put(&self, m: &Map) -> Result<()> {
        write_atomic(&self.site_dir().join("raft.json"), &serde_json::to_vec_pretty(m)?)
    }

    pub(crate) fn site_state(&self) -> Value {
        json!({"url": self.cloud.site, "user": self.cloud.name()})
    }

    /// Fișa de pe site a unui joc liber: tastele și locul scorului.
    pub(crate) fn site_card(&self, id: &str) -> Option<Value> {
        self.site_map().into_iter().find(|(_, v)| v["title"] == id && v["free"] == true).map(|(k, mut v)| {
            v["id"] = json!(k);
            v
        })
    }

    /// Id-ul de pe site al unui titlu de aici.
    fn site_id(&self, id: &str) -> Option<String> {
        crate::gifts::item(id).or_else(|| self.site_map().into_iter().find(|(_, v)| v["title"] == id).map(|x| x.0))
    }

    /// Aduce jurnalul din cont și trimite ce s-a strâns aici fără internet.
    fn diary_sync(&self) -> Result<()> {
        let v = self.cloud.json("GET", "api/diary", None)?;
        let pairs: Vec<(String, Title)> = self.titles(|t| t.section != Section::Pc).into_iter().filter_map(|t| Some((self.site_id(&t.id)?, t))).collect();
        let theirs: Vec<(&str, u64, u64)> = v["log"].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?, p[1].as_u64()?, p[2].as_u64()?))).collect();
        // Lista lor are un capăt: ce este mai vechi decât el se află deja acolo.
        let floor = if theirs.len() >= 1500 { theirs.iter().map(|p| p.1).min().unwrap_or(0) } else { 0 };
        let (mut notes, mut log) = (serde_json::Map::new(), vec![]);
        self.diary_change(|d| {
            let mut changed = false;
            for (site, t) in &pairs {
                let there = &v["notes"][site.as_str()];
                if there.is_object() {
                    changed |= d.notes.entry(t.id.clone()).or_default().patch(there, now())?;
                }
                if let Some(n) = d.notes.get(&t.id).filter(|n| n.at > there["at"].as_u64().unwrap_or(0)) {
                    notes.insert(site.clone(), json!(n.shared()));
                }
                for p in theirs.iter().filter(|p| p.0 == site) {
                    // Starea vine din însemnări; partida adusă nu o schimbă încă o dată.
                    let keep = d.notes.get(&t.id).cloned();
                    changed |= d.tick(&t.id, &t.name, p.1, p.2, now());
                    if let Some(n) = keep {
                        d.notes.insert(t.id.clone(), n);
                    }
                }
                let sent = |p: &&crate::diary::Play| p.id == t.id && p.at >= floor && !theirs.iter().any(|x| x.0 == site && x.1 == p.at && x.2 >= p.secs);
                log.extend(d.log.iter().filter(sent).map(|p| json!([site, p.at, p.secs])));
            }
            Ok((changed, ()))
        })?;
        if !notes.is_empty() {
            self.cloud.json("POST", "api/diary", Some(json!({ "notes": notes })))?;
        }
        // Un jurnal vechi pleacă pe bucăți: site-ul primește cel mult 4000 de partide deodată.
        for part in log.chunks(2000) {
            self.cloud.json("POST", "api/diary", Some(json!({ "log": part })))?;
        }
        Ok(())
    }

    /// Trimite însemnarea și ultima partidă ale unui titlu care este și în cont.
    pub(crate) fn diary_send(self: &Arc<Self>, id: &str) {
        if self.cloud.name().is_none() {
            return;
        }
        let Some(site) = self.site_id(id) else { return };
        let d = crate::lock(&self.diary);
        let log: Vec<Value> = d.log.iter().rev().find(|p| p.id == id).map(|p| json!([site, p.at, p.secs])).into_iter().collect();
        let notes = d.notes.get(id).map_or(json!({}), |n| json!({ site.as_str(): n.shared() }));
        drop(d);
        let app = self.clone();
        std::thread::spawn(move || {
            if let Err(e) = app.cloud.json("POST", "api/diary", Some(json!({"notes": notes, "log": log}))) {
                eprintln!("Jurnalul nu a ajuns pe site: {e}");
            }
        });
    }

    /// Aduce titlurile de Spectrum și Commodore de pe raftul contului. Ce a fost scos aici nu se întoarce.
    pub(crate) fn site_sync(&self, lang: &str) -> Result<Value> {
        let v = self.cloud.json("GET", &format!("api/shelf?lang={}", escape(lang)), None)?;
        let (mut map, mut came, mut left) = (self.site_map(), 0, 0);
        for x in v["items"].as_array().into_iter().flatten() {
            let Some(id) = x["id"].as_str().filter(|i| !i.is_empty() && i.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')) else { continue };
            let free = x["free"] == true;
            if map.contains_key(id) || (free && crate::gifts::has(id)) {
                continue;
            }
            if x["section"] == "pc" {
                left += 1;
                continue;
            }
            let here = if free { None } else { self.twin(x) };
            let title = match here {
                Some(t) => t,
                None => {
                    let t = self.site_fetch(id, x, free)?;
                    came += 1;
                    t
                }
            };
            map.insert(id.into(), if free { json!({"title": title, "free": true, "keys": x["keys"], "score": x["score"]}) } else { json!({"title": title}) });
            // După fiecare, ca o oprire la mijloc să nu aducă de două ori același joc.
            self.site_map_put(&map)?;
        }
        self.diary_sync()?;
        Ok(json!({"came": came, "left": left}))
    }

    /// Titlul de aici cu același fișier, dacă există.
    fn twin(&self, x: &Value) -> Option<String> {
        let sha = x["sha"].as_str().filter(|s| s.len() == 64)?;
        let key = crate::names::key(x["name"].as_str()?);
        let near: Vec<Title> = self.titles(|t| t.section != Section::Pc && crate::names::key(&t.name) == key);
        near.into_iter().find(|t| std::fs::read(&t.path).is_ok_and(|b| hex(&Sha256::digest(&b)) == sha)).map(|t| t.id)
    }

    fn site_fetch(&self, id: &str, x: &Value, free: bool) -> Result<String> {
        let (name, body) = self.cloud.download(&format!("file/{id}"))?;
        let name = plain(&name);
        if name.is_empty() {
            return err("net", id);
        }
        if let Some(sha) = x["sha"].as_str().filter(|s| s.len() == 64) {
            if hex(&Sha256::digest(&body)) != sha {
                return err("net", id);
            }
        }
        let p = self.site_dir().join(id).join(name);
        write_atomic(&p, &body)?;
        let r = self.add(&json!({"path": p}))?;
        let t = r["id"].as_str().unwrap_or_default().to_string();
        let mut set = json!({"id": t, "name": x["name"], "machine": x["machine"]});
        if !x["year"].is_null() {
            set["year"] = x["year"].clone();
        }
        self.update(&set)?;
        if free {
            if let Ok((_, b)) = self.cloud.download(&format!("cover/{id}")) {
                let c = p.with_file_name(format!("coperta.{}", if b.starts_with(b"\x89PNG") { "png" } else { "jpg" }));
                write_atomic(&c, &b)?;
                let _ = self.cover_set(&json!({"id": t, "path": c}));
            }
        }
        Ok(t)
    }

    /// Trimite un titlu de aici pe raftul de pe site, unde îl vede numai proprietarul contului.
    pub(crate) fn site_send(&self, id: &str) -> Result<Value> {
        let t = self.title(id)?;
        if t.section == Section::Pc || t.media.len() > 1 {
            return err("site_one", "");
        }
        // Un joc din colecția liberă nu se urcă încă o dată: se pune pe raft cel de acolo.
        if let Some(item) = crate::gifts::item(id) {
            self.cloud.json("POST", &format!("api/shelf/{item}"), Some(json!({})))?;
            return Ok(json!({"ok": true}));
        }
        let p = Path::new(&t.path);
        if std::fs::metadata(p)?.len() > LIMIT {
            return err("too_big", "");
        }
        let mut map = self.site_map();
        if map.values().any(|v| v["title"] == id) {
            return Ok(json!({"already": true}));
        }
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let a = self.cloud.ask("POST", &format!("api/upload?name={}", escape(&name)), Some(("application/octet-stream", &std::fs::read(p)?)), 300)?;
        let v: Value = serde_json::from_slice(&self.cloud.good(a)?.body)?;
        if let Some(k) = v["id"].as_str() {
            map.insert(k.into(), json!({"title": id}));
            self.site_map_put(&map)?;
        }
        Ok(json!({"ok": true}))
    }

    /// Cea mai nouă dintre salvarea de aici și cea din cont. Fără internet rămâne cea de aici.
    pub fn save_get(self: &Arc<Self>, key: &str) -> Result<Option<Vec<u8>>> {
        let here = saves::get(&self.home, key)?;
        if self.cloud.name().is_none() {
            return Ok(here);
        }
        let there = match self.cloud.ask("GET", &format!("api/save/{key}"), None, 5) {
            Ok(a) if a.status == 200 => Some(a.body).filter(|b| saves::stamp(b).is_some()),
            Ok(a) if a.status == 204 => None,
            _ => return Ok(here),
        };
        let at = |b: &Option<Vec<u8>>| b.as_deref().and_then(saves::stamp).unwrap_or(0);
        if at(&there) > at(&here) {
            if let Some(b) = &there {
                saves::put(&self.home, key, b)?;
            }
            return Ok(there);
        }
        if at(&here) > at(&there) {
            // Făcută cât nu era internet.
            self.save_send(key, here.clone().unwrap_or_default());
        }
        Ok(here)
    }

    pub fn save_put(self: &Arc<Self>, key: &str, b: &[u8]) -> Result<()> {
        saves::put(&self.home, key, b)?;
        if self.cloud.name().is_some() {
            self.save_send(key, b.to_vec());
        }
        Ok(())
    }

    fn save_send(self: &Arc<Self>, key: &str, b: Vec<u8>) {
        let (app, path) = (self.clone(), format!("api/save/{key}"));
        std::thread::spawn(move || {
            if let Err(e) = app.cloud.ask("PUT", &path, Some(("application/octet-stream", &b)), 60).and_then(|a| app.cloud.good(a)) {
                eprintln!("Salvarea nu a ajuns pe site: {e}");
            }
        });
    }

    pub(crate) fn score(&self, id: &str, score: i64) -> Result<Value> {
        let item = crate::gifts::item(id).or_else(|| self.site_card(id)?["id"].as_str().map(String::from));
        let Some(item) = item else { return err("not_found", id) };
        if self.cloud.name().is_none() {
            return Ok(json!({"guest": true}));
        }
        self.cloud.json("POST", "api/score", Some(json!({"id": item, "score": score})))
    }

    /// Anunțul de versiune nouă; `null` dacă nu este nimic de spus sau întrebările pe internet sunt oprite.
    pub(crate) fn release(&self) -> Result<Value> {
        if !self.settings().online {
            return Ok(Value::Null);
        }
        let v = self.cloud.json("GET", "api/release", None)?;
        // Un kit fără adresă nu este publicat încă, deci nu are ce să fie anunțat.
        let ready = v["files"].as_array().is_some_and(|f| f.iter().any(|f| f["os"] == std::env::consts::OS && f["url"].as_str().is_some_and(|u| !u.is_empty())));
        let new = ready && v["version"].as_str().is_some_and(|n| newer(n, env!("CARGO_PKG_VERSION")));
        Ok(if new { json!({"version": v["version"], "url": format!("{}/aplicatia", self.cloud.site)}) } else { Value::Null })
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_and_names() {
        assert!(newer("0.10.0", "0.9.3") && newer("1.0.0", "0.9.9") && !newer("0.2.0", "0.2.0") && !newer("0.1.9", "0.2.0") && !newer("", "0.1.0"));
        assert_eq!(unescape("Caseta%20%C8%98i.tap"), "Caseta Și.tap");
        assert_eq!(unescape("100%"), "100%");
        assert_eq!(unescape(&escape("Jocul „meu” (1).tap")), "Jocul „meu” (1).tap");
        assert_eq!(plain("../../a\\b:c?.tap"), "bc.tap");
        assert_eq!(plain(".."), "");
    }

    /// Două calculatoare cu același cont, pe un server pornit de mână:
    /// RETROTECA_SITE=http://127.0.0.1:8080 cargo test -p retroteca-core -- --ignored two_computers
    #[test]
    #[ignore]
    fn two_computers_share_an_account() {
        let open = || {
            let t = tempfile::tempdir().unwrap();
            let a = Arc::new(App::open(t.path().into()).unwrap());
            assert!(a.cloud.site.starts_with("http://127.0.0.1"), "numai pe un server local");
            a.welcome("ro").unwrap();
            (t, a)
        };
        let ((home, a), (_t, b)) = (open(), open());
        let (name, pass) = (format!("proba{}", std::process::id()), format!("parola-{:?}", std::time::Instant::now()));
        let sign = json!({"name": name, "pass": pass}).to_string();
        a.cloud.good(a.cloud.ask("POST", "api/signup", Some(("application/json", sign.as_bytes())), 20).unwrap()).unwrap();
        assert_eq!(a.site_sync("ro").unwrap_err().code, "need_login");
        assert_eq!(a.cloud.login(&name, "altceva").unwrap_err().code, "login");
        for x in [&a, &b] {
            assert_eq!(x.cloud.login(&name.to_uppercase(), &pass).unwrap().0, name);
        }
        // Un titlu adus de utilizator trece dintr-o parte în alta; al doilea drum nu îl dublează.
        let tap = home.path().join("Jocul meu.tap");
        let mut body = vec![19, 0, 0, 0];
        body.extend(b"Jocul meu ");
        body.extend([0u8; 6]);
        body.push(body[2..].iter().fold(0, |x, c| x ^ c));
        std::fs::write(&tap, &body).unwrap();
        let id = a.add(&json!({"path": tap})).unwrap()["id"].as_str().unwrap().to_string();
        assert_eq!(a.site_send(&id).unwrap(), json!({"ok": true}));
        assert_eq!(a.site_send(&id).unwrap(), json!({"already": true}));
        assert_eq!((a.site_sync("ro").unwrap()["came"].clone(), b.site_sync("ro").unwrap()["came"].clone(), b.site_sync("ro").unwrap()["came"].clone()), (json!(0), json!(1), json!(0)));
        let there = b.titles(|t| t.name == "Jocul meu").pop().unwrap();
        assert_eq!(std::fs::read(&there.path).unwrap(), body);
        // Jocul din colecție se pune pe raft fără urcare.
        let livada = a.titles(|t| t.name == "Livada").pop().unwrap().id;
        assert_eq!(a.site_send(&livada).unwrap(), json!({"ok": true}));
        assert_eq!(b.site_sync("ro").unwrap()["came"], 0);
        // Salvarea făcută aici se reia dincolo, iar cea mai nouă câștigă.
        let key = "0123456789abcdef0123456789abcdef";
        let save = |at: u32| [b"RTSV".as_slice(), &at.to_le_bytes(), &[0x1f, 0x8b], &[7; 20]].concat();
        let soon = |x: &Arc<App>, want: &[u8]| (0..40).any(|_| x.save_get(key).unwrap().as_deref() == Some(want) || { std::thread::sleep(Duration::from_millis(100)); false });
        a.save_put(key, &save(100)).unwrap();
        assert!(soon(&b, &save(100)));
        b.save_put(key, &save(200)).unwrap();
        assert!(soon(&a, &save(200)));
        // Jurnalul este unul singur: însemnările se văd dincolo, iar timpul se adună fără să se numere de două ori.
        let (at, there) = (crate::now() - 300, b.titles(|t| t.name == "Livada").pop().unwrap().id);
        a.dispatch("note", &json!({"id": livada, "fav": true, "stars": 4})).unwrap();
        a.dispatch("played", &json!({"id": livada, "at": at, "secs": 100})).unwrap();
        b.dispatch("played", &json!({"id": there, "at": at + 120, "secs": 50})).unwrap();
        for _ in 0..2 {
            std::thread::sleep(Duration::from_millis(600));
            for x in [&a, &b] {
                x.site_sync("ro").unwrap();
            }
        }
        for (x, id) in [(&a, &livada), (&b, &there)] {
            let d = x.dispatch("diary", &json!({})).unwrap();
            assert_eq!((&d["time"][id.as_str()], &d["notes"][id.as_str()]["stars"]), (&json!([150, 2]), &json!(4)));
        }
        let s = a.score(&livada, 7).unwrap();
        assert!(s["best"] == true && s["place"].is_number(), "{s}");
        a.cloud.logout();
        assert_eq!(a.score(&livada, 8).unwrap(), json!({"guest": true}));
        assert_eq!(a.save_get(key).unwrap().unwrap(), save(200));
        b.cloud.good(b.cloud.ask("GET", "api/me", None, 5).unwrap()).unwrap();
    }
}
