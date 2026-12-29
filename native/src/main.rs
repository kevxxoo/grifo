//! Grifo — control de ancho de banda por aplicación para Windows, Rust nativo (egui/eframe, GPU).
//! Interfaz con el lenguaje visual de Glint (MIT, github.com/shadijhade/glint): tokens en `theme`,
//! controles en `kit`, iconos de línea en `icons`. Backend real en `backend` (PowerShell, ETW, QoS,
//! firewall) y motor en `core` (estadísticas, cuotas, horarios, bloqueador; sigue en la bandeja).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
mod backend;
mod core;
mod driver;
mod i18n;
mod icons;
mod island_native;
mod kit;
mod pages;
mod settings_page;
mod setup;
mod store;
mod system;
mod theme;
mod updater;
mod widget;
#[cfg(test)]
mod tests;

use crate::backend::{AppRow, Snapshot};
use crate::core::{core, Notice};
use crate::icons::Icon;
use crate::store::{DayStats, Filter, KnownApps, Quota, Quotas, Rule, Rules, Settings};
use crate::theme::{self as th, alpha, sp, t};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Vec2};
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Receiver;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub static CTX: OnceLock<egui::Context> = OnceLock::new();
const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo-grifo.png");
fn decode_logo() -> Option<(u32, u32, Vec<u8>)> {
    // Una sola decodificación por proceso: se usa para el icono de ventana y
    // para la textura de la barra lateral; repetirla frenaba el arranque.
    static CACHE: OnceLock<Option<(u32, u32, Vec<u8>)>> = OnceLock::new();
    CACHE.get_or_init(|| {
        let img = image::load_from_memory_with_format(LOGO_PNG, image::ImageFormat::Png).ok()?.to_rgba8();
        let img = image::imageops::resize(&img, 192, 192, image::imageops::FilterType::Lanczos3);
        let (w, h) = img.dimensions();
        Some((w, h, img.into_raw()))
    }).clone()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page { Actividad, Filtros, Aplicaciones, Redes, Reglas, Bloqueador, Prioridades, Cuotas, Estadisticas, Historial, Ajustes, Actualizaciones, Ayuda }
impl Page {
    pub const ALL: [Page; 13] = [Page::Actividad, Page::Filtros, Page::Aplicaciones, Page::Redes, Page::Reglas, Page::Bloqueador, Page::Prioridades, Page::Cuotas, Page::Estadisticas, Page::Historial, Page::Ajustes, Page::Actualizaciones, Page::Ayuda];
    pub fn title(self) -> &'static str {
        match self { Page::Actividad => "Actividad", Page::Filtros => "Filtros", Page::Aplicaciones => "Aplicaciones", Page::Redes => "Redes", Page::Reglas => "Reglas",
            Page::Bloqueador => "Bloqueador", Page::Prioridades => "Prioridades", Page::Cuotas => "Cuotas", Page::Estadisticas => "Estadísticas", Page::Historial => "Historial",
            Page::Ajustes => "Ajustes", Page::Actualizaciones => "Actualizaciones", Page::Ayuda => "Ayuda y errores" }
    }
    pub fn about(self) -> &'static str {
        match self {
            Page::Actividad => "Velocidad en vivo de cada aplicación, con sus límites y bloqueos",
            Page::Filtros => "Vistas guardadas por nombre, ruta, IP, puerto o zona",
            Page::Aplicaciones => "Todas las aplicaciones que Grifo ha visto, con sus reglas",
            Page::Redes => "Tráfico de Internet y de la red local por separado",
            Page::Reglas => "Límite, bloqueo y prioridad por aplicación, con horario",
            Page::Bloqueador => "Qué pasa cuando una aplicación nueva quiere conectarse",
            Page::Prioridades => "Marcas DSCP para que el tráfico importante pase primero",
            Page::Cuotas => "Al llegar a un consumo, limitar, bloquear o avisar",
            Page::Estadisticas => "Consumo por hora, por día y por aplicación",
            Page::Historial => "Conexiones nuevas de cada día y qué se permitió o bloqueó",
            Page::Ajustes => "Aspecto, arranque, bandeja, servicio y datos",
            Page::Actualizaciones => "Versión instalada y novedades",
            Page::Ayuda => "Reporta errores y sugiere mejoras en GitHub",
        }
    }
    pub fn icon(self) -> Icon {
        match self { Page::Actividad => Icon::Activity, Page::Filtros => Icon::Filter, Page::Aplicaciones => Icon::Apps, Page::Redes => Icon::Globe, Page::Reglas => Icon::List,
            Page::Bloqueador => Icon::Ban, Page::Prioridades => Icon::Bars, Page::Cuotas => Icon::Gauge, Page::Estadisticas => Icon::Chart, Page::Historial => Icon::Clock,
            Page::Ajustes => Icon::Gear, Page::Actualizaciones => Icon::Download, Page::Ayuda => Icon::Info }
    }
    pub fn shortcut(self) -> &'static str {
        match self { Page::Actividad => "Ctrl+1", Page::Filtros => "Ctrl+2", Page::Aplicaciones => "Ctrl+3", Page::Redes => "Ctrl+4", Page::Reglas => "Ctrl+5", Page::Bloqueador => "Ctrl+6",
            Page::Prioridades => "Ctrl+7", Page::Cuotas => "Ctrl+8", Page::Estadisticas => "Ctrl+9", Page::Ajustes => "Ctrl+,", _ => "" }
    }
}

#[derive(Clone, PartialEq)]
pub enum Pick { Rule, Quota, Priority(String) }
#[derive(Clone)]
pub enum Dialog { Rule(Rule, bool), Quota(Quota, bool), Filter(Filter, Option<usize>), Pick(Pick, String), Confirm(String, String, ConfirmAct), Ask(String, String) }
#[derive(Clone, PartialEq)]
pub enum ConfirmAct { DeleteRule(String), DeleteQuota(String), ClearStats }

pub struct PaletteState { pub query: String, pub sel: usize, pub opened: Instant }

pub struct Grifo {
    pub page: Page, pub back: Vec<Page>, pub fwd: Vec<Page>, pub page_since: Instant,
    pub settings: Settings, pub snap: Snapshot, pub rules: Rules, pub quotas: Quotas, pub known: KnownApps, pub today: DayStats,
    pub ring: Vec<(u64, u64)>, pub app_ring: Vec<(u64, u64)>, pub notices: Vec<Notice>, pub pending: Vec<(String, String)>,
    pub selected: String, pub filter: usize, pub search: String,
    pub sort_col: Option<String>, pub sort_asc: bool, // orden de Actividad; None = NetLimiter
    pub dialog: Option<Dialog>, pub palette: Option<PaletteState>,
    pub settings_page: usize, pub settings_search: String,
    pub stats_period: usize, pub stats_cache: Option<(usize, Instant, Vec<DayStats>)>,
    pub hist_day: i64, pub hist_zone: usize, pub hist_search: String, pub hist_cache: Option<(String, Instant, Vec<store::HistEntry>)>,
    pub apps_search: String,
    pub update_text: String, pub update_url: Option<String>, pub update_rx: Option<Receiver<updater::Check>>,
    pub update_release: Option<updater::Release>, pub upd_state: updater::UpdState,
    pub upd_rx: Option<Receiver<updater::UpdEvent>>, pub upd_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub upd_ensayo: bool, pub upd_confirm_ensayo: bool, pub upd_solo_instalador: bool,
    pub upd_close_at: Option<Instant>,
    pub icons: HashMap<String, Option<egui::TextureHandle>>, pub logo: Option<egui::TextureHandle>,
    pub started: Instant, pub autostart_real: Option<bool>, pub sys_light: Option<bool>, pub last_sys_check: Instant,
    pub fonts_ready: bool, pub demo_seen: bool, pub last_seq: u64, pub style_key: (bool, usize, usize, bool), pub snoozed: Vec<String>, pub expanded: std::collections::HashSet<String>,
    pub was_minimized: bool, pub restore_frames: u8,
}

/// ¿Debe pintarse la interfaz en este fotograma? Al minimizar se marca
/// oculta para ahorrar CPU; al restaurar (barra de tareas, bandeja, isla)
/// hay que volver a marcarla visible o el fotograma sale vacío y la
/// ventana queda gris sin interfaz (bug foto de Kevin 2026-12-29).
/// Devuelve (visible, forzar_repintado).
pub fn ventana_visible(minimized: bool, was_minimized: bool, focused: bool, ui_visible: bool) -> (bool, bool) {
    if minimized { return (false, false); }
    if was_minimized || focused { return (true, !ui_visible || was_minimized); }
    (ui_visible, false)
}

