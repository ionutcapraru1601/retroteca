//! look <dosar de date> <cale>...: ce recunoaște aplicația, fără să pornească nimic.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let app = std::sync::Arc::new(retroteca_core::App::open(a[0].clone().into()).unwrap());
    for p in &a[1..] {
        let t = std::time::Instant::now();
        match app.dispatch("install_look", &serde_json::json!({"path": p})) {
            Ok(v) => println!("{p}\n   {} | {} | {} | {} | instalator {} | lipsește {} | {} ms", v["name"], v["year"], v["way"], v["machine"], v["installer"], v["need"], t.elapsed().as_millis()),
            Err(e) => println!("{p}\n   {e}"),
        }
    }
}
