//! Calculatorul gazdă: discul pus în unitate, programele pornite de alt program, pregătirea Wine.

#[cfg(windows)]
use crate::media;
use crate::{iso::Iso, model::*, process::quiet};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Un CD de care are nevoie titlul cât rulează.
#[derive(Debug, Clone)]
pub struct Disc {
    pub image: PathBuf,
    /// Unde se copiază conținutul, dacă sistemul nu poate deschide singur imaginea.
    pub dir: PathBuf,
}

/// Discul pus în unitate. Iese singur când dispare valoarea, chiar dacă aplicația se închide brusc.
#[derive(Debug)]
pub struct Tray {
    pub root: PathBuf,
    /// Cât mânerul este deschis, Windows ține imaginea în unitate.
    #[cfg_attr(not(windows), allow(dead_code))]
    handle: usize,
}

impl Drop for Tray {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.handle != 0 {
            // SAFETY: mânerul a fost deschis de `attach` și nu este folosit în altă parte.
            unsafe { windows_sys::Win32::Foundation::CloseHandle(self.handle as _) };
        }
    }
}

/// Deschide un ISO ca unitate CD adevărată. Nu cere drepturi de administrator.
#[cfg(windows)]
fn attach(image: &Path) -> Option<Tray> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::{FileSystem::*, Vhd::*};
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let path = wide(image.as_os_str());
    let kind = VIRTUAL_STORAGE_TYPE { DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_ISO, VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT };
    // SAFETY: șirurile se termină în zero, iar mărimile date sunt cele reale.
    unsafe {
        let mut h = std::ptr::null_mut();
        if OpenVirtualDisk(&kind, path.as_ptr(), VIRTUAL_DISK_ACCESS_ATTACH_RO | VIRTUAL_DISK_ACCESS_GET_INFO | VIRTUAL_DISK_ACCESS_DETACH, OPEN_VIRTUAL_DISK_FLAG_NONE, std::ptr::null(), &mut h) != 0 {
            return None;
        }
        let tray = Tray { root: PathBuf::new(), handle: h as usize };
        // Un disc pus deja de utilizator dă eroare aici, dar are și el o cale.
        AttachVirtualDisk(h, std::ptr::null_mut(), ATTACH_VIRTUAL_DISK_FLAG_READ_ONLY, 0, std::ptr::null(), std::ptr::null());
        let (mut b, mut n) = ([0u16; 260], 520u32);
        if GetVirtualDiskPhysicalPath(h, &mut n, b.as_mut_ptr()) != 0 {
            return None;
        }
        let text = |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        // „\\.\CDROM1” este „\Device\CdRom1”.
        let num: String = text(&b).chars().filter(char::is_ascii_digit).collect();
        let want = format!("\\device\\cdrom{num}");
        for _ in 0..50 {
            for l in b'D'..=b'Z' {
                let mut t = [0u16; 260];
                let name = [l as u16, b':' as u16, 0];
                let root = PathBuf::from(format!("{}:\\", l as char));
                if QueryDosDeviceW(name.as_ptr(), t.as_mut_ptr(), 260) != 0 && text(&t).to_lowercase() == want && std::fs::read_dir(&root).is_ok() {
                    let mut tray = tray;
                    tray.root = root;
                    return Some(tray);
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        None
    }
}

pub fn insert(d: &Disc) -> Result<Tray> {
    if d.image.is_dir() {
        return Ok(Tray { root: d.image.clone(), handle: 0 });
    }
    #[cfg(windows)]
    if media::ext(&d.image) == "iso" {
        if let Some(t) = attach(&d.image) {
            return Ok(t);
        }
    }
    Iso::open(&d.image)?.copy_out(&d.dir)?;
    Ok(Tray { root: d.dir.clone(), handle: 0 })
}

/// Programele pornite de un program, chiar dacă el s-a închis între timp.
#[derive(Default)]
pub struct Family {
    pids: HashSet<u32>,
    /// Numai programele din acest dosar contează. Fără el, contează toate.
    root: Option<String>,
}

/// Rămân deschise după un instalator, dar nu fac parte din el.
#[cfg(windows)]
const OTHERS: &[&str] = &["explorer.exe", "msedge.exe", "chrome.exe", "firefox.exe", "iexplore.exe", "opera.exe", "brave.exe", "notepad.exe", "wordpad.exe", "write.exe", "hh.exe", "conhost.exe", "winhlp32.exe"];

impl Family {
    pub fn new(pid: u32, root: Option<&Path>) -> Self {
        Family { pids: HashSet::from([pid]), root: root.map(|r| r.to_string_lossy().to_lowercase().replace('/', "\\")) }
    }

    /// Programele din familie care încă rulează, în afara celui dintâi.
    #[cfg(windows)]
    pub fn alive(&mut self, first: u32) -> Vec<u32> {
        use windows_sys::Win32::{Foundation::{CloseHandle, INVALID_HANDLE_VALUE}, System::{Diagnostics::ToolHelp::*, Threading::*}};
        let mut all = vec![];
        // SAFETY: structura are dimensiunea cerută, iar mânerele sunt închise aici.
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE {
                return vec![];
            }
            let mut e: PROCESSENTRY32W = std::mem::zeroed();
            e.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snap, &mut e);
            while ok != 0 {
                let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
                all.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()));
                ok = Process32NextW(snap, &mut e);
            }
            CloseHandle(snap);
        }
        // Nepoții apar după părinți, deci se repetă până nu mai apare nimic nou.
        loop {
            let n = self.pids.len();
            for (pid, parent, _) in &all {
                if self.pids.contains(parent) && *pid != *parent {
                    self.pids.insert(*pid);
                }
            }
            if self.pids.len() == n {
                break;
            }
        }
        let path = |pid: u32| unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return None;
            }
            let (mut b, mut n) = ([0u16; 1024], 1024u32);
            let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n);
            CloseHandle(h);
            (ok != 0).then(|| String::from_utf16_lossy(&b[..n as usize]).to_lowercase())
        };
        all.iter()
            .filter(|(pid, _, name)| *pid != first && self.pids.contains(pid) && !OTHERS.contains(&name.as_str()))
            .filter(|(pid, ..)| self.root.as_ref().is_none_or(|r| path(*pid).is_some_and(|p| p.starts_with(r.as_str()))))
            .map(|x| x.0)
            .collect()
    }

    #[cfg(not(windows))]
    pub fn alive(&mut self, _first: u32) -> Vec<u32> {
        let _ = (&self.pids, &self.root);
        vec![]
    }
}

