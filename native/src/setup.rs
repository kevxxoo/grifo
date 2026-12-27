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
    started: Instant,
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
    // Logo original tal cual: baldosa de app con la G de agua y su llave,
    // color y presencia reales. Antes se procesaba el fondo blanco a
    // transparente y quedaba lavado/pálido en la PC de Kevin.
    let img = image::load_from_memory(LOGO_PNG).ok()?.to_rgba8();
    let img = image::imageops::resize(&img, 320, 320, image::imageops::FilterType::Lanczos3);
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
fn run_quiet_ok(program: &str, args: &[&str]) -> bool {
    let mut c = std::process::Command::new(program);
    c.args(args);
    quiet(&mut c);
    c.output().map(|o| o.status.success()).unwrap_or(false)
}
fn reg_query_has(key: &str, value: &str) -> bool {
    let mut c = std::process::Command::new("reg");
    c.args(["query", key, "/v", value]);
    quiet(&mut c);
    c.output().map(|o| o.status.success()).unwrap_or(false)
}


/// Abre Grifo como administrador (un solo UAC). Grifo.exe lleva manifiesto
/// requireAdministrator: lanzarlo con CreateProcess normal desde este
/// instalador (sin elevar) falla con ERROR_ELEVATION_REQUIRED (740) y el
/// botón «Abrir Grifo» no hacía nada. La vía correcta es ShellExecuteExW
/// con el verbo «runas». Devuelve Err con mensaje claro si el usuario
/// cancela el UAC o Windows no puede abrirlo; nunca falla en silencio.
fn abrir_grifo_como_admin(exe: &std::path::Path) -> Result<(), String> {
    if !exe.exists() { return Err("No se encontró Grifo.exe en la carpeta.".into()); }
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::{CloseHandle, GetLastError};
        use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
        let w = |t: &str| -> Vec<u16> { t.encode_utf16().chain([0]).collect() };
        let (verb, file) = (w("runas"), w(&exe.to_string_lossy()));
        let dir = w(&exe.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default());
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpDirectory = dir.as_ptr();
        info.nShow = 1; // SW_SHOWNORMAL
        if ShellExecuteExW(&mut info) != 0 {
            // Confirmar que el proceso arrancó de verdad antes de cerrar.
            if !info.hProcess.is_null() { CloseHandle(info.hProcess); return Ok(()); }
            return Err("No se confirmó el arranque. Ábrelo desde el acceso directo.".into());
        }
        match GetLastError() {
            1223 => Err("Cancelaste el permiso. Pulsa Abrir y acepta el aviso.".into()),
            740 => Err("Sin aviso de Windows. Clic derecho → Ejecutar como admin.".into()),
            e => Err(format!("Windows no pudo abrir Grifo (error {e}).")),
        }
    }
    #[cfg(not(windows))]
    { let _ = exe; Ok(()) }
}

type Tx = std::sync::mpsc::Sender<(f32, String, Result<(), String>)>;
fn paso(tx: &Tx, p: f32, s: &str) { let _ = tx.send((p, s.to_string(), Ok(()))); }

