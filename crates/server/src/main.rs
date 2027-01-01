//! Retroteca pe web. Setările vin din variabile de mediu:
//! RETROTECA_HTTP (127.0.0.1:8080), RETROTECA_BBS (127.0.0.1:6400; mai multe adrese se despart prin virgulă, „off” îl oprește),
//! RETROTECA_BBS_HOST (adresa BBS-ului arătată pe site, de pildă bbs.exemplu.ro:6400),
//! RETROTECA_FRAME (site-urile care pot pune /bbs.html în chenar, despărțite prin spațiu),
//! RETROTECA_URL (adresa publică a site-ului, de pildă https://joc.exemplu.ro; fără ea se ia din cerere),
//! RETROTECA_NEWS (https://retrolab.ro, „off” = fără știri de pe site),
//! RETROTECA_DATA (./data), RETROTECA_UI (./ui), RETROTECA_CATALOG (./catalog),
//! RETROTECA_C64_ROMS (./roms: ROM-urile Commodore 64 pentru emulatorul din browser; fără ele sau cu „off” rămân Open ROMs),
//! RETROTECA_HTTPS=1 (cookie numai prin HTTPS), RETROTECA_PROXY=1 (adresa clientului vine din X-Forwarded-For),
//! RETROTECA_ADMINS (nume despărțite prin virgulă), RETROTECA_SSO_SECRET (intrarea cu contul altui site).

mod bbs;
mod catalog;
mod duo;
mod feed;
mod pages;
mod photo;
mod store;
mod web;
mod xmodem;

use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Site {
    pub store: store::Store,
    pub catalog: catalog::Catalog,
    pub data: PathBuf,
    pub ui: PathBuf,
    pub c64_roms: Vec<u8>,
    pub https: bool,
    pub proxy: bool,
    pub sso: Option<String>,
    pub bbs_host: Option<String>,
    /// Adresa publică a site-ului, pentru linkurile și imaginile citite de alții.
    pub url: Option<String>,
    /// Site-urile care pot arăta BBS-ul în paginile lor.
    pub frame: String,
    admins: HashSet<String>,
    tries: Mutex<HashMap<String, (u32, Instant)>>,
    /// Argon2 cere memorie și timp, deci rulează cel mult patru deodată.
    pub crypto: tokio::sync::Semaphore,
    pub hall: bbs::Hall,
    pub duo: duo::Rooms,
    pub feed: Arc<feed::Feed>,
}

const WINDOW: Duration = Duration::from_secs(600);

impl Site {
    pub fn admin(&self, name: &str) -> bool {
        self.admins.contains(&name.to_lowercase())
    }

    /// Numele gazdelor, pentru scrisorile către ele.
    pub fn hosts(&self) -> Vec<String> {
        let mut v: Vec<String> = self.admins.iter().cloned().collect();
        v.sort();
        v
    }

    /// Numără o încercare. `false` = prea multe în ultimele zece minute.
    pub fn allow(&self, key: &str, max: u32) -> bool {
        let mut t = self.tries.lock().unwrap_or_else(|e| e.into_inner());
        if t.len() > 10_000 {
            t.retain(|_, v| v.1.elapsed() < WINDOW);
        }
        let e = t.entry(key.to_string()).or_insert((0, Instant::now()));
        if e.1.elapsed() >= WINDOW {
            *e = (0, Instant::now());
        }
        e.0 += 1;
        e.0 <= max
    }

    /// Parola site-ului sau, pe BBS, codul. Ambele au aceeași limită de încercări.
    pub async fn check(self: &Arc<Self>, ip: IpAddr, name: &str, secret: &str, bbs: bool) -> retroteca_core::model::Result<store::User> {
        use retroteca_core::model::err;
        if !self.allow(&format!("ip|{ip}"), 30) || !self.allow(&format!("name|{}", name.to_lowercase()), 10) {
            return err("slow_down", "");
        }
        if secret.len() > 200 {
            return err("login", "");
        }
        let (u, _permit) = (self.store.secrets(name)?, self.crypto.acquire().await);
        let secret = secret.to_string();
        let ok = tokio::task::spawn_blocking(move || match u {
            Some((id, name, pass, code)) => {
                let h = if bbs { code } else { pass };
                h.is_some_and(|h| store::verify(&secret, &h)).then_some((id, name))
            }
            None => {
                // Același timp de răspuns pentru un nume care nu există.
                let _ = store::hash(&secret);
                None
            }
        })
        .await
        .ok()
        .flatten();
        match ok {
            Some((id, name)) => {
                self.tries.lock().unwrap_or_else(|e| e.into_inner()).remove(&format!("name|{}", name.to_lowercase()));
                Ok(store::User { id, admin: self.admin(&name), name })
            }
            None => err("login", ""),
        }
    }

