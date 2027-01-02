#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;

use retroteca_core::{home_dir, info, model::*, shots, App};
use serde_json::{json, Value};
use std::sync::{Arc, Condvar, Mutex};
use tauri::{http, Emitter, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

pub struct St(pub Arc<App>);

/// Fișierul cu care a fost pornită aplicația, din Explorer sau din linia de comandă.
#[derive(Default)]
struct Opened(Mutex<Option<String>>);

/// Dacă fereastra era pe tot ecranul înainte de ecranul de așteptare.
#[derive(Default)]
struct Curtain(Mutex<Option<bool>>);

fn file_arg(args: &[String], cwd: &std::path::Path) -> Option<String> {
    args.iter().skip(1).filter(|a| !a.starts_with("--")).map(|a| cwd.join(a)).find(|p| p.exists()).map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn opened(st: State<'_, Opened>) -> Option<String> {
    st.0.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Comenzile nucleului pot citi discul sau rețeaua, deci nu rulează pe firul ferestrei.
pub async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f).await.unwrap_or_else(|e| err("internal", e))
}

#[tauri::command]
async fn api(st: State<'_, St>, cmd: String, args: Value) -> Result<Value> {
    let app = st.0.clone();
    blocking(move || app.dispatch(&cmd, &args)).await
}

#[tauri::command]
async fn pick(app: tauri::AppHandle, kind: String, title: String, ext: Vec<String>, name: Option<String>) -> Result<Option<String>> {
    blocking(move || {
        let mut d = app.dialog().file().set_title(title);
        if let Some(w) = app.get_webview_window("main") {
            d = d.set_parent(&w);
        }
        if !ext.is_empty() {
            d = d.add_filter(ext.join(", "), &ext.iter().map(String::as_str).collect::<Vec<_>>());
        }
        if let Some(n) = name {
            d = d.set_file_name(n);
        }
        let p = match kind.as_str() {
            "folder" => d.blocking_pick_folder(),
            "save" => d.blocking_save_file(),
            _ => d.blocking_pick_file(),
        };
        Ok(p.and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned()))
    })
    .await
}

/// Fișierele schimbate de un joc DOS, ca octeți, nu ca JSON.
#[tauri::command]
async fn dos_save(st: State<'_, St>, request: tauri::ipc::Request<'_>) -> Result<usize> {
    let tauri::ipc::InvokeBody::Raw(b) = request.body() else { return err("bad_args", "dos_save") };
    let (app, b) = (st.0.clone(), b.clone());
    blocking(move || app.dos_save(&b)).await
}

#[tauri::command]
async fn save_put(st: State<'_, St>, request: tauri::ipc::Request<'_>) -> Result<()> {
    let tauri::ipc::InvokeBody::Raw(b) = request.body() else { return err("bad_args", "save_put") };
    let key = request.headers().get("key").and_then(|k| k.to_str().ok()).unwrap_or_default().to_string();
    let (app, b) = (st.0.clone(), b.clone());
    blocking(move || app.save_put(&key, &b)).await
}

/// O captură de ecran, ca octeți PNG. Întoarce numele fișierului.
#[tauri::command]
async fn shot_put(st: State<'_, St>, request: tauri::ipc::Request<'_>) -> Result<String> {
    let tauri::ipc::InvokeBody::Raw(b) = request.body() else { return err("bad_args", "shot_put") };
    let head = |k: &str| request.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or_default().to_string();
    let (app, b, id, when) = (st.0.clone(), b.clone(), head("id"), head("when"));
    blocking(move || shots::put(&app.home, &id, &app.title(&id)?.name, &when, &b)).await
}

/// Deschide dosarul cu capturile unui titlu.
#[tauri::command]
fn shot_folder(app: tauri::AppHandle, st: State<'_, St>, id: String) -> Result<()> {
    let d = shots::dir(&st.0.home, &id)?;
    if !d.is_dir() {
        return err("file_missing", d.display());
    }
    app.opener().open_path(d.to_string_lossy(), None::<&str>).or_else(|e| err("open_failed", e))
}