/// Ferestrele unui program, fără cele ajutătoare, de câțiva pixeli. Cu `hidden`, și cele încă ascunse.
#[cfg(windows)]
fn windows_of(pid: u32, hidden: bool) -> Vec<windows_sys::Win32::Foundation::HWND> {
    use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
    unsafe extern "system" fn each(h: HWND, p: LPARAM) -> i32 {
        // SAFETY: `p` este tripletul de mai jos, viu cât durează enumerarea.
        let (pid, hidden, v) = unsafe { &mut *(p as *mut (u32, bool, Vec<HWND>)) };
        let mut who = 0;
        unsafe { GetWindowThreadProcessId(h, &mut who) };
        if who == *pid && (*hidden || unsafe { IsWindowVisible(h) } != 0) && unsafe { GetWindow(h, GW_OWNER) }.is_null() {
            let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            unsafe { GetWindowRect(h, &mut r) };
            if r.right - r.left > 64 {
                v.push(h);
            }
        }
        1
    }
    let mut found = (pid, hidden, Vec::<HWND>::new());
    // SAFETY: tripletul trăiește până la sfârșitul enumerării.
    unsafe { EnumWindows(Some(each), &mut found as *mut _ as LPARAM) };
    found.2
}

/// Paza ferestrei unei mașini care își scrie numele și viteza în titlu: rămâne mereu numele jocului.
/// Cu `hide`, fereastra nu se vede cât se pregătește jocul, iar după `lift` apare direct el.
///
/// Alt+F4 închide jocul și la mașinile care nu țin seama de el: al doilea semn spune că a fost apăsat.
pub struct Mask(std::sync::Arc<std::sync::atomic::AtomicU8>, std::sync::Arc<std::sync::atomic::AtomicBool>);

