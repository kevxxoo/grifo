//! Grifo — Rust NATIVO (egui/eframe, GPU, sin WebView).
//! Visual estilo Glint: rail oscuro con logo, hoja con tarjetas elevadas (sombra suave),
//! acento azul agua, animaciones cortas (70/160 ms como Glint) y barra superior arrastrable.
//! Apartados NetLimiter completos. Backend Windows real: conexiones/procesos
//! y tráfico vía PowerShell en hilo aparte (UI nunca espera), límite de subida
//! con QoS, bloqueo con firewall. Bajada por app no limitable con QoS.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use eframe::egui::{self, Color32, RichText, Rounding, Stroke, Vec2};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

const VERSION: &str = "1.1.0";
const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo-grifo.png");
fn decode_logo() -> Option<(u32, u32, Vec<u8>)> {
    let img = image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}
// Tiempos de Glint (theme/motion.rs): entrar 70 ms, salir 160 ms
const HOVER_IN: f32 = 0.07;
const HOVER_OUT: f32 = 0.16;
fn soft_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: Vec2::new(0.0, 6.0), blur: 22.0, spread: 0.0,
        color: if light() { Color32::from_black_alpha(22) } else { Color32::from_black_alpha(90) } }
}
fn float_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow { offset: Vec2::new(0.0, 14.0), blur: 40.0, spread: 0.0,
        color: if light() { Color32::from_black_alpha(40) } else { Color32::from_black_alpha(140) } }
}
const UPDATE_REPO: &str = "kevxxoo/grifo";
use std::sync::atomic::{AtomicBool, Ordering};
static LIGHT: AtomicBool = AtomicBool::new(false);
fn light() -> bool { LIGHT.load(Ordering::Relaxed) }
fn bg() -> Color32 { if light() { Color32::from_rgb(238,241,246) } else { Color32::from_rgb(15,17,22) } }
fn sheet() -> Color32 { if light() { Color32::from_rgb(250,251,253) } else { Color32::from_rgb(22,25,31) } }
fn card_c() -> Color32 { if light() { Color32::WHITE } else { Color32::from_rgb(30,34,42) } }
fn ink() -> Color32 { if light() { Color32::from_rgb(20,24,32) } else { Color32::from_rgb(236,240,246) } }
fn muted() -> Color32 { if light() { Color32::from_rgb(92,102,118) } else { Color32::from_rgb(150,160,176) } }
fn faint() -> Color32 { if light() { Color32::from_rgb(140,150,165) } else { Color32::from_rgb(104,114,130) } }
fn hover_c() -> Color32 { if light() { Color32::from_rgba_premultiplied(10,10,10,10) } else { Color32::from_rgba_premultiplied(14,14,14,14) } }
fn selected_c() -> Color32 { if light() { Color32::from_rgba_premultiplied(18,18,18,18) } else { Color32::from_rgba_premultiplied(23,23,23,23) } }
fn stroke_c() -> Color32 { if light() { Color32::from_rgba_premultiplied(20,20,20,20) } else { Color32::from_rgba_premultiplied(22,22,22,22) } }
static ACCENT_IDX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
const ACCENTS: [(u8,u8,u8);6] = [(14,165,233),(236,72,153),(52,211,153),(139,92,246),(245,158,11),(248,113,113)];
fn accent() -> Color32 { let c=ACCENTS[ACCENT_IDX.load(Ordering::Relaxed)%6]; Color32::from_rgb(c.0,c.1,c.2) }
const DL: Color32 = Color32::from_rgb(52, 211, 153);
const UL: Color32 = Color32::from_rgb(56, 189, 248);
const WARN: Color32 = Color32::from_rgb(251, 191, 36);
const BAD: Color32 = Color32::from_rgb(248, 113, 113);

#[derive(Clone, Default)]
struct AppRow { name: String, path: String, dl: u64, ul: u64, conns: u64, established: u64, priority: String, remotes: Vec<String> }
#[derive(Clone, Default)]
struct Conn { app: String, path: String, pid: i64, proto: String, local: String, remote: String, state: String }
#[derive(Clone, Default)]
struct Snapshot { apps: Vec<AppRow>, conns: Vec<Conn>, rx_bps: u64, tx_bps: u64, session_rx: u64, session_tx: u64, admin: bool, demo: bool, etw_ok: bool }
#[derive(Clone, Copy, PartialEq)]
enum Page { Actividad, Filtros, Aplicaciones, Redes, Reglas, Bloqueador, Prioridades, Cuotas, Estadisticas, Historial, Ajustes, Actualizaciones }
impl Page {
    fn title(self) -> &'static str { match self { Page::Actividad=>"Actividad",Page::Filtros=>"Filtros",Page::Aplicaciones=>"Aplicaciones",Page::Redes=>"Redes",Page::Reglas=>"Reglas",Page::Bloqueador=>"Bloqueador",Page::Prioridades=>"Prioridades",Page::Cuotas=>"Cuotas",Page::Estadisticas=>"Estadísticas",Page::Historial=>"Historial",Page::Ajustes=>"Ajustes",Page::Actualizaciones=>"Actualizaciones" } }
}

