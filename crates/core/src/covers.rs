//! Coperți: imaginea aleasă de utilizator, imaginile de lângă jocuri, ecranul de
//! încărcare din casetele ZX și, numai dacă e pornit, arhiva publică Libretro Thumbnails.

use crate::{media, model::*, names};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub const IMAGE_EXT: &[&str] = &["png", "jpg", "jpeg", "gif", "webp", "bmp"];
const MAX_IMAGE: u64 = 20 * 1024 * 1024;

pub fn is_image(e: &str) -> bool {
    IMAGE_EXT.contains(&e)
}

pub fn mime(p: &Path) -> &'static str {
    match media::ext(p).as_str() {
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        _ => "image/jpeg",
    }
}

fn is_art_dir(p: &Path) -> bool {
    let n = p.parent().and_then(|d| d.file_name()).map(|n| names::key(&n.to_string_lossy())).unwrap_or_default();
    ["cover", "covers", "coperti", "boxart", "boxarts", "named boxarts", "box", "images", "img", "media", "artwork", "thumbnails", "named titles", "named snaps", "snaps"].contains(&n.as_str())
}

/// Imaginile găsite la scanare, după titlu și după dosar.
#[derive(Default)]
pub struct ImageIndex {
    by_key: HashMap<String, Vec<PathBuf>>,
    generic: HashMap<PathBuf, PathBuf>,
}

impl ImageIndex {
    pub fn new(images: Vec<PathBuf>) -> Self {
        let mut ix = ImageIndex::default();
        for p in images {
            let s = names::key(&media::stem(&p));
            if ["cover", "folder", "front", "box", "boxart", "poster", "coperta", "title", "screenshot"].contains(&s.as_str()) {
                if let Some(d) = p.parent() {
                    ix.generic.entry(d.to_path_buf()).or_insert_with(|| p.clone());
                }
            } else {
                ix.by_key.entry(names::group_key(&names::parse(&media::stem(&p)).title)).or_default().push(p);
            }
        }
        for v in ix.by_key.values_mut() {
            v.sort_by_key(|p| (!is_art_dir(p), p.clone()));
        }
        ix
    }

    /// `shared` = dosarul conține mai multe titluri, deci `cover.jpg` nu aparține unuia anume.
    pub fn find(&self, t: &Title, shared: bool) -> Option<String> {
        let path = Path::new(&t.path);
        let keys = [names::group_key(&t.name), names::group_key(&names::parse(&media::stem(path)).title)];
        let hit = keys.iter().filter(|k| !k.is_empty()).find_map(|k| self.by_key.get(k)).and_then(|v| v.first());
        let dir = if t.section == Section::Pc { Some(path) } else { path.parent() };
        hit.or_else(|| if shared { None } else { self.generic.get(dir?) }).map(|p| p.to_string_lossy().into_owned())
    }
}

/// Imagini din dosarul unui titlu adăugat individual.
pub fn near(t: &Title) -> Option<String> {
    let p = Path::new(&t.path);
    let dir = if t.section == Section::Pc { p } else { p.parent()? };
    let images: Vec<PathBuf> = std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| is_image(&media::ext(p))).take(500).collect();
    ImageIndex::new(images).find(t, t.section != Section::Pc)
}

// ---------- Ecranul de încărcare ZX Spectrum ----------

const SCR: usize = 6912;

fn tap_blocks(d: &[u8]) -> Vec<&[u8]> {
    let (mut i, mut v) = (0, vec![]);
    while i + 2 <= d.len() {
        let n = u16::from_le_bytes([d[i], d[i + 1]]) as usize;
        let Some(b) = d.get(i + 2..i + 2 + n) else { break };
        v.push(b);
        i += 2 + n;
    }
    v
}

