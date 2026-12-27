//! Instalador propio de Grifo (egui, misma visual que la app y que Glint).
//! Una sola pantalla: logo, progreso azul agua y un botón. Instala encima de
//! la versión anterior sin desinstalar y sin tocar ajustes ni reglas
//! (%USERPROFILE%\.grifo). El mismo binario sirve de desinstalador
//! (uninstall.exe / --uninstall) y acepta /S silencioso para actualizaciones.
//! Vista previa para auditoría visual: --preview=ready|installing|done
//! y captura real del render: --shot=<ruta.png> junto a --preview.
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo-grifo-1024.png"); // con transparencia real, sin cuadrado blanco
/// Grifo.exe embebido por el workflow (GRIFO_PAYLOAD). Sin él (tests) va vacío.
const PAYLOAD: &[u8] = include_bytes!(env!("GRIFO_PAYLOAD"));

use crate::theme::{self as th, alpha, sp, t};

#[derive(Clone, Copy, PartialEq)]
enum Estado { Listo, Instalando, Hecho, Error, Desinstalar, Desinstalando, Desinstalado }

struct Setup {
    estado: Estado,
    progreso: f32,       // pintado (suavizado)
    objetivo: f32,       // destino real 0..=1
    detalle: String,
    error: String,
    rx: Option<Receiver<(f32, String, Result<(), String>)>>,
    logo: Option<egui::TextureHandle>,
    preview: bool,
    shot: Option<PathBuf>,
    frames: u32,
    shot_done: bool,
    dir: PathBuf,
}

