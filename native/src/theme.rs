//! Tokens de diseño de Grifo, portados de Glint (MIT, © 2025-2026 Shadi Sadi):
//! crates/glint-kit/src/theme.rs (paletas claro/oscuro), theme/size.rs (radios, filas),
//! theme/motion.rs (tiempos y curvas), theme/elevation.rs (sombras).
//! Todo lo visual sale de aquí: ningún color, radio o tiempo suelto en las páginas.
use eframe::egui::{self, epaint::Shadow, Color32, FontFamily, FontId, Rounding, Stroke, Vec2};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

// ---------- Estado global del tema ----------
static LIGHT: AtomicBool = AtomicBool::new(false);
static ACCENT: AtomicUsize = AtomicUsize::new(0);
static WIN_ACCENT: AtomicU32 = AtomicU32::new(0);
static MOTION: AtomicUsize = AtomicUsize::new(0);
static COMPACT: AtomicBool = AtomicBool::new(false);
static SEMIBOLD: AtomicBool = AtomicBool::new(false);

pub fn light() -> bool { LIGHT.load(Ordering::Relaxed) }
pub fn set_light(v: bool) { LIGHT.store(v, Ordering::Relaxed) }
pub fn set_accent(i: usize) { ACCENT.store(i % ACCENTS.len(), Ordering::Relaxed) }
pub fn accent_index() -> usize { ACCENT.load(Ordering::Relaxed) }
/// Acento de Windows (0x00RRGGBB, 0 = desconocido). Glint también sigue el acento del sistema.
pub fn set_windows_accent(rgb: u32) { WIN_ACCENT.store(rgb, Ordering::Relaxed) }
pub fn set_motion(i: usize) { MOTION.store(i, Ordering::Relaxed) }
pub fn set_compact(v: bool) { COMPACT.store(v, Ordering::Relaxed) }

/// Acentos: el primero es el azul agua del logo; "Glint" es el rosa por defecto de Glint.
pub const ACCENTS: [(&str, (u8, u8, u8)); 7] = [
    ("Agua", (14, 165, 233)),
    ("Glint", (236, 72, 153)),
    ("Esmeralda", (16, 185, 129)),
    ("Violeta", (139, 92, 246)),
    ("Ámbar", (245, 158, 11)),
    ("Coral", (248, 113, 113)),
    ("Windows", (0, 120, 212)),
];

// ---------- Utilidades de color ----------
pub fn hsl(h: f32, s: f32, l: f32) -> Color32 { hsla(h, s, l, 1.0) }
pub fn hsla(h: f32, s: f32, l: f32, a: f32) -> Color32 {
    let (s, l) = (s / 100.0, l / 100.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = (h % 360.0) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 { 0 => (c, x, 0.0), 1 => (x, c, 0.0), 2 => (0.0, c, x), 3 => (0.0, x, c), 4 => (x, 0.0, c), _ => (c, 0.0, x) };
    let m = l - c / 2.0;
    let q = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    premul(q(r), q(g), q(b), a)
}
/// Premultiplica en espacio gamma (como CSS y GPUI). `from_rgba_unmultiplied` de egui lo hace en lineal,
/// y un blanco al 9 % saldría casi tres veces más claro que en Glint.
pub fn premul(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    let a = a.clamp(0.0, 1.0);
    let m = |v: u8| (v as f32 * a).round() as u8;
    Color32::from_rgba_premultiplied(m(r), m(g), m(b), (a * 255.0).round() as u8)
}
pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    premul(r, g, b, a)
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}
fn hex(v: u32) -> Color32 { Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8) }

/// Paleta resuelta (equivale a `Tokens` de Glint).
#[derive(Clone, Copy)]
pub struct Tokens {
    pub dark: bool,
    pub background: Color32,  // la hoja
    pub foreground: Color32,  // texto
    pub chrome: Color32,      // marco de la ventana y barra lateral
    pub card: Color32,
    pub popover: Color32,     // menús, diálogos, paleta
    pub muted: Color32,
    pub muted_fg: Color32,    // texto secundario
    pub faint: Color32,       // texto terciario
    pub hover: Color32,       // `accent` en Glint: relleno al pasar el ratón
    pub pressed: Color32,
    pub current: Color32,     // fila elegida en la barra lateral
    pub stroke: Color32,
    pub border: Color32,
    pub input: Color32,
    pub field: Color32,
    pub field_focus: Color32,
    pub primary: Color32,
    pub primary_fg: Color32,
    pub selected: Color32,
    pub selected_hover: Color32,
    pub destructive: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub dl: Color32,
    pub ul: Color32,
}