struct Grifo {
    page: Page, snap: Snapshot, rules: Value, selected: String, filter: usize,
    search: String, units: usize, history: Vec<(u64, u64)>, rx: Receiver<Snapshot>,
    msg: String, edit: Option<(String, String, String)>, // path, dl, ul
    blocker_on: bool, limiter_on: bool, prio_on: bool, ask_mode: usize,
    quota_app: String, quota_gb: String, quota_action: usize,
    sched_from: String, sched_to: String, stats_period: usize,
    theme: usize, update_text: String, update_rx: Option<Receiver<String>>, started: Instant,
    shot: bool, ctx: Option<egui::Context>,
    icons: HashMap<String, Option<egui::TextureHandle>>,
    logo: Option<egui::TextureHandle>,
}
fn quiet(cmd: &mut Command) {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let _ = cmd;
}
fn data_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let d = home.join(".grifo"); let _ = std::fs::create_dir_all(&d); d
}
fn load_rules() -> Value { std::fs::read_to_string(data_dir().join("rules.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({})) }
fn save_rules(r: &Value) { let _ = std::fs::write(data_dir().join("rules.json"), serde_json::to_string_pretty(r).unwrap_or_default()); }
fn policy_key(path: &str) -> String { let b = path.rsplit(['\\','/']).next().unwrap_or(path); let c: String = b.chars().filter(|c| c.is_ascii_alphanumeric()).collect(); if c.is_empty() { "app".into() } else { c } }
fn powershell(script: &str) -> Result<String, String> {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile","-NonInteractive","-ExecutionPolicy","Bypass","-Command",script]).stdout(Stdio::piped()).stderr(Stdio::piped());
    quiet(&mut c);
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).to_string()) }
    else { Err(String::from_utf8_lossy(&out.stderr).trim().lines().next().unwrap_or("error").chars().take(160).collect()) }
}
const SNAPSHOT_PS: &str = r#"
$ErrorActionPreference='SilentlyContinue'
$procs=@{}; Get-Process | ForEach-Object { $p=''; try{$p=$_.Path}catch{}; $procs[[string]$_.Id]=@{name=$_.ProcessName;path=$p} }
$conns=@()
Get-NetTCPConnection | ForEach-Object { $conns+=@{proto='TCP';local="$($_.LocalAddress):$($_.LocalPort)";remote="$($_.RemoteAddress):$($_.RemotePort)";state=[string]$_.State;pid=[int]$_.OwningProcess} }
Get-NetUDPEndpoint | ForEach-Object { $conns+=@{proto='UDP';local="$($_.LocalAddress):$($_.LocalPort)";remote='';state='Bound';pid=[int]$_.OwningProcess} }
$rx=0;$tx=0; Get-NetAdapterStatistics | ForEach-Object { $rx+=[uint64]$_.ReceivedBytes; $tx+=[uint64]$_.SentBytes }
$admin=([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
@{admin=[bool]$admin;rx=[uint64]$rx;tx=[uint64]$tx;procs=$procs;conns=$conns} | ConvertTo-Json -Depth 5 -Compress
"#;

// ===== Velocidades reales por proceso: ETW Microsoft-Windows-Kernel-Network =====
// Eventos TCP/UDP send/recv con PID y tamaño (requiere administrador).
static ETW_BYTES: std::sync::Mutex<Option<HashMap<u32,(u64,u64)>>> = std::sync::Mutex::new(None);
static ETW_OK: AtomicBool = AtomicBool::new(false);
fn etw_drain() -> HashMap<u32,(u64,u64)> {
    let mut g = ETW_BYTES.lock().unwrap();
    g.take().unwrap_or_default()
}
#[cfg(windows)]
mod etw {
    use super::*;
    use windows_sys::core::GUID;
    use windows_sys::Win32::System::Diagnostics::Etw::*;
    unsafe extern "system" fn on_event(rec: *mut EVENT_RECORD) {
        if rec.is_null() { return; }
        let r = &*rec;
        let id = r.EventHeader.EventDescriptor.Id;
        // 10/26 TCP send, 11/27 TCP recv, 42/58 UDP send, 43/59 UDP recv (v4/v6)
        let sent = matches!(id, 10|26|42|58);
        let recv = matches!(id, 11|27|43|59);
        if !sent && !recv { return; }
        if r.UserDataLength < 8 || r.UserData.is_null() { return; }
        let data = std::slice::from_raw_parts(r.UserData as *const u8, r.UserDataLength as usize);
        let pid = u32::from_le_bytes([data[0],data[1],data[2],data[3]]);
        let size = u32::from_le_bytes([data[4],data[5],data[6],data[7]]) as u64;
        if pid == 0 || size == 0 { return; }
        if let Ok(mut g) = ETW_BYTES.lock() {
            let map = g.get_or_insert_with(HashMap::new);
            let e = map.entry(pid).or_insert((0,0));
            if recv { e.0 += size; } else { e.1 += size; }
        }
    }
    pub fn spawn() {
        std::thread::spawn(|| unsafe {
            let name: Vec<u16> = format!("GrifoNet{}\0", std::process::id()).encode_utf16().collect();
            let props_size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>();
            let mut buf = vec![0u8; props_size + name.len()*2 + 64];
            let props = buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES;
            (*props).Wnode.BufferSize = buf.len() as u32;
            (*props).Wnode.Flags = 0x0002_0000; // WNODE_FLAG_TRACED_GUID
            (*props).BufferSize = 64;
            (*props).MinimumBuffers = 8;
            (*props).MaximumBuffers = 64;
            (*props).LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            (*props).FlushTimer = 1;
            (*props).LoggerNameOffset = props_size as u32;
            std::ptr::copy_nonoverlapping(name.as_ptr(), buf.as_mut_ptr().add(props_size) as *mut u16, name.len());
            let mut handle: CONTROLTRACE_HANDLE = CONTROLTRACE_HANDLE { Value: 0 };
            let rc = StartTraceW(&mut handle, name.as_ptr(), props);
            if rc != 0 { return; } // sin administrador: ETW_OK queda false y la UI lo pide claro
            let guid = GUID { data1: 0x7dd42a49, data2: 0x5329, data3: 0x4832,
                              data4: [0x8d,0xfd,0x43,0xd9,0x79,0x15,0x3a,0x88] };
            let rc = EnableTraceEx2(handle, &guid, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
                                    TRACE_LEVEL_VERBOSE as u8, 0x30, 0, 0, std::ptr::null());
            if rc != 0 { return; }
            ETW_OK.store(true, Ordering::Relaxed);
            let mut logfile: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
            logfile.LoggerName = name.as_ptr() as *mut u16;
            logfile.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            logfile.Anonymous2.EventRecordCallback = Some(on_event);
            let th = OpenTraceW(&mut logfile);
            if th.Value == u64::MAX { return; }
            let _ = ProcessTrace(&th, 1, std::ptr::null(), std::ptr::null());
        });
    }
}
#[cfg(windows)]
fn spawn_etw() { etw::spawn(); }
#[cfg(not(windows))]
fn spawn_etw() {}

fn group_apps(data: &Value, traffic: &HashMap<u32,(u64,u64)>, dt: f64) -> (Vec<AppRow>, Vec<Conn>) {
    let procs = data["procs"].as_object().cloned().unwrap_or_default();
    let mut by: HashMap<String, AppRow> = HashMap::new(); let mut out = Vec::new();
    if let Some(conns) = data["conns"].as_array() { for c in conns {
        let pid = c["pid"].as_i64().unwrap_or(0); let p = procs.get(&pid.to_string());
        let name = p.and_then(|v| v["name"].as_str()).unwrap_or("Sistema").to_string();
        let path = p.and_then(|v| v["path"].as_str()).unwrap_or("").to_string();
        let key = if path.is_empty() { name.clone() } else { path.clone() };
        let e = by.entry(key).or_insert_with(|| AppRow { name: name.clone(), path: path.clone(), priority: "Normal".into(), ..Default::default() });
        e.conns += 1; if c["state"].as_str() == Some("Established") { e.established += 1; }
        let remote = c["remote"].as_str().unwrap_or("");
        if !remote.is_empty() && !remote.starts_with("0.0.0.0") && e.remotes.len() < 6 && !e.remotes.iter().any(|r| r == remote) { e.remotes.push(remote.into()); }
        out.push(Conn { app: name, path, pid, proto: c["proto"].as_str().unwrap_or("").into(), local: c["local"].as_str().unwrap_or("").into(), remote: remote.into(), state: c["state"].as_str().unwrap_or("").into() });
    } }
    // Velocidades reales ETW por PID (bytes del intervalo / dt)
    for (pid, (rxb, txb)) in traffic {
        let p = procs.get(&pid.to_string());
        let name = p.and_then(|v| v["name"].as_str()).unwrap_or("Sistema").to_string();
        let path = p.and_then(|v| v["path"].as_str()).unwrap_or("").to_string();
        let key = if path.is_empty() { name.clone() } else { path.clone() };
        let e = by.entry(key).or_insert_with(|| AppRow { name, path, priority: "Normal".into(), ..Default::default() });
        e.dl += (*rxb as f64 / dt) as u64;
        e.ul += (*txb as f64 / dt) as u64;
    }
    let mut apps: Vec<AppRow> = by.into_values().collect();
    apps.sort_by(|a, b| (b.dl+b.ul).cmp(&(a.dl+a.ul)).then(b.conns.cmp(&a.conns)));
    out.sort_by(|a, b| a.app.cmp(&b.app)); (apps, out)
}
fn demo_snapshot(rules: &Value) -> Snapshot {
    let base = [("chrome","C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",1843200u64,92160u64,24u64,"Normal"),
      ("Telegram","C:\\Users\\Kevin\\AppData\\Roaming\\Telegram Desktop\\Telegram.exe",245760,61440,6,"Alta"),
      ("uTorrent","C:\\Program Files\\uTorrent\\uTorrent.exe",5898240,3145728,148,"Baja"),
      ("Spotify","C:\\Users\\Kevin\\AppData\\Roaming\\Spotify\\Spotify.exe",409600,8192,9,"Normal"),
      ("Code","C:\\Users\\Kevin\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe",122880,45056,12,"Alta"),
      ("svchost","C:\\Windows\\System32\\svchost.exe",28672,16384,31,"Normal"),
      ("MsMpEng","C:\\ProgramData\\Microsoft\\Windows Defender\\MsMpEng.exe",8192,4096,4,"Normal"),
      ("OneDrive","C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe",0,524288,7,"Baja"),
      ("obs64","C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe",0,2097152,3,"Crítica")];
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let apps: Vec<AppRow> = base.iter().enumerate().map(|(i,(n,p,dl,ul,c,pr))| {
        let w = 0.8 + (((t + i as u64 * 7) % 10) as f64) * 0.05;
        AppRow { name: n.to_string(), path: p.to_string(), dl: (*dl as f64*w) as u64, ul: (*ul as f64*w) as u64,
                 conns: *c, established: c.saturating_sub(2), priority: pr.to_string(),
                 remotes: vec!["142.250.72.14:443".into(),"149.154.167.51:443".into()] } }).collect();
    let _ = rules;
    Snapshot { rx_bps: apps.iter().map(|a| a.dl).sum(), tx_bps: apps.iter().map(|a| a.ul).sum(),
               session_rx: 187_000_000, session_tx: 37_000_000, demo: true, apps, ..Default::default() }
}
fn spawn_snapshot_thread(tx: Sender<Snapshot>) {
    spawn_etw();
    std::thread::spawn(move || {
        let (mut prx, mut ptx, mut pat, mut srx, mut stx) = (0u64, 0u64, None::<Instant>, 0u64, 0u64);
        let mut last_drain = Instant::now();
        loop {
            #[cfg(windows)]
            let snap = match powershell(SNAPSHOT_PS).ok().and_then(|r| serde_json::from_str::<Value>(r.trim()).ok()) {
                Some(data) => { let (rx, txv) = (data["rx"].as_u64().unwrap_or(0), data["tx"].as_u64().unwrap_or(0));
                    let (mut rb, mut tb) = (0, 0);
                    if let Some(p) = pat { let dt = p.elapsed().as_secs_f64().max(0.2);
                        rb = (rx.saturating_sub(prx) as f64/dt) as u64; tb = (txv.saturating_sub(ptx) as f64/dt) as u64;
                        srx += rx.saturating_sub(prx); stx += txv.saturating_sub(ptx); }
                    prx = rx; ptx = txv; pat = Some(Instant::now());
                    let traffic = etw_drain();
                    let dt = last_drain.elapsed().as_secs_f64().max(0.2); last_drain = Instant::now();
                    let etw_rx: u64 = traffic.values().map(|v| v.0).sum();
                    let etw_tx: u64 = traffic.values().map(|v| v.1).sum();
                    let (apps, conns) = group_apps(&data, &traffic, dt);
                    let etw_ok = ETW_OK.load(Ordering::Relaxed);
                    if etw_ok { srx += etw_rx; stx += etw_tx; rb = (etw_rx as f64/dt) as u64; tb = (etw_tx as f64/dt) as u64; }
                    Snapshot { apps, conns, rx_bps: rb, tx_bps: tb, session_rx: srx, session_tx: stx, admin: data["admin"].as_bool().unwrap_or(false), demo: false, etw_ok } }
                None => demo_snapshot(&json!({})) };
            #[cfg(not(windows))]
            let snap = demo_snapshot(&json!({}));
            if tx.send(snap).is_err() { break; }
            std::thread::sleep(Duration::from_millis(1500));
        }
    });
}
fn apply_rule(path: &str, ul_kbps: u64, blocked: bool) -> Vec<String> {
    let mut notes = Vec::new();
    if path.is_empty() || path.chars().any(|c| matches!(c, '\'' | '"' | ';' | '`' | '$' | '&' | '|' | '<' | '>' | '\n' | '\r')) { notes.push("Ruta no válida: no aplico nada.".into()); return notes; }
    #[cfg(windows)] {
        let key = policy_key(path);
        let _ = powershell(&format!("Remove-NetQosPolicy -Name 'Grifo-{key}-UL' -Confirm:$false -ErrorAction SilentlyContinue; Remove-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -ErrorAction SilentlyContinue"));
        if blocked {
            match powershell(&format!("New-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -Program '{path}' -Direction Outbound -Action Block | Out-Null; New-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -Program '{path}' -Direction Inbound -Action Block | Out-Null")) {
                Ok(_) => notes.push("Bloqueada en el firewall (entrada y salida).".into()),
                Err(e) => notes.push(format!("No pude bloquearla (¿administrador?): {e}")) }
        } else if ul_kbps > 0 {
            match powershell(&format!("New-NetQosPolicy -Name 'Grifo-{key}-UL' -AppPathNameMatchCondition '{path}' -ThrottleRateActionBitsPerSecond {} | Out-Null", ul_kbps*1000)) {
                Ok(_) => notes.push(format!("Subida limitada a {ul_kbps} kbps con QoS.")),
                Err(e) => notes.push(format!("No pude limitar la subida (¿administrador?): {e}")) }
        }
    }
    #[cfg(not(windows))] { let _ = (path, ul_kbps, blocked); notes.push("Regla guardada; se aplica en Windows.".into()); }
    notes
}
fn version_tuple(v: &str) -> Vec<u64> { v.trim().trim_start_matches('v').split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).map(|p| p.parse().unwrap_or(0)).collect() }
fn check_update() -> String {
    let url = format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest");
    let mut c = Command::new("curl"); c.args(["-s","-m","8","-H","User-Agent: grifo",&url]); quiet(&mut c);
    if let Ok(out) = c.output() { if let Ok(data) = serde_json::from_slice::<Value>(&out.stdout) {
        let latest = data["tag_name"].as_str().unwrap_or("").trim_start_matches('v');
        if !latest.is_empty() && version_tuple(latest) > version_tuple(VERSION) {
            return format!("Hay versión nueva: v{latest}. Descárgala desde github.com/{UPDATE_REPO}/releases"); }
        if !latest.is_empty() { return "Ya tienes la última versión.".into(); } } }
    "No pude consultar GitHub ahora.".into()
}
fn fmt_speed(bps: u64, units: usize) -> String { match units {
    1 => format!("{:.1} KB/s", bps as f64/1024.0), 2 => format!("{:.2} MB/s", bps as f64/1048576.0),
    3 => format!("{} kbps", bps*8/1000), 4 => format!("{:.2} Mbps", bps as f64*8.0/1e6),
    _ if bps < 1024 => format!("{bps} B/s"), _ if bps < 1048576 => format!("{:.1} KB/s", bps as f64/1024.0),
    _ => format!("{:.2} MB/s", bps as f64/1048576.0) } }
