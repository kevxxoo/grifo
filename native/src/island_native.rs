//! Isla flotante NATIVA de Windows (mini widget, issue #13).
//!
//! Causa raíz del rectángulo negro en la PC de Kevin: la isla era una
//! segunda ventana egui/glow con `with_transparent(true)`, pero en su
//! Windows el alfa por píxel del framebuffer OpenGL NO llega al
//! compositor DWM: todo píxel con alfa < 255 salía negro opaco, y la
//! ventana entera (pastilla + margen) se veía como una caja negra
//! alrededor de la pastilla blanca. Ningún parche de clear/clip/acrílico
//! sobre egui arregla eso: la transparencia simplemente no existe ahí.
//!
//! Solución: ventana Win32 layered propia (`WS_EX_LAYERED` +
//! `UpdateLayeredWindow` con `ULW_ALPHA`), la técnica clásica de
//! transparencia real por píxel en Windows. La pastilla de cristal se
//! pinta en un bitmap ARGB premultiplicado con un rasterizador propio
//! (formas SDF + texto con ab_glyph y la Segoe UI del sistema): fuera
//! de la pastilla el alfa es 0 de verdad y DWM no pinta nada. Código
//! propio, sin copiar la ventana DirectComposition GPL-3.0 de Smooth;
//! Grifo sigue MIT. El spring y la receta de cristal siguen el enfoque
//! de los crates MIT/Apache-2.0 de Smooth, como ya estaba.
//!
//! El rasterizador es multiplataforma y testeable: el test
//! `isla_bitmap_alfa_real` comprueba que las esquinas y todo lo que hay
//! fuera de la pastilla tienen alfa 0 en claro y oscuro, cristal sí/no,
//! los 3 tamaños y opacidades extremas. Lo que solo se confirma en la
//! PC de Kevin: que DWM componga el layered sin caja (es el mecanismo
//! estándar de Windows para esto) y el arrastre/hover en vivo.
use crate::backend::{fmt_bytes, fmt_speed};
use crate::i18n;
use crate::theme::{self as th};
use crate::widget::{island_pill_size, IslandData, IslandStyle, Spring, ISLAND_EXPAND_H, ISLAND_H, ISLAND_MARGIN, ISLAND_MENU_H, ISLAND_W};
use ab_glyph::{Font, FontVec, PxScale, ScaleFont};

/// Alto del menú de la isla en píxeles lógicos (3 filas).
pub const MENU_W: f32 = 196.0;
pub const MENU_H: f32 = 110.0;
/// Separación pastilla→menú.
pub const MENU_GAP: f32 = 8.0;

/// Geometría lógica de la isla (antes de escalar por DPI/tamaño ya
/// incluido en `style.scale`): ventana = pastilla + margen de sombra
/// (+ menú debajo si está abierto). Todo en píxeles lógicos.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct IslandGeom {
    pub win_w: f32,
    pub win_h: f32,
    pub pill: [f32; 4], // x, y, w, h
    pub menu: Option<[f32; 4]>,
}

pub fn island_geom(style: IslandStyle, expand: f32, menu_open: bool) -> IslandGeom {
    let pill = island_pill_size(style.scale, expand);
    let win_w = pill.x + ISLAND_MARGIN * 2.0;
    let mut win_h = pill.y + ISLAND_MARGIN * 2.0;
    let menu = if menu_open {
        let mw = (MENU_W * style.scale).min(pill.x - 8.0);
        let mh = MENU_H * style.scale;
        let mx = ISLAND_MARGIN + (pill.x - mw) / 2.0;
        let my = ISLAND_MARGIN + pill.y + MENU_GAP * style.scale;
        win_h = my + mh + ISLAND_MARGIN;
        Some([mx, my, mw, mh])
    } else { None };
    IslandGeom { win_w, win_h, pill: [ISLAND_MARGIN, ISLAND_MARGIN, pill.x, pill.y], menu }
}

