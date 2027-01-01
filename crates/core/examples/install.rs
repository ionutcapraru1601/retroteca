//! install <dosar de date> <instalator | disc | dosar> [win95:<dosar 86Box>]: instalează ca aplicația, din linia de comandă.
use serde_json::json;
use std::sync::Arc;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let app = Arc::new(retroteca_core::App::open(a[0].clone().into()).unwrap());
    let call = |c: &str, v| app.dispatch(c, &v).map(|r| { println!("{c}: {r}"); r }).map_err(|e| println!("{c}: EROARE {e}"));
    if a[1] == "launch" {
        let _ = call("launch", json!({"id": a[2], "exe": a.get(3)}));
    } else {
        if let Some(vm) = a.get(2) {
            let _ = call("windows_attach", json!({"path": vm}));
        }
        let _ = call("install_look", json!({"path": a[1]}));
        if call("install_start", json!({"path": a[1], "ask": std::env::var("ASK").unwrap_or_default()})).is_err() {
            return;
        }
    }
    let mut last = String::new();
    loop {
        let s = app.dispatch("launch_status", &json!({})).unwrap();
        if s.to_string() != last {
            last = s.to_string();
            println!("{s}");
        }
        if s.is_null() || matches!(s["phase"].as_str(), Some("ended" | "error")) {
            for id in s["installed"].as_array().into_iter().flatten() {
                let _ = call("title", json!({"id": id}));
            }
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
    }
}