fn instalar(dir: PathBuf, tx: Tx) {
    let run = |tx: &Tx| -> Result<(), String> {
        // El instalador lleva Grifo.exe embebido (GRIFO_PAYLOAD). Sin payload
        // es un binario mal compilado: error claro, nunca instalarse a sí
        // mismo como Grifo.exe (eso dejaba el instalador haciendo de app).
        if PAYLOAD.is_empty() {
            return Err("Este instalador no lleva Grifo embebido. Descarga el instalador oficial de nuevo.".to_string());
        }
        let payload: &[u8] = PAYLOAD;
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
            // Si ya arrancaba con Windows, pasa a tarea elevada: en bandeja
            // como administrador sin UAC en cada inicio de sesión. Si no
            // arrancaba, no se activa nada nuevo.
            let run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
            if reg_query_has(run_key, "Grifo") || run_quiet_ok("schtasks", &["/Query", "/TN", "Grifo"]) {
                let tr = format!("\"{}\" --tray", exe.display());
                if run_quiet_ok("schtasks", &["/Create", "/TN", "Grifo", "/SC", "ONLOGON", "/RL", "HIGHEST", "/TR", &tr, "/F"]) {
                    run_quiet("reg", &["delete", run_key, "/v", "Grifo", "/f"]);
                }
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
        run_quiet("schtasks", &["/Delete", "/TN", "Grifo", "/F"]);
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
        // Entrada suave tipo Glint/Apple: fundido + subida corta.
        let entrada = th::enter((self.started.elapsed().as_secs_f32() / 0.45).min(1.0));
        if self.progreso != antes || entrada < 1.0 || matches!(self.estado, Estado::Instalando | Estado::Desinstalando) {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if self.logo.is_none() {
            if let Some((w, h, rgba)) = decode_logo() {
                self.logo = Some(ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba), egui::TextureOptions::LINEAR));
            }
        }

        let tk = t();
        egui::CentralPanel::default().frame(egui::Frame::none().fill(Color32::TRANSPARENT)).show(ctx, |ui| {
            ui.set_opacity(entrada);
            let full = ui.max_rect();
            let p = ui.painter().clone();
            // Ventana Mac: esquinas redondas reales, cristal chrome y borde.
            th::paint_window_background(&p, full, th::window_radius(ctx));
            // Cabecera como la del programa: logo, nombre y puntos de ventana.
            let bar = Rect::from_min_size(full.min, vec2(full.width(), th::HEADER_H));
            let drag = ui.interact(bar, egui::Id::new("drag"), Sense::click_and_drag());
            if drag.drag_started_by(egui::PointerButton::Primary) { ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag); }
            if let Some(l) = &self.logo {
                let lr = Rect::from_min_size(pos2(bar.left() + sp(3.5), bar.center().y - 12.0), Vec2::splat(24.0));
                p.image(l.id(), lr, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            p.text(pos2(bar.left() + sp(3.5) + 24.0 + sp(2.5), bar.center().y - 7.0), Align2::LEFT_CENTER, "Grifo", th::semi(th::SM), tk.foreground);
            p.text(pos2(bar.left() + sp(3.5) + 24.0 + sp(2.5), bar.center().y + 8.0), Align2::LEFT_CENTER, "Control de tráfico", th::font(th::XXS), tk.muted_fg);
            let group = Rect::from_min_max(pos2(bar.right() - sp(2.0) - 34.0 * 2.0, bar.top()), pos2(bar.right(), bar.bottom()));
            let group_hover = ui.rect_contains_pointer(group);
            for (i, own) in [Color32::from_rgb(0xfe, 0xbc, 0x2e), Color32::from_rgb(0xff, 0x5f, 0x57)].iter().enumerate() {
                let r = Rect::from_center_size(pos2(bar.right() - sp(2.0) - 17.0 - (1 - i) as f32 * 34.0, bar.center().y), vec2(34.0, 34.0));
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

            // Hoja interior con profundidad: sombra, borde y brillo superior.
            let sheet = Rect::from_min_max(pos2(full.left() + 10.0, full.top() + th::HEADER_H), pos2(full.right() - 10.0, full.bottom() - 10.0));
            th::paint_shadows(&p, sheet, 18.0, &th::floating());
            p.rect(sheet, 18.0, tk.background, Stroke::new(1.0_f32, tk.border));
            // Brillo superior degradado en franjas, sin línea dura.
            for i in 0..6 {
                let y0 = sheet.min.y + i as f32 * 9.0;
                let strip = Rect::from_min_max(pos2(sheet.min.x, y0), pos2(sheet.max.x, y0 + 9.0));
                let a = (if tk.dark { 0.030 } else { 0.36 }) * (1.0 - i as f32 / 6.0);
                p.rect_filled(strip, if i == 0 { egui::Rounding { nw: 18.0, ne: 18.0, sw: 0.0, se: 0.0 } } else { egui::Rounding::ZERO },
                    alpha(Color32::WHITE, a));
            }
            let cx = sheet.center().x;
            let dy = (1.0 - entrada) * 8.0;
            // Resplandor azul agua sutil tras el logo, recortado a la hoja.
            let clip = p.with_clip_rect(sheet);
            for i in 0..7 {
                let radius = 126.0 - i as f32 * 9.0;
                clip.circle_filled(pos2(cx, sheet.top() + 84.0 + dy), radius, alpha(tk.primary, 0.016));
            }

            // Logo grande: baldosa original con sombra, sin lavar.
            let logo_size = 116.0 * (0.96 + 0.04 * entrada);
            let logo_r = Rect::from_center_size(pos2(cx, sheet.top() + 84.0 + dy), Vec2::splat(logo_size));
            th::paint_shadows(&p, logo_r, 26.0, &th::floating());
            if let Some(l) = &self.logo {
                p.image(l.id(), logo_r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            p.rect(logo_r, 26.0, Color32::TRANSPARENT, Stroke::new(1.0_f32, alpha(Color32::WHITE, 0.20)));
            if self.estado == Estado::Instalando || self.estado == Estado::Desinstalando {
                // Arco girando alrededor del logo mientras trabaja.
                let base = self.frames as f32 * 0.09;
                let pts: Vec<egui::Pos2> = (0..=18).map(|i| {
                    let a = base + i as f32 / 18.0 * std::f32::consts::FRAC_PI_2;
                    pos2(cx + a.cos() * 68.0, sheet.top() + 84.0 + dy + a.sin() * 68.0)
                }).collect();
                p.add(egui::Shape::line(pts, Stroke::new(3.0_f32, alpha(tk.primary, 0.85))));
            }
            if self.estado == Estado::Hecho {
                let badge = pos2(logo_r.right() - 8.0, logo_r.bottom() - 8.0);
                p.circle_filled(badge, 15.0, tk.success);
                p.circle_stroke(badge, 15.0, Stroke::new(2.0_f32, tk.background));
                let st = Stroke::new(2.4_f32, Color32::WHITE);
                p.line_segment([pos2(badge.x - 6.0, badge.y), pos2(badge.x - 1.5, badge.y + 4.5)], st);
                p.line_segment([pos2(badge.x - 1.5, badge.y + 4.5), pos2(badge.x + 6.5, badge.y - 4.5)], st);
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
            let text_center = |y: f32, text: &str, font: egui::FontId, color: Color32, max_w: f32| {
                let g = p.layout(text.to_string(), font, color, max_w);
                p.galley(pos2(cx - g.size().x / 2.0, y - g.size().y / 2.0), g, color);
            };
            text_center(sheet.top() + 164.0 + dy, titulo, th::semi(26.0), tk.foreground, sheet.width() - 48.0);
            text_center(sheet.top() + 190.0 + dy, &subtitulo, th::font(13.5), tk.muted_fg, sheet.width() - 56.0);

            // Tres garantías en píldoras, medidas y centradas.
            if self.estado != Estado::Error {
                let labels: [&str; 3] = if matches!(self.estado, Estado::Desinstalar | Estado::Desinstalando | Estado::Desinstalado) {
                    ["Conserva ajustes", "Sin telemetría", "Un solo clic"]
                } else {
                    ["Instala encima", "Conserva ajustes", "Sin telemetría"]
                };
                let widths: Vec<f32> = labels.iter().map(|l| p.layout_no_wrap(l.to_string(), th::font(th::XS), tk.muted_fg).size().x + 30.0).collect();
                let total: f32 = widths.iter().sum::<f32>() + 16.0;
                let mut x = cx - total / 2.0;
                for (label, w) in labels.iter().zip(widths.iter()) {
                    let chip = Rect::from_min_size(pos2(x, sheet.top() + 208.0 + dy), vec2(*w, 26.0));
                    p.rect(chip, th::PILL, alpha(tk.muted, 0.75), Stroke::new(1.0_f32, tk.border));
                    p.circle_filled(pos2(chip.left() + 13.0, chip.center().y), 3.0, tk.primary);
                    p.text(pos2(chip.left() + 21.0, chip.center().y), Align2::LEFT_CENTER, *label, th::font(th::XS), tk.muted_fg);
                    x += w + 8.0;
                }
            }

            // Tarjeta de progreso con detalle, porcentaje y barra con brillo.
            let card = Rect::from_min_max(pos2(sheet.left() + 32.0, sheet.top() + 248.0 + dy),
                pos2(sheet.right() - 32.0, sheet.top() + 324.0 + dy));
            th::paint_shadows(&p, card, 16.0, &th::raised());
            p.rect(card, 16.0, tk.card, Stroke::new(1.0_f32, tk.border));
            let detalle = match self.estado {
                Estado::Listo => format!("Se instalará en {}", self.dir.display()),
                Estado::Hecho => if self.detalle.is_empty() || self.detalle == "Instalado" {
                    format!("Instalado en {}", self.dir.display())
                } else { self.detalle.clone() },
                Estado::Desinstalar => format!("Instalado en {}", self.dir.display()),
                Estado::Error => "Revisa el mensaje y vuelve a intentarlo".to_string(),
                _ => self.detalle.clone(),
            };
            let detalle = if detalle.chars().count() > 56 {
                format!("{}…", detalle.chars().take(55).collect::<String>())
            } else { detalle };
            p.text(pos2(card.left() + 16.0, card.top() + 22.0), Align2::LEFT_CENTER, detalle, th::font(th::XS), tk.muted_fg);
            p.text(pos2(card.right() - 16.0, card.top() + 22.0), Align2::RIGHT_CENTER,
                format!("{} %", (self.progreso * 100.0).round() as i32), th::semi(th::XS), tk.foreground);
            let track = Rect::from_min_max(pos2(card.left() + 16.0, card.top() + 44.0), pos2(card.right() - 16.0, card.top() + 51.0));
            p.rect_filled(track, th::PILL, tk.muted);
            if self.progreso > 0.003 {
                let w = (track.width() * self.progreso).max(7.0);
                let fill = Rect::from_min_max(track.min, pos2(track.left() + w, track.bottom()));
                p.circle_filled(pos2(fill.right(), fill.center().y), 7.0, alpha(tk.primary, 0.30));
                p.rect_filled(fill, th::PILL, tk.primary);
                let shine = Rect::from_min_max(fill.min, pos2(fill.max.x, fill.min.y + 3.0));
                p.rect_filled(shine, th::PILL, alpha(Color32::WHITE, 0.35));
                if matches!(self.estado, Estado::Instalando | Estado::Desinstalando) {
                    let sweep = (self.frames % 90) as f32 / 90.0;
                    let sx = fill.left() + sweep * fill.width();
                    let shimmer = Rect::from_min_max(pos2(sx - 18.0, fill.top()), pos2(sx + 18.0, fill.bottom()));
                    p.with_clip_rect(fill).rect_filled(shimmer, th::PILL, alpha(Color32::WHITE, 0.22));
                }
            }

            // Botón principal con sombra, brillo, hover y pressed.
            let btn = Rect::from_min_max(pos2(card.left(), sheet.top() + 340.0 + dy),
                pos2(card.right(), sheet.top() + 388.0 + dy));
            let activo = matches!(self.estado, Estado::Listo | Estado::Hecho | Estado::Error | Estado::Desinstalar | Estado::Desinstalado);
            let resp = ui.interact(btn, egui::Id::new("btn"), if activo { Sense::click() } else { Sense::hover() });
            let pressed = resp.is_pointer_button_down_on() && activo;
            if activo { th::paint_shadows(&p, btn, 14.0, &th::raised()); }
            p.rect(btn, 14.0, tk.primary, Stroke::new(1.0_f32, alpha(Color32::WHITE, 0.22)));
            for i in 0..5 {
                let y0 = btn.min.y + i as f32 * 5.0;
                let strip = Rect::from_min_max(pos2(btn.min.x, y0), pos2(btn.max.x, y0 + 5.0));
                p.rect_filled(strip, if i == 0 { egui::Rounding { nw: 14.0, ne: 14.0, sw: 0.0, se: 0.0 } } else { egui::Rounding::ZERO },
                    alpha(Color32::WHITE, 0.11 * (1.0 - i as f32 / 5.0)));
            }
            if resp.hovered() && activo && !pressed { p.rect_filled(btn, 14.0, alpha(Color32::WHITE, 0.08)); }
            if pressed { p.rect_filled(btn, 14.0, alpha(Color32::BLACK, 0.14)); }
            if !activo { p.rect_filled(btn, 14.0, alpha(tk.background, 0.38)); }
            let etiqueta = match self.estado {
                Estado::Listo => "Instalar Grifo",
                Estado::Instalando => "Instalando…",
                Estado::Hecho => "Abrir Grifo",
                Estado::Error => "Reintentar",
                Estado::Desinstalar => "Desinstalar",
                Estado::Desinstalando => "Desinstalando…",
                Estado::Desinstalado => "Cerrar",
            };
            p.text(pos2(btn.center().x, btn.center().y + if pressed { 1.0 } else { 0.0 }),
                Align2::CENTER_CENTER, etiqueta, th::semi(14.5), tk.primary_fg);
            if resp.clicked() && activo && !self.preview {
                match self.estado {
                    Estado::Listo | Estado::Error | Estado::Desinstalar => { self.progreso = 0.0; self.objetivo = 0.0; self.arrancar(); }
                    Estado::Hecho => {
                        // Como administrador con un solo UAC (verbo runas).
                        // Si se cancela, el instalador se queda y lo dice.
                        match abrir_grifo_como_admin(&self.dir.join("Grifo.exe")) {
                            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                            Err(e) => { self.detalle = e; }
                        }
                    }
                    Estado::Desinstalado => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                    _ => {}
                }
            }
            p.text(pos2(cx, sheet.bottom() - 24.0), Align2::CENTER_CENTER,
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
    }
}

impl eframe::App for Setup {
    fn clear_color(&self, _v: &egui::Visuals) -> [f32; 4] { [0.0, 0.0, 0.0, 0.0] }
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        th::apply_mac_corners(frame, ctx);
        self.pintar(ctx);
    }
}

pub fn should_run() -> bool {
    // El modo NO depende del nombre del archivo: el instalador es un binario
    // aparte (grifo-setup) que siempre corre setup::run(), y el portable
    // nunca entra en instalador aunque lo renombren a "setup". Aquí solo
    // cuentan los argumentos explícitos.
    let args: Vec<String> = std::env::args().collect();
    args.iter().any(|a| matches!(a.as_str(), "--install" | "--uninstall") || a.starts_with("--preview=") || a.starts_with("--shot="))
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
    let started = if preview.is_some() { Instant::now() - Duration::from_secs(2) } else { Instant::now() };
    let app = Setup { estado, progreso, objetivo: progreso, detalle, error: String::new(), rx: None,
        logo: None, preview: preview.is_some(), shot, frames: 0, shot_done: false, dir, started };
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
                dir: PathBuf::from(r"C:\Users\Kevin\AppData\Local\Grifo"),
                started: Instant::now() - Duration::from_secs(2) };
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
            let img = raster(&prims, &texs, 440, 500, Color32::from_rgb(23, 28, 38));
            let mut buf = image::RgbaImage::new(440, 500);
            for (i, px) in img.iter().enumerate() { buf.put_pixel((i % 440) as u32, (i / 440) as u32, image::Rgba([px[0].min(255.0) as u8, px[1].min(255.0) as u8, px[2].min(255.0) as u8, 255])); }
            buf.save(format!("{dir}/{name}.png")).unwrap();
        }
    }
}