/// ¿El punto lógico (x,y) cae dentro de la pastilla o del menú?
/// Hit-test real: fuera de ahí el clic atraviesa la isla.
pub fn island_hit(geom: &IslandGeom, style: IslandStyle, x: f32, y: f32) -> Hit {
    let inside_rr = |r: [f32; 4], radius: f32| -> bool {
        sdf_rounded_rect(x - (r[0] + r[2] / 2.0), y - (r[1] + r[3] / 2.0), r[2] / 2.0, r[3] / 2.0, radius) <= 0.0
    };
    let k = style.scale;
    if let Some(m) = geom.menu {
        if inside_rr(m, 14.0 * k) {
            let row = ((y - m[1] - 6.0) / (33.0 * k)).floor();
            if (0.0..3.0).contains(&row) && x > m[0] + 6.0 && x < m[0] + m[2] - 6.0 {
                return Hit::MenuItem(row as usize);
            }
            return Hit::Menu;
        }
    }
    let radius = (geom.pill[3] / 2.0).min(27.0 * k);
    if inside_rr(geom.pill, radius) { Hit::Pill } else { Hit::Outside }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit { Outside, Pill, Menu, MenuItem(usize) }

fn sdf_rounded_rect(px: f32, py: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let qx = px.abs() - (hw - r);
    let qy = py.abs() - (hh - r);
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
}

// ---------- Rasterizador ARGB premultiplicado ----------

#[derive(Clone, Copy)]
struct Rgba(pub f32, pub f32, pub f32, pub f32); // 0..1 sin premultiplicar

fn col(c: eframe::egui::Color32) -> Rgba {
    Rgba(c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, c.a() as f32 / 255.0)
}
fn rgba(r: u8, g: u8, b: u8, a: f32) -> Rgba { Rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a) }

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// RGBA premultiplicado en coma flotante 0..1.
    px: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(w: usize, h: usize) -> Self { Self { w, h, px: vec![[0.0; 4]; w * h] } }

    /// Src-over con color sin premultiplicar y cobertura 0..1.
    fn blend(&mut self, x: i32, y: i32, c: Rgba, coverage: f32) {
        if x < 0 || y < 0 || x as usize >= self.w || y as usize >= self.h { return; }
        let a = (c.3 * coverage).clamp(0.0, 1.0);
        if a <= 0.0 { return; }
        let p = &mut self.px[y as usize * self.w + x as usize];
        let inv = 1.0 - a;
        p[0] = c.0 * a + p[0] * inv;
        p[1] = c.1 * a + p[1] * inv;
        p[2] = c.2 * a + p[2] * inv;
        p[3] = a + p[3] * inv;
    }

    /// Rectángulo redondeado con borde suave opcional (blur = sombra).
    fn rounded(&mut self, r: [f32; 4], radius: f32, c: Rgba, blur: f32) {
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let pad = blur + 1.5;
        let x0 = (r[0] - pad).floor() as i32;
        let x1 = (r[0] + r[2] + pad).ceil() as i32;
        let y0 = (r[1] - pad).floor() as i32;
        let y1 = (r[1] + r[3] + pad).ceil() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let sd = sdf_rounded_rect(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy, r[2] / 2.0, r[3] / 2.0, radius);
                let cov = if blur > 0.0 {
                    (0.5 - sd / (2.0 * blur)).clamp(0.0, 1.0)
                } else {
                    (0.5 - sd).clamp(0.0, 1.0)
                };
                if cov > 0.0 { self.blend(x, y, c, cov); }
            }
        }
    }

    /// Como `rounded` pero el color varía con la Y (degradado del cristal).
    fn rounded_grad(&mut self, r: [f32; 4], radius: f32, top: Rgba, bottom: Rgba) {
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let x0 = (r[0] - 1.5).floor() as i32;
        let x1 = (r[0] + r[2] + 1.5).ceil() as i32;
        let y0 = (r[1] - 1.5).floor() as i32;
        let y1 = (r[1] + r[3] + 1.5).ceil() as i32;
        for y in y0..y1 {
            let t = ((y as f32 + 0.5 - r[1]) / r[3]).clamp(0.0, 1.0);
            let c = Rgba(
                top.0 + (bottom.0 - top.0) * t,
                top.1 + (bottom.1 - top.1) * t,
                top.2 + (bottom.2 - top.2) * t,
                top.3 + (bottom.3 - top.3) * t,
            );
            for x in x0..x1 {
                let sd = sdf_rounded_rect(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy, r[2] / 2.0, r[3] / 2.0, radius);
                let cov = (0.5 - sd).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend(x, y, c, cov); }
            }
        }
    }

    /// Trazo (rim) de un rectángulo redondeado: banda de `width` centrada en el borde.
    fn rounded_stroke(&mut self, r: [f32; 4], radius: f32, width: f32, c: Rgba) {
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let pad = width + 1.5;
        let x0 = (r[0] - pad).floor() as i32;
        let x1 = (r[0] + r[2] + pad).ceil() as i32;
        let y0 = (r[1] - pad).floor() as i32;
        let y1 = (r[1] + r[3] + pad).ceil() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let sd = sdf_rounded_rect(x as f32 + 0.5 - cx, y as f32 + 0.5 - cy, r[2] / 2.0, r[3] / 2.0, radius);
                let cov = (0.5 + width / 2.0 - sd.abs()).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend(x, y, c, cov); }
            }
        }
    }

    fn circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba) {
        let x0 = (cx - radius - 1.5).floor() as i32;
        let x1 = (cx + radius + 1.5).ceil() as i32;
        let y0 = (cy - radius - 1.5).floor() as i32;
        let y1 = (cy + radius + 1.5).ceil() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend(x, y, c, cov); }
            }
        }
    }

    /// Línea gruesa con extremos redondos (flechas, separadores).
    fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, c: Rgba) {
        let pad = width + 1.5;
        let x0 = (a[0].min(b[0]) - pad).floor() as i32;
        let x1 = (a[0].max(b[0]) + pad).ceil() as i32;
        let y0 = (a[1].min(b[1]) - pad).floor() as i32;
        let y1 = (a[1].max(b[1]) + pad).ceil() as i32;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = (dx * dx + dy * dy).max(0.0001);
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let t = (((px - a[0]) * dx + (py - a[1]) * dy) / len2).clamp(0.0, 1.0);
                let d = ((px - (a[0] + dx * t)).powi(2) + (py - (a[1] + dy * t)).powi(2)).sqrt();
                let cov = (width / 2.0 + 0.5 - d).clamp(0.0, 1.0);
                if cov > 0.0 { self.blend(x, y, c, cov); }
            }
        }
    }

    /// Imagen RGBA (logo) escalada bilineal dentro de un cuadrado.
    fn image(&mut self, img: &(u32, u32, Vec<u8>), dst: [f32; 4]) {
        let (iw, ih, data) = (img.0 as f32, img.1 as f32, &img.2);
        let x0 = dst[0].floor() as i32;
        let x1 = (dst[0] + dst[2]).ceil() as i32;
        let y0 = dst[1].floor() as i32;
        let y1 = (dst[1] + dst[3]).ceil() as i32;
        for y in y0..y1 {
            for x in x0..x1 {
                let u = (x as f32 + 0.5 - dst[0]) / dst[2] * iw - 0.5;
                let v = (y as f32 + 0.5 - dst[1]) / dst[3] * ih - 0.5;
                let (sx, sy) = (u.floor(), v.floor());
                let (fx, fy) = (u - sx, v - sy);
                let sample = |sx: f32, sy: f32| -> [f32; 4] {
                    let sx = sx.clamp(0.0, iw - 1.0) as usize;
                    let sy = sy.clamp(0.0, ih - 1.0) as usize;
                    let i = (sy * img.0 as usize + sx) * 4;
                    [data[i] as f32 / 255.0, data[i + 1] as f32 / 255.0, data[i + 2] as f32 / 255.0, data[i + 3] as f32 / 255.0]
                };
                let (a, b, cc, d) = (sample(sx, sy), sample(sx + 1.0, sy), sample(sx, sy + 1.0), sample(sx + 1.0, sy + 1.0));
                let mut out = [0.0f32; 4];
                for i in 0..4 {
                    // Premultiplicar antes de interpolar: sin halos de color.
                    let pa = [a[i] * a[3], b[i] * b[3], cc[i] * cc[3], d[i] * d[3]];
                    out[i] = if i == 3 {
                        a[3] * (1.0 - fx) * (1.0 - fy) + b[3] * fx * (1.0 - fy) + cc[3] * (1.0 - fx) * fy + d[3] * fx * fy
                    } else {
                        pa[0] * (1.0 - fx) * (1.0 - fy) + pa[1] * fx * (1.0 - fy) + pa[2] * (1.0 - fx) * fy + pa[3] * fx * fy
                    };
                }
                if out[3] > 0.001 {
                    self.blend(x, y, Rgba(out[0] / out[3], out[1] / out[3], out[2] / out[3], out[3]), 1.0);
                }
            }
        }
    }

    /// Acabado Liquid Glass coherente con la ventana principal
    /// (tinte neutro + sheen + rim, técnica de Muelle MIT): en un
    /// bitmap layered no hay backdrop que desenfoque lo de detrás
    /// —eso solo lo hace DWM en la ventana principal—, así que el
    /// cristal se simula en el borde: banda clara exterior, banda
    /// oscura interior desplazada, franja cromática sutil (cian
    /// abajo-izquierda, cálida arriba-derecha), especular arriba a
    /// la izquierda y sombra interior abajo. Solo dentro de la
    /// pastilla (SDF <= 0): fuera el alfa sigue siendo 0 exacto.
    fn liquid_glass_finish(&mut self, pill: [f32; 4], radius: f32, s: f32, dark: bool) {
        let (cx, cy) = (pill[0] + pill[2] / 2.0, pill[1] + pill[3] / 2.0);
        let x0 = pill[0].floor() as i32;
        let x1 = (pill[0] + pill[2]).ceil() as i32;
        let y0 = pill[1].floor() as i32;
        let y1 = (pill[1] + pill[3]).ceil() as i32;
        let spec = [pill[0] + pill[2] * 0.30, pill[1] + pill[3] * 0.10];
        for y in y0..y1 {
            for x in x0..x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let sd = sdf_rounded_rect(px - cx, py - cy, pill[2] / 2.0, pill[3] / 2.0, radius);
                if sd > 0.0 { continue; }
                // Normal aproximada del borde (gradiente numérico del SDF).
                let e = 1.0;
                let gx = sdf_rounded_rect(px + e - cx, py - cy, pill[2] / 2.0, pill[3] / 2.0, radius)
                       - sdf_rounded_rect(px - e - cx, py - cy, pill[2] / 2.0, pill[3] / 2.0, radius);
                let gy = sdf_rounded_rect(px - cx, py + e - cy, pill[2] / 2.0, pill[3] / 2.0, radius)
                       - sdf_rounded_rect(px - cx, py - e - cy, pill[2] / 2.0, pill[3] / 2.0, radius);
                let gl = (gx * gx + gy * gy).sqrt().max(0.0001);
                let (nx, ny) = (gx / gl, gy / gl);
                // Luz desde arriba-izquierda.
                let light = (0.5 + 0.5 * (-nx * 0.45 - ny * 0.89)).clamp(0.0, 1.0);
                // Banda de refracción del rim: máxima pegada al borde.
                let rim = (-sd / (7.0 * s)).clamp(0.0, 1.0);
                let rim = (1.0 - rim) * (1.0 - rim);
                if rim > 0.01 {
                    // Borde claro donde la luz entra, oscuro donde sale.
                    let a = rim * (if dark { 0.38 } else { 0.45 }) * light;
                    if a > 0.004 { self.blend(x, y, rgba(255, 255, 255, a), 1.0); }
                    let a2 = rim * 0.24 * (1.0 - light);
                    if a2 > 0.004 { self.blend(x, y, rgba(10, 18, 32, a2), 1.0); }
                    // Franja cromática de la refracción.
                    let ca = rim * 0.12;
                    if nx + ny < -0.3 { self.blend(x, y, rgba(165, 205, 255, ca), 1.0); }
                    if nx + ny > 0.3 { self.blend(x, y, rgba(255, 190, 150, ca * 0.8), 1.0); }
                }
                // Especular suave arriba a la izquierda.
                let d2 = ((px - spec[0]) / (pill[2] * 0.42)).powi(2) + ((py - spec[1]) / (pill[3] * 0.85)).powi(2);
                let sp = (-d2 * 2.6).exp() * if dark { 0.20 } else { 0.34 };
                if sp > 0.004 { self.blend(x, y, rgba(255, 255, 255, sp), 1.0); }
                // Sombra interior inferior: el cristal tiene grosor.
                let bottom = ((py - (pill[1] + pill[3] * 0.72)) / (pill[3] * 0.28)).clamp(0.0, 1.0);
                let ish = bottom * bottom * if dark { 0.18 } else { 0.10 };
                if ish > 0.004 { self.blend(x, y, rgba(8, 14, 26, ish), 1.0); }
            }
        }
    }

    /// BGRA premultiplicado listo para UpdateLayeredWindow (ULW_ALPHA).
    pub fn to_bgra_premul(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.w * self.h * 4);
        for p in &self.px {
            out.push((p[2].clamp(0.0, 1.0) * 255.0).round() as u8);
            out.push((p[1].clamp(0.0, 1.0) * 255.0).round() as u8);
            out.push((p[0].clamp(0.0, 1.0) * 255.0).round() as u8);
            out.push((p[3].clamp(0.0, 1.0) * 255.0).round() as u8);
        }
        out
    }

    pub fn alpha_at(&self, x: usize, y: usize) -> f32 { self.px[y * self.w + x][3] }
}

