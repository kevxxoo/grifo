//! Tokens visuales portados de Glint (MIT, © 2025-2026 Shadi Sadi, github.com/shadijhade/glint),
//! sobre gpui-kit: paletas clara y oscura, tamaños de texto, radios, movimiento, sombras y el
//! mapeo al tema de gpui-component para que todos los controles del kit vistan igual que Glint.
//! El acento es configurable (Agua por defecto en Grifo); ver `ACCENTS` y `NOTICE`.

use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{px, App, BoxShadow, Global, Hsla, hsla, point, rgb};
use std::time::Duration;

/// Tipografía de interfaz de Windows 11 (Segoe UI en Windows 10).
pub const SANS: &str = "Segoe UI Variable Text";
/// Tipografía de código y cifras.
pub const MONO: &str = "Cascadia Mono";

/// `hsl(h s% l%)`: tono en grados, saturación y luminosidad en porcentaje.
#[must_use]
pub fn hsl(h: f32, s: f32, l: f32) -> Hsla {
    hsla(h / 360., s / 100., l / 100., 1.)
}

/// `#rrggbb` dado como `0xrrggbb`.
fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

// ---------------------------------------------------------------------------
// Escala de texto (rems) y radios, como Glint.
// ---------------------------------------------------------------------------
/// Texto más pequeño (insignias): 11 px con el tamaño por defecto.
pub const XXS: f32 = 0.6875;
/// Texto pequeño: 12 px.
pub const XS: f32 = 0.75;
/// 14 px.
pub const SM: f32 = 0.875;
/// 16 px (cuerpo).
pub const MD: f32 = 1.0;
/// 18 px.
pub const LG: f32 = 1.125;
/// 20 px.
pub const XL: f32 = 1.25;
/// Título de página: 22 px.
pub const TITLE: f32 = 1.375;
/// Título grande: 28 px.
pub const DISPLAY: f32 = 1.75;

pub const RADIUS_SM: f32 = 4.;
pub const RADIUS: f32 = 6.;
pub const RADIUS_FIELD: f32 = 8.;
pub const RADIUS_LG: f32 = 8.;
pub const RADIUS_XL: f32 = 12.;
pub const RADIUS_FLOAT: f32 = 10.;
pub const RADIUS_SHEET: f32 = 10.;
pub const RADIUS_ROW: f32 = 6.;
pub const RADIUS_TAB: f32 = 6.;
pub const RADIUS_PILL: f32 = 999.;

// ---------------------------------------------------------------------------
// Movimiento: duraciones y curvas de Glint.
// ---------------------------------------------------------------------------
pub const HOVER_IN: Duration = Duration::from_millis(70);
pub const HOVER_OUT: Duration = Duration::from_millis(160);
pub const FAST: Duration = Duration::from_millis(110);
pub const BASE: Duration = Duration::from_millis(170);
pub const SLOW: Duration = Duration::from_millis(240);
pub const LEAVE: Duration = Duration::from_millis(90);

// ---------------------------------------------------------------------------
// Acentos de Grifo: (nombre, tono en claro, tono en oscuro).
// En claro el acento es más profundo para que el texto blanco se lea; en oscuro
// es más luminoso y el texto encima va oscuro, como Windows 11.
// ---------------------------------------------------------------------------
pub const ACCENTS: [(&str, u32, u32); 7] = [
    ("Agua", 0x0284c7, 0x38bdf8),
    ("Rosa", 0xdb2777, 0xf472b6),
    ("Esmeralda", 0x059669, 0x34d399),
    ("Violeta", 0x7c3aed, 0xa78bfa),
    ("Ámbar", 0xb45309, 0xfbbf24),
    ("Coral", 0xdc2626, 0xf87171),
    ("Windows", 0x005a9e, 0x60cdff),
];

