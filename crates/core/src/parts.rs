//! Mașinile care nu încap în kit sau pe care nu avem voie să le dăm mai departe.
//!
//! Se aduc singure, o singură dată, de pe pagina autorilor lor, la prima pornire a unui titlu care
//! are nevoie de ele. Un fișier cu altă mărime sau altă sumă de control decât cea știută este aruncat.

use crate::{launch::Ctx, model::*, process};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug)]
pub struct Part {
    pub id: &'static str,
    /// Dosarul din `engines/`. Numele începe cu cel căutat de `engines::Finder`.
    pub dir: &'static str,
    pub url: &'static str,
    /// Sub ce nume se păstrează un fișier simplu; arhivele se despachetează.
    pub name: &'static str,
    pub size: u64,
    /// Gol: suma nu a fost încă verificată, deci fișierul nu se aduce.
    pub sha256: &'static str,
    pub license: &'static str,
}

pub const PARTS: &[Part] = &[
    #[cfg(windows)]
    Part {
        id: "zesarux",
        dir: "zesarux-13.0",
        url: "https://github.com/chernandezba/zesarux/releases/download/ZEsarUX-13.0/ZEsarUX_windows-13.0.zip",
        name: "",
        size: 46_597_938,
        sha256: "960ae170ce895fa204d6fccc35d820df64591fe2f8140da2af939fa58880ddd2",
        license: "GPL-3.0",
    },
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Part {
        id: "zesarux",
        dir: "zesarux-13.0",
        url: "https://github.com/chernandezba/zesarux/releases/download/ZEsarUX-13.0/ZEsarUX_linux-13.0-ubuntu24_x86_64.tar.gz",
        name: "",
        size: 45_042_615,
        sha256: "596388df21388fd6c485dab23f7d157ef5b1753f872e63ed77574c9e8c642d55",
        license: "GPL-3.0",
    },
    #[cfg(windows)]
    Part {
        id: "ue2",
        dir: "ue2emu-0.8.3",
        url: "https://github.com/Jondalar/UE2-C64U-Emulator/releases/download/v0.8.3/ue2emu-0.8.3-windows-x86_64.zip",
        name: "",
        size: 6_844_646,
        sha256: "595e732cc830a6563169c33f859509f1dd1b27e12f6b0d05b73e60a87143da30",
        license: "GPL-3.0",
    },
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    Part {
        id: "ue2",
        dir: "ue2emu-0.8.3",
        url: "https://github.com/Jondalar/UE2-C64U-Emulator/releases/download/v0.8.3/ue2emu-0.8.3-linux-x86_64.tar.gz",
        name: "",
        size: 23_792_161,
        sha256: "af5069d3cc11266b2a39324afeb80682bdd81b7f403c4fb44cb4e831b0abe533",
        license: "GPL-3.0",
    },
    Part { id: "c64u-firmware", dir: "c64u-firmware-1.2.1", url: "https://downloads.commodore.net/firmware/c64u_v1.2.1.zip", name: "", size: 5_945_809, sha256: "032930b7113976f1072bb76c997eaa2046db1e0ba00688b5c31e6031a98c5ff5", license: "Commodore, descărcare publică" },
];

/// Ce mai trebuie adus pentru un motor. `None` dacă nu avem de unde.
pub fn needed(c: &Ctx, engine: &str) -> Option<Vec<&'static Part>> {
    let ids: &[&str] = match engine {
        "zesarux" => &["zesarux"],
        "ue2" => &["ue2", "c64u-firmware"],
        _ => return None,
    };
    let mut v = vec![];
    for id in ids {
        let own = match *id {
            "c64u-firmware" => crate::ue2::firmware(c).is_some(),
            _ => c.engine(id).is_some(),
        };
        if !own {
            v.push(PARTS.iter().find(|p| p.id == *id && !p.sha256.is_empty())?);
        }
    }
    Some(v)
}

pub fn dir(home: &Path, id: &str) -> Option<PathBuf> {
    PARTS.iter().find(|p| p.id == id).map(|p| home.join("engines").join(p.dir)).filter(|d| d.is_dir())
}