#[cfg(windows)]
const HIDE: u8 = 0;
const SHOW: u8 = 1;
const END: u8 = 2;

impl Mask {
    #[cfg(windows)]
    pub fn new(pid: u32, title: String, full: bool, hide: bool) -> Self {
        use std::sync::atomic::Ordering::Relaxed;
        use windows_sys::Win32::{Foundation::HWND, UI::Accessibility::*, UI::Input::KeyboardAndMouse::*, UI::WindowsAndMessaging::*};
        // Anunțurile sistemului doar trezesc firul; treaba se face în buclă.
        unsafe extern "system" fn wake(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {}
        let phase = std::sync::Arc::new(std::sync::atomic::AtomicU8::new(if hide { HIDE } else { SHOW }));
        let p = phase.clone();
        let out = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let quit = out.clone();
        std::thread::spawn(move || {
            let (mut all, mut shown, mut n, mut back, mut since) = (Vec::<HWND>::new(), false, 0u32, None::<Black>, None::<std::time::Instant>);
            // SAFETY: cârligul este scos la sfârșit, pe același fir.
            let hook = unsafe { SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_NAMECHANGE, std::ptr::null_mut(), Some(wake), pid, 0, WINEVENT_OUTOFCONTEXT) };
            loop {
                let now = p.load(Relaxed);
                if now == END {
                    break;
                }
                n += 1;
                // SAFETY: funcții fără efecte, citesc numai tastatura și fereastra din față.
                if now == SHOW && unsafe { GetAsyncKeyState(VK_MENU as i32) < 0 && GetAsyncKeyState(VK_F4 as i32) < 0 && all.contains(&GetForegroundWindow()) } {
                    quit.store(true, Relaxed);
                }
                if now == HIDE || n < 300 || n % 32 == 0 {
                    for h in windows_of(pid, now == HIDE) {
                        if !all.contains(&h) {
                            all.push(h);
                            if now == HIDE {
                                // Transparentă încă dinainte să apară.
                                // SAFETY: mânerul vine din enumerare.
                                unsafe {
                                    SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) | WS_EX_LAYERED as isize);
                                    SetLayeredWindowAttributes(h, 0, 0, LWA_ALPHA);
                                }
                            }
                        }
                    }
                }
                for &h in &all {
                    // SAFETY: pentru o fereastră dispărută apelurile nu fac nimic.
                    unsafe {
                        if now == HIDE {
                            if IsWindowVisible(h) != 0 {
                                ShowWindow(h, SW_HIDE);
                            }
                            continue;
                        }
                        dress_one(h, &title, full);
                        if !hide {
                            continue;
                        }
                        if full {
                            fit(h);
                        }
                        // Puțin timp, tot transparentă, ca mașina să-și potrivească imaginea.
                        match since {
                            None => {
                                ShowWindow(h, SW_SHOW);
                            }
                            Some(t) if !shown && t.elapsed().as_millis() > 200 => {
                                SetWindowLongPtrW(h, GWL_EXSTYLE, GetWindowLongPtrW(h, GWL_EXSTYLE) & !(WS_EX_LAYERED as isize));
                                SetForegroundWindow(h);
                            }
                            _ => {}
                        }
                    }
                }
                if hide && now == SHOW {
                    let t = *since.get_or_insert_with(std::time::Instant::now);
                    shown |= t.elapsed().as_millis() > 200;
                    if let (true, true, Some(&h)) = (full, shown, all.first()) {
                        back.get_or_insert_with(|| Black::new(h)).follow(h);
                    }
                }
                // SAFETY: coada de mesaje este a acestui fir.
                unsafe {
                    MsgWaitForMultipleObjects(0, std::ptr::null(), 0, 10, QS_ALLINPUT);
                    let mut m: MSG = std::mem::zeroed();
                    while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                        DispatchMessageW(&m);
                    }
                }
            }
            if !hook.is_null() {
                // SAFETY: cârligul de mai sus.
                unsafe { UnhookWinEvent(hook) };
            }
        });
        Mask(phase, out)
    }

    #[cfg(not(windows))]
    pub fn new(_pid: u32, _title: String, _full: bool, _hide: bool) -> Self {
        Mask(Default::default(), Default::default())
    }

    /// Utilizatorul a apăsat Alt+F4 în joc.
    pub fn leaving(&self) -> bool {
        self.1.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn lift(&self) {
        self.0.store(SHOW, std::sync::atomic::Ordering::Relaxed);
    }
}