/// Los colores que usa la interfaz, por rol (adaptado de `glint_kit::theme::Tokens`).
#[derive(Clone, Debug, PartialEq)]
pub struct Tokens {
    pub dark: bool,
    /// Lo que la ventana tiene detrás (chrome): barra de título y raíl.
    pub chrome: Hsla,
    /// Texto e iconos sobre `background`, `chrome` y `sheet`.
    pub foreground: Hsla,
    /// La hoja donde vive el contenido.
    pub background: Hsla,
    /// Velo de la hoja sobre el chrome (translúcido, deja correr la luz).
    pub sheet: Hsla,
    /// Cristal sobre el chrome: campos, tarjetas de la barra.
    pub glass: Hsla,
    /// La pestaña actual del raíl.
    pub current: Hsla,
    /// Panel aparte dentro de una página (tarjeta, marco).
    pub card: Hsla,
    /// Parte elevada de una elección (el segmento activo).
    pub raised: Hsla,
    /// Menús, paleta y paneles flotantes.
    pub popover: Hsla,
    pub popover_foreground: Hsla,
    /// El acento elegido.
    pub primary: Hsla,
    /// Texto e iconos sobre `primary`.
    pub primary_foreground: Hsla,
    /// Relleno suave para pistas, barras e insignias.
    pub muted: Hsla,
    /// Texto secundario: pies, detalles y ayudas.
    pub muted_foreground: Hsla,
    /// Hover translúcido (7 % blanco en oscuro, 5,5 % negro en claro).
    pub accent: Hsla,
    /// Pulsado: el hover más fuerte.
    pub pressed: Hsla,
    /// Seleccionado (filas, pestañas).
    pub selected: Hsla,
    pub selected_hover: Hsla,
    pub selected_inactive: Hsla,
    /// Filete fino alrededor de algo elevado (8 % blanco/negro).
    pub stroke: Hsla,
    /// El brillo de marca (dos tonos) para lo que carga.
    pub glint_from: Hsla,
    pub glint_to: Hsla,
    /// Errores y acciones destructivas.
    pub destructive: Hsla,
    pub destructive_foreground: Hsla,
    /// Gris fijo para divisores y contornos que no flotan.
    pub border: Hsla,
    /// Contorno de campos de texto.
    pub input: Hsla,
    /// Anillo de foco.
    pub ring: Hsla,
    /// Relleno de un campo de texto.
    pub field: Hsla,
    pub field_focus: Hsla,
    /// Buenas noticias.
    pub success: Hsla,
    /// Atención.
    pub warning: Hsla,
}

impl Tokens {
    /// El conjunto claro (Glint).
    #[must_use]
    pub fn light() -> Self {
        Self {
            dark: false,
            chrome: hsl(240., 6., 95.6),
            foreground: hsl(240., 10., 10.),
            background: hsl(0., 0., 100.),
            sheet: hsla(0., 0., 1., 0.58),
            glass: hsla(0., 0., 1., 0.62),
            current: hsla(240. / 360., 0.1, 0.1, 0.075),
            card: hsl(0., 0., 100.),
            raised: hsl(0., 0., 100.),
            popover: hsl(0., 0., 100.),
            popover_foreground: hsl(240., 10., 10.),
            primary: hsl(333., 71., 51.),
            primary_foreground: hsl(0., 0., 100.),
            muted: hsl(240., 6., 95.),
            muted_foreground: hsl(240., 4., 40.),
            accent: hsla(240. / 360., 0.1, 0.1, 0.055),
            pressed: hsla(240. / 360., 0.1, 0.1, 0.10),
            selected: hsl(333., 71., 51.).opacity(0.11),
            selected_hover: hsl(333., 71., 51.).opacity(0.16),
            selected_inactive: hsla(240. / 360., 0.1, 0.1, 0.07),
            stroke: hsla(240. / 360., 0.1, 0.1, 0.09),
            glint_from: hex(0x00f4_72b6),
            glint_to: hex(0x00c0_26d3),
            destructive: hsl(0., 72., 51.),
            destructive_foreground: hsl(0., 0., 100.),
            border: hsl(240., 6., 90.),
            input: hsl(240., 5., 82.),
            ring: hsl(333., 71., 51.),
            field: hsl(0., 0., 100.),
            field_focus: hsl(0., 0., 100.),
            success: hex(0x0005_9669),
            warning: hex(0x00d9_7706),
        }
    }

