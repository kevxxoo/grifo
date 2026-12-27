//! Backend de Windows: instantánea de conexiones/procesos con PowerShell (cada 1,5 s, en hilo aparte),
//! bytes por proceso con ETW (Microsoft-Windows-Kernel-Network), límite de subida y prioridad (DSCP)
//! con QoS, y bloqueo con el Firewall de Windows. La bajada por app no se puede limitar con QoS.
use serde_json::Value;
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
#[cfg(windows)]
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

pub const VERSION: &str = "1.3.3";
pub const UPDATE_REPO: &str = "kevxxoo/grifo";

#[derive(Clone, Default, Debug)]
pub struct AppRow {
    pub name: String, pub path: String, pub pid: i64,
    pub dl: u64, pub ul: u64,                // B/s
    pub rx_bytes: u64, pub tx_bytes: u64,    // bytes del intervalo
    pub lan_rx: u64, pub lan_tx: u64,        // bytes del intervalo dentro de la red local
    pub conns: u64, pub established: u64, pub remotes: Vec<String>,
    pub score: u64, // tráfico reciente suavizado (orden estable tipo NetLimiter)
}
#[derive(Clone, Default, Debug)]
pub struct Conn { pub app: String, pub path: String, pub pid: i64, pub proto: String, pub local: String, pub remote: String, pub state: String }
#[derive(Clone, Default, Debug)]
pub struct Snapshot {
    pub apps: Vec<AppRow>, pub conns: Vec<Conn>,
    pub rx_bps: u64, pub tx_bps: u64, pub lan_rx_bps: u64, pub lan_tx_bps: u64,
    pub interval_rx: u64, pub interval_tx: u64, pub interval_lan: [u64; 2],
    pub session_rx: u64, pub session_tx: u64,
    pub admin: bool, pub demo: bool, pub etw_ok: bool, pub took_ms: u64, pub seq: u64,
}

pub fn quiet(cmd: &mut Command) {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let _ = cmd;
}
pub fn powershell(script: &str) -> Result<String, String> {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).stdout(Stdio::piped()).stderr(Stdio::piped());
    quiet(&mut c);
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() { Ok(String::from_utf8_lossy(&out.stdout).to_string()) }
    else { Err(String::from_utf8_lossy(&out.stderr).trim().lines().next().unwrap_or("error").chars().take(160).collect()) }
}
pub fn policy_key(path: &str) -> String {
    let b = path.rsplit(['\\', '/']).next().unwrap_or(path);
    let c: String = b.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    if c.is_empty() { "app".into() } else { c }
}
pub fn safe_path(path: &str) -> bool {
    !path.is_empty() && !path.chars().any(|c| matches!(c, '\'' | '"' | ';' | '`' | '$' | '&' | '|' | '<' | '>' | '\n' | '\r'))
}


// ===== Red local vs Internet =====
pub fn is_private_v4(o: [u8; 4]) -> bool {
    o[0] == 10 || o[0] == 127 || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 192 && o[1] == 168)
        || (o[0] == 169 && o[1] == 254) || o == [0, 0, 0, 0] || o[0] >= 224 || (o[0] == 100 && (64..=127).contains(&o[1]))
}
pub fn is_private_v6(b: &[u8]) -> bool {
    if b.len() < 16 { return false; }
    let loop_or_any = b[..15].iter().all(|x| *x == 0);
    let mapped = b[..10].iter().all(|x| *x == 0) && b[10] == 0xff && b[11] == 0xff;
    loop_or_any || (b[0] == 0xfe && (b[1] & 0xc0) == 0x80) || (b[0] & 0xfe) == 0xfc || b[0] == 0xff
        || (mapped && is_private_v4([b[12], b[13], b[14], b[15]]))
}
/// Dirección remota "ip:puerto" (IPv6 sin corchetes, como la da PowerShell) → ¿red local?
pub fn remote_is_lan(remote: &str) -> bool {
    let host = match remote.rsplit_once(':') { Some((h, _)) => h, None => remote };
    let host = host.trim_matches(['[', ']']);
    if let Ok(ip) = host.parse::<std::net::Ipv4Addr>() { return is_private_v4(ip.octets()); }
    if let Ok(ip) = host.parse::<std::net::Ipv6Addr>() { return is_private_v6(&ip.octets()); }
    false
}
pub fn remote_port(remote: &str) -> Option<u16> { remote.rsplit_once(':').and_then(|(_, p)| p.parse().ok()) }
pub fn meaningful_remote(remote: &str) -> bool {
    !remote.is_empty() && !remote.starts_with("0.0.0.0") && !remote.starts_with("::") && !remote.starts_with("127.") && remote != "::1:0"
}

