//! Cât un program rulează în fereastra lui: F12 îi fotografiază fereastra, iar gamepadul îi apasă tastele alese de utilizator.
//! Programele care știu singure de joystick nu au nevoie de taste; fără o alegere făcută, gamepadul rămâne numai al lor.

use crate::model::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Direcțiile și numerele butoanelor, ca în ui/gamepad.js → ce fac.
pub type Pad = BTreeMap<String, String>;
/// „*” este alegerea pentru toate jocurile.
pub type Pads = BTreeMap<String, Pad>;

fn file(home: &Path) -> PathBuf {
    home.join("gamepad.json")
}

pub fn all(home: &Path) -> Pads {
    std::fs::read(file(home)).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).map(|v| sane(&v)).unwrap_or_default()
}

/// Numai butoane și taste cunoscute ca nume; restul se lasă deoparte.
pub fn sane(v: &Value) -> Pads {
    let word = |s: &str| s.len() <= 16 && s.bytes().all(|b| b.is_ascii_alphanumeric());
    let one = |m: &Value| -> Pad { m.as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_str().filter(|s| word(s) && word(k))?.to_string()))).take(40).collect() };
    v.as_object().into_iter().flatten().filter(|(id, _)| *id == "*" || crate::shots::good_id(id)).map(|(id, m)| (id.clone(), one(m))).filter(|x| !x.1.is_empty()).collect()
}

pub fn save(home: &Path, p: &Pads) -> Result<()> {
    crate::write_atomic(&file(home), &serde_json::to_vec_pretty(p)?)
}

pub fn set(home: &Path, id: &str, map: &Value) -> Result<Pads> {
    let mut p = all(home);
    p.remove(id);
    p.extend(sane(&serde_json::json!({ id: map })));
    save(home, &p)?;
    Ok(p)
}

/// Codul de scanare al unei taste și dacă este din blocul extins.
#[cfg_attr(not(windows), allow(dead_code))]
fn scan(k: &str) -> Option<(u16, bool)> {
    const ROWS: [(&str, u16); 4] = [("1234567890", 2), ("QWERTYUIOP", 16), ("ASDFGHJKL", 30), ("ZXCVBNM", 44)];
    if let Some(c) = k.strip_prefix("Digit").or_else(|| k.strip_prefix("Key")).filter(|c| c.len() == 1) {
        return ROWS.iter().find_map(|(r, n)| r.find(c).map(|i| (n + i as u16, false)));
    }
    Some(match k {
        "up" | "ArrowUp" => (0x48, true),
        "down" | "ArrowDown" => (0x50, true),
        "left" | "ArrowLeft" => (0x4B, true),
        "right" | "ArrowRight" => (0x4D, true),
        "fire" | "turbo" | "ControlLeft" => (0x1D, false),
        "second" | "AltLeft" => (0x38, false),
        "start" | "Enter" => (0x1C, false),
        "Space" => (0x39, false),
        "Escape" => (1, false),
        "Tab" => (0x0F, false),
        "Backspace" => (0x0E, false),
        "ShiftLeft" => (0x2A, false),
        "Minus" => (0x0C, false),
        "Semicolon" => (0x27, false),
        "Backslash" => (0x2B, false),
        "Comma" => (0x33, false),
        "Period" => (0x34, false),
        "Slash" => (0x35, false),
        _ => return match k.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
            Some(n @ 1..=10) => Some((0x3A + n, false)),
            _ => None,
        },
    })
}

/// Ce taste trebuie ținute acum, după ce este apăsat pe gamepad.
#[cfg_attr(not(windows), allow(dead_code))]
fn wanted(map: &Pad, on: &BTreeSet<String>) -> BTreeSet<(u16, bool)> {
    on.iter().filter_map(|k| scan(map.get(k)?)).collect()
}