fn accent_rgb(dark: bool) -> Color32 {
    let i = accent_index();
    if i == 1 { return if dark { hsl(330.0, 81.0, 60.0) } else { hsl(333.0, 71.0, 51.0) }; }
    if i == 6 {
        let w = WIN_ACCENT.load(Ordering::Relaxed);
        if w != 0 { let c = hex(w); return if dark { mix(c, Color32::WHITE, 0.25) } else { c }; }
    }
    let (r, g, b) = ACCENTS[i % ACCENTS.len()].1;
    let c = Color32::from_rgb(r, g, b);
    if dark { c } else { mix(c, Color32::BLACK, 0.12) }
}
fn text_on(c: Color32) -> Color32 {
    let lum = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
    if lum > 160.0 { hsl(240.0, 10.0, 7.0) } else { Color32::WHITE }
}

pub fn t() -> Tokens { if light() { light_tokens() } else { dark_tokens() } }

pub fn dark_tokens() -> Tokens {
    let primary = accent_rgb(true);
    let w = |a: f32| hsla(240.0, 20.0, 100.0, a);
    Tokens {
        dark: true,
        background: hsl(240.0, 6.0, 11.0),
        foreground: hsl(240.0, 9.0, 95.5),
        chrome: hsl(240.0, 7.0, 7.5),
        card: hsl(240.0, 6.0, 13.5),
        popover: hsl(240.0, 6.0, 15.0),
        muted: hsl(240.0, 5.0, 16.5),
        muted_fg: hsl(240.0, 5.0, 64.5),
        faint: hsl(240.0, 4.0, 46.0),
        hover: w(0.07),
        pressed: w(0.11),
        current: w(0.09),
        stroke: w(0.08),
        border: hsl(240.0, 5.0, 18.0),
        input: hsl(240.0, 5.0, 26.0),
        field: hsl(240.0, 6.0, 14.5),
        field_focus: hsl(240.0, 7.0, 8.5),
        primary,
        primary_fg: text_on(primary),
        selected: alpha(primary, 0.17),
        selected_hover: alpha(primary, 0.23),
        destructive: hsl(0.0, 72.0, 60.0),
        success: hex(0x34d399),
        warning: hex(0xfbbf24),
        dl: hex(0x34d399),
        ul: hex(0x38bdf8),
    }
}
pub fn light_tokens() -> Tokens {
    let primary = accent_rgb(false);
    let k = |a: f32| hsla(240.0, 10.0, 10.0, a);
    Tokens {
        dark: false,
        background: Color32::WHITE,
        foreground: hsl(240.0, 10.0, 10.0),
        chrome: hsl(240.0, 6.0, 95.6),
        card: Color32::WHITE,
        popover: Color32::WHITE,
        muted: hsl(240.0, 6.0, 95.0),
        muted_fg: hsl(240.0, 4.0, 40.0),
        faint: hsl(240.0, 4.0, 58.0),
        hover: k(0.055),
        pressed: k(0.10),
        current: k(0.075),
        stroke: k(0.09),
        border: hsl(240.0, 6.0, 90.0),
        input: hsl(240.0, 5.0, 82.0),
        field: Color32::WHITE,
        field_focus: Color32::WHITE,
        primary,
        primary_fg: text_on(primary),
        selected: alpha(primary, 0.11),
        selected_hover: alpha(primary, 0.16),
        destructive: hsl(0.0, 72.0, 51.0),
        success: hex(0x059669),
        warning: hex(0xd97706),
        dl: hex(0x059669),
        ul: hex(0x0284c7),
    }
}