    pub async fn hash(&self, s: &str) -> retroteca_core::model::Result<String> {
        let _permit = self.crypto.acquire().await;
        let s = s.to_string();
        tokio::task::spawn_blocking(move || store::hash(&s)).await.unwrap_or_else(|e| retroteca_core::model::err("internal", e))
    }
}

// Compilat pe un Linux nou, aws-lc cere variantele C23 ale acestor funcții, care lipsesc din Debian 12 și Ubuntu 22.04.
// Cele vechi fac același lucru pentru el, așa că serverul pornește și acolo.
#[cfg(all(target_os = "linux", target_env = "gnu", target_arch = "x86_64"))]
std::arch::global_asm!(
    ".globl __isoc23_strtol",
    "__isoc23_strtol: jmp strtol@PLT",
    ".globl __isoc23_sscanf",
    "__isoc23_sscanf: jmp sscanf@PLT",
);

fn var(k: &str, d: &str) -> String {
    std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| d.into())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("Retroteca web {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let data = PathBuf::from(var("RETROTECA_DATA", "data"));
    std::fs::create_dir_all(data.join("files"))?;
    let site = Arc::new(Site {
        store: store::Store::open(&data.join("retroteca.db")).map_err(|e| e.to_string())?,
        catalog: catalog::Catalog::load(&PathBuf::from(var("RETROTECA_CATALOG", "catalog")))?,
        ui: var("RETROTECA_UI", "ui").into(),
        c64_roms: Some(var("RETROTECA_C64_ROMS", "roms")).filter(|p| p != "off").map(|p| retroteca_core::roms::from_folder(p.as_ref())).unwrap_or_default(),
        https: var("RETROTECA_HTTPS", "0") == "1",
        proxy: var("RETROTECA_PROXY", "0") == "1",
        sso: std::env::var("RETROTECA_SSO_SECRET").ok().filter(|s| s.len() >= 32),
        bbs_host: std::env::var("RETROTECA_BBS_HOST").ok().filter(|s| !s.is_empty()),
        url: std::env::var("RETROTECA_URL").ok().map(|u| u.trim_end_matches('/').to_string()).filter(|s| !s.is_empty()),
        frame: var("RETROTECA_FRAME", "https://retrolab.ro https://www.retrolab.ro"),
        admins: var("RETROTECA_ADMINS", "").split(',').map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect(),
        tries: Default::default(),
        crypto: tokio::sync::Semaphore::new(4),
        hall: Default::default(),
        duo: Default::default(),
        feed: Arc::new(feed::Feed::new(Some(var("RETROTECA_NEWS", "https://retrolab.ro")).filter(|u| u != "off").map(|u| u.trim_end_matches('/').into()), data.join("retrolab.json"))),
        data,
    });
    if !site.ui.join("index.html").is_file() {
        return Err(format!("nu găsesc interfața în {}", site.ui.display()).into());
    }
    if std::env::var("RETROTECA_SSO_SECRET").is_ok_and(|s| s.len() < 32) {
        return Err("RETROTECA_SSO_SECRET trebuie să aibă cel puțin 32 de caractere".into());
    }
    println!("Commodore 64: {}", if site.c64_roms.is_empty() { "ROM-uri libere (Open ROMs)" } else { "ROM-urile din RETROTECA_C64_ROMS" });
    tokio::spawn(site.feed.clone().run());
    let bbs = var("RETROTECA_BBS", "127.0.0.1:6400");
    if bbs != "off" {
        // Mai multe porturi deodată: 23 este cel pe care îl sună singure programele vechi.
        for at in bbs.split(',').map(str::trim) {
            let l = tokio::net::TcpListener::bind(at).await.map_err(|e| format!("BBS {at}: {e}"))?;
            println!("BBS: {}", l.local_addr()?);
            tokio::spawn(bbs::listen(site.clone(), l));
        }
    }
    let l = tokio::net::TcpListener::bind(var("RETROTECA_HTTP", "127.0.0.1:8080")).await?;
    println!("Web: http://{}", l.local_addr()?);
    axum::serve(l, web::router(site).into_make_service_with_connect_info::<SocketAddr>()).await?;
    Ok(())
}
