//! Site-ul: interfața, conturile, rafturile, fișierele și BBS-ul din browser.

use crate::{bbs, catalog::week, duo, pages, store, store::User, Site};
use sha2::Digest;
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts, Path as P, Query, State};
use axum::http::{header, request::Parts, HeaderMap, HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form, Json, Router};
use hmac::{Hmac, Mac};
use retroteca_core::{covers, launch, media, model::*, names, pc, scan};
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::Read;
use std::net::{IpAddr, SocketAddr};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer as Set;

pub const MAX_FILE: usize = 16 * 1024 * 1024;
pub const QUOTA: u64 = 100 * 1024 * 1024;
const MAX_SAVE: usize = retroteca_core::saves::MAX;
const COOKIE: &str = "retroteca";

pub type S = State<Arc<Site>>;

pub struct Fail(Error);

impl From<Error> for Fail {
    fn from(e: Error) -> Self {
        Fail(e)
    }
}

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        let st = match self.0.code.as_str() {
            "need_login" | "login" => StatusCode::UNAUTHORIZED,
            "not_found" | "no_cover" => StatusCode::NOT_FOUND,
            "slow_down" => StatusCode::TOO_MANY_REQUESTS,
            "internal" | "io" | "bad_data" => {
                eprintln!("eroare: {}", self.0);
                // Detaliile interne (căi, SQL) nu ies din server.
                return (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"code": "other", "detail": ""}))).into_response();
            }
            _ => StatusCode::BAD_REQUEST,
        };
        (st, Json(self.0)).into_response()
    }
}

type R<T> = std::result::Result<T, Fail>;

fn fail<T>(code: &str) -> R<T> {
    Ok(err(code, "")?)
}

/// Sesiunea din cookie, dacă există.
pub struct Me(Option<User>, String);

impl Me {
    fn user(&self) -> R<&User> {
        match &self.0 {
            Some(u) => Ok(u),
            None => fail("need_login"),
        }
    }
}

fn cookie(h: &HeaderMap) -> Option<String> {
    let c = h.get(header::COOKIE)?.to_str().ok()?;
    c.split(';').find_map(|p| p.trim().strip_prefix(COOKIE)?.strip_prefix('=')).map(String::from)
}

impl FromRequestParts<Arc<Site>> for Me {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, s: &Arc<Site>) -> R<Me> {
        let Some(t) = cookie(&p.headers) else { return Ok(Me(None, String::new())) };
        let u = s.store.session(&t)?.map(|(id, name)| User { id, admin: s.admin(&name), name });
        Ok(Me(u, t))
    }
}

pub struct Ip(pub IpAddr);

impl FromRequestParts<Arc<Site>> for Ip {
    type Rejection = Fail;
    async fn from_request_parts(p: &mut Parts, s: &Arc<Site>) -> R<Ip> {
        let peer = p.extensions.get::<ConnectInfo<SocketAddr>>().map(|c| c.0.ip()).unwrap_or(IpAddr::from([0, 0, 0, 0]));
        // Ultima adresă din listă este cea pusă de proxy-ul propriu; restul pot fi inventate de client.
        let fwd = s.proxy.then(|| p.headers.get("x-forwarded-for")?.to_str().ok()?.rsplit(',').next()?.trim().parse().ok()).flatten();
        Ok(Ip(fwd.unwrap_or(peer)))
    }
}

const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' blob: data:; worker-src 'self' blob:; object-src 'none'; frame-ancestors 'self'; base-uri 'self'; form-action 'self'";

