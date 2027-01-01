//! Jocul în doi prin internet: o cameră cu cod, prin care mesajele trec neatinse de la un jucător la celălalt.
//! Serverul nu rulează jocul și nu păstrează nimic: cele două calculatoare merg cadru cu cadru, schimbând între ele tastele.

use crate::{store, web::{Ip, S}, Site};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::mpsc::{channel, Receiver, Sender};

/// Cel mai mare mesaj este starea de început a jocului, comprimată.
const MAX_MESSAGE: usize = 512 * 1024;
const MAX_ROOMS: usize = 300;
/// Câți octeți pe secundă poate trimite cineva, în medie. Jocul are nevoie de mai puțin de doi kiloocteți.
const RATE: f64 = 48.0 * 1024.0;
const BURST: f64 = 3.0 * 1024.0 * 1024.0;
const WAIT: Duration = Duration::from_secs(30 * 60);
const LONGEST: Duration = Duration::from_secs(6 * 3600);
const PING: Duration = Duration::from_secs(20);

/// Camerele în care cineva așteaptă: ce îi trimite oaspetele gazdei și ce primește de la ea.
#[derive(Default)]
pub struct Rooms(Mutex<HashMap<String, (Sender<Message>, Receiver<Message>)>>);

impl Rooms {
    fn open(&self, room: (Sender<Message>, Receiver<Message>)) -> Option<String> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if m.len() >= MAX_ROOMS {
            return None;
        }
        loop {
            let c = code();
            if !m.contains_key(&c) {
                m.insert(c.clone(), room);
                return Some(c);
            }
        }
    }

    fn take(&self, code: &str) -> Option<(Sender<Message>, Receiver<Message>)> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&code.trim().to_uppercase())
    }
}

/// Cinci semne ușor de citit la telefon, fără 0, O, 1, I și L.
fn code() -> String {
    const SIGNS: &[u8] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
    let mut s = String::new();
    while s.len() < 5 {
        s.extend(store::random(8).iter().filter(|b| (**b as usize) < SIGNS.len() * 8).map(|b| SIGNS[*b as usize % SIGNS.len()] as char));
    }
    s.truncate(5);
    s
}

/// Site-ul însuși sau aplicația de desktop.
fn ours(h: &HeaderMap) -> bool {
    let get = |n| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or_default();
    let (origin, host) = (get(header::ORIGIN), get(header::HOST));
    !host.is_empty() && origin.split_once("://").is_some_and(|(_, o)| o == host || o == "tauri.localhost") || origin == "tauri://localhost"
}

pub async fn ws(State(s): S, Ip(ip): Ip, h: HeaderMap, up: WebSocketUpgrade) -> Response {
    if !ours(&h) {
        return StatusCode::FORBIDDEN.into_response();
    }
    // Aceeași limită oprește și ghicirea codurilor.
    if !s.allow(&format!("duo|{ip}"), 40) {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    up.max_message_size(MAX_MESSAGE).on_upgrade(move |w| run(s, w))
}

#[derive(Deserialize)]
struct Hello {
    /// Codul primit de la prieten; gol = o cameră nouă.
    #[serde(default)]
    join: String,
}

fn say(v: serde_json::Value) -> Message {
    Message::Text(v.to_string().into())
}

async fn run(s: Arc<Site>, mut w: WebSocket) {
    let hello = match tokio::time::timeout(Duration::from_secs(10), w.recv()).await {
        Ok(Some(Ok(Message::Text(t)))) => serde_json::from_str::<Hello>(&t).ok(),
        _ => None,
    };
    let Some(hello) = hello else { return };
    if !hello.join.is_empty() {
        let Some((to, from)) = s.duo.take(&hello.join) else {
            let _ = w.send(say(json!({"err": "room"}))).await;
            return;
        };
        // Gazda poate să fi plecat chiar acum.
        if to.send(say(json!({"peer": true}))).await.is_err() || w.send(say(json!({"peer": true}))).await.is_err() {
            return;
        }
        return relay(w, to, from, LONGEST).await;
    }
    let (to_host, from_guest) = channel(64);
    let (to_guest, from_host) = channel(64);
    let Some(code) = s.duo.open((to_host, from_host)) else {
        let _ = w.send(say(json!({"err": "full"}))).await;
        return;
    };
    if w.send(say(json!({"code": code}))).await.is_ok() {
        relay(w, to_guest, from_guest, WAIT).await;
    }
    s.duo.take(&code);
}

/// Trece mesajele până pleacă unul dintre ei. `until` se prelungește când sosește al doilea jucător.
async fn relay(mut w: WebSocket, to: Sender<Message>, mut from: Receiver<Message>, until: Duration) {
    let (start, mut until, mut heard, mut budget, mut last) = (Instant::now(), until, Instant::now(), BURST, Instant::now());
    let mut tick = tokio::time::interval(PING);
    loop {
        tokio::select! {
            m = w.recv() => {
                heard = Instant::now();
                match m {
                    Some(Ok(m @ (Message::Text(_) | Message::Binary(_)))) => {
                        let n = match &m { Message::Text(t) => t.len(), Message::Binary(b) => b.len(), _ => 0 };
                        budget = (budget + last.elapsed().as_secs_f64() * RATE).min(BURST) - (n + 64) as f64;
                        last = Instant::now();
                        // Un prieten care nu mai ține pasul nu oprește și citirea noastră la nesfârșit.
                        if budget < 0.0 || !matches!(tokio::time::timeout(PING, to.send(m)).await, Ok(Ok(()))) {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                }
            },
            m = from.recv() => match m {
                Some(m) => {
                    if until == WAIT {
                        until = LONGEST;
                    }
                    if w.send(m).await.is_err() {
                        break;
                    }
                }
                None => {
                    let _ = w.send(say(json!({"bye": true}))).await;
                    break;
                }
            },
            _ = tick.tick() => {
                if heard.elapsed() > PING * 3 || start.elapsed() > until || w.send(Message::Ping(Default::default())).await.is_err() {
                    break;
                }
            }
        }
    }
    let _ = w.send(Message::Close(None)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_easy_to_read_and_used_once() {
        let r = Rooms::default();
        let (a, _keep) = channel(1);
        let (_b, rx) = channel(1);
        let c = r.open((a, rx)).unwrap();
        assert!(c.len() == 5 && c.bytes().all(|b| b.is_ascii_alphanumeric() && !b"0O1IL".contains(&b)), "{c}");
        assert!(r.take("ZZZZZ0").is_none());
        assert!(r.take(&format!(" {} ", c.to_lowercase())).is_some());
        assert!(r.take(&c).is_none());
    }

    #[test]
    fn only_our_pages_may_connect() {
        let ok = |o: &str| {
            let mut h = HeaderMap::new();
            h.insert(header::HOST, "retroteca.retrolab.ro".parse().unwrap());
            h.insert(header::ORIGIN, o.parse().unwrap());
            ours(&h)
        };
        assert!(ok("https://retroteca.retrolab.ro") && ok("http://tauri.localhost") && ok("tauri://localhost"));
        assert!(!ok("https://altundeva.ro") && !ok("https://retroteca.retrolab.ro.altundeva.ro") && !ok("null"));
    }
}
