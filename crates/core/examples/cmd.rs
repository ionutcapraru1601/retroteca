//! Rulează comenzi ale nucleului din terminal: `cmd <comanda> '<json>' [<comanda> '<json>'…]`.
//! Așteaptă sfârșitul scanărilor și al programelor pornite. Folosește `RETROTECA_HOME`.

use retroteca_core::{home_dir, App};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

fn main() {
    let app = Arc::new(App::open(home_dir()).expect("biblioteca"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    for c in args.chunks(2) {
        let a: Value = c.get(1).map(|s| serde_json::from_str(s).expect("json")).unwrap_or(json!({}));
        let t = std::time::Instant::now();
        let mut r = app.dispatch(&c[0], &a);
        let wait = |cmd: &str, done: &dyn Fn(&Value) -> bool| loop {
            let s = app.dispatch(cmd, &json!({}));
            if s.as_ref().map(done).unwrap_or(true) {
                return s;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        if r.is_ok() && c[0] == "scan_start" {
            r = wait("scan_status", &|s| s["running"] == false);
        } else if r.as_ref().is_ok_and(|r| r["mode"] == "process") {
            r = wait("launch_status", &|s| s["phase"] == "ended" || s["phase"] == "error");
        }
        let text = match r {
            Ok(v) => serde_json::to_string_pretty(&v).unwrap(),
            Err(e) => format!("EROARE {e}"),
        };
        println!("== {} ({} ms)\n{}", c[0], t.elapsed().as_millis(), text.chars().take(6000).collect::<String>());
    }
}
