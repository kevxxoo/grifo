use crate::backend::*;
use crate::store::*;
use serde_json::json;
use std::collections::HashMap;

#[test]
fn agrupa() {
    let data = json!({"procs":{"10":{"name":"chrome","path":"C:\\Chrome\\chrome.exe"}},
        "conns":[{"proto":"TCP","local":"192.168.1.5:5000","remote":"142.250.1.1:443","state":"Established","pid":10},
                 {"proto":"UDP","local":"0.0.0.0:5353","remote":"","state":"Bound","pid":10}]});
    let mut traffic = HashMap::new();
    traffic.insert(10u32, [3000u64, 1500, 1000, 0]);
    let (apps, conns) = group_apps(&data, &traffic, 1.5);
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].conns, 2);
    assert_eq!(apps[0].dl, 2000);
    assert_eq!(apps[0].lan_rx, 1000);
    assert_eq!(conns.len(), 2);
}
#[test]
fn claves_y_versiones() {
    assert_eq!(policy_key("C:\\Program Files\\chrome.exe"), "chromeexe");
    assert!(version_tuple("1.2.0") > version_tuple("1.1.0"));
    assert_eq!(fmt_speed(2048, 0), "2.0 KB/s");
    assert_eq!(VERSION, env!("CARGO_PKG_VERSION"));
}
#[test]
fn zonas() {
    assert!(remote_is_lan("192.168.1.20:8009"));
    assert!(remote_is_lan("10.0.0.1:53"));
    assert!(remote_is_lan("fe80::1:443"));
    assert!(!remote_is_lan("142.250.72.14:443"));
    assert!(!remote_is_lan("2a00:1450:4003::200e:443"));
}
#[test]
fn horarios() {
    let mut r = Rule { sched_on: true, from: "22:00".into(), to: "06:00".into(), ..Default::default() };
    let at = |h, wd| Now { y: 2026, mo: 12, d: 26, h, mi: 0, s: 0, wd };
    assert!(schedule_active(&r, &at(23, 5)));
    assert!(schedule_active(&r, &at(3, 6)));
    assert!(!schedule_active(&r, &at(12, 5)));
    r.from = "08:00".into(); r.to = "17:00".into(); r.days = [true, true, true, true, true, false, false];
    assert!(schedule_active(&r, &at(9, 0)));
    assert!(!schedule_active(&r, &at(9, 5)));
    r.sched_on = false;
    assert!(schedule_active(&r, &at(3, 6)));
}
#[test]
fn fechas() {
    let n = days_from_civil(2026, 12, 26);
    assert_eq!(civil_from_days(n), (2026, 12, 26));
    assert_eq!(Now::key_of(n - 30), "2026-11-26");
    assert_eq!(Now::parse_day("2026-12-26"), Some(n));
}
#[test]
fn difuso() {
    assert!(crate::fuzzy("act", "Ir a Actividad").is_some());
    assert!(crate::fuzzy("xyz", "Ir a Actividad").is_none());
    assert!(crate::fuzzy("estad", "Ir a Estadísticas").unwrap().0 > crate::fuzzy("estad", "Ajustes › Estadísticas y otras cosas largas").unwrap().0 - 100);
}
#[test]
fn reglas_antiguas_se_leen() {
    let r: Rules = serde_json::from_str(r#"{"C:\\a.exe":{"app":"a","path":"C:\\a.exe","dl_kbps":0,"ul_kbps":512,"blocked":false}}"#).unwrap();
    let a = &r["C:\\a.exe"];
    assert_eq!(a.ul_kbps, 512);
    assert!(a.enabled);
    assert_eq!(a.priority, "Normal");
}
#[test]
fn dscp() {
    assert_eq!(priority_dscp("Crítica"), Some(46));
    assert_eq!(priority_dscp("Normal"), None);
}

// ---------- Render sin GPU para revisar la interfaz (cargo test render -- --ignored) ----------
mod render {
    use eframe::egui::{self, epaint::{ClippedPrimitive, Primitive}, Color32, ImageData, TextureId};
    use std::collections::HashMap;

    struct Tex { w: usize, h: usize, px: Vec<Color32> }
    fn apply(texs: &mut HashMap<TextureId, Tex>, delta: &egui::TexturesDelta) {
        for (id, d) in &delta.set {
            let (w, h, px): (usize, usize, Vec<Color32>) = match &d.image {
                ImageData::Color(c) => (c.size[0], c.size[1], c.pixels.clone()),
                ImageData::Font(f) => (f.size[0], f.size[1], f.srgba_pixels(None).collect()),
            };
            match d.pos {
                None => { texs.insert(*id, Tex { w, h, px }); }
                Some([x0, y0]) => if let Some(t) = texs.get_mut(id) {
                    for y in 0..h { for x in 0..w { if x0 + x < t.w && y0 + y < t.h { t.px[(y0 + y) * t.w + x0 + x] = px[y * w + x]; } } }
                },
            }
        }
    }
    fn raster(prims: &[ClippedPrimitive], texs: &HashMap<TextureId, Tex>, w: usize, h: usize, ppp: f32, bg: Option<Color32>) -> Vec<[f32; 4]> {
        // RGBA premultiplicado; sin fondo, alfa 0 donde la app no pinta
        // (las esquinas Mac, que dejan ver el escritorio simulado al
        // componer la captura).
        let mut img = vec![bg.map(|c| [c.r() as f32, c.g() as f32, c.b() as f32, 255.0]).unwrap_or([0.0; 4]); w * h];
        for p in prims {
            let Primitive::Mesh(m) = &p.primitive else { continue };
            let Some(t) = texs.get(&m.texture_id) else { continue };
            let c = p.clip_rect;
            let (cx0, cy0, cx1, cy1) = ((c.min.x * ppp).max(0.0) as i32, (c.min.y * ppp).max(0.0) as i32, ((c.max.x * ppp).ceil() as i32).min(w as i32), ((c.max.y * ppp).ceil() as i32).min(h as i32));
            for tri in m.indices.chunks(3) {
                let v = [&m.vertices[tri[0] as usize], &m.vertices[tri[1] as usize], &m.vertices[tri[2] as usize]];
                let pts: Vec<(f32, f32)> = v.iter().map(|v| (v.pos.x * ppp, v.pos.y * ppp)).collect();
                let area = (pts[1].0 - pts[0].0) * (pts[2].1 - pts[0].1) - (pts[2].0 - pts[0].0) * (pts[1].1 - pts[0].1);
                if area.abs() < 1e-6 { continue; }
                let x0 = (pts.iter().map(|p| p.0).fold(f32::MAX, f32::min).floor() as i32).max(cx0);
                let x1 = (pts.iter().map(|p| p.0).fold(f32::MIN, f32::max).ceil() as i32).min(cx1);
                let y0 = (pts.iter().map(|p| p.1).fold(f32::MAX, f32::min).floor() as i32).max(cy0);
                let y1 = (pts.iter().map(|p| p.1).fold(f32::MIN, f32::max).ceil() as i32).min(cy1);
                for y in y0..y1 { for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let w0 = ((pts[1].0 - px) * (pts[2].1 - py) - (pts[2].0 - px) * (pts[1].1 - py)) / area;
                    let w1 = ((pts[2].0 - px) * (pts[0].1 - py) - (pts[0].0 - px) * (pts[2].1 - py)) / area;
                    let w2 = 1.0 - w0 - w1;
                    if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 { continue; }
                    let u = w0 * v[0].uv.x + w1 * v[1].uv.x + w2 * v[2].uv.x;
                    let vv = w0 * v[0].uv.y + w1 * v[1].uv.y + w2 * v[2].uv.y;
                    let tx = ((u * t.w as f32 - 0.5).round().clamp(0.0, (t.w - 1) as f32)) as usize;
                    let ty = ((vv * t.h as f32 - 0.5).round().clamp(0.0, (t.h - 1) as f32)) as usize;
                    let tc = t.px[ty * t.w + tx];
                    let col = |i: usize| w0 * v[0].color[i] as f32 + w1 * v[1].color[i] as f32 + w2 * v[2].color[i] as f32;
                    let src = [col(0) * tc[0] as f32 / 255.0, col(1) * tc[1] as f32 / 255.0, col(2) * tc[2] as f32 / 255.0, col(3) * tc[3] as f32 / 255.0];
                    let d = &mut img[y as usize * w + x as usize];
                    let ia = 1.0 - src[3] / 255.0;
                    for i in 0..3 { d[i] = src[i] + d[i] * ia; }
                    d[3] = src[3] + d[3] * ia;
                } }
            }
        }
        img
    }
    pub fn shot_isla(name: &str, light: bool) {
        // Isla expandida sobre fondo de escritorio (render sin GPU de
        // auditoría, no foto en Windows): pastilla de cristal abajo en el
        // centro, encima de una barra de tareas dibujada.
        let (w, h) = (1280.0f32, 720.0f32);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::set_light(light);
        let mut texs = HashMap::new();
        let mut last = None;
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                // Fondo tipo Windows 11 azulado con ondas suaves
                painter.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), 0.0, if light { Color32::from_rgb(198, 220, 242) } else { Color32::from_rgb(10, 26, 46) });
                for i in 0..5 {
                    let y = 180.0 + i as f32 * 90.0;
                    painter.circle_filled(egui::pos2(880.0 - i as f32 * 60.0, y), 260.0 - i as f32 * 28.0,
                        Color32::from_rgba_unmultiplied(20, 110, 160, if light { 40 } else { 26 }));
                }
                // Ventana difuminada detrás
                painter.rect(egui::Rect::from_min_size(egui::pos2(150.0, 60.0), egui::vec2(980.0, 520.0)), 12.0,
                    if light { Color32::from_rgba_unmultiplied(248, 250, 253, 242) } else { Color32::from_rgba_unmultiplied(24, 30, 42, 235) },
                    egui::Stroke::new(1.0_f32, if light { Color32::from_black_alpha(28) } else { Color32::from_white_alpha(28) }));
                // Barra de tareas
                painter.rect_filled(egui::Rect::from_min_max(egui::pos2(0.0, h - 52.0), egui::pos2(w, h)), 0.0,
                    if light { Color32::from_rgba_unmultiplied(240, 245, 250, 245) } else { Color32::from_rgba_unmultiplied(16, 20, 28, 242) });
                painter.text(egui::pos2(w - 70.0, h - 26.0), egui::Align2::CENTER_CENTER, "20:56",
                    crate::theme::font(13.0), if light { Color32::from_black_alpha(200) } else { Color32::from_white_alpha(220) });
                let logo = crate::decode_logo().map(|(lw, lh, rgba)| ctx.load_texture("isla-logo",
                    egui::ColorImage::from_rgba_unmultiplied([lw as usize, lh as usize], &rgba), egui::TextureOptions::LINEAR));
                let d = crate::widget::IslandData { rx_bps: 9_760_000, tx_bps: 6_830_000, units: 0,
                    total_label: "Hoy".into(), total: [1_331_000_000, 883_000_000], total_has_data: true };
                let size = egui::vec2(crate::widget::ISLAND_W, crate::widget::ISLAND_H + crate::widget::ISLAND_EXPAND_H);
                let rect = egui::Rect::from_min_size(egui::pos2((w - size.x) / 2.0, h - 52.0 - size.y - 14.0), size);
                crate::widget::paint_island_styled(&painter, rect, &d, 1.0, logo.as_ref(), crate::widget::IslandStyle { light, ..Default::default() });
            });
            apply(&mut texs, &out.textures_delta);
            last = Some(out);
        }
        let out = last.unwrap();
        let prims = ctx.tessellate(out.shapes, 1.0);
        let img = raster(&prims, &texs, w as usize, h as usize, 1.0, Some(if light { Color32::from_rgb(198, 220, 242) } else { Color32::from_rgb(10, 26, 46) }));
        let mut buf = image::RgbaImage::new(w as u32, h as u32);
        for (i, p) in img.iter().enumerate() { buf.put_pixel((i % w as usize) as u32, (i / w as usize) as u32, image::Rgba([p[0].min(255.0) as u8, p[1].min(255.0) as u8, p[2].min(255.0) as u8, 255])); }
        let dir = std::env::var("GRIFO_SHOTS").unwrap_or_else(|_| "/tmp".into());
        buf.save(format!("{dir}/{name}.png")).unwrap();
    }
    pub fn shot_isla_menu(name: &str) {
        // Isla oscura con su menú abierto (render de auditoría): menú
        // como pastilla de cristal separada bajo la isla, sin asomar.
        let (w, h) = (900.0f32, 520.0f32);
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        crate::theme::set_light(false);
        let mut texs = HashMap::new();
        let mut last = None;
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
            let out = ctx.run(input, |ctx| {
                let painter = ctx.layer_painter(egui::LayerId::background());
                painter.rect_filled(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h)), 0.0, Color32::from_rgb(10, 26, 46));
                for i in 0..4 {
                    painter.circle_filled(egui::pos2(700.0 - i as f32 * 70.0, 120.0 + i as f32 * 80.0), 200.0 - i as f32 * 24.0,
                        Color32::from_rgba_unmultiplied(20, 110, 160, 26));
                }
                let logo = crate::decode_logo().map(|(lw, lh, rgba)| ctx.load_texture("isla-logo",
                    egui::ColorImage::from_rgba_unmultiplied([lw as usize, lh as usize], &rgba), egui::TextureOptions::LINEAR));
                let d = crate::widget::IslandData { rx_bps: 9_760_000, tx_bps: 6_830_000, units: 0,
                    total_label: "Hoy".into(), total: [1_331_000_000, 883_000_000], total_has_data: true };
                let pill = crate::widget::island_pill_size(1.0, 0.0);
                let rect = egui::Rect::from_min_size(egui::pos2((w - pill.x) / 2.0, 150.0), pill);
                crate::widget::paint_island_styled(&painter, rect, &d, 0.0, logo.as_ref(), crate::widget::IslandStyle::default());
                // Menú igual que widget.rs: pastilla de cristal bajo la isla.
                let tk = crate::theme::dark_tokens();
                let mw = 196.0f32;
                let mrect = egui::Rect::from_min_size(egui::pos2(rect.center().x - mw / 2.0, rect.bottom() + 8.0), egui::vec2(mw, 110.0));
                painter.rect_filled(mrect.translate(egui::vec2(0.0, 3.0)), 14.0, Color32::from_rgba_unmultiplied(6, 10, 18, 80));
                painter.rect(mrect, 14.0, Color32::from_rgba_unmultiplied(16, 23, 36, 245),
                    egui::Stroke::new(1.0_f32, crate::theme::alpha(tk.foreground, 0.18)));
                for (i, label) in ["Abrir Grifo", "Cerrar isla", "Salir de Grifo"].iter().enumerate() {
                    let r = egui::Rect::from_min_size(egui::pos2(mrect.left() + 6.0, mrect.top() + 6.0 + i as f32 * 33.0), egui::vec2(mrect.width() - 12.0, 31.0));
                    if i == 1 { painter.rect_filled(r, 9.0, crate::theme::alpha(tk.foreground, 0.09)); }
                    painter.text(egui::pos2(r.left() + 12.0, r.center().y), egui::Align2::LEFT_CENTER, *label,
                        crate::theme::font(13.5), if i == 2 { tk.destructive } else { tk.foreground });
                }
            });
            apply(&mut texs, &out.textures_delta);
            last = Some(out);
        }
        let out = last.unwrap();
        let prims = ctx.tessellate(out.shapes, 1.0);
        let img = raster(&prims, &texs, w as usize, h as usize, 1.0, Some(Color32::from_rgb(10, 26, 46)));
        let mut buf = image::RgbaImage::new(w as u32, h as u32);
        for (i, p) in img.iter().enumerate() { buf.put_pixel((i % w as usize) as u32, (i / w as usize) as u32, image::Rgba([p[0].min(255.0) as u8, p[1].min(255.0) as u8, p[2].min(255.0) as u8, 255])); }
        let dir = std::env::var("GRIFO_SHOTS").unwrap_or_else(|_| "/tmp".into());
        buf.save(format!("{dir}/{name}.png")).unwrap();
    }
    /// Escritorio simulado: degradado de colores, manchas suaves y
    /// ventanas borrosas. Solo para componer capturas de auditoría y
    /// ver la ventana Glint opaca con sus esquinas Mac y su sombra.
    fn desktop(w: usize, h: usize, light: bool) -> Vec<[f32; 3]> {
        let mut img = vec![[0.0f32; 3]; w * h];
        let blobs: [(f32, f32, f32, [f32; 3], f32); 5] = if light {
            [(0.16, 0.20, 0.42, [96.0, 165.0, 250.0], 0.75),
             (0.85, 0.14, 0.38, [244.0, 164.0, 196.0], 0.65),
             (0.78, 0.88, 0.45, [251.0, 191.0, 120.0], 0.60),
             (0.22, 0.92, 0.40, [110.0, 231.0, 183.0], 0.55),
             (0.55, 0.48, 0.34, [167.0, 139.0, 250.0], 0.50)]
        } else {
            [(0.14, 0.18, 0.44, [14.0, 116.0, 180.0], 0.85),
             (0.86, 0.12, 0.40, [168.0, 60.0, 140.0], 0.70),
             (0.80, 0.90, 0.46, [217.0, 119.0, 40.0], 0.62),
             (0.18, 0.94, 0.42, [16.0, 150.0, 120.0], 0.60),
             (0.52, 0.45, 0.36, [99.0, 80.0, 220.0], 0.65)]
        };
        for y in 0..h {
            for x in 0..w {
                let (fx, fy) = (x as f32 / w as f32, y as f32 / h as f32);
                let t = (fx * 0.65 + fy * 0.35).clamp(0.0, 1.0);
                let mut c = if light {
                    [205.0 - 35.0 * t, 226.0 - 42.0 * t, 248.0 - 18.0 * t]
                } else {
                    [16.0 + 26.0 * t, 34.0 - 8.0 * t, 74.0 - 20.0 * t]
                };
                for (bx, by, br, col, k) in blobs {
                    let d2 = ((fx - bx) * 1.35).powi(2) + (fy - by).powi(2);
                    let a = k * (-d2 / (br * br * 0.55)).exp();
                    for i in 0..3 { c[i] = col[i] * a + c[i] * (1.0 - a); }
                }
                // Ventanas borrosas detrás: rectángulos de borde suave.
                for (rx, ry, rw, rh, col, k) in [
                    (0.06, 0.10, 0.34, 0.42, if light { [255.0, 255.0, 255.0] } else { [30.0, 38.0, 58.0] }, 0.35f32),
                    (0.62, 0.52, 0.32, 0.38, if light { [240.0, 246.0, 255.0] } else { [24.0, 30.0, 48.0] }, 0.30),
                ] {
                    let dx = (rx - fx).max(fx - (rx + rw)).max(0.0);
                    let dy = (ry - fy).max(fy - (ry + rh)).max(0.0);
                    let d = (dx * dx + dy * dy).sqrt();
                    let a = k / (1.0 + (d * 90.0).exp());
                    for i in 0..3 { c[i] = col[i] * a + c[i] * (1.0 - a); }
                }
                img[y * w + x] = c;
            }
        }
        img
    }
    pub fn shot(app: &mut crate::Grifo, name: &str, w: f32, h: f32) {
        // Ventana Glint opaca compuesta sobre el escritorio simulado.
        let ctx = egui::Context::default();
        let mut texs = HashMap::new();
        let mut last = None;
        for _ in 0..4 {
            let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h))), ..Default::default() };
            let out = ctx.run(input, |ctx| app.frame(ctx));
            apply(&mut texs, &out.textures_delta);
            last = Some(out);
        }
        let out = last.unwrap();
        let prims = ctx.tessellate(out.shapes, 1.0);
        let img = raster(&prims, &texs, w as usize, h as usize, 1.0, None);
        // Componer la ventana sobre el escritorio simulado, con margen
        // y sombra: así se ven las esquinas Mac, como en la PC de Kevin.
        let light = app.settings.theme == 0;
        let (mx, my) = (60usize, 44usize);
        let (cw, ch) = (w as usize + mx * 2, h as usize + my * 2);
        let desk = desktop(cw, ch, light);
        let mut buf = image::RgbaImage::new(cw as u32, ch as u32);
        let sdf = |x: f32, y: f32, ox: f32, oy: f32| -> f32 {
            let (cx, cy) = (ox + w / 2.0, oy + h / 2.0);
            let qx = (x - cx).abs() - (w / 2.0 - 20.0);
            let qy = (y - cy).abs() - (h / 2.0 - 20.0);
            let ax = qx.max(0.0);
            let ay = qy.max(0.0);
            (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - 20.0
        };
        for y in 0..ch {
            for x in 0..cw {
                let mut c = desk[y * cw + x];
                // Sombra suave de la ventana sobre el escritorio.
                let sd = sdf(x as f32 + 0.5, y as f32 + 0.5, mx as f32, my as f32 + 12.0);
                if sd > 0.0 {
                    let a = 0.38 * (-sd / 16.0).exp();
                    for i in 0..3 { c[i] *= 1.0 - a; }
                }
                if x >= mx && x < mx + w as usize && y >= my && y < my + h as usize {
                    let p = img[(y - my) * w as usize + (x - mx)];
                    let ia = 1.0 - p[3] / 255.0;
                    for i in 0..3 { c[i] = p[i] + c[i] * ia; }
                }
                buf.put_pixel(x as u32, y as u32, image::Rgba([
                    c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8,
                    c[2].clamp(0.0, 255.0) as u8, 255]));
            }
        }
        let dir = std::env::var("GRIFO_SHOTS").unwrap_or_else(|_| "/tmp".into());
        buf.save(format!("{dir}/{name}.png")).unwrap();
    }
}