    /// El conjunto oscuro (Glint): tres profundidades —chrome 7,5 %, hoja 11 %, flotantes 15 %—.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            dark: true,
            chrome: hsl(240., 7., 7.5),
            foreground: hsl(240., 9., 95.5),
            background: hsl(240., 6., 11.),
            sheet: hsla(240. / 360., 0.2, 1., 0.034),
            glass: hsla(240. / 360., 0.2, 1., 0.085),
            current: hsla(240. / 360., 0.2, 1., 0.09),
            card: hsl(240., 6., 13.5),
            raised: hsl(240., 9., 95.5).opacity(0.16),
            popover: hsl(240., 6., 15.),
            popover_foreground: hsl(240., 9., 95.5),
            primary: hsl(330., 81., 60.),
            primary_foreground: hsl(240., 10., 6.),
            muted: hsl(240., 5., 16.5),
            muted_foreground: hsl(240., 5., 64.5),
            accent: hsla(240. / 360., 0.2, 1., 0.07),
            pressed: hsla(240. / 360., 0.2, 1., 0.11),
            selected: hsl(330., 81., 60.).opacity(0.17),
            selected_hover: hsl(330., 81., 60.).opacity(0.23),
            selected_inactive: hsla(240. / 360., 0.2, 1., 0.09),
            stroke: hsla(240. / 360., 0.2, 1., 0.08),
            glint_from: hex(0x00ff_8fd0),
            glint_to: hex(0x00d9_46ef),
            destructive: hsl(0., 72., 60.),
            destructive_foreground: hsl(240., 10., 6.),
            border: hsl(240., 5., 18.),
            input: hsl(240., 5., 26.),
            ring: hsl(330., 81., 60.),
            field: hsl(240., 6., 14.5),
            field_focus: hsl(240., 7., 8.5),
            success: hex(0x0034_d399),
            warning: hex(0x00fb_bf24),
        }
    }

    /// Aplica el acento elegido (`ACCENTS`) sobre el conjunto claro u oscuro.
    fn paint_accent(&mut self, accent: usize) {
        let (_, light, dark) = ACCENTS[accent.min(ACCENTS.len() - 1)];
        let primary: Hsla = rgb(if self.dark { dark } else { light }).into();
        self.primary = primary;
        self.ring = primary;
        self.primary_foreground = if self.dark {
            hsl(240., 10., 6.)
        } else {
            hsl(0., 0., 100.)
        };
        let (idle, hover) = if self.dark { (0.17, 0.23) } else { (0.11, 0.16) };
        self.selected = primary.opacity(idle);
        self.selected_hover = primary.opacity(hover);
        self.glint_from = primary;
        self.glint_to = primary.opacity(0.55);
    }
}

/// El tema activo: los tokens vigentes que leen todas las vistas.
pub struct GrifoTheme {
    pub tokens: Tokens,
}

impl Global for GrifoTheme {}

/// Los tokens del tema vigente.
pub fn tokens(cx: &App) -> &Tokens {
    &cx.global::<GrifoTheme>().tokens
}

/// Aplica el tema (claro/oscuro + acento) a gpui-component y a los tokens.
pub fn apply(dark: bool, accent: usize, cx: &mut App) {
    let mut t = if dark { Tokens::dark() } else { Tokens::light() };
    t.paint_accent(accent);
    // gpui-component carga el tema registrado del modo y después se editan los colores.
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    Theme::update(cx, |theme| {
        map_colors(theme, &t);
        theme.font_family = SANS.into();
        theme.mono_font_family = MONO.into();
        theme.font_size = px(16.);
        theme.mono_font_size = px(14.);
        theme.radius = px(RADIUS);
        theme.radius_lg = px(RADIUS_XL);
        theme.shadow = true;
        theme.motion.duration_fast = FAST;
        theme.motion.duration_normal = BASE;
        theme.motion.duration_slow = SLOW;
    });
    cx.set_global(GrifoTheme { tokens: t });
}

