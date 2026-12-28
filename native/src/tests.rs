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
    fn raster(prims: &[ClippedPrimitive], texs: &HashMap<TextureId, Tex>, w: usize, h: usize, ppp: f32, bg: Color32) -> Vec<[f32; 4]> {
        let mut img = vec![[bg.r() as f32, bg.g() as f32, bg.b() as f32, 255.0]; w * h];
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
                } }
            }
        }
        img
    }
    pub fn shot(app: &mut crate::Grifo, name: &str, w: f32, h: f32) {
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
        let img = raster(&prims, &texs, w as usize, h as usize, 1.0, Color32::from_rgb(23, 28, 38));
        let mut buf = image::RgbaImage::new(w as u32, h as u32);
        for (i, p) in img.iter().enumerate() { buf.put_pixel((i % w as usize) as u32, (i / w as usize) as u32, image::Rgba([p[0].min(255.0) as u8, p[1].min(255.0) as u8, p[2].min(255.0) as u8, 255])); }
        let dir = std::env::var("GRIFO_SHOTS").unwrap_or_else(|_| "/tmp".into());
        buf.save(format!("{dir}/{name}.png")).unwrap();
    }
}

#[test]
#[ignore]
fn render() {
    use crate::{Grifo, Page};
    for i in 0..4 { crate::core::core().ingest(demo_snapshot(i)); }
    let names: Vec<String> = std::env::var("GRIFO_PAGES").unwrap_or_default().split(',').map(String::from).collect();
    let pages: Vec<(Page, String)> = names.into_iter().filter_map(|n| Page::ALL.iter().find(|p| format!("{:?}", p).to_lowercase() == n).map(|p| (*p, n))).collect();
    let light = std::env::var("GRIFO_LIGHT").is_ok();
    let mut s = crate::core::core().settings.clone();
    s.theme = if light { 0 } else { 1 };
    if let Ok(l) = std::env::var("GRIFO_LANG") { s.lang = l.parse().unwrap_or(0); }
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
            app.update_text = "Hay versión nueva: v1.3.15.".into();
            app.update_url = Some("https://github.com/kxxqva/grifo/releases/tag/v1.3.15".into());
            app.update_release = Some(crate::updater::Release {
                version: "1.3.15".into(),
                page: "https://github.com/kxxqva/grifo/releases/tag/v1.3.15".into(),
                installer: None, portable: None });
            app.upd_state = crate::updater::UpdState::Downloading { done: 6_800_000, total: 10_974_208 };
        }
        if std::env::var("GRIFO_PALETTE").is_ok() { app.palette = Some(crate::PaletteState { query: "es".into(), sel: 0, opened: std::time::Instant::now() - std::time::Duration::from_secs(5) }); }
        if std::env::var("GRIFO_DIALOG").is_ok() { app.dialog = Some(crate::Dialog::Rule(Rule { app: "uTorrent".into(), path: "C:\\Program Files\\uTorrent\\uTorrent.exe".into(), ul_kbps: 512, dl_kbps: 512, sched_on: true, ..Default::default() }, true)); }
        let w: f32 = std::env::var("GRIFO_W").ok().and_then(|v| v.parse().ok()).unwrap_or(1360.0);
        let h: f32 = std::env::var("GRIFO_H").ok().and_then(|v| v.parse().ok()).unwrap_or(860.0);
        render::shot(&mut app, &format!("{n}{}", if light { "-claro" } else { "" }), w, h);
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