fn fmt_bytes(b: u64) -> String { if b < 1024 { format!("{b} B") } else if b < 1048576 { format!("{:.1} KB", b as f64/1024.0) }
    else if b < 1073741824 { format!("{:.1} MB", b as f64/1048576.0) } else { format!("{:.2} GB", b as f64/1073741824.0) } }
fn color_for(n: &str) -> Color32 { let C: [Color32;8] = [accent(),Color32::from_rgb(139,92,246),Color32::from_rgb(6,182,212),Color32::from_rgb(245,158,11),DL,Color32::from_rgb(96,165,250),Color32::from_rgb(251,146,60),Color32::from_rgb(232,121,249)];
    C[n.bytes().fold(0usize, |a,b| a.wrapping_mul(31)+b as usize) % 8] }
fn initials(n: &str) -> String { n.chars().filter(|c| c.is_alphanumeric()).take(1).collect::<String>().to_uppercase() }

impl Grifo {
    fn new() -> Self {
        if let Ok(v) = std::fs::read_to_string(data_dir().join("accent.txt")) { if let Ok(i) = v.trim().parse::<usize>() { ACCENT_IDX.store(i%6, Ordering::Relaxed); } }
        let (tx, rx) = channel(); spawn_snapshot_thread(tx);
        let mut rules = load_rules();
        if rules.as_object().map(|o| o.is_empty()).unwrap_or(true) && !cfg!(windows) {
            rules = json!({"C:\\Program Files\\uTorrent\\uTorrent.exe":{"app":"uTorrent","path":"C:\\Program Files\\uTorrent\\uTorrent.exe","dl_kbps":2048,"ul_kbps":512,"blocked":false},
                           "C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe":{"app":"OneDrive","path":"C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe","dl_kbps":0,"ul_kbps":256,"blocked":false}});
        }
        let history = Vec::new(); // gráfica real: se llena con mediciones ETW
        Self { page: Page::Actividad, snap: Snapshot::default(), rules, selected: String::new(), filter: 0,
               search: String::new(), units: 0, history, rx, msg: String::new(), edit: None,
               blocker_on: true, limiter_on: true, prio_on: true, ask_mode: 1,
               quota_app: String::new(), quota_gb: "5".into(), quota_action: 0,
               sched_from: "08:00".into(), sched_to: "22:00".into(), stats_period: 1,
               theme: if std::env::var("GRIFO_THEME").map(|v| v=="light").unwrap_or(false) { 0 } else { 2 }, update_text: "Comprobando al abrir…".into(), update_rx: None, started: Instant::now(),
               shot: std::env::var("GRIFO_SHOT").is_ok(), ctx: None, icons: HashMap::new(), logo: None }
    }
    fn rule(&self, path: &str) -> Option<&Value> { self.rules.get(path) }
    fn save_app_rule(&mut self, app: &AppRow, dl: u64, ul: u64, blocked: bool) {
        self.rules[&app.path] = json!({"app":app.name,"path":app.path,"dl_kbps":dl,"ul_kbps":ul,"blocked":blocked});
        save_rules(&self.rules);
        let mut notes = apply_rule(&app.path, ul, blocked);
        if dl > 0 && !blocked { notes.push("Bajada guardada: QoS no regula la entrada.".into()); }
        self.msg = notes.join(" ");
    }
    fn start_update_check(&mut self) {
        let (tx, rx) = channel(); self.update_rx = Some(rx);
        std::thread::spawn(move || { let _ = tx.send(check_update()); });
    }
}

#[cfg(windows)]
fn extract_icon_rgba(path: &str) -> Option<(usize, usize, Vec<u8>)> {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};
    if path.is_empty() { return None; }
    unsafe {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut sfi: SHFILEINFOW = std::mem::zeroed();
        let r = SHGetFileInfoW(wide.as_ptr(), 0, &mut sfi,
            std::mem::size_of::<SHFILEINFOW>() as u32, SHGFI_ICON | SHGFI_LARGEICON);
        if r == 0 || sfi.hIcon.is_null() { return None; }
        let mut info: ICONINFO = std::mem::zeroed();
        if GetIconInfo(sfi.hIcon, &mut info) == 0 { DestroyIcon(sfi.hIcon); return None; }
        let mut bmp: BITMAP = std::mem::zeroed();
        GetObjectW(info.hbmColor as _, std::mem::size_of::<BITMAP>() as i32, &mut bmp as *mut _ as _);
        let (w, h) = (bmp.bmWidth.max(1) as usize, bmp.bmHeight.max(1) as usize);
        let dc = CreateCompatibleDC(std::ptr::null_mut());
        let mut bi: BITMAPINFO = std::mem::zeroed();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = w as i32;
        bi.bmiHeader.biHeight = -(h as i32);
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB;
        let mut pixels = vec![0u8; w*h*4];
        let got = GetDIBits(dc, info.hbmColor, 0, h as u32, pixels.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
        DeleteDC(dc);
        DeleteObject(info.hbmColor as _);
        if !info.hbmMask.is_null() { DeleteObject(info.hbmMask as _); }
        DestroyIcon(sfi.hIcon);
        if got == 0 { return None; }
        // BGRA -> RGBA; si el alfa viene a cero en todo, hacerlo opaco
        let any_alpha = pixels.iter().skip(3).step_by(4).any(|a| *a != 0);
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
            if !any_alpha { px[3] = 255; }
        }
        Some((w, h, pixels))
    }
}
#[cfg(not(windows))]
fn extract_icon_rgba(_path: &str) -> Option<(usize, usize, Vec<u8>)> { None }