/// Sesiunea de pe site stă în seiful sistemului, lângă cheia atelierului, nu în setări.
fn vault() -> Result<keyring::Entry> {
    keyring::Entry::new("Retroteca", "retroteca-site").or_else(|e| err("keyring", e))
}

#[tauri::command]
async fn site_login(st: State<'_, St>, name: String, pass: String) -> Result<String> {
    let app = st.0.clone();
    blocking(move || {
        let (name, token) = app.cloud.login(name.trim(), &pass)?;
        // Fără seif, legătura ține până la închiderea aplicației.
        if let Err(e) = vault().and_then(|v| v.set_password(&format!("{name}\n{token}")).or_else(|e| err("keyring", e))) {
            eprintln!("Sesiunea nu a putut fi păstrată: {e}");
        }
        Ok(name)
    })
    .await
}

#[tauri::command]
async fn site_logout(st: State<'_, St>) -> Result<()> {
    let app = st.0.clone();
    blocking(move || {
        app.cloud.logout();
        let _ = vault().map(|v| v.delete_credential());
        Ok(())
    })
    .await
}

/// Cât pornește Windows-ul de rezervă, fereastra aplicației stă peste el, pe tot ecranul.
/// `down` acoperă, `up` lasă jocul la vedere, `off` readuce fereastra cum era.
#[tauri::command]
fn curtain(w: tauri::WebviewWindow, st: State<'_, Curtain>, mode: String) {
    let mut was = st.0.lock().unwrap_or_else(|e| e.into_inner());
    match mode.as_str() {
        "down" => {
            was.get_or_insert_with(|| w.is_fullscreen().unwrap_or(false));
            let _ = (w.show(), w.set_fullscreen(true), w.set_always_on_top(true), w.set_focus());
        }
        "up" if was.is_some() => {
            let _ = (w.set_always_on_top(false), w.hide());
        }
        "off" => {
            if let Some(full) = was.take() {
                let _ = (w.set_always_on_top(false), w.set_fullscreen(full), w.show(), w.set_focus());
            }
        }
        _ => {}
    }
}

/// Jocul pe tot ecranul când browserul din fereastră nu îl poate mări singur.
#[tauri::command]
fn big(w: tauri::WebviewWindow, on: bool) {
    let _ = (w.set_fullscreen(on), w.set_focus());
}

#[tauri::command]
fn open_url(app: tauri::AppHandle, url: String) -> Result<()> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return err("bad_args", url);
    }
    app.opener().open_url(url, None::<&str>).or_else(|e| err("open_failed", e))
}

/// Deschide numai documente găsite lângă joc sau puse de utilizator la ghidurile lui, nu orice cale primită din interfață.
#[tauri::command]
fn open_doc(app: tauri::AppHandle, st: State<'_, St>, id: String, file: String) -> Result<()> {
    let t = st.0.title(&id)?;
    if !st.0.own_guide(&id, &file) && !info::local_docs(&t).iter().any(|l| l.file == file) {
        return err("file_missing", file);
    }
    app.opener().open_path(file, None::<&str>).or_else(|e| err("open_failed", e))
}