// ===== ETW: bytes reales por proceso =====
// Valor: [bajada, subida, bajada LAN, subida LAN]
static ETW_BYTES: std::sync::Mutex<Option<HashMap<u32, [u64; 4]>>> = std::sync::Mutex::new(None);
pub static ETW_OK: AtomicBool = AtomicBool::new(false);
/// La ventana está visible (no minimizada ni en bandeja). Como Glint: sin
/// ventana no hay repintado y la medición baja a ritmo de fondo.
pub static UI_VISIBLE: AtomicBool = AtomicBool::new(true);
fn etw_drain() -> HashMap<u32, [u64; 4]> { ETW_BYTES.lock().map(|mut g| g.take().unwrap_or_default()).unwrap_or_default() }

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
        let sent = matches!(id, 10 | 26 | 42 | 58);
        let recv = matches!(id, 11 | 27 | 43 | 59);
        if !sent && !recv { return; }
        if r.UserDataLength < 8 || r.UserData.is_null() { return; }
        let data = std::slice::from_raw_parts(r.UserData as *const u8, r.UserDataLength as usize);
        let pid = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as u64;
        if pid == 0 || size == 0 { return; }
        // daddr/saddr siguen a PID y tamaño. Es red local si las dos direcciones son privadas.
        let v6 = matches!(id, 26 | 27 | 58 | 59);
        let lan = if !v6 && data.len() >= 16 {
            is_private_v4([data[8], data[9], data[10], data[11]]) && is_private_v4([data[12], data[13], data[14], data[15]])
        } else if v6 && data.len() >= 40 {
            is_private_v6(&data[8..24]) && is_private_v6(&data[24..40])
        } else { false };
        if let Ok(mut g) = ETW_BYTES.lock() {
            let e = g.get_or_insert_with(HashMap::new).entry(pid).or_insert([0; 4]);
            if recv { e[0] += size; if lan { e[2] += size; } } else { e[1] += size; if lan { e[3] += size; } }
        }
    }
    pub fn spawn() {
        std::thread::spawn(|| unsafe {
            // Nombre fijo: si quedó una sesión vieja (cierre forzado), se detiene y se vuelve a crear,
            // así no se acumulan sesiones de ETW (Windows admite pocas a la vez).
            let name: Vec<u16> = "GrifoNet\0".encode_utf16().collect();
            let props_size = std::mem::size_of::<EVENT_TRACE_PROPERTIES>();
            let mut buf = vec![0u8; props_size + name.len() * 2 + 1024];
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
            let mut rc = StartTraceW(&mut handle, name.as_ptr(), props);
            if rc == 183 {
                let snapshot = buf.clone();
                let _ = ControlTraceW(CONTROLTRACE_HANDLE { Value: 0 }, name.as_ptr(), props, EVENT_TRACE_CONTROL_STOP);
                buf.copy_from_slice(&snapshot);
                rc = StartTraceW(&mut handle, name.as_ptr(), buf.as_mut_ptr() as *mut EVENT_TRACE_PROPERTIES);
            }
            if rc != 0 { return; } // sin administrador: ETW_OK queda false y la UI lo explica
            let guid = GUID { data1: 0x7dd42a49, data2: 0x5329, data3: 0x4832, data4: [0x8d, 0xfd, 0x43, 0xd9, 0x79, 0x15, 0x3a, 0x88] };
            let rc = EnableTraceEx2(handle, &guid, EVENT_CONTROL_CODE_ENABLE_PROVIDER, TRACE_LEVEL_VERBOSE as u8, 0x30, 0, 0, std::ptr::null());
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


pub struct RawConn { pub proto: &'static str, pub local: String, pub remote: String, pub state: &'static str, pub pid: i64 }

pub fn group_raw(procs: &HashMap<i64, (String, String)>, raw: Vec<RawConn>, traffic: &HashMap<u32, [u64; 4]>, dt: f64) -> (Vec<AppRow>, Vec<Conn>) {
    let mut by: HashMap<String, AppRow> = HashMap::new();
    let mut out = Vec::with_capacity(raw.len());
    let info = |pid: i64| procs.get(&pid).cloned().unwrap_or_else(|| ("Sistema".into(), String::new()));
    for c in raw {
        let (name, path) = info(c.pid);
        let key = if path.is_empty() { name.clone() } else { path.clone() };
        let e = by.entry(key).or_insert_with(|| AppRow { name: name.clone(), path: path.clone(), pid: c.pid, ..Default::default() });
        e.conns += 1;
        if c.state == "Established" { e.established += 1; }
        if meaningful_remote(&c.remote) && e.remotes.len() < 6 && !e.remotes.iter().any(|r| r == &c.remote) { e.remotes.push(c.remote.clone()); }
        out.push(Conn { app: name, path, pid: c.pid, proto: c.proto.into(), local: c.local, remote: c.remote, state: c.state.into() });
    }
    for (pid, b) in traffic {
        let (name, path) = info(*pid as i64);
        let key = if path.is_empty() { name.clone() } else { path.clone() };
        let e = by.entry(key).or_insert_with(|| AppRow { name, path, pid: *pid as i64, ..Default::default() });
        e.rx_bytes += b[0]; e.tx_bytes += b[1]; e.lan_rx += b[2]; e.lan_tx += b[3];
        e.dl += (b[0] as f64 / dt) as u64;
        e.ul += (b[1] as f64 / dt) as u64;
    }
    let mut apps: Vec<AppRow> = by.into_values().collect();
    ordenar_actividad(&mut apps);
    out.sort_by(|a, b| a.app.cmp(&b.app));
    (apps, out)
}

#[allow(dead_code)]
pub fn group_apps(data: &Value, traffic: &HashMap<u32, [u64; 4]>, dt: f64) -> (Vec<AppRow>, Vec<Conn>) {
    let mut procs: HashMap<i64, (String, String)> = HashMap::new();
    if let Some(obj) = data["procs"].as_object() {
        for (pid, v) in obj {
            if let Ok(pid) = pid.parse::<i64>() {
                procs.insert(pid, (v["name"].as_str().unwrap_or("Sistema").into(), v["path"].as_str().unwrap_or("").into()));
            }
        }
    }
    let mut raw = Vec::new();
    if let Some(conns) = data["conns"].as_array() {
        for c in conns {
            raw.push(RawConn {
                proto: if c["proto"].as_str() == Some("UDP") { "UDP" } else { "TCP" },
                local: c["local"].as_str().unwrap_or("").into(),
                remote: c["remote"].as_str().unwrap_or("").into(),
                state: match c["state"].as_str() { Some("Established") => "Established", Some("Listen") => "Listen", Some("Bound") => "Bound", _ => "Other" },
                pid: c["pid"].as_i64().unwrap_or(0),
            });
        }
    }
    group_raw(&procs, raw, traffic, dt)
}


/// Orden de Actividad como NetLimiter: primero las apps con conexión/tráfico
/// en vivo, por tráfico (bajada+subida) descendente; las sin conexión, al
/// final. El tráfico se suaviza con una media reciente (EMA) para que la
/// lista no salte en cada refresco: una app solo cambia de puesto cuando el
/// cambio es claro y sostenido, no por un pico de un intervalo.
static SCORE_EMA: std::sync::Mutex<Option<HashMap<String, f64>>> = std::sync::Mutex::new(None);
pub fn ordenar_actividad(apps: &mut Vec<AppRow>) {
    if let Ok(mut g) = SCORE_EMA.lock() {
        let ema = g.get_or_insert_with(HashMap::new);
        let vivas: std::collections::HashSet<String> = apps.iter()
            .map(|a| if a.path.is_empty() { a.name.clone() } else { a.path.clone() }).collect();
        ema.retain(|k, v| { *v *= 0.85; vivas.contains(k) || *v > 64.0 });
        for a in apps.iter_mut() {
            let key = if a.path.is_empty() { a.name.clone() } else { a.path.clone() };
            let ahora = (a.dl + a.ul) as f64;
            let e = ema.entry(key).or_insert(ahora);
            *e = *e * 0.65 + ahora * 0.35;
            a.score = *e as u64;
        }
    }
    let con_conexion = |a: &AppRow| a.conns > 0 || a.dl + a.ul > 0;
    apps.sort_by(|a, b| con_conexion(b).cmp(&con_conexion(a))
        .then(b.score.cmp(&a.score))
        .then((b.dl + b.ul).cmp(&(a.dl + a.ul)))
        .then(b.conns.cmp(&a.conns))
        .then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
}

pub fn demo_snapshot(seq: u64) -> Snapshot {
    let base = [("chrome", "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe", 1843200u64, 92160u64, 24u64),
        ("Telegram", "C:\\Users\\Kevin\\AppData\\Roaming\\Telegram Desktop\\Telegram.exe", 245760, 61440, 6),
        ("uTorrent", "C:\\Program Files\\uTorrent\\uTorrent.exe", 5898240, 3145728, 148),
        ("Spotify", "C:\\Users\\Kevin\\AppData\\Roaming\\Spotify\\Spotify.exe", 409600, 8192, 9),
        ("Code", "C:\\Users\\Kevin\\AppData\\Local\\Programs\\Microsoft VS Code\\Code.exe", 122880, 45056, 12),
        ("svchost", "C:\\Windows\\System32\\svchost.exe", 28672, 16384, 31),
        ("MsMpEng", "C:\\ProgramData\\Microsoft\\Windows Defender\\MsMpEng.exe", 8192, 4096, 4),
        ("OneDrive", "C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe", 0, 524288, 7),
        ("obs64", "C:\\Program Files\\obs-studio\\bin\\64bit\\obs64.exe", 0, 2097152, 3)];
    let mut apps: Vec<AppRow> = base.iter().enumerate().map(|(i, (n, p, dl, ul, c))| {
        let w = 0.8 + (((seq + i as u64 * 7) % 10) as f64) * 0.05;
        let (d, u) = ((*dl as f64 * w) as u64, (*ul as f64 * w) as u64);
        let lan = if *n == "svchost" || *n == "Spotify" { 0.5 } else { 0.05 };
        AppRow { name: n.to_string(), path: p.to_string(), pid: 1000 + i as i64, dl: d, ul: u, rx_bytes: d * 3 / 2, tx_bytes: u * 3 / 2,
            lan_rx: (d as f64 * 1.5 * lan) as u64, lan_tx: (u as f64 * 1.5 * lan) as u64, conns: *c, established: c.saturating_sub(2),
            remotes: vec!["142.250.72.14:443".into(), "192.168.1.20:8009".into()], ..Default::default() }
    }).collect();
    ordenar_actividad(&mut apps);
    let conns = apps.iter().flat_map(|a| a.remotes.iter().map(move |r| Conn { app: a.name.clone(), path: a.path.clone(), pid: a.pid, proto: "TCP".into(), local: "192.168.1.5:50123".into(), remote: r.clone(), state: "Established".into() })).collect();
    let (rx, tx): (u64, u64) = (apps.iter().map(|a| a.dl).sum(), apps.iter().map(|a| a.ul).sum());
    let lan = [apps.iter().map(|a| a.lan_rx).sum::<u64>(), apps.iter().map(|a| a.lan_tx).sum::<u64>()];
    Snapshot { rx_bps: rx, tx_bps: tx, lan_rx_bps: lan[0] * 2 / 3, lan_tx_bps: lan[1] * 2 / 3, interval_rx: rx * 3 / 2, interval_tx: tx * 3 / 2, interval_lan: lan,
        session_rx: 187_000_000 + seq * rx, session_tx: 37_000_000 + seq * tx, demo: true, apps, conns, seq, took_ms: 4, ..Default::default() }
}

// ===== Instantánea nativa (sin PowerShell) =====
// Antes cada ciclo lanzaba PowerShell (Get-Process + Get-NetTCPConnection +
// Get-NetUDPEndpoint + JSON): en el i3 de Kevin tardaba ~3,6 s, o sea CPU
// constante solo midiendo. Ahora se leen las tablas del sistema con
// iphlpapi (GetExtendedTcpTable/UdpTable, GetIfTable2) y la ruta de cada
// proceso una sola vez (caché por PID): milisegundos por ciclo, como Glint.
#[cfg(windows)]
mod native {
    use super::*;
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::Foundation::CloseHandle;

    fn port(v: u32) -> u16 { u16::from_be((v & 0xffff) as u16) }
    fn ip4(v: u32) -> String { let b = v.to_ne_bytes(); format!("{}.{}.{}.{}", b[0], b[1], b[2], b[3]) }
    fn ip6(b: &[u8; 16]) -> String { std::net::Ipv6Addr::from(*b).to_string() }
    fn state(v: u32) -> &'static str {
        match v { 2 => "Listen", 5 => "Established", 1 => "Closed", 3 => "SynSent", 4 => "SynReceived",
            6 => "FinWait1", 7 => "FinWait2", 8 => "CloseWait", 9 => "Closing", 10 => "LastAck", 11 => "TimeWait", 12 => "DeleteTcb", _ => "Other" }
    }
    unsafe fn table<T>(get: unsafe extern "system" fn(*mut core::ffi::c_void, *mut u32, i32, u32, i32, u32) -> u32, af: u32, class: i32) -> Vec<u8> {
        let mut size = 0u32;
        let _ = get(std::ptr::null_mut(), &mut size, 0, af, class, 0);
        if size == 0 { return Vec::new(); }
        let mut buf = vec![0u8; size as usize + 1024];
        let mut sz = buf.len() as u32;
        if get(buf.as_mut_ptr() as *mut _, &mut sz, 0, af, class, 0) != 0 { return Vec::new(); }
        let _ = std::marker::PhantomData::<T>;
        buf
    }
    pub fn conns() -> Vec<RawConn> {
        let mut out = Vec::new();
        unsafe {
            // TCP IPv4
            let buf = table::<MIB_TCPROW_OWNER_PID>(GetExtendedTcpTable, AF_INET as u32, TCP_TABLE_OWNER_PID_ALL);
            if buf.len() >= 4 {
                let n = u32::from_ne_bytes(buf[0..4].try_into().unwrap()) as usize;
                let rows = std::slice::from_raw_parts(buf.as_ptr().add(4) as *const MIB_TCPROW_OWNER_PID, n.min((buf.len() - 4) / std::mem::size_of::<MIB_TCPROW_OWNER_PID>()));
                for r in rows {
                    out.push(RawConn { proto: "TCP", local: format!("{}:{}", ip4(r.dwLocalAddr), port(r.dwLocalPort)),
                        remote: format!("{}:{}", ip4(r.dwRemoteAddr), port(r.dwRemotePort)), state: state(r.dwState), pid: r.dwOwningPid as i64 });
                }
            }
            // TCP IPv6
            let buf = table::<MIB_TCP6ROW_OWNER_PID>(GetExtendedTcpTable, AF_INET6 as u32, TCP_TABLE_OWNER_PID_ALL);
            if buf.len() >= 4 {
                let n = u32::from_ne_bytes(buf[0..4].try_into().unwrap()) as usize;
                let rows = std::slice::from_raw_parts(buf.as_ptr().add(4) as *const MIB_TCP6ROW_OWNER_PID, n.min((buf.len() - 4) / std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>()));
                for r in rows {
                    out.push(RawConn { proto: "TCP", local: format!("{}:{}", ip6(&r.ucLocalAddr), port(r.dwLocalPort)),
                        remote: format!("{}:{}", ip6(&r.ucRemoteAddr), port(r.dwRemotePort)), state: state(r.dwState), pid: r.dwOwningPid as i64 });
                }
            }
            // UDP IPv4
            let buf = table::<MIB_UDPROW_OWNER_PID>(GetExtendedUdpTable, AF_INET as u32, UDP_TABLE_OWNER_PID);
            if buf.len() >= 4 {
                let n = u32::from_ne_bytes(buf[0..4].try_into().unwrap()) as usize;
                let rows = std::slice::from_raw_parts(buf.as_ptr().add(4) as *const MIB_UDPROW_OWNER_PID, n.min((buf.len() - 4) / std::mem::size_of::<MIB_UDPROW_OWNER_PID>()));
                for r in rows {
                    out.push(RawConn { proto: "UDP", local: format!("{}:{}", ip4(r.dwLocalAddr), port(r.dwLocalPort)),
                        remote: String::new(), state: "Bound", pid: r.dwOwningPid as i64 });
                }
            }
            // UDP IPv6
            let buf = table::<MIB_UDP6ROW_OWNER_PID>(GetExtendedUdpTable, AF_INET6 as u32, UDP_TABLE_OWNER_PID);
            if buf.len() >= 4 {
                let n = u32::from_ne_bytes(buf[0..4].try_into().unwrap()) as usize;
                let rows = std::slice::from_raw_parts(buf.as_ptr().add(4) as *const MIB_UDP6ROW_OWNER_PID, n.min((buf.len() - 4) / std::mem::size_of::<MIB_UDP6ROW_OWNER_PID>()));
                for r in rows {
                    out.push(RawConn { proto: "UDP", local: format!("{}:{}", ip6(&r.ucLocalAddr), port(r.dwLocalPort)),
                        remote: String::new(), state: "Bound", pid: r.dwOwningPid as i64 });
                }
            }
        }
        out
    }
    pub fn proc_path(pid: i64) -> Option<(String, String)> {
        if pid <= 0 { return None; }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid as u32);
            if h.is_null() { return None; }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len);
            CloseHandle(h);
            if ok == 0 || len == 0 { return None; }
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let name = path.rsplit('\\').next().unwrap_or(&path).trim_end_matches(".exe").trim_end_matches(".EXE").to_string();
            Some((name, path))
        }
    }
    pub fn adapter_totals() -> (u64, u64) {
        unsafe {
            let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
            if GetIfTable2(&mut table) != 0 || table.is_null() { return (0, 0); }
            let n = (*table).NumEntries as usize;
            let rows = std::slice::from_raw_parts((*table).Table.as_ptr(), n);
            let (mut rx, mut tx) = (0u64, 0u64);
            for r in rows {
                if r.Type == 24 { continue; } // loopback
                rx += r.InOctets;
                tx += r.OutOctets;
            }
            FreeMibTable(table as *const core::ffi::c_void);
            (rx, tx)
        }
    }
    pub fn is_admin() -> bool {
        unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
    }
}

