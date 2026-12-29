//! Isla flotante de Grifo (mini widget, issue #13): pastilla de cristal
//! siempre encima, estilo Smooth (github.com/fursonek/smooth).
//!
//! Licencia: Smooth como programa es GPL-3.0 y su código de ventana NO se
//! copia aquí. Sus crates `motion`, `shapes` y `compose` son MIT/Apache-2.0
//! «usables en cualquier cosa»; el spring de abajo sigue ese mismo enfoque
//! (muelle amortiguado integrado por fotograma) reimplementado en Grifo,
//! con atribución en Ajustes › Acerca de y en el README.
//!
//! La isla en sí es una ventana NATIVA Win32 layered con alfa real por
//! píxel (ver island_native.rs): la ventana egui transparente salía con
//! rectángulo negro en Windows porque el alfa de glow no llega a DWM.
//! Aquí quedan el estilo, el spring y la pintura egui que usa la vista
//! previa de Ajustes › Widget.
use crate::backend::{fmt_bytes, fmt_speed};
use crate::i18n;
use crate::theme::{self as th, alpha};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Stroke, Vec2};

pub const ISLAND_W: f32 = 318.0;
pub const ISLAND_H: f32 = 54.0;
pub const ISLAND_EXPAND_H: f32 = 32.0;
/// Margen mínimo alrededor de la pastilla: solo la sombra suave. La
/// ventana mide EXACTAMENTE pastilla + este margen, con transparencia
/// real por píxel (clear transparente en main.rs): fuera de la pastilla
/// no se pinta nada, así que no puede salir rectángulo blanco/negro.
/// Sin acrílico de Windows: difuminaba el rectángulo entero de la
/// ventana (el error del vídeo de Kevin); el cristal es el tinte alfa
/// pintado, como la pastilla de Smooth sin su compositor WinRT.
pub const ISLAND_MARGIN: f32 = 16.0;
pub const ISLAND_MENU_H: f32 = 118.0;

/// Tamaño exacto de la ventana de la isla para escala/expansión/menú.
/// Test de geometría: ventana = pastilla + margen de sombra (+ menú).
pub fn island_window_size(scale: f32, expand: f32, menu_open: bool) -> Vec2 {
    let pill = island_pill_size(scale, expand);
    vec2(pill.x + ISLAND_MARGIN * 2.0,
         pill.y + ISLAND_MARGIN * 2.0 + if menu_open { ISLAND_MENU_H * scale } else { 0.0 })
}

/// Escala según el tamaño antiguo (solo para migrar ajustes viejos).
pub fn island_scale(size: usize) -> f32 { match size { 0 => 0.84, 2 => 1.18, _ => 1.0 } }
/// Tamaño de la isla con deslizador: 50 % (más pequeño que el antiguo
/// «Pequeño», 84 %) a 160 % del mediano. El cliente escoge el suyo.
pub const WIDGET_SCALE_MIN: u32 = 50;
pub const WIDGET_SCALE_MAX: u32 = 160;
pub fn island_scale_pct(pct: u32) -> f32 { pct.clamp(WIDGET_SCALE_MIN, WIDGET_SCALE_MAX) as f32 / 100.0 }
/// Porcentaje efectivo: el guardado, o el equivalente del tamaño
/// antiguo si el ajuste viene de una versión sin deslizador.
pub fn widget_scale_pct(s: &crate::store::Settings) -> u32 {
    if s.widget_scale == 0 { [84, 100, 118][s.widget_size.min(2)] }
    else { s.widget_scale.clamp(WIDGET_SCALE_MIN, WIDGET_SCALE_MAX) }
}
/// Tamaño de la pastilla (sin margen) para una escala y expansión 0..1.
pub fn island_pill_size(scale: f32, expand: f32) -> Vec2 {
    vec2(ISLAND_W * scale, (ISLAND_H + ISLAND_EXPAND_H * expand.max(0.0)) * scale)
}