impl Grifo {
    pub fn new() -> Self {
        let settings = core().settings.clone();
    i18n::set_lang(settings.lang);
        Self { page: Page::Actividad, back: Vec::new(), fwd: Vec::new(), page_since: Instant::now(),
            settings, snap: Snapshot::default(), rules: Rules::new(), quotas: Quotas::new(), known: KnownApps::new(), today: DayStats::default(),
            ring: Vec::new(), app_ring: Vec::new(), notices: Vec::new(), pending: Vec::new(),
            selected: String::new(), filter: 0, search: String::new(), sort_col: None, sort_asc: false, dialog: None, palette: None,
            settings_page: 0, settings_search: String::new(), stats_period: 0, stats_cache: None,
            hist_day: 0, hist_zone: 0, hist_search: String::new(), hist_cache: None, apps_search: String::new(),
            update_text: "Sin comprobar todavía.".into(), update_url: None, update_rx: None,
            update_release: None, upd_state: updater::UpdState::Idle, upd_rx: None,
            upd_cancel: Default::default(), upd_ensayo: false, upd_confirm_ensayo: false,
            upd_solo_instalador: false, upd_close_at: None,
            icons: HashMap::new(), logo: None, started: Instant::now(), autostart_real: None, sys_light: system::system_light(),
            last_sys_check: Instant::now(), fonts_ready: false, demo_seen: false, last_seq: u64::MAX, style_key: (false, usize::MAX, usize::MAX, false), snoozed: Vec::new(), expanded: Default::default(),
            was_minimized: false, restore_frames: 0 }
    }
    pub fn go(&mut self, p: Page) {
        if p == self.page { return; }
        self.back.push(self.page);
        if self.back.len() > 50 { self.back.remove(0); }
        self.fwd.clear();
        self.page = p;
        self.page_since = Instant::now();
        if p == Page::Actualizaciones { self.settings_page = settings_page::UPDATES; }
        if p == Page::Ayuda { self.settings_page = settings_page::HELP; }
        if p == Page::Ajustes && (self.settings_page == settings_page::UPDATES || self.settings_page == settings_page::HELP) { self.settings_page = 0; }
    }
    fn go_back(&mut self) { if let Some(p) = self.back.pop() { self.fwd.push(self.page); self.page = p; self.page_since = Instant::now(); } }
    fn go_fwd(&mut self) { if let Some(p) = self.fwd.pop() { self.back.push(self.page); self.page = p; self.page_since = Instant::now(); } }
    pub fn start_update_check(&mut self) {
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        self.update_text = "Comprobando…".into();
        std::thread::spawn(move || { let _ = tx.send(updater::check_latest()); });
    }
    /// Botón «Actualizar ahora» (y ensayo): descarga dentro de Grifo el
    /// asset que toca según instalado/portable, verifica y al estar listo
    /// lanza la instalación encima y cierra para que se reemplace.
    pub fn start_update_download(&mut self, ensayo: bool, solo_instalador: bool) {
        let Some(rel) = self.update_release.clone() else {
            self.upd_state = updater::UpdState::Error("Primero comprueba si hay versión nueva.".into());
            return;
        };
        let modo = updater::modo_actual();
        // Ensayo y portable van por zip (ayudante temporal); instalado
        // normal va por el instalador en modo --actualizar.
        let por_zip = !solo_instalador && (ensayo || modo == updater::Modo::Portable);
        if por_zip && modo == updater::Modo::Portable && !updater::carpeta_escribible(&updater::carpeta_actual()) {
            self.upd_state = updater::UpdState::Error(
                "Esta carpeta portable no se puede escribir, así que Grifo no puede reemplazarse aquí. Descarga el instalador aquí mismo y se instala en tu carpeta de usuario, sin navegador.".into());
            return;
        }
        let asset = if por_zip { rel.portable.clone() } else { rel.installer.clone() };
        let Some(asset) = asset else {
            self.upd_state = updater::UpdState::Error(
                "La release no trae el archivo que necesita esta copia de Grifo. No se instaló nada.".into());
            return;
        };
        self.upd_ensayo = ensayo;
        self.upd_solo_instalador = solo_instalador;
        self.upd_cancel = Default::default();
        let (tx, rx) = std::sync::mpsc::channel();
        self.upd_rx = Some(rx);
        self.upd_state = updater::UpdState::Downloading { done: 0, total: asset.size };
        updater::descargar(asset, self.upd_cancel.clone(), tx);
    }
    pub fn cancel_update_download(&mut self) {
        self.upd_cancel.store(true, Ordering::Relaxed);
    }
    fn poll_update(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.update_rx {
            if let Ok(check) = rx.try_recv() {
                self.update_text = check.text;
                self.update_url = if check.newer {
                    check.release.as_ref().map(|r| r.page.clone())
                } else { None };
                self.update_release = check.release;
                self.update_rx = None;
            }
        }
        let mut eventos = Vec::new();
        if let Some(rx) = &self.upd_rx {
            while let Ok(ev) = rx.try_recv() { eventos.push(ev); }
        }
        for ev in eventos {
            match ev {
                updater::UpdEvent::Progress(done, total) =>
                    self.upd_state = updater::UpdState::Downloading { done, total },
                updater::UpdEvent::Verifying => self.upd_state = updater::UpdState::Verifying,
                updater::UpdEvent::Cancelled => {
                    self.upd_state = updater::UpdState::Cancelled;
                    self.upd_rx = None;
                }
                updater::UpdEvent::Error(e) => {
                    self.upd_state = updater::UpdState::Error(e);
                    self.upd_rx = None;
                }
                updater::UpdEvent::Ready(archivo) => {
                    self.upd_rx = None;
                    let es_zip = archivo.extension().map(|x| x.eq_ignore_ascii_case("zip")).unwrap_or(false);
                    let lanzado = if self.upd_solo_instalador {
                        updater::lanzar_instalador_normal(&archivo)
                    } else {
                        updater::lanzar_instalacion(&archivo, es_zip)
                    };
                    match lanzado {
                        Ok(()) => {
                            self.upd_state = updater::UpdState::Installing;
                            self.upd_close_at = Some(Instant::now() + Duration::from_millis(900));
                        }
                        Err(e) => self.upd_state = updater::UpdState::Error(e),
                    }
                }
            }
        }
        if self.upd_state.busy() { ctx.request_repaint_after(Duration::from_millis(200)); }
        if let Some(cuando) = self.upd_close_at {
            if Instant::now() >= cuando {
                // Cierre de verdad (no a la bandeja): el instalador espera
                // a que este proceso salga para reemplazar y reabrir.
                core::EXIT_REQ.store(true, Ordering::Relaxed);
                crate::driver::stop();
                core().save_all();
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                self.upd_close_at = None;
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
    }
    /// Copia el estado del motor para pintar este fotograma.
    fn sync(&mut self) {
        let c = core();
        self.settings = c.settings.clone();
        self.snap = c.snap.clone();
        self.rules = c.rules.clone();
        self.quotas = c.quotas.clone();
        self.known = c.known.clone();
        self.today = c.today.clone();
        self.ring = c.ring.iter().copied().collect();
        self.app_ring = c.app_ring.get(&self.selected).map(|r| r.iter().copied().collect()).unwrap_or_default();
        self.notices = c.notices.iter().filter(|n| n.at.elapsed() < Duration::from_secs(7)).cloned().collect();
        self.pending = c.pending.clone();
    }
    pub fn rule_for(&self, a: &AppRow) -> Rule {
        self.rules.get(&a.path).cloned().unwrap_or_else(|| Rule { app: a.name.clone(), path: a.path.clone(), ..Default::default() })
    }
    pub fn rule_for_path(&self, path: &str, name: &str) -> Rule {
        self.rules.get(path).cloned().unwrap_or_else(|| Rule { app: name.to_string(), path: path.to_string(), ..Default::default() })
    }
    pub fn save_rule(&mut self, r: Rule) {
        if r.path.is_empty() { core().notify("Esta app no tiene ruta de ejecutable: no se le pueden poner reglas.", true); return; }
        let mut c = core();
        if r.is_empty() && !r.sched_on { c.remove_rule(&r.path); } else { c.set_rule(r); }
    }
    pub fn toggle_block(&mut self, a: &AppRow) {
        let mut r = self.rule_for(a);
        r.blocked = !r.blocked;
        let allow = !r.blocked;
        self.save_rule(r);
        // Si el bloqueador la tenía denegada o pendiente, permitirla también ahí
        if allow && self.known.get(&a.path).map(|k| k.decision != 0).unwrap_or(false) { core().decide(&a.path, true); }
    }
    pub fn hide(&mut self, path: &str, hide: bool) {
        let mut s = self.settings.clone();
        s.hidden.retain(|p| p != path);
        if hide { s.hidden.push(path.to_string()); }
        core().update_settings(s);
    }
    pub fn units(&self) -> usize { self.settings.units }
    pub fn today_bytes(&self, path: &str) -> u64 { self.today.apps.get(path).map(|a| a.rx + a.tx).unwrap_or(0) }
}

/// Logo real del programa, cacheado una vez por cadena de candidatos.
/// Cadena completa: .exe/.dll del proceso o servicio (varios índices),
/// ServiceDll y recurso de sistema que trae el backend, binarios de la
/// carpeta del producto y, si nada da un logo digno, avatar con inicial.
/// El cuadrado genérico de Windows se detecta y se rechaza siempre.
#[cfg(windows)]
fn icon_pixels_valid(o: &Option<(usize, usize, Vec<u8>)>) -> bool {
    match o {
        Some((w, h, px)) if *w >= 16 && *h >= 16 => {
            let mut seen = std::collections::HashSet::new();
            let mut visible = 0usize;
            for c in px.chunks_exact(4) {
                if c[3] > 16 { visible += 1; seen.insert((c[0] >> 4, c[1] >> 4, c[2] >> 4)); }
            }
            visible > 40 && seen.len() > 2
        }
        _ => false,
    }
}
#[cfg(windows)]
fn raw_private_icon(path: &str, index: i32, size: i32) -> Option<(usize, usize, Vec<u8>)> {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, PrivateExtractIconsW, HICON};
    unsafe {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        let mut h: HICON = std::ptr::null_mut();
        let mut id = 0u32;
        let n = PrivateExtractIconsW(wide.as_ptr(), index, size, size, &mut h, &mut id, 1, 0);
        if n == 0 || n == u32::MAX || h.is_null() { return None; }
        let out = hicon_rgba(h);
        DestroyIcon(h);
        out
    }
}
#[cfg(windows)]
fn icon_thumb(img: &(usize, usize, Vec<u8>)) -> Vec<u8> {
    // Miniatura 32×32 para comparar contra el genérico sin importar tamaño.
    let (w, h, px) = img;
    let mut out = vec![0u8; 32 * 32 * 4];
    for y in 0..32 {
        for x in 0..32 {
            let sx = (x * w / 32).min(w - 1);
            let sy = (y * h / 32).min(h - 1);
            out[(y * 32 + x) * 4..(y * 32 + x) * 4 + 4]
                .copy_from_slice(&px[(sy * w + sx) * 4..(sy * w + sx) * 4 + 4]);
        }
    }
    out
}
#[cfg(windows)]
fn is_generic_icon(img: &(usize, usize, Vec<u8>)) -> bool {
    // Huellas del genérico de Windows (documento y ventana de aplicación
    // de shell32): si el candidato es eso, se sigue probando la cadena.
    static GENERIC: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    let generic = GENERIC.get_or_init(|| {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let shell = format!(r"{root}\System32\shell32.dll");
        [0, 1, 2].iter()
            .filter_map(|i| raw_private_icon(&shell, *i, 48))
            .map(|img| icon_thumb(&img))
            .collect()
    });
    if generic.is_empty() { return false; }
    let thumb = icon_thumb(img);
    generic.iter().any(|g| {
        let diff: u64 = thumb.iter().zip(g.iter()).map(|(a, b)| a.abs_diff(*b) as u64).sum();
        diff / thumb.len() as u64 <= 10
    })
}
#[cfg(windows)]
fn try_icon_candidate(path: &str, index: Option<i32>) -> Option<(usize, usize, Vec<u8>)> {
    // Caché global por candidato (también negativos): la misma DLL de
    // servicio aparece en muchos svchost y no se extrae dos veces.
    static CACHE: std::sync::Mutex<Option<HashMap<String, Option<(usize, usize, Vec<u8>)>>>> = std::sync::Mutex::new(None);
    let key = format!("{path}\t{}", index.map(|i| i.to_string()).unwrap_or_default());
    if let Ok(g) = CACHE.lock() { if let Some(m) = g.as_ref() { if let Some(v) = m.get(&key) { return v.clone(); } } }
    let out = try_icon_candidate_uncached(path, index);
    if let Ok(mut g) = CACHE.lock() { g.get_or_insert_with(HashMap::new).insert(key, out.clone()); }
    out
}
#[cfg(windows)]
fn try_icon_candidate_uncached(path: &str, index: Option<i32>) -> Option<(usize, usize, Vec<u8>)> {
    use windows_sys::Win32::UI::Shell::{ExtractIconExW, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGFI_SMALLICON};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};
    if path.is_empty() || !std::path::Path::new(path).is_file() { return None; }
    let indices: Vec<i32> = match index { Some(i) => vec![i], None => (0..3).collect() };
    for size in [48, 32] {
        for i in &indices {
            let out = raw_private_icon(path, *i, size);
            if icon_pixels_valid(&out) {
                let out = out.unwrap();
                if !is_generic_icon(&out) { return Some(out); }
            }
        }
    }
    unsafe {
        let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // ExtractIconEx con el índice pedido (o el primero).
        for large in [true, false] {
            let (mut big, mut small): (HICON, HICON) = (std::ptr::null_mut(), std::ptr::null_mut());
            let n = ExtractIconExW(wide.as_ptr(), index.unwrap_or(0), &mut big, &mut small, 1);
            let h = if large { big } else { small };
            let other = if large { small } else { big };
            if !other.is_null() { DestroyIcon(other); }
            if n == 0 || n == u32::MAX || h.is_null() { continue; }
            let out = hicon_rgba(h);
            DestroyIcon(h);
            if icon_pixels_valid(&out) {
                let out = out.unwrap();
                if !is_generic_icon(&out) { return Some(out); }
            }
        }
        // El icono del Explorador, solo sin índice concreto y para .exe/.ico:
        // en DLL suele devolver el genérico, que ya se rechaza arriba.
        let low = path.to_lowercase();
        if index.is_none() && (low.ends_with(".exe") || low.ends_with(".ico")) {
            for flags in [SHGFI_ICON | SHGFI_LARGEICON, SHGFI_ICON | SHGFI_SMALLICON] {
                let mut sfi: SHFILEINFOW = std::mem::zeroed();
                let r = SHGetFileInfoW(wide.as_ptr(), 0, &mut sfi, std::mem::size_of::<SHFILEINFOW>() as u32, flags);
                if r == 0 || sfi.hIcon.is_null() { continue; }
                let out = hicon_rgba(sfi.hIcon);
                DestroyIcon(sfi.hIcon);
                if icon_pixels_valid(&out) {
                    let out = out.unwrap();
                    if !is_generic_icon(&out) { return Some(out); }
                }
            }
        }
        None
    }
}
#[cfg(windows)]
fn folder_icon_candidates(path: &str) -> Vec<String> {
    // Binarios de la carpeta del producto (compañeros con el logo de la
    // compañía), cacheados por carpeta. System32 no se barre: es enorme
    // y daría iconos de otra cosa.
    static CACHE: std::sync::Mutex<Option<HashMap<String, Vec<String>>>> = std::sync::Mutex::new(None);
    let Some(parent) = std::path::Path::new(path).parent() else { return Vec::new() };
    let parent_s = parent.to_string_lossy().to_string();
    let low = parent_s.to_lowercase();
    if low.ends_with(r"\system32") || low.ends_with(r"\syswow64") || low.ends_with(r"\windows")
        || low.contains(r"\windows\systemapps") || low.contains(r"\windowsapps\") {
        return Vec::new();
    }
    if let Ok(mut g) = CACHE.lock() {
        let cache = g.get_or_insert_with(HashMap::new);
        if let Some(v) = cache.get(&parent_s) { return v.clone(); }
        let stem = std::path::Path::new(path).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut scored: Vec<(i32, String)> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(parent) {
            for entry in entries.take(256).flatten() {
                let p = entry.path();
                let name = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                if !(name.ends_with(".exe") || name.ends_with(".dll") || name.ends_with(".ico")
                    || name.ends_with(".cpl") || name.ends_with(".ocx")) { continue; }
                let cand_stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(&name);
                let mut score = 0i32;
                if cand_stem == stem { score += 100; }
                if cand_stem.contains(&stem) || stem.contains(cand_stem) { score += 40; }
                if name.ends_with(".ico") { score += 25; }
                if name.contains("icon") || name.contains("logo") || name.contains("brand") { score += 20; }
                if name.ends_with(".exe") { score += 10; }
                scored.push((score, p.to_string_lossy().to_string()));
            }
        }
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        let out: Vec<String> = scored.into_iter().take(14).map(|(_, p)| p).collect();
        cache.insert(parent_s, out.clone());
        return out;
    }
    Vec::new()
}
#[cfg(windows)]
fn extract_icon_rgba(candidates: &str) -> Option<(usize, usize, Vec<u8>)> {
    let mut seen: Vec<String> = Vec::new();
    let mut paths: Vec<String> = Vec::new();
    for line in candidates.lines() {
        let line = line.trim();
        if line.is_empty() || seen.iter().any(|x| x.eq_ignore_ascii_case(line)) { continue; }
        seen.push(line.to_string());
        let (path, index) = match line.split_once('\t') {
            Some((p, i)) => (p.trim(), i.trim().parse::<i32>().ok()),
            None => (line, None),
        };
        paths.push(path.to_string());
        if let Some(img) = try_icon_candidate(path, index) { return Some(img); }
    }
    // Carpeta del producto: compañeros con el logo de la compañía.
    for path in paths.iter().take(4) {
        for cand in folder_icon_candidates(path) {
            if cand.eq_ignore_ascii_case(path) { continue; }
            if let Some(img) = try_icon_candidate(&cand, None) { return Some(img); }
        }
    }
    None
}
#[cfg(windows)]
unsafe fn hicon_rgba(h: windows_sys::Win32::UI::WindowsAndMessaging::HICON) -> Option<(usize, usize, Vec<u8>)> {
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetIconInfo, ICONINFO};
    let mut info: ICONINFO = std::mem::zeroed();
    if GetIconInfo(h, &mut info) == 0 { return None; }
    let free = |info: &ICONINFO| { if !info.hbmColor.is_null() { DeleteObject(info.hbmColor as _); } if !info.hbmMask.is_null() { DeleteObject(info.hbmMask as _); } };
    if info.hbmColor.is_null() { free(&info); return None; }
    let mut bmp: BITMAP = std::mem::zeroed();
    GetObjectW(info.hbmColor as _, std::mem::size_of::<BITMAP>() as i32, &mut bmp as *mut _ as _);
    let (w, hh) = (bmp.bmWidth.max(1) as usize, bmp.bmHeight.max(1) as usize);
    let dc = CreateCompatibleDC(std::ptr::null_mut());
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = w as i32;
    bi.bmiHeader.biHeight = -(hh as i32);
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;
    let mut pixels = vec![0u8; w * hh * 4];
    let got = GetDIBits(dc, info.hbmColor, 0, hh as u32, pixels.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS);
    // Iconos antiguos sin alfa: la máscara dice qué píxeles son transparentes.
    let any_alpha = pixels.iter().skip(3).step_by(4).any(|a| *a != 0);
    let mut mask = vec![0u8; w * hh * 4];
    let have_mask = !any_alpha && !info.hbmMask.is_null() && GetDIBits(dc, info.hbmMask, 0, hh as u32, mask.as_mut_ptr() as _, &mut bi, DIB_RGB_COLORS) != 0;
    DeleteDC(dc);
    free(&info);
    if got == 0 { return None; }
    for (i, px) in pixels.chunks_exact_mut(4).enumerate() {
        px.swap(0, 2);
        if !any_alpha { px[3] = if have_mask && mask[i * 4] != 0 { 0 } else { 255 }; }
    }
    Some((w, hh, pixels))
}
#[cfg(not(windows))]
fn extract_icon_rgba(_path: &str) -> Option<(usize, usize, Vec<u8>)> { None }

