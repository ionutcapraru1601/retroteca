//! basic <zx|c64> <listing.bas> <ieșire>: compilează un listing ca atelierul din aplicație.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [sys, src, out] = &a[..] else { panic!("basic <zx|c64> <listing.bas> <iesire>") };
    let name = std::path::Path::new(out).file_stem().unwrap().to_string_lossy().to_uppercase();
    match retroteca_core::basic::build(sys, &name, &std::fs::read_to_string(src).unwrap()) {
        Ok((b, _)) => std::fs::write(out, b).unwrap(),
        Err(p) => {
            p.iter().for_each(|p| eprintln!("linia {}: {} {}", p.line, p.code, p.detail));
            std::process::exit(1)
        }
    }
}
