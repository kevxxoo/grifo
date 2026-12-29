//! Integración con Windows: icono de bandeja con menú y velocidad en vivo, inicio con Windows
//! (clave Run de HKCU), tema y acento del sistema, abrir carpetas.
use crate::backend::quiet;
#[cfg(windows)]
use crate::core::{core, EXIT_REQ};
#[cfg(windows)]
use crate::core::SHOW_REQ;
use std::process::Command;
#[cfg(windows)]
use std::sync::atomic::Ordering;

fn reg(args: &[&str]) -> Option<String> {
    let mut c = Command::new("reg");
    c.args(args);
    quiet(&mut c);
    let o = c.output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).to_string())
}
const RUN_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";

fn schtasks(args: &[&str]) -> bool {
    let mut c = Command::new("schtasks");
    c.args(args);
    quiet(&mut c);
    c.output().map(|o| o.status.success()).unwrap_or(false)
}
/// Tarea de inicio elevada: Grifo arranca en bandeja ya como administrador,
/// sin UAC en cada inicio de sesión. La crea el propio usuario (cuenta
/// administradora) con privilegios máximos; si Windows no deja, se cae a
/// la clave Run de siempre y el manifiesto pedirá el UAC al abrir.
pub fn set_autostart_task(exe: &std::path::Path) -> bool {
    if !cfg!(windows) { return false; }
    let tr = format!("\"{}\" --tray", exe.to_string_lossy());
    schtasks(&["/Create", "/TN", "Grifo", "/SC", "ONLOGON", "/RL", "HIGHEST", "/TR", &tr, "/F"])
}
pub fn autostart_task_exists() -> bool {
    cfg!(windows) && schtasks(&["/Query", "/TN", "Grifo"])
}
/// Activa o quita "Abrir Grifo al iniciar Windows". Devuelve si quedó como se pidió.
pub fn set_autostart(on: bool) -> bool {
    if !cfg!(windows) { return true; }
    if on {
        let Ok(exe) = std::env::current_exe() else { return false };
        if set_autostart_task(&exe) {
            let _ = reg(&["delete", RUN_KEY, "/v", "Grifo", "/f"]);
            return true;
        }
        let val = format!("\"{}\" --tray", exe.to_string_lossy());
        reg(&["add", RUN_KEY, "/v", "Grifo", "/t", "REG_SZ", "/d", &val, "/f"]).is_some()
    } else {
        let task_ok = !autostart_task_exists() || schtasks(&["/Delete", "/TN", "Grifo", "/F"]);
        let run_ok = reg(&["delete", RUN_KEY, "/v", "Grifo", "/f"]).is_some()
            || reg(&["query", RUN_KEY, "/v", "Grifo"]).is_none();
        task_ok && run_ok
    }
}
pub fn autostart_enabled() -> bool {
    if !cfg!(windows) { return false; }
    autostart_task_exists()
        || reg(&["query", RUN_KEY, "/v", "Grifo"]).map(|s| s.contains("Grifo")).unwrap_or(false)
}
fn reg_dword(key: &str, val: &str) -> Option<u32> {
    let out = reg(&["query", key, "/v", val])?;
    let hex = out.split_whitespace().find(|w| w.starts_with("0x"))?;
    u32::from_str_radix(hex.trim_start_matches("0x"), 16).ok()
}
/// Tema de apps de Windows (true = claro).
pub fn system_light() -> Option<bool> {
    if !cfg!(windows) { return std::env::var("GRIFO_THEME").ok().map(|v| v == "light"); }
    reg_dword(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme").map(|v| v != 0)
}
/// Acento de Windows como 0x00RRGGBB (el registro lo guarda como 0xAABBGGRR).
pub fn windows_accent() -> u32 {
    if !cfg!(windows) { return 0; }
    reg_dword(r"HKCU\Software\Microsoft\Windows\DWM", "AccentColor")
        .map(|v| ((v & 0xff) << 16) | (v & 0xff00) | ((v >> 16) & 0xff)).unwrap_or(0)
}
pub fn open_folder(path: &std::path::Path) {
    let mut c = Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" });
    c.arg(path);
    quiet(&mut c);
    let _ = c.spawn();
}
pub fn reveal(path: &str) {
    if !cfg!(windows) || path.is_empty() { return; }
    let mut c = Command::new("explorer");
    c.arg(format!("/select,{path}"));
    quiet(&mut c);
    let _ = c.spawn();
}
pub fn open_url(url: &str) {
    let mut c = if cfg!(windows) { let mut c = Command::new("cmd"); c.args(["/C", "start", "", url]); c } else { let mut c = Command::new("xdg-open"); c.arg(url); c };
    quiet(&mut c);
    let _ = c.spawn();
}
/// Intenta reabrir Grifo elevado (un solo UAC). Devuelve true si la copia
/// elevada arrancó; quien llama decide si salir o seguir sin administrador.
/// Con el manifiesto requireAdministrator esto es solo respaldo (p. ej.
/// binario sin manifiesto o UAC denegado por política).
pub fn try_relaunch_as_admin() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        let Ok(exe) = std::env::current_exe() else { return false };
        let tray = std::env::args().any(|a| a == "--tray");
        let w = |s: &str| -> Vec<u16> { s.encode_utf16().chain([0]).collect() };
        let (verb, file, args) = (w("runas"), w(&exe.to_string_lossy()),
            w(if tray { "--elevated --tray" } else { "--elevated" }));
        let r = ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), args.as_ptr(), std::ptr::null(), 1);
        r as isize > 32
    }
    #[cfg(not(windows))]
    false
}
/// Reabre Grifo elevado (UAC) y cierra esta copia para que la nueva pueda quedarse con la instancia única.
pub fn relaunch_as_admin() {
    if try_relaunch_as_admin() {
        crate::driver::stop();
        crate::core::core().save_all();
        std::process::exit(0);
    } else {
        crate::core::core().notify("Sin administrador: la medición por app queda en pausa.", true);
    }
}
/// Abre la ventana de Propiedades de Windows del archivo.
pub fn properties(path: &str) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_INVOKEIDLIST, SHELLEXECUTEINFOW};
        if path.is_empty() { return; }
        let verb: Vec<u16> = "properties".encode_utf16().chain([0]).collect();
        let file: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_INVOKEIDLIST;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.nShow = 1;
        ShellExecuteExW(&mut info);
    }
    #[cfg(not(windows))]
    let _ = path;
}