fn tzx_blocks(d: &[u8]) -> Vec<&[u8]> {
    let (mut i, mut v) = (10, vec![]);
    let w = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize);
    let t = |o: usize| d.get(o..o + 3).map(|b| b[0] as usize | (b[1] as usize) << 8 | (b[2] as usize) << 16);
    let q = |o: usize| d.get(o..o + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    while i < d.len() {
        let o = i + 1;
        // (începutul datelor, lungimea lor) sau numai lungimea blocului.
        let step = match d[i] {
            0x10 => w(o + 2).map(|n| (Some((o + 4, n)), 4 + n)),
            0x11 => t(o + 15).map(|n| (Some((o + 18, n)), 18 + n)),
            0x14 => t(o + 7).map(|n| (Some((o + 10, n)), 10 + n)),
            0x12 => Some((None, 4)),
            0x13 => d.get(o).map(|&n| (None, 1 + n as usize * 2)),
            0x15 => t(o + 5).map(|n| (None, 8 + n)),
            0x18 | 0x19 | 0x2B => q(o).map(|n| (None, 4 + n)),
            0x20 | 0x23 | 0x24 => Some((None, 2)),
            0x21 | 0x30 => d.get(o).map(|&n| (None, 1 + n as usize)),
            0x22 | 0x25 | 0x27 => Some((None, 0)),
            0x26 => w(o).map(|n| (None, 2 + n * 2)),
            0x28 | 0x32 => w(o).map(|n| (None, 2 + n)),
            0x2A => Some((None, 4)),
            0x31 => d.get(o + 1).map(|&n| (None, 2 + n as usize)),
            0x33 => d.get(o).map(|&n| (None, 1 + n as usize * 3)),
            0x35 => q(o + 16).map(|n| (None, 20 + n)),
            0x5A => Some((None, 9)),
            _ => None,
        };
        let Some((data, len)) = step else { break };
        if let Some((s, n)) = data {
            if let Some(b) = d.get(s..s + n) {
                v.push(b);
            }
        }
        i = o + len;
    }
    v
}

/// Un ecran real are pixeli și culori; un bloc gol sau uniform nu este o copertă.
fn looks_like_screen(s: &[u8]) -> bool {
    let set = s[..6144].iter().filter(|&&b| b != 0 && b != 0xFF).count();
    let attrs = &s[6144..SCR];
    let distinct = attrs.iter().collect::<std::collections::HashSet<_>>().len();
    set > 300 && distinct <= 200
}

fn screen_from_blocks(blocks: &[&[u8]]) -> Option<Vec<u8>> {
    let mut to_screen = false;
    let mut by_size = None;
    for b in blocks {
        // Antet: 0x00, tipul 3 (cod), numele, lungimea, adresa.
        if b.len() == 19 && b[0] == 0 {
            to_screen = b[1] == 3 && u16::from_le_bytes([b[14], b[15]]) == 16384;
            continue;
        }
        let body = if b.len() >= SCR + 2 { &b[1..SCR + 1] } else if b.len() >= SCR { &b[b.len() - SCR..] } else { to_screen = false; continue };
        if looks_like_screen(body) {
            if to_screen {
                return Some(body.to_vec());
            }
            if (SCR..=SCR + 34).contains(&b.len()) && by_size.is_none() {
                by_size = Some(body.to_vec());
            }
        }
        to_screen = false;
    }
    by_size
}

fn z80_unpack(d: &[u8], want: usize) -> Vec<u8> {
    let (mut i, mut out) = (0, Vec::with_capacity(want));
    while i < d.len() && out.len() < want {
        if d[i] == 0xED && d.get(i + 1) == Some(&0xED) && i + 3 < d.len() {
            out.extend(std::iter::repeat_n(d[i + 3], d[i + 2] as usize));
            i += 4;
        } else {
            out.push(d[i]);
            i += 1;
        }
    }
    out
}