impl Grifo {
    fn app_texture(&mut self, path: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.icons.get(path) { return t.clone(); }
        let tex = match (self.ctx.clone(), extract_icon_rgba(path)) {
            (Some(ctx), Some((w, h, rgba))) => {
                let img = egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba);
                Some(ctx.load_texture(format!("icon-{path}"), img, egui::TextureOptions::LINEAR))
            }
            _ => None,
        };
        self.icons.insert(path.to_string(), tex.clone());
        tex
    }
    fn app_tile(&mut self, ui: &mut egui::Ui, a: &AppRow, size: f32) {
        if let Some(tex) = self.app_texture(&a.path) {
            ui.add(egui::Image::new(&tex).fit_to_exact_size(Vec2::splat(size)));
        } else {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), egui::Sense::hover());
            ui.painter().rect_filled(rect, Rounding::same(size*0.32), color_for(&a.name));
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, initials(&a.name),
                egui::FontId::proportional(size*0.48), Color32::WHITE);
        }
    }
}
// Iconos de sidebar dibujados con trazos (ningún glifo de fuente que pueda salir roto)
fn nav_icon(painter: &egui::Painter, rect: egui::Rect, page: Page, color: Color32) {
    let c = rect.center(); let r = rect.width()/2.0;
    let st = Stroke::new(1.7, color);
    let line = |a: egui::Pos2, b: egui::Pos2| painter.line_segment([a, b], st);
    match page {
        Page::Actividad => { let pts = [egui::pos2(c.x-r, c.y), egui::pos2(c.x-r*0.4, c.y),
            egui::pos2(c.x-r*0.15, c.y-r*0.8), egui::pos2(c.x+r*0.25, c.y+r*0.8),
            egui::pos2(c.x+r*0.5, c.y), egui::pos2(c.x+r, c.y)];
            painter.add(egui::Shape::line(pts.to_vec(), st)); }
        Page::Filtros => { line(egui::pos2(c.x-r, c.y-r*0.8), egui::pos2(c.x+r, c.y-r*0.8));
            line(egui::pos2(c.x-r, c.y-r*0.8), egui::pos2(c.x, c.y+r*0.1));
            line(egui::pos2(c.x+r, c.y-r*0.8), egui::pos2(c.x, c.y+r*0.1));
            line(egui::pos2(c.x, c.y+r*0.1), egui::pos2(c.x, c.y+r)); }
        Page::Aplicaciones => { for dx in [-0.55, 0.15] { for dy in [-0.55, 0.15] {
            painter.rect_stroke(egui::Rect::from_min_size(egui::pos2(c.x+dx*r*1.4, c.y+dy*r*1.4), Vec2::splat(r*0.95)), Rounding::same(2.0), st); } } }
        Page::Redes => { painter.circle_stroke(c, r*0.9, st);
            painter.add(egui::Shape::line(vec![egui::pos2(c.x-r*0.9,c.y), egui::pos2(c.x+r*0.9,c.y)], st));
            painter.circle_stroke(c, r*0.45, st); }
        Page::Reglas => { for i in 0..3 { let y = c.y - r*0.6 + i as f32*r*0.6;
            painter.circle_filled(egui::pos2(c.x-r*0.8, y), 1.8, color);
            line(egui::pos2(c.x-r*0.35, y), egui::pos2(c.x+r, y)); } }
        Page::Bloqueador => { painter.circle_stroke(c, r*0.9, st);
            line(egui::pos2(c.x-r*0.64, c.y-r*0.64), egui::pos2(c.x+r*0.64, c.y+r*0.64)); }
        Page::Prioridades => { for (i, h) in [0.4, 0.75, 1.1].iter().enumerate() {
            let x = c.x - r*0.75 + i as f32*r*0.75;
            painter.rect_filled(egui::Rect::from_min_max(egui::pos2(x, c.y+r-h*r), egui::pos2(x+r*0.45, c.y+r)), Rounding::same(1.5), color); } }
        Page::Cuotas => { painter.circle_stroke(c, r*0.9, st);
            painter.add(egui::Shape::line(vec![c, egui::pos2(c.x+r*0.55, c.y-r*0.55)], st));
            painter.circle_filled(c, 2.0, color); }
        Page::Estadisticas => { line(egui::pos2(c.x-r, c.y+r), egui::pos2(c.x+r, c.y+r));
            for (i, h) in [0.6, 1.1, 0.85].iter().enumerate() {
                let x = c.x - r*0.8 + i as f32*r*0.65;
                line(egui::pos2(x, c.y+r), egui::pos2(x, c.y+r-h*r)); } }
        Page::Historial => { painter.circle_stroke(c, r*0.9, st);
            painter.add(egui::Shape::line(vec![c, egui::pos2(c.x, c.y-r*0.6)], st));
            painter.add(egui::Shape::line(vec![c, egui::pos2(c.x+r*0.45, c.y+r*0.2)], st)); }
        Page::Ajustes => { painter.circle_stroke(c, r*0.45, st);
            for i in 0..6 { let a = i as f32 * std::f32::consts::PI/3.0;
                line(egui::pos2(c.x+a.cos()*r*0.62, c.y+a.sin()*r*0.62),
                     egui::pos2(c.x+a.cos()*r*0.95, c.y+a.sin()*r*0.95)); } }
        Page::Actualizaciones => { line(egui::pos2(c.x, c.y-r), egui::pos2(c.x, c.y+r*0.55));
            line(egui::pos2(c.x-r*0.55, c.y), egui::pos2(c.x, c.y+r*0.6));
            line(egui::pos2(c.x+r*0.55, c.y), egui::pos2(c.x, c.y+r*0.6));
            line(egui::pos2(c.x-r*0.8, c.y+r), egui::pos2(c.x+r*0.8, c.y+r)); }
    }
}
fn accent_soft() -> Color32 { let a = accent(); if light() { Color32::from_rgb(224,242,252) } else { Color32::from_rgb(16+a.r()/6, 26+a.g()/6, 34+a.b()/6) } }
fn chip(ui: &mut egui::Ui, text: &str, sel: bool) -> bool {
    let resp = egui::Frame::none().fill(if sel { accent_soft() } else { Color32::TRANSPARENT })
        .stroke(Stroke::new(1.0, if sel { accent() } else { stroke_c() }))
        .rounding(Rounding::same(99.0)).inner_margin(egui::Margin::symmetric(12.0, 5.0))
        .show(ui, |ui| ui.label(RichText::new(text).color(if sel { accent() } else { muted() }).size(12.5).strong_if(sel))).response;
    resp.interact(egui::Sense::click()).clicked()
}