/// Aspecto de la isla según Ajustes › Widget y el tema activo.
#[derive(Clone, Copy, PartialEq)]
pub struct IslandStyle {
    pub scale: f32,
    pub opacity: f32, // 0.40..=1.0
    pub glass: bool,  // cristal translúcido o sólido
    pub liquid: bool, // acabado de la pastilla de la versión anterior: cristal reforzado solo si el estilo guardado era Liquid Glass (0); Glint (1) = acabado original más translúcido
    pub light: bool,
}
impl Default for IslandStyle {
    fn default() -> Self { Self { scale: 1.0, opacity: 0.92, glass: true, liquid: false, light: false } }
}
impl IslandStyle {
    pub fn from_settings(s: &crate::store::Settings) -> Self {
        Self {
            scale: island_scale_pct(widget_scale_pct(s)),
            opacity: (s.widget_opacity.clamp(40, 100) as f32) / 100.0,
            glass: s.widget_glass,
            // Visual de la isla de la versión anterior (antes de quitar
            // el Liquid Glass de la app): el acabado seguía el estilo
            // guardado. La app principal es Glint siempre; la pastilla
            // conserva el acabado que el cliente tenía elegido.
            liquid: s.widget_style == 0,
            light: th::light(),
        }
    }
    /// Tinte del cristal (RGBA sin premultiplicar) para el relleno
    /// pintado con alfa por píxel: neutro (grafito azulado en oscuro,
    /// blanco azulado con cuerpo en claro). La isla es layered: no
    /// puede desenfocar lo de detrás, así que el tinte lleva algo más
    /// de alfa para legibilidad sobre cualquier fondo. Sólido = opaco.
    pub fn tint(&self) -> (u8, u8, u8, u8) {
        if !self.glass {
            return if self.light { (246, 248, 252, 255) } else { (20, 27, 40, 255) };
        }
        let a = if self.light { self.opacity * 0.82 } else { self.opacity * 0.80 };
        if self.light { (238, 244, 252, (a * 255.0) as u8) } else { (16, 22, 36, (a * 255.0) as u8) }
    }
}

/// Muelle amortiguado estilo `motion` de Smooth (MIT/Apache-2.0): integra
/// posición y velocidad hacia el objetivo; un poco subamortiguado para que
/// la pastilla «respire» al crecer, sin rebotes feos.
#[derive(Clone, Copy)]
pub struct Spring { pub x: f32, pub v: f32 }
impl Spring {
    pub fn new(x: f32) -> Self { Self { x, v: 0.0 } }
    /// Avanza `dt` segundos hacia `target`. Devuelve true si sigue en movimiento.
    pub fn step(&mut self, target: f32, dt: f32) -> bool {
        let dt = dt.clamp(0.0, 0.05);
        if dt <= 0.0 { return (self.x - target).abs() > 0.001 || self.v.abs() > 0.01; }
        // Rigidez y amortiguación de la pastilla de Smooth: rápido pero suave.
        let (stiffness, damping) = (210.0_f32, 24.0_f32);
        let accel = stiffness * (target - self.x) - damping * self.v;
        self.v += accel * dt;
        self.x += self.v * dt;
        if (self.x - target).abs() < 0.001 && self.v.abs() < 0.01 {
            self.x = target;
            self.v = 0.0;
            false
        } else { true }
    }
}

/// Posición inicial: abajo en el centro, encima de la barra de tareas,
/// como la referencia aprobada. Si hay posición guardada y sigue dentro
/// de la pantalla, se respeta exacta; si quedó fuera (cambió el monitor),
/// vuelve a una esquina visible.
pub fn island_position(saved: Option<[f32; 2]>, monitor: Option<Vec2>, size: Vec2) -> [f32; 2] {
    let m = monitor.unwrap_or(vec2(1920.0, 1080.0));
    let fallback = [((m.x - size.x) / 2.0).max(8.0), (m.y - size.y - 72.0).max(8.0)];
    match saved {
        Some([x, y]) if x.is_finite() && y.is_finite() => {
            // Visible si al menos media pastilla queda dentro de la pantalla.
            if x + size.x * 0.5 > 0.0 && y + size.y * 0.5 > 0.0 && x < m.x - size.x * 0.5 && y < m.y - size.y * 0.5 {
                [x, y]
            } else { fallback }
        }
        _ => fallback,
    }
}

/// Datos que pinta la isla (separados para poder renderizarla en la
/// captura de auditoría sin ventana real).
pub struct IslandData {
    pub rx_bps: u64,
    pub tx_bps: u64,
    pub units: usize,
    pub total_label: String,
    pub total: [u64; 2],
    pub total_has_data: bool,
}