// ---------- Fuentes (Segoe UI del sistema + Noto SC embebida) ----------

pub struct IslandFonts {
    semi: Vec<FontVec>,
    regular: Vec<FontVec>,
}

impl IslandFonts {
    pub fn load() -> Self {
        let noto = || FontVec::try_from_vec(include_bytes!("../../assets/NotoSansSC-Grifo.otf").to_vec()).ok();
        let mut semi = Vec::new();
        let mut regular = Vec::new();
        #[cfg(windows)]
        {
            let dir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
            let read = |f: &str| std::fs::read(format!("{dir}\\Fonts\\{f}")).ok()
                .and_then(|b| FontVec::try_from_vec(b).ok());
            if let Some(f) = read("seguisb.ttf") { semi.push(f); }
            if let Some(f) = read("segoeui.ttf") { semi.push(f); }
            if let Some(f) = read("segoeui.ttf") { regular.push(f); }
            if let Some(f) = read("seguisym.ttf") { semi.push(f); }
            if let Some(f) = read("seguisym.ttf") { regular.push(f); }
        }
        if let Some(f) = noto() { semi.push(f); }
        if let Some(f) = noto() { regular.push(f); }
        Self { semi, regular }
    }

    fn pick<'a>(&'a self, semi: bool, ch: char) -> Option<&'a FontVec> {
        let list = if semi { &self.semi } else { &self.regular };
        list.iter().find(|f| f.glyph_id(ch).0 != 0).or_else(|| list.first())
    }

    pub fn measure(&self, text: &str, size: f32, semi: bool) -> f32 {
        let mut w = 0.0;
        let mut prev: Option<(usize, ab_glyph::GlyphId)> = None;
        for ch in text.chars() {
            let Some(font) = self.pick(semi, ch) else { continue };
            let sf = font.as_scaled(PxScale::from(size));
            let gid = font.glyph_id(ch);
            if let Some((_, pg)) = prev { w += sf.kern(pg, gid); }
            w += sf.h_advance(gid);
            prev = Some((0, gid));
        }
        w
    }

    /// Dibuja texto con la línea base en `baseline_y`, empezando en `x`.
    pub fn draw(&self, cv: &mut Canvas, text: &str, x: f32, baseline_y: f32, size: f32, semi: bool, c: Rgba) {
        let mut cx = x;
        let mut prev: Option<ab_glyph::GlyphId> = None;
        for ch in text.chars() {
            let Some(font) = self.pick(semi, ch) else { continue };
            let sf = font.as_scaled(PxScale::from(size));
            let gid = font.glyph_id(ch);
            if let Some(pg) = prev { cx += sf.kern(pg, gid); }
            if ch != ' ' {
                let glyph = gid.with_scale_and_position(PxScale::from(size), ab_glyph::point(cx, baseline_y));
                if let Some(outlined) = font.outline_glyph(glyph) {
                    let bb = outlined.px_bounds();
                    outlined.draw(|gx, gy, cov| {
                        cv.blend(bb.min.x as i32 + gx as i32, bb.min.y as i32 + gy as i32, c, cov);
                    });
                }
            }
            cx += sf.h_advance(gid);
            prev = Some(gid);
        }
    }
}