impl Drop for Mask {
    fn drop(&mut self) {
        self.0.store(END, std::sync::atomic::Ordering::Relaxed);
    }
}

/// O mașină care ține la forma imaginii își mărește singură fereastra peste marginea ecranului.
/// Imaginea se aduce la cea mai mare mărime care încape, pe mijloc.
#[cfg(windows)]
unsafe fn fit(h: windows_sys::Win32::Foundation::HWND) {
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
    // SAFETY: mânerul poate să nu mai fie valabil; funcțiile îl refuză atunci, fără alt efect.
    unsafe {
        let (mut m, mut r): (MONITORINFO, RECT) = (std::mem::zeroed(), std::mem::zeroed());
        m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if IsIconic(h) != 0 || GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) == 0 {
            return;
        }
        let s = m.rcMonitor;
        let (x, y, w, t) = fitted((r.right - r.left, r.bottom - r.top), (s.right - s.left, s.bottom - s.top));
        let (x, y) = (s.left + x, s.top + y);
        if [x - r.left, y - r.top, w - (r.right - r.left), t - (r.bottom - r.top)].iter().any(|d| d.abs() > 2) {
            SetWindowPos(h, std::ptr::null_mut(), x, y, w, t, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

/// Locul și mărimea unei imagini pe un ecran, cu forma păstrată.
#[cfg(windows)]
fn fitted((w, h): (i32, i32), (sw, sh): (i32, i32)) -> (i32, i32, i32, i32) {
    let k = (sw as f64 / w.max(1) as f64).min(sh as f64 / h.max(1) as f64);
    let (w, h) = ((w as f64 * k).round() as i32, (h as f64 * k).round() as i32);
    ((sw - w) / 2, (sh - h) / 2, w, h)
}

/// Restul ecranului, negru, în spatele unui joc pe tot ecranul a cărui imagine are altă formă.
#[cfg(windows)]
struct Black(windows_sys::Win32::Foundation::HWND, bool);

#[cfg(windows)]
impl Black {
    fn new(game: windows_sys::Win32::Foundation::HWND) -> Self {
        use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*};
        // Un clic pe margine nu ia tastatura de la joc.
        unsafe extern "system" fn act(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
            if m == WM_MOUSEACTIVATE { MA_NOACTIVATE as LRESULT } else { unsafe { DefWindowProcW(h, m, w, l) } }
        }
        let name: Vec<u16> = "RetrotecaNegru\0".encode_utf16().collect();
        // SAFETY: clasa și fereastra aparțin acestui fir; șirurile se termină cu zero.
        unsafe {
            let mut c: WNDCLASSW = std::mem::zeroed();
            c.lpfnWndProc = Some(act);
            (c.hbrBackground, c.lpszClassName) = (GetStockObject(BLACK_BRUSH), name.as_ptr());
            RegisterClassW(&c);
            let mut m: MONITORINFO = std::mem::zeroed();
            m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(game, MONITOR_DEFAULTTONEAREST), &mut m);
            let r = m.rcMonitor;
            Black(CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, name.as_ptr(), std::ptr::null(), WS_POPUP, r.left, r.top, r.right - r.left, r.bottom - r.top, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null()), false)
        }
    }

    /// Cât jocul are tastatura, el și fundalul stau peste bara de activități. Când utilizatorul
    /// trece la altă fereastră, amândouă coboară în spatele ei.
    fn follow(&mut self, game: windows_sys::Win32::Foundation::HWND) {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        const STAY: u32 = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        // SAFETY: mânere de ferestre; cele dispărute sunt refuzate fără efect.
        unsafe {
            let front = GetForegroundWindow();
            let (on, seen) = (front == game, IsWindowVisible(game) != 0 && IsIconic(game) == 0);
            if !seen {
                ShowWindow(self.0, SW_HIDE);
                self.1 = false;
                return;
            }
            if on != self.1 || IsWindowVisible(self.0) == 0 {
                if on {
                    SetWindowPos(self.0, HWND_TOPMOST, 0, 0, 0, 0, STAY | SWP_SHOWWINDOW);
                    SetWindowPos(game, HWND_TOPMOST, 0, 0, 0, 0, STAY);
                } else {
                    SetWindowPos(game, front, 0, 0, 0, 0, STAY);
                    SetWindowPos(self.0, game, 0, 0, 0, 0, STAY | SWP_SHOWWINDOW);
                }
                self.1 = on;
            }
        }
    }
}