// ================= Bandeja =================
#[cfg(windows)]
mod tray {
    use super::*;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const WM_TRAY: u32 = WM_APP + 1;
    const ID_OPEN: usize = 1;
    const ID_LIMITER: usize = 2;
    const ID_BLOCKER: usize = 3;
    const ID_PRIO: usize = 4;
    const ID_WIDGET: usize = 5;
    const ID_EXIT: usize = 9;
    static TRAY_ADDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static mut TASKBAR_CREATED: u32 = 0;

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }
    fn copy(dst: &mut [u16], s: &str) {
        let w: Vec<u16> = s.encode_utf16().take(dst.len() - 1).collect();
        dst.iter_mut().for_each(|c| *c = 0);
        dst[..w.len()].copy_from_slice(&w);
    }
    unsafe fn data(hwnd: HWND) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid
    }
    unsafe fn add(hwnd: HWND) {
        let mut nid = data(hwnd);
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = LoadIconW(GetModuleHandleW(std::ptr::null()), 1 as _);
        if nid.hIcon.is_null() { nid.hIcon = LoadIconW(std::ptr::null_mut(), IDI_APPLICATION); }
        copy(&mut nid.szTip, "Grifo");
        if Shell_NotifyIconW(NIM_ADD, &nid) != 0 {
            TRAY_ADDED.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    unsafe fn remove(hwnd: HWND) {
        let nid = data(hwnd);
        Shell_NotifyIconW(NIM_DELETE, &nid);
        TRAY_ADDED.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    unsafe fn update(hwnd: HWND) {
        // Interruptor de Ajustes: sin icono en la bandeja si el usuario lo apaga.
        if !core().settings.tray_on {
            if TRAY_ADDED.load(std::sync::atomic::Ordering::Relaxed) { remove(hwnd); }
            return;
        }
        if !TRAY_ADDED.load(std::sync::atomic::Ordering::Relaxed) { add(hwnd); }
        let (tip, balloon, show) = { let mut c = core(); (c.tray_tip.clone(), c.balloon.take(), c.settings.tray_speed) };
        let mut nid = data(hwnd);
        nid.uFlags = NIF_TIP;
        let tip_tr = crate::i18n::tr_dyn(&tip);
        copy(&mut nid.szTip, if show { &tip_tr } else { "Grifo" });
        if let Some((title, text)) = balloon {
            nid.uFlags |= NIF_INFO;
            copy(&mut nid.szInfoTitle, crate::i18n::tr(&title));
            let text_tr = crate::i18n::tr_dyn(&text);
            copy(&mut nid.szInfo, &text_tr);
            nid.dwInfoFlags = NIIF_INFO;
        }
        Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
    pub fn main_window() -> HWND {
        struct Find { pid: u32, found: HWND }
        unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
            let f = &mut *(l as *mut Find);
            let mut pid = 0u32;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == f.pid {
                let mut buf = [0u16; 64];
                let n = GetWindowTextW(h, buf.as_mut_ptr(), 64);
                if String::from_utf16_lossy(&buf[..n.max(0) as usize]) == "Grifo" { f.found = h; return 0; }
            }
            1
        }
        let mut f = Find { pid: std::process::id(), found: std::ptr::null_mut() };
        unsafe { EnumWindows(Some(each), &mut f as *mut Find as LPARAM) };
        f.found
    }
    pub fn show_main() {
        SHOW_REQ.store(true, Ordering::Relaxed);
        crate::backend::UI_VISIBLE.store(true, Ordering::Relaxed);
        if let Some(ctx) = crate::CTX.get() { ctx.request_repaint(); }
        let h = main_window();
        if !h.is_null() {
            unsafe {
                ShowWindow(h, if IsIconic(h) != 0 { SW_RESTORE } else { SW_SHOW });
                SetForegroundWindow(h);
            }
        }
    }
    unsafe fn menu(hwnd: HWND) {
        let (lim, blk, pri, isla) = { let c = core(); (c.settings.limiter_on, c.settings.blocker_on, c.settings.prio_on, c.settings.widget_on) };
        let m = CreatePopupMenu();
        let item = |id: usize, text: &str, checked: bool| {
            let w = wide(crate::i18n::tr(text));
            AppendMenuW(m, MF_STRING | if checked { MF_CHECKED } else { MF_UNCHECKED }, id, w.as_ptr());
        };
        item(ID_OPEN, "Abrir Grifo", false);
        item(ID_WIDGET, "Isla flotante", isla);
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        item(ID_LIMITER, "Limitador", lim);
        item(ID_BLOCKER, "Bloqueador", blk);
        item(ID_PRIO, "Prioridades", pri);
        AppendMenuW(m, MF_SEPARATOR, 0, std::ptr::null());
        item(ID_EXIT, "Salir de Grifo", false);
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        let cmd = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, std::ptr::null());
        DestroyMenu(m);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match cmd as usize {
            ID_OPEN => show_main(),
            ID_LIMITER | ID_BLOCKER | ID_PRIO | ID_WIDGET => {
                let mut c = core();
                let mut s = c.settings.clone();
                match cmd as usize { ID_LIMITER => s.limiter_on = !s.limiter_on, ID_BLOCKER => s.blocker_on = !s.blocker_on,
                    ID_WIDGET => s.widget_on = !s.widget_on, _ => s.prio_on = !s.prio_on }
                c.update_settings(s);
                drop(c);
                if let Some(ctx) = crate::CTX.get() { ctx.request_repaint(); }
            }
            ID_EXIT => {
                let nid = data(hwnd);
                Shell_NotifyIconW(NIM_DELETE, &nid);
                EXIT_REQ.store(true, Ordering::Relaxed);
                crate::driver::stop();
                core().save_all();
                std::process::exit(0);
            }
            _ => {}
        }
    }
    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if msg == WM_TRAY {
            match lp as u32 {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_BALLOONUSERCLICK => show_main(),
                WM_RBUTTONUP | WM_CONTEXTMENU => menu(hwnd),
                _ => {}
            }
            return 0;
        }
        if msg == WM_TIMER { update(hwnd); return 0; }
        if TASKBAR_CREATED != 0 && msg == TASKBAR_CREATED { add(hwnd); return 0; }
        DefWindowProcW(hwnd, msg, wp, lp)
    }
    /// Si ya hay un Grifo abierto, lo muestra y devuelve false.
    pub fn single_instance() -> bool {
        unsafe {
            let name = wide("Local\\GrifoSingleInstance");
            // Al reabrir como administrador, la copia anterior tarda un momento en cerrarse: esperar hasta 6 s.
            let elevated = std::env::args().any(|a| a == "--elevated");
            let mut h = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            let mut tries = 0;
            while elevated && !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS && tries < 30 {
                CloseHandle(h);
                std::thread::sleep(std::time::Duration::from_millis(200));
                h = windows_sys::Win32::System::Threading::CreateMutexW(std::ptr::null(), 0, name.as_ptr());
                tries += 1;
            }
            if !h.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                let class = wide("GrifoTrayWindow");
                let other = FindWindowW(class.as_ptr(), std::ptr::null());
                if !other.is_null() { PostMessageW(other, WM_TRAY, 0, WM_LBUTTONUP as isize); }
                else {
                    let title = wide("Grifo");
                    let main = FindWindowW(std::ptr::null(), title.as_ptr());
                    if !main.is_null() { ShowWindow(main, SW_SHOW); SetForegroundWindow(main); }
                }
                return false;
            }
            true
        }
    }
    pub fn spawn() {
        std::thread::spawn(|| unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let class = wide("GrifoTrayWindow");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.lpfnWndProc = Some(proc_);
            wc.hInstance = inst;
            wc.lpszClassName = class.as_ptr();
            RegisterClassW(&wc);
            let title = wide("GrifoTray");
            let hwnd = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPED, 0, 0, 0, 0, std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
            if hwnd.is_null() { return; }
            let tc = wide("TaskbarCreated");
            TASKBAR_CREATED = RegisterWindowMessageW(tc.as_ptr());
            add(hwnd);
            SetTimer(hwnd, 1, 2000, None);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }
}
/// Muestra y trae al frente la ventana principal SIEMPRE, también
/// minimizada u oculta en bandeja: ShowWindow nativo + foco, sin
/// depender de que eframe ejecute un fotograma (con la ventana oculta
/// no lo hace y la petición se perdía: bug de «Abrir Grifo» en la isla).
#[cfg(windows)]
pub fn show_main_window() { tray::show_main(); }
#[cfg(not(windows))]
pub fn show_main_window() { crate::core::SHOW_REQ.store(true, std::sync::atomic::Ordering::Relaxed); }
#[cfg(windows)]
pub fn spawn_tray() { tray::spawn(); }
#[cfg(not(windows))]
pub fn spawn_tray() {}
#[cfg(windows)]
pub fn single_instance() -> bool { tray::single_instance() }
#[cfg(not(windows))]
pub fn single_instance() -> bool { true }