// ---------- Pintura de la isla en el bitmap ----------

fn arrow(cv: &mut Canvas, cx: f32, cy: f32, k: f32, down: bool, c: Rgba) {
    let (top, bot) = if down { (cy - 6.5 * k, cy + 6.5 * k) } else { (cy + 6.5 * k, cy - 6.5 * k) };
    cv.line([cx, top], [cx, bot], 2.2 * k, c);
    let dir = if down { 1.0 } else { -1.0 };
    cv.line([cx, bot], [cx - 4.6 * k, bot - dir * 5.2 * k], 2.2 * k, c);
    cv.line([cx, bot], [cx + 4.6 * k, bot - dir * 5.2 * k], 2.2 * k, c);
}

/// Pinta la isla completa (pastilla + menú opcional) en un lienzo nuevo
/// a `dpi` de escala. Fuera de pastilla/menú/sombra: alfa 0 exacto.
pub fn render_island(
    style: IslandStyle,
    data: &IslandData,
    expand: f32,
    menu_open: bool,
    menu_hover: Option<usize>,
    dpi: f32,
    fonts: &IslandFonts,
    logo: Option<&(u32, u32, Vec<u8>)>,
) -> (Canvas, IslandGeom) {
    let geom = island_geom(style, expand, menu_open);
    let w = (geom.win_w * dpi).ceil() as usize;
    let h = (geom.win_h * dpi).ceil() as usize;
    let mut cv = Canvas::new(w.max(1), h.max(1));
    // Todo se pinta en coordenadas de dispositivo: escala compuesta.
    let s = style.scale * dpi;
    let tk = if style.light { th::light_tokens() } else { th::dark_tokens() };
    let dark = !style.light;
    let pill = [geom.pill[0] * dpi, geom.pill[1] * dpi, geom.pill[2] * dpi, geom.pill[3] * dpi];
    let radius = (pill[3] / 2.0).min(27.0 * s);

    // Sombra suave en capas, dentro del margen: alfa baja y difuminada,
    // nunca un rectángulo (SDF redondeado con blur).
    for (dy, grow, a) in [(6.0, 2.5, 0.06f32), (3.5, 1.2, 0.08), (1.5, 0.0, 0.09)] {
        let sh = [pill[0] - grow * s, pill[1] + dy * s - grow * s, pill[2] + 2.0 * grow * s, pill[3] + 2.0 * grow * s];
        cv.rounded(sh, radius + grow * s, rgba(6, 10, 18, if dark { a } else { a * 0.55 }), 5.0 * s);
    }

    // Cristal: tinte translúcido con degradado (luz arriba, peso abajo).
    let (tr, tg, tb, ta) = style.tint();
    let base_a = ta as f32 / 255.0;
    let lighten = |v: u8, amt: f32| -> u8 { (v as f32 + (255.0 - v as f32) * amt).round() as u8 };
    let darken = |v: u8, amt: f32| -> u8 { (v as f32 * (1.0 - amt)).round() as u8 };
    let top = Rgba(lighten(tr, if dark { 0.10 } else { 0.35 }) as f32 / 255.0,
                   lighten(tg, if dark { 0.10 } else { 0.35 }) as f32 / 255.0,
                   lighten(tb, if dark { 0.10 } else { 0.35 }) as f32 / 255.0, base_a);
    let bottom = Rgba(darken(tr, if dark { 0.25 } else { 0.06 }) as f32 / 255.0,
                      darken(tg, if dark { 0.25 } else { 0.06 }) as f32 / 255.0,
                      darken(tb, if dark { 0.25 } else { 0.06 }) as f32 / 255.0, base_a);
    cv.rounded_grad(pill, radius, top, bottom);

    // Rim + luz interior + brillo superior.
    cv.rounded_stroke(pill, radius, 1.0 * s,
        if dark { rgba(255, 255, 255, 0.38) } else { rgba(70, 95, 135, 0.34) });
    let inner = [pill[0] + 1.5 * s, pill[1] + 1.5 * s, pill[2] - 3.0 * s, pill[3] - 3.0 * s];
    cv.rounded_stroke(inner, (radius - 1.5 * s).max(0.0), 1.0 * s,
        rgba(255, 255, 255, if dark { 0.16 } else { 0.65 }));
    let shine = [pill[0] + radius, pill[1] + 1.2 * s, pill[2] - 2.0 * radius, 1.4 * s];
    cv.rounded(shine, 0.7 * s, rgba(255, 255, 255,
        if style.liquid { if dark { 0.55 } else { 0.95 } } else if dark { 0.18 } else { 0.40 }), 0.0);
    if style.glass && style.liquid { cv.liquid_glass_finish(pill, radius, s, dark); }

    let fg = col(tk.foreground);
    let muted = col(tk.muted_fg);
    let green = col(tk.dl);
    let blue = col(tk.ul);
    let cy = pill[1] + ISLAND_H * s / 2.0;

    // Logo con halo NEUTRO azul grisáceo (nunca del acento: con
    // Esmeralda la isla se veía verde).
    let logo_c = [pill[0] + 30.0 * s, cy];
    let mut halo = rgba(110, 150, 200, 1.0);
    halo.3 = if dark { 0.20 } else { 0.14 };
    cv.circle(logo_c[0], logo_c[1], 15.0 * s, halo);
    if let Some(img) = logo {
        cv.image(img, [logo_c[0] - 13.0 * s, logo_c[1] - 13.0 * s, 26.0 * s, 26.0 * s]);
    } else {
        cv.circle(logo_c[0], logo_c[1] + 3.0 * s, 8.0 * s, col(tk.primary));
    }

    // Velocidades: flecha dibujada + cifra semibold.
    let speed = |cv: &mut Canvas, x: f32, down: bool, c: Rgba, bps: u64| {
        arrow(cv, x + 6.0 * s, cy, s, down, c);
        let text = fmt_speed(bps, data.units);
        fonts.draw(cv, &text, x + 20.0 * s, cy + 6.0 * s, 16.5 * s, true, fg);
    };
    speed(&mut cv, pill[0] + 54.0 * s, true, green, data.rx_bps);
    let sep_x = pill[0] + 172.0 * s;
    let mut sep = fg;
    sep.3 = if dark { 0.18 } else { 0.14 };
    cv.line([sep_x, cy - 13.0 * s], [sep_x, cy + 13.0 * s], 1.0 * s, sep);
    speed(&mut cv, sep_x + 12.0 * s, false, blue, data.tx_bps);

    // Fila del total al expandirse.
    let e = expand.clamp(0.0, 1.0);
    if e > 0.02 {
        let mut line_c = fg;
        line_c.3 = 0.10 * e;
        let ly = pill[1] + ISLAND_H * s + 1.0 * s;
        cv.line([pill[0] + radius, ly], [pill[0] + pill[2] - radius, ly], 1.0 * s, line_c);
        let y = pill[1] + (ISLAND_H + ISLAND_EXPAND_H / 2.0 - 2.0) * s;
        let mut mc = muted;
        mc.3 *= e;
        let size = 12.5 * s;
        if data.total_has_data {
            let label = i18n::tr_dyn(&data.total_label).to_string();
            let rx = fmt_bytes(data.total[0]);
            let tx = fmt_bytes(data.total[1]);
            let w_label = fonts.measure(&label, size, false);
            let w_rx = fonts.measure(&rx, size, false);
            let w_tx = fonts.measure(&tx, size, false);
            let gap = 7.0 * s;
            let arrow_w = 12.0 * s;
            let total_w = w_label + gap + arrow_w + w_rx + gap + fonts.measure("·", size, false) + gap + arrow_w + w_tx;
            let mut x = pill[0] + (pill[2] - total_w) / 2.0;
            fonts.draw(&mut cv, &label, x, y + 4.5 * s, size, false, mc);
            x += w_label + gap;
            let mut g = green; g.3 *= e;
            arrow(&mut cv, x + 5.0 * s, y, 0.72 * s, true, g);
            x += arrow_w;
            fonts.draw(&mut cv, &rx, x, y + 4.5 * s, size, false, mc);
            x += w_rx + gap;
            fonts.draw(&mut cv, "·", x, y + 4.5 * s, size, false, mc);
            x += fonts.measure("·", size, false) + gap;
            let mut b = blue; b.3 *= e;
            arrow(&mut cv, x + 5.0 * s, y, 0.72 * s, false, b);
            x += arrow_w;
            fonts.draw(&mut cv, &tx, x, y + 4.5 * s, size, false, mc);
        } else {
            let text = format!("{}  {}", i18n::tr_dyn(&data.total_label), i18n::tr("sin datos guardados"));
            let tw = fonts.measure(&text, size, false);
            fonts.draw(&mut cv, &text, pill[0] + (pill[2] - tw) / 2.0, y + 4.5 * s, size, false, mc);
        }
    }

    // Menú: pastilla de cristal separada, también con alfa real.
    if let Some(m) = geom.menu {
        let mr = [m[0] * dpi, m[1] * dpi, m[2] * dpi, m[3] * dpi];
        let mrad = 14.0 * s;
        let sh = [mr[0] - 1.0 * s, mr[1] + 4.0 * s, mr[2] + 2.0 * s, mr[3] + 2.0 * s];
        cv.rounded(sh, mrad + s, rgba(6, 10, 18, if dark { 0.16 } else { 0.10 }), 5.0 * s);
        let (tr, tg, tb, ta) = style.tint();
        let fill_a = (ta as f32 / 255.0).max(0.92);
        cv.rounded(mr, mrad, Rgba(tr as f32 / 255.0, tg as f32 / 255.0, tb as f32 / 255.0, fill_a), 0.0);
        cv.rounded_stroke(mr, mrad, 1.0 * s,
            if dark { rgba(255, 255, 255, 0.28) } else { rgba(90, 115, 150, 0.26) });
        let items = ["Abrir Grifo", "Cerrar isla", "Salir de Grifo"];
        for (i, label) in items.iter().enumerate() {
            let r = [mr[0] + 6.0 * s, mr[1] + 6.0 * s + i as f32 * 33.0 * s, mr[2] - 12.0 * s, 31.0 * s];
            if menu_hover == Some(i) {
                let mut hc = fg;
                hc.3 = 0.09;
                cv.rounded(r, 9.0 * s, hc, 0.0);
            }
            let c = if i == 2 { col(tk.destructive) } else { fg };
            fonts.draw(&mut cv, i18n::tr(label), r[0] + 12.0 * s, r[1] + r[3] / 2.0 + 5.0 * s, 13.5 * s, false, c);
        }
    }

    (cv, geom)
}