/// Pinta la pastilla de cristal dentro de `rect` (la pastilla, sin el
/// margen de la ventana). Receta de Smooth (compose/glass, MIT/Apache):
/// tinte translúcido + borde (rim) + sombra + contenido, todo atado a
/// la misma geometría (x/y/ancho/alto/radio) para que nada se descuadre
/// al crecer con el spring. El desenfoque en vivo de Smooth viene de su
/// compositor DirectComposition; en egui el cristal es alfa por píxel
/// sobre ventana transparente exacta, sin rectángulo.
/// `expand` 0..1: 0 solo velocidades, 1 con la fila del total debajo.
pub fn paint_island(painter: &egui::Painter, rect: Rect, d: &IslandData, expand: f32, logo: Option<&egui::TextureHandle>) {
    paint_island_styled(painter, rect, d, expand, logo, IslandStyle { light: th::light(), ..Default::default() });
}

pub fn paint_island_styled(painter: &egui::Painter, rect: Rect, d: &IslandData, expand: f32, logo: Option<&egui::TextureHandle>, st: IslandStyle) {
    // Recorte duro: nada (sombra, brillo, texto) puede salir de la
    // pastilla + su margen de sombra. Imposible por construcción que
    // asome texto o caja fuera, como en el vídeo de Kevin.
    let painter = &painter.with_clip_rect(rect.expand(ISLAND_MARGIN));
    let tk = if st.light { th::light_tokens() } else { th::dark_tokens() };
    let dark = !st.light;
    let k = st.scale;
    let radius = (rect.height() / 2.0).min(27.0 * k);
    let rounding = egui::Rounding::same(radius);
    let (tr, tg, tb, ta) = st.tint();
    let glass = Color32::from_rgba_unmultiplied(tr, tg, tb, ta);

    // Sombra suave en capas (vive en el margen de la ventana; el recorte
    // nativo la deja ver sin esquinas negras).
    for (dy, grow, a) in [(7.0, 3.0, 26u8), (4.0, 1.5, 40), (2.0, 0.0, 55)] {
        let sh = rect.translate(vec2(0.0, dy * k)).expand(grow * k);
        painter.rect_filled(sh, egui::Rounding::same(radius + grow * k),
            Color32::from_rgba_unmultiplied(6, 10, 18, if dark { a } else { a / 2 }));
    }
    // Tinte del cristal sobre el fondo desenfocado.
    painter.rect_filled(rect, rounding, glass);
    // Degradado sutil: luz arriba, peso abajo (nada plano). Franjas
    // recortadas a la pastilla con inset horizontal = radio.
    let inner = rect.shrink2(vec2(radius * 0.55, 1.0));
    let top_glow = Rect::from_min_max(inner.min, pos2(inner.right(), rect.top() + rect.height() * 0.52));
    painter.rect_filled(top_glow, egui::Rounding { nw: radius * 0.7, ne: radius * 0.7, sw: 0.0, se: 0.0 },
        alpha(Color32::WHITE, if dark { 0.08 } else { 0.24 }));
    let bottom_shade = Rect::from_min_max(pos2(inner.left(), rect.top() + rect.height() * 0.55), inner.max);
    painter.rect_filled(bottom_shade, egui::Rounding { nw: 0.0, ne: 0.0, sw: radius * 0.7, se: radius * 0.7 },
        alpha(if dark { Color32::BLACK } else { Color32::from_rgb(100, 130, 175) }, if dark { 0.16 } else { 0.16 }));
    // Rim: borde fino que atrapa la luz + brillo superior + luz interior.
    painter.rect_stroke(rect.shrink(0.5), rounding,
        Stroke::new(1.0_f32, alpha(if dark { Color32::WHITE } else { Color32::from_rgb(90, 115, 150) }, if dark { 0.38 } else { 0.30 })));
    painter.rect_stroke(rect.shrink(1.5), egui::Rounding::same((radius - 1.5).max(0.0)),
        Stroke::new(1.0_f32, alpha(Color32::WHITE, if dark { 0.16 } else { 0.65 })));
    let shine = Rect::from_min_max(pos2(rect.left() + radius, rect.top() + 1.0), pos2(rect.right() - radius, rect.top() + 2.2));
    painter.rect_filled(shine, 1.0, alpha(Color32::WHITE, if st.liquid { if dark { 0.55 } else { 0.95 } } else if dark { 0.18 } else { 0.40 }));
    if st.liquid && st.glass {
        // Vista previa del acabado de cristal nativo: rim de refracción
        // claro arriba, oscuro abajo y especular suave. La isla real lo
        // pinta por píxel en island_native.rs.
        painter.rect_stroke(rect.shrink(3.0), egui::Rounding::same((radius - 3.0).max(0.0)),
            Stroke::new(2.0_f32, alpha(Color32::WHITE, if dark { 0.12 } else { 0.28 })));
        let spec = Rect::from_min_max(pos2(rect.left() + radius * 0.8, rect.top() + 3.0),
            pos2(rect.left() + rect.width() * 0.55, rect.top() + rect.height() * 0.42));
        painter.rect_filled(spec, egui::Rounding::same(radius * 0.7),
            alpha(Color32::WHITE, if dark { 0.08 } else { 0.18 }));
    }

    let fg = tk.foreground;
    let muted = tk.muted_fg;
    let green = tk.dl;
    let blue = tk.ul;
    let cy = rect.top() + ISLAND_H * k / 2.0;

    // Gota/logo a la izquierda, con halo de acento suave detrás.
    let logo_c = pos2(rect.left() + 30.0 * k, cy);
    painter.circle_filled(logo_c, 15.0 * k, alpha(th::hsl(214.0, 45.0, 62.0), if dark { 0.20 } else { 0.14 })); // halo neutro, no del acento
    let logo_r = Rect::from_center_size(logo_c, Vec2::splat(26.0 * k));
    if let Some(l) = logo {
        painter.image(l.id(), logo_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
    } else {
        painter.circle_filled(pos2(logo_c.x, logo_c.y + 3.0 * k), 8.0 * k, tk.primary);
        painter.add(egui::Shape::convex_polygon(
            vec![pos2(logo_c.x - 6.0 * k, logo_c.y + 2.0 * k), pos2(logo_c.x + 6.0 * k, logo_c.y + 2.0 * k), pos2(logo_c.x, logo_c.y - 11.0 * k)],
            tk.primary, Stroke::NONE));
    }

    let speed = |painter: &egui::Painter, x: f32, arrow: &str, color: Color32, bps: u64| {
        painter.text(pos2(x, cy), Align2::LEFT_CENTER, arrow, th::semi(17.0 * k), color);
        painter.text(pos2(x + 22.0 * k, cy), Align2::LEFT_CENTER, fmt_speed(bps, d.units), th::semi(16.5 * k), fg);
    };
    speed(painter, rect.left() + 56.0 * k, "↓", green, d.rx_bps);
    let sep_x = rect.left() + (56.0 + 118.0) * k;
    painter.line_segment([pos2(sep_x, cy - 13.0 * k), pos2(sep_x, cy + 13.0 * k)],
        Stroke::new(1.0_f32, alpha(fg, if dark { 0.18 } else { 0.14 })));
    speed(painter, sep_x + 14.0 * k, "↑", blue, d.tx_bps);

    // Fila del total al expandirse (spring): «Hoy ↓ 1.24 GB · ↑ 842 MB»
    let e = expand.clamp(0.0, 1.0);
    if e > 0.02 {
        let line_y = rect.top() + ISLAND_H * k + 1.0;
        painter.line_segment(
            [pos2(rect.left() + radius, line_y), pos2(rect.right() - radius, line_y)],
            Stroke::new(1.0_f32, alpha(fg, 0.10 * e)));
        let y = rect.top() + (ISLAND_H + ISLAND_EXPAND_H / 2.0 - 2.0) * k;
        let a = (e * 255.0) as u8;
        let with_a = |c: Color32| Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a);
        let text = if d.total_has_data {
            format!("{}  ↓ {} · ↑ {}", i18n::tr_dyn(&d.total_label), fmt_bytes(d.total[0]), fmt_bytes(d.total[1]))
        } else {
            format!("{}  {}", i18n::tr_dyn(&d.total_label), i18n::tr("sin datos guardados"))
        };
        painter.text(pos2(rect.center().x, y), Align2::CENTER_CENTER, text, th::font(12.5 * k), with_a(muted));
    }
}