// ---------- Espaciado, radios y tamaños (theme/size.rs) ----------
/// Escala de Glint: `space(n)` = n × 0,25 rem = n × 4 px.
pub const fn sp(n: f32) -> f32 { n * 4.0 }
pub const RADIUS_SM: f32 = 4.0;
pub const RADIUS: f32 = 6.0;
pub const RADIUS_FIELD: f32 = 8.0;
pub const RADIUS_LG: f32 = 8.0;
pub const RADIUS_XL: f32 = 12.0;
pub const RADIUS_FLOAT: f32 = 10.0;
pub const RADIUS_SHEET: f32 = 10.0;
pub const RADIUS_ROW: f32 = 6.0;
#[allow(dead_code)]
pub const RADIUS_TILE: f32 = 8.0;
pub const RADIUS_BAR: f32 = 10.0;
pub const PILL: f32 = 999.0;
/// Esquinas de ventana estilo Mac (radio generoso, no el pequeño de
/// Windows 11): programa e instalador se recortan de verdad con este radio.
pub const WINDOW_RADIUS: f32 = 20.0;
pub fn r(v: f32) -> Rounding { Rounding::same(v) }
pub fn window_radius(ctx: &egui::Context) -> f32 {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) { 0.0 } else { WINDOW_RADIUS }
}
/// Fondo exterior de la ventana: chrome Glint opaco a ventana
/// completa (el recorte Mac pone las esquinas redondas). Lo de dentro
/// pinta transparente para no tapar las esquinas. El borde no va aquí:
/// se pinta encima de todo al final (paint_window_border), para que
/// ningún panel lo tape y no queden dos líneas.
pub fn paint_window_background(p: &egui::Painter, rect: egui::Rect, radius: f32) {
    p.rect_filled(rect, radius, t().chrome);
}
/// Línea fina alrededor de toda la ventana, siguiendo las esquinas
/// redondeadas, para que Grifo no se pierda sobre fondos parecidos
/// (oscuro sobre oscuro, claro sobre claro). Clara translúcida en tema
/// oscuro y oscura translúcida en tema claro: se distingue sin verse
/// dura. Se llama al final del fotograma, encima de paneles y diálogos.
/// Maximizada el radio es 0 y la línea queda pegada al borde de la
/// pantalla, completa y sin cortes.
pub fn paint_window_border(ctx: &egui::Context) {
    let tk = t();
    let color = if tk.dark { alpha(Color32::WHITE, 0.24) } else { alpha(hsl(240.0, 10.0, 10.0), 0.22) };
    // Trazo de 2 px centrado 1 px dentro del borde: se ve ~1 px, parejo
    // en los cuatro lados (con 1 px exacto, abajo/derecha se perdía).
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("grifo-window-border")));
    painter.rect_stroke(ctx.screen_rect().shrink(1.0), (window_radius(ctx) - 0.5).max(0.0), Stroke::new(2.0_f32, color));
}
/// Recorte nativo de la ventana con esquinas redondas estilo Mac.
/// Solo se reaplica si cambia tamaño, escala o maximizado: cero coste
/// en reposo. Al maximizar se quita el recorte (ventana completa).
#[cfg(windows)]
pub fn apply_mac_corners(frame: &eframe::Frame, ctx: &egui::Context) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::Cell;
    thread_local! {
        static LAST: Cell<(isize, i32, i32, i32, bool)> = const { Cell::new((0, 0, 0, 0, false)) };
    }
    let Ok(handle) = frame.window_handle() else { return };
    let RawWindowHandle::Win32(win) = handle.as_raw() else { return };
    let hwnd = win.hwnd.get() as *mut core::ffi::c_void;
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let radius = (WINDOW_RADIUS * ctx.pixels_per_point()).round() as i32;
    unsafe {
        use windows_sys::Win32::Foundation::RECT;
        use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
        use windows_sys::Win32::UI::WindowsAndMessaging::GetClientRect;
        let mut rect: RECT = std::mem::zeroed();
        if GetClientRect(hwnd, &mut rect) == 0 { return; }
        let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
        if w <= 0 || h <= 0 { return; }
        let key = (hwnd as isize, w, h, radius, maximized);
        if LAST.with(|last| last.get()) == key { return; }
        if maximized {
            SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
        } else {
            let region = CreateRoundRectRgn(0, 0, w + 1, h + 1, radius * 2, radius * 2);
            if region.is_null() { return; }
            if SetWindowRgn(hwnd, region, 1) == 0 { DeleteObject(region as _); return; }
        }
        LAST.with(|last| last.set(key));
    }
}
#[cfg(not(windows))]
pub fn apply_mac_corners(_frame: &eframe::Frame, _ctx: &egui::Context) {}

// Tipografía: rem = 16 px como Glint; XXS 0,6875 · XS 0,75 · SM 0,875 rem.
pub const XXS: f32 = 11.0;
pub const XS: f32 = 12.0;
pub const SM: f32 = 14.0;
pub const BODY: f32 = 14.0;
pub const TITLE: f32 = 22.0; // cabecera de página de Ajustes: 1,375 rem semibold
pub const HERO: f32 = 20.0;

/// Fila de lista: 2 rem (file_list ROW_HEIGHT); compacta 1,75 rem.
pub fn row_h() -> f32 { if COMPACT.load(Ordering::Relaxed) { 28.0 } else { 32.0 } }
pub const NAV_ROW: f32 = 30.0;     // settings/frame.rs: h(space(7.5))
pub const PALETTE_ROW: f32 = 32.0; // palette ROW = space(8)
pub const PALETTE_W: f32 = 640.0;
pub const SETTINGS_NAV_W: f32 = 224.0; // LIST = 56 × 4
pub const SIDEBAR_W: f32 = 228.0;
pub const SETTING_ROW_MIN: f32 = 52.0;
pub const CONTROL_H: f32 = 30.0;
pub const HEADER_H: f32 = 48.0;