/// Pornește paza unui program. `snap` primește captura (PNG) și ora locală.
#[cfg(not(windows))]
pub fn follow(_run: crate::process::Run, _map: Option<Pad>, _snap: impl Fn(&[u8], &str) -> bool + Send + 'static) {}

#[cfg(windows)]
pub fn follow(run: crate::process::Run, map: Option<Pad>, snap: impl Fn(&[u8], &str) -> bool + Send + 'static) {
    use windows_sys::Win32::{System::Diagnostics::Debug::MessageBeep, UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
    std::thread::spawn(move || {
        let (mut pids, mut held, mut before, mut slots, mut f12, mut n) = (vec![], BTreeSet::new(), BTreeSet::new(), [false; 4], true, 0u32);
        while run.active() {
            std::thread::sleep(std::time::Duration::from_millis(8));
            if run.get().phase != "running" {
                continue;
            }
            if n % 60 == 0 {
                pids = run.pids();
            }
            // Un loc gol se întreabă rar: răspunsul lui întârzie.
            let buttons = pressed(&mut slots, n % 250 == 0);
            n = n.wrapping_add(1);
            // SAFETY: apeluri fără memorie împărțită; fereastra poate dispărea oricând, iar atunci apelurile întorc zero.
            let (front, mine) = unsafe {
                let (h, mut who) = (GetForegroundWindow(), 0);
                GetWindowThreadProcessId(h, &mut who);
                (h, pids.contains(&who))
            };
            let want = match &map {
                Some(m) if mine => wanted(m, &buttons),
                _ => BTreeSet::new(),
            };
            for k in held.difference(&want) {
                send(*k, false);
            }
            for k in want.difference(&held) {
                send(*k, true);
            }
            held = want;
            let down = unsafe { GetAsyncKeyState(VK_F12 as i32) } < 0;
            let click = buttons.iter().any(|b| !before.contains(b) && map.as_ref().and_then(|m| m.get(b)).map_or(b == "11", |v| v == "shot"));
            if mine && ((down && !f12) || click) {
                let ok = photo(front).is_some_and(|(png, at)| snap(&png, &at));
                if ok {
                    run.shot();
                }
                unsafe { MessageBeep(if ok { MB_OK } else { MB_ICONHAND }) };
            }
            (f12, before) = (down, buttons);
        }
        for k in held {
            send(k, false);
        }
    });
}

#[cfg(windows)]
fn pressed(slots: &mut [bool; 4], look: bool) -> BTreeSet<String> {
    use windows_sys::Win32::UI::Input::XboxController::*;
    const BITS: [(u16, &str); 14] = [(0x1, "up"), (0x2, "down"), (0x4, "left"), (0x8, "right"), (0x1000, "0"), (0x2000, "1"), (0x4000, "2"), (0x8000, "3"), (0x100, "4"), (0x200, "5"), (0x20, "8"), (0x10, "9"), (0x40, "10"), (0x80, "11")];
    const DEAD: i16 = 16000;
    let mut on = BTreeSet::new();
    for (i, here) in slots.iter_mut().enumerate() {
        if !*here && !look {
            continue;
        }
        // SAFETY: structura este a noastră și are forma cerută.
        let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
        *here = unsafe { XInputGetState(i as u32, &mut s) } == 0;
        if !*here {
            continue;
        }
        let g = s.Gamepad;
        let mut put = |k: &str, v: bool| {
            if v {
                on.insert(k.to_string());
            }
        };
        for (b, k) in BITS {
            put(k, g.wButtons & b != 0);
        }
        put("6", g.bLeftTrigger > 120);
        put("7", g.bRightTrigger > 120);
        put("left", g.sThumbLX < -DEAD);
        put("right", g.sThumbLX > DEAD);
        put("up", g.sThumbLY > DEAD);
        put("down", g.sThumbLY < -DEAD);
    }
    on
}

#[cfg(windows)]
fn send((code, ext): (u16, bool), on: bool) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let flags = KEYEVENTF_SCANCODE | if ext { KEYEVENTF_EXTENDEDKEY } else { 0 } | if on { 0 } else { KEYEVENTF_KEYUP };
    let i = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: 0, wScan: code, dwFlags: flags, time: 0, dwExtraInfo: 0 } } };
    // SAFETY: o singură intrare, cu dimensiunea ei.
    unsafe { SendInput(1, &i, std::mem::size_of::<INPUT>() as i32) };
}