/// Pasa los tokens de Glint a los colores que leen los controles de gpui-component
/// (adaptado de `glint_kit::theme::map_colors`).
fn map_colors(theme: &mut Theme, t: &Tokens) {
    let hover = t.accent;
    let pressed = t.pressed;
    let c = &mut theme.colors;
    c.background = t.background;
    c.foreground = t.foreground;
    c.border = t.border;
    c.input = t.input;
    c.muted = t.muted;
    c.muted_foreground = t.muted_foreground;
    c.accent = hover;
    c.accent_foreground = t.foreground;
    c.popover = t.popover;
    c.popover_foreground = t.popover_foreground;
    c.primary = t.primary;
    c.primary_foreground = t.primary_foreground;
    c.primary_hover = t.primary.opacity(0.9);
    c.primary_active = t.primary.opacity(0.8);
    c.secondary = t.muted;
    c.secondary_foreground = t.foreground;
    c.secondary_hover = hover;
    c.secondary_active = pressed;
    c.danger = t.destructive;
    c.danger_foreground = t.destructive_foreground;
    c.danger_hover = t.destructive.opacity(0.9);
    c.danger_active = t.destructive.opacity(0.8);
    c.success = t.success;
    c.warning = t.warning;
    c.ring = t.ring;
    c.caret = t.foreground;
    c.selection = t.primary.opacity(0.3);
    c.link = t.primary;
    c.link_hover = t.primary.opacity(0.85);
    c.link_active = t.primary.opacity(0.7);
    c.overlay = hsla(240. / 360., 0.3, 0.02, if t.dark { 0.55 } else { 0.25 });
    c.list = t.background;
    c.list_even = t.background;
    c.list_head = t.background;
    c.list_hover = hover;
    c.list_active = t.selected;
    c.list_active_border = t.primary;
    c.table = t.background;
    c.table_even = t.background;
    c.table_head = t.background;
    c.table_head_foreground = t.muted_foreground;
    c.table_hover = hover;
    c.table_active = t.selected;
    c.table_active_border = t.primary;
    c.table_row_border = t.border;
    c.title_bar = t.chrome;
    c.title_bar_border = t.border;
    c.status_bar = t.chrome;
    c.status_bar_border = t.border;
    c.sidebar = t.chrome;
    c.sidebar_foreground = t.foreground;
    c.sidebar_border = t.border;
    c.sidebar_accent = hover;
    c.sidebar_accent_foreground = t.foreground;
    c.sidebar_primary = t.primary;
    c.sidebar_primary_foreground = t.primary_foreground;
    c.tab_bar = t.chrome;
    c.tab = hsla(0., 0., 0., 0.);
    c.tab_foreground = t.muted_foreground;
    c.tab_active = t.background;
    c.tab_active_foreground = t.foreground;
    c.scrollbar = hsla(0., 0., 0., 0.);
    c.scrollbar_thumb = t.muted_foreground.opacity(0.32);
    c.scrollbar_thumb_hover = t.muted_foreground.opacity(0.6);
    c.drag_border = t.primary;
    c.drop_target = t.primary.opacity(0.2);
}

// ---------------------------------------------------------------------------
// Sombras (elevación), como Glint: algo que reposa sobre la hoja y algo que flota.
// ---------------------------------------------------------------------------
fn shadow(y: f32, blur: f32, spread: f32, alpha: f32) -> BoxShadow {
    BoxShadow {
        color: hsla(240. / 360., 0.3, 0.02, alpha),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }
}

/// Cifra que en claro es `light` y en oscuro `dark`.
fn strong(light: f32, dark: f32, is_dark: bool) -> f32 {
    if is_dark { dark } else { light }
}

/// Algo que reposa sobre la hoja: una tarjeta, una insignia.
pub fn raised(is_dark: bool) -> Vec<BoxShadow> {
    vec![
        shadow(1., 2., 0., strong(0.08, 0.35, is_dark)),
        shadow(2., 6., -1., strong(0.06, 0.25, is_dark)),
    ]
}

/// Algo que flota sobre la ventana: un menú, la paleta, un aviso.
pub fn floating(is_dark: bool) -> Vec<BoxShadow> {
    vec![
        shadow(2., 6., 0., strong(0.06, 0.30, is_dark)),
        shadow(12., 32., -4., strong(0.16, 0.55, is_dark)),
    ]
}