// ---------- Movimiento (theme/motion.rs) ----------
fn times() -> f32 { match MOTION.load(Ordering::Relaxed) { 1 => 0.5, 2 => 0.0, _ => 1.0 } }
pub fn hover_in() -> f32 { 0.070 * times() }
pub fn hover_out() -> f32 { 0.160 * times() }
#[allow(dead_code)]
pub fn fast() -> f32 { 0.110 * times() }
pub fn base() -> f32 { 0.160 * times() }
#[allow(dead_code)]
pub fn slow() -> f32 { 0.160 * times() }
#[allow(dead_code)]
pub const PRESS: f32 = 0.97;
#[allow(dead_code)]
pub const DIM: f32 = 0.35;

fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let at = |a: f32, b: f32, u: f32| { let inv = 1.0 - u; 3.0 * inv * inv * u * a + 3.0 * inv * u * u * b + u * u * u };
    let slope = |a: f32, b: f32, u: f32| { let inv = 1.0 - u; 3.0 * inv * inv * a + 6.0 * inv * u * (b - a) + 3.0 * u * u * (1.0 - b) };
    let mut u = t;
    for _ in 0..6 {
        let dx = at(x1, x2, u) - t; let d = slope(x1, x2, u);
        if dx.abs() < 1e-4 || d.abs() < 1e-5 { break; }
        u = (u - dx / d).clamp(0.0, 1.0);
    }
    at(y1, y2, u)
}
/// Curva de entrada de Glint (0.16, 1, 0.3, 1).
pub fn enter(t: f32) -> f32 { bezier(0.16, 1.0, 0.3, 1.0, t) }
/// Curva de deslizamiento (0.2, 0, 0, 1).
pub fn glide(t: f32) -> f32 { bezier(0.2, 0.0, 0.0, 1.0, t) }

// ---------- Elevación (theme/elevation.rs, profundidad "Soft") ----------
fn shadow(y: f32, blur: f32, spread: f32, a: f32) -> Shadow {
    Shadow { offset: Vec2::new(0.0, y), blur, spread, color: premul(4, 4, 6, a) }
}
fn strong(l: f32, d: f32) -> f32 { if light() { l } else { d } }
pub fn raised() -> [Shadow; 2] { [shadow(1.0, 2.0, 0.0, strong(0.08, 0.35)), shadow(2.0, 6.0, -1.0, strong(0.06, 0.25))] }
pub fn floating() -> [Shadow; 2] { [shadow(2.0, 6.0, 0.0, strong(0.06, 0.30)), shadow(12.0, 32.0, -4.0, strong(0.16, 0.55))] }
pub fn paint_shadows(p: &egui::Painter, rect: egui::Rect, rounding: f32, shadows: &[Shadow]) {
    for s in shadows { p.add(s.as_shape(rect, Rounding::same(rounding))); }
}

// ---------- Fuentes ----------
/// Glint usa la fuente de Windows (Segoe UI Variable / Segoe UI). La cargamos del sistema
/// en tiempo de ejecución: aspecto idéntico y cero bytes extra en el .exe.
pub fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let base = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    #[allow(unused_mut)]
    let mut semi = base.clone();
    #[cfg(windows)]
    {
        let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
        let read = |f: &str| std::fs::read(format!("{dir}\\Fonts\\{f}")).ok();
        if let Some(reg) = read("segoeui.ttf") {
            fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(reg));
            fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "segoe".into());
            semi.insert(0, "segoe".into());
        }
        if let Some(sb) = read("seguisb.ttf") {
            fonts.font_data.insert("segoe-sb".into(), egui::FontData::from_owned(sb));
            semi.insert(0, "segoe-sb".into());
            SEMIBOLD.store(true, Ordering::Relaxed);
        }
        if let Some(sym) = read("seguisym.ttf") {
            fonts.font_data.insert("segoe-sym".into(), egui::FontData::from_owned(sym));
            fonts.families.entry(FontFamily::Proportional).or_default().push("segoe-sym".into());
            semi.push("segoe-sym".into());
        }
    }
    // Chino simplificado sin cuadritos en cualquier Windows: subset libre
    // de Noto Sans SC (OFL, assets/OFL-NotoSansSC.txt) como fallback tras
    // Segoe UI; cubre GB2312 nivel 1 y todo el vocabulario de la interfaz.
    fonts.font_data.insert("noto-sc".into(),
        egui::FontData::from_static(include_bytes!("../../assets/NotoSansSC-Grifo.otf")));
    fonts.families.entry(FontFamily::Proportional).or_default().push("noto-sc".into());
    semi.push("noto-sc".into());
    fonts.families.insert(FontFamily::Name("semi".into()), semi);
    ctx.set_fonts(fonts);
}
/// Tamaños enteros: un 12,5/13,5 lógico se rasteriza a píxeles
/// fraccionarios (y peor al 125/150 % de Windows) y la letra sale
/// blanda. Redondear aquí mantiene medidas y pintura coherentes.
pub fn font(size: f32) -> FontId { FontId::proportional(size.round().max(9.0)) }
pub fn semi(size: f32) -> FontId { FontId::new(size.round().max(9.0), FontFamily::Name("semi".into())) }
pub fn semi_family() -> FontFamily { FontFamily::Name("semi".into()) }
pub fn has_semibold() -> bool { SEMIBOLD.load(Ordering::Relaxed) }