pub fn color_for(n: &str) -> Color32 {
    // Paleta sobria de avatar: color propio y estable por aplicación.
    const C: [(u8, u8, u8); 8] = [(14, 116, 144), (109, 40, 217), (13, 148, 136), (180, 83, 9),
        (21, 128, 61), (37, 99, 235), (190, 24, 93), (71, 85, 105)];
    let c = C[n.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)) % 8];
    Color32::from_rgb(c.0, c.1, c.2)
}
pub fn initials(n: &str) -> String {
    n.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "•".into())
}
pub fn paint_icon(ui: &egui::Ui, rect: Rect, name: &str, tex: Option<&egui::TextureHandle>) {
    if let Some(tex) = tex {
        ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        avatar_app_icon(ui.painter(), rect, name);
    }
}
/// Último respaldo digno cuando ningún binario da logo: avatar redondeado
/// estilo Glint con inicial y color propio. Nunca el cuadrado genérico
/// azul de Windows que Kevin rechazó.
pub fn avatar_app_icon(p: &egui::Painter, rect: Rect, name: &str) {
    let base = color_for(name);
    let r = rect.shrink(rect.width() * 0.03);
    let radius = r.width() * 0.28;
    th::paint_shadows(p, r, radius, &th::raised());
    p.rect(r, radius, base, Stroke::new(1.0_f32, alpha(Color32::WHITE, 0.18)));
    // Brillo superior de cristal.
    let top = Rect::from_min_max(r.min, pos2(r.max.x, r.min.y + r.height() * 0.52));
    p.rect_filled(top, egui::Rounding { nw: radius, ne: radius, sw: 0.0, se: 0.0 }, alpha(Color32::WHITE, 0.14));
    p.text(r.center(), Align2::CENTER_CENTER, initials(name), th::semi((r.width() * 0.46).max(9.0)), Color32::WHITE);
}