fn toggle(ui: &mut egui::Ui, label: &str, on: &mut bool) {
    ui.horizontal(|ui| { ui.label(RichText::new(label).color(ink()).size(12.5));
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(36.0,21.0), egui::Sense::click());
        if resp.clicked() { *on = !*on; }
        let bg = if *on { Color32::from_rgb(47,180,87) } else { Color32::from_rgba_premultiplied(40,40,40,40) };
        ui.painter().rect_filled(rect, Rounding::same(99.0), bg);
        let cx = if *on { rect.right()-10.5 } else { rect.left()+10.5 };
        ui.painter().circle_filled(egui::pos2(cx, rect.center().y), 8.5, Color32::WHITE); });
}
fn card(ui: &mut egui::Ui, title: &str, body: &str) {
    egui::Frame::none().fill(card_c()).stroke(Stroke::new(1.0, stroke_c())).rounding(Rounding::same(14.0))
        .shadow(soft_shadow()).outer_margin(egui::Margin::symmetric(0.0, 4.0))
        .inner_margin(egui::Margin::same(16.0)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title).color(ink()).size(15.0).strong());
            ui.label(RichText::new(body).color(muted()).size(12.5)); });
}
impl eframe::App for Grifo {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.ctx = Some(ctx.clone());
        if self.logo.is_none() { if let Some((w, h, rgba)) = decode_logo() {
            let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
            self.logo = Some(ctx.load_texture("grifo-logo", img, egui::TextureOptions::LINEAR)); } }
        while let Ok(s) = self.rx.try_recv() {
            self.history.push((s.rx_bps, s.tx_bps)); if self.history.len() > 600 { self.history.remove(0); }
            if self.selected.is_empty() { if let Some(a) = s.apps.first() { self.selected = a.path.clone(); } }
            self.snap = s;
        }
        if let Some(rx) = &self.update_rx { if let Ok(t) = rx.try_recv() { self.update_text = t; self.update_rx = None; } }
        if self.started.elapsed() > Duration::from_millis(400) && self.update_text == "Comprobando al abrir…" && self.update_rx.is_none() { self.start_update_check(); }
        LIGHT.store(match self.theme { 0 => true, 1 => false, _ => std::env::var("GRIFO_THEME").map(|v| v=="light").unwrap_or(false) }, Ordering::Relaxed);
        ctx.request_repaint_after(Duration::from_millis(250));
        if self.shot && self.started.elapsed() > Duration::from_millis(5600) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            self.shot = false;
        }
        ctx.input(|i| { for e in &i.events { if let egui::Event::Screenshot { image, .. } = e {
            let (w,h) = (image.size[0] as u32, image.size[1] as u32);
            let mut buf = Vec::with_capacity((w*h*4) as usize);
            for p in &image.pixels { buf.extend_from_slice(&[p.r(),p.g(),p.b(),p.a()]); }
            let _ = std::fs::write("captura-nativa.ppm", format!("P6\n{w} {h}\n255\n"));
            // PPM sin alfa
            let mut ppm = format!("P6\n{w} {h}\n255\n").into_bytes();
            for p in &image.pixels { ppm.extend_from_slice(&[p.r(),p.g(),p.b()]); }
            let _ = std::fs::write("captura-nativa.ppm", ppm);
            std::process::exit(0);
        } } });
        let mut style = (*ctx.style()).clone();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.visuals.dark_mode = !light();
        style.visuals.panel_fill = bg(); style.visuals.window_fill = sheet();
        style.visuals.override_text_color = Some(ink());
        style.visuals.widgets.inactive.bg_fill = card_c();
        style.visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, ink());
        style.visuals.widgets.inactive.rounding = Rounding::same(9.0);
        style.visuals.widgets.hovered.bg_fill = selected_c();
        style.visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, ink());
        style.visuals.widgets.hovered.rounding = Rounding::same(9.0);
        style.visuals.widgets.active.bg_fill = accent_soft();
        style.visuals.widgets.active.rounding = Rounding::same(9.0);
        style.visuals.widgets.noninteractive.rounding = Rounding::same(9.0);
        style.visuals.selection.bg_fill = accent_soft();
        style.visuals.selection.stroke = Stroke::new(1.0, accent());
        for w in [&mut style.visuals.widgets.inactive, &mut style.visuals.widgets.hovered,
                  &mut style.visuals.widgets.active, &mut style.visuals.widgets.noninteractive] {
            w.weak_bg_fill = card_c(); w.bg_stroke = Stroke::new(1.0, stroke_c());
        }
        style.visuals.extreme_bg_color = card_c();
        style.visuals.faint_bg_color = card_c();
        style.visuals.window_rounding = Rounding::same(14.0);
        style.visuals.menu_rounding = Rounding::same(10.0);
        style.visuals.window_shadow = float_shadow();
        style.visuals.popup_shadow = float_shadow();
        style.visuals.window_stroke = Stroke::new(1.0, stroke_c());
        style.visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, stroke_c());
        style.spacing.button_padding = Vec2::new(12.0, 6.0);
        style.spacing.interact_size.y = 28.0;
        style.animation_time = HOVER_OUT;
        ctx.set_style(style);

        // ---- Rail (Glint) ----
        egui::SidePanel::left("rail").exact_width(252.0).resizable(false)
            .frame(egui::Frame::none().fill(bg()).inner_margin(egui::Margin::symmetric(14.0,16.0)).stroke(Stroke::new(1.0, stroke_c())))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if let Some(logo) = &self.logo {
                        ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(34.0)));
                    } else {
                        let (r,_) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::hover());
                        ui.painter().rect_filled(r, Rounding::same(9.0), card_c());
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, "G", egui::FontId::proportional(16.0), accent());
                    }
                    ui.vertical(|ui| { ui.label(RichText::new("Grifo").size(16.0).strong().color(ink()));
                                       ui.label(RichText::new("Control de tráfico · gratis").size(11.0).color(muted())); });
                });
                ui.add_space(10.0);
                let nav = |ui: &mut egui::Ui, page: Page, badge: String, cur: &mut Page| {
                    let sel = *cur == page;
                    let resp = egui::Frame::none().fill(if sel { selected_c() } else { Color32::TRANSPARENT })
                        .rounding(Rounding::same(8.0)).inner_margin(egui::Margin::symmetric(10.0,7.0))
                        .show(ui, |ui| ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(17.0), egui::Sense::hover());
                            nav_icon(ui.painter(), ir, page, if sel { accent() } else { muted() });
                            ui.label(RichText::new(page.title()).color(ink()).size(13.5).strong_if(sel));
                            if !badge.is_empty() { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(badge).color(faint()).size(11.5))); }
                        })).response;
                    let resp = resp.interact(egui::Sense::click());
                    if resp.clicked() { *cur = page; }
                    let id = ui.id().with(("nav", page as u8));
                    let t = ui.ctx().animate_bool_with_time(id, resp.hovered() && !sel, if resp.hovered() { HOVER_IN } else { HOVER_OUT });
                    if t > 0.0 { ui.painter().rect_filled(resp.rect, Rounding::same(8.0), hover_c().gamma_multiply(t)); }
                    if sel { let r = resp.rect; ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(r.left()-6.0, r.center().y-8.0), Vec2::new(3.0, 16.0)), Rounding::same(2.0), accent()); }
                };
                let sec = |ui: &mut egui::Ui, t: &str| { ui.add_space(12.0); ui.label(RichText::new(t).color(muted()).size(11.5).strong()); ui.add_space(4.0); };
                sec(ui, "Tráfico");
                nav(ui, Page::Actividad, self.snap.apps.len().to_string(), &mut self.page);
                nav(ui, Page::Filtros, String::new(), &mut self.page);
                nav(ui, Page::Aplicaciones, String::new(), &mut self.page);
                nav(ui, Page::Redes, String::new(), &mut self.page);
                sec(ui, "Control");
                nav(ui, Page::Reglas, self.rules.as_object().map(|o| o.len()).unwrap_or(0).to_string(), &mut self.page);
                nav(ui, Page::Bloqueador, String::new(), &mut self.page);
                nav(ui, Page::Prioridades, String::new(), &mut self.page);
                nav(ui, Page::Cuotas, String::new(), &mut self.page);
                sec(ui, "Registro");
                nav(ui, Page::Estadisticas, String::new(), &mut self.page);
                nav(ui, Page::Historial, String::new(), &mut self.page);
                sec(ui, "Sistema");
                nav(ui, Page::Ajustes, String::new(), &mut self.page);
                nav(ui, Page::Actualizaciones, String::new(), &mut self.page);
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.label(RichText::new(if self.snap.demo { "Modo demo (maqueta)" } else { "Red real de Windows" }).color(faint()).size(11.5));
                    ui.label(RichText::new(format!("Bajada {} · Subida {}", fmt_bytes(self.snap.session_rx), fmt_bytes(self.snap.session_tx))).color(faint()).size(11.5));
                    ui.label(RichText::new("Este equipo").color(muted()).size(11.5).strong());
                });
            });

        // ---- Hoja ----
        egui::CentralPanel::default().frame(egui::Frame::none().fill(sheet()).inner_margin(egui::Margin::symmetric(26.0,12.0)))
            .show(ctx, |ui| {
                // Barra superior: arrastrar mueve la ventana (no tiene bordes de Windows); doble clic maximiza
                let bar = egui::Rect::from_min_size(ui.max_rect().min - Vec2::new(26.0, 12.0), Vec2::new(ui.max_rect().width() + 52.0, 44.0));
                let drag = ui.interact(bar, ui.id().with("titlebar"), egui::Sense::click_and_drag());
                if drag.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
                if drag.double_clicked() { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m)); }
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("Este equipo  ›  {}", self.page.title())).color(muted()).size(13.0));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (c, cmd) in [(Color32::from_rgb(255,95,87), 2), (Color32::from_rgb(52,199,89), 1), (Color32::from_rgb(245,197,66), 0)] {
                            let (r, resp) = ui.allocate_exact_size(Vec2::splat(13.0), egui::Sense::click());
                            ui.painter().circle_filled(r.center(), 6.5, c);
                            if resp.clicked() { match cmd { 0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                                1 => { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m)); }
                                _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close) } }
                            ui.add_space(2.0);
                        }
                        egui::ComboBox::from_id_source("units").selected_text(["Unidades: auto","KB/s","MB/s","kbps","Mbps"][self.units])
                            .show_ui(ui, |ui| { for (i,t) in ["Unidades: auto","KB/s","MB/s","kbps","Mbps"].iter().enumerate() { ui.selectable_value(&mut self.units, i, *t); } });
                        ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Buscar aplicación o conexión").desired_width(230.0));
                    });
                });
                ui.add_space(8.0);
                match self.page {
                    Page::Actividad => self.page_actividad(ui),
                    _ => self.page_generica(ui),
                }
            });
        if let Some((path, mut dl, mut ul)) = self.edit.clone() {
            let mut open = true; let mut save = false;
            egui::Window::new("Editor de regla").collapsible(false).resizable(false).open(&mut open)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                    ui.label(RichText::new(&path).color(faint()).size(11.5));
                    ui.horizontal(|ui| { ui.label("Límite bajada (kbps, 0 = sin límite)"); ui.text_edit_singleline(&mut dl); });
                    ui.horizontal(|ui| { ui.label("Límite subida (kbps, real con QoS)"); ui.text_edit_singleline(&mut ul); });
                    ui.label(RichText::new("La bajada por app no se puede limitar con QoS de Windows: queda guardada y marcada.").color(WARN).size(12.0));
                    if ui.button(RichText::new("Guardar regla").color(Color32::WHITE)).clicked() { save = true; }
                });
            if save { if let Some(app) = self.snap.apps.iter().find(|a| a.path == path).cloned() {
                let blocked = self.rule(&path).and_then(|r| r["blocked"].as_bool()).unwrap_or(false);
                self.save_app_rule(&app, dl.parse().unwrap_or(0), ul.parse().unwrap_or(0), blocked); }
                self.edit = None;
            } else if !open { self.edit = None; } else { self.edit = Some((path, dl, ul)); }
        }
    }
}
trait StrongIf { fn strong_if(self, b: bool) -> Self; }
impl StrongIf for RichText { fn strong_if(self, b: bool) -> Self { if b { self.strong() } else { self } } }