fn install_dir() -> PathBuf {
    // Carpeta de la instalación anterior (registro) o la de siempre.
    #[cfg(windows)]
    {
        for hive in ["HKCU", "HKLM"] {
            let key = format!(r"{hive}\Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo");
            let mut reg_cmd = std::process::Command::new("reg");
            reg_cmd.args(["query", &key, "/v", "InstallLocation"]);
            quiet(&mut reg_cmd);
            if let Ok(out) = reg_cmd.output() {
                let s = String::from_utf8_lossy(&out.stdout);
                for line in s.lines() {
                    if let Some((_, v)) = line.split_once("REG_SZ") {
                        let v = v.trim();
                        if !v.is_empty() { return PathBuf::from(v); }
                    }
                }
            }
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") { return PathBuf::from(local).join("Grifo"); }
    }
    std::env::temp_dir().join("Grifo")
}

fn decode_logo() -> Option<(u32, u32, Vec<u8>)> {
    // El logo original trae fondo blanco: se procesa a transparente
    // (clave por saturación/luminancia + desmultiplicar desde blanco)
    // conservando su color y la llave metálica. Sin cuadrado blanco.
    let mut img = image::load_from_memory(LOGO_PNG).ok()?.to_rgba8();
    for px in img.pixels_mut() {
        let (r, g, b, a) = (px[0] as f32, px[1] as f32, px[2] as f32, px[3] as f32 / 255.0);
        let sat = r.max(g).max(b) - r.min(g).min(b);
        let lum = (r + g + b) / 3.0;
        let key = ((sat - 25.0) / 60.0).clamp(0.0, 1.0).max(((170.0 - lum) / 90.0).clamp(0.0, 1.0));
        let na = a * key;
        let safe = na.max(0.001);
        for (i, v) in [r, g, b].iter().enumerate() {
            px[i] = ((v - (1.0 - na) * 255.0) / safe).clamp(0.0, 255.0) as u8;
        }
        px[3] = (na * 255.0) as u8;
    }
    let img = image::imageops::resize(&img, 256, 256, image::imageops::FilterType::Triangle);
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
}

/// Ningún hijo abre ventana de consola (CREATE_NO_WINDOW): nada de
/// pantallazos de terminal al instalar, cerrar Grifo o registrar.
fn quiet(cmd: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    cmd
}
fn run_quiet(program: &str, args: &[&str]) {
    let mut c = std::process::Command::new(program);
    c.args(args);
    quiet(&mut c);
    let _ = c.output();
}

type Tx = std::sync::mpsc::Sender<(f32, String, Result<(), String>)>;
fn paso(tx: &Tx, p: f32, s: &str) { let _ = tx.send((p, s.to_string(), Ok(()))); }

fn instalar(dir: PathBuf, tx: Tx) {
    let run = |tx: &Tx| -> Result<(), String> {
        // Sin payload embebido, el instalador es el propio Grifo.exe
        // renombrado a setup: se copia a sí mismo como Grifo.exe.
        let propio;
        let payload: &[u8] = if PAYLOAD.is_empty() {
            propio = std::fs::read(std::env::current_exe().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            &propio
        } else { PAYLOAD };
        paso(tx, 0.08, "Cerrando Grifo si está abierto…");
        #[cfg(windows)]
        { run_quiet("taskkill", &["/IM", "Grifo.exe", "/F"]); }
        std::thread::sleep(Duration::from_millis(450));
        paso(tx, 0.24, "Preparando la carpeta…");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let exe = dir.join("Grifo.exe");
        let old = dir.join("Grifo.exe.old");
        let _ = std::fs::remove_file(&old);
        if exe.exists() { let _ = std::fs::rename(&exe, &old); }
        paso(tx, 0.55, "Instalando Grifo…");
        // Escribir a temporal y renombrar: nunca queda un exe a medias.
        let tmp = dir.join("Grifo.exe.new");
        std::fs::write(&tmp, payload).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &exe).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&old);
        paso(tx, 0.78, "Creando accesos directos…");
        // Desinstalador = copia de este mismo instalador.
        if let Ok(me) = std::env::current_exe() { let _ = std::fs::copy(&me, dir.join("uninstall.exe")); }
        #[cfg(windows)]
        {
            let ps = format!(
                "$s=(New-Object -ComObject WScript.Shell);\
                 $d=[Environment]::GetFolderPath('Desktop');\
                 $l=$s.CreateShortcut(\"$d\\Grifo.lnk\");$l.TargetPath='{0}';$l.IconLocation='{0},0';$l.Save();\
                 $m=[Environment]::GetFolderPath('Programs');New-Item -ItemType Directory -Force \"$m\\Grifo\"|Out-Null;\
                 $l=$s.CreateShortcut(\"$m\\Grifo\\Grifo.lnk\");$l.TargetPath='{0}';$l.IconLocation='{0},0';$l.Save()",
                exe.display());
            run_quiet("powershell", &["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &ps]);
            paso(tx, 0.92, "Registrando la instalación…");
            let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo";
            for (name, val) in [("DisplayName", "Grifo".to_string()), ("InstallLocation", dir.display().to_string()),
                ("Publisher", "Kevin Vazquez".into()), ("DisplayVersion", VERSION.into()),
                ("DisplayIcon", exe.display().to_string()), ("UninstallString", dir.join("uninstall.exe").display().to_string())] {
                run_quiet("reg", &["add", key, "/v", name, "/t", "REG_SZ", "/d", &val, "/f"]);
            }
        }
        paso(tx, 1.0, "Instalado");
        Ok(())
    };
    if let Err(e) = run(&tx) { let _ = tx.send((0.0, String::new(), Err(e))); }
}

fn desinstalar(dir: PathBuf, tx: Tx) {
    paso(&tx, 0.2, "Cerrando Grifo…");
    #[cfg(windows)]
    { run_quiet("taskkill", &["/IM", "Grifo.exe", "/F"]); }
    std::thread::sleep(Duration::from_millis(400));
    paso(&tx, 0.6, "Quitando Grifo…");
    let _ = std::fs::remove_file(dir.join("Grifo.exe"));
    #[cfg(windows)]
    {
        let ps = "$d=[Environment]::GetFolderPath('Desktop');Remove-Item \"$d\\Grifo.lnk\" -Force -ErrorAction SilentlyContinue;\
                  $m=[Environment]::GetFolderPath('Programs');Remove-Item \"$m\\Grifo\" -Recurse -Force -ErrorAction SilentlyContinue";
        run_quiet("powershell", &["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", ps]);
        run_quiet("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo", "/f"]);
        run_quiet("reg", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Grifo", "/f"]);
        // Borrarse a sí mismo al salir (uninstall.exe vive en la carpeta).
        if let Ok(me) = std::env::current_exe() {
            let cmd = format!("timeout /t 2 /nobreak >nul & del /q \"{}\" & rmdir \"{}\"", me.display(), dir.display());
            let mut c = std::process::Command::new("cmd"); c.args(["/C", &cmd]); quiet(&mut c); let _ = c.spawn();
        }
    }
    paso(&tx, 1.0, "Desinstalado");
}

impl Setup {
    fn arrancar(&mut self) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let dir = self.dir.clone();
        if self.estado == Estado::Desinstalar {
            self.estado = Estado::Desinstalando;
            std::thread::spawn(move || desinstalar(dir, tx));
        } else {
            self.estado = Estado::Instalando;
            std::thread::spawn(move || instalar(dir, tx));
        }
    }
}


impl Setup {
    fn pintar(&mut self, ctx: &egui::Context) {
        self.frames += 1;
        if self.frames == 1 { th::install_fonts(ctx); ctx.request_repaint(); return; }
        if let Some(rx) = &self.rx {
            while let Ok((p, s, r)) = rx.try_recv() {
                match r {
                    Ok(()) => { self.objetivo = p; if !s.is_empty() { self.detalle = s; } }
                    Err(e) => { self.estado = Estado::Error; self.error = e; }
                }
            }
        }
        // Progreso suavizado: la barra se mueve fluida, sin saltos.
        let antes = self.progreso;
        self.progreso += (self.objetivo - self.progreso) * 0.12;
        if (self.objetivo - self.progreso).abs() < 0.002 { self.progreso = self.objetivo; }
        if self.estado == Estado::Instalando && self.progreso >= 0.999 { self.estado = Estado::Hecho; }
        if self.estado == Estado::Desinstalando && self.progreso >= 0.999 { self.estado = Estado::Desinstalado; }
        if self.progreso != antes || matches!(self.estado, Estado::Instalando | Estado::Desinstalando) {
            ctx.request_repaint_after(Duration::from_millis(16));
        }

        if self.logo.is_none() {
            if let Some((w, h, rgba)) = decode_logo() {
                self.logo = Some(ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba), egui::TextureOptions::LINEAR));
            }
        }

        // Mismo sistema visual que el programa: marco chrome, cabecera de
        // 48 px y hoja (sheet) con su radio, tokens y tipografía de theme.
        // Nada de tarjeta redonda dentro de marco cuadrado ni halos enormes.
        let tk = t();
        egui::CentralPanel::default().frame(egui::Frame::none().fill(tk.chrome)).show(ctx, |ui| {
            let full = ui.max_rect();
            let p = ui.painter().clone();
            // Cabecera como la del programa: logo pequeño + nombre, caption a la derecha.
            let bar = Rect::from_min_size(full.min, vec2(full.width(), th::HEADER_H));
            let drag = ui.interact(bar, egui::Id::new("drag"), Sense::click_and_drag());
            if drag.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
            if let Some(l) = &self.logo {
                let lr = Rect::from_min_size(pos2(bar.left() + sp(3.0), bar.center().y - 12.0), Vec2::splat(24.0));
                p.image(l.id(), lr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            p.text(pos2(bar.left() + sp(3.0) + 24.0 + sp(2.5), bar.center().y - 7.0), Align2::LEFT_CENTER, "Grifo", th::semi(th::SM), tk.foreground);
            p.text(pos2(bar.left() + sp(3.0) + 24.0 + sp(2.5), bar.center().y + 8.0), Align2::LEFT_CENTER, "Control de tráfico", th::font(th::XXS), tk.muted_fg);
            // Puntos de ventana como los del programa (amarillo minimizar, rojo cerrar).
            let group = Rect::from_min_max(pos2(bar.right() - sp(1.5) - 34.0 * 2.0, bar.top()), pos2(bar.right(), bar.bottom()));
            let group_hover = ui.rect_contains_pointer(group);
            for (i, own) in [Color32::from_rgb(0xfe, 0xbc, 0x2e), Color32::from_rgb(0xff, 0x5f, 0x57)].iter().enumerate() {
                let r = Rect::from_center_size(pos2(bar.right() - sp(1.5) - 17.0 - (1 - i) as f32 * 34.0, bar.center().y), vec2(34.0, 34.0));
                let resp = ui.interact(r, egui::Id::new(("win", i)), Sense::click());
                let c = r.center();
                p.circle_filled(c, 6.5, *own);
                if resp.is_pointer_button_down_on() { p.circle_filled(c, 6.5, alpha(Color32::BLACK, 0.15)); }
                if group_hover {
                    let st = Stroke::new(1.2_f32, alpha(Color32::BLACK, 0.65));
                    if i == 0 { p.line_segment([pos2(c.x - 3.2, c.y), pos2(c.x + 3.2, c.y)], st); }
                    else {
                        p.line_segment([pos2(c.x - 3.0, c.y - 3.0), pos2(c.x + 3.0, c.y + 3.0)], st);
                        p.line_segment([pos2(c.x + 3.0, c.y - 3.0), pos2(c.x - 3.0, c.y + 3.0)], st);
                    }
                }
                if resp.clicked() {
                    if i == 0 { ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
                    else { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                }
            }
            // Hoja igual que la del programa.
            let sheet = Rect::from_min_max(pos2(full.left(), full.top() + th::HEADER_H), full.max);
            let rounding = egui::Rounding { nw: th::RADIUS_SHEET, ne: 0.0, sw: 0.0, se: 0.0 };
            p.rect(sheet, rounding, tk.background, Stroke::new(1.0_f32, tk.border));
            let cx = sheet.center().x;
            // Logo grande con transparencia real, sin cuadrado ni círculos.
            if let Some(l) = &self.logo {
                let lr = Rect::from_center_size(pos2(cx, sheet.top() + 92.0), Vec2::splat(88.0));
                p.image(l.id(), lr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            let (titulo, subtitulo) = match self.estado {
                Estado::Listo => ("Instalar Grifo", "Control de tráfico por aplicación".to_string()),
                Estado::Instalando => ("Instalando Grifo", "Control de tráfico por aplicación".into()),
                Estado::Hecho => ("Grifo está listo", "Ya quedó instalado en tu equipo".into()),
                Estado::Error => ("No se pudo instalar", self.error.clone()),
                Estado::Desinstalar => ("Desinstalar Grifo", "Se quita el programa; tus ajustes se conservan".into()),
                Estado::Desinstalando => ("Desinstalando Grifo", "Un momento…".into()),
                Estado::Desinstalado => ("Grifo desinstalado", "Gracias por probarlo".into()),
            };
            p.text(pos2(cx, sheet.top() + 168.0), Align2::CENTER_CENTER, titulo, th::semi(th::TITLE), tk.foreground);
            p.text(pos2(cx, sheet.top() + 194.0), Align2::CENTER_CENTER, subtitulo, th::font(th::SM), tk.muted_fg);

            // Progreso fino azul agua, como las barras del programa.
            let bar2 = Rect::from_min_max(pos2(sheet.left() + sp(10.0), sheet.top() + 240.0), pos2(sheet.right() - sp(10.0), sheet.top() + 246.0));
            p.rect_filled(bar2, th::PILL, tk.muted);
            if self.progreso > 0.003 {
                let w = (bar2.width() * self.progreso).max(6.0);
                p.rect_filled(Rect::from_min_max(bar2.min, pos2(bar2.left() + w, bar2.bottom())), th::PILL, tk.primary);
            }
            let detalle = match self.estado {
                Estado::Listo => format!("Se instalará en {}", self.dir.display()),
                Estado::Hecho => format!("Instalado en {}", self.dir.display()),
                Estado::Desinstalar => format!("Instalado en {}", self.dir.display()),
                _ => self.detalle.clone(),
            };
            p.text(pos2(bar2.left(), bar2.bottom() + 18.0), Align2::LEFT_CENTER, detalle, th::font(th::XS), tk.muted_fg);
            p.text(pos2(bar2.right(), bar2.bottom() + 18.0), Align2::RIGHT_CENTER, format!("{} %", (self.progreso * 100.0).round() as i32), th::semi(th::XS), tk.foreground);

            // Botón primario del programa (kit::button): radio, color y hover iguales.
            let btn = Rect::from_min_max(pos2(sheet.left() + sp(10.0), sheet.top() + 300.0), pos2(sheet.right() - sp(10.0), sheet.top() + 300.0 + th::CONTROL_H + 6.0));
            let activo = matches!(self.estado, Estado::Listo | Estado::Hecho | Estado::Error | Estado::Desinstalar | Estado::Desinstalado);
            let resp = ui.interact(btn, egui::Id::new("btn"), if activo { Sense::click() } else { Sense::hover() });
            let hover = resp.hovered() && activo;
            p.rect_filled(btn, th::RADIUS, tk.primary);
            if hover { p.rect_filled(btn, th::RADIUS, alpha(Color32::WHITE, 0.08)); }
            if !activo { p.rect_filled(btn, th::RADIUS, alpha(tk.background, 0.35)); }
            let etiqueta = match self.estado {
                Estado::Listo => "Instalar Grifo",
                Estado::Instalando => "Instalando…",
                Estado::Hecho => "Abrir Grifo",
                Estado::Error => "Reintentar",
                Estado::Desinstalar => "Desinstalar",
                Estado::Desinstalando => "Desinstalando…",
                Estado::Desinstalado => "Cerrar",
            };
            p.text(btn.center(), Align2::CENTER_CENTER, etiqueta, th::semi(th::SM), tk.primary_fg);
            if resp.clicked() && activo && !self.preview {
                match self.estado {
                    Estado::Listo | Estado::Error | Estado::Desinstalar => { self.progreso = 0.0; self.objetivo = 0.0; self.arrancar(); }
                    Estado::Hecho => {
                        let mut c = std::process::Command::new(self.dir.join("Grifo.exe")); quiet(&mut c); let _ = c.spawn();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Estado::Desinstalado => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    _ => {}
                }
            }
            p.text(pos2(cx, sheet.bottom() - sp(6.0)), Align2::CENTER_CENTER,
                format!("Versión {VERSION} · Gratis · Sin telemetría"), th::font(th::XS), tk.faint);
        });

        // Captura real del render para auditoría (solo con --shot).
        if let Some(path) = &self.shot {
            if self.frames == 30 && !self.shot_done {
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            }
            let img = ctx.input(|i| i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()), _ => None,
            }));
            if let Some(img) = img {
                let (w, h) = (img.width() as u32, img.height() as u32);
                let rgba: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                if let Some(buf) = image::RgbaImage::from_raw(w, h, rgba) { let _ = buf.save(path); }
                self.shot_done = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(Duration::from_millis(50));
            if self.frames > 600 { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
        }
        let _ = Instant::now();
    }
}

impl eframe::App for Setup {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { t().chrome.to_normalized_gamma_f32() }
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) { self.pintar(ctx); }
}

pub fn should_run() -> bool {
    let args: Vec<String> = std::env::args().collect();
    let name = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default();
    name.contains("setup") || name.contains("uninstall")
        || args.iter().any(|a| matches!(a.as_str(), "--install" | "--uninstall") || a.starts_with("--preview=") || a.starts_with("--shot="))
}

pub fn run() -> eframe::Result {
    let args: Vec<String> = std::env::args().collect();
    let exe_name = std::env::current_exe().ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())).unwrap_or_default();
    let desinstalar_mode = args.iter().any(|a| a == "--uninstall") || exe_name.contains("uninstall");
    let dir = install_dir();
    if args.iter().any(|a| a == "/S" || a == "--silent") {
        let (tx, rx) = channel();
        if desinstalar_mode { desinstalar(dir, tx); } else { instalar(dir, tx); }
        let mut ok = true;
        while let Ok((_, _, r)) = rx.try_recv() { if r.is_err() { ok = false; } }
        std::process::exit(if ok { 0 } else { 1 });
    }
    let preview = args.iter().find_map(|a| a.strip_prefix("--preview=").map(|s| s.to_string()));
    let shot = args.iter().find_map(|a| a.strip_prefix("--shot=").map(PathBuf::from));
    let (estado, progreso, detalle) = match preview.as_deref() {
        Some("installing") => (Estado::Instalando, 0.64, "Instalando Grifo…".to_string()),
        Some("done") => (Estado::Hecho, 1.0, "Instalado".to_string()),
        _ if desinstalar_mode => (Estado::Desinstalar, 0.0, String::new()),
        _ => (Estado::Listo, 0.0, String::new()),
    };
    let app = Setup { estado, progreso, objetivo: progreso, detalle, error: String::new(), rx: None,
        logo: None, preview: preview.is_some(), shot, frames: 0, shot_done: false, dir };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([440.0, 500.0]).with_resizable(false).with_decorations(false)
            .with_title("Grifo")
            .with_icon(decode_logo().map(|(w, h, rgba)| std::sync::Arc::new(egui::IconData { rgba, width: w, height: h })).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("Grifo", options, Box::new(|_cc| Ok(Box::new(app))))
}

// Render sin GPU de los tres estados (auditoría visual):
// GRIFO_SHOTS=<dir> cargo test --bin grifo-setup render_setup -- --ignored
#[cfg(test)]
mod render_setup {
    use super::*;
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
    fn raster(prims: &[ClippedPrimitive], texs: &HashMap<TextureId, Tex>, w: usize, h: usize, bg: Color32) -> Vec<[f32; 4]> {
        let mut img = vec![[bg.r() as f32, bg.g() as f32, bg.b() as f32, 255.0]; w * h];
        for p in prims {
            let Primitive::Mesh(m) = &p.primitive else { continue };
            let Some(t) = texs.get(&m.texture_id) else { continue };
            let c = p.clip_rect;
            let (cx0, cy0, cx1, cy1) = ((c.min.x).max(0.0) as i32, (c.min.y).max(0.0) as i32, (c.max.x.ceil() as i32).min(w as i32), (c.max.y.ceil() as i32).min(h as i32));
            for tri in m.indices.chunks(3) {
                let v = [&m.vertices[tri[0] as usize], &m.vertices[tri[1] as usize], &m.vertices[tri[2] as usize]];
                let pts: Vec<(f32, f32)> = v.iter().map(|v| (v.pos.x, v.pos.y)).collect();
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
    #[test]
    #[ignore]
    fn render_setup() {
        let dir = std::env::var("GRIFO_SHOTS").unwrap_or_else(|_| "/tmp".into());
        for (name, estado, progreso, detalle) in [
            ("instalador-ready", Estado::Listo, 0.0f32, String::new()),
            ("instalador-installing", Estado::Instalando, 0.64, "Instalando Grifo…".to_string()),
            ("instalador-done", Estado::Hecho, 1.0, "Instalado".to_string()),
        ] {
            let mut app = Setup { estado, progreso, objetivo: progreso, detalle, error: String::new(), rx: None,
                logo: None, preview: true, shot: None, frames: 0, shot_done: false,
                dir: PathBuf::from(r"C:\Users\Kevin\AppData\Local\Grifo") };
            let ctx = egui::Context::default();
            let mut texs = HashMap::new();
            let mut last = None;
            for _ in 0..4 {
                let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(440.0, 500.0))), ..Default::default() };
                let out = ctx.run(input, |ctx| app.pintar(ctx));
                apply(&mut texs, &out.textures_delta);
                last = Some(out);
            }
            let out = last.unwrap();
            let prims = ctx.tessellate(out.shapes, 1.0);
            let img = raster(&prims, &texs, 440, 500, t().chrome);
            let mut buf = image::RgbaImage::new(440, 500);
            for (i, px) in img.iter().enumerate() { buf.put_pixel((i % 440) as u32, (i / 440) as u32, image::Rgba([px[0].min(255.0) as u8, px[1].min(255.0) as u8, px[2].min(255.0) as u8, 255])); }
            buf.save(format!("{dir}/{name}.png")).unwrap();
        }
    }
}