// ---------- Ventana nativa Win32 layered ----------

#[cfg(windows)]
mod win {
    use super::*;
    use crate::core::{core, EXIT_REQ, SHOW_REQ};
    use std::sync::atomic::Ordering;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::*;
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    const TIMER_ID: usize = 1;
    const WM_MOUSELEAVE: u32 = 0x02A3; // en windows-sys vive en UI::Controls

    struct State {
        fonts: IslandFonts,
        logo: Option<(u32, u32, Vec<u8>)>,
        expand: Spring,
        hover: bool,
        menu_open: bool,
        menu_hover: Option<usize>,
        pos: [i32; 2],        // esquina de la ventana, píxeles físicos
        dragging: Option<Drag>,
        last_tick: Instant,
        last_key: String,     // clave visual: repintar solo si cambia
        shown: bool,
        topmost: bool,
        dpi: f32,
        geom: Option<IslandGeom>,
        style: IslandStyle,
    }
    struct Drag { start_cursor: [i32; 2], start_pos: [i32; 2], moved: bool }

    fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

    unsafe fn state<'a>(hwnd: HWND) -> Option<&'a mut State> {
        let p = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
        if p.is_null() { None } else { Some(&mut *p) }
    }

    fn screen_size() -> [f32; 2] {
        unsafe {
            [GetSystemMetrics(SM_CXSCREEN) as f32, GetSystemMetrics(SM_CYSCREEN) as f32]
        }
    }