#[cfg(windows)]
impl Drop for Black {
    fn drop(&mut self) {
        // SAFETY: fereastra a fost făcută pe același fir.
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0) };
    }
}

/// Fereastra unei mașini emulate primește numele jocului, iconița Retroteca și, dacă se cere, tot
/// ecranul, fără rame.
#[cfg(windows)]
unsafe fn dress_one(h: windows_sys::Win32::Foundation::HWND, title: &str, full: bool) {
    use windows_sys::Win32::{Graphics::Gdi::*, UI::Shell::ExtractIconExW, UI::WindowsAndMessaging::*};
    static ICON: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let icon = *ICON.get_or_init(|| {
        let exe: Vec<u16> = std::env::current_exe().unwrap_or_default().to_string_lossy().encode_utf16().chain([0]).collect();
        let mut i: HICON = std::ptr::null_mut();
        // SAFETY: calea se termină cu zero; iconița trăiește cât aplicația.
        unsafe { ExtractIconExW(exe.as_ptr(), 0, &mut i, std::ptr::null_mut(), 1) };
        i as usize
    });
    let want: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: mânerul poate să nu mai fie valabil; funcțiile îl refuză atunci, fără alt efect.
    unsafe {
        let mut b = [0u16; 512];
        let n = GetWindowTextW(h, b.as_mut_ptr(), b.len() as i32).max(0) as usize;
        if b[..n] != want[..want.len() - 1] {
            SetWindowTextW(h, want.as_ptr());
            if icon != 0 {
                for big in [ICON_SMALL, ICON_BIG] {
                    SendMessageTimeoutW(h, WM_SETICON, big as usize, icon as isize, SMTO_ABORTIFHUNG, 200, std::ptr::null_mut());
                }
            }
        }
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32;
        if full && style & WS_CAPTION == WS_CAPTION {
            SetWindowLongPtrW(h, GWL_STYLE, ((style & !(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX)) | WS_POPUP) as isize);
            let mut m: MONITORINFO = std::mem::zeroed();
            m.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m);
            let r = m.rcMonitor;
            SetWindowPos(h, HWND_TOP, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_SHOWWINDOW);
            SetForegroundWindow(h);
        }
    }
}

/// Ferestrele de eroare ale Windows-ului (bibliotecă lipsă, program căzut) nu apar pentru
/// programele pornite de noi: mesajul îl dă Retroteca. Copiii moștenesc reglajul.
pub fn quiet_errors() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::*;
        // SAFETY: schimbă numai un reglaj al procesului.
        unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX) };
    }
}