fn z80_screen(d: &[u8]) -> Option<Vec<u8>> {
    if d.len() < 90 {
        return None;
    }
    let s = if d[6] != 0 || d[7] != 0 {
        if d[12] & 0x20 != 0 { z80_unpack(&d[30..], SCR) } else { d[30..].to_vec() }
    } else {
        let mut i = 32 + u16::from_le_bytes([d[30], d[31]]) as usize;
        loop {
            let h = d.get(i..i + 3)?;
            let n = u16::from_le_bytes([h[0], h[1]]) as usize;
            let len = if n == 0xFFFF { 16384 } else { n };
            let body = d.get(i + 3..(i + 3 + len).min(d.len()))?;
            // Pagina 8 este memoria de la adresa 16384.
            if h[2] == 8 {
                break if n == 0xFFFF { body.to_vec() } else { z80_unpack(body, SCR) };
            }
            i += 3 + len;
        }
    };
    s.get(..SCR).map(|s| s.to_vec())
}

pub fn zx_screen(e: &str, d: &[u8]) -> Option<Vec<u8>> {
    let s = match e {
        "tap" => screen_from_blocks(&tap_blocks(d))?,
        "tzx" => screen_from_blocks(&tzx_blocks(d))?,
        "z80" => z80_screen(d)?,
        "sna" => d.get(27..27 + SCR)?.to_vec(),
        "scr" => d.get(..SCR)?.to_vec(),
        _ => return None,
    };
    looks_like_screen(&s).then_some(s)
}

/// Ecranul Spectrum ca BMP cu 16 culori, 256×192.
pub fn scr_to_bmp(s: &[u8]) -> Vec<u8> {
    let (w, h) = (256usize, 192usize);
    let data = w / 2 * h;
    let off = 14 + 40 + 64;
    let mut b = Vec::with_capacity(off + data);
    b.extend_from_slice(b"BM");
    b.extend(((off + data) as u32).to_le_bytes());
    b.extend([0; 4]);
    b.extend((off as u32).to_le_bytes());
    b.extend(40u32.to_le_bytes());
    b.extend((w as i32).to_le_bytes());
    b.extend((h as i32).to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(4u16.to_le_bytes());
    b.extend(0u32.to_le_bytes());
    b.extend((data as u32).to_le_bytes());
    b.extend([0; 16]);
    for c in 0..16u8 {
        let v = if c & 8 != 0 { 0xFF } else { 0xD7 };
        let on = |bit: u8| if c & bit != 0 { v } else { 0 };
        b.extend([on(1), on(2), on(4), 0]); // albastru, roșu, verde în ordinea Spectrum: B=1, R=2, G=4
        let n = b.len();
        b.swap(n - 3, n - 2); // BMP cere albastru, verde, roșu
    }
    for y in (0..h).rev() {
        let row = (y & 0xC0) << 5 | (y & 7) << 8 | (y & 0x38) << 2;
        for x in 0..32 {
            let px = s[row + x];
            let a = s[6144 + (y / 8) * 32 + x];
            let bright = (a >> 3) & 8;
            let (ink, paper) = ((a & 7) | bright, ((a >> 3) & 7) | bright);
            for k in 0..4 {
                let c = |bit: u8| if px & (0x80 >> bit) != 0 { ink } else { paper };
                b.push(c(k * 2) << 4 | c(k * 2 + 1));
            }
        }
    }
    b
}

/// Scrie coperta din ecranul de încărcare în `dir` și întoarce calea ei.
pub fn from_media(t: &Title, dir: &Path, cache: &Path) -> Option<String> {
    if t.section != Section::Spectrum {
        return None;
    }
    let src = media::unpack(Path::new(&t.path), &cache.join(&t.id)).ok()?.into_iter().next()?;
    if src.metadata().ok()?.len() > 4 * 1024 * 1024 {
        return None;
    }
    let s = zx_screen(&media::ext(&src), &std::fs::read(&src).ok()?)?;
    std::fs::create_dir_all(dir).ok()?;
    let out = dir.join(format!("{}.bmp", t.id));
    std::fs::write(&out, scr_to_bmp(&s)).ok()?;
    Some(out.to_string_lossy().into_owned())
}

// ---------- Libretro Thumbnails (numai cu acordul utilizatorului) ----------

const HOST: &str = "https://thumbnails.libretro.com";

fn system_of(s: Section) -> &'static str {
    match s {
        Section::Pc => "DOS",
        Section::Spectrum => "Sinclair - ZX Spectrum",
        Section::Commodore => "Commodore - 64",
    }
}