/// Hilo de medición: instantánea nativa cada 1 s con ventana visible;
/// en bandeja/minimizado baja a 5 s (cuotas y bloqueador siguen vivos).
pub fn spawn_snapshot_thread(sink: impl Fn(Snapshot) + Send + 'static) {
    spawn_etw();
    std::thread::spawn(move || {
        let (mut srx, mut stx) = (0u64, 0u64);
        let (mut prx, mut ptx, mut pat) = (0u64, 0u64, None::<Instant>);
        let mut last_drain = Instant::now();
        let mut seq = 0u64;
        #[cfg(windows)]
        let mut procs: HashMap<i64, (String, String)> = HashMap::new();
        #[cfg(windows)]
        let admin = native::is_admin();
        loop {
            seq += 1;
            let started = Instant::now();
            #[cfg(windows)]
            let snap = {
                let raw = native::conns();
                // Ruta/nombre de cada proceso una sola vez por PID (caché);
                // se poda cuando crece, sin recorrer todos los procesos.
                let mut seen_pids: std::collections::HashSet<i64> = std::collections::HashSet::new();
                for c in &raw {
                    if seen_pids.insert(c.pid) && !procs.contains_key(&c.pid) {
                        if let Some(v) = native::proc_path(c.pid) { procs.insert(c.pid, v); }
                    }
                }
                let traffic = etw_drain();
                for pid in traffic.keys() {
                    let pid = *pid as i64;
                    if !procs.contains_key(&pid) {
                        if let Some(v) = native::proc_path(pid) { procs.insert(pid, v); }
                    }
                }
                if procs.len() > 600 { procs.retain(|pid, _| seen_pids.contains(pid)); }
                let (rx, txv) = native::adapter_totals();
                let (mut rb, mut tb, mut irx, mut itx) = (0, 0, 0, 0);
                if let Some(p) = pat {
                    let dt = p.elapsed().as_secs_f64().max(0.2);
                    irx = rx.saturating_sub(prx); itx = txv.saturating_sub(ptx);
                    rb = (irx as f64 / dt) as u64; tb = (itx as f64 / dt) as u64;
                }
                prx = rx; ptx = txv; pat = Some(Instant::now());
                let dt = last_drain.elapsed().as_secs_f64().max(0.2);
                last_drain = Instant::now();
                let sum = |i: usize| traffic.values().map(|v| v[i]).sum::<u64>();
                let (apps, conns) = group_raw(&procs, raw, &traffic, dt);
                let etw_ok = ETW_OK.load(Ordering::Relaxed);
                let mut lan = [0u64; 2];
                if etw_ok { irx = sum(0); itx = sum(1); lan = [sum(2), sum(3)]; rb = (irx as f64 / dt) as u64; tb = (itx as f64 / dt) as u64; }
                srx += irx; stx += itx;
                Snapshot { apps, conns, rx_bps: rb, tx_bps: tb, lan_rx_bps: (lan[0] as f64 / dt) as u64, lan_tx_bps: (lan[1] as f64 / dt) as u64,
                    interval_rx: irx, interval_tx: itx, interval_lan: lan, session_rx: srx, session_tx: stx,
                    admin, demo: false, etw_ok, took_ms: started.elapsed().as_millis() as u64, seq }
            };
            #[cfg(not(windows))]
            let snap = { let _ = (&mut srx, &mut stx, &mut prx, &mut ptx, &mut pat, &mut last_drain, started); demo_snapshot(seq) };
            sink(snap);
            // Ritmo: 1 s visible, 5 s en bandeja/minimizado. El ciclo nativo
            // tarda milisegundos, así que el hilo duerme casi todo el tiempo.
            let period = if UI_VISIBLE.load(std::sync::atomic::Ordering::Relaxed) { 1000 } else { 5000 };
            let spent = started.elapsed().as_millis() as u64;
            if spent < period { std::thread::sleep(Duration::from_millis(period - spent)); }
        }
    });
}

