//! fat <disc> ls [ext...] | cat <cale> | put <cale> <fișier>: lucrează pe discul unei mașini virtuale oprite.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let f = retroteca_core::disk::Fat::open(std::path::Path::new(&a[0]), a[1] == "put").unwrap();
    if a[1] == "put" {
        f.write(&a[2], &std::fs::read(&a[3]).unwrap()).unwrap();
        f.close().unwrap();
    } else if a[1] == "cat" {
        print!("{}", String::from_utf8_lossy(&f.read(&a[2]).unwrap_or_default()));
    } else {
        let e: Vec<&str> = a[2..].iter().map(String::as_str).collect();
        f.files(&e).iter().for_each(|n| println!("{}   [{}]", n.path, n.short));
    }
}
