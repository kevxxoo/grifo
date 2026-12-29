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

pub const PAGES: [(&str, Icon, &str, &str); 11] = [
    ("Apariencia", Icon::Palette, "Aspecto", "Tema, acento, animaciones y unidades"),
    ("General", Icon::Monitor, "Funcionamiento", "Inicio con Windows, bandeja y actualizaciones"),
    ("Widget", Icon::AppWindow, "Funcionamiento", "Isla flotante: tamaño, opacidad y total"),
    ("Servicio", Icon::Power, "Funcionamiento", "Limitador, bloqueador y prioridades"),
    ("Bloqueador", Icon::Ban, "Funcionamiento", "Qué hacer con las apps nuevas"),
    ("Estadísticas", Icon::Chart, "Funcionamiento", "Qué se guarda y durante cuánto tiempo"),
    ("Datos", Icon::Database, "Datos", "Dónde vive la configuración y cómo copiarla"),
    ("Acerca de", Icon::Info, "Grifo", "Versión, licencias y créditos"),
    ("Actualizaciones", Icon::Download, "Grifo", "Versión instalada, novedades y descargas"),
    ("Donar", Icon::Heart, "Grifo", "Apoya el proyecto con USDT"),
    ("Ayuda y errores", Icon::Info, "Grifo", "Reporta errores y sugiere mejoras en GitHub"),
];
pub const UPDATES: usize = 8;
pub const HELP: usize = 10;
/// Índice de búsqueda: (sección, ajuste, palabras extra).
const INDEX: [(usize, &str, &str); 34] = [
    (0, "Idioma", "language idioma español english chino 中文"), (0, "Tema", "claro oscuro sistema modo"), (0, "Color de acento", "color rosa azul windows"), (0, "Animaciones", "movimiento rapidas"),
    (0, "Densidad de las listas", "compacta filas"), (0, "Unidades de velocidad", "kbps mbps kb/s"),
    (1, "Abrir Grifo al iniciar Windows", "arranque inicio registro"), (1, "Empezar oculto en la bandeja", "minimizado"), (1, "Cerrar a la bandeja", "bandeja tray icono"),
    (1, "Velocidad en el icono de la bandeja", "tooltip"), (1, "Comprobar actualizaciones al abrir", "version"),
    (2, "Widget", "widget mini flotante siempre encima smooth isla"), (2, "Tamaño del widget", "pequeno mediano grande tamano"), (2, "Opacidad", "transparencia opacidad cristal"), (2, "Total de la isla", "sesion hoy fecha consumo"),
    (1, "Icono en la bandeja", "bandeja reloj tray"), (2, "Fecha del total", "desde fecha"),
    (3, "Limitador", "qos subida bajada driver windivert"), (3, "Bloqueador", "firewall"), (3, "Prioridades", "dscp"), (3, "Abrir como administrador", "admin permisos uac"),
    (4, "Modo para apps nuevas", "preguntar denegar permitir ask"), (4, "Apps de Windows", "sistema excluir"),
    (5, "Guardar estadísticas", "consumo"), (5, "Guardar historial", "conexiones csv"), (5, "Días que se conservan", "borrar antiguos"), (5, "Avisos de cuota", "notificacion"),
    (6, "Carpeta de datos", "json configuracion"), (6, "Exportar configuración", "copia respaldo"), (7, "Licencias", "mit glint windivert lgpl driver"), (8, "Buscar actualizaciones", "version nueva"),
    (10, "Reportar un error", "bug fallo github issue"), (10, "Sugerir una mejora", "idea sugerencia github"), (10, "Ver errores y mejoras", "github issues lista"),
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
            nui.painter().text(pos2(r.left() + sp(2.0) + 16.0 + sp(2.5), r.center().y), Align2::LEFT_CENTER, crate::i18n::tr(name), if chosen { th::semi(th::SM) } else { th::font(th::SM) }, tk.foreground);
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
                2 => self.s_widget(ui, &mut s),
                3 => self.s_servicio(ui, &mut s),
                4 => self.s_bloqueador(ui, &mut s),
                5 => self.s_estadisticas(ui, &mut s),
                6 => self.s_datos(ui),
                7 => self.s_acerca(ui),
                9 => donate_card(ui),
                10 => self.s_ayuda(ui),
                _ => self.s_actualizaciones(ui, &mut s),
            }
            if s != self.settings { core().update_settings(s); }
        });
    }

    fn s_apariencia(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let tk = t();
        kit::section(ui, "Idioma", |rows| {
            rows.row("Idioma", "Cambia al instante y se guarda para la próxima vez", |ui| {
                kit::segmented(ui, &mut s.lang, &crate::i18n::LANG_NAMES);
            });
        });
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
                        ui.painter().text(pos2(rect.center().x, rect.bottom() - 9.0), Align2::CENTER_CENTER, crate::i18n::tr(name), if s.theme == i { th::semi(th::XS + 1.0) } else { th::font(th::XS + 1.0) }, tk.foreground);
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
                    if resp.on_hover_text(crate::i18n::tr(th::ACCENTS[i].0)).clicked() { s.accent = i; }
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
            rows.switch_row("Icono en la bandeja", "Junto al reloj; clic para abrir y clic derecho para el menú", &mut s.tray_on);
            rows.switch_row("Cerrar a la bandeja", "La X oculta la ventana; Grifo sigue midiendo y aplicando reglas", &mut s.close_to_tray);
            rows.switch_row("Velocidad en el icono de la bandeja", "Al pasar el ratón se ve la bajada, la subida y el total", &mut s.tray_speed);
            rows.note("Clic en el icono para abrir Grifo; clic derecho para mostrar u ocultar la isla, pausar motores o salir del todo.");
        });
        kit::section(ui, "Actualizaciones", |rows| { rows.switch_row("Comprobar actualizaciones al abrir", "Consulta las versiones publicadas en GitHub", &mut s.check_updates); });
    }

    fn s_widget(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        // Vista previa en vivo de la isla con el tema y opciones actuales.
        kit::section(ui, "Widget", |rows| {
            rows.full(|ui| {
                let style = crate::widget::IslandStyle::from_settings(s);
                let pill = crate::widget::island_pill_size(style.scale, 1.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), pill.y + 28.0), Sense::hover());
                let bg = if style.light { Color32::from_rgb(214, 228, 244) } else { Color32::from_rgb(12, 26, 46) };
                ui.painter().rect_filled(rect, th::RADIUS_LG, bg);
                let clip = ui.painter().with_clip_rect(rect);
                for i in 0..3 {
                    clip.circle_filled(pos2(rect.right() - 70.0 - i as f32 * 60.0, rect.top() + 20.0 + i as f32 * 18.0),
                        62.0 - i as f32 * 14.0, Color32::from_rgba_unmultiplied(20, 130, 190, if style.light { 36 } else { 30 }));
                }
                // Vista previa con los MISMOS datos en vivo que la isla y
                // Actividad (nada de cifras de ejemplo que no coinciden).
                let (label, total, has) = crate::core::core().widget_totals();
                let d = crate::widget::IslandData { rx_bps: self.snap.rx_bps, tx_bps: self.snap.tx_bps, units: s.units,
                    total_label: label, total, total_has_data: has };
                let prect = Rect::from_center_size(rect.center(), pill);
                crate::widget::paint_island_styled(ui.painter(), prect, &d, 1.0, self.logo.as_ref(), style);
            });
            rows.switch_row("Widget", "Isla flotante de cristal con la bajada y la subida en vivo, sin abrir Grifo", &mut s.widget_on);
            rows.row("Tamaño del widget", "Desliza y escoge el tamaño que quieras, de 50 % a 160 %; aplica al instante", |ui| {
                ui.horizontal(|ui| {
                    let mut pct = crate::widget::widget_scale_pct(s) as i32;
                    if ui.add(egui::Slider::new(&mut pct, 50..=160).show_value(false)).changed() {
                        s.widget_scale = pct.clamp(50, 160) as u32;
                    }
                    kit::label(ui, format!("{} %", crate::widget::widget_scale_pct(s)), th::SM, t().foreground);
                });
            });
            rows.row("Opacidad", "Cuánto se transparenta el cristal", |ui| {
                ui.horizontal(|ui| {
                    let mut op = s.widget_opacity as i32;
                    if ui.add(egui::Slider::new(&mut op, 40..=100).show_value(false)).changed() {
                        s.widget_opacity = op.clamp(40, 100) as u32;
                    }
                    kit::label(ui, format!("{} %", s.widget_opacity), th::SM, t().foreground);
                });
            });
            rows.switch_row("Cristal translúcido", "Deja ver lo que hay detrás de la isla; apagado, sólido", &mut s.widget_glass);
            rows.switch_row("Siempre encima", "La isla flota sobre las demás ventanas", &mut s.widget_top);
        });
        kit::section(ui, "Total de la isla", |rows| {
            rows.row("Total de la isla", "Lo que se ve al pasar el ratón por encima de la isla", |ui| {
                kit::segmented(ui, &mut s.widget_total, &["Esta sesión", "Hoy", "Desde una fecha"]);
            });
            if s.widget_total == 2 {
                rows.row("Fecha del total", "Formato AAAA-MM-DD; suma los días guardados desde esa fecha", |ui| {
                    kit::field(ui, &mut s.widget_since, "2026-12-01", 130.0, None);
                });
            }
            rows.note("Arrástrala a cualquier parte de la pantalla: recuerda su posición. Doble clic abre Grifo; clic izquierdo o derecho abre el menú con «Cerrar isla». Si apagas el widget, lo vuelves a encender aquí o desde el icono de la bandeja. El cristal sigue el tema claro u oscuro de Grifo.");
        });
    }

    fn s_servicio(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let tk = t();
        kit::section(ui, "Motores", |rows| {
            rows.switch_row("Limitador", "Subida con QoS de Windows y bajada con el driver incluido (WinDivert)", &mut s.limiter_on);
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
                        kit::label(ui, "© Kevin Vazquez · github.com/kxxqva/grifo", th::XS, tk.muted_fg);
                    });
                });
            });
            rows.row("Código fuente", "github.com/kxxqva/grifo", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/kxxqva/grifo"); } });
        });
        kit::section(ui, "Licencias", |rows| {
            rows.note("El diseño (paleta clara y oscura, escala de espacios, radios, alturas de fila, sombras, tiempos y curvas de animación, estructura de ajustes, paleta de comandos y menús) está portado de Glint, de Shadi Sadi (shadijhade), bajo licencia MIT.");
            rows.row("Glint", "github.com/shadijhade/glint · MIT", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/shadijhade/glint"); } });
            rows.full(|ui| {
                ui.add(egui::Label::new(egui::RichText::new(GLINT_MIT).size(th::XXS + 0.5).color(tk.muted_fg).family(egui::FontFamily::Monospace)).wrap());
            });
            rows.note("El límite de bajada usa WinDivert 2.2.2, driver firmado de terceros incluido junto a Grifo (WinDivert.dll + WinDivert64.sys), bajo licencia LGPLv3. Solo captura cuando hay un límite de bajada activo y Grifo corre como administrador. Con VPN de adaptador virtual (WireGuard, Lightway sin Turbo, OpenVPN…) frena dentro del túnel, por aplicación, sin frenar el resto de la VPN; si tu VPN no crea adaptador virtual (ej. Lightway Turbo), el diagnóstico en ~/.grifo/driver-vpn.log dice si los flujos casan. La licencia completa va en LICENSE-WinDivert.txt junto al programa.");
            rows.row("WinDivert", "reqrypt.org/windivert · LGPLv3", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://reqrypt.org/windivert.html"); } });
            rows.note("Interfaz hecha con egui/eframe (MIT/Apache-2.0). Fuente Segoe UI de Windows, leída del sistema (no se incluye).");
            rows.note("La pastilla de la isla flotante conserva su acabado de cristal (tinte translúcido neutro con brillo y borde de luz, técnica de Muelle, github.com/crafter-station/Muelle, MIT): es una ventana nativa con transparencia real por píxel, sin desenfoque del fondo, y su muelle sigue el enfoque de Smooth (github.com/fursonek/smooth, GPL-3.0; sus crates motion/shapes/compose son MIT/Apache-2.0, sin copiar su código). La ventana principal es Glint opaco de siempre. Grifo sigue MIT.");
            rows.row("Muelle", "github.com/crafter-station/Muelle · MIT", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/crafter-station/Muelle"); } });
            rows.row("Smooth", "github.com/fursonek/smooth · GPL-3.0 (motion/shapes/compose MIT/Apache-2.0)", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/fursonek/smooth"); } });
        });
        donate_card(ui);
    }


    fn s_ayuda(&mut self, ui: &mut Ui) {
        let ver = VERSION;
        let bug = format!("https://github.com/kxxqva/grifo/issues/new?template=error.yml&title=%5BError%5D%20&version={ver}");
        let idea = "https://github.com/kxxqva/grifo/issues/new?template=mejora.yml&title=%5BMejora%5D%20".to_string();
        kit::section(ui, "GitHub", |rows| {
            rows.note("Se abre GitHub en tu navegador. Grifo no envía nada por ti: tú escribes el reporte y tú decides si lo publicas. Sin telemetría.");
            rows.row("Reportar un error", "Plantilla lista con tu versión de Grifo", |ui| { if kit::button(ui, Btn::Primary, Some(Icon::Warning), "Reportar").clicked() { system::open_url(&bug); } });
            rows.row("Sugerir una mejora", "Una idea para que Grifo sea mejor", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::Plus), "Sugerir").clicked() { system::open_url(&idea); } });
            rows.row("Ver errores y mejoras", "Lo que la gente ya reportó en GitHub", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::List), "Ver").clicked() { system::open_url("https://github.com/kxxqva/grifo/issues"); } });
        });
        kit::section(ui, "Antes de reportar", |rows| {
            rows.note("Cuenta qué pasó, qué esperabas y los pasos para repetirlo. Una captura de pantalla ayuda muchísimo. No pegues contraseñas ni datos personales.");
            rows.row("Tu versión", &format!("Grifo {ver}"), |_| {});
        });
    }

    fn s_actualizaciones(&mut self, ui: &mut Ui, s: &mut store::Settings) {
        let tk = t();
        let checking = self.update_rx.is_some();
        let mut check = false;
        let mut actualizar = false;
        let mut ensayar = false;
        let mut cancelar = false;
        let mut solo_instalador = false;
        let newer = self.update_url.is_some();
        let rel = self.update_release.clone();
        let estado = self.upd_state.clone();
        let ocupado = estado.busy();
        let idx = ui.painter().add(egui::Shape::Noop);
        let resp = kit::card_frame().inner_margin(egui::Margin::same(sp(5.0))).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                if let Some(l) = &self.logo { ui.add(egui::Image::new(l).fit_to_exact_size(Vec2::splat(56.0))); }
                ui.add_space(sp(2.0));
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = sp(1.0);
                    kit::semi(ui, if newer { "Hay una versión nueva de Grifo" } else { "Grifo está al día" }, 18.0, tk.foreground);
                    ui.horizontal(|ui| {
                        kit::badge(ui, &format!("Instalada {VERSION}"), tk.muted_fg);
                        if let Some(r) = &rel {
                            if newer { kit::badge(ui, &format!("v{}", r.version), tk.primary); }
                        }
                    });
                    kit::label(ui, &self.update_text, th::XS, tk.muted_fg);
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if matches!(estado, crate::updater::UpdState::Downloading { .. }) {
                        if kit::button(ui, Btn::Secondary, None, "Cancelar").clicked() { cancelar = true; }
                        ui.add_enabled_ui(false, |ui| {
                            let _ = kit::button(ui, Btn::Primary, Some(Icon::Download), "Descargando…");
                        });
                    } else if newer {
                        ui.add_enabled_ui(!ocupado, |ui| {
                            if kit::button(ui, Btn::Primary, Some(Icon::Download), "Actualizar ahora").clicked() { actualizar = true; }
                        });
                    }
                    ui.add_enabled_ui(!checking && !ocupado, |ui| {
                        if kit::button(ui, Btn::Secondary, Some(Icon::Refresh), if checking { "Comprobando…" } else { "Comprobar ahora" }).clicked() { check = true; }
                    });
                });
            });
            // Estado de la actualización dentro del programa: progreso,
            // verificación, instalación o error con reintento. Nada de
            // navegador: descarga, verifica sha256 e instala encima.
            if estado != crate::updater::UpdState::Idle {
                ui.add_space(sp(3.0));
                if let crate::updater::UpdState::Downloading { done, total } = estado {
                    let frac = if total > 0 { done as f32 / total as f32 } else { 0.0 };
                    kit::progress(ui, frac, tk.primary);
                    ui.add_space(sp(1.5));
                }
                let color = if matches!(estado, crate::updater::UpdState::Error(_)) { tk.destructive } else { tk.muted_fg };
                ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr_dyn(&estado.texto())).size(th::XS).color(color)).wrap().selectable(false));
                if matches!(estado, crate::updater::UpdState::Error(_)) && rel.is_some() {
                    ui.add_space(sp(2.0));
                    ui.horizontal(|ui| {
                        if kit::button(ui, Btn::Primary, Some(Icon::Refresh), "Reintentar").clicked() { actualizar = true; }
                        if kit::button(ui, Btn::Secondary, Some(Icon::Download), "Descargar instalador aquí").clicked() { solo_instalador = true; }
                    });
                }
            }
        });
        let shapes: Vec<egui::Shape> = th::raised().iter().map(|sh| egui::Shape::Rect(sh.as_shape(resp.response.rect, egui::Rounding::same(th::RADIUS_LG)))).collect();
        ui.painter().set(idx, egui::Shape::Vec(shapes));
        ui.add_space(sp(3.0));
        kit::section(ui, &format!("Novedades de {VERSION}"), |rows| {
            for n in CHANGELOG { rows.row(n.0, n.1, |_| {}); }
        });
        kit::section(ui, "", |rows| {
            rows.switch_row("Comprobar al abrir", "Consulta las versiones publicadas en GitHub", &mut s.check_updates);
            rows.row("Actualizar dentro de Grifo", "Descarga, verifica la firma sha256 e instala encima conservando ajustes y reglas; sin navegador", |_| {});
            // Ensayo: instala encima la última publicada aunque sea igual
            // o anterior, para ver el ciclo completo sin esperar a la
            // siguiente versión. Doble toque para no hacerlo sin querer.
            if let Some(r) = &rel {
                let etiqueta = if self.upd_confirm_ensayo {
                    format!("Pulsa otra vez: instalar v{} encima", r.version)
                } else { "Ensayar actualización".to_string() };
                rows.row("Ensayar actualización",
                    &format!("Descarga la v{} publicada y la instala encima reabriendo Grifo, para probar el ciclo entero", r.version),
                    |ui| {
                        ui.add_enabled_ui(!ocupado, |ui| {
                            if kit::button(ui, Btn::Secondary, Some(Icon::Refresh), &etiqueta).clicked() { ensayar = true; }
                        });
                    });
            }
            rows.row("Todas las versiones", "github.com/kxxqva/grifo/releases", |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Abrir").clicked() { system::open_url("https://github.com/kxxqva/grifo/releases"); } });
        });
        if check { self.upd_confirm_ensayo = false; self.start_update_check(); }
        if cancelar { self.cancel_update_download(); }
        if actualizar { self.upd_confirm_ensayo = false; self.start_update_download(false, false); }
        if solo_instalador { self.start_update_download(false, true); }
        if ensayar {
            if self.upd_confirm_ensayo {
                self.upd_confirm_ensayo = false;
                self.start_update_download(true, false);
            } else {
                self.upd_confirm_ensayo = true;
            }
        }
        let _ = backend::UPDATE_REPO;
    }
}