pub fn router(site: Arc<Site>) -> Router {
    let ui = ServeDir::new(&site.ui);
    let h = |n: header::HeaderName, v: &'static str| Set::if_not_present(n, HeaderValue::from_static(v));
    // Literele nu se schimbă; restul fișierelor se verifică la fiecare vizită.
    let fonts = Router::new().fallback_service(ServeDir::new(site.ui.join("vendor/fonts"))).layer(h(header::CACHE_CONTROL, "public, max-age=604800"));
    Router::new()
        .nest_service("/vendor/fonts", fonts)
        .route("/", get(pages::home))
        .route("/joc/{id}", get(pages::game))
        .route("/aplicatia", get(pages::app))
        .route("/robots.txt", get(pages::robots))
        .route("/sitemap.xml", get(pages::sitemap))
        .route("/share/{id}", get(share))
        .route("/api/game/{id}", get(game))
        .route("/api/release", get(|State(s): S| async move { Json(s.catalog.release()) }))
        .route("/api/me", get(me).delete(delete_me))
        .route("/api/signup", post(signup))
        .route("/api/login", post(login))
        .route("/api/logout", post(logout))
        .route("/api/password", post(password))
        .route("/api/code", post(new_code))
        .route("/api/catalog", get(list))
        .route("/api/shelf", get(shelf))
        .route("/api/shelf/{id}", post(shelf_add).delete(shelf_del))
        .route("/api/upload", post(upload).layer(DefaultBodyLimit::max(MAX_FILE)))
        .route("/api/files/{id}", axum::routing::delete(file_del))
        .route("/api/save/{key}", get(save_get).put(save_put).layer(DefaultBodyLimit::max(MAX_SAVE)))
        .route("/api/diary", get(diary).post(diary_put))
        .route("/api/score", post(score))
        .route("/api/scores/{id}", get(scores).delete(score_drop))
        .route("/api/challenge", get(challenge))
        .route("/file/{id}", get(file_raw))
        .route("/file/{id}/{name}", get(file_extra))
        .route("/cover/{id}", get(cover))
        .route("/media-name/{id}/{n}", get(media_name))
        .route("/media/{id}/{n}/{name}", get(media_get))
        .route("/c64-roms", get(c64_roms))
        .route("/sso", post(sso))
        .route("/api/bbs", get(bbs_info))
        .route("/api/visit", post(visit))
        .route("/bbs", get(ws))
        .route("/bbs.html", get(bbs_frame))
        .route("/duo", get(duo::ws))
        .nest_service("/film", ServeDir::new(site.catalog.film()))
        .fallback_service(ui)
        .layer(axum::middleware::from_fn(same_site))
        .layer(h(header::CONTENT_SECURITY_POLICY, CSP))
        .layer(h(header::X_CONTENT_TYPE_OPTIONS, "nosniff"))
        .layer(h(header::REFERRER_POLICY, "same-origin"))
        .layer(h(header::CACHE_CONTROL, "no-cache"))
        .with_state(site)
}

/// ROM-urile C64 puse de gazdă pe server; gol = emulatorul rămâne cu cele libere.
async fn c64_roms(State(s): S) -> impl IntoResponse {
    ([(header::CONTENT_TYPE, "application/octet-stream")], s.c64_roms.clone())
}

/// Adresa la care se sună cu un Commodore sau cu telnet.
async fn bbs_info(State(s): S) -> Json<Value> {
    Json(json!({"addr": s.bbs_host}))
}

/// Contorul de vizite unice din subsol.
async fn visit(State(s): S, Ip(ip): Ip, h: HeaderMap) -> R<Json<Value>> {
    // La IPv6 o casă are miliarde de adrese, dar un singur început.
    let home = match ip.to_canonical() {
        IpAddr::V6(a) => format!("{:x?}", &a.segments()[..4]),
        a => a.to_string(),
    };
    let agent = h.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let robot = ["bot", "crawl", "spider", "preview"].iter().any(|w| agent.to_ascii_lowercase().contains(w));
    let who = (!robot && s.allow(&format!("visit|{home}"), 60)).then(|| format!("{home}|{agent}"));
    let (total, today) = s.store.visit(who.as_deref())?;
    Ok(Json(json!({"total": total, "today": today})))
}