impl Grifo {
    pub fn app_texture(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureHandle> {
        if let Some(t) = self.icons.get(path) { return t.clone(); }
        let tex = extract_icon_rgba(path).map(|(w, h, rgba)| ctx.load_texture(format!("icon-{path}"), egui::ColorImage::from_rgba_unmultiplied([w, h], &rgba), egui::TextureOptions::LINEAR));
        self.icons.insert(path.to_string(), tex.clone());
        tex
    }
    /// Icono de la app (del .exe) o un mosaico con su inicial.
    pub fn paint_app_icon(&mut self, ui: &egui::Ui, rect: Rect, name: &str, path: &str) {
        if let Some(tex) = self.app_texture(ui.ctx(), path) {
            ui.painter().image(tex.id(), rect, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
        } else {
            avatar_app_icon(ui.painter(), rect, name);
        }
    }
    pub fn textures(&mut self, ctx: &egui::Context, paths: impl Iterator<Item = String>) -> HashMap<String, Option<egui::TextureHandle>> {
        paths.map(|p| { let t = self.app_texture(ctx, &p); (p, t) }).collect()
    }
    pub fn app_icon(&mut self, ui: &mut egui::Ui, size: f32, name: &str, path: &str) {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
        self.paint_app_icon(ui, r, name, path);
    }

    // =================== Fotograma ===================
    pub fn frame(&mut self, ctx: &egui::Context) {
        // Las fuentes nuevas valen desde el fotograma siguiente: el primero no pinta nada.
        if !self.fonts_ready { th::install_fonts(ctx); self.fonts_ready = true; ctx.request_repaint(); return; }
        if self.logo.is_none() {
            if let Some((w, h, rgba)) = decode_logo() {
                self.logo = Some(ctx.load_texture("grifo-logo", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba), egui::TextureOptions::LINEAR));
            }
        }
        // Como Glint (retenido): sin datos nuevos no se clona estado ni se
        // repinta en bucle. La sincronización solo ocurre con instantánea
        // nueva (1 s visible); la interacción repinta por egui al momento.
        let seq = core().snap.seq;
        if seq != self.last_seq { self.last_seq = seq; self.sync(); }
        if self.selected.is_empty() { if let Some(a) = self.snap.apps.first() { self.selected = a.key.clone(); } }
        // Tema: claro / oscuro / sistema (se vuelve a leer cada 20 s)
        if self.last_sys_check.elapsed() > Duration::from_secs(20) { self.sys_light = system::system_light(); self.last_sys_check = Instant::now(); }
        let sys = ctx.system_theme().map(|t| t == egui::Theme::Light).or(self.sys_light).unwrap_or(false);
        let light = match self.settings.theme { 0 => true, 1 => false, _ => sys };
        th::set_light(light);
        th::set_accent(self.settings.accent);
        th::set_motion(self.settings.motion);
        th::set_compact(self.settings.compact);
        let key = (light, self.settings.accent, self.settings.motion, self.settings.compact);
        if key != self.style_key { self.style_key = key; th::apply_style(ctx); }
        // Actualizaciones
        self.poll_update(ctx);
        if self.settings.check_updates && self.update_rx.is_none() && self.update_text == "Sin comprobar todavía." && self.started.elapsed() > Duration::from_millis(1500) { self.start_update_check(); }
        if self.autostart_real.is_none() && self.started.elapsed() > Duration::from_millis(800) {
            let real = system::autostart_enabled();
            self.autostart_real = Some(real);
            if real != self.settings.autostart && cfg!(windows) { let mut s = self.settings.clone(); s.autostart = real; core().update_settings(s); }
        }
        // Bandeja
        if core::SHOW_REQ.swap(false, Ordering::Relaxed) {
            crate::backend::UI_VISIBLE.store(true, Ordering::Relaxed);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
            // Repintado completo al mostrar: la superficie puede venir
            // vacía tras estar oculta/minimizada.
            self.restore_frames = 3;
            ctx.request_repaint();
        }
        if ctx.input(|i| i.viewport().close_requested()) && self.settings.close_to_tray && cfg!(windows) && !core::EXIT_REQ.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false)); crate::backend::UI_VISIBLE.store(false, Ordering::Relaxed);
            core().save_runtime();
        }
        self.shortcuts(ctx);
        if self.dialog.is_none() { if let Some((p, n)) = self.pending.iter().find(|(p, _)| !self.snoozed.contains(p)).cloned() { self.dialog = Some(Dialog::Ask(p, n)); } }
        // Sin bucle de repintado: el siguiente fotograma llega con la
        // instantánea nueva o con interacción/animación de egui. Solo se
        // programa despertar para avisos que caducan y chequeos diferidos.
        let (minimized, focused) = ctx.input(|i| {
            let v = i.viewport();
            (v.minimized.unwrap_or(false), v.focused.unwrap_or(false))
        });
        // Restaurar desde minimizada (barra de tareas) o recuperar el foco
        // vuelve a marcar la interfaz visible y fuerza repintado completo;
        // sin esto el fotograma salía vacío y la ventana quedaba gris.
        let (visible, forzar) = ventana_visible(minimized, self.was_minimized, focused,
            crate::backend::UI_VISIBLE.load(Ordering::Relaxed));
        crate::backend::UI_VISIBLE.store(visible, Ordering::Relaxed);
        if forzar { self.restore_frames = 3; }
        self.was_minimized = minimized;
        if self.restore_frames > 0 { self.restore_frames -= 1; ctx.request_repaint(); }
        // Isla flotante siempre encima, también con Grifo en la bandeja.
        crate::island_native::ensure_started();
        if minimized || !visible {
            if self.settings.widget_on { ctx.request_repaint_after(Duration::from_secs(1)); }
            else { ctx.request_repaint_after(Duration::from_secs(5)); }
            return;
        }
        if !self.notices.is_empty() { ctx.request_repaint_after(Duration::from_millis(500)); }
        else if self.started.elapsed() < Duration::from_secs(3) { ctx.request_repaint_after(Duration::from_millis(400)); }

        // Fondo exterior con esquinas Mac; los paneles pintan transparente
        // para no taparlas con un cuadrado.
        th::paint_window_background(&ctx.layer_painter(egui::LayerId::background()), ctx.screen_rect(), th::window_radius(ctx));
        self.rail(ctx);
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::TRANSPARENT)).show(ctx, |ui| {
            self.header(ui);
            let sheet = Rect::from_min_max(pos2(ui.max_rect().left(), ui.max_rect().top() + th::HEADER_H), ui.max_rect().max);
            let tk = t();
            let rounding = egui::Rounding { nw: th::RADIUS_SHEET, ne: 0.0, sw: 0.0, se: th::window_radius(ctx) };
            ui.painter().rect(sheet, rounding, tk.background, Stroke::new(1.0_f32, tk.border));
            let inner = sheet.shrink2(vec2(sp(6.0), sp(4.0)));
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(sheet.shrink(1.0));
            let k = th::glide((self.page_since.elapsed().as_secs_f32() / th::base().max(0.001)).min(1.0));
            if k < 1.0 { child.set_opacity(0.35 + 0.65 * k); child.add_space((1.0 - k) * 6.0); ctx.request_repaint(); }
            self.page_ui(&mut child);
        });
        self.toasts(ctx);
        self.dialogs(ctx);
        self.palette_ui(ctx);
        // Línea alrededor de la ventana, encima de todo.
        th::paint_window_border(ctx);
    }

    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let (ck, alt_l, alt_r, comma, esc) = ctx.input_mut(|i| (
            i.consume_key(Modifiers::COMMAND, Key::K) || i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::P),
            i.consume_key(Modifiers::ALT, Key::ArrowLeft), i.consume_key(Modifiers::ALT, Key::ArrowRight),
            i.consume_key(Modifiers::COMMAND, Key::Comma), i.key_pressed(Key::Escape)));
        if ck { self.palette = if self.palette.is_some() { None } else { Some(PaletteState { query: String::new(), sel: 0, opened: Instant::now() }) }; }
        if alt_l { self.go_back(); }
        if alt_r { self.go_fwd(); }
        if comma { self.go(Page::Ajustes); }
        if esc && self.palette.is_some() { self.palette = None; }
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
        for (i, k) in keys.iter().enumerate() {
            if ctx.input_mut(|inp| inp.consume_key(Modifiers::COMMAND, *k)) { self.go(Page::ALL[i]); }
        }
    }

    // =================== Barra lateral (sidebar de Glint) ===================
    fn rail(&mut self, ctx: &egui::Context) {
        let tk = t();
        egui::SidePanel::left("rail").exact_width(th::SIDEBAR_W).resizable(false).show_separator_line(false)
            .frame(egui::Frame::none().fill(Color32::TRANSPARENT).inner_margin(egui::Margin { left: sp(2.5), right: sp(2.5), top: sp(3.0), bottom: sp(3.0) }))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                // Logo y nombre; la franja también arrastra la ventana
                let (head, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click_and_drag());
                if resp.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
                let logo_r = Rect::from_min_size(pos2(head.left() + sp(1.5), head.center().y - 12.0), Vec2::splat(24.0));
                if let Some(l) = &self.logo { ui.painter().image(l.id(), logo_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE); }
                ui.painter().text(pos2(logo_r.right() + sp(2.5), head.center().y - 7.0), Align2::LEFT_CENTER, "Grifo", th::semi(th::SM), tk.foreground);
                ui.painter().text(pos2(logo_r.right() + sp(2.5), head.center().y + 8.0), Align2::LEFT_CENTER, i18n::tr("Control de tráfico"), th::font(th::XXS), tk.muted_fg);
                ui.add_space(sp(2.0));
                let groups: [(&str, &[Page]); 3] = [("Tráfico", &[Page::Actividad, Page::Filtros, Page::Aplicaciones, Page::Redes]),
                    ("Control", &[Page::Reglas, Page::Bloqueador, Page::Prioridades, Page::Cuotas]), ("Registro", &[Page::Estadisticas, Page::Historial])];
                for (g, pages) in groups {
                    ui.add_space(sp(2.5));
                    ui.horizontal(|ui| { ui.add_space(sp(2.0)); kit::label(ui, g, th::XS, tk.muted_fg); });
                    ui.add_space(sp(1.0));
                    for p in pages { let badge = self.badge(*p); self.nav_row(ui, *p, &badge); }
                }
                // Abajo: medidor en vivo, Ajustes y Actualizaciones (como "Settings" al pie de la barra de Glint)
                let bottom_h = 112.0 + sp(2.0) + th::NAV_ROW * 3.0 + 6.0;
                let room = ui.available_height() - bottom_h;
                if room > 0.0 { ui.add_space(room); }
                self.rail_meter(ui);
                ui.add_space(sp(2.0));
                self.nav_row(ui, Page::Ajustes, "");
                let badge = if self.update_url.is_some() { "1".to_string() } else { String::new() };
                self.nav_row(ui, Page::Actualizaciones, &badge);
                self.nav_row(ui, Page::Ayuda, "");
            });
    }
    fn badge(&self, p: Page) -> String {
        let n = match p {
            Page::Actividad => self.snap.apps.len(),
            Page::Reglas => self.rules.len(),
            Page::Filtros => self.settings.filters.len(),
            Page::Cuotas => self.quotas.len(),
            Page::Bloqueador => self.pending.len(),
            _ => 0,
        };
        if n == 0 { String::new() } else { n.to_string() }
    }
    fn nav_row(&mut self, ui: &mut egui::Ui, p: Page, badge: &str) {
        let tk = t();
        let sel = self.page == p || (p == Page::Ajustes && self.page == Page::Ajustes);
        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), th::NAV_ROW), Sense::click());
        let base = if sel { tk.current } else { Color32::TRANSPARENT };
        kit::hover_fill(ui, &resp, resp.id, th::RADIUS, base);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + sp(2.0) + 8.0, rect.center().y), Vec2::splat(16.0)), p.icon(), if sel { tk.primary } else { tk.muted_fg });
        ui.painter().text(pos2(rect.left() + sp(2.0) + 16.0 + sp(2.5), rect.center().y), Align2::LEFT_CENTER, i18n::tr(p.title()), if sel { th::semi(th::SM) } else { th::font(th::SM) }, tk.foreground);
        if !badge.is_empty() {
            let warn = p == Page::Bloqueador || p == Page::Actualizaciones;
            if warn {
                let g = ui.painter().layout_no_wrap(badge.to_string(), th::font(th::XXS), tk.primary_fg);
                let br = Rect::from_center_size(pos2(rect.right() - sp(2.0) - g.size().x / 2.0 - 3.0, rect.center().y), vec2(g.size().x + sp(3.0), 16.0));
                ui.painter().rect_filled(br, th::PILL, tk.primary);
                ui.painter().galley(br.center() - g.size() / 2.0, g, tk.primary_fg);
            } else {
                ui.painter().text(pos2(rect.right() - sp(2.0), rect.center().y), Align2::RIGHT_CENTER, badge, th::font(th::XS), tk.faint);
            }
        }
        let resp = if p.shortcut().is_empty() { resp } else { resp.on_hover_text(format!("{}  ·  {}", i18n::tr(p.title()), p.shortcut())) };
        if resp.clicked() { self.go(p); }
    }
    fn rail_meter(&mut self, ui: &mut egui::Ui) {
        let tk = t();
        let w = ui.available_width();
        egui::Frame::none().fill(if tk.dark { alpha(Color32::WHITE, 0.03) } else { alpha(Color32::WHITE, 0.6) }).rounding(th::r(kit::card_radius()))
            .stroke(Stroke::new(1.0_f32, tk.border)).inner_margin(egui::Margin::same(sp(3.0))).show(ui, |ui| {
                ui.set_width(w - sp(6.0));
                ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = sp(1.0);
                ui.horizontal(|ui| {
                    icons::icon(ui, Icon::Down, 13.0, tk.dl);
                    kit::label(ui, backend::fmt_speed(self.snap.rx_bps, self.units()), th::XS, tk.foreground);
                    ui.add_space(sp(1.0));
                    icons::icon(ui, Icon::Up, 13.0, tk.ul);
                    kit::label(ui, backend::fmt_speed(self.snap.tx_bps, self.units()), th::XS, tk.foreground);
                });
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::hover());
                let data: Vec<(u64, u64)> = self.ring.iter().rev().take(80).rev().copied().collect();
                if data.len() > 1 {
                    let max = data.iter().map(|d| d.0.max(d.1)).max().unwrap_or(1).max(1024) as f32 * 1.1;
                    for (i, c) in [(0, tk.dl), (1, tk.ul)] {
                        let pts: Vec<egui::Pos2> = data.iter().enumerate().map(|(k, d)| pos2(r.left() + k as f32 / (data.len() - 1) as f32 * r.width(), r.bottom() - (if i == 0 { d.0 } else { d.1 }) as f32 / max * r.height())).collect();
                        ui.painter().add(egui::Shape::line(pts, Stroke::new(1.3_f32, alpha(c, 0.9))));
                    }
                }
                let (txt, col) = if self.snap.demo { ("Modo demostración", tk.warning) } else if !self.snap.etw_ok { ("Sin medición por app", tk.warning) } else { ("Red real de Windows", tk.muted_fg) };
                ui.horizontal(|ui| {
                    let (d, _) = ui.allocate_exact_size(Vec2::splat(8.0), Sense::hover());
                    ui.painter().circle_filled(d.center(), 3.5, if col == tk.muted_fg { tk.success } else { col });
                    kit::label(ui, txt, th::XXS + 0.5, tk.muted_fg);
                });
                });
            });
    }

    // =================== Cabecera (barra de dirección de Glint) ===================
    fn header(&mut self, ui: &mut egui::Ui) {
        let tk = t();
        let ctx = ui.ctx().clone();
        let bar = Rect::from_min_size(ui.max_rect().min, vec2(ui.max_rect().width(), th::HEADER_H));
        let drag = ui.interact(bar, ui.id().with("titlebar"), Sense::click_and_drag());
        if drag.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
        if drag.double_clicked() { let m = ctx.input(|i| i.viewport().maximized.unwrap_or(false)); ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!m)); }
        let mut hui = ui.new_child(egui::UiBuilder::new().max_rect(bar.shrink2(vec2(0.0, 8.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        let ui = &mut hui;
        ui.spacing_mut().item_spacing.x = sp(1.0);
        ui.add_space(sp(1.0));
        ui.add_enabled_ui(!self.back.is_empty(), |ui| { if kit::icon_button(ui, Icon::ArrowLeft, "Atrás (Alt+Izquierda)").clicked() { self.go_back(); } });
        ui.add_enabled_ui(!self.fwd.is_empty(), |ui| { if kit::icon_button(ui, Icon::ArrowRight, "Adelante (Alt+Derecha)").clicked() { self.go_fwd(); } });
        ui.add_space(sp(1.0));
        // Ventana: botones de Windows a la derecha (46 × 32)
        let caption_w = 34.0 * 3.0 + sp(1.5);
        let avail = ui.available_width() - caption_w - sp(2.0);
        let search_w = 250.0f32.min(avail * 0.35);
        let addr_w = avail - search_w - sp(2.0) - 34.0;
        // Barra de dirección
        let (ar, aresp) = ui.allocate_exact_size(vec2(addr_w, 32.0), Sense::click());
        ui.painter().rect(ar, th::RADIUS_FIELD, tk.field, Stroke::new(1.0_f32, if aresp.hovered() { tk.input } else { tk.border }));
        let mut x = ar.left() + sp(2.5);
        icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 8.0, ar.center().y), Vec2::splat(15.0)), Icon::Monitor, tk.muted_fg);
        x += 16.0 + sp(2.0);
        let crumbs: Vec<(String, bool)> = {
            let mut v = vec![("Este equipo".to_string(), false), (self.page.title().to_string(), true)];
            if self.page == Page::Actividad { if let Some(a) = self.snap.apps.iter().find(|a| a.key == self.selected) { v.last_mut().unwrap().1 = false; v.push((a.name.clone(), true)); } }
            if self.page == Page::Ajustes { v.last_mut().unwrap().1 = false; v.push((settings_page::PAGES[self.settings_page.min(settings_page::PAGES.len() - 1)].0.to_string(), true)); }
            v
        };
        for (i, (c, last)) in crumbs.iter().enumerate() {
            if i > 0 {
                icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 6.0, ar.center().y), Vec2::splat(12.0)), Icon::ChevronRight, tk.faint);
                x += 12.0 + sp(2.0);
            }
            let g = ui.painter().layout_no_wrap(i18n::tr_dyn(c), if *last { th::semi(th::SM) } else { th::font(th::SM) }, if *last { tk.foreground } else { tk.muted_fg });
            let cr = Rect::from_min_size(pos2(x - 4.0, ar.top() + 4.0), vec2(g.size().x + 8.0, ar.height() - 8.0));
            let cresp = ui.interact(cr, ui.id().with(("crumb", i)), Sense::click());
            if cresp.hovered() && !*last { ui.painter().rect_filled(cr, th::RADIUS_SM, tk.hover); }
            if cresp.clicked() && i == 0 { self.go(Page::Actividad); }
            if cresp.clicked() && i == 1 && !*last { let p = self.page; self.page_since = Instant::now(); if p == Page::Actividad { self.selected.clear(); } }
            let gw = g.size().x;
            ui.painter().galley(pos2(x, ar.center().y - g.size().y / 2.0), g, tk.foreground);
            x += gw + sp(2.0);
        }
        if aresp.clicked() { self.palette = Some(PaletteState { query: String::new(), sel: 0, opened: Instant::now() }); }
        ui.add_space(sp(1.0));
        let hint = match self.page { Page::Aplicaciones => "Buscar aplicación", Page::Historial => "Buscar en el historial", _ => "Buscar aplicación o conexión" };
        let target = match self.page { Page::Aplicaciones => &mut self.apps_search, Page::Historial => &mut self.hist_search, _ => &mut self.search };
        let r = kit::field(ui, target, hint, search_w, Some(Icon::Search));
        if r.changed() && !matches!(self.page, Page::Aplicaciones | Page::Historial | Page::Actividad) { self.go(Page::Actividad); }
        if kit::icon_button(ui, Icon::Command, "Paleta de comandos (Ctrl+K)").clicked() { self.palette = Some(PaletteState { query: String::new(), sel: 0, opened: Instant::now() }); }
        // Botones de ventana como los de Glint (title_bar.rs con WindowDots): puntos de 13 px en huecos de 34 px;
        // al pasar el ratón por el grupo, los tres muestran su signo (×, −, □) en negro al 65 %.
        let close_tip = if self.settings.close_to_tray { "Cerrar a la bandeja" } else { "Cerrar" };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(sp(1.5));
            let group = Rect::from_min_max(pos2(ui.max_rect().right() - sp(1.5) - 34.0 * 3.0, bar.top()), pos2(ui.max_rect().right(), bar.bottom()));
            let group_hover = ui.rect_contains_pointer(group);
            let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            for kind in [2u8, 1, 0] {
                let (r, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
                let own = match kind { 0 => Color32::from_rgb(0xfe, 0xbc, 0x2e), 1 => Color32::from_rgb(0x28, 0xc8, 0x40), _ => Color32::from_rgb(0xff, 0x5f, 0x57) };
                let col = if focused || group_hover { own } else { alpha(tk.foreground, 0.22) };
                let c = r.center();
                ui.painter().circle_filled(c, 6.5, col);
                if resp.is_pointer_button_down_on() { ui.painter().circle_filled(c, 6.5, alpha(Color32::BLACK, 0.15)); }
                if group_hover {
                    let st = Stroke::new(1.2_f32, alpha(Color32::BLACK, 0.65));
                    match kind {
                        0 => { ui.painter().line_segment([pos2(c.x - 3.2, c.y), pos2(c.x + 3.2, c.y)], st); }
                        1 => {
                            if maximized {
                                ui.painter().rect_stroke(Rect::from_center_size(c + vec2(-0.8, 0.8), Vec2::splat(4.4)), 0.6, st);
                                ui.painter().line_segment([pos2(c.x - 1.0, c.y - 3.0), pos2(c.x + 3.0, c.y - 3.0)], st);
                                ui.painter().line_segment([pos2(c.x + 3.0, c.y - 3.0), pos2(c.x + 3.0, c.y + 1.0)], st);
                            } else { ui.painter().rect_stroke(Rect::from_center_size(c, Vec2::splat(5.6)), 0.8, st); }
                        }
                        _ => {
                            ui.painter().line_segment([pos2(c.x - 3.0, c.y - 3.0), pos2(c.x + 3.0, c.y + 3.0)], st);
                            ui.painter().line_segment([pos2(c.x + 3.0, c.y - 3.0), pos2(c.x - 3.0, c.y + 3.0)], st);
                        }
                    }
                }
                let tip = ["Minimizar", if maximized { "Restaurar" } else { "Maximizar" }, close_tip][kind as usize];
                if resp.on_hover_text(tip).clicked() {
                    match kind {
                        0 => ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)),
                        1 => ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized)),
                        _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    }
                }
            }
        });
    }

    // =================== Avisos flotantes ===================
    fn toasts(&mut self, ctx: &egui::Context) {
        let tk = t();
        let list: Vec<Notice> = self.notices.iter().rev().take(3).cloned().collect();
        if list.is_empty() { return; }
        let screen = ctx.screen_rect();
        let mut y = screen.bottom() - sp(16.0);
        for (i, n) in list.iter().enumerate() {
            let age = n.at.elapsed().as_secs_f32();
            let k = th::enter((age / th::base().max(0.001)).min(1.0)) * (1.0 - ((age - 6.2) / 0.6).clamp(0.0, 1.0));
            let w = 360.0;
            let area = egui::Area::new(egui::Id::new(("toast", i))).order(egui::Order::Tooltip).fixed_pos(pos2(screen.right() - w - sp(5.0), y - 60.0)).interactable(false);
            let out = area.show(ctx, |ui| {
                ui.set_opacity(k);
                let idx = ui.painter().add(egui::Shape::Noop);
                let r = egui::Frame::none().fill(tk.popover).rounding(th::r(th::RADIUS_FLOAT)).stroke(Stroke::new(1.0_f32, tk.border)).inner_margin(egui::Margin::same(sp(3.0))).show(ui, |ui| {
                    ui.set_width(w - sp(6.0));
                    ui.horizontal(|ui| {
                        icons::icon(ui, if n.warn { Icon::Warning } else { Icon::Info }, 16.0, if n.warn { tk.warning } else { tk.primary });
                        ui.add(egui::Label::new(egui::RichText::new(i18n::tr_dyn(&n.text)).size(th::XS + 0.5).color(tk.foreground)).wrap());
                    });
                });
                let shapes: Vec<egui::Shape> = th::floating().iter().map(|s| egui::Shape::Rect(s.as_shape(r.response.rect, egui::Rounding::same(th::RADIUS_FLOAT)))).collect();
                ui.painter().set(idx, egui::Shape::Vec(shapes));
                r.response.rect.height()
            });
            y -= out.inner + sp(2.0);
            if k > 0.0 && k < 1.0 { ctx.request_repaint(); }
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui) {
        match self.page {
            Page::Actividad => self.page_actividad(ui),
            Page::Filtros => self.page_filtros(ui),
            Page::Aplicaciones => self.page_aplicaciones(ui),
            Page::Redes => self.page_redes(ui),
            Page::Reglas => self.page_reglas(ui),
            Page::Bloqueador => self.page_bloqueador(ui),
            Page::Prioridades => self.page_prioridades(ui),
            Page::Cuotas => self.page_cuotas(ui),
            Page::Estadisticas => self.page_estadisticas(ui),
            Page::Historial => self.page_historial(ui),
            Page::Ajustes | Page::Actualizaciones | Page::Ayuda => self.page_ajustes(ui),
        }
    }

    // =================== Paleta de comandos (Ctrl+K) ===================
    fn palette_ui(&mut self, ctx: &egui::Context) {
        let Some(mut st) = self.palette.take() else { return };
        let tk = t();
        #[derive(Clone)]
        enum Act { Page(Page), App(String), Theme(usize), Toggle(u8), Update, Folder, NewRule, NewQuota, Settings(usize) }
        let mut items: Vec<(Icon, String, String, Act)> = Vec::new();
        for p in Page::ALL { items.push((p.icon(), format!("Ir a {}", p.title()), p.shortcut().to_string(), Act::Page(p))); }
        for (i, (name, ..)) in settings_page::PAGES.iter().enumerate() { items.push((Icon::Gear, format!("Ajustes › {name}"), String::new(), Act::Settings(i))); }
        let mut seen = std::collections::HashSet::new();
        for a in &self.snap.apps { if seen.insert(a.path.clone()) { items.push((Icon::Apps, a.name.clone(), backend::short_path(&a.path, 46), Act::App(a.path.clone()))); } }
        for r in self.rules.values() { if seen.insert(r.path.clone()) { items.push((Icon::List, r.app.clone(), "regla guardada".into(), Act::App(r.path.clone()))); } }
        items.push((Icon::Sun, "Tema claro".into(), String::new(), Act::Theme(0)));
        items.push((Icon::Moon, "Tema oscuro".into(), String::new(), Act::Theme(1)));
        items.push((Icon::Monitor, "Tema del sistema".into(), String::new(), Act::Theme(2)));
        items.push((Icon::Pause, if self.settings.limiter_on { "Pausar el limitador".into() } else { "Activar el limitador".into() }, String::new(), Act::Toggle(0)));
        items.push((Icon::Ban, if self.settings.blocker_on { "Pausar el bloqueador".into() } else { "Activar el bloqueador".into() }, String::new(), Act::Toggle(1)));
        items.push((Icon::Bars, if self.settings.prio_on { "Pausar las prioridades".into() } else { "Activar las prioridades".into() }, String::new(), Act::Toggle(2)));
        items.push((Icon::Plus, "Nueva regla…".into(), String::new(), Act::NewRule));
        items.push((Icon::Gauge, "Nueva cuota…".into(), String::new(), Act::NewQuota));
        items.push((Icon::Refresh, "Buscar actualizaciones".into(), String::new(), Act::Update));
        items.push((Icon::Folder, "Abrir la carpeta de datos de Grifo".into(), String::new(), Act::Folder));
        let q = st.query.to_lowercase();
        let mut found: Vec<(i32, Vec<usize>, (Icon, String, String, Act))> = items.into_iter().filter_map(|it| fuzzy(&q, &it.1).map(|(s, m)| (s, m, it))).collect();
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.truncate(40);
        let (up, down, enter) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp), i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown), i.consume_key(egui::Modifiers::NONE, egui::Key::Enter)));
        if down { st.sel = (st.sel + 1).min(found.len().saturating_sub(1)); }
        if up { st.sel = st.sel.saturating_sub(1); }
        st.sel = st.sel.min(found.len().saturating_sub(1));
        let mut chosen: Option<Act> = if enter { found.get(st.sel).map(|f| f.2 .3.clone()) } else { None };
        let mut close = false;
        let screen = ctx.screen_rect();
        let k = th::enter((st.opened.elapsed().as_secs_f32() / th::base().max(0.001)).min(1.0));
        if k < 1.0 { ctx.request_repaint(); }
        egui::Area::new(egui::Id::new("palette-veil")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
            let resp = ui.allocate_rect(screen, Sense::click());
            ui.painter().rect_filled(screen.shrink(0.5), th::window_radius(ctx), alpha(Color32::BLACK, (if tk.dark { 0.45 } else { 0.22 }) * k));
            if resp.clicked() { close = true; }
        });
        let w = th::PALETTE_W.min(screen.width() - 80.0);
        egui::Area::new(egui::Id::new("palette")).order(egui::Order::Foreground).fixed_pos(pos2(screen.center().x - w / 2.0, screen.top() + screen.height() * 0.12 - (1.0 - k) * 8.0)).show(ctx, |ui| {
            ui.set_opacity(k);
            let idx = ui.painter().add(egui::Shape::Noop);
            let frame = egui::Frame::none().fill(tk.popover).rounding(th::r(th::RADIUS_XL + 4.0)).stroke(Stroke::new(1.0_f32, tk.border)).inner_margin(egui::Margin::same(sp(2.0)));
            let resp = frame.show(ui, |ui| {
                ui.set_width(w - sp(4.0));
                ui.horizontal(|ui| {
                    ui.set_height(48.0);
                    ui.add_space(sp(2.0));
                    icons::icon(ui, Icon::Search, 20.0, tk.muted_fg);
                    ui.add_space(sp(2.0));
                    let te = ui.add(egui::TextEdit::singleline(&mut st.query).id(egui::Id::new("palette-q")).frame(false).font(th::font(18.0))
                        .hint_text(egui::RichText::new(i18n::tr("Busca una sección, una app o una acción")).color(tk.faint)).desired_width(ui.available_width() - 56.0));
                    te.request_focus();
                    if te.changed() { st.sel = 0; }
                    kit::kbd(ui, "Esc");
                });
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
                ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, tk.border));
                ui.add_space(sp(1.5));
                if found.is_empty() {
                    ui.add_space(sp(4.0));
                    ui.vertical_centered(|ui| kit::label(ui, format!("Nada coincide con “{}”", st.query), th::SM, tk.muted_fg));
                    ui.add_space(sp(4.0));
                }
                egui::ScrollArea::vertical().max_height(th::PALETTE_ROW * 9.0 + 4.0).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (i, (_, marks, (ic, text, hint, act))) in found.iter().enumerate() {
                        let (rect, rresp) = ui.allocate_exact_size(vec2(ui.available_width(), th::PALETTE_ROW + 4.0), Sense::click());
                        let sel = i == st.sel;
                        if sel { ui.painter().rect_filled(rect, th::RADIUS_FIELD, tk.current); if down || up { ui.scroll_to_rect(rect, None); } }
                        else if rresp.hovered() { ui.painter().rect_filled(rect, th::RADIUS_FIELD, tk.hover); }
                        if rresp.hovered() && ctx.input(|i| i.pointer.delta().length() > 0.0) { st.sel = i; }
                        icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(17.0)), *ic, tk.muted_fg);
                        // Texto con las letras encontradas en el color de acento (como Glint)
                        let mut job = egui::text::LayoutJob::default();
                        for (ci, ch) in text.chars().enumerate() {
                            let hit = marks.contains(&ci);
                            job.append(&ch.to_string(), 0.0, egui::TextFormat { font_id: th::font(th::SM + 1.0), color: if hit { tk.primary } else { tk.foreground }, ..Default::default() });
                        }
                        let g = ui.painter().layout_job(job);
                        ui.painter().galley(pos2(rect.left() + 42.0, rect.center().y - g.size().y / 2.0), g, tk.foreground);
                        if !hint.is_empty() { ui.painter().text(pos2(rect.right() - sp(3.0), rect.center().y), Align2::RIGHT_CENTER, i18n::tr(hint), th::font(th::XS), tk.muted_fg); }
                        if rresp.clicked() { chosen = Some(act.clone()); }
                    }
                });
            });
            let shapes: Vec<egui::Shape> = th::floating().iter().map(|s| egui::Shape::Rect(s.as_shape(resp.response.rect, egui::Rounding::same(th::RADIUS_XL + 4.0)))).collect();
            ui.painter().set(idx, egui::Shape::Vec(shapes));
        });
        if let Some(a) = chosen {
            close = true;
            match a {
                Act::Page(p) => self.go(p),
                Act::Settings(i) => { self.go(Page::Ajustes); self.settings_page = i; }
                Act::App(p) => { self.selected = p; self.filter = 0; self.go(Page::Actividad); }
                Act::Theme(i) => { let mut s = self.settings.clone(); s.theme = i; core().update_settings(s); }
                Act::Toggle(i) => { let mut s = self.settings.clone(); match i { 0 => s.limiter_on = !s.limiter_on, 1 => s.blocker_on = !s.blocker_on, _ => s.prio_on = !s.prio_on } core().update_settings(s); }
                Act::Update => { self.go(Page::Actualizaciones); self.start_update_check(); }
                Act::Folder => system::open_folder(&store::data_dir()),
                Act::NewRule => self.dialog = Some(Dialog::Pick(Pick::Rule, String::new())),
                Act::NewQuota => self.dialog = Some(Dialog::Pick(Pick::Quota, String::new())),
            }
        }
        if !close { self.palette = Some(st); }
    }
}