pub fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn dec(s: &str) -> String {
    let b = s.as_bytes();
    let (mut i, mut out) = (0, vec![]);
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok()).and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).replace("&amp;", "&").replace("&#39;", "'")
}

fn agent() -> &'static ureq::Agent {
    static A: OnceLock<ureq::Agent> = OnceLock::new();
    A.get_or_init(|| ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(60))).user_agent("Retroteca/0.1 (retro launcher; desktop)").build().into())
}

pub fn parse_listing(html: &str) -> Vec<String> {
    html.split("href=\"").skip(1).filter_map(|p| p.split('"').next()).filter(|h| h.ends_with(".png")).map(|h| dec(h.rsplit('/').next().unwrap_or(h))).collect()
}

type Listing = std::sync::Arc<HashMap<String, Vec<String>>>;

pub fn index_names(names_: Vec<String>) -> HashMap<String, Vec<String>> {
    let mut m: HashMap<String, Vec<String>> = HashMap::new();
    for n in names_ {
        let t = names::parse(n.trim_end_matches(".png")).title;
        m.entry(names::group_key(&t)).or_default().push(n);
    }
    m
}

/// Întâi cutia jocului, apoi ecranul de titlu, apoi o captură din joc.
const SETS: &[&str] = &["Named_Boxarts", "Named_Titles", "Named_Snaps"];

fn listing(host: &str, set: &str, s: Section, dir: &Path) -> Option<Listing> {
    static L: OnceLock<Mutex<HashMap<String, Option<Listing>>>> = OnceLock::new();
    let k = format!("{host}|{set}|{}", s.as_str());
    // Zăvorul rămâne ținut în timpul descărcării, ca lista să fie cerută o singură dată.
    let mut g = L.get_or_init(Default::default).lock().ok()?;
    if let Some(v) = g.get(&k) {
        return v.clone();
    }
    let file = dir.join(format!("index-{}-{set}.txt", s.as_str()));
    let fresh = file.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a < Duration::from_secs(30 * 86400));
    let text = if fresh { std::fs::read_to_string(&file).ok() } else { None };
    let list = match text {
        Some(t) => t.lines().map(String::from).collect(),
        None => {
            let url = format!("{host}/{}/{set}/", enc(system_of(s)));
            let html = agent().get(&url).call().ok().and_then(|mut r| r.body_mut().with_config().limit(40 * 1024 * 1024).read_to_string().ok());
            let v = html.map(|h| parse_listing(&h)).unwrap_or_default();
            if !v.is_empty() {
                let _ = std::fs::create_dir_all(dir);
                let _ = std::fs::write(&file, v.join("\n"));
            }
            v
        }
    };
    let r = (!list.is_empty()).then(|| std::sync::Arc::new(index_names(list)));
    g.insert(k, r.clone());
    r
}

/// Caută coperta după numele titlului. Se trimite numai numele imaginii cerute.
/// `Err` = rețeaua nu răspunde, deci merită încercat altă dată.
pub fn fetch(t: &Title, dir: &Path) -> std::result::Result<Option<String>, ()> {
    fetch_from(HOST, t, dir)
}

pub fn fetch_from(host: &str, t: &Title, dir: &Path) -> std::result::Result<Option<String>, ()> {
    for (i, set) in SETS.iter().enumerate() {
        let Some(l) = listing(host, set, t.section, dir) else {
            if i == 0 { return Err(()) } else { continue };
        };
        if let Some(p) = pick(host, set, &l, t, dir) {
            return Ok(Some(p));
        }
    }
    Ok(None)
}

