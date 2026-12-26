//! Ajustes con la estructura de la ventana de ajustes de Glint (settings/frame.rs): lista de secciones
//! a la izquierda con buscador y grupos, cabecera de página de 22 px y tarjetas con filas.
use crate::backend::{self, VERSION};
use crate::core::core;
use crate::icons::{self, Icon};
use crate::kit::{self, Btn};
use crate::store::{self};
use crate::system;
use crate::theme::{self as th, sp, t};
use crate::{ConfirmAct, Dialog, Grifo};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui, Vec2};

pub const PAGES: [(&str, Icon, &str, &str); 8] = [
    ("Apariencia", Icon::Palette, "Aspecto", "Tema, color de acento, animaciones, densidad y unidades"),
    ("General", Icon::Monitor, "Funcionamiento", "Inicio con Windows, bandeja y actualizaciones"),
    ("Servicio", Icon::Power, "Funcionamiento", "Limitador, bloqueador y prioridades"),
    ("Bloqueador", Icon::Ban, "Funcionamiento", "Qué hacer con las apps nuevas"),
    ("Estadísticas", Icon::Chart, "Funcionamiento", "Qué se guarda y durante cuánto tiempo"),
    ("Datos", Icon::Database, "Datos", "Dónde vive la configuración y cómo copiarla"),
    ("Acerca de", Icon::Info, "Grifo", "Versión, licencias y créditos"),
    ("Actualizaciones", Icon::Download, "Grifo", "Comprobar si hay una versión nueva"),
];
pub const UPDATES: usize = 7;
/// Índice de búsqueda: (sección, ajuste, palabras extra).
const INDEX: [(usize, &str, &str); 24] = [
    (0, "Tema", "claro oscuro sistema modo"), (0, "Color de acento", "color rosa azul windows"), (0, "Animaciones", "movimiento rapidas"),
    (0, "Densidad de las listas", "compacta filas"), (0, "Unidades de velocidad", "kbps mbps kb/s"),
    (1, "Abrir Grifo al iniciar Windows", "arranque inicio registro"), (1, "Empezar oculto en la bandeja", "minimizado"), (1, "Cerrar a la bandeja", "bandeja tray icono"),
    (1, "Velocidad en el icono de la bandeja", "tooltip"), (1, "Comprobar actualizaciones al abrir", "version"),
    (2, "Limitador", "qos subida"), (2, "Bloqueador", "firewall"), (2, "Prioridades", "dscp"), (2, "Abrir como administrador", "admin permisos uac"),
    (3, "Modo para apps nuevas", "preguntar denegar permitir ask"), (3, "Apps de Windows", "sistema excluir"),
    (4, "Guardar estadísticas", "consumo"), (4, "Guardar historial", "conexiones csv"), (4, "Días que se conservan", "borrar antiguos"), (4, "Avisos de cuota", "notificacion"),
    (5, "Carpeta de datos", "json configuracion"), (5, "Exportar configuración", "copia respaldo"), (6, "Licencias", "mit glint"), (7, "Buscar actualizaciones", "version nueva"),
];