/// Coincidencia difusa: todas las letras de `q` en orden. Puntúa seguidas e inicio de palabra.
pub fn fuzzy(q: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    if q.is_empty() { return Some((0, Vec::new())); }
    let chars: Vec<char> = text.to_lowercase().chars().collect();
    let mut marks = Vec::new();
    let mut score = 0i32;
    let mut at = 0usize;
    let mut prev: Option<usize> = None;
    for qc in q.chars() {
        let pos = (at..chars.len()).find(|&i| chars[i] == qc || fold(chars[i]) == fold(qc))?;
        score += 10;
        if prev.map(|p| p + 1 == pos).unwrap_or(false) { score += 15; }
        if pos == 0 || chars.get(pos.wrapping_sub(1)).map(|c| !c.is_alphanumeric()).unwrap_or(true) { score += 20; }
        marks.push(pos);
        prev = Some(pos);
        at = pos + 1;
    }
    score -= (chars.len() as i32) / 4;
    Some((score, marks))
}
fn fold(c: char) -> char { match c { 'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' | 'ü' => 'u', 'ñ' => 'n', c => c } }

impl eframe::App for Grifo {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        th::apply_mac_corners(frame, ctx);
        self.frame(ctx);
    }
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) { crate::driver::stop(); core().save_all(); }
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] {
        // Ventana principal opaca Glint: el clear es el chrome del tema
        // (la isla es otra ventana nativa, no depende de este clear).
        let c = th::t().chrome;
        [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, 1.0]
    }
}