/// „%20” și celelalte semne scrise astfel în adresă.
fn plain(s: &str) -> String {
    let (b, mut out, mut i) = (s.as_bytes(), vec![], 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|x| u8::from_str_radix(x, 16).ok())) {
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

type Job = (String, tauri::UriSchemeResponder);

fn answer(app: &Arc<App>, path: &str) -> http::Response<Vec<u8>> {
    let p: Vec<&str> = path.trim_matches('/').split('/').collect();
    let r = match p.as_slice() {
        ["c64-roms"] => Ok((app.c64_roms(), "application/octet-stream".into())),
        ["dos"] => app.dos_disks().map(|b| (b, "application/zip".into())),
        ["save", key] => app.save_get(key).and_then(|b| b.map_or_else(|| err("not_found", key), Ok)).map(|b| (b, "application/octet-stream".into())),
        ["shot", id, f] => shots::get(&app.home, id, &plain(f)).map(|b| (b, "image/png".into())),
        ["cover", id, ..] => app.cover(id).map(|(b, m)| (b, m.to_string())),
        ["media", id, n, ..] => app.media(id, n.parse().unwrap_or(0)).map(|(_, b)| (b, "application/octet-stream".into())),
        ["media-name", id, n] => app.media(id, n.parse().unwrap_or(0)).map(|(n, _)| (json!(n).to_string().into_bytes(), "application/json".into())),
        _ => err("not_found", path),
    };
    let b = http::Response::builder().header("Access-Control-Allow-Origin", "*");
    match r {
        Ok((body, mime)) => b.header("Content-Type", mime).header("Cache-Control", "no-cache").body(body),
        Err(_) => b.status(404).body(vec![]),
    }
    .unwrap_or_default()
}

fn main() {
    let app = match App::open(home_dir()) {
        Ok(a) => Arc::new(a),
        Err(e) => panic!("Retroteca nu își poate deschide dosarul de date: {e}"),
    };
    if let Err(e) = app.welcome("") {
        eprintln!("Jocurile de pe raft: {e}");
    }
    // Câteva fire pentru coperți. Ultima cerere este prima servită: cine derulează o listă lungă
    // vede întâi coperțile de pe ecran.
    let jobs = Arc::new((Mutex::new(Vec::<Job>::new()), Condvar::new()));
    for _ in 0..6 {
        let (jobs, app) = (jobs.clone(), app.clone());
        std::thread::spawn(move || loop {
            let job = {
                let mut q = jobs.0.lock().unwrap_or_else(|e| e.into_inner());
                loop {
                    match q.pop() {
                        Some(j) => break j,
                        None => q = jobs.1.wait(q).unwrap_or_else(|e| e.into_inner()),
                    }
                }
            };
            job.1.respond(answer(&app, &job.0));
        });
    }
    let files = app.clone();
    let warm = app.clone();
    std::thread::spawn(move || {
        warm.found();
        if let Err(e) = warm.backup_daily() {
            eprintln!("Copia de siguranță: {e}");
        }
    });
    if let Some((name, token)) = vault().ok().and_then(|v| v.get_password().ok()).and_then(|s| s.split_once('\n').map(|(a, b)| (a.to_string(), b.to_string()))) {
        app.cloud.set(Some((name, token)));
    }

    let first = Opened(Mutex::new(file_arg(&std::env::args().collect::<Vec<_>>(), &std::env::current_dir().unwrap_or_default())));
    tauri::Builder::default()
        // A doua pornire trimite fișierul ferestrei deja deschise.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = (w.unminimize(), w.show(), w.set_focus());
            }
            if let Some(p) = file_arg(&args, std::path::Path::new(&cwd)) {
                *app.state::<Opened>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
                let _ = app.emit("opened", ());
            }
        }))
        .manage(first)
        .manage(Curtain::default())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(St(app))
        .manage(ai::Busy::default())
        .register_asynchronous_uri_scheme_protocol("retro", move |_, req, out| {
            let path = req.uri().path().to_string();
            if path.starts_with("/cover/") {
                jobs.0.lock().unwrap_or_else(|e| e.into_inner()).push((path, out));
                jobs.1.notify_one();
            } else {
                // Jocurile nu așteaptă după coperți.
                let app = files.clone();
                std::thread::spawn(move || out.respond(answer(&app, &path)));
            }
        })
        .invoke_handler(tauri::generate_handler![api, curtain, big, opened, dos_save, save_put, shot_put, shot_folder, site_login, site_logout, pick, open_url, open_doc, ai::ai_generate, ai::ai_stop, ai::ai_models, ai::ai_key_set, ai::ai_key_status])
        .run(tauri::generate_context!())
        .expect("fereastra Retroteca");
}