impl Grifo {
    pub fn page_ajustes(&mut self, ui: &mut Ui) {
        let tk = t();
        let full = ui.max_rect();
        // Panel de secciones (lado izquierdo, fondo de cromo como en Glint)
        let nav = Rect::from_min_size(full.min, vec2(th::SETTINGS_NAV_W, full.height()));
        ui.painter().rect(nav, th::RADIUS_XL, tk.chrome, Stroke::new(1.0_f32, tk.border));
        let mut nui = ui.new_child(egui::UiBuilder::new().max_rect(nav.shrink2(vec2(sp(2.5), sp(3.0)))).layout(egui::Layout::top_down(egui::Align::Min)));
        nui.spacing_mut().item_spacing.y = 1.0;
        nui.horizontal(|ui| { ui.add_space(sp(2.0)); kit::semi(ui, "Ajustes", th::SM, tk.foreground); });
        nui.add_space(sp(2.0));
        kit::field(&mut nui, &mut self.settings_search, "Buscar en ajustes", nav.width() - sp(5.0), Some(Icon::Search));
        let mut group = "";
        for (i, (name, ic, g, _)) in PAGES.iter().enumerate() {
            if *g != group {
                group = g;
                nui.add_space(sp(3.0));
                nui.horizontal(|ui| { ui.add_space(sp(2.0)); kit::label(ui, *g, th::XS, tk.muted_fg); });
                nui.add_space(sp(1.0));
            }
            let chosen = self.settings_page == i && self.settings_search.is_empty();
            let (r, resp) = nui.allocate_exact_size(vec2(nui.available_width(), th::NAV_ROW), Sense::click());
            kit::hover_fill(&nui, &resp, resp.id, th::RADIUS, if chosen { tk.current } else { Color32::TRANSPARENT });
            icons::paint(nui.painter(), Rect::from_center_size(pos2(r.left() + sp(2.0) + 8.0, r.center().y), Vec2::splat(16.0)), *ic, if chosen { tk.primary } else { tk.muted_fg });
            nui.painter().text(pos2(r.left() + sp(2.0) + 16.0 + sp(2.5), r.center().y), Align2::LEFT_CENTER, *name, if chosen { th::semi(th::SM) } else { th::font(th::SM) }, tk.foreground);
            if i == UPDATES && self.update_url.is_some() { nui.painter().circle_filled(pos2(r.right() - sp(3.0), r.center().y), 4.0, tk.primary); }
            if resp.clicked() { self.settings_page = i; self.settings_search.clear(); }
        }
        // Página
        let page = Rect::from_min_max(pos2(nav.right() + sp(6.0), full.top()), full.max);
        let mut pui = ui.new_child(egui::UiBuilder::new().max_rect(page).layout(egui::Layout::top_down(egui::Align::Min)));
        let q = self.settings_search.trim().to_lowercase();
        if !q.is_empty() {
            let found: Vec<&(usize, &str, &str)> = INDEX.iter().filter(|(_, l, k)| l.to_lowercase().contains(&q) || k.contains(&q)).collect();
            kit::page_header(&mut pui, "Buscar en ajustes", &if found.is_empty() { "Nada encontrado".to_string() } else { format!("{} ajustes encontrados", found.len()) }, |_| {});
            if found.is_empty() { kit::empty_state(&mut pui, Icon::Search, &format!("Ningún ajuste coincide con «{}»", self.settings_search), "Prueba con otra palabra: tema, bandeja, cuota…", None); return; }
            let mut go = None;
            kit::section(&mut pui, "", |rows| { for (p, l, _) in &found { rows.row(l, PAGES[*p].0, |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Ir").clicked() { go = Some(*p); } }); } });
            if let Some(p) = go { self.settings_page = p; self.settings_search.clear(); }
            return;
        }
        let (name, _, _, about) = PAGES[self.settings_page.min(PAGES.len() - 1)];
        kit::page_header(&mut pui, name, about, |_| {});
        egui::ScrollArea::vertical().id_salt(("settings", self.settings_page)).auto_shrink([false, false]).show(&mut pui, |ui| {
            ui.set_max_width(760.0f32.min(ui.available_width()));
            let mut s = self.settings.clone();
            match self.settings_page {
                0 => self.s_apariencia(ui, &mut s),
                1 => self.s_general(ui, &mut s),
                2 => self.s_servicio(ui, &mut s),
                3 => self.s_bloqueador(ui, &mut s),
                4 => self.s_estadisticas(ui, &mut s),
                5 => self.s_datos(ui),
                6 => self.s_acerca(ui),
                _ => self.s_actualizaciones(ui, &mut s),
            }
            if s != self.settings { core().update_settings(s); }
        });
    }

    fn s_apariencia(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let tk = t();
        kit::section(ui, "Tema", |rows| {
            rows.full(|ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = sp(3.0);
                    for (i, name) in ["Claro", "Oscuro", "Sistema"].iter().enumerate() {
                        let (rect, resp) = ui.allocate_exact_size(vec2(152.0, 112.0), Sense::click());
                        if resp.clicked() { s.theme = i; }
                        let (l, d) = (th::light_tokens(), th::dark_tokens());
                        let paint_half = |clip: Rect, k: &th::Tokens| {
                            let p = ui.painter().with_clip_rect(clip);
                            let win = Rect::from_min_max(rect.min + vec2(0.0, 0.0), rect.max - vec2(0.0, 22.0));
                            p.rect_filled(win, th::RADIUS_LG, k.chrome);
                            let sheet = Rect::from_min_max(win.min + vec2(38.0, 12.0), win.max - vec2(0.0, 0.0));
                            p.rect_filled(sheet, egui::Rounding { nw: 6.0, ..Default::default() }, k.background);
                            for j in 0..3 { p.rect_filled(Rect::from_min_size(pos2(win.left() + 8.0, win.top() + 16.0 + j as f32 * 13.0), vec2(22.0, 5.0)), 2.5, if j == 0 { k.primary } else { k.muted_fg.gamma_multiply(0.5) }); }
                            for j in 0..4 { p.rect_filled(Rect::from_min_size(pos2(sheet.left() + 10.0, sheet.top() + 10.0 + j as f32 * 14.0), vec2(sheet.width() - 22.0 - (j % 2) as f32 * 24.0, 5.0)), 2.5, k.muted_fg.gamma_multiply(0.45)); }
                        };
                        match i { 0 => paint_half(rect, &l), 1 => paint_half(rect, &d), _ => { paint_half(Rect::from_min_max(rect.min, pos2(rect.center().x, rect.max.y)), &l); paint_half(Rect::from_min_max(pos2(rect.center().x, rect.min.y), rect.max), &d); } }
                        let win = Rect::from_min_max(rect.min, rect.max - vec2(0.0, 22.0));
                        ui.painter().rect_stroke(win, th::RADIUS_LG, Stroke::new(if s.theme == i { 2.0_f32 } else { 1.0 }, if s.theme == i { tk.primary } else { tk.border }));
                        if resp.hovered() && s.theme != i { ui.painter().rect_stroke(win, th::RADIUS_LG, Stroke::new(1.0_f32, tk.input)); }
                        ui.painter().text(pos2(rect.center().x, rect.bottom() - 9.0), Align2::CENTER_CENTER, *name, if s.theme == i { th::semi(th::XS + 1.0) } else { th::font(th::XS + 1.0) }, tk.foreground);
                    }
                });
            });
        });
        kit::section(ui, "", |rows| {
            rows.row("Color de acento", th::ACCENTS[s.accent.min(th::ACCENTS.len() - 1)].0, |ui| {
                for i in (0..th::ACCENTS.len()).rev() {
                    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::click());
                    let prev = th::accent_index();
                    th::set_accent(i);
                    let c = th::t().primary;
                    th::set_accent(prev);
                    ui.painter().circle_filled(rect.center(), 10.0, c);
                    if i == 6 { icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(11.0)), Icon::Monitor, Color32::WHITE); }
                    if s.accent == i { ui.painter().circle_stroke(rect.center(), 12.5, Stroke::new(2.0_f32, tk.foreground)); }
                    if resp.on_hover_text(th::ACCENTS[i].0).clicked() { s.accent = i; }
                }
            });
            rows.row("Animaciones", "Los tiempos de Glint: entrar 70 ms, salir 160 ms", |ui| { kit::segmented(ui, &mut s.motion, &["Normales", "Rápidas", "Sin animación"]); });
            rows.row("Densidad de las listas", "Filas de 32 o 28 px", |ui| { let mut d = s.compact as usize; if kit::segmented(ui, &mut d, &["Cómoda", "Compacta"]) { s.compact = d == 1; } });
            rows.row("Unidades de velocidad", "", |ui| { kit::segmented(ui, &mut s.units, &["Auto", "KB/s", "MB/s", "kbps", "Mbps"]); });
        });
        if !th::has_semibold() && cfg!(windows) { kit::wrap_muted(ui, "No encontré Segoe UI Semibold en este Windows; uso la fuente normal para los títulos."); }
    }

    fn s_general(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let mut autostart = s.autostart;
        kit::section(ui, "Inicio", |rows| {
            rows.switch_row("Abrir Grifo al iniciar Windows", "Se añade a HKCU\\…\\Run de tu usuario (sin administrador)", &mut autostart);
            rows.switch_row("Empezar oculto en la bandeja", "Al arrancar con Windows, solo aparece el icono", &mut s.start_hidden);
        });
        if autostart != s.autostart {
            if system::set_autostart(autostart) { s.autostart = autostart; self.autostart_real = Some(autostart); }
            else { core().notify("No pude cambiar el inicio con Windows.", true); }
        }
        kit::section(ui, "Bandeja", |rows| {
            rows.switch_row("Cerrar a la bandeja", "La X oculta la ventana; Grifo sigue midiendo y aplicando reglas", &mut s.close_to_tray);
            rows.switch_row("Velocidad en el icono de la bandeja", "Al pasar el ratón se ve la bajada y la subida", &mut s.tray_speed);
            rows.note("Clic en el icono para abrir Grifo; clic derecho para pausar motores o salir del todo.");
        });
        kit::section(ui, "Actualizaciones", |rows| { rows.switch_row("Comprobar actualizaciones al abrir", "Consulta las versiones publicadas en GitHub", &mut s.check_updates); });
    }

    fn s_servicio(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let tk = t();
        kit::section(ui, "Motores", |rows| {
            rows.switch_row("Limitador", "Límites de subida con QoS de Windows", &mut s.limiter_on);
            rows.switch_row("Bloqueador", "Bloqueos en el firewall de Windows", &mut s.blocker_on);
            rows.switch_row("Prioridades", "Marcas DSCP por app", &mut s.prio_on);
        });
        let admin = self.snap.admin;
        kit::section(ui, "Permisos", |rows| {
            rows.row(if admin { "Grifo funciona como administrador" } else { "Grifo no es administrador" }, if admin { "Mide por app con ETW y aplica las reglas." } else { "Sin eso no hay medición por app ni reglas aplicadas." }, |ui| {
                if !admin && kit::button(ui, Btn::Primary, Some(Icon::Shield), "Abrir como administrador").clicked() { system::relaunch_as_admin(); }
                if admin { kit::badge(ui, "Activo", tk.success); }
            });
            rows.row("Volver a aplicar las reglas", "Limpia lo que Grifo dejó en Windows y aplica de nuevo", |ui| {
                if kit::button(ui, Btn::Secondary, Some(Icon::Refresh), "Reaplicar").clicked() {
                    let mut c = core();
                    let s2 = c.settings.clone();
                    let mut off = s2.clone(); off.limiter_on = false; off.blocker_on = false; off.prio_on = false;
                    c.update_settings(off); c.update_settings(s2);
                    c.notify("Reglas reaplicadas.", false);
                }
            });
        });
    }

    fn s_bloqueador(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        kit::section(ui, "", |rows| {
            rows.row("Modo para apps nuevas", ["Permitir y anotar", "Bloquear hasta que decidas", "Bloquear siempre"][s.blocker_mode.min(2)], |ui| { kit::segmented(ui, &mut s.blocker_mode, &["Permitir", "Preguntar", "Denegar"]); });
            rows.switch_row("No tocar las apps de Windows", "C:\\Windows y Defender quedan siempre permitidas", &mut s.exempt_system);
            rows.row("Lista de apps", &format!("{} conocidas", self.known.len()), |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir Bloqueador").clicked() { self.go(crate::Page::Bloqueador); } });
        });
    }

    fn s_estadisticas(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        kit::section(ui, "", |rows| {
            rows.switch_row("Guardar estadísticas", "Consumo por hora y por app en un JSON por día", &mut s.stats_on);
            rows.switch_row("Guardar historial", "Cada conexión nueva en un CSV por día", &mut s.history_on);
            rows.row("Días que se conservan", "Lo más viejo se borra solo", |ui| {
                let opts = [7u32, 30, 90, 365];
                let mut i = opts.iter().position(|d| *d == s.history_days).unwrap_or(1);
                if kit::segmented(ui, &mut i, &["7", "30", "90", "365"]) { s.history_days = opts[i]; }
            });
            rows.switch_row("Avisos de cuota", "Notificación en la bandeja al llegar a un tope", &mut s.notify_quota);
        });
        let mut clear = false;
        kit::section(ui, "", |rows| {
            rows.row("Abrir la carpeta de estadísticas", "", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::Folder), "Abrir").clicked() { system::open_folder(&store::data_dir().join("stats")); } });
            rows.row("Borrar estadísticas e historial", "No toca reglas ni ajustes", |ui| { if kit::button(ui, Btn::Danger, Some(Icon::Trash), "Borrar").clicked() { clear = true; } });
        });
        if clear { self.dialog = Some(Dialog::Confirm("Borrar datos".into(), "Se borran todas las estadísticas e historial guardados en este equipo.".into(), ConfirmAct::ClearStats)); }
    }

    fn s_datos(&mut self, ui: &mut Ui) {
        let dir = store::data_dir();
        kit::section(ui, "", |rows| {
            rows.row("Carpeta de datos", &dir.to_string_lossy(), |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::Folder), "Abrir").clicked() { system::open_folder(&dir); } });
            rows.note("settings.json (ajustes) · rules.json (reglas) · quotas.json (cuotas) · known.json (apps del bloqueador) · stats\\ y history\\ (por día).");
            rows.row("Exportar configuración", "Ajustes, reglas, cuotas y filtros en un solo archivo", |ui| {
                if kit::button(ui, Btn::Secondary, Some(Icon::Download), "Exportar").clicked() {
                    let c = core();
                    let v = serde_json::json!({"version": VERSION, "settings": c.settings, "rules": c.rules, "quotas": c.quotas});
                    let n = store::now();
                    let p = dir.join(format!("grifo-config-{}.json", n.day_key()));
                    let ok = std::fs::write(&p, serde_json::to_string_pretty(&v).unwrap_or_default()).is_ok();
                    drop(c);
                    if ok { core().notify(format!("Exportado a {}", p.to_string_lossy()), false); system::reveal(&p.to_string_lossy()); }
                }
            });
            rows.note("Para restaurar en otro equipo, copia rules.json, quotas.json y settings.json en su carpeta .grifo antes de abrir Grifo.");
        });
    }

    fn s_acerca(&mut self, ui: &mut Ui) {
        let tk = t();
        kit::section(ui, "", |rows| {
            rows.full(|ui| {
                ui.horizontal(|ui| {
                    if let Some(l) = &self.logo { ui.add(egui::Image::new(l).fit_to_exact_size(Vec2::splat(48.0))); }
                    ui.vertical(|ui| {
                        kit::semi(ui, format!("Grifo {VERSION}"), 18.0, tk.foreground);
                        kit::label(ui, "Control de ancho de banda por aplicación para Windows. Gratis y de código abierto (MIT).", th::XS, tk.muted_fg);
                        kit::label(ui, "© Kevin Vazquez · github.com/kevxxoo/grifo", th::XS, tk.muted_fg);
                    });
                });
            });
            rows.row("Código fuente", "github.com/kevxxoo/grifo", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/kevxxoo/grifo"); } });
        });
        kit::section(ui, "Licencias", |rows| {
            rows.note("El diseño (paleta clara y oscura, escala de espacios, radios, alturas de fila, sombras, tiempos y curvas de animación, estructura de ajustes, paleta de comandos y menús) está portado de Glint, de Shadi Sadi (shadijhade), bajo licencia MIT.");
            rows.row("Glint", "github.com/shadijhade/glint · MIT", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/shadijhade/glint"); } });
            rows.full(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(GLINT_MIT).size(th::XXS + 0.5).color(tk.muted_fg).family(egui::FontFamily::Monospace)).wrap());
            });
            rows.note("Interfaz hecha con egui/eframe (MIT/Apache-2.0). Fuente Segoe UI de Windows, leída del sistema (no se incluye).");
        });
        kit::section(ui, "Donar", |rows| {
            rows.note("Si Grifo te sirve, puedes apoyar el proyecto con USDT (red BEP20 / BNB Smart Chain):");
            rows.row("0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073", "", |ui| {
                if kit::button(ui, Btn::Secondary, Some(Icon::Copy), "Copiar").clicked() { ui.ctx().copy_text("0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073".into()); core().notify("Dirección copiada.", false); }
            });
        });
    }

    fn s_actualizaciones(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let tk = t();
        let checking = self.update_rx.is_some();
        let mut check = false;
        kit::section(ui, "", |rows| {
            rows.row(&format!("Versión instalada: {VERSION}"), &self.update_text, |ui| {
                ui.add_enabled_ui(!checking, |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::Refresh), if checking { "Comprobando…" } else { "Comprobar ahora" }).clicked() { check = true; } });
            });
            if let Some(u) = self.update_url.clone() {
                rows.row("Hay una versión nueva", "Descarga el instalador o el portable desde GitHub", |ui| { if kit::button(ui, Btn::Primary, Some(Icon::Download), "Descargar").clicked() { system::open_url(&u); } });
            }
            rows.switch_row("Comprobar al abrir", "", &mut s.check_updates);
        });
        if check { self.start_update_check(); }
        let _ = (tk, backend::UPDATE_REPO);
    }
}

const GLINT_MIT: &str = "MIT License

Copyright (c) 2025-2026 Shadi Sadi

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";
