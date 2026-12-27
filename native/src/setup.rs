//! Instalador propio de Grifo (egui, misma visual que la app y que Glint).
//! Una sola pantalla: logo, progreso azul agua y un botón. Instala encima de
//! la versión anterior sin desinstalar y sin tocar ajustes ni reglas
//! (%USERPROFILE%\.grifo). El mismo binario sirve de desinstalador
//! (uninstall.exe / --uninstall) y acepta /S silencioso para actualizaciones.
//! Vista previa para auditoría visual: --preview=ready|installing|done
//! y captura real del render: --shot=<ruta.png> junto a --preview.
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Rounding, Sense, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const LOGO_PNG: &[u8] = include_bytes!("../../assets/logo-256.png");
/// Grifo.exe embebido por el workflow (GRIFO_PAYLOAD). Sin él (tests) va vacío.
const PAYLOAD: &[u8] = match option_env!("GRIFO_PAYLOAD") {
    Some(p) => include_bytes!(concat!(env!("GRIFO_PAYLOAD"))),
    None => &[],
};

// Paleta Glint/Grifo: cristal oscuro, azul agua. Nada verde.
const BG_TOP: Color32 = Color32::from_rgb(0x13, 0x18, 0x24);
const BG_BOT: Color32 = Color32::from_rgb(0x0B, 0x0E, 0x14);
const CARD: Color32 = Color32::from_rgb(0x16, 0x1C, 0x28);
const BORDER: Color32 = Color32::from_rgb(0x2A, 0x34, 0x47);
const TXT: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xFA);
const MUTED: Color32 = Color32::from_rgb(0x9A, 0xA7, 0xB8);
const FOOT: Color32 = Color32::from_rgb(0x67, 0x73, 0x84);
const ACCENT: Color32 = Color32::from_rgb(0x0E, 0xA5, 0xE9);
const ACCENT_HI: Color32 = Color32::from_rgb(0x38, 0xBD, 0xF8);
const ACCENT_LO: Color32 = Color32::from_rgb(0x02, 0x84, 0xC7);
const TRACK: Color32 = Color32::from_rgb(0x23, 0x2B, 0x3A);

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
            if let Ok(out) = std::process::Command::new("reg").args(["query", &key, "/v", "InstallLocation"]).output() {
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
    let img = image::load_from_memory(LOGO_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    Some((w, h, img.into_raw()))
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
        { let _ = std::process::Command::new("taskkill").args(["/IM", "Grifo.exe", "/F"]).output(); }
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
            let _ = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", &ps]).output();
            paso(tx, 0.92, "Registrando la instalación…");
            let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo";
            for (name, val) in [("DisplayName", "Grifo".to_string()), ("InstallLocation", dir.display().to_string()),
                ("Publisher", "Kevin Vazquez".into()), ("DisplayVersion", VERSION.into()),
                ("DisplayIcon", exe.display().to_string()), ("UninstallString", dir.join("uninstall.exe").display().to_string())] {
                let _ = std::process::Command::new("reg").args(["add", key, "/v", name, "/t", "REG_SZ", "/d", &val, "/f"]).output();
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
    { let _ = std::process::Command::new("taskkill").args(["/IM", "Grifo.exe", "/F"]).output(); }
    std::thread::sleep(Duration::from_millis(400));
    paso(&tx, 0.6, "Quitando Grifo…");
    let _ = std::fs::remove_file(dir.join("Grifo.exe"));
    #[cfg(windows)]
    {
        let ps = "$d=[Environment]::GetFolderPath('Desktop');Remove-Item \"$d\\Grifo.lnk\" -Force -ErrorAction SilentlyContinue;\
                  $m=[Environment]::GetFolderPath('Programs');Remove-Item \"$m\\Grifo\" -Recurse -Force -ErrorAction SilentlyContinue";
        let _ = std::process::Command::new("powershell").args(["-NoProfile", "-NonInteractive", "-Command", ps]).output();
        let _ = std::process::Command::new("reg").args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Grifo", "/f"]).output();
        let _ = std::process::Command::new("reg").args(["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "Grifo", "/f"]).output();
        // Borrarse a sí mismo al salir (uninstall.exe vive en la carpeta).
        if let Ok(me) = std::env::current_exe() {
            let cmd = format!("timeout /t 2 /nobreak >nul & del /q \"{}\" & rmdir \"{}\"", me.display(), dir.display());
            let _ = std::process::Command::new("cmd").args(["/C", &cmd]).spawn();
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

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0.0, 1.0)) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

impl eframe::App for Setup {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { BG_BOT.to_normalized_gamma_f32() }
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.frames += 1;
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

        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let full = ui.max_rect();
            let p = ui.painter().clone();
            // Fondo con degradado vertical + halo azul agua tras el logo.
            for i in 0..48 {
                let t = i as f32 / 47.0;
                let r = Rect::from_min_max(pos2(full.left(), full.top() + full.height() * t), pos2(full.right(), full.top() + full.height() * (t + 1.0 / 48.0) + 1.0));
                p.rect_filled(r, 0.0, lerp_color(BG_TOP, BG_BOT, t));
            }
            let card = full.shrink(10.0);
            p.rect(card, Rounding::same(18.0), CARD, Stroke::new(1.0_f32, BORDER));
            let cx = card.center().x;
            let halo_c = pos2(cx, card.top() + 118.0);
            for (rad, a) in [(120.0, 10u8), (92.0, 14), (66.0, 18)] {
                p.circle_filled(halo_c, rad, Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), a));
            }

            // Barra de título propia (oscura): arrastrar, minimizar, cerrar.
            let title_bar = Rect::from_min_max(card.min, pos2(card.right(), card.top() + 44.0));
            let drag = ui.interact(title_bar, egui::Id::new("drag"), Sense::drag());
            if drag.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
            p.text(pos2(card.left() + 18.0, card.top() + 22.0), Align2::LEFT_CENTER, format!("Grifo {VERSION}"), FontId::proportional(12.5), MUTED);
            for (i, glyph) in ["—", "✕"].iter().enumerate() {
                let r = Rect::from_center_size(pos2(card.right() - 24.0 - (1 - i) as f32 * 40.0, card.top() + 22.0), vec2(32.0, 28.0));
                let resp = ui.interact(r, egui::Id::new(("win", i)), Sense::click());
                if resp.hovered() { p.rect_filled(r, Rounding::same(8.0), Color32::from_rgb(0x24, 0x2E, 0x40)); }
                p.text(r.center(), Align2::CENTER_CENTER, *glyph, FontId::proportional(12.0), if resp.hovered() { TXT } else { MUTED });
                if resp.clicked() {
                    if i == 0 { ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true)); }
                    else { ctx.send_viewport_cmd(egui::ViewportCommand::Close); }
                }
            }

            // Logo con presencia.
            let logo_r = Rect::from_center_size(halo_c, Vec2::splat(104.0));
            if let Some(l) = &self.logo {
                p.image(l.id(), logo_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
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
            p.text(pos2(cx, card.top() + 208.0), Align2::CENTER_CENTER, titulo, FontId::proportional(29.0), TXT);
            p.text(pos2(cx, card.top() + 240.0), Align2::CENTER_CENTER, subtitulo, FontId::proportional(14.0), MUTED);

            // Progreso: pista redondeada, relleno azul agua con degradado.
            let bar = Rect::from_min_max(pos2(card.left() + 40.0, card.top() + 292.0), pos2(card.right() - 40.0, card.top() + 298.0));
            p.rect_filled(bar, Rounding::same(3.0), TRACK);
            if self.progreso > 0.003 {
                let w = (bar.width() * self.progreso).max(6.0);
                let fill = Rect::from_min_max(bar.min, pos2(bar.left() + w, bar.bottom()));
                let pasos = 24;
                for i in 0..pasos {
                    let t = i as f32 / pasos as f32;
                    let seg = Rect::from_min_max(pos2(fill.left() + fill.width() * t, fill.top()), pos2(fill.left() + fill.width() * (t + 1.0 / pasos as f32) + 1.0, fill.bottom()));
                    p.rect_filled(seg, Rounding::same(3.0), lerp_color(ACCENT_LO, ACCENT_HI, t));
                }
            }
            let detalle = match self.estado {
                Estado::Listo => format!("Se instalará en {}", self.dir.display()),
                Estado::Hecho => format!("Instalado en {}", self.dir.display()),
                Estado::Desinstalar => format!("Instalado en {}", self.dir.display()),
                _ => self.detalle.clone(),
            };
            p.text(pos2(bar.left(), bar.bottom() + 20.0), Align2::LEFT_CENTER, detalle, FontId::proportional(12.5), MUTED);
            p.text(pos2(bar.right(), bar.bottom() + 20.0), Align2::RIGHT_CENTER, format!("{} %", (self.progreso * 100.0).round() as i32), FontId::proportional(13.0), TXT);

            // Botón grande redondeado con hover y resplandor.
            let btn = Rect::from_min_max(pos2(card.left() + 40.0, card.top() + 372.0), pos2(card.right() - 40.0, card.top() + 428.0));
            let activo = matches!(self.estado, Estado::Listo | Estado::Hecho | Estado::Error | Estado::Desinstalar | Estado::Desinstalado);
            let resp = ui.interact(btn, egui::Id::new("btn"), if activo { Sense::click() } else { Sense::hover() });
            let hover = resp.hovered() && activo;
            for (grow, a) in [(10.0, 12u8), (6.0, 18), (3.0, 26)] {
                p.rect_filled(btn.expand(grow), Rounding::same(16.0), Color32::from_rgba_unmultiplied(ACCENT.r(), ACCENT.g(), ACCENT.b(), a));
            }
            let base = if hover { ACCENT_HI } else { ACCENT };
            let pasos = 24;
            for i in 0..pasos {
                let t = i as f32 / pasos as f32;
                let seg = Rect::from_min_max(pos2(btn.left() + btn.width() * t, btn.top()), pos2(btn.left() + btn.width() * (t + 1.0 / pasos as f32) + 1.0, btn.bottom()));
                // Recorte redondeado: solo las esquinas extremas llevan radio.
                let radio = if i == 0 || i == pasos - 1 { 14.0 } else { 0.0 };
                p.rect_filled(seg, Rounding::same(radio), lerp_color(base, ACCENT_LO, t * 0.55));
            }
            p.rect_stroke(btn, Rounding::same(14.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)));
            let etiqueta = match self.estado {
                Estado::Listo => "Instalar Grifo",
                Estado::Instalando => "Instalando…",
                Estado::Hecho => "Abrir Grifo",
                Estado::Error => "Reintentar",
                Estado::Desinstalar => "Desinstalar",
                Estado::Desinstalando => "Desinstalando…",
                Estado::Desinstalado => "Cerrar",
            };
            p.text(btn.center(), Align2::CENTER_CENTER, etiqueta, FontId::proportional(16.5), Color32::WHITE);
            if resp.clicked() && activo && !self.preview {
                match self.estado {
                    Estado::Listo | Estado::Error | Estado::Desinstalar => { self.progreso = 0.0; self.objetivo = 0.0; self.arrancar(); }
                    Estado::Hecho => {
                        let _ = std::process::Command::new(self.dir.join("Grifo.exe")).spawn();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Estado::Desinstalado => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    _ => {}
                }
            }

            p.text(pos2(cx, card.bottom() - 26.0), Align2::CENTER_CENTER,
                format!("Versión {VERSION} · Gratis · Sin telemetría"), FontId::proportional(12.0), FOOT);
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
            .with_inner_size([460.0, 540.0]).with_resizable(false).with_decorations(false)
            .with_title("Grifo")
            .with_icon(decode_logo().map(|(w, h, rgba)| std::sync::Arc::new(egui::IconData { rgba, width: w, height: h })).unwrap_or_default()),
        ..Default::default()
    };
    eframe::run_native("Grifo", options, Box::new(|_cc| Ok(Box::new(app))))
}
