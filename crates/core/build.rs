//! Commander X16 rulează în interfață numai dacă emulatorul lui a fost pus în `ui/vendor/x16`.
fn main() {
    let f = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui/vendor/x16/x16emu.js");
    println!("cargo:rustc-check-cfg=cfg(x16)");
    println!("cargo:rerun-if-changed={}", f.display());
    if f.is_file() {
        println!("cargo:rustc-cfg=x16");
    }
}
