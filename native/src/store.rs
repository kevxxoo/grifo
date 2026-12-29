//! Persistencia en ~/.grifo: ajustes, reglas, cuotas, apps conocidas, estadísticas por día
//! (JSON) e historial de conexiones por día (CSV). También la hora local.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let d = home.join(".grifo");
    let _ = std::fs::create_dir_all(&d);
    d
}
fn sub(name: &str) -> PathBuf { let d = data_dir().join(name); let _ = std::fs::create_dir_all(&d); d }
fn read_json<T: for<'a> Deserialize<'a> + Default>(p: PathBuf) -> T {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
fn write_json<T: Serialize>(p: PathBuf, v: &T) {
    if let Ok(s) = serde_json::to_string_pretty(v) {
        let tmp = p.with_extension("tmp");
        if std::fs::write(&tmp, s).is_ok() { let _ = std::fs::rename(&tmp, &p); }
    }
}

// ---------------- Ajustes ----------------
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Filter { pub name: String, pub field: usize, pub value: String }
impl Default for Filter { fn default() -> Self { Self { name: String::new(), field: 0, value: String::new() } } }
pub const FILTER_FIELDS: [&str; 5] = ["Nombre contiene", "Ruta contiene", "IP remota empieza por", "Puerto remoto", "Zona"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Settings {
    pub lang: usize,        // 0 español, 1 english, 2 中文
    pub theme: usize,       // 0 claro, 1 oscuro, 2 sistema
    pub accent: usize,
    pub units: usize,       // 0 auto, 1 KB/s, 2 MB/s, 3 kbps, 4 Mbps
    pub motion: usize,      // 0 normal, 1 rápidas, 2 sin animaciones
    pub compact: bool,
    pub autostart: bool,
    pub start_hidden: bool,
    pub close_to_tray: bool,
    pub tray_speed: bool,
    pub tray_on: bool,      // icono en la bandeja junto al reloj
    pub widget_on: bool,    // isla flotante: APAGADA por defecto (se activa en Ajustes › Widget); quien ya la activó conserva su elección
    pub widget_total: usize, // 0 esta sesión, 1 hoy, 2 desde una fecha
    pub widget_since: String, // fecha AAAA-MM-DD del total «desde»
    pub widget_pos: Option<[f32; 2]>, // posición exacta de la isla
    pub widget_size: usize, // antiguo: 0 pequeño, 1 mediano, 2 grande (solo para migrar)
    #[serde(default)]
    pub widget_scale: u32, // tamaño de la isla en % (50..=160); 0 = migrar desde widget_size
    pub widget_opacity: u32, // 40..=100 (% de opacidad del cristal)
    pub widget_glass: bool, // cristal translúcido de la isla o sólido
    pub widget_top: bool,  // siempre encima de las demás ventanas
    pub widget_style: usize, // estilo guardado de la versión anterior: 0 Liquid Glass, 1 Glint; la app es Glint siempre y este campo solo manda en el acabado de la isla, como antes
    pub check_updates: bool,
    pub limiter_on: bool,
    pub blocker_on: bool,
    pub prio_on: bool,
    pub blocker_mode: usize, // 0 permitir, 1 preguntar, 2 denegar
    pub exempt_system: bool,
    pub stats_on: bool,
    pub history_on: bool,
    pub history_days: u32,
    pub notify_quota: bool,
    pub hidden: Vec<String>,
    pub filters: Vec<Filter>,
}
impl Default for Settings {
    fn default() -> Self {
        Self { lang: 0, theme: 2, accent: 0, units: 0, motion: 0, compact: false, autostart: false, start_hidden: true,
            close_to_tray: true, tray_speed: true, tray_on: true, widget_on: false,
            widget_total: 1, widget_since: String::new(), widget_pos: None,
            widget_size: 1, widget_scale: 100, widget_opacity: 92, widget_glass: true, widget_top: true, widget_style: 1,
            check_updates: true, limiter_on: true, blocker_on: true, prio_on: true,
            blocker_mode: 0, exempt_system: true, stats_on: true, history_on: true, history_days: 30, notify_quota: true,
            hidden: Vec::new(), filters: Vec::new() }
    }
}
pub fn load_settings() -> Settings {
    let p = data_dir().join("settings.json");
    if p.exists() {
        // Quien ya tenía Grifo (sin campo lang) se queda en Español;
        // solo la primera instalación detecta el idioma de Windows.
        let raw = std::fs::read_to_string(&p).unwrap_or_default();
        let mut s: Settings = serde_json::from_str(&raw).unwrap_or_default();
        if !raw.contains("\"lang\"") { s.lang = 0; }
        // Migración del tamaño de la isla: pequeño/mediano/grande de
        // versiones anteriores pasa a su porcentaje equivalente del
        // deslizador (84/100/118 %); el cliente lo ajusta a su gusto.
        if s.widget_scale == 0 { s.widget_scale = [84, 100, 118][s.widget_size.min(2)]; }
        s.widget_scale = s.widget_scale.clamp(50, 160);
        // El estilo guardado se conserva tal cual: manda solo en el
        // acabado de la isla (visual de la versión anterior); la app
        // principal es Glint opaco siempre.
        s.widget_style = s.widget_style.min(1);
        return s;
    }
    // Migración desde v1.1 (accent.txt)
    let mut s = Settings::default();
    s.lang = crate::i18n::detect_system_lang();
    if let Ok(v) = std::fs::read_to_string(data_dir().join("accent.txt")) { if let Ok(i) = v.trim().parse::<usize>() { s.accent = i % 7; } }
    s
}
pub fn save_settings(s: &Settings) { write_json(data_dir().join("settings.json"), s) }

// ---------------- Reglas ----------------
pub const PRIORITIES: [&str; 4] = ["Crítica", "Alta", "Normal", "Baja"];
pub const DAYS: [&str; 7] = ["L", "M", "X", "J", "V", "S", "D"];

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Rule {
    pub app: String,
    pub path: String,
    pub dl_kbps: u64,
    pub ul_kbps: u64,
    pub blocked: bool,
    pub priority: String,
    pub enabled: bool,
    pub sched_on: bool,
    pub from: String,
    pub to: String,
    pub days: [bool; 7],
}
impl Default for Rule {
    fn default() -> Self { Self { app: String::new(), path: String::new(), dl_kbps: 0, ul_kbps: 0, blocked: false,
        priority: "Normal".into(), enabled: true, sched_on: false, from: "08:00".into(), to: "22:00".into(), days: [true; 7] } }
}
impl Rule {
    pub fn is_empty(&self) -> bool { self.dl_kbps == 0 && self.ul_kbps == 0 && !self.blocked && self.priority == "Normal" }
    pub fn summary(&self) -> String {
        let mut v = Vec::new();
        if self.blocked { v.push("Bloqueada".to_string()); }
        if self.ul_kbps > 0 { v.push(format!("Subida máx. {} kbps", self.ul_kbps)); }
        if self.dl_kbps > 0 { v.push(format!("Bajada máx. {} kbps", self.dl_kbps)); }
        if self.priority != "Normal" { v.push(format!("Prioridad {}", self.priority)); }
        if v.is_empty() { v.push("Sin acciones".into()); }
        if self.sched_on { v.push(format!("{}–{}", self.from, self.to)); }
        v.join(" · ")
    }
}
pub type Rules = BTreeMap<String, Rule>;
pub fn load_rules() -> Rules { read_json(data_dir().join("rules.json")) }
pub fn save_rules(r: &Rules) { write_json(data_dir().join("rules.json"), r) }

/// "HH:MM" → minutos del día.
pub fn parse_hm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}
/// ¿Está la regla dentro de su horario ahora? (sin horario = siempre). Admite tramos que cruzan la medianoche.
pub fn schedule_active(r: &Rule, now: &Now) -> bool {
    if !r.sched_on { return true; }
    let (Some(a), Some(b)) = (parse_hm(&r.from), parse_hm(&r.to)) else { return true };
    let m = now.h * 60 + now.mi;
    let wd = now.wd as usize; // 0 = lunes
    if a <= b { r.days[wd] && m >= a && m < b }
    else { (r.days[wd] && m >= a) || (r.days[(wd + 6) % 7] && m < b) }
}

// ---------------- Cuotas ----------------
pub const QUOTA_ACTIONS: [&str; 3] = ["Limitar subida a 512 kbps", "Bloquear", "Solo avisar"];
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Quota { pub app: String, pub path: String, pub limit_mb: u64, pub period: usize, pub action: usize, pub used: u64, pub period_key: String, pub triggered: bool }
impl Quota { pub fn limit_bytes(&self) -> u64 { self.limit_mb.saturating_mul(1024 * 1024) } }
pub type Quotas = BTreeMap<String, Quota>;
pub fn load_quotas() -> Quotas { read_json(data_dir().join("quotas.json")) }
pub fn save_quotas(q: &Quotas) { write_json(data_dir().join("quotas.json"), q) }

// ---------------- Apps conocidas (bloqueador) ----------------
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Known { pub app: String, pub first_seen: String, pub decision: usize } // 0 permitida, 1 bloqueada, 2 pendiente
pub type KnownApps = BTreeMap<String, Known>;
pub fn load_known() -> KnownApps { read_json(data_dir().join("known.json")) }
pub fn save_known(k: &KnownApps) { write_json(data_dir().join("known.json"), k) }

// ---------------- Estadísticas por día ----------------
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct AppBytes { pub app: String, pub rx: u64, pub tx: u64 }
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct DayStats { pub day: String, pub apps: BTreeMap<String, AppBytes>, pub hours: Vec<[u64; 2]>, pub lan: [u64; 2], pub total: [u64; 2] }
impl Default for DayStats { fn default() -> Self { Self { day: String::new(), apps: BTreeMap::new(), hours: vec![[0, 0]; 24], lan: [0, 0], total: [0, 0] } } }
pub fn load_day(day: &str) -> DayStats {
    let mut d: DayStats = read_json(sub("stats").join(format!("{day}.json")));
    if d.hours.len() != 24 { d.hours = vec![[0, 0]; 24]; }
    d.day = day.to_string();
    d
}
pub fn save_day(d: &DayStats) { if !d.day.is_empty() { write_json(sub("stats").join(format!("{}.json", d.day)), d) } }
pub fn day_exists(day: &str) -> bool { sub("stats").join(format!("{day}.json")).exists() }

// ---------------- Historial (CSV por día) ----------------
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistEntry { pub time: String, pub app: String, pub path: String, pub proto: String, pub remote: String, pub zone: String, pub action: String }
fn clean(s: &str) -> String { s.replace([',', '\n', '\r'], " ") }
pub fn append_history(day: &str, rows: &[HistEntry]) {
    if rows.is_empty() { return; }
    use std::io::Write;
    let p = sub("history").join(format!("{day}.csv"));
    let new = !p.exists();
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        if new { let _ = writeln!(f, "hora,app,ruta,protocolo,remoto,zona,accion"); }
        for r in rows { let _ = writeln!(f, "{},{},{},{},{},{},{}", clean(&r.time), clean(&r.app), clean(&r.path), clean(&r.proto), clean(&r.remote), clean(&r.zone), clean(&r.action)); }
    }
}
pub fn read_history(day: &str) -> Vec<HistEntry> {
    let Ok(s) = std::fs::read_to_string(sub("history").join(format!("{day}.csv"))) else { return Vec::new() };
    s.lines().skip(1).filter_map(|l| {
        let c: Vec<&str> = l.split(',').collect();
        (c.len() >= 7).then(|| HistEntry { time: c[0].into(), app: c[1].into(), path: c[2].into(), proto: c[3].into(), remote: c[4].into(), zone: c[5].into(), action: c[6].into() })
    }).collect()
}
/// Borra estadísticas e historial más viejos que `keep_days`.
pub fn prune(keep_days: u32, today: &Now) {
    let limit = today.day_number() - keep_days.max(1) as i64;
    for dir in ["stats", "history"] {
        if let Ok(rd) = std::fs::read_dir(sub(dir)) { for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some(n) = Now::parse_day(name.split('.').next().unwrap_or("")) { if n < limit { let _ = std::fs::remove_file(e.path()); } }
        } }
    }
}