fn main() -> eframe::Result {
    // DPI por monitor V2 también en runtime (cinturón y tirantes con el
    // manifiesto): sin conciencia DPI, Windows estira la ventana como
    // bitmap al 125/150 % y todo el texto sale borroso. Debe ir antes
    // de crear cualquier ventana; si el manifiesto ya lo fijó, la
    // llamada falla sin efecto y no pasa nada.
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    // Ayudante de actualización portable/ensayo (copia temporal de Grifo):
    // espera a que la copia en uso cierre, reemplaza y reabre.
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--aplicar-actualizacion") {
            let (zip, dir, nombre, pid) = (
                args.get(i + 1).cloned().unwrap_or_default(),
                args.get(i + 2).cloned().unwrap_or_default(),
                args.get(i + 3).cloned().unwrap_or_else(|| "Grifo.exe".into()),
                args.get(i + 4).and_then(|p| p.parse().ok()).unwrap_or(0));
            std::process::exit(updater::aplicar_zip(
                std::path::Path::new(&zip), std::path::Path::new(&dir), &nombre, pid));
        }
    }
    // El mismo .exe renombrado a setup/uninstall actúa como instalador.
    if setup::should_run() { return setup::run(); }
    // Administrador sin pedirlo cada vez: el manifiesto ya eleva al abrir
    // (un UAC). Esto es solo respaldo si el binario no lo llevara: un
    // intento, y si se cancela se sigue con banner corto, sin bucle.
    if cfg!(windows) && !backend::is_admin()
        && !std::env::args().any(|a| a == "--elevated" || a == "--no-admin")
        && system::try_relaunch_as_admin() {
        return Ok(());
    }
    let tray_start = std::env::args().any(|a| a == "--tray");
    if !system::single_instance() { return Ok(()); }
    let settings = core().settings.clone();
    i18n::set_lang(settings.lang);
    th::set_windows_accent(system::windows_accent());
    crate::backend::WIDGET_ON.store(settings.widget_on, Ordering::Relaxed);
    core::start(|| {
        if crate::backend::UI_VISIBLE.load(Ordering::Relaxed) || crate::backend::WIDGET_ON.load(Ordering::Relaxed) {
            if let Some(c) = CTX.get() { c.request_repaint(); }
        }
    });
    system::spawn_tray();
    let hidden = tray_start && settings.start_hidden && cfg!(windows);
    if hidden { crate::backend::UI_VISIBLE.store(false, Ordering::Relaxed); }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1360.0, 860.0]).with_min_inner_size([1020.0, 640.0])
            .with_decorations(false).with_resizable(true)
            // Ventana opaca Glint de siempre, sin backdrop ni acrílico;
            // las esquinas Mac las recorta la región nativa.
            .with_transparent(false)
            .with_title("Grifo").with_visible(!hidden)
            .with_icon(decode_logo().map(|(w, h, rgba)| std::sync::Arc::new(egui::IconData { rgba, width: w, height: h })).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("Grifo", options, Box::new(|cc| { let _ = CTX.set(cc.egui_ctx.clone()); th::install_fonts(&cc.egui_ctx); let mut g = Grifo::new(); g.fonts_ready = true; Ok(Box::new(g)) }))
}