/// Cererile care schimbă ceva și legătura BBS se acceptă numai din paginile noastre.
async fn same_site(req: axum::extract::Request, next: Next) -> Response {
    let h = req.headers();
    let ws = h.contains_key(header::UPGRADE);
    // Intrarea de pe alt site are semnătura ei, iar jocul în doi primește și aplicația de desktop (vezi duo.rs).
    if (!req.method().is_safe() || ws) && !["/sso", "/duo"].contains(&req.uri().path()) {
        let host = h.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or_default();
        let origin = h.get(header::ORIGIN).and_then(|v| v.to_str().ok()).unwrap_or_default();
        if origin.split_once("://").map(|o| o.1) != Some(host) || host.is_empty() {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    next.run(req).await
}

fn set_cookie(s: &Site, token: &str) -> [(header::HeaderName, String); 1] {
    let age = if token.is_empty() { 0 } else { store::SESSION_DAYS * 86400 };
    [(header::SET_COOKIE, format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={age}{}", if s.https { "; Secure" } else { "" }))]
}

// ---------- Conturi ----------

async fn me(State(s): S, me: Me) -> R<Json<Value>> {
    Ok(Json(match &me.0 {
        Some(u) => {
            let (pass, code) = s.store.secrets(&u.name)?.map(|x| (x.2.is_some(), x.3.is_some())).unwrap_or_default();
            json!({"user": u, "used": s.store.used(u.id)?, "quota": QUOTA, "pass": pass, "code": code, "sso": s.sso.is_some()})
        }
        None => json!({"user": null, "sso": s.sso.is_some()}),
    }))
}

#[derive(Deserialize)]
struct Login {
    name: String,
    pass: String,
}

fn good_pass(p: &str) -> R<()> {
    if (10..=200).contains(&p.chars().count()) { Ok(()) } else { fail("bad_pass") }
}

async fn signup(State(s): S, Ip(ip): Ip, Json(l): Json<Login>) -> R<Response> {
    if !store::good_name(&l.name) {
        return fail("bad_name");
    }
    good_pass(&l.pass)?;
    if !s.allow(&format!("new|{ip}"), 5) {
        return fail("slow_down");
    }
    let h = s.hash(&l.pass).await?;
    let id = s.store.create(&l.name, Some(&h), None)?;
    let t = s.store.open_session(id)?;
    Ok((set_cookie(&s, &t), Json(json!({"ok": true}))).into_response())
}

async fn login(State(s): S, Ip(ip): Ip, Json(l): Json<Login>) -> R<Response> {
    let u = s.check(ip, &l.name, &l.pass, false).await?;
    let t = s.store.open_session(u.id)?;
    Ok((set_cookie(&s, &t), Json(json!({"ok": true}))).into_response())
}

async fn logout(State(s): S, me: Me) -> R<Response> {
    s.store.close_session(&me.1)?;
    Ok((set_cookie(&s, ""), Json(json!({"ok": true}))).into_response())
}

#[derive(Deserialize)]
struct NewPass {
    #[serde(default)]
    old: String,
    new: String,
}

async fn password(State(s): S, Ip(ip): Ip, me: Me, Json(p): Json<NewPass>) -> R<Json<Value>> {
    let u = me.user()?;
    good_pass(&p.new)?;
    // Un cont venit prin SSO nu are încă parolă.
    if s.store.secrets(&u.name)?.is_some_and(|x| x.2.is_some()) {
        s.check(ip, &u.name, &p.old, false).await?;
    }
    s.store.set_pass(u.id, &s.hash(&p.new).await?)?;
    s.store.close_others(u.id, &me.1)?;
    Ok(Json(json!({"ok": true})))
}

/// Codul BBS este arătat o singură dată; în bază rămâne numai hash-ul lui.
async fn new_code(State(s): S, me: Me) -> R<Json<Value>> {
    let u = me.user()?;
    let n = u64::from_le_bytes(store::random(8).try_into().unwrap_or_default()) % 100_000_000;
    let code = format!("{n:08}");
    s.store.set_code(u.id, &s.hash(&code).await?)?;
    Ok(Json(json!({"code": code})))
}

async fn delete_me(State(s): S, Ip(ip): Ip, me: Me, Json(p): Json<Login>) -> R<Response> {
    let u = me.user()?;
    if s.store.secrets(&u.name)?.is_some_and(|x| x.2.is_some()) {
        s.check(ip, &u.name, &p.pass, false).await?;
    }
    let files = s.store.files(u.id)?;
    s.store.delete_user(u.id)?;
    s.hall.kick(u.id);
    for t in files {
        remove_file(&s, &t);
    }
    Ok((set_cookie(&s, ""), Json(json!({"ok": true}))).into_response())
}

#[derive(Deserialize)]
struct Sso {
    id: String,
    user: String,
    exp: u64,
    nonce: String,
    sig: String,
    /// Jocul din colecție de pus pe raft la intrare; fără el, se deschide prima pagină.
    #[serde(default)]
    raft: String,
}

/// Intrare cu un cont de pe alt site: sig = HMAC-SHA256(secret, "id|user|exp|nonce"), în hex.
async fn sso(State(s): S, Form(f): Form<Sso>) -> R<Response> {
    let Some(secret) = &s.sso else { return fail("not_found") };
    let mut mac = Hmac::<sha2::Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC acceptă orice lungime");
    if [&f.id, &f.user, &f.nonce].iter().any(|x| x.is_empty() || x.len() > 100 || x.contains('|')) {
        return fail("login");
    }
    mac.update(format!("{}|{}|{}|{}", f.id, f.user, f.exp, f.nonce).as_bytes());
    let sig: Vec<u8> = (0..f.sig.len() / 2).filter_map(|i| u8::from_str_radix(f.sig.get(i * 2..i * 2 + 2)?, 16).ok()).collect();
    if mac.verify_slice(&sig).is_err() || f.exp < now() || f.exp > now() + 600 || !s.store.use_once(&f.sig.to_lowercase(), f.exp)? {
        return fail("login");
    }
    let id = s.store.sso_user(&f.id, &f.user)?;
    let t = s.store.open_session(id)?;
    let to = match s.catalog.get(&f.raft) {
        Some(i) => {
            s.store.shelf_set(id, &i.id, true)?;
            format!("/joc/{}", i.id)
        }
        None => "/".into(),
    };
    Ok((StatusCode::SEE_OTHER, set_cookie(&s, &t), [(header::LOCATION, to)]).into_response())
}

// ---------- Colecție și raft ----------

#[derive(Deserialize)]
struct Lang {
    #[serde(default)]
    lang: String,
    /// Câte coloane încap în terminalul din pagină; 0 = nu se știe.
    #[serde(default)]
    cols: u16,
}

async fn list(State(s): S, Query(q): Query<Lang>) -> Json<Value> {
    Json(json!({"items": s.catalog.shown(&q.lang).map(|i| s.catalog.card(i, &q.lang)).collect::<Vec<_>>(), "presets": pc::PRESETS}))
}

fn own_card(t: &Title) -> Value {
    json!({"id": t.id, "name": t.name, "year": t.year, "section": t.section, "kind": t.kind, "machine": t.machine, "discs": t.media.len().max(1), "free": false,
        "ext": media::ext(Path::new(&t.path)), "conf": if t.section == Section::Pc { Some(dos_conf(t)) } else { None }})
}

async fn shelf(State(s): S, Query(q): Query<Lang>, me: Me) -> R<Json<Value>> {
    let u = me.user()?;
    let sha = s.store.prints(u.id)?;
    let mut v: Vec<Value> = s.store.files(u.id)?.iter().map(own_card).collect();
    for x in &mut v {
        x["sha"] = json!(x["id"].as_str().and_then(|i| sha.get(i)));
    }
    v.extend(s.store.shelf(u.id)?.iter().filter_map(|i| s.catalog.get(i)).map(|i| s.catalog.card(i, &q.lang)));
    Ok(Json(json!({"items": v, "presets": pc::PRESETS, "used": s.store.used(u.id)?, "quota": QUOTA})))
}

async fn shelf_add(State(s): S, me: Me, P(id): P<String>) -> R<Json<Value>> {
    if s.catalog.get(&id).is_none() {
        return fail("not_found");
    }
    s.store.shelf_set(me.user()?.id, &id, true)?;
    Ok(Json(json!({"ok": true})))
}

async fn shelf_del(State(s): S, me: Me, P(id): P<String>) -> R<Json<Value>> {
    s.store.shelf_set(me.user()?.id, &id, false)?;
    Ok(Json(json!({"ok": true})))
}

// ---------- Jurnal ----------

async fn diary(State(s): S, me: Me) -> R<Json<Value>> {
    let u = me.user()?;
    Ok(Json(json!({"notes": s.store.notes(u.id)?, "time": s.store.time(u.id)?, "log": s.store.plays(u.id, 1500)?})))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Pages {
    notes: serde_json::Map<String, Value>,
    /// [titlul, începutul, secunde]
    log: Vec<(String, u64, u64)>,
}

/// Însemnări schimbate și timp jucat. Titlurile necunoscute și orele imposibile sunt lăsate deoparte.
async fn diary_put(State(s): S, me: Me, Json(p): Json<Pages>) -> R<Json<Value>> {
    let u = me.user()?;
    if !s.allow(&format!("diary|{}", u.id), 600) {
        return fail("slow_down");
    }
    if p.notes.len() + p.log.len() > 4000 {
        return fail("too_big");
    }
    let files = s.store.prints(u.id)?;
    let known = |id: &str| s.catalog.get(id).is_some() || files.contains_key(id);
    let old = s.store.notes(u.id)?;
    let mut notes = vec![];
    for (id, v) in p.notes.into_iter().filter(|x| known(&x.0)) {
        let mut n = old.get(&id).cloned().unwrap_or_default();
        if n.patch(&v, now())? {
            notes.push((id, n.shared()));
        }
    }
    let log: Vec<_> = p.log.into_iter().filter(|x| known(&x.0) && retroteca_core::diary::sane(x.1, x.2, now())).collect();
    s.store.diary_put(u.id, &notes, &log)?;
    Ok(Json(json!({"ok": true})))
}

// ---------- Fișierele utilizatorului ----------

#[derive(Deserialize)]
struct Upload {
    name: String,
}

async fn upload(State(s): S, me: Me, Query(q): Query<Upload>, body: Bytes) -> R<Json<Value>> {
    let u = me.user()?.clone();
    if !s.allow(&format!("up|{}", u.id), 200) {
        return fail("slow_down");
    }
    let t = tokio::task::spawn_blocking(move || -> Result<Title> {
        let id = store::hex(&store::random(16));
        let dir = s.data.join("files").join(&id);
        let r = accept(&dir, &q.name, &body).and_then(|mut t| {
            t.id = id;
            s.store.file_add(u.id, &t, body.len() as u64, &store::hex(&sha2::Sha256::digest(&body)), QUOTA)?;
            Ok(t)
        });
        if r.is_err() {
            let _ = std::fs::remove_dir_all(&dir);
        }
        r
    })
    .await
    .unwrap_or_else(|e| err("internal", e))?;
    Ok(Json(own_card(&t)))
}

/// Păstrează fișierul numai dacă este un titlu pe care îl poate porni browserul.
fn accept(dir: &Path, name: &str, body: &[u8]) -> Result<Title> {
    let name: String = Path::new(&name.replace('\\', "/")).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let name: String = name.chars().filter(|c| !c.is_control() && !"<>:\"/\\|?*".contains(*c)).take(120).collect();
    let name = name.trim_start_matches('.').to_string();
    if !media::could_be_media(&media::ext(Path::new(&name))) {
        return err("unknown_format", name);
    }
    std::fs::create_dir_all(dir)?;
    let p = dir.join(&name);
    std::fs::write(&p, body)?;
    let all = Root { path: String::new(), spectrum: true, commodore: true, pc: false };
    let t = if media::inspect(&p).is_some() { scan::micro_titles("", vec![p.clone()], &all, &scan::Progress::default()).pop() } else { None };
    if let Some(mut t) = t {
        t.root = None;
        return if launch::builtin(&t) { Ok(t) } else { err("unknown_format", name) };
    }
    if media::ext(&p) != "zip" {
        return err("unknown_format", name);
    }
    // Un joc DOS: se despachetează o singură dată, cu limite, ca să fie recunoscut.
    let out = dir.join("x").join(media::stem(&p));
    let n = unzip(body, &out);
    let t = n.and_then(|_| pc::title_from(&out, Kind::Game).map_or_else(|| err("no_program", &name), Ok));
    let _ = std::fs::remove_dir_all(dir.join("x"));
    let mut t = t?;
    if t.opts.get("os").is_some_and(|o| o != "dos") {
        return err("unknown_format", name);
    }
    t.path = p.to_string_lossy().into_owned();
    t.media = vec![t.path.clone()];
    Ok(t)
}

fn unzip(body: &[u8], out: &Path) -> Result<()> {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(body)).or_else(|_| err("bad_archive", ""))?;
    let mut left: u64 = 64 * 1024 * 1024;
    if z.len() > 3000 {
        return err("too_big", "");
    }
    for i in 0..z.len() {
        let mut f = z.by_index(i).or_else(|_| err("bad_archive", ""))?;
        let Some(rel) = f.enclosed_name() else { return err("bad_archive", "") };
        let p = out.join(rel);
        if f.is_dir() {
            std::fs::create_dir_all(&p)?;
            continue;
        }
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        let n = std::io::copy(&mut (&mut f).take(left + 1), &mut std::fs::File::create(&p)?)?;
        if n > left {
            return err("too_big", "");
        }
        left -= n;
    }
    Ok(())
}

/// Configurația DOSBox pentru emulatorul din browser.
fn dos_conf(t: &Title) -> String {
    let exe = t.exe.clone().unwrap_or_default().replace('/', "\\");
    let (d, f) = exe.rsplit_once('\\').unwrap_or(("", &exe));
    let mut a = vec!["mount c .".to_string(), "c:".into()];
    if !d.is_empty() {
        a.push(format!("cd \\{d}"));
    }
    a.push(if f.to_lowercase().ends_with(".bat") { format!("call {f}") } else { f.into() });
    launch::dosbox_conf(&t.machine, &t.opts, false, &a)
}

fn remove_file(s: &Site, t: &Title) {
    if t.id.len() == 32 && t.id.bytes().all(|b| b.is_ascii_hexdigit()) {
        let _ = std::fs::remove_dir_all(s.data.join("files").join(&t.id));
        let _ = std::fs::remove_dir_all(s.data.join("cache").join("unpack").join(&t.id));
    }
}

async fn file_del(State(s): S, me: Me, P(id): P<String>) -> R<Json<Value>> {
    let u = me.user()?;
    let Some(t) = s.store.file(u.id, &id)? else { return fail("not_found") };
    s.store.file_delete(u.id, &id)?;
    s.store.diary_drop(u.id, &id)?;
    remove_file(&s, &t);
    Ok(Json(json!({"ok": true})))
}

/// Un titlu din colecția liberă sau un fișier al celui care întreabă.
fn find(s: &Site, me: &Me, id: &str) -> R<Title> {
    if let Some(i) = s.catalog.get(id) {
        return Ok(s.catalog.title(i));
    }
    match &me.0 {
        Some(u) => s.store.file(u.id, id)?.map_or_else(|| fail("not_found"), Ok),
        None => fail("not_found"),
    }
}

async fn content(s: Arc<Site>, me: Me, id: String, n: usize) -> R<(String, Vec<u8>)> {
    let t = find(&s, &me, &id)?;
    let src = PathBuf::from(t.media.get(n).cloned().unwrap_or(t.path));
    let r = tokio::task::spawn_blocking(move || {
        if t.section == Section::Pc {
            return Ok((names::key(&t.name) + ".zip", std::fs::read(&src)?));
        }
        if t.machine == "x16" {
            return Ok((t.name, media::x16_pack(&src)?));
        }
        media::for_player(&src, &s.data.join("cache").join("unpack").join(&t.id))
    });
    Ok(r.await.unwrap_or_else(|e| err("internal", e))?)
}

async fn media_name(State(s): S, me: Me, P((id, n)): P<(String, usize)>) -> R<Json<String>> {
    Ok(Json(content(s, me, id, n).await?.0))
}

async fn media_get(State(s): S, me: Me, P((id, n, _)): P<(String, usize, String)>) -> R<Response> {
    let b = content(s, me, id, n).await?.1;
    Ok(([(header::CONTENT_TYPE, "application/octet-stream"), (header::CACHE_CONTROL, "private, no-cache")], b).into_response())
}

/// Fișierul așa cum a fost încărcat: pentru aplicația de desktop și pentru calculatorul adevărat.
async fn file_raw(State(s): S, me: Me, P(id): P<String>) -> R<Response> {
    let t = find(&s, &me, &id)?;
    send_file(PathBuf::from(t.path)).await
}

/// Un fișier al unui titlu liber, după nume.
async fn file_extra(State(s): S, P((id, name)): P<(String, String)>) -> R<Response> {
    let Some(f) = s.catalog.get(&id).and_then(|i| i.files.iter().chain(&i.extra).find(|f| **f == name)) else { return fail("not_found") };
    send_file(s.catalog.file(f)).await
}

async fn send_file(p: PathBuf) -> R<Response> {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let b = tokio::task::spawn_blocking(move || Ok::<_, Error>(std::fs::read(&p)?)).await.unwrap_or_else(|e| err("internal", e))?;
    // Numele poate avea diacritice; în antet intră numai codat.
    let code: String = name.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    Ok(([(header::CONTENT_TYPE, "application/octet-stream".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename*=UTF-8''{code}"))], b).into_response())
}

// ---------- Salvări și recorduri ----------

fn good_key(k: &str) -> R<()> {
    if retroteca_core::saves::good_key(k) { Ok(()) } else { fail("bad_args") }
}

async fn save_get(State(s): S, me: Me, P(key): P<String>) -> R<Response> {
    good_key(&key)?;
    match s.store.save_get(me.user()?.id, &key)? {
        Some(b) => Ok(([(header::CONTENT_TYPE, "application/octet-stream"), (header::CACHE_CONTROL, "private, no-store")], b).into_response()),
        None => Ok(StatusCode::NO_CONTENT.into_response()),
    }
}

async fn save_put(State(s): S, me: Me, P(key): P<String>, body: Bytes) -> R<Json<Value>> {
    let u = me.user()?;
    good_key(&key)?;
    let Some(at) = retroteca_core::saves::stamp(&body) else { return fail("bad_args") };
    // Un ceas dat înainte nu face o salvare să fie veșnic cea mai nouă.
    let at = at.min(now() + 300);
    if !s.allow(&format!("save|{}", u.id), 120) {
        return fail("slow_down");
    }
    s.store.save_put(u.id, &key, at, &body, QUOTA)?;
    Ok(Json(json!({"at": at})))
}

#[derive(Deserialize)]
struct Score {
    id: String,
    score: i64,
}

/// Scorul vine din browser, deci se poate falsifica: are o limită, iar gazda îl poate șterge.
async fn score(State(s): S, me: Me, Json(q): Json<Score>) -> R<Json<Value>> {
    let Some(i) = s.catalog.get(&q.id) else { return fail("not_found") };
    let Some(max) = i.max_score() else { return fail("bad_args") };
    let Some(u) = &me.0 else { return Ok(Json(json!({"guest": true}))) };
    if q.score < 1 || q.score > max {
        return fail("bad_args");
    }
    if !s.allow(&format!("score|{}", u.id), 200) {
        return fail("slow_down");
    }
    let best = s.store.score(i.board(), u.id, q.score)?;
    let place = s.store.weekly(i.board(), week(now()), u.id, q.score)?;
    Ok(Json(json!({"best": best, "place": place})))
}

fn board(v: Vec<(String, i64, u64)>) -> Value {
    v.into_iter().map(|(name, score, at)| json!({"name": name, "score": score, "at": at})).collect()
}

async fn scores(State(s): S, P(id): P<String>) -> R<Json<Value>> {
    let Some(i) = s.catalog.get(&id) else { return fail("not_found") };
    Ok(Json(json!({"all": board(s.store.scores(i.board(), 10)?), "week": board(s.store.week_scores(i.board(), week(now()), 10)?)})))
}

#[derive(Deserialize)]
struct Who {
    name: String,
}

async fn score_drop(State(s): S, me: Me, P(id): P<String>, Json(q): Json<Who>) -> R<Json<Value>> {
    if !me.user()?.admin {
        return fail("need_login");
    }
    let Some(i) = s.catalog.get(&id) else { return fail("not_found") };
    s.store.score_drop(i.board(), &q.name)?;
    Ok(Json(json!({"ok": true})))
}

/// Tot ce arată pagina unui joc.
async fn game(State(s): S, me: Me, P(id): P<String>, Query(q): Query<Lang>) -> R<Json<Value>> {
    let Some(i) = s.catalog.get(&id) else { return fail("not_found") };
    let w = week(now());
    let mut v = s.catalog.card(i, &q.lang);
    v["downloads"] = i.files.iter().chain(&i.extra).map(|f| json!({"name": f, "size": std::fs::metadata(s.catalog.file(f)).map(|m| m.len()).unwrap_or(0)})).collect();
    v["twin"] = pages::twin(&s, i).map_or(Value::Null, |t| json!({"id": t.id, "name": t.name, "lang": t.lang}));
    v["week"] = json!(s.catalog.challenge("en", w).is_some_and(|c| c.board() == i.board()));
    v["ends"] = json!(week_end(w));
    v["mine"] = json!(match &me.0 { Some(u) => s.store.shelf(u.id)?.contains(&i.id), None => false });
    Ok(Json(json!({"item": v, "presets": pc::PRESETS})))
}

/// Imaginea care însoțește linkul unui joc pe Facebook și altundeva.
async fn share(State(s): S, P(id): P<String>) -> R<Response> {
    let Some(i) = s.catalog.get(&id) else { return fail("not_found") };
    let p = s.catalog.file(&format!("{}-share.jpg", i.id));
    let (b, mime) = match std::fs::read(p) {
        Ok(b) => (b, "image/jpeg"),
        Err(_) => s.catalog.cover(i, &s.data).map_or_else(|| err("no_cover", ""), Ok)?,
    };
    Ok(([(header::CONTENT_TYPE, mime), (header::CACHE_CONTROL, "public, max-age=86400")], b).into_response())
}

/// Ora la care se schimbă provocarea: luni, la miezul nopții UTC.
fn week_end(w: u64) -> u64 {
    ((w + 1) * 7 - 3) * 86400
}

/// Provocarea săptămânii. Poate fi citită și de pe alt site, de pildă pentru un chenar pe retrolab.ro.
async fn challenge(State(s): S, Query(q): Query<Lang>) -> R<Response> {
    let w = week(now());
    let v = match s.catalog.challenge(&q.lang, w) {
        Some(i) => json!({"id": i.id, "name": i.name, "machine": i.machine, "path": format!("/joc/{}", i.id), "ends": week_end(w), "scores": board(s.store.week_scores(i.board(), w, 10)?)}),
        None => Value::Null,
    };
    Ok(([(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")], Json(v)).into_response())
}

async fn cover(State(s): S, me: Me, P(id): P<String>) -> R<Response> {
    let t = find(&s, &me, &id)?;
    let r = tokio::task::spawn_blocking(move || {
        let cache = s.data.join("cache");
        if let Some(i) = s.catalog.get(&t.id) {
            return s.catalog.cover(i, &cache);
        }
        // Pentru fișierele proprii: numai ecranul de încărcare din casetă.
        let p = covers::from_media(&t, &s.data.join("files").join(&t.id), &cache.join("unpack"))?;
        Some((covers::read(Path::new(&p)).ok()?, covers::mime(Path::new(&p))))
    });
    match r.await.ok().flatten() {
        Some((b, m)) => Ok(([(header::CONTENT_TYPE, m), (header::CACHE_CONTROL, "private, max-age=3600")], b).into_response()),
        None => fail("no_cover"),
    }
}

// ---------- BBS din browser ----------

/// Pagina cu BBS-ul singur: numai ea poate fi pusă în chenar, și numai de site-urile din RETROTECA_FRAME.
async fn bbs_frame(State(s): S) -> Response {
    let Ok(page) = std::fs::read(s.ui.join("bbs.html")) else { return StatusCode::NOT_FOUND.into_response() };
    let csp = CSP.replace("frame-ancestors 'self'", &format!("frame-ancestors 'self' {}", s.frame));
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()), (header::CONTENT_SECURITY_POLICY, csp)], page).into_response()
}

async fn ws(State(s): S, Ip(ip): Ip, me: Me, Query(q): Query<Lang>, up: WebSocketUpgrade) -> Response {
    up.max_message_size(4096).on_upgrade(move |w| pump(s, ip, me.0, q.lang, q.cols, w))
}

async fn pump(s: Arc<Site>, ip: IpAddr, user: Option<User>, lang: String, cols: u16, mut w: WebSocket) {
    let (tx_in, rx_in) = tokio::sync::mpsc::channel::<Vec<u8>>(32);
    let (tx_out, mut rx_out) = tokio::sync::mpsc::channel::<Vec<u8>>(32);
    let run = tokio::spawn(bbs::session(s, ip, bbs::Line { rx: rx_in, tx: tx_out }, bbs::Via::Browser { user, ro: lang == "ro", cols }));
    loop {
        tokio::select! {
            m = w.recv() => match m {
                Some(Ok(Message::Text(t))) => if tx_in.send(t.as_bytes().to_vec()).await.is_err() { break },
                Some(Ok(Message::Binary(b))) => if tx_in.send(b.to_vec()).await.is_err() { break },
                Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                _ => {}
            },
            o = rx_out.recv() => match o {
                Some(b) => if w.send(Message::Binary(b.into())).await.is_err() { break },
                None => break,
            }
        }
    }
    drop(tx_in);
    let _ = run.await;
}