// ===== Aplicar reglas (QoS + firewall) =====
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Eff { pub blocked: bool, pub ul_kbps: u64, pub dscp: Option<u8> }
impl Eff { pub fn is_none(&self) -> bool { !self.blocked && self.ul_kbps == 0 && self.dscp.is_none() } }

/// DSCP por prioridad: Crítica = EF (46), Alta = AF41 (34), Normal = sin marca, Baja = CS1 (8).
pub fn priority_dscp(p: &str) -> Option<u8> { match p { "Crítica" => Some(46), "Alta" => Some(34), "Baja" => Some(8), _ => None } }

fn remove_script(key: &str) -> String {
    format!("Remove-NetQosPolicy -Name 'Grifo-{key}' -Confirm:$false -ErrorAction SilentlyContinue; Remove-NetQosPolicy -Name 'Grifo-{key}-UL' -Confirm:$false -ErrorAction SilentlyContinue; Remove-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -ErrorAction SilentlyContinue")
}
/// Aplica el efecto final de una app. Devuelve notas legibles para la interfaz.
pub fn apply_effect(app: &str, path: &str, eff: Eff) -> Vec<String> {
    let mut notes = Vec::new();
    if !safe_path(path) { notes.push(format!("{app}: ruta no válida, no aplico nada.")); return notes; }
    #[cfg(windows)]
    {
        let key = policy_key(path);
        let _ = powershell(&remove_script(&key));
        if eff.blocked {
            match powershell(&format!("New-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -Program '{path}' -Direction Outbound -Action Block | Out-Null; New-NetFirewallRule -DisplayName 'Grifo-{key}-Block' -Program '{path}' -Direction Inbound -Action Block | Out-Null")) {
                Ok(_) => notes.push(format!("{app}: bloqueada en el firewall (entrada y salida).")),
                Err(e) => notes.push(format!("{app}: no pude bloquearla (¿administrador?): {e}")),
            }
        } else if eff.ul_kbps > 0 || eff.dscp.is_some() {
            let mut args = String::new();
            if eff.ul_kbps > 0 { args += &format!(" -ThrottleRateActionBitsPerSecond {}", eff.ul_kbps * 1000); }
            if let Some(d) = eff.dscp { args += &format!(" -DSCPAction {d}"); }
            let r = powershell(&format!("New-NetQosPolicy -Name 'Grifo-{key}' -AppPathNameMatchCondition '{path}'{args} | Out-Null"));
            let r = match (r, eff.ul_kbps > 0 && eff.dscp.is_some()) {
                // Si Windows no acepta las dos acciones juntas, prioriza el límite.
                (Err(_), true) => powershell(&format!("New-NetQosPolicy -Name 'Grifo-{key}' -AppPathNameMatchCondition '{path}' -ThrottleRateActionBitsPerSecond {} | Out-Null", eff.ul_kbps * 1000)).map(|_| "solo-limite".to_string()),
                (r, _) => r,
            };
            match r {
                Ok(o) => {
                    let mut t = Vec::new();
                    if eff.ul_kbps > 0 { t.push(format!("subida máx. {} kbps", eff.ul_kbps)); }
                    if let Some(d) = eff.dscp { if o != "solo-limite" { t.push(format!("prioridad DSCP {d}")); } }
                    notes.push(format!("{app}: {} con QoS.", t.join(" y ")));
                }
                Err(e) => notes.push(format!("{app}: no pude aplicar QoS (¿administrador?): {e}")),
            }
        } else {
            notes.push(format!("{app}: sin reglas activas."));
        }
    }
    #[cfg(not(windows))]
    { let _ = eff; notes.push(format!("{app}: regla guardada; se aplica en Windows.")); }
    notes
}
/// Quita todo lo que Grifo haya dejado en QoS y firewall (al arrancar, antes de reaplicar).
pub fn clear_all() -> String {
    #[cfg(windows)]
    {
        let _ = powershell("Get-NetQosPolicy -ErrorAction SilentlyContinue | Where-Object { $_.Name -like 'Grifo-*' } | Remove-NetQosPolicy -Confirm:$false -ErrorAction SilentlyContinue; Get-NetFirewallRule -DisplayName 'Grifo-*' -ErrorAction SilentlyContinue | Remove-NetFirewallRule -ErrorAction SilentlyContinue");
    }
    String::new()
}