const GLINT_MIT: &str = "MIT License

Copyright (c) 2025-2026 Shadi Sadi

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the \"Software\"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.";

const CHANGELOG: [(&str, &str); 9] = [
    ("Visual Glint", "La ventana principal vuelve al Glint plano de siempre; la isla píldora queda tal cual"),
    ("Isla flotante y bandeja", "Pastilla de cristal siempre encima, movible a cualquier parte, con total al pasar el ratón; icono junto al reloj con velocidades y total"),
    ("Idiomas", "Español, English y 中文 en Ajustes › Apariencia, al instante"),
    ("Actualizar dentro de Grifo", "Botón Actualizar ahora: descarga, verifica sha256 e instala encima sin navegador"),
    ("Límite de bajada real", "Driver incluido en el instalador; frena por aplicación también con VPN puesta"),
    ("Borde de ventana", "Línea fina alrededor para no perderse sobre fondos parecidos"),
    ("Actividad como NetLimiter", "Árbol de conexiones, límites de bajada y subida, totales y menú completo"),
    ("Iconos reales de cada programa", "Se leen del .exe; si no tiene, un icono de aplicación, nunca una letra"),
    ("Donar", "Tarjeta con la dirección, botón Copiar y código QR"),
];

const DONATE_ADDR: &str = "0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073";
/// Tarjeta de donación: red, dirección en un campo, botón Copiar y QR dibujado con vectores.
pub fn donate_card(ui: &mut Ui) {
    let tk = t();
    ui.add_space(sp(2.0));
    ui.horizontal(|ui| { ui.set_min_height(sp(7.0)); kit::semi(ui, "Donar", th::SM, tk.foreground); });
    ui.add_space(sp(1.0));
    kit::card_frame().inner_margin(egui::Margin::same(sp(5.0))).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_top(|ui| {
            // QR
            let qr = qrcodegen::QrCode::encode_text(DONATE_ADDR, qrcodegen::QrCodeEcc::Medium).ok();
            let side = 132.0;
            let (r, _) = ui.allocate_exact_size(Vec2::splat(side), Sense::hover());
            ui.painter().rect_filled(r, th::RADIUS_LG, Color32::WHITE);
            if let Some(q) = qr {
                let n = q.size();
                let m = (side - 16.0) / n as f32;
                for y in 0..n { for x in 0..n { if q.get_module(x, y) {
                    ui.painter().rect_filled(Rect::from_min_size(pos2(r.left() + 8.0 + x as f32 * m, r.top() + 8.0 + y as f32 * m), Vec2::splat(m + 0.3)), 0.0, Color32::BLACK);
                } } }
            }
            ui.add_space(sp(4.0));
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = sp(1.5);
                ui.horizontal(|ui| { icons::icon(ui, Icon::Heart, 18.0, tk.primary); kit::semi(ui, "Apoya Grifo", 16.0, tk.foreground); });
                kit::wrap_muted(ui, "Grifo es gratis y de código abierto. Si te sirve, puedes donar USDT. Envía solo por la red indicada.");
                ui.horizontal(|ui| { kit::badge(ui, "USDT", tk.success); kit::badge(ui, "BEP20 · BNB Smart Chain", tk.warning); });
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 120.0).max(200.0);
                    egui::Frame::none().fill(tk.field).stroke(Stroke::new(1.0_f32, tk.input)).rounding(th::r(th::RADIUS_FIELD)).inner_margin(egui::Margin::symmetric(sp(3.0), sp(2.0))).show(ui, |ui| {
                        ui.set_width(w);
                        ui.add(egui::Label::new(egui::RichText::new(DONATE_ADDR).size(th::SM - 0.5).family(egui::FontFamily::Monospace).color(tk.foreground)).truncate());
                    });
                    if kit::button(ui, Btn::Primary, Some(Icon::Copy), "Copiar").clicked() { ui.ctx().copy_text(DONATE_ADDR.into()); core().notify("Dirección copiada al portapapeles.", false); }
                });
                kit::label(ui, "Escanea el QR con tu billetera o copia la dirección.", th::XS, tk.faint);
            });
        });
    });
    ui.add_space(sp(3.0));
}