#[test]
#[ignore]
fn render() {
    use crate::{Grifo, Page};
    match std::env::var("GRIFO_ISLA").as_deref() {
        Ok("claro") => { render::shot_isla("captura-isla-claro-1.3.16", true); return; }
        Ok("menu") => { render::shot_isla_menu("captura-isla-menu-1.3.16"); return; }
        Ok(_) => { render::shot_isla("captura-isla-oscuro-1.3.16", false); return; }
        Err(_) => {}
    }
    for i in 0..4 { crate::core::core().ingest(demo_snapshot(i)); }
    let names: Vec<String> = std::env::var("GRIFO_PAGES").unwrap_or_default().split(',').map(String::from).collect();
    let pages: Vec<(Page, String)> = names.into_iter().filter_map(|n| Page::ALL.iter().find(|p| format!("{:?}", p).to_lowercase() == n).map(|p| (*p, n))).collect();
    let light = std::env::var("GRIFO_LIGHT").is_ok();
    let mut s = crate::core::core().settings.clone();
    s.theme = if light { 0 } else { 1 };
    if let Ok(l) = std::env::var("GRIFO_LANG") { s.lang = l.parse().unwrap_or(0); }
    if let Ok(a) = std::env::var("GRIFO_ACCENT") { s.accent = a.parse().unwrap_or(0); }
    crate::core::core().update_settings(s);
    for (p, n) in pages {
        let mut app = Grifo::new();
        app.page = p;
        app.page_since = std::time::Instant::now() - std::time::Duration::from_secs(5);
        app.expanded.insert("C:\\Program Files\\uTorrent\\uTorrent.exe".into());
        if let Ok(sp) = std::env::var("GRIFO_SETTINGS_PAGE") { app.settings_page = sp.parse().unwrap_or(0); }
        if std::env::var("GRIFO_UPD_DEMO").is_ok() {
            // Captura del apartado Actualizaciones con versión nueva y
            // descarga al 62 % (render de auditoría, no foto en Windows).
            app.update_text = "Hay versión nueva: v1.3.16.".into();
            app.update_url = Some("https://github.com/kxxqva/grifo/releases/tag/v1.3.16".into());
            app.update_release = Some(crate::updater::Release {
                version: "1.3.16".into(),
                page: "https://github.com/kxxqva/grifo/releases/tag/v1.3.16".into(),
                installer: None, portable: None });
            app.upd_state = crate::updater::UpdState::Downloading { done: 6_800_000, total: 10_974_208 };
        }
        if std::env::var("GRIFO_PALETTE").is_ok() { app.palette = Some(crate::PaletteState { query: "es".into(), sel: 0, opened: std::time::Instant::now() - std::time::Duration::from_secs(5) }); }
        if std::env::var("GRIFO_DIALOG").is_ok() { app.dialog = Some(crate::Dialog::Rule(Rule { app: "uTorrent".into(), path: "C:\\Program Files\\uTorrent\\uTorrent.exe".into(), ul_kbps: 512, dl_kbps: 512, sched_on: true, ..Default::default() }, true)); }
        let w: f32 = std::env::var("GRIFO_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1360.0);
        let h: f32 = std::env::var("GRIFO_H").ok().and_then(|v| v.parse().ok()).unwrap_or(860.0);
        let sufijo = if light { "-claro" } else { "" };
        render::shot(&mut app, &format!("{n}{sufijo}"), w, h);
    }
}

#[test]
fn nombres_amigables() {
    // wgservice de ExpressVPN y genérico
    let (n, d) = product_name("wgservice", r"C:\Program Files (x86)\ExpressVPN\services\wgservice.exe", "", "");
    assert_eq!(n, "ExpressVPN (WireGuard)"); assert_eq!(d, "wgservice");
    assert_eq!(product_name("wgservice", r"C:\WireGuard\wgservice.exe", "", "").0, "WireGuard");
    // ProductName manda; descripción genérica no
    assert_eq!(product_name("firefox", r"C:\Firefox\firefox.exe", "Firefox", "Firefox").0, "Firefox");
    assert_eq!(product_name("algo", r"C:\algo.exe", "Microsoft Windows Operating System", "Host Process for Windows Services").0, "algo");
    assert_eq!(product_name("Telegram", r"C:\Telegram.exe", "", "").0, "Telegram");
    // svchost por servicio
    let (n, d) = svchost_name(&[("wuauserv".into(), "Windows Update".into())]);
    assert_eq!(n, "Windows Update"); assert_eq!(d, "svchost · wuauserv");
    let (n, d) = svchost_name(&[("Dnscache".into(), "Cliente DNS".into()), ("Dhcp".into(), "Cliente DHCP".into()), ("NlaSvc".into(), "".into())]);
    assert_eq!(n, "Cliente DNS +2 servicios"); assert!(d.contains("Dnscache, Dhcp, NlaSvc"));
    assert_eq!(svchost_name(&[]).0, "Servicios de Windows");
    // Cada svchost es su fila; el resto agrupa por ruta
    let a = ProcInfo::simple("svchost", r"C:\Windows\System32\svchost.exe");
    assert_ne!(a.row_key(100), a.row_key(200));
    let b = ProcInfo::simple("chrome", r"C:\Chrome\chrome.exe");
    assert_eq!(b.row_key(100), b.row_key(200));
}


#[test]
fn iconos_cadena_completa() {
    // Rutas de servicio con variables, comillas y argumentos.
    std::env::set_var("SystemRoot", r"C:\Windows");
    assert_eq!(parse_binary_path(r"%SystemRoot%\System32\svchost.exe -k netsvcs -p"), r"C:\Windows\System32\svchost.exe");
    assert_eq!(parse_binary_path(r#""C:\Program Files (x86)\ExpressVPN\services\wgservice.exe" --run"#),
        r"C:\Program Files (x86)\ExpressVPN\services\wgservice.exe");
    assert_eq!(parse_binary_path(r"C:\Windows\System32\spoolsv.exe"), r"C:\Windows\System32\spoolsv.exe");
    assert_eq!(parse_binary_path(r"%SystemRoot%\System32\qmgr.dll"), r"C:\Windows\System32\qmgr.dll");
    // Recurso por tipo y binario conocido para servicios sin logo propio.
    assert!(service_resource("spooler").unwrap().contains("imageres.dll\t-51"));
    assert!(service_resource("dnscache").unwrap().contains("imageres.dll\t-25"));
    assert!(service_resource("mpssvc").unwrap().contains("imageres.dll\t-78"));
    assert!(known_service_binary("dosvc").unwrap().ends_with(r"System32\dosvc.dll"));
    // Candidatos sin duplicados, uno por línea.
    let joined = join_icon_candidates([r"C:\a.exe".into(), r"c:\A.EXE".into(), r"C:\b.dll".into()]);
    assert_eq!(joined.lines().count(), 2);
    // Avatar final: inicial digna, nunca cuadrado genérico.
    assert_eq!(crate::initials("Cola de impresión"), "C");
    assert_eq!(crate::initials("Óptima"), "Ó");
}

#[test]
fn catalogo_idiomas_completo() {
    // Ninguna clave sin traducir en English/中文 y huecos parejos.
    assert!(crate::i18n::DICT.len() > 600);
    for (es, en, zh) in crate::i18n::DICT {
        assert!(!es.is_empty() && !en.is_empty() && !zh.is_empty(), "entrada vacía: {es}");
        assert_eq!(es.matches('{').count(), en.matches('{').count(), "huecos EN: {es}");
        assert_eq!(es.matches('{').count(), zh.matches('{').count(), "huecos ZH: {es}");
    }
    crate::i18n::set_lang(crate::i18n::EN);
    assert_eq!(crate::i18n::tr("Ajustes"), "Settings");
    assert_eq!(crate::i18n::tr_dyn("Bajada 1.0 MB/s   Subida 2.0 KB/s"), "Download 1.0 MB/s   Upload 2.0 KB/s");
    crate::i18n::set_lang(crate::i18n::ZH);
    assert_eq!(crate::i18n::tr("Ajustes"), "设置");
    assert!(crate::i18n::tr_dyn("Actualizar ahora").chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    crate::i18n::set_lang(crate::i18n::ES);
    assert_eq!(crate::i18n::tr("Ajustes"), "Ajustes");
}

#[test]
fn isla_spring_y_posicion() {
    // El muelle llega al objetivo y se para (sin oscilar para siempre).
    let mut sp = crate::widget::Spring::new(0.0);
    let mut moving = true;
    for _ in 0..240 { moving = sp.step(1.0, 1.0 / 60.0); if !moving { break; } }
    assert!(!moving && (sp.x - 1.0).abs() < 0.001);
    // Y encoge de vuelta a 0.
    for _ in 0..240 { if !sp.step(0.0, 1.0 / 60.0) { break; } }
    assert!(sp.x.abs() < 0.001);
    // Posición guardada dentro de pantalla se respeta exacta (movible a
    // cualquier parte); fuera de pantalla vuelve a zona visible.
    let m = Some(eframe::egui::vec2(1920.0, 1080.0));
    let size = eframe::egui::vec2(crate::widget::ISLAND_W, crate::widget::ISLAND_H);
    assert_eq!(crate::widget::island_position(Some([120.0, 300.0]), m, size), [120.0, 300.0]);
    assert_eq!(crate::widget::island_position(Some([1700.0, 40.0]), m, size), [1700.0, 40.0]);
    let fuera = crate::widget::island_position(Some([5000.0, 300.0]), m, size);
    assert!(fuera[0] >= 0.0 && fuera[0] + size.x <= 1920.0 && fuera[1] + size.y <= 1080.0);
    let sin = crate::widget::island_position(None, m, size);
    assert!(sin[1] > 900.0, "por defecto abajo, encima de la barra de tareas");
}

#[test]
fn ajustes_isla_por_defecto_y_antiguos() {
    // Ajustes viejos sin campos de isla (actualiza desde GitHub): la
    // isla viene APAGADA por defecto, se activa en Ajustes › Widget;
    // la bandeja sí encendida y total Hoy.
    let s: Settings = serde_json::from_str(r#"{"lang":0,"theme":1}"#).unwrap();
    assert!(!s.widget_on && s.tray_on && s.widget_total == 1 && s.widget_pos.is_none());
    assert!(!Settings::default().widget_on, "instalación nueva: isla apagada");
    // Quien ya la activó conserva su elección al actualizar encima.
    let s_on: Settings = serde_json::from_str(r#"{"widget_on":true}"#).unwrap();
    assert!(s_on.widget_on);
    // Widget: tamaño 100 %, opacidad 92, cristal y siempre encima por
    // defecto. El campo legado widget_style vale 1 (Glint) por defecto
    // y ya no manda en nada.
    assert!(s.widget_size == 1 && s.widget_opacity == 92 && s.widget_glass && s.widget_top);
    assert_eq!(s.widget_style, 1, "campo legado en Glint por defecto");
    // Migración: quien tenía guardado Liquid Glass (0) no rompe nada:
    // se lee tal cual, la app es Glint opaco y la isla queda tal cual
    // (su acabado de cristal fijo); load_settings lo mapea a 1.
    let s_liq: Settings = serde_json::from_str(r#"{"widget_style":0,"widget_on":true,"widget_scale":130,"widget_opacity":70}"#).unwrap();
    assert!(s_liq.widget_on && s_liq.widget_scale == 130 && s_liq.widget_opacity == 70);
    assert!(crate::widget::IslandStyle::from_settings(&s_liq).liquid, "isla con acabado Liquid si ese era el estilo guardado");
    assert_eq!(crate::widget::widget_scale_pct(&s), 100);
    // Posición guardada se lee tal cual (persiste al actualizar encima).
    let s2: Settings = serde_json::from_str(r#"{"widget_pos":[123.5,456.0],"widget_total":2,"widget_since":"2026-12-01"}"#).unwrap();
    assert_eq!(s2.widget_pos, Some([123.5, 456.0]));
    assert_eq!(s2.widget_since, "2026-12-01");
    // Tamaño/opacidad/cristal guardados se leen tal cual y mandan en la isla.
    let s3: Settings = serde_json::from_str(r#"{"widget_size":2,"widget_opacity":55,"widget_glass":false,"widget_top":false}"#).unwrap();
    assert!(s3.widget_size == 2 && s3.widget_opacity == 55 && !s3.widget_glass && !s3.widget_top);
    // Migración del deslizador: grande antiguo = 118 %, pequeño = 84 %.
    assert_eq!(crate::widget::widget_scale_pct(&s3), 118);
    let s_small: Settings = serde_json::from_str(r#"{"widget_size":0}"#).unwrap();
    assert_eq!(crate::widget::widget_scale_pct(&s_small), 84);
    // Porcentaje guardado manda y se recorta a 50..=160.
    let s_pct: Settings = serde_json::from_str(r#"{"widget_size":2,"widget_scale":50}"#).unwrap();
    assert_eq!(crate::widget::widget_scale_pct(&s_pct), 50);
    let s_big: Settings = serde_json::from_str(r#"{"widget_scale":999}"#).unwrap();
    assert_eq!(crate::widget::widget_scale_pct(&s_big), 160);
    let st = crate::widget::IslandStyle::from_settings(&s3);
    assert!((st.scale - 1.18).abs() < 0.001 && (st.opacity - 0.55).abs() < 0.001 && !st.glass);
    assert_eq!(st.tint().3, 255, "sólido = opaco");
    // Claro: tinte blanco translúcido; oscuro: tinta oscura translúcida.
    let claro = crate::widget::IslandStyle { light: true, ..Default::default() };
    let oscuro = crate::widget::IslandStyle { light: false, ..Default::default() };
    assert!(claro.tint().0 > 200 && claro.tint().3 < 255);
    assert!(oscuro.tint().0 < 60 && oscuro.tint().3 < 255);
    assert!(crate::widget::island_scale(0) < 1.0 && crate::widget::island_scale(2) > 1.0);
    // Geometría: la ventana es EXACTAMENTE pastilla + margen de sombra
    // (+ menú), en los 3 tamaños y expandida o no. Nada de rectángulo
    // grande alrededor como en el vídeo de Kevin.
    for sc in [0.5f32, 0.84, 1.0, 1.18, 1.6] {
        for expand in [0.0, 0.5, 1.0] {
            let pill = crate::widget::island_pill_size(sc, expand);
            let win = crate::widget::island_window_size(sc, expand, false);
            assert_eq!(win.x, pill.x + crate::widget::ISLAND_MARGIN * 2.0);
            assert_eq!(win.y, pill.y + crate::widget::ISLAND_MARGIN * 2.0);
            let win_menu = crate::widget::island_window_size(sc, expand, true);
            assert_eq!(win_menu.x, win.x);
            assert_eq!(win_menu.y, win.y + crate::widget::ISLAND_MENU_H * sc);
        }
    }
}

#[test]
fn isla_bitmap_alfa_real() {
    // La isla nativa se pinta en un bitmap ARGB: fuera de la pastilla
    // (esquinas y margen) el alfa debe ser 0 EXACTO en claro y oscuro,
    // cristal sí/no, con y sin acabado de cristal, tamaños del
    // deslizador (50 % mínimo y 160 % máximo incluidos) y
    // opacidades extremas. Es lo que impide el rectángulo negro.
    use crate::island_native::{island_geom, island_hit, render_island, Hit, IslandFonts};
    use crate::widget::{IslandData, IslandStyle};
    let fonts = IslandFonts::load();
    let logo = crate::decode_logo();
    let data = IslandData { rx_bps: 9_760_000, tx_bps: 6_830_000, units: 0,
        total_label: "Hoy".into(), total: [1_330_000_000, 883_000_000], total_has_data: true };
    for light in [true, false] {
        for glass in [true, false] {
            for liquid in [true, false] {
                for scale in [0.5f32, 0.84, 1.0, 1.18, 1.6] {
                    for opacity in [0.40f32, 1.0] {
                        for menu in [false, true] {
                            let style = IslandStyle { scale, opacity, glass, liquid, light };
                            let (cv, geom) = render_island(style, &data, 1.0, menu, Some(1), 1.0, &fonts, logo.as_ref());
                            // Esquinas de la ventana: alfa 0.
                            for (x, y) in [(0, 0), (cv.w - 1, 0), (0, cv.h - 1), (cv.w - 1, cv.h - 1)] {
                                assert_eq!(cv.alpha_at(x, y), 0.0,
                                    "esquina con alfa: light={light} glass={glass} liquid={liquid} scale={scale} op={opacity} menu={menu}");
                            }
                            // Todo píxel fuera de pastilla/menú/sombra suave:
                            // alfa 0 o solo sombra difuminada muy baja pegada
                            // a la pastilla; nunca caja opaca.
                            let mut max_out = 0.0f32;
                            for y in 0..cv.h {
                                for x in 0..cv.w {
                                    let hit = island_hit(&geom, style, x as f32 + 0.5, y as f32 + 0.5);
                                    if hit == Hit::Outside {
                                        // Lejos de la pastilla (>14 px) debe ser 0.
                                        let dist = |r: [f32; 4]| {
                                            let dx = (r[0] - x as f32).max(x as f32 - (r[0] + r[2])).max(0.0);
                                            let dy = (r[1] - y as f32).max(y as f32 - (r[1] + r[3])).max(0.0);
                                            dx.max(dy)
                                        };
                                        let d = geom.menu.map(|m| dist(geom.pill).min(dist(m))).unwrap_or_else(|| dist(geom.pill));
                                        if d > 14.0 * scale {
                                            assert!(cv.alpha_at(x, y) < 0.01, "alfa lejos de la pastilla en ({x},{y}): {}", cv.alpha_at(x, y));
                                        }
                                        // Fuera del antialias del borde (>2 px): solo sombra suave.
                                        if d > 2.0 { max_out = max_out.max(cv.alpha_at(x, y)); }
                                    }
                                }
                            }
                            // Junto al borde la sombra suave acumula ~0.45: es sombra, no caja.
                            // Una caja negra opaca daría 1.0 en todo el rectángulo.
                            assert!(max_out < 0.55, "fuera de la pastilla demasiado opaco: {max_out}");
                            // Centro de la pastilla: cristal con cuerpo.
                            let cx = (geom.pill[0] + geom.pill[2] / 2.0) as usize;
                            let cy = (geom.pill[1] + 10.0) as usize;
                            assert!(cv.alpha_at(cx, cy) > 0.25, "pastilla sin cuerpo");
                            let _ = island_geom(style, 1.0, menu);
                        }
                    }
                }
            }
        }
    }
}

#[test]
#[ignore]
fn captura_isla_nativa() {
    // Compone el bitmap real de la isla sobre un fondo de colores y lo
    // guarda en entrega/: prueba visual de que no hay rectángulo.
    use crate::island_native::{render_island, IslandFonts};
    use crate::widget::{IslandData, IslandStyle};
    let fonts = IslandFonts::load();
    let logo = crate::decode_logo();
    let data = IslandData { rx_bps: 9_760_000, tx_bps: 6_830_000, units: 0,
        total_label: "Hoy".into(), total: [1_330_000_000, 883_000_000], total_has_data: true };
    let dir = std::env::var("GRIFO_ENTREGA").unwrap_or_else(|_| "../../../entrega".into());
    for (name, light, liquid) in [("captura-isla-claro-1.3.16", true, false),
                                  ("captura-isla-oscuro-1.3.16", false, false),
                                  ("captura-isla-glint-claro-1.3.16", true, false),
                                  ("captura-isla-menu-1.3.16", false, false)] {
        let style = IslandStyle { light, liquid, ..Default::default() };
        let menu = name.contains("menu");
        let (cv, _geom) = render_island(style, &data, 1.0, menu, Some(1), 2.0, &fonts, logo.as_ref());
        // Fondo de escritorio de colores ya difuminado (foto simulada):
        // si hubiera caja se vería contra el fondo, y el tinte de la
        // isla deja pasar el color (layered sin blur propio: el color
        // de detrás se ve tal cual, sin desenfocar).
        let (bw, bh) = (cv.w + 240, cv.h + 240);
        let mut img = image::RgbaImage::new(bw as u32, bh as u32);
        for y in 0..bh {
            for x in 0..bw {
                let (fx, fy) = (x as f32 / bw as f32, y as f32 / bh as f32);
                let t = (fx * 0.65 + fy * 0.35).clamp(0.0, 1.0);
                let mut c = if light {
                    [205.0 - 35.0 * t, 226.0 - 42.0 * t, 248.0 - 18.0 * t]
                } else {
                    [16.0 + 26.0 * t, 34.0 - 8.0 * t, 74.0 - 20.0 * t]
                };
                let blobs: [(f32, f32, f32, [f32; 3], f32); 4] = if light {
                    [(0.18, 0.22, 0.42, [96.0, 165.0, 250.0], 0.75),
                     (0.84, 0.16, 0.38, [244.0, 164.0, 196.0], 0.65),
                     (0.78, 0.88, 0.45, [251.0, 191.0, 120.0], 0.60),
                     (0.24, 0.92, 0.40, [110.0, 231.0, 183.0], 0.55)]
                } else {
                    [(0.16, 0.20, 0.44, [14.0, 116.0, 180.0], 0.85),
                     (0.85, 0.14, 0.40, [168.0, 60.0, 140.0], 0.70),
                     (0.80, 0.90, 0.46, [217.0, 119.0, 40.0], 0.62),
                     (0.20, 0.94, 0.42, [16.0, 150.0, 120.0], 0.60)]
                };
                for (bx, by, br, col, k) in blobs {
                    let d2 = ((fx - bx) * 1.35).powi(2) + (fy - by).powi(2);
                    let a = k * (-d2 / (br * br * 0.55)).exp();
                    for i in 0..3 { c[i] = col[i] * a + c[i] * (1.0 - a); }
                }
                img.put_pixel(x as u32, y as u32, image::Rgba([
                    c[0].clamp(0.0, 255.0) as u8, c[1].clamp(0.0, 255.0) as u8,
                    c[2].clamp(0.0, 255.0) as u8, 255]));
            }
        }
        // Pegar el bitmap premultiplicado de la isla centrado.
        let bgra = cv.to_bgra_premul();
        for y in 0..cv.h {
            for x in 0..cv.w {
                let i = (y * cv.w + x) * 4;
                let (b, g, r, a) = (bgra[i] as f32, bgra[i + 1] as f32, bgra[i + 2] as f32, bgra[i + 3] as f32 / 255.0);
                let p = img.get_pixel_mut((x + 120) as u32, (y + 120) as u32);
                p.0[0] = (r + p.0[0] as f32 * (1.0 - a)) as u8;
                p.0[1] = (g + p.0[1] as f32 * (1.0 - a)) as u8;
                p.0[2] = (b + p.0[2] as f32 * (1.0 - a)) as u8;
            }
        }
        let path = format!("{dir}/{name}.png");
        img.save(&path).expect("guardar captura");
        println!("{path} {}x{}", bw, bh);
    }
}

#[test]
fn glint_opaco_isla_tal_cual_y_apertura() {
    // App principal Glint opaco de siempre en claro y oscuro, también
    // para quien tenía guardado el estilo Liquid Glass (widget_style
    // = 0): superficies opacas y neutras con cualquier acento
    // (con Esmeralda nada se tiñe verde entero; el acento solo va en
    // detalles). La isla conserva la visual de la versión anterior:
    // acabado según el estilo guardado.
    let mut s = Settings::default();
    s.widget_style = 0;
    assert!(crate::widget::IslandStyle::from_settings(&s).liquid, "isla Liquid con estilo guardado 0");
    s.widget_style = 1;
    assert!(!crate::widget::IslandStyle::from_settings(&s).liquid, "isla Glint original con estilo guardado 1");
    crate::theme::set_accent(2); // Esmeralda
    for light in [true, false] {
        crate::theme::set_light(light);
        let tk = crate::theme::t();
        for (name, c) in [("background", tk.background), ("chrome", tk.chrome),
                          ("card", tk.card), ("popover", tk.popover),
                          ("muted", tk.muted), ("field", tk.field),
                          ("field_focus", tk.field_focus)] {
            assert_eq!(c.a(), 255, "superficie {name} opaca light={light}");
            let [_, g, b, _] = c.to_srgba_unmultiplied();
            assert!(g <= b, "superficie {name} verdosa light={light}: g={g} b={b}");
        }
        // Texto legible: foreground lejos del fondo en claro y oscuro.
        let lum = |c: eframe::egui::Color32| {
            let [r, g, b, _] = c.to_srgba_unmultiplied();
            0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32
        };
        assert!((lum(tk.foreground) - lum(tk.background)).abs() > 120.0,
            "texto legible light={light}");
        assert!((lum(tk.muted_fg) - lum(tk.background)).abs() > 60.0,
            "texto secundario legible light={light}");
    }
    crate::theme::set_accent(0);
    crate::theme::set_light(false);
    // Camino de apertura isla -> app: «Abrir Grifo» deja la petición
    // SHOW_REQ y, en Windows, además ShowWindow nativo (show_main).
    // Aquí se verifica la petición que consume el fotograma principal
    // (Visible + Minimized(false) + Focus en main.rs).
    crate::core::SHOW_REQ.store(false, std::sync::atomic::Ordering::Relaxed);
    crate::system::show_main_window();
    assert!(crate::core::SHOW_REQ.load(std::sync::atomic::Ordering::Relaxed),
        "Abrir Grifo debe pedir mostrar la ventana principal");
    crate::core::SHOW_REQ.store(false, std::sync::atomic::Ordering::Relaxed);
    // El menú de la isla tiene «Abrir Grifo» como primera opción y el
    // hit-test la reconoce (es lo que pulsa Kevin).
    use crate::island_native::{island_geom, island_hit, Hit};
    let style = crate::widget::IslandStyle::default();
    let geom = island_geom(style, 1.0, true);
    let m = geom.menu.expect("menú abierto tiene geometría");
    let hit = island_hit(&geom, style, m[0] + m[2] / 2.0, m[1] + 12.0);
    assert_eq!(hit, Hit::MenuItem(0), "primera opción del menú = Abrir Grifo");
}

#[test]
fn animaciones_tiempos_glint() {
    // Normales = tiempos de Glint (entrar 70, salir/base 160 ms);
    // Rápidas = mitad, ninguna transición pasa de 160 ms; Sin = 0.
    crate::theme::set_motion(0);
    assert!((crate::theme::hover_in() - 0.070).abs() < 1e-6);
    assert!(crate::theme::hover_out() <= 0.160 && crate::theme::base() <= 0.160 && crate::theme::slow() <= 0.160);
    crate::theme::set_motion(1);
    assert!(crate::theme::hover_in() <= 0.070 && crate::theme::hover_out() <= 0.160 && crate::theme::base() <= 0.160);
    assert!(crate::theme::base() < 0.160, "Rápidas más rápido que Glint base");
    crate::theme::set_motion(2);
    assert_eq!(crate::theme::base(), 0.0);
    crate::theme::set_motion(0);
    // Idioma sin bloqueo: traducir textos dinámicos repetidos (caché)
    // es inmediato incluso en English/中文.
    crate::i18n::set_lang(crate::i18n::EN);
    let t0 = std::time::Instant::now();
    for _ in 0..2000 { std::hint::black_box(crate::i18n::tr_dyn("Bajada 1.0 MB/s   Subida 2.0 KB/s")); }
    assert!(t0.elapsed() < std::time::Duration::from_millis(500), "tr_dyn trabado: {:?}", t0.elapsed());
    crate::i18n::set_lang(crate::i18n::ES);
}

#[test]
fn paleta_acento_solo_detalle() {
    // Con Esmeralda, seleccionados con tinte suave (alfa bajo), nunca
    // verde entero; superficies Glint neutras en claro y oscuro.
    crate::theme::set_accent(2);
    for tk in [crate::theme::dark_tokens(), crate::theme::light_tokens()] {
        assert!(tk.selected.a() <= 45, "selected alfa {} (Glint oscuro 0.17, claro 0.11)", tk.selected.a());
        assert!(tk.current.a() <= 42, "current alfa {}", tk.current.a());
        for c in [tk.card, tk.chrome, tk.background] {
            let [r, g, b, _] = c.to_srgba_unmultiplied();
            assert!(g <= b.saturating_add(24) || r > 200, "superficie verde: {r},{g},{b}");
        }
    }
    crate::theme::set_accent(0);
}

#[test]
fn restaurar_no_deja_ventana_gris() {
    use crate::ventana_visible;
    // Minimizada: oculta, sin pintar.
    assert_eq!(ventana_visible(true, false, false, true), (false, false));
    // Restaurar desde barra de tareas: visible + repintado forzado,
    // aunque UI_VISIBLE hubiera quedado en false al minimizar.
    assert_eq!(ventana_visible(false, true, false, false), (true, true));
    assert_eq!(ventana_visible(false, true, true, false), (true, true));
    // Recuperar foco (bandeja/isla/segunda instancia): visible.
    assert_eq!(ventana_visible(false, false, true, false), (true, true));
    // Oculta en bandeja sin foco: sigue oculta, no pinta en vacío.
    assert_eq!(ventana_visible(false, false, false, false), (false, false));
    // Visible normal sin foco: sigue pintando, sin forzar.
    assert_eq!(ventana_visible(false, false, false, true), (true, false));
}