// ===== Trabajos en segundo plano (PowerShell nunca bloquea la ventana) =====
pub type Job = Box<dyn FnOnce() -> Vec<String> + Send>;
pub fn spawn_worker() -> (Sender<Job>, Receiver<Vec<String>>) {
    let (jtx, jrx) = channel::<Job>();
    let (ntx, nrx) = channel::<Vec<String>>();
    std::thread::spawn(move || { for job in jrx { let n = job(); if !n.is_empty() && ntx.send(n).is_err() { break; } } });
    (jtx, nrx)
}

// ===== Actualizaciones =====
pub fn version_tuple(v: &str) -> Vec<u64> {
    v.trim().trim_start_matches('v').split('.').map(|p| p.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()).map(|p| p.parse().unwrap_or(0)).collect()
}
pub fn check_update() -> (String, Option<String>) {
    let url = format!("https://api.github.com/repos/{UPDATE_REPO}/releases/latest");
    let mut c = Command::new("curl");
    c.args(["-s", "-m", "8", "-H", "User-Agent: grifo", &url]);
    quiet(&mut c);
    if let Ok(out) = c.output() {
        if let Ok(data) = serde_json::from_slice::<Value>(&out.stdout) {
            let latest = data["tag_name"].as_str().unwrap_or("").trim_start_matches('v').to_string();
            let page = data["html_url"].as_str().map(String::from);
            if !latest.is_empty() && version_tuple(&latest) > version_tuple(VERSION) {
                return (format!("Hay versión nueva: v{latest}."), page);
            }
            if !latest.is_empty() { return ("Ya tienes la última versión.".into(), None); }
        }
    }
    ("No pude consultar GitHub ahora.".into(), None)
}