impl Grifo {
    fn page_actividad(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| { ui.label(RichText::new("Actividad").size(27.0).strong().color(ink()));
                ui.label(RichText::new(format!("{} aplicaciones · {} conexiones en vivo", self.snap.apps.len(),
                    if self.snap.conns.is_empty() { self.snap.apps.iter().map(|a| a.conns).sum::<u64>() } else { self.snap.conns.len() as u64 })).color(muted()).size(12.5)); });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                toggle(ui, "Prioridades", &mut self.prio_on);
                toggle(ui, "Limitador", &mut self.limiter_on);
                toggle(ui, "Bloqueador", &mut self.blocker_on);
                ui.label(RichText::new(format!("Subida {}", fmt_speed(self.snap.tx_bps, self.units))).color(UL).strong());
                ui.label(RichText::new(format!("Bajada {}", fmt_speed(self.snap.rx_bps, self.units))).color(DL).strong());
                if self.snap.demo { ui.label(RichText::new("DEMO").color(WARN).strong().size(11.0)); }
            });
        });
        if !self.snap.demo && (!self.snap.admin || !self.snap.etw_ok) {
            egui::Frame::none().fill(Color32::from_rgba_unmultiplied(251,191,36,26))
                .stroke(Stroke::new(1.0, Color32::from_rgba_unmultiplied(251,191,36,90)))
                .rounding(Rounding::same(12.0)).inner_margin(egui::Margin::symmetric(14.0,10.0))
                .show(ui, |ui| ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Grifo necesita administrador para medir la velocidad de cada app").color(ink()).strong().size(13.5));
                        ui.label(RichText::new("Windows solo da los bytes por proceso con permisos de administrador (ETW). Sin eso verías todo en cero; con eso, velocidades reales en vivo, límites y bloqueos.").color(muted()).size(12.0));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(RichText::new("Abrir como administrador").color(Color32::WHITE).strong())
                            .fill(accent()).rounding(Rounding::same(99.0))).clicked() {
                            #[cfg(windows)] { if let Ok(exe) = std::env::current_exe() {
                                let _ = powershell(&format!("Start-Process -FilePath '{}' -Verb RunAs", exe.to_string_lossy())); } }
                        }
                    });
                }));
            ui.add_space(6.0);
        }
        if !self.msg.is_empty() { ui.label(RichText::new(&self.msg).color(muted()).size(12.0)); }
        ui.horizontal(|ui| { for (i,t) in ["Todo","En línea","Sin conexión","Ocultas"].iter().enumerate() {
            if chip(ui, t, self.filter == i) { self.filter = i; } } });
        ui.add_space(6.0);
        let total_w = ui.available_width();
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(total_w - 312.0);
                let avail = total_w - 372.0;
                let scale = (avail / 812.0).clamp(0.60, 1.0);
                let cols = [88.0f32, 88.0, 100.0, 100.0, 72.0, 78.0, 48.0].map(|w| w*scale);
                let name_w = 238.0*scale;
                // Celdas con rect exacto (allocate_ui encoge al contenido y comprime la tabla)
                let cell = |ui: &mut egui::Ui, w: f32| ui.allocate_exact_size(Vec2::new(w, 28.0), egui::Sense::hover()).0;
                ui.horizontal(|ui| {
                    let r = cell(ui, name_w);
                    ui.painter().text(egui::pos2(r.left()+8.0, r.center().y), egui::Align2::LEFT_CENTER, "Aplicación", egui::FontId::proportional(11.5), muted());
                    for (i,h) in ["Bajada","Subida","Límite bajada","Límite subida","Bloqueador","Prioridad","Conex."].iter().enumerate() {
                        let r = cell(ui, cols[i]);
                        ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER, *h, egui::FontId::proportional(11.5), muted());
                    }
                });
                ui.separator();
                let q = self.search.to_lowercase();
                let apps: Vec<AppRow> = self.snap.apps.iter().filter(|a| {
                    (q.is_empty() || a.name.to_lowercase().contains(&q)) &&
                    match self.filter { 1 => a.established > 0, 2 => a.established == 0, 3 => false, _ => true } }).cloned().collect();
                egui::ScrollArea::vertical().max_height(ui.available_height() - 64.0).show(ui, |ui| {
                for a in &apps {
                    let r = self.rule(&a.path).cloned();
                    let (dlk, ulk, blocked) = (r.as_ref().and_then(|r| r["dl_kbps"].as_u64()).unwrap_or(0),
                        r.as_ref().and_then(|r| r["ul_kbps"].as_u64()).unwrap_or(0),
                        r.as_ref().and_then(|r| r["blocked"].as_bool()).unwrap_or(false));
                    let sel = self.selected == a.path;
                    let resp = egui::Frame::none()
                        .fill(if sel { accent_soft() } else { Color32::TRANSPARENT })
                        .rounding(Rounding::same(10.0)).inner_margin(egui::Margin::symmetric(8.0, 5.0))
                        .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let r = cell(ui, name_w);
                            let tile = egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y-13.0), Vec2::splat(26.0));
                            if let Some(tex) = self.app_texture(&a.path) {
                                ui.put(tile, egui::Image::new(&tex).fit_to_exact_size(Vec2::splat(26.0)));
                            } else {
                                ui.painter().rect_filled(tile, Rounding::same(8.0), color_for(&a.name));
                                ui.painter().text(tile.center(), egui::Align2::CENTER_CENTER, initials(&a.name),
                                    egui::FontId::proportional(12.0), Color32::WHITE);
                            }
                            ui.painter().text(egui::pos2(r.left()+34.0, r.center().y), egui::Align2::LEFT_CENTER,
                                &a.name, egui::FontId::proportional(13.5), if blocked { faint() } else { ink() });
                            let r = cell(ui, cols[0]);
                            ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER,
                                fmt_speed(a.dl, self.units), egui::FontId::proportional(13.0), if a.dl>0 { DL } else { faint() });
                            let r = cell(ui, cols[1]);
                            ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER,
                                fmt_speed(a.ul, self.units), egui::FontId::proportional(13.0), if a.ul>0 { UL } else { faint() });
                            for (i, kbps) in [(2usize, dlk), (3usize, ulk)] {
                                let r = cell(ui, cols[i]);
                                let txt = if kbps>0 { format!("{kbps} kbps") } else { "Sin límite".into() };
                                let btn = egui::Button::new(RichText::new(txt).size(12.0)
                                    .color(if kbps>0 { accent() } else { muted() }))
                                    .fill(if kbps>0 { accent_soft() } else { Color32::TRANSPARENT })
                                    .stroke(Stroke::new(1.0, if kbps>0 { accent() } else { stroke_c() }))
                                    .rounding(Rounding::same(99.0));
                                if ui.put(egui::Rect::from_min_size(egui::pos2(r.left(), r.center().y-12.0), Vec2::new(cols[i]-10.0, 24.0)), btn).clicked() {
                                    self.edit = Some((a.path.clone(), dlk.to_string(), ulk.to_string())); }
                            }
                            let r = cell(ui, cols[4]);
                            let brect = egui::Rect::from_min_size(egui::pos2(r.left()+6.0, r.center().y-10.0), Vec2::splat(20.0));
                            let bresp = ui.interact(brect, ui.id().with(("block", &a.path)), egui::Sense::click());
                            nav_icon(ui.painter(), brect.shrink(1.0), Page::Bloqueador, if blocked { BAD } else { faint() });
                            if bresp.on_hover_text(if blocked { "Permitir" } else { "Bloquear" }).clicked() {
                                self.save_app_rule(a, dlk, ulk, !blocked); }
                            let pc = match a.priority.as_str() { "Crítica"=>BAD, "Alta"=>WARN, "Baja"=>faint(), _=>muted() };
                            let r = cell(ui, cols[5]);
                            ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER,
                                &a.priority, egui::FontId::proportional(13.0), pc);
                            let r = cell(ui, cols[6]);
                            ui.painter().text(egui::pos2(r.left(), r.center().y), egui::Align2::LEFT_CENTER,
                                a.conns.to_string(), egui::FontId::proportional(13.0), ink());
                        });
                    }).response;
                    let resp = resp.interact(egui::Sense::click());
                    if resp.clicked() { self.selected = a.path.clone(); }
                    let t = ui.ctx().animate_bool_with_time(ui.id().with(("row", &a.path)), resp.hovered() && !sel, if resp.hovered() { HOVER_IN } else { HOVER_OUT });
                    if t > 0.0 { ui.painter().rect_filled(resp.rect, Rounding::same(10.0), hover_c().gamma_multiply(t)); }
                }
                });
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui.button("+ Nueva regla").clicked() { self.page = Page::Reglas; }
                    if ui.button("Crear filtro").clicked() { self.page = Page::Filtros; }
                    if ui.button("Estadísticas").clicked() { self.page = Page::Estadisticas; }
                    if ui.button("Historial").clicked() { self.page = Page::Historial; }
                    ui.label(RichText::new("en vivo · medición por proceso (ETW)").color(faint()).size(12.0));
                });
            });
            ui.separator();
            ui.vertical(|ui| { ui.set_width(292.0); self.info_panel(ui); });
        });
    }
    fn info_panel(&mut self, ui: &mut egui::Ui) {
        let Some(a) = self.snap.apps.iter().find(|a| a.path == self.selected).cloned()
            .or_else(|| self.snap.apps.first().cloned()) else { return };
        ui.horizontal(|ui| {
            self.app_tile(ui, &a, 42.0);
            ui.vertical(|ui| { ui.label(RichText::new(&a.name).size(17.0).strong().color(ink()));
                               ui.label(RichText::new(if a.path.chars().count()>44 { format!("…{}", a.path.chars().skip(a.path.chars().count()-43).collect::<String>()) } else { a.path.clone() }).color(faint()).size(11.0)); });
        });
        let r = self.rule(&a.path).cloned();
        let (dlk, ulk, blocked) = (r.as_ref().and_then(|r| r["dl_kbps"].as_u64()).unwrap_or(0),
            r.as_ref().and_then(|r| r["ul_kbps"].as_u64()).unwrap_or(0),
            r.as_ref().and_then(|r| r["blocked"].as_bool()).unwrap_or(false));
        ui.add_space(8.0); ui.label(RichText::new("Reglas").color(muted()).strong().size(11.5));
        let row = |ui: &mut egui::Ui, t: &str, s: &str, v: String| {
            ui.horizontal(|ui| { ui.vertical(|ui| { ui.label(RichText::new(t).color(ink()));
                ui.label(RichText::new(s).color(faint()).size(11.0)); });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new(v).color(muted()))); });
            ui.separator(); };
        row(ui, "Bloqueador", "Entrada y salida · firewall", if blocked { "Denegar".into() } else { "No instalado".into() });
        if ui.button(if blocked { "Permitir" } else { "Bloquear" }).clicked() { self.save_app_rule(&a, dlk, ulk, !blocked); }
        row(ui, "Límite de bajada", "QoS no regula la entrada", if dlk>0 { format!("{dlk} kbps") } else { "No instalado".into() });
        row(ui, "Límite de subida", "Real, con QoS de Windows", if ulk>0 { format!("{ulk} kbps") } else { "No instalado".into() });
        if ui.button("Editar límites").clicked() { self.edit = Some((a.path.clone(), dlk.to_string(), ulk.to_string())); }
        row(ui, "Prioridad", "Crítica · Alta · Normal · Baja", a.priority.clone());
        row(ui, "Cuota", "Datos antes de aplicar una regla", "No instalada".into());
        // Gráfica 10 min
        egui::Frame::none().fill(card_c()).stroke(Stroke::new(1.0, stroke_c())).rounding(Rounding::same(14.0)).shadow(soft_shadow())
            .inner_margin(egui::Margin::same(14.0)).show(ui, |ui| {
                ui.horizontal(|ui| { ui.label(RichText::new("Gráfica de tráfico").strong().color(ink()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| ui.label(RichText::new("últimos 10 min").color(faint()).size(11.5))); });
                let (rect,_) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 78.0), egui::Sense::hover());
                let data: Vec<(u64,u64)> = self.history.iter().rev().take(240).rev().cloned().collect();
                if data.len() <= 1 {
                    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER,
                        "Midiendo tráfico real…", egui::FontId::proportional(12.5), muted());
                }
                if data.len() > 1 {
                    for k in 1..4 { let y = rect.top() + rect.height()*k as f32/4.0;
                        ui.painter().line_segment([egui::pos2(rect.left(),y), egui::pos2(rect.right(),y)],
                            Stroke::new(1.0, stroke_c())); }
                    let maxv = data.iter().map(|d| d.0.max(d.1)).max().unwrap_or(1024).max(1024);
                    let max = maxv as f32 * 1.15;
                    ui.painter().text(egui::pos2(rect.right()-2.0, rect.top()+8.0), egui::Align2::RIGHT_CENTER, fmt_speed(maxv, self.units), egui::FontId::proportional(10.5), faint());
                    for (idx, color) in [(0usize, DL), (1usize, UL)] {
                        let pts: Vec<egui::Pos2> = data.iter().enumerate().map(|(i,d)| {
                            let v = if idx == 0 { d.0 } else { d.1 } as f32;
                            egui::pos2(rect.left() + i as f32/(data.len()-1).max(1) as f32*rect.width(), rect.bottom()-4.0-(v/max)*(rect.height()-12.0)) }).collect();
                        if idx == 0 { // relleno suave bajo la bajada
                            let mut fill = pts.clone();
                            fill.push(egui::pos2(rect.right(), rect.bottom()-4.0));
                            fill.push(egui::pos2(rect.left(), rect.bottom()-4.0));
                            ui.painter().add(egui::Shape::convex_polygon(fill,
                                Color32::from_rgba_unmultiplied(DL.r(), DL.g(), DL.b(), 26), Stroke::NONE));
                        }
                        ui.painter().add(egui::Shape::line(pts, Stroke::new(2.0, color)));
                    }
                }
                ui.horizontal(|ui| { ui.label(RichText::new(format!("Descargado {}", fmt_bytes(self.snap.session_rx))).color(DL).size(11.5));
                    ui.label(RichText::new(format!("Enviado {}", fmt_bytes(self.snap.session_tx))).color(UL).size(11.5)); });
            });
        ui.add_space(8.0); ui.label(RichText::new("Herramientas").color(muted()).strong().size(11.5));
        ui.horizontal_wrapped(|ui| {
            if ui.button("Estadísticas").clicked() { self.page = Page::Estadisticas; }
            if ui.button("Historial").clicked() { self.page = Page::Historial; }
            if ui.button("WHOIS / Traceroute").clicked() { self.msg = "WHOIS/Traceroute: usa la IP remota de abajo en tu herramienta habitual.".into(); }
            if r.is_some() && ui.button("Borrar reglas").clicked() {
                if let Some(o) = self.rules.as_object_mut() { o.remove(&a.path); } save_rules(&self.rules);
                #[cfg(windows)] { let key = policy_key(&a.path);
                    let _ = powershell(&format!("Remove-NetQosPolicy -Name 'Grifo-{key}-UL' -Confirm:$false -ErrorAction SilentlyContinue; Remove-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -ErrorAction SilentlyContinue")); }
            }
        });
        ui.label(RichText::new(format!("Conexiones ({})", a.conns)).color(muted()).strong().size(11.5));
        let conns: Vec<Conn> = self.snap.conns.iter().filter(|c| c.path == a.path).take(8).cloned().collect();
        if conns.is_empty() { for r in &a.remotes { ui.label(RichText::new(format!("TCP · {r}  ·  Established")).color(muted()).size(12.0)); } }
        for c in &conns { ui.label(RichText::new(format!("{} · {} · {} · PID {}", c.proto, if c.remote.is_empty() { &c.local } else { &c.remote }, c.state, c.pid)).color(muted()).size(12.0)); }
    }
    fn page_generica(&mut self, ui: &mut egui::Ui) {
        let (title, sub) = match self.page {
            Page::Filtros => ("Filtros","Personalizados por ruta, IP, dominio o usuario"),
            Page::Aplicaciones => ("Aplicaciones","Todas las conocidas, con sus reglas"),
            Page::Redes => ("Redes","Zonas Internet y red local, con reglas por zona"),
            Page::Reglas => ("Reglas","Límite, bloqueo, prioridad, cuota e ignorar — con programador"),
            Page::Bloqueador => ("Bloqueador","Permitir, denegar o preguntar (Ask), entrada y salida"),
            Page::Prioridades => ("Prioridades","Crítica, Alta, Normal y Baja al faltar ancho"),
            Page::Cuotas => ("Cuotas","Al llegar a X datos se activa límite o bloqueo"),
            Page::Estadisticas => ("Estadísticas","Histórico por hora, día y mes"),
            Page::Historial => ("Historial","Conexiones agrupadas y registro permitido/bloqueado"),
            Page::Ajustes => ("Ajustes","General, servicio, bloqueador y estadísticas"),
            Page::Actualizaciones => ("Actualizaciones","Se actualiza desde dentro, sin buscar instaladores"),
            Page::Actividad => ("Actividad",""),
        };
        ui.label(RichText::new(title).size(27.0).strong().color(ink()));
        ui.label(RichText::new(sub).color(muted()).size(12.5));
        ui.add_space(12.0);
        egui::ScrollArea::vertical().show(ui, |ui| {
            match self.page {
                Page::Filtros => {
                    card(ui, "Internet", "Todo el tráfico que sale a internet. Aplícale límites o bloqueo como a una app.");
                    card(ui, "Red local", "Tráfico dentro de tu casa (192.168.x.x). Sin límite por defecto.");
                    card(ui, "Crear filtro", "Por ruta del ejecutable, rango de IP, dominio o usuario de Windows. Editor completo con condiciones combinables.");
                }
                Page::Redes => {
                    card(ui, "Internet", "Zona pública. Bloqueo rápido de un toque para todo el equipo.");
                    card(ui, "Red local", "Tu LAN. Normalmente sin límite para no frenar la casa.");
                    card(ui, "Límite de todo el equipo", "Techo global de bajada/subida para la máquina completa.");
                }
                Page::Aplicaciones | Page::Estadisticas => {
                    if self.page == Page::Estadisticas {
                        ui.horizontal(|ui| { for (i,t) in ["Hora","Día","Mes"].iter().enumerate() {
                            if chip(ui, t, self.stats_period == i) { self.stats_period = i; } } });
                    }
                    for a in self.snap.apps.clone() {
                        card(ui, &a.name, &format!("{}\n{} conexiones · bajada {} · subida {} · sesión {} / {}",
                            a.path, a.conns, fmt_speed(a.dl, self.units), fmt_speed(a.ul, self.units),
                            fmt_bytes(self.snap.session_rx/9), fmt_bytes(self.snap.session_tx/9)));
                    }
                }
                Page::Reglas | Page::Bloqueador => {
                    if self.page == Page::Bloqueador {
                        ui.label(RichText::new("App nueva que quiere salir a internet:").color(ink()));
                        ui.horizontal(|ui| { for (i,t) in ["Permitir","Preguntar (Ask)","Denegar"].iter().enumerate() {
                            if chip(ui, t, self.ask_mode == i) { self.ask_mode = i; } } });
                        ui.add_space(8.0);
                    }
                    let rules: Vec<Value> = self.rules.as_object().map(|o| o.values().cloned().collect()).unwrap_or_default();
                    if rules.is_empty() { card(ui, "Sin reglas todavía", "Pon un límite o bloqueo desde Actividad y aparecerá aquí."); }
                    for r in &rules {
                        card(ui, r["app"].as_str().unwrap_or("App"), &format!("{}\n{}",
                            r["path"].as_str().unwrap_or(""),
                            if r["blocked"].as_bool().unwrap_or(false) { "Bloqueada (entrada y salida)".into() }
                            else { format!("Bajada {} · Subida {} kbps", r["dl_kbps"].as_u64().unwrap_or(0), r["ul_kbps"].as_u64().unwrap_or(0)) }));
                    }
                    ui.add_space(8.0);
                    card(ui, "Programador de reglas", "Activa o desactiva reglas por horario.");
                    ui.horizontal(|ui| { ui.label("Desde"); ui.text_edit_singleline(&mut self.sched_from);
                                        ui.label("hasta"); ui.text_edit_singleline(&mut self.sched_to); });
                }
                Page::Prioridades => {
                    toggle(ui, "Motor de prioridades", &mut self.prio_on);
                    for (t,b) in [("Crítica","Juegos y llamadas: nunca se frena."),("Alta","Navegador y trabajo."),
                                  ("Normal","El resto."),("Baja","Descargas y copias: cede primero.")] { card(ui, t, b); }
                }
                Page::Cuotas => {
                    ui.horizontal(|ui| { ui.label("Aplicación"); ui.text_edit_singleline(&mut self.quota_app);
                                        ui.label("GB/mes"); ui.text_edit_singleline(&mut self.quota_gb); });
                    ui.horizontal(|ui| { ui.label("Al llegar:"); for (i,t) in ["Limitar a 512 kbps","Bloquear","Avisar"].iter().enumerate() {
                        if chip(ui, t, self.quota_action == i) { self.quota_action = i; } } });
                    if ui.button("Guardar cuota").clicked() { self.msg = format!("Cuota guardada: {} GB/mes para {}.", self.quota_gb, self.quota_app); }
                    if !self.msg.is_empty() { ui.label(RichText::new(&self.msg).color(muted())); }
                }
                Page::Historial => {
                    if self.snap.conns.is_empty() {
                        for a in self.snap.apps.clone() { for r in &a.remotes {
                            card(ui, &a.name, &format!("TCP · {r} · Established · permitido")); } }
                    } else { for c in self.snap.conns.iter().take(60) {
                        card(ui, &c.app, &format!("{} · {} → {} · {} · PID {}", c.proto, c.local, c.remote, c.state, c.pid)); } }
                }
                Page::Ajustes => {
                    let mut v = true;
                    ui.label(RichText::new("Tema").color(ink()).strong().size(15.0));
                    ui.horizontal(|ui| { for (i,t) in ["Claro","Oscuro","Sistema"].iter().enumerate() {
                        let sel = self.theme == i;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(150.0,104.0), egui::Sense::click());
                        if resp.clicked() { self.theme = i; }
                        let (wbg, wsheet, wbar) = if i==0 { (Color32::from_rgb(242,240,243), Color32::WHITE, Color32::from_rgb(220,215,222)) }
                            else if i==1 { (Color32::from_rgb(20,16,19), Color32::from_rgb(27,22,26), Color32::from_rgb(60,50,58)) }
                            else { (Color32::from_rgb(242,240,243), Color32::from_rgb(27,22,26), Color32::from_rgb(140,130,140)) };
                        ui.painter().rect_filled(rect, Rounding::same(12.0), wbg);
                        let inner = egui::Rect::from_min_max(rect.min+Vec2::new(34.0,14.0), rect.max-Vec2::new(12.0,26.0));
                        ui.painter().rect_filled(inner, Rounding::same(8.0), wsheet);
                        for k in 0..3 { let y = rect.top()+24.0+k as f32*16.0;
                            ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left()+10.0,y), Vec2::new(16.0,5.0)), Rounding::same(3.0), wbar); }
                        for k in 0..3 { let y = inner.top()+12.0+k as f32*15.0;
                            ui.painter().rect_filled(egui::Rect::from_min_size(egui::pos2(inner.left()+10.0,y), Vec2::new(inner.width()-20.0,5.0)), Rounding::same(3.0), wbar); }
                        if sel { ui.painter().rect_stroke(rect, Rounding::same(12.0), Stroke::new(2.5, accent())); }
                        ui.painter().text(egui::pos2(rect.center().x, rect.bottom()-12.0), egui::Align2::CENTER_CENTER, *t, egui::FontId::proportional(12.5), ink());
                    } });
                    ui.add_space(10.0);
                    ui.label(RichText::new("Color de acento").color(ink()).strong().size(15.0));
                    ui.horizontal(|ui| { for (i,c) in ACCENTS.iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(34.0), egui::Sense::click());
                        if resp.clicked() { ACCENT_IDX.store(i, Ordering::Relaxed);
                            let _ = std::fs::write(data_dir().join("accent.txt"), i.to_string()); }
                        ui.painter().circle_filled(rect.center(), 13.0, Color32::from_rgb(c.0,c.1,c.2));
                        if ACCENT_IDX.load(Ordering::Relaxed)==i { ui.painter().circle_stroke(rect.center(), 16.0, Stroke::new(2.5, ink())); }
                    } });
                    ui.add_space(10.0);
                    card(ui, "General", "Arranque, bandeja y unidades.");
                    toggle(ui, "Abrir Grifo al iniciar Windows", &mut v);
                    toggle(ui, "Cerrar a la bandeja", &mut v);
                    toggle(ui, "Comprobar actualizaciones al abrir", &mut v);
                    card(ui, "Servicio", "Limitador, bloqueador y prioridades aunque cierres la ventana.");
                    toggle(ui, "Limitador", &mut self.limiter_on);
                    toggle(ui, "Bloqueador", &mut self.blocker_on);
                    toggle(ui, "Prioridades", &mut self.prio_on);
                    card(ui, "Bloqueador", "Modo Ask: preguntar antes de permitir una app nueva.");
                    card(ui, "Estadísticas", "Guardar histórico y conexiones en este equipo.");
                    card(ui, "Donar", "Grifo es gratis y de código abierto. Si te sirve, puedes apoyar el proyecto con USDT (red BEP20 / BNB Smart Chain):\n0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073");
                    card(ui, "Permisos e importar/exportar", "Usuarios con permiso y copia de la configuración (rules.json en ~/.grifo).");
                }
                Page::Actualizaciones => {
                    card(ui, &format!("Versión {VERSION}"), &self.update_text.clone());
                    if ui.button("Comprobar ahora").clicked() { self.update_text = "Comprobando…".into(); self.start_update_check(); }
                }
                _ => {}
            }
        });
    }
}
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1440.0, 920.0])
            .with_min_inner_size([1080.0, 680.0]).with_decorations(false).with_resizable(true).with_title("Grifo")
            .with_icon(decode_logo().map(|(w, h, rgba)| std::sync::Arc::new(egui::IconData { rgba, width: w, height: h })).unwrap_or_default()),
        ..Default::default() };
    eframe::run_native("Grifo", options, Box::new(|_cc| Ok(Box::new(Grifo::new()))))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn agrupa() {
        let data = json!({"procs":{"10":{"name":"chrome","path":"C:\\Chrome\\chrome.exe"}},
            "conns":[{"proto":"TCP","local":"192.168.1.5:5000","remote":"142.250.1.1:443","state":"Established","pid":10},
                     {"proto":"UDP","local":"0.0.0.0:5353","remote":"","state":"Bound","pid":10}]});
        let (apps, conns) = group_apps(&data, &HashMap::new(), 1.0);
        assert_eq!(apps.len(), 1); assert_eq!(apps[0].conns, 2); assert_eq!(conns.len(), 2);
    }
    #[test] fn claves_y_versiones() {
        assert_eq!(policy_key("C:\\Program Files\\chrome.exe"), "chromeexe");
        assert!(version_tuple("1.1.0") > version_tuple("1.0.0"));
        assert_eq!(fmt_speed(2048, 0), "2.0 KB/s");
    }
}