/// Un program pornit cu drepturi de administrator, după întrebarea obișnuită a Windows-ului.
#[cfg(windows)]
#[derive(Debug)]
pub struct Elevated {
    handle: usize,
    pub pid: u32,
}

#[cfg(windows)]
impl Elevated {
    pub fn start(program: &Path, args: &[String], cwd: &Path) -> Result<Elevated> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::{System::Threading::GetProcessId, UI::Shell::*};
        let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
        let quoted: Vec<String> = args.iter().map(|a| if a.contains(' ') && !a.contains('"') { format!("\"{a}\"") } else { a.clone() }).collect();
        let (verb, file, par, dir) = (wide("runas".as_ref()), wide(program.as_os_str()), wide(quoted.join(" ").as_ref()), wide(cwd.as_os_str()));
        // SAFETY: șirurile trăiesc până după apel, iar structura are dimensiunea cerută.
        unsafe {
            let mut i: SHELLEXECUTEINFOW = std::mem::zeroed();
            i.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
            i.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
            (i.lpVerb, i.lpFile, i.lpParameters, i.lpDirectory, i.nShow) = (verb.as_ptr(), file.as_ptr(), par.as_ptr(), dir.as_ptr(), 1);
            if ShellExecuteExW(&mut i) == 0 || i.hProcess.is_null() {
                let e = std::io::Error::last_os_error();
                // 1223: utilizatorul a răspuns „Nu”.
                return err(if e.raw_os_error() == Some(1223) { "needs_admin" } else { "start_failed" }, format!("{}: {e}", program.display()));
            }
            Ok(Elevated { handle: i.hProcess as usize, pid: GetProcessId(i.hProcess) })
        }
    }

    /// Codul de ieșire, dacă s-a încheiat.
    pub fn exited(&self) -> Option<i32> {
        use windows_sys::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::*};
        // SAFETY: mânerul este al nostru și deschis.
        unsafe {
            let mut c = 0;
            (WaitForSingleObject(self.handle as _, 0) == WAIT_OBJECT_0 && GetExitCodeProcess(self.handle as _, &mut c) != 0).then_some(c as i32)
        }
    }
}

#[cfg(windows)]
impl Drop for Elevated {
    fn drop(&mut self) {
        // SAFETY: mânerul este al nostru și se închide o singură dată.
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.handle as _) };
    }
}