// ===== Formato =====
pub fn fmt_speed(bps: u64, units: usize) -> String {
    match units {
        1 => format!("{:.1} KB/s", bps as f64 / 1024.0),
        2 => format!("{:.2} MB/s", bps as f64 / 1048576.0),
        3 => format!("{} kbps", bps * 8 / 1000),
        4 => format!("{:.2} Mbps", bps as f64 * 8.0 / 1e6),
        _ if bps < 1024 => format!("{bps} B/s"),
        _ if bps < 1048576 => format!("{:.1} KB/s", bps as f64 / 1024.0),
        _ => format!("{:.2} MB/s", bps as f64 / 1048576.0),
    }
}
pub fn fmt_bytes(b: u64) -> String {
    if b < 1024 { format!("{b} B") } else if b < 1048576 { format!("{:.1} KB", b as f64 / 1024.0) }
    else if b < 1073741824 { format!("{:.1} MB", b as f64 / 1048576.0) } else { format!("{:.2} GB", b as f64 / 1073741824.0) }
}
pub fn short_path(p: &str, max: usize) -> String {
    let n = p.chars().count();
    if n > max { format!("…{}", p.chars().skip(n - (max - 1)).collect::<String>()) } else { p.to_string() }
}
pub fn is_system_path(p: &str) -> bool {
    let l = p.to_lowercase();
    l.is_empty() || l.starts_with("c:\\windows\\") || l.contains("\\windows defender\\") || l.contains("\\microsoft\\windows defender")
}