/// Aduce părțile. `tell` primește cât la sută este gata.
pub fn fetch(v: &[&Part], home: &Path, tell: &dyn Fn(u8)) -> Result<()> {
    let total: u64 = v.iter().map(|p| p.size).sum::<u64>().max(1);
    let mut before = 0;
    for p in v {
        let tmp = home.join("engines").join(format!(".{}.tmp", p.id));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp)?;
        let r = one(p, &tmp, &home.join("engines").join(p.dir), &|n| tell(((before + n) * 100 / total).min(99) as u8));
        let _ = std::fs::remove_dir_all(&tmp);
        r?;
        before += p.size;
    }
    Ok(())
}

fn one(p: &Part, tmp: &Path, out: &Path, tell: &dyn Fn(u64)) -> Result<()> {
    let bad = |e: &dyn std::fmt::Display| Error { code: "part_failed".into(), detail: format!("{}: {e}", p.id) };
    let arc = tmp.join("arhiva");
    let a: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(20))).timeout_global(Some(Duration::from_secs(1800))).user_agent("Retroteca").build().into();
    let mut r = a.get(p.url).call().map_err(|e| bad(&e))?.into_body().into_with_config().limit(p.size + 1).reader();
    let (mut f, mut sum, mut n, mut b) = (std::fs::File::create(&arc)?, Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let k = r.read(&mut b).map_err(|e| bad(&e))?;
        if k == 0 {
            break;
        }
        f.write_all(&b[..k])?;
        sum.update(&b[..k]);
        n += k as u64;
        tell(n);
    }
    drop(f);
    let got: String = sum.finalize().iter().map(|x| format!("{x:02x}")).collect();
    if n != p.size || got != p.sha256 {
        return Err(bad(&format!("{n} {got}")));
    }
    if !p.name.is_empty() {
        std::fs::create_dir_all(out)?;
        std::fs::rename(&arc, out.join(p.name))?;
        return Ok(());
    }
    let un = tmp.join("gata");
    std::fs::create_dir_all(&un)?;
    if p.url.ends_with(".zip") {
        zip::ZipArchive::new(std::fs::File::open(&arc)?).and_then(|mut z| z.extract(&un)).map_err(|e| bad(&e))?;
    } else {
        let st = process::quiet(std::process::Command::new("tar").arg("-xzf").arg(&arc).arg("-C").arg(&un)).status()?;
        if !st.success() {
            return Err(bad(&"tar"));
        }
    }
    // O arhivă cu un singur dosar înăuntru: dosarul acela este mașina.
    let mut top: Vec<PathBuf> = std::fs::read_dir(&un)?.flatten().map(|e| e.path()).collect();
    let from = if top.len() == 1 && top[0].is_dir() { top.remove(0) } else { un };
    let _ = std::fs::remove_dir_all(out);
    Ok(std::fs::rename(from, out)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::sync::Mutex;

    fn serve(body: Vec<u8>) -> String {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let at = l.local_addr().unwrap();
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let _ = c.read(&mut [0; 2048]);
                let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes());
                let _ = c.write_all(&body);
            }
        });
        format!("http://{at}/x.zip")
    }

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    #[test]
    fn a_part_is_checked_and_unpacked() {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(vec![]));
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("Masina-1/masina.exe", o).unwrap();
        z.write_all(b"MZ").unwrap();
        let body = z.finish().unwrap().into_inner();
        let sum: String = Sha256::digest(&body).iter().map(|x| format!("{x:02x}")).collect();
        let d = tempfile::tempdir().unwrap();
        let p = Part { id: "t", dir: "masina", url: leak(serve(body.clone())), name: "", size: body.len() as u64, sha256: leak(sum.clone()), license: "" };
        let seen = Mutex::new(vec![]);
        fetch(&[&p], d.path(), &|n| seen.lock().unwrap().push(n)).unwrap();
        assert_eq!(std::fs::read(d.path().join("engines/masina/masina.exe")).unwrap(), b"MZ");
        assert!(!seen.lock().unwrap().is_empty() && !d.path().join("engines/.t.tmp").exists());
        // Altă sumă sau un fișier mai lung decât trebuie: nu rămâne nimic pe disc.
        for p in [Part { dir: "rea", sha256: leak("0".repeat(64)), ..copy(&p) }, Part { dir: "rea", size: 10, ..copy(&p) }] {
            assert_eq!(fetch(&[&p], d.path(), &|_| {}).unwrap_err().code, "part_failed");
            assert!(!d.path().join("engines/rea").exists());
        }
    }

    fn copy(p: &Part) -> Part {
        Part { id: p.id, dir: p.dir, url: p.url, name: p.name, size: p.size, sha256: p.sha256, license: p.license }
    }
}