// ---------- Estilo egui a partir de los tokens ----------
pub fn apply_style(ctx: &egui::Context) {
    let t = t();
    let mut s = (*ctx.style()).clone();
    s.spacing.item_spacing = Vec2::new(sp(2.0), sp(1.5));
    s.spacing.button_padding = Vec2::new(sp(3.0), sp(1.5));
    s.spacing.interact_size.y = CONTROL_H;
    s.spacing.menu_margin = egui::Margin::same(sp(1.5));
    s.spacing.window_margin = egui::Margin::same(sp(4.0));
    s.spacing.combo_width = 120.0;
    s.spacing.scroll = egui::style::ScrollStyle::floating();
    s.spacing.scroll.floating_width = 6.0;
    s.animation_time = hover_out().max(0.001);
    s.interaction.tooltip_delay = 0.45;
    s.text_styles = [
        (egui::TextStyle::Small, font(XS)),
        (egui::TextStyle::Body, font(BODY)),
        (egui::TextStyle::Button, font(SM)),
        (egui::TextStyle::Heading, semi(TITLE)),
        (egui::TextStyle::Monospace, FontId::monospace(XS + 1.0)),
    ].into();
    let v = &mut s.visuals;
    *v = if t.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = t.chrome;
    v.window_fill = t.popover;
    v.override_text_color = Some(t.foreground);
    v.hyperlink_color = t.primary;
    v.extreme_bg_color = t.field;
    v.faint_bg_color = t.muted;
    v.code_bg_color = t.muted;
    v.warn_fg_color = t.warning;
    v.error_fg_color = t.destructive;
    v.window_rounding = r(RADIUS_FLOAT);
    v.menu_rounding = r(RADIUS_FLOAT);
    v.window_shadow = floating()[1];
    v.popup_shadow = floating()[1];
    v.window_stroke = Stroke::new(1.0_f32, t.border);
    v.selection.bg_fill = t.selected_hover;
    v.selection.stroke = Stroke::new(1.0_f32, t.primary);
    v.text_cursor.stroke = Stroke::new(1.5_f32, t.primary);
    v.striped = false;
    v.slider_trailing_fill = true;
    v.handle_shape = egui::style::HandleShape::Circle;
    let wv = &mut v.widgets;
    wv.noninteractive.bg_fill = t.card;
    wv.noninteractive.weak_bg_fill = t.card;
    wv.noninteractive.bg_stroke = Stroke::new(1.0_f32, t.border);
    wv.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.foreground);
    wv.noninteractive.rounding = r(RADIUS);
    for (w, fill) in [(&mut wv.inactive, t.muted), (&mut wv.hovered, mix(t.muted, t.foreground, 0.06)), (&mut wv.active, mix(t.muted, t.foreground, 0.11)), (&mut wv.open, t.muted)] {
        w.bg_fill = fill; w.weak_bg_fill = fill;
        w.bg_stroke = Stroke::new(1.0_f32, t.border);
        w.fg_stroke = Stroke::new(1.0_f32, t.foreground);
        w.rounding = r(RADIUS);
        w.expansion = 0.0;
    }
    wv.hovered.bg_stroke = Stroke::new(1.0_f32, t.input);
    wv.active.bg_stroke = Stroke::new(1.0_f32, t.primary);
    v.interact_cursor = Some(egui::CursorIcon::PointingHand);
    ctx.set_style(s);
}