fn pick(host: &str, set: &str, l: &HashMap<String, Vec<String>>, t: &Title, dir: &Path) -> Option<String> {
    let file_title = names::parse(&media::stem(Path::new(&t.path)));
    let c = l.get(&names::group_key(&t.name)).or_else(|| l.get(&names::group_key(&file_title.title)));
    let c = c?;
    // Aceeași ediție (USA, Europe) ca fișierul, dacă există.
    let name = c.iter().max_by_key(|n| {
        let tags = names::parse(n.trim_end_matches(".png")).tags;
        (tags.iter().filter(|x| file_title.tags.contains(x)).count(), std::cmp::Reverse(n.len()))
    })?;
    let url = format!("{host}/{}/{set}/{}", enc(system_of(t.section)), enc(name));
    let data = agent().get(&url).call().ok()?.body_mut().with_config().limit(MAX_IMAGE).read_to_vec().ok()?;
    if !data.starts_with(b"\x89PNG") {
        return None;
    }
    std::fs::create_dir_all(dir).ok()?;
    let out = dir.join(format!("{}.png", t.id));
    std::fs::write(&out, data).ok()?;
    Some(out.to_string_lossy().into_owned())
}

pub fn read(p: &Path) -> Result<Vec<u8>> {
    if !is_image(&media::ext(p)) || p.metadata()?.len() > MAX_IMAGE {
        return err("bad_image", p.display());
    }
    Ok(std::fs::read(p)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Vec<u8> {
        let mut s: Vec<u8> = (0..6144).map(|i| (i * 7 % 251) as u8).collect();
        s.extend((0..768).map(|i| (i % 64) as u8));
        s
    }

    fn block(flag: u8, body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 2) as u16).to_le_bytes().to_vec();
        v.push(flag);
        v.extend_from_slice(body);
        v.push(0);
        v
    }

    #[test]
    fn screen_out_of_tap_and_tzx() {
        let s = screen();
        let mut head = vec![3u8];
        head.extend(b"screen    ");
        head.extend((SCR as u16).to_le_bytes());
        head.extend(16384u16.to_le_bytes());
        head.extend(32768u16.to_le_bytes());
        let (h, b) = (block(0, &head), block(0xFF, &s));
        let tap = [h.clone(), b.clone()].concat();
        assert_eq!(zx_screen("tap", &tap).unwrap(), s);
        let mut tzx = b"ZXTape!\x1a\x01\x14".to_vec();
        tzx.extend([0x32, 4, 0, 1, 0, 1, b'a']);
        for x in [&h, &b] {
            tzx.extend([0x10, 0xE8, 3]);
            tzx.extend_from_slice(x);
        }
        assert_eq!(zx_screen("tzx", &tzx).unwrap(), s);
        assert!(zx_screen("tap", &block(0xFF, &vec![0; SCR])).is_none());
    }

    #[test]
    fn bmp_size_and_palette() {
        let b = scr_to_bmp(&screen());
        assert_eq!(b.len(), 118 + 128 * 192);
        // Culoarea 2 este roșu, culoarea 4 este verde (ordinea BMP: albastru, verde, roșu).
        assert_eq!(&b[54 + 2 * 4..54 + 2 * 4 + 3], &[0, 0, 0xD7]);
        assert_eq!(&b[54 + 4 * 4..54 + 4 * 4 + 3], &[0, 0xD7, 0]);
    }

    #[test]
    fn listing_is_parsed() {
        let l = parse_listing(r#"<a href="../">x</a><a href="Last%20Ninja%2C%20The%20%28USA%29.png">y</a>"#);
        assert_eq!(l, ["Last Ninja, The (USA).png"]);
        assert!(index_names(l).contains_key("last ninja"));
    }
}