/// Închide programele rămase dintr-o familie.
pub fn end(pids: &[u32]) {
    #[cfg(windows)]
    for pid in pids {
        use windows_sys::Win32::{Foundation::CloseHandle, System::Threading::*};
        // SAFETY: mânerul este verificat și închis aici.
        unsafe {
            let h = OpenProcess(PROCESS_TERMINATE, 0, *pid);
            if !h.is_null() {
                TerminateProcess(h, 1);
                CloseHandle(h);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = pids;
}

/// `wineserver` așteaptă sau oprește toate programele unui Windows din Wine.
pub fn wineserver(wine: &Path) -> PathBuf {
    let p = wine.with_file_name("wineserver");
    if p.is_file() { p } else { "wineserver".into() }
}

/// Prima pornire a unui prefix Wine: versiunea de Windows și unitatea D: ca CD.
pub fn wine_ready(wine: &Path, env: &[(String, String)], os: &str) -> Result<()> {
    let Some(prefix) = env.iter().find(|(k, _)| k == "WINEPREFIX").map(|(_, v)| PathBuf::from(v)) else { return Ok(()) };
    let mark = prefix.join("retroteca.ok");
    if mark.is_file() {
        return Ok(());
    }
    let run = |a: &[&str]| quiet(Command::new(wine).args(a).envs(env.iter().cloned())).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    let st = run(&["wineboot", "-u"]).map_err(|e| Error { code: "start_failed".into(), detail: e.to_string() })?;
    if !st.success() {
        return err("start_failed", "wineboot");
    }
    let _ = run(&["winecfg", "-v", os]);
    let _ = run(&["reg", "add", "HKLM\\Software\\Wine\\Drives", "/v", "d:", "/d", "cdrom", "/f"]);
    std::fs::write(mark, os)?;
    Ok(())
}

/// Discul devine unitatea D: din Wine.
pub fn wine_disc(env: &[(String, String)], root: &Path) -> Result<()> {
    let Some(prefix) = env.iter().find(|(k, _)| k == "WINEPREFIX").map(|(_, v)| PathBuf::from(v)) else { return Ok(()) };
    let d = prefix.join("dosdevices").join("d:");
    #[cfg(unix)]
    {
        let _ = std::fs::remove_file(&d);
        std::os::unix::fs::symlink(root, &d)?;
    }
    #[cfg(not(unix))]
    let _ = (d, root);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpacks_raw_discs() {
        let t = tempfile::tempdir().unwrap();
        let iso = crate::iso::tests::image(&[("SETUP.EXE", b"MZ123"), ("DATE.BIN", &[7u8; 5000])]);
        let raw: Vec<u8> = iso.chunks(2048).flat_map(|s| [vec![0; 16], s.to_vec(), vec![0; 288]].concat()).collect();
        std::fs::write(t.path().join("joc.bin"), raw).unwrap();
        let cue = t.path().join("joc.cue");
        std::fs::write(&cue, "FILE \"joc.bin\" BINARY\n  TRACK 01 MODE1/2352\n").unwrap();
        let tray = insert(&Disc { image: cue, dir: t.path().join("cd") }).unwrap();
        assert_eq!(std::fs::read(tray.root.join("DATE.BIN")).unwrap(), [7u8; 5000]);
        assert_eq!(std::fs::read(tray.root.join("SETUP.EXE")).unwrap(), b"MZ123");
    }

    #[cfg(windows)]
    #[test]
    fn pictures_fit_the_screen() {
        assert_eq!(fitted((2560, 2048), (2560, 1440)), (380, 0, 1800, 1440));
        assert_eq!(fitted((2560, 1440), (2560, 1440)), (0, 0, 2560, 1440));
        assert_eq!(fitted((1000, 800), (1080, 1920)), (0, 528, 1080, 864));
    }

    #[cfg(windows)]
    #[test]
    fn follows_grandchildren() {
        use std::os::windows::process::CommandExt;
        // Primul program iese imediat; al doilea, pornit de el, rămâne.
        let mut c = Command::new("cmd.exe").raw_arg("/c start /b ping -n 4 127.0.0.1 >nul").creation_flags(0x0800_0000).spawn().unwrap();
        let (pid, mut f) = (c.id(), Family::new(c.id(), None));
        c.wait().unwrap();
        let v = f.alive(pid);
        assert!(!v.is_empty());
        assert!(Family::new(pid, Some(Path::new("C:\\alt dosar"))).alive(pid).is_empty());
        end(&v);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(f.alive(pid).is_empty());
    }
}

#[cfg(all(test, windows))]
mod window_tests {
    /// Deschide o fereastră adevărată pentru o clipă: `cargo test -p retroteca-core dress -- --ignored`.
    #[test]
    #[ignore]
    fn dress_takes_over_a_window() {
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        let mut c = std::process::Command::new("C:/Windows/System32/charmap.exe").spawn().unwrap();
        let name: Vec<u16> = "Jocul meu".encode_utf16().chain([0]).collect();
        let _m = super::Mask::new(c.id(), "Jocul meu".into(), true, false);
        let mut ok = false;
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            // SAFETY: numele se termină cu zero; un mâner nul este verificat.
            unsafe {
                let h = FindWindowW(std::ptr::null(), name.as_ptr());
                if !h.is_null() {
                    let mut r = std::mem::zeroed();
                    GetWindowRect(h, &mut r);
                    ok = GetWindowLongPtrW(h, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION && r.right - r.left == GetSystemMetrics(SM_CXSCREEN);
                    break;
                }
            }
        }
        c.kill().unwrap();
        assert!(ok);
    }
}