// ---------------- Hora local ----------------
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Now { pub y: i32, pub mo: u32, pub d: u32, pub h: u32, pub mi: u32, pub s: u32, pub wd: u32 } // wd 0 = lunes
impl Now {
    pub fn day_key(&self) -> String { format!("{:04}-{:02}-{:02}", self.y, self.mo, self.d) }
    pub fn month_key(&self) -> String { format!("{:04}-{:02}", self.y, self.mo) }
    pub fn hms(&self) -> String { format!("{:02}:{:02}:{:02}", self.h, self.mi, self.s) }
    pub fn day_number(&self) -> i64 { days_from_civil(self.y, self.mo, self.d) }
    pub fn parse_day(s: &str) -> Option<i64> {
        let mut it = s.split('-');
        let (y, m, d) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
        Some(days_from_civil(y, m, d))
    }
    pub fn key_of(n: i64) -> String { let (y, m, d) = civil_from_days(n); format!("{y:04}-{m:02}-{d:02}") }
}
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = m as i64; let d = d as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}
#[cfg(windows)]
pub fn now() -> Now {
    use windows_sys::Win32::System::SystemInformation::GetLocalTime;
    let mut st = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut st) };
    let st: windows_sys::Win32::Foundation::SYSTEMTIME = st;
    Now { y: st.wYear as i32, mo: st.wMonth as u32, d: st.wDay as u32, h: st.wHour as u32, mi: st.wMinute as u32, s: st.wSecond as u32,
        wd: (st.wDayOfWeek as u32 + 6) % 7 }
}
#[cfg(not(windows))]
pub fn now() -> Now {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86400); let rem = secs.rem_euclid(86400);
    let (y, mo, d) = civil_from_days(days);
    Now { y, mo, d, h: (rem / 3600) as u32, mi: ((rem % 3600) / 60) as u32, s: (rem % 60) as u32, wd: ((days + 3).rem_euclid(7)) as u32 }
}