/// Fotografia unei ferestre, așa cum se vede pe ecran, și ora locală. O imagine de o singură culoare nu este o captură.
#[cfg(windows)]
pub(crate) fn photo(h: windows_sys::Win32::Foundation::HWND) -> Option<(Vec<u8>, String)> {
    use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::SystemInformation::GetLocalTime, UI::WindowsAndMessaging::GetClientRect};
    // SAFETY: obiectele GDI sunt făcute și eliberate aici; tamponul are exact mărimea cerută.
    let (w, hh, px, t) = unsafe {
        let (mut r, mut p): (RECT, POINT) = std::mem::zeroed();
        if GetClientRect(h, &mut r) == 0 || ClientToScreen(h, &mut p) == 0 {
            return None;
        }
        let (w, hh) = (r.right, r.bottom);
        if !(64..=8192).contains(&w) || !(64..=8192).contains(&hh) {
            return None;
        }
        let screen = GetDC(std::ptr::null_mut());
        let (dc, bmp) = (CreateCompatibleDC(screen), CreateCompatibleBitmap(screen, w, hh));
        let old = SelectObject(dc, bmp);
        let ok = BitBlt(dc, 0, 0, w, hh, screen, p.x, p.y, SRCCOPY | CAPTUREBLT);
        SelectObject(dc, old);
        let mut px = vec![0u8; (w * hh * 4) as usize];
        let mut b: BITMAPINFO = std::mem::zeroed();
        b.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -hh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..b.bmiHeader };
        let lines = GetDIBits(dc, bmp, 0, hh as u32, px.as_mut_ptr().cast(), &mut b, DIB_RGB_COLORS);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(std::ptr::null_mut(), screen);
        if ok == 0 || lines != hh {
            return None;
        }
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        (w as u32, hh as u32, px, t)
    };
    let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
    if rgb.chunks_exact(3).all(|p| p == &rgb[..3]) {
        return None;
    }
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, w, hh);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().ok()?.write_image_data(&rgb).ok()?;
    Some((out, format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn buttons_become_keys() {
        for (k, code) in [("KeyQ", 16), ("KeyL", 38), ("KeyM", 50), ("Digit1", 2), ("Digit0", 11), ("F10", 0x44), ("Space", 0x39), ("fire", 0x1D)] {
            assert_eq!(scan(k), Some((code, false)), "{k}");
        }
        assert_eq!(scan("ArrowLeft"), Some((0x4B, true)));
        assert!(["menu", "shot", "F13", "Key", ""].iter().all(|k| scan(k).is_none()));
        // Două butoane pe aceeași tastă: ea rămâne apăsată cât este apăsat vreunul.
        let m: Pad = [("0", "Space"), ("7", "Space"), ("up", "ArrowUp"), ("8", "")].map(|(a, b)| (a.into(), b.into())).into();
        let on = |k: &[&str]| wanted(&m, &k.iter().map(|s| s.to_string()).collect());
        assert_eq!(on(&["0", "7"]).len(), 1);
        assert_eq!(on(&["0", "up", "8", "3"]).len(), 2);
    }

    #[test]
    fn choices_are_kept_per_title() {
        let t = tempfile::tempdir().unwrap();
        set(t.path(), "*", &json!({"0": "fire"})).unwrap();
        set(t.path(), "00ff", &json!({"0": "Space", "1": "a b", "2": 7})).unwrap();
        set(t.path(), "../x", &json!({"0": "Space"})).unwrap();
        let p = all(t.path());
        assert_eq!(p.keys().collect::<Vec<_>>(), ["*", "00ff"]);
        assert_eq!(p["00ff"], [("0".to_string(), "Space".to_string())].into());
        set(t.path(), "00ff", &Value::Null).unwrap();
        assert_eq!(all(t.path()).len(), 1);
    }

    /// Se cere anume: RETROTECA_PROBA_FER=programul, RETROTECA_PROBA_PNG=unde se scrie poza.
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn a_window_is_photographed_as_seen() {
        use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
        unsafe extern "system" fn look(h: HWND, p: LPARAM) -> i32 {
            let (out, mut who) = (unsafe { &mut *(p as *mut (u32, HWND)) }, 0);
            unsafe { GetWindowThreadProcessId(h, &mut who) };
            if who != out.0 || unsafe { IsWindowVisible(h) } == 0 {
                return 1;
            }
            out.1 = h;
            0
        }
        let mut c = std::process::Command::new(std::env::var("RETROTECA_PROBA_FER").unwrap()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let mut out: (u32, HWND) = (c.id(), std::ptr::null_mut());
        unsafe { EnumWindows(Some(look), &mut out as *mut _ as LPARAM) };
        let p = photo(out.1);
        let _ = (c.kill(), c.wait());
        let (png, at) = p.expect("fereastra are imagine");
        assert!(crate::shots::is_png(&png) && at.len() == 19, "{at}");
        std::fs::write(std::env::var("RETROTECA_PROBA_PNG").unwrap(), png).unwrap();
    }
}