    /// Lee ajustes+datos del motor y repinta si algo visual cambió.
    unsafe fn tick(hwnd: HWND) {
        let Some(st) = state(hwnd) else { return };
        let now = Instant::now();
        let dt = now.duration_since(st.last_tick).as_secs_f32();
        st.last_tick = now;

        let (settings, rx, tx) = {
            let c = core();
            (c.settings.clone(), c.snap.rx_bps, c.snap.tx_bps)
        };
        if !settings.widget_on {
            if st.shown { ShowWindow(hwnd, SW_HIDE); st.shown = false; st.menu_open = false; }
            return;
        }
        let style = IslandStyle::from_settings(&settings);
        st.style = style;
        // DPI del monitor donde está la isla de verdad (Per-Monitor V2):
        // GetDpiForWindow sigue a la isla si se arrastra a otra pantalla
        // con otra escala; el bitmap se rehace a píxeles reales y la
        // letra no sale reescalada ni borrosa.
        let dpi = {
            let v = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hwnd) as f32 / 96.0;
            if v > 0.5 { v } else { 1.0 }
        };
        st.dpi = dpi;

        // Spring de expansión al pasar el ratón.
        let target = if st.hover || st.menu_open { 1.0 } else { 0.0 };
        // Movimiento reducido (Ajustes › Animaciones: Sin animación, y la
        // regla de Apple HIG/UI-UX Pro Max): la isla salta sin spring.
        let moving = if settings.motion == 2 {
            st.expand.x = target; st.expand.v = 0.0; false
        } else { st.expand.step(target, dt) };
        let expand = st.expand.x.clamp(-0.08, 1.12);

        let (label, total, has) = core().widget_totals();
        let data = IslandData { rx_bps: rx, tx_bps: tx, units: settings.units, total_label: label, total, total_has_data: has };

        // Clave visual: cifras, estilo, expansión, menú, DPI. Si no cambia
        // nada, no se repinta: CPU casi cero.
        let key = format!("{}|{}|{}|{:.3}|{}|{:?}|{:.2}|{}|{}|{}|{}|{}|{}|{}",
            fmt_speed(rx, settings.units), fmt_speed(tx, settings.units),
            data.total_label, expand, st.menu_open, st.menu_hover, dpi,
            crate::widget::widget_scale_pct(&settings), settings.widget_opacity, settings.widget_glass, settings.widget_style,
            style.light, total[0], total[1]);
        let need_paint = key != st.last_key || !st.shown;
        if need_paint {
            st.last_key = key;
            let (cv, geom) = render_island(style, &data, expand, st.menu_open, st.menu_hover, dpi, &st.fonts, st.logo.as_ref());
            st.geom = Some(geom);
            present(hwnd, &cv, st.pos);
        }
        if !st.shown {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            st.shown = true;
        }
        if settings.widget_top != st.topmost {
            st.topmost = settings.widget_top;
            SetWindowPos(hwnd,
                if st.topmost { HWND_TOPMOST } else { HWND_NOTOPMOST },
                0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        // Temporizador adaptativo: rápido solo mientras el spring se mueve.
        SetTimer(hwnd, TIMER_ID, if moving { 16 } else { 250 }, None);
    }

    /// UpdateLayeredWindow: el compositor usa el alfa por píxel del bitmap.
    unsafe fn present(hwnd: HWND, cv: &Canvas, pos: [i32; 2]) {
        let bgra = cv.to_bgra_premul();
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = cv.w as i32;
        bmi.bmiHeader.biHeight = -(cv.h as i32); // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;
        let screen_dc = GetDC(std::ptr::null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let bmp = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
        if bmp.is_null() || bits.is_null() {
            if !bmp.is_null() { DeleteObject(bmp); }
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return;
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
        let old = SelectObject(mem_dc, bmp);
        let dst = POINT { x: pos[0], y: pos[1] };
        let size = SIZE { cx: cv.w as i32, cy: cv.h as i32 };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(hwnd, screen_dc, &dst, &size, mem_dc, &src, 0, &blend, ULW_ALPHA);
        SelectObject(mem_dc, old);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);
    }

    fn save_pos(pos: [i32; 2]) {
        let mut c = core();
        let mut s = c.settings.clone();
        s.widget_pos = Some([pos[0] as f32, pos[1] as f32]);
        c.update_settings(s);
    }

    fn open_grifo() {
        // Mismo camino que el clic en la bandeja (que sí funciona):
        // ShowWindow nativo + SetForegroundWindow. Solo dejar la
        // bandera SHOW_REQ no bastaba: con la ventana oculta o
        // minimizada eframe no ejecuta fotogramas y nadie la consumía.
        crate::backend::UI_VISIBLE.store(true, Ordering::Relaxed);
        SHOW_REQ.store(true, Ordering::Relaxed);
        crate::system::show_main_window();
        if let Some(ctx) = crate::CTX.get() { ctx.request_repaint(); }
    }

    unsafe extern "system" fn proc_(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_TIMER => { tick(hwnd); 0 }
            WM_NCHITTEST => {
                // Solo la pastilla (y el menú) reciben clics; el margen de
                // sombra y todo lo transparente atraviesa a lo de detrás.
                let Some(st) = state(hwnd) else { return HTTRANSPARENT as LRESULT };
                let Some(geom) = st.geom else { return HTTRANSPARENT as LRESULT };
                let sx = (lp as i32 & 0xffff) as i16 as i32;
                let sy = ((lp as i32 >> 16) & 0xffff) as i16 as i32;
                let lx = (sx - st.pos[0]) as f32 / st.dpi;
                let ly = (sy - st.pos[1]) as f32 / st.dpi;
                match island_hit(&geom, st.style, lx, ly) {
                    Hit::Outside => HTTRANSPARENT as LRESULT,
                    _ => HTCLIENT as LRESULT,
                }
            }
            WM_MOUSEMOVE => {
                let Some(st) = state(hwnd) else { return 0 };
                let mx = (lp as i32 & 0xffff) as i16 as i32;
                let my = ((lp as i32 >> 16) & 0xffff) as i16 as i32;
                if !st.hover {
                    st.hover = true;
                    let mut tme: TRACKMOUSEEVENT = std::mem::zeroed();
                    tme.cbSize = std::mem::size_of::<TRACKMOUSEEVENT>() as u32;
                    tme.dwFlags = TME_LEAVE;
                    tme.hwndTrack = hwnd;
                    TrackMouseEvent(&mut tme);
                    SetTimer(hwnd, TIMER_ID, 16, None);
                }
                if let Some(d) = &mut st.dragging {
                    let mut pt = POINT { x: 0, y: 0 };
                    GetCursorPos(&mut pt);
                    let dx = pt.x - d.start_cursor[0];
                    let dy = pt.y - d.start_cursor[1];
                    if dx.abs() + dy.abs() > 4 { d.moved = true; }
                    if d.moved {
                        st.pos = [d.start_pos[0] + dx, d.start_pos[1] + dy];
                        st.last_key.clear(); // fuerza present con la nueva posición
                        tick(hwnd);
                    }
                } else if st.menu_open {
                    if let Some(geom) = st.geom {
                        let hit = island_hit(&geom, st.style, mx as f32 / st.dpi, my as f32 / st.dpi);
                        let hover = if let Hit::MenuItem(i) = hit { Some(i) } else { None };
                        if hover != st.menu_hover {
                            st.menu_hover = hover;
                            tick(hwnd);
                        }
                    }
                }
                0
            }
            WM_MOUSELEAVE => {
                if let Some(st) = state(hwnd) {
                    st.hover = false;
                    st.menu_hover = None;
                    SetTimer(hwnd, TIMER_ID, 16, None);
                }
                0
            }
            WM_LBUTTONDOWN => {
                let Some(st) = state(hwnd) else { return 0 };
                let mut pt = POINT { x: 0, y: 0 };
                GetCursorPos(&mut pt);
                st.dragging = Some(Drag { start_cursor: [pt.x, pt.y], start_pos: st.pos, moved: false });
                SetCapture(hwnd);
                0
            }
            WM_LBUTTONUP => {
                let Some(st) = state(hwnd) else { return 0 };
                ReleaseCapture();
                let Some(d) = st.dragging.take() else { return 0 };
                if d.moved {
                    save_pos(st.pos);
                    return 0;
                }
                // Clic sin arrastrar: en el menú ejecuta; en la pastilla abre/cierra menú.
                let mx = (lp as i32 & 0xffff) as i16 as i32;
                let my = ((lp as i32 >> 16) & 0xffff) as i16 as i32;
                let hit = st.geom.map(|g| island_hit(&g, st.style, mx as f32 / st.dpi, my as f32 / st.dpi));
                match hit {
                    Some(Hit::MenuItem(0)) => { st.menu_open = false; open_grifo(); }
                    Some(Hit::MenuItem(1)) => {
                        st.menu_open = false;
                        let mut c = core();
                        let mut s = c.settings.clone();
                        s.widget_on = false;
                        c.update_settings(s);
                    }
                    Some(Hit::MenuItem(_)) => {
                        EXIT_REQ.store(true, Ordering::Relaxed);
                        crate::driver::stop();
                        core().save_all();
                        std::process::exit(0);
                    }
                    Some(Hit::Pill) => { st.menu_open = !st.menu_open; }
                    _ => { st.menu_open = false; }
                }
                st.menu_hover = None;
                tick(hwnd);
                0
            }
            WM_LBUTTONDBLCLK => {
                if let Some(st) = state(hwnd) {
                    st.menu_open = false;
                    st.dragging = None;
                }
                open_grifo();
                tick(hwnd);
                0
            }
            WM_RBUTTONUP => {
                if let Some(st) = state(hwnd) {
                    st.menu_open = !st.menu_open;
                    st.menu_hover = None;
                }
                tick(hwnd);
                0
            }
            WM_DESTROY => {
                if let Some(st) = state(hwnd) {
                    let _ = Box::from_raw(st as *mut State);
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                }
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }

    pub fn spawn() {
        std::thread::spawn(|| unsafe {
            let inst = GetModuleHandleW(std::ptr::null());
            let class = wide("GrifoIslaNativa");
            let mut wc: WNDCLASSW = std::mem::zeroed();
            wc.style = CS_DBLCLKS;
            wc.lpfnWndProc = Some(proc_);
            wc.hInstance = inst;
            wc.lpszClassName = class.as_ptr();
            wc.hCursor = LoadCursorW(std::ptr::null_mut(), IDC_ARROW);
            RegisterClassW(&wc);

            // Posición inicial: la guardada si sigue visible; si no,
            // abajo en el centro encima de la barra de tareas.
            let settings = core().settings.clone();
            let style = IslandStyle::from_settings(&settings);
            let geom = island_geom(style, 0.0, false);
            let m = screen_size();
            let saved = settings.widget_pos;
            let pos = crate::widget::island_position(saved, Some(eframe::egui::vec2(m[0], m[1])),
                eframe::egui::vec2(geom.win_w, geom.win_h));
            let pos = [pos[0] as i32, pos[1] as i32];

            let title = wide("");
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                class.as_ptr(), title.as_ptr(), WS_POPUP,
                pos[0], pos[1], geom.win_w as i32, geom.win_h as i32,
                std::ptr::null_mut(), std::ptr::null_mut(), inst, std::ptr::null());
            if hwnd.is_null() { return; }
            let st = Box::new(State {
                fonts: IslandFonts::load(),
                logo: crate::decode_logo(),
                expand: Spring::new(0.0),
                hover: false,
                menu_open: false,
                menu_hover: None,
                pos,
                dragging: None,
                last_tick: Instant::now(),
                last_key: String::new(),
                shown: false,
                topmost: true,
                dpi: 1.0,
                geom: None,
                style,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(st) as isize);
            SetTimer(hwnd, TIMER_ID, 50, None);
            tick(hwnd);
            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
    }
}

/// Arranca el hilo de la isla nativa una sola vez (Windows). En otros
/// sistemas no hay isla: la vista previa de Ajustes sigue pintando.
pub fn ensure_started() {
    #[cfg(windows)]
    {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(win::spawn);
    }
}

// Referencias para que el compilador no marque constantes sin uso fuera de Windows.
#[allow(dead_code)]
fn _consts() -> (f32, f32) { (ISLAND_W, ISLAND_MENU_H) }
