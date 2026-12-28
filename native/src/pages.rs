//! Páginas de Grifo. Todas leen el estado del motor (`core`) copiado en `Grifo` y escriben a través de él.
use crate::backend::{self, fmt_bytes, fmt_speed, AppRow, Conn};
use crate::core::core;
use crate::icons::{self, Icon};
use crate::kit::{self, Btn};
use crate::store::{self, Filter, Quota, Rule};
use crate::theme::{self as th, alpha, sp, t};
use crate::{paint_icon, ConfirmAct, Dialog, Grifo, Page, Pick};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, Sense, Stroke, Ui, Vec2};
use std::collections::{BTreeMap, HashMap};
use std::time::{Duration, Instant};

const BUILTIN: [&str; 5] = ["Todo", "En línea", "Sin conexión", "Con regla", "Ocultas"];

impl Grifo {
    fn app_conns<'a>(&'a self, key: &'a str) -> impl Iterator<Item = &'a Conn> + 'a { self.snap.conns.iter().filter(move |c| c.key == key) }
    pub fn matches_filter(&self, a: &AppRow, f: &Filter) -> bool {
        let v = f.value.trim().to_lowercase();
        if v.is_empty() { return true; }
        let remotes: Vec<String> = { let mut r: Vec<String> = self.app_conns(&a.key).map(|c| c.remote.clone()).collect(); r.extend(a.remotes.iter().cloned()); r };
        match f.field {
            0 => a.name.to_lowercase().contains(&v) || a.tech.to_lowercase().contains(&v) || a.detail.to_lowercase().contains(&v),
            1 => a.path.to_lowercase().contains(&v),
            2 => remotes.iter().any(|r| r.to_lowercase().starts_with(&v)),
            3 => remotes.iter().any(|r| backend::remote_port(r).map(|p| p.to_string() == v).unwrap_or(false)),
            _ => {
                let lan = v.contains("local") || v.contains("lan");
                remotes.iter().filter(|r| backend::meaningful_remote(r)).any(|r| backend::remote_is_lan(r) == lan)
            }
        }
    }
    fn visible_apps(&self) -> Vec<AppRow> {
        let q = self.search.to_lowercase();
        // Como NetLimiter: primero las que tienen conexión (ya ordenadas por
        // tráfico reciente en el backend) y al final las conocidas sin
        // conexión ahora, por uso de hoy y nombre.
        let mut todas: Vec<AppRow> = self.snap.apps.clone();
        let vivas: std::collections::HashSet<&str> = self.snap.apps.iter().map(|a| a.path.as_str()).collect();
        let mut sin_conexion: Vec<AppRow> = self.all_apps().into_iter()
            .filter(|(p, _)| !vivas.contains(p.as_str()))
            .map(|(p, n)| AppRow { name: n.clone(), tech: n, key: p.clone(), icon_path: p.clone(), path: p, ..Default::default() }).collect();
        sin_conexion.sort_by(|a, b| self.today_bytes(&b.path).cmp(&self.today_bytes(&a.path))
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        todas.extend(sin_conexion);
        todas.iter().filter(|a| {
            let hidden = self.settings.hidden.contains(&a.path);
            let text = q.is_empty() || a.name.to_lowercase().contains(&q) || a.tech.to_lowercase().contains(&q) || a.detail.to_lowercase().contains(&q) || a.path.to_lowercase().contains(&q) || a.remotes.iter().any(|r| r.contains(&q));
            let f = match self.filter {
                0 => !hidden, 1 => !hidden && a.established > 0, 2 => !hidden && a.established == 0,
                3 => !hidden && self.rules.contains_key(&a.path), 4 => hidden,
                n => !hidden && self.settings.filters.get(n - 5).map(|f| self.matches_filter(a, f)).unwrap_or(true),
            };
            text && f
        }).cloned().collect()
    }

    // =================== Actividad ===================
    pub fn page_actividad(&mut self, ui: &mut Ui) {
        let tk = t();
        let conns = if self.snap.conns.is_empty() { self.snap.apps.iter().map(|a| a.conns).sum::<u64>() } else { self.snap.conns.len() as u64 };
        let (rx, tx, units) = (self.snap.rx_bps, self.snap.tx_bps, self.units());
        let mut s = self.settings.clone();
        kit::page_header(ui, "Actividad", &format!("{} aplicaciones · {} conexiones en vivo", self.snap.apps.len(), conns), |ui| {
            speed_pill(ui, Icon::Up, &fmt_speed(tx, units), tk.ul);
            speed_pill(ui, Icon::Down, &fmt_speed(rx, units), tk.dl);
            ui.add_space(sp(2.0));
            engine_chip(ui, "Prioridades", &mut s.prio_on);
            engine_chip(ui, "Limitador", &mut s.limiter_on);
            engine_chip(ui, "Bloqueador", &mut s.blocker_on);
        });
        if s != self.settings { core().update_settings(s); }
        self.admin_banner(ui);
        // Chips: vistas fijas y filtros guardados
        let visibles = self.visible_apps();
        let counts = [visibles.iter().filter(|a| !self.settings.hidden.contains(&a.path)).count(),
            visibles.iter().filter(|a| a.established > 0).count(), visibles.iter().filter(|a| a.established == 0).count(),
            visibles.iter().filter(|a| self.rules.contains_key(&a.path)).count(), self.settings.hidden.len()];
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(sp(1.5), sp(1.5));
            for (i, n) in BUILTIN.iter().enumerate() {
                if i == 4 && counts[4] == 0 && self.filter != 4 { continue; }
                let dot = [None, Some(tk.success), Some(tk.faint), Some(tk.primary), Some(tk.warning)][i];
                if kit::chip(ui, n, self.filter == i, dot, Some(counts[i])).clicked() { self.filter = i; }
            }
            for (i, f) in self.settings.filters.clone().iter().enumerate() {
                let n = self.snap.apps.iter().filter(|a| self.matches_filter(a, f)).count();
                if kit::chip(ui, &f.name, self.filter == i + 5, Some(th::ACCENTS[(i + 2) % th::ACCENTS.len()].1).map(|c| Color32::from_rgb(c.0, c.1, c.2)), Some(n)).clicked() { self.filter = i + 5; }
            }
            if kit::chip(ui, "+ Filtro", false, None, None).on_hover_text(crate::i18n::tr("Crear un filtro guardado")).clicked() { self.dialog = Some(Dialog::Filter(Filter::default(), None)); }
            if let Some(col) = self.sort_col.clone() {
                let dir = match (col.as_str(), self.sort_asc) { ("Aplicación", true) => "A a Z", ("Aplicación", false) => "Z a A", (_, true) => "menor primero", (_, false) => "mayor primero" };
                let txt = format!("Orden: {} ({}) · quitar", col, dir);
                if kit::chip(ui, &txt, true, Some(tk.primary), None).on_hover_text(crate::i18n::tr("Quitar el orden y volver al de siempre (con conexión primero)")).clicked() { self.sort_col = None; }
            }
        });
        ui.add_space(sp(2.0));
        let total_w = ui.available_width();
        let info_w = if total_w > 900.0 { 304.0 } else { 0.0 };
        let table_w = total_w - info_w - if info_w > 0.0 { sp(4.0) } else { 0.0 };
        let h = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.vertical(|ui| {
                ui.set_width(table_w);
                ui.set_height(h);
                self.activity_table(ui, table_w, h - 96.0);
                self.activity_footer(ui, table_w);
            });
            if info_w > 0.0 {
                ui.add_space(sp(2.0));
                let (sep, _) = ui.allocate_exact_size(vec2(1.0, h), Sense::hover());
                ui.painter().line_segment([sep.center_top(), sep.center_bottom()], Stroke::new(1.0_f32, tk.border));
                ui.add_space(sp(2.0));
                ui.vertical(|ui| {
                    ui.set_width(info_w - sp(1.0));
                    egui::ScrollArea::vertical().id_salt("info").max_height(h).show(ui, |ui| { ui.set_width(info_w - sp(3.0)); self.info_panel(ui); });
                });
            }
        });
    }

    fn admin_banner(&mut self, ui: &mut Ui) {
        // Con manifiesto + tarea elevada esto no sale: solo si el UAC se
        // canceló o ETW no arrancó. Corto y con el botón siempre entero.
        if self.snap.demo || (self.snap.admin && self.snap.etw_ok) || self.snap.seq == 0 { return; }
        let tk = t();
        let (title, body, button) = if self.snap.admin {
            ("La medición por app no arrancó", "Reinicia Grifo para volver a intentarlo.", "Reiniciar Grifo")
        } else {
            ("Falta administrador para medir por app", "Un solo aviso de Windows al abrir; tus reglas ya están guardadas.", "Abrir como administrador")
        };
        egui::Frame::none().fill(alpha(tk.warning, 0.10)).stroke(Stroke::new(1.0_f32, alpha(tk.warning, 0.35))).rounding(th::r(th::RADIUS_LG))
            .inner_margin(egui::Margin::symmetric(sp(4.0), sp(3.0))).show(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::icon(ui, Icon::Shield, 18.0, tk.warning);
                    ui.add_space(sp(1.0));
                    // Texto con ancho reservado: el botón nunca se corta.
                    let text_w = (ui.available_width() - 216.0).max(220.0);
                    ui.allocate_ui_with_layout(vec2(text_w, 38.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        kit::semi(ui, title, th::SM, tk.foreground);
                        kit::wrap_muted(ui, body);
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::button(ui, Btn::Primary, Some(Icon::Shield), button).clicked() {
                            crate::system::relaunch_as_admin();
                        }
                    });
                });
            });
        ui.add_space(sp(3.0));
    }

    fn activity_table(&mut self, ui: &mut Ui, width: f32, height: f32) {
        let tk = t();
        let mut apps = self.visible_apps();
        // Orden por cabecera (filtro al tocar): sin tocar nada manda el orden
        // NetLimiter de visible_apps; el sort estable lo conserva en empates.
        if let Some(col) = self.sort_col.clone() {
            let asc = self.sort_asc;
            let rules = &self.rules;
            let known = &self.known;
            let today = &self.today;
            let key = |a: &AppRow| -> (u64, String) {
                let rule = rules.get(&a.path);
                match col.as_str() {
                    "Aplicación" => (0, a.name.to_lowercase()),
                    "Bajada" => (a.dl, String::new()),
                    "Subida" => (a.ul, String::new()),
                    "Lím. bajada" => (rule.map(|r| r.dl_kbps as u64).unwrap_or(0), String::new()),
                    "Lím. subida" => (rule.map(|r| r.ul_kbps as u64).unwrap_or(0), String::new()),
                    "Bloqueo" => ((rule.map(|r| r.blocked).unwrap_or(false) || known.get(&a.path).map(|k| k.decision != 0).unwrap_or(false)) as u64, String::new()),
                    "Prioridad" => (match rule.map(|r| r.priority.as_str()) { Some("Crítica") => 3, Some("Alta") => 2, Some("Baja") => 0, _ => 1 }, String::new()),
                    "Descargado" => (today.apps.get(&a.path).map(|x| x.rx).unwrap_or(0), String::new()),
                    "Enviado" => (today.apps.get(&a.path).map(|x| x.tx).unwrap_or(0), String::new()),
                    _ => (a.conns, String::new()), // Conex.
                }
            };
            apps.sort_by(|a, b| {
                let ord = key(a).cmp(&key(b));
                if asc { ord } else { ord.reverse() }
            });
        }
        let wide = width > 980.0;
        // Columnas de NetLimiter: velocidad, límites, prioridad (acceso
        // directo, orden de Kevin: entre Lím. subida y Bloqueo, siempre
        // visible), bloqueo, conexiones y totales si hay ancho.
        let mut cols: Vec<(&str, f32)> = vec![("Aplicación", 0.0), ("Bajada", 94.0), ("Subida", 94.0), ("Lím. bajada", 74.0), ("Lím. subida", 74.0), ("Prioridad", 76.0), ("Bloqueo", 46.0)];
        if wide { cols.push(("Descargado", 86.0)); cols.push(("Enviado", 80.0)); }
        cols.push(("Conex.", 42.0));
        let fixed: f32 = cols.iter().map(|c| c.1).sum();
        cols[0].1 = (width - fixed - 4.0).max(150.0);
        let widths: Vec<f32> = cols.iter().map(|c| c.1).collect();
        let active = self.sort_col.as_ref().and_then(|c| cols.iter().position(|(n, _)| n == c)).map(|i| (i, self.sort_asc));
        if let Some(i) = kit::sortable_table_header(ui, &cols, active) {
            let name = cols[i].0;
            if self.sort_col.as_deref() == Some(name) {
                // Segundo toque invierte; el tercero vuelve al orden de siempre.
                let first_asc = name == "Aplicación";
                if self.sort_asc == first_asc { self.sort_asc = !first_asc; } else { self.sort_col = None; }
            } else {
                self.sort_col = Some(name.to_string());
                self.sort_asc = name == "Aplicación"; // nombre A-Z; el resto, mayor primero
            }
        }
        if apps.is_empty() {
            let (title, body) = match self.filter {
                4 => ("No hay apps ocultas", "Oculta una app desde su menú (clic derecho) para quitarla de la vista."),
                _ if !self.search.is_empty() => ("Nada coincide con la búsqueda", "Prueba con otro nombre, parte de la ruta o una IP remota."),
                _ if self.snap.seq == 0 => ("Midiendo la red…", "La primera lectura tarda un par de segundos."),
                _ => ("Ninguna app en esta vista", "Cambia de filtro para ver el resto de aplicaciones."),
            };
            ui.allocate_ui(vec2(width, height), |ui| { ui.set_min_height(height); kit::empty_state(ui, Icon::Activity, title, body, None); });
            return;
        }
        let tex = self.textures(ui.ctx(), apps.iter().map(|a| if a.icon_path.is_empty() { a.path.clone() } else { a.icon_path.clone() }));
        let mut actions: Vec<(String, u8)> = Vec::new(); // (ruta, 0 seleccionar · 1 editar · 2 bloquear · 3 menú)
        let units = self.units();
        let measured = self.snap.etw_ok || self.snap.demo;
        let row_h = th::row_h() + 1.0;
        // Árbol como NetLimiter: cada app se despliega en sus conexiones.
        let mut flat: Vec<(usize, Option<Conn>)> = Vec::new();
        for (i, a) in apps.iter().enumerate() {
            flat.push((i, None));
            if self.expanded.contains(&a.key) {
                for c in self.app_conns(&a.key).filter(|c| backend::meaningful_remote(&c.remote) || c.proto == "UDP").take(40) { flat.push((i, Some(c.clone()))); }
            }
        }
        egui::ScrollArea::vertical().id_salt("acts").max_height(height).auto_shrink([false, false]).show_rows(ui, row_h, flat.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (ai, conn) in &flat[range] {
                let a = &apps[*ai];
                if let Some(c) = conn {
                    let lan = backend::remote_is_lan(&c.remote);
                    kit::table_row(ui, Id::new(("conn", &a.key, &c.local, &c.remote)), &widths, false, |ui, i, r| match cols[i].0 {
                        "Aplicación" => {
                            let target = if c.remote.is_empty() { format!("{} {} (escuchando)", c.proto, c.local) } else { format!("{} {}", c.proto, c.remote) };
                            ui.painter().line_segment([pos2(r.left() + 10.0, r.top()), pos2(r.left() + 10.0, r.center().y)], Stroke::new(1.0_f32, tk.border));
                            ui.painter().line_segment([pos2(r.left() + 10.0, r.center().y), pos2(r.left() + 22.0, r.center().y)], Stroke::new(1.0_f32, tk.border));
                            icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 32.0, r.center().y), Vec2::splat(13.0)), if lan { Icon::Lan } else { Icon::Globe }, if lan { tk.success } else { tk.ul });
                            kit::cell_text(ui, Rect::from_min_max(pos2(r.left() + 44.0, r.top()), r.max), &target, tk.muted_fg);
                        }
                        "Bajada" => kit::cell_text(ui, r, if lan { "Red local" } else { "Internet" }, tk.faint),
                        "Subida" => kit::cell_text(ui, r, &c.state, tk.faint),
                        "Conex." => kit::cell_text(ui, r, &format!("PID {}", c.pid), tk.faint),
                        _ => {}
                    }).on_hover_text(format!("Local {} · Remoto {} · {}", c.local, if c.remote.is_empty() { "—" } else { &c.remote }, c.state));
                    continue;
                }
                let rule = self.rules.get(&a.path).cloned().unwrap_or_default();
                let applied = core().applied(&a.path);
                let blocked = rule.blocked || applied.blocked || self.known.get(&a.path).map(|k| k.decision != 0).unwrap_or(false);
                let quota = self.quotas.get(&a.path).cloned();
                let sel = self.selected == a.key;
                let id = Id::new(("act", &a.key));
                let t_icon = tex.get(if a.icon_path.is_empty() { &a.path } else { &a.icon_path }).and_then(|t| t.as_ref());
                let mut cell_clicks: Vec<u8> = Vec::new();
                let resp = kit::table_row(ui, id, &widths, sel, |ui, i, r| {
                    let col = cols[i].0;
                    match col {
                        "Aplicación" => {
                            let open = self.expanded.contains(&a.key);
                            let cr = Rect::from_center_size(pos2(r.left() + 8.0, r.center().y), Vec2::splat(18.0));
                            let cresp = ui.interact(cr, id.with("exp"), Sense::click());
                            if cresp.hovered() { ui.painter().rect_filled(cr, th::RADIUS_SM, tk.hover); }
                            icons::paint(ui.painter(), cr.shrink(4.0), if open { Icon::ChevronDown } else { Icon::ChevronRight }, if a.conns > 0 { tk.muted_fg } else { tk.faint });
                            if cresp.on_hover_text(crate::i18n::tr(if open { "Ocultar conexiones" } else { "Ver conexiones" })).clicked() { cell_clicks.push(4); }
                            let ir = Rect::from_center_size(pos2(r.left() + 30.0, r.center().y), Vec2::splat(20.0));
                            paint_icon(ui, ir, &a.name, t_icon);
                            let tr = Rect::from_min_max(pos2(ir.right() + sp(2.5), r.top()), r.max);
                            // Nombre amigable y, en tenue, el técnico/servicio:
                            // «ExpressVPN (WireGuard)  wgservice»,
                            // «Windows Update  svchost · wuauserv, BITS».
                            let main_col = if blocked { tk.faint } else { tk.foreground };
                            let g = ui.painter().layout(crate::i18n::tr_dyn(&a.name), th::font(th::SM - 0.5), main_col, f32::INFINITY);
                            let clip = ui.painter().with_clip_rect(tr);
                            clip.galley(pos2(tr.left(), tr.center().y - g.size().y / 2.0), g.clone(), main_col);
                            if !a.detail.is_empty() {
                                // Detalle entero o con … medido: nunca cortado
                                // a mitad de palabra («wgser…» no, «wgservice» sí).
                                let dx = tr.left() + g.size().x + 8.0;
                                let avail = tr.right() - dx - 4.0;
                                if avail > 34.0 {
                                    let mut detail = a.detail.clone();
                                    while detail.chars().count() > 4
                                        && ui.painter().layout_no_wrap(detail.clone(), th::font(th::XS), tk.faint).size().x > avail {
                                        detail = format!("{}…", detail.trim_end_matches('…').chars().take(detail.trim_end_matches('…').chars().count().saturating_sub(1)).collect::<String>());
                                    }
                                    let dg = ui.painter().layout_no_wrap(detail, th::font(th::XS), tk.faint);
                                    ui.painter().galley(pos2(dx, tr.center().y - dg.size().y / 2.0), dg, tk.faint);
                                }
                            }
                            if let Some(q) = &quota { if q.triggered { ui.painter().circle_filled(pos2(r.right() - 6.0, r.center().y), 3.5, tk.warning); } }
                        }
                        "Bajada" => if measured { speed_cell(ui, r, Icon::Down, &fmt_speed(a.dl, units), if a.dl > 0 { tk.dl } else { tk.faint }) } else { kit::cell_text(ui, r, "—", tk.faint) },
                        "Subida" => if measured { speed_cell(ui, r, Icon::Up, &fmt_speed(a.ul, units), if a.ul > 0 { tk.ul } else { tk.faint }) } else { kit::cell_text(ui, r, "—", tk.faint) },
                        "Lím. bajada" => {
                            let txt = if rule.dl_kbps > 0 { format!("{} kbps", rule.dl_kbps) } else { "Sin límite".into() };
                            let pr = Rect::from_min_size(pos2(r.left(), r.center().y - 11.0), vec2((r.width() - 4.0).min(90.0), 22.0));
                            let presp = ui.interact(pr, id.with("dlim"), Sense::click());
                            let on = rule.dl_kbps > 0;
                            ui.painter().rect(pr, th::PILL, if on { alpha(tk.dl, 0.14) } else if presp.hovered() { tk.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0_f32, if on { alpha(tk.dl, 0.5) } else { tk.border }));
                            ui.painter().text(pr.center(), Align2::CENTER_CENTER, crate::i18n::tr_dyn(&txt), th::font(th::XS), if on { tk.dl } else { tk.muted_fg });
                            if presp.on_hover_text(crate::i18n::tr("Límite de bajada real con el driver incluido, también con VPN (administrador)")).clicked() { cell_clicks.push(1); }
                        }
                        "Lím. subida" => {
                            let txt = if rule.ul_kbps > 0 { format!("{} kbps", rule.ul_kbps) } else { "Sin límite".into() };
                            let pr = Rect::from_min_size(pos2(r.left(), r.center().y - 11.0), vec2((r.width() - 4.0).min(90.0), 22.0));
                            let presp = ui.interact(pr, id.with("lim"), Sense::click());
                            let on = rule.ul_kbps > 0;
                            ui.painter().rect(pr, th::PILL, if on { tk.selected } else if presp.hovered() { tk.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0_f32, if on { alpha(tk.primary, 0.5) } else { tk.border }));
                            ui.painter().text(pr.center(), Align2::CENTER_CENTER, crate::i18n::tr_dyn(&txt), th::font(th::XS), if on { tk.primary } else { tk.muted_fg });
                            if presp.on_hover_text(crate::i18n::tr("Editar límites")).clicked() { cell_clicks.push(1); }
                        }
                        "Bloqueo" => {
                            let br = Rect::from_center_size(pos2(r.left() + 12.0, r.center().y), Vec2::splat(24.0));
                            let bresp = ui.interact(br, id.with("blk"), Sense::click());
                            if bresp.hovered() { ui.painter().rect_filled(br, th::RADIUS, tk.hover); }
                            icons::paint(ui.painter(), br.shrink(4.0), Icon::Ban, if blocked { tk.destructive } else { tk.faint });
                            if bresp.on_hover_text(crate::i18n::tr(if blocked { "Permitir" } else { "Bloquear (entrada y salida)" })).clicked() { cell_clicks.push(2); }
                        }
                        "Prioridad" => {
                            // Acceso directo como los límites: pastilla clicable
                            // que pasa a la siguiente prioridad DSCP (misma
                            // lógica que el panel derecho y Prioridades).
                            let (pc, on) = match rule.priority.as_str() {
                                "Crítica" => (tk.destructive, true),
                                "Alta" => (tk.warning, true),
                                "Baja" => (tk.faint, true),
                                _ => (tk.muted_fg, false),
                            };
                            let pr = Rect::from_min_size(pos2(r.left(), r.center().y - 11.0), vec2((r.width() - 4.0).min(90.0), 22.0));
                            let presp = ui.interact(pr, id.with("prio"), Sense::click());
                            ui.painter().rect(pr, th::PILL, if on { alpha(pc, 0.14) } else if presp.hovered() { tk.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0_f32, if on { alpha(pc, 0.5) } else { tk.border }));
                            ui.painter().text(pr.center(), Align2::CENTER_CENTER, crate::i18n::tr(&rule.priority), th::font(th::XS), pc);
                            if presp.on_hover_text(crate::i18n::tr("Editar prioridad · clic para cambiar (Normal → Alta → Crítica → Baja)")).clicked() { cell_clicks.push(5); }
                        }
                        "Descargado" => { let v = self.today.apps.get(&a.path).map(|x| x.rx).unwrap_or(0); kit::cell_text(ui, r, &if v > 0 { fmt_bytes(v) } else { "—".into() }, tk.muted_fg) }
                        "Enviado" => { let v = self.today.apps.get(&a.path).map(|x| x.tx).unwrap_or(0); kit::cell_text(ui, r, &if v > 0 { fmt_bytes(v) } else { "—".into() }, tk.muted_fg) }
                        _ => kit::cell_text(ui, r, &a.conns.to_string(), tk.foreground),
                    }
                });
                for c in cell_clicks { actions.push((a.key.clone(), c)); }
                if resp.clicked() { actions.push((a.key.clone(), 0)); }
                if resp.double_clicked() { actions.push((a.key.clone(), 1)); }
                let a2 = a.clone();
                resp.context_menu(|ui| { self.app_menu(ui, &a2); });
            }
        });
        for (p, act) in actions {
            // `apps` incluye las sin conexión: sus celdas también actúan.
            let Some(a) = apps.iter().find(|x| x.key == p).cloned() else { continue };
            match act {
                0 => self.selected = p,
                1 => { self.selected = p; self.dialog = Some(Dialog::Rule(self.rule_for(&a), self.rules.contains_key(&a.path))); }
                2 => self.toggle_block(&a),
                4 => { if !self.expanded.remove(&p) { self.expanded.insert(p); } }
                5 => {
                    // Siguiente prioridad en el ciclo, guardada con la misma
                    // regla que usa el panel derecho (DSCP en core/backend).
                    self.selected = p;
                    let mut r = self.rule_for(&a);
                    r.priority = match r.priority.as_str() {
                        "Normal" => "Alta", "Alta" => "Crítica", "Crítica" => "Baja", _ => "Normal",
                    }.into();
                    self.save_rule(r);
                }
                _ => {}
            }
        }
    }

    /// Menú contextual de una app (estilo menú inteligente de Glint).
    pub fn app_menu(&mut self, ui: &mut Ui, a: &AppRow) {
        ui.set_min_width(250.0);
        let tk = t();
        ui.horizontal(|ui| {
            ui.add_space(sp(1.5));
            let tex = self.app_texture(ui.ctx(), if a.icon_path.is_empty() { &a.path } else { &a.icon_path });
            let (r, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            paint_icon(ui, r, &a.name, tex.as_ref());
            ui.vertical(|ui| { ui.spacing_mut().item_spacing.y = 0.0; kit::semi(ui, &a.name, th::SM, tk.foreground); kit::label(ui, format!("{} conexiones · hoy {}", a.conns, fmt_bytes(self.today_bytes(&a.path))), th::XS, tk.muted_fg); });
        });
        kit::menu_separator(ui);
        let rule = self.rule_for(a);
        if kit::menu_item(ui, Some(Icon::Gauge), "Limitar…", "Doble clic", false).clicked() { self.dialog = Some(Dialog::Rule(rule.clone(), self.rules.contains_key(&a.path))); ui.close_menu(); }
        if kit::menu_item(ui, Some(Icon::Ban), if rule.blocked { "Permitir" } else { "Bloquear" }, "", !rule.blocked).clicked() { self.toggle_block(a); ui.close_menu(); }
        kit::menu_heading(ui, "Prioridad");
        for p in store::PRIORITIES {
            if kit::menu_item(ui, Some(if rule.priority == p { Icon::Check } else { Icon::Bars }), p, "", false).clicked() { let mut r = rule.clone(); r.priority = p.into(); self.save_rule(r); ui.close_menu(); }
        }
        kit::menu_separator(ui);
        let q = self.quotas.get(&a.path).cloned().unwrap_or_else(|| Quota { app: a.name.clone(), path: a.path.clone(), limit_mb: 1024, period: 1, ..Default::default() });
        if kit::menu_item(ui, Some(Icon::Gauge), if self.quotas.contains_key(&a.path) { "Editar cuota…" } else { "Poner una cuota…" }, "", false).clicked() { self.dialog = Some(Dialog::Quota(q, self.quotas.contains_key(&a.path))); ui.close_menu(); }
        let hidden = self.settings.hidden.contains(&a.path);
        if kit::menu_item(ui, Some(if hidden { Icon::Eye } else { Icon::EyeOff }), if hidden { "Mostrar en la lista" } else { "Ocultar de la lista" }, "", false).clicked() { self.hide(&a.path, !hidden); ui.close_menu(); }
        if kit::menu_item(ui, Some(Icon::List), "Reglas…", "", false).clicked() { self.go(Page::Reglas); ui.close_menu(); }
        let open = self.expanded.contains(&a.key);
        if kit::menu_item(ui, Some(if open { Icon::ChevronUp } else { Icon::ChevronDown }), if open { "Ocultar conexiones" } else { "Ver conexiones" }, "", false).clicked() { if open { self.expanded.remove(&a.path); } else { self.expanded.insert(a.path.clone()); } ui.close_menu(); }
        kit::menu_separator(ui);
        if kit::menu_item(ui, Some(Icon::Folder), "Abrir ubicación del archivo", "", false).clicked() { crate::system::reveal(&a.path); ui.close_menu(); }
        if kit::menu_item(ui, Some(Icon::Info), "Propiedades", "", false).clicked() { crate::system::properties(&a.path); ui.close_menu(); }
        if kit::menu_item(ui, Some(Icon::Copy), "Copiar la ruta", "", false).clicked() { ui.ctx().copy_text(a.path.clone()); core().notify("Ruta copiada.", false); ui.close_menu(); }
        if self.rules.contains_key(&a.path) && kit::menu_item(ui, Some(Icon::Trash), "Borrar sus reglas", "", true).clicked() {
            self.dialog = Some(Dialog::Confirm("Borrar reglas".into(), format!("Se quitan el límite, el bloqueo, la prioridad y el horario de {}.", a.name), ConfirmAct::DeleteRule(a.path.clone())));
            ui.close_menu();
        }
    }

    fn activity_footer(&mut self, ui: &mut Ui, width: f32) {
        let tk = t();
        ui.add_space(sp(2.0));
        let (bar, _) = ui.allocate_exact_size(vec2(width, 46.0), Sense::hover());
        let shown = self.visible_apps().len();
        let hidden = self.settings.hidden.len();
        ui.painter().text(pos2(bar.left(), bar.center().y), Align2::LEFT_CENTER,
            crate::i18n::tr_dyn(&format!("{shown} apps{}", if hidden > 0 { format!(" · {hidden} ocultas") } else { String::new() })), th::font(th::XS), tk.muted_fg);
        let meas = if self.snap.demo { "datos de demostración".to_string() } else if self.snap.etw_ok { format!("medido en {} ms · ETW", self.snap.took_ms) } else { format!("leído en {} ms", self.snap.took_ms) };
        let g = ui.painter().layout_no_wrap(crate::i18n::tr_dyn(&meas), th::font(th::XS), tk.muted_fg);
        let gx = bar.right() - g.size().x;
        icons::paint(ui.painter(), Rect::from_center_size(pos2(gx - 10.0, bar.center().y), Vec2::splat(12.0)), Icon::Bolt, tk.muted_fg);
        ui.painter().galley(pos2(gx, bar.center().y - g.size().y / 2.0), g, tk.muted_fg);
        // Isla de herramientas flotante (barra inferior de Glint)
        let island_w = 360.0f32.min(width - 260.0).max(250.0);
        let ir = Rect::from_center_size(bar.center(), vec2(island_w, 40.0));
        th::paint_shadows(ui.painter(), ir, th::RADIUS_BAR, &th::floating());
        ui.painter().rect(ir, th::RADIUS_BAR, tk.popover, Stroke::new(1.0_f32, tk.border));
        let mut iui = ui.new_child(egui::UiBuilder::new().max_rect(ir.shrink2(vec2(sp(1.5), 5.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        iui.spacing_mut().item_spacing.x = sp(0.5);
        let sel = self.snap.apps.iter().find(|a| a.key == self.selected).cloned();
        if kit::button(&mut iui, Btn::Ghost, Some(Icon::Plus), "Regla").on_hover_text(crate::i18n::tr("Límites y horario de la app elegida")).clicked() {
            self.dialog = Some(match &sel { Some(a) => Dialog::Rule(self.rule_for(a), self.rules.contains_key(&a.path)), None => Dialog::Pick(Pick::Rule, String::new()) });
        }
        if kit::button(&mut iui, Btn::Ghost, Some(Icon::Gauge), "Cuota").clicked() {
            self.dialog = Some(match &sel { Some(a) => Dialog::Quota(self.quotas.get(&a.path).cloned().unwrap_or_else(|| Quota { app: a.name.clone(), path: a.path.clone(), limit_mb: 1024, period: 1, ..Default::default() }), self.quotas.contains_key(&a.path)), None => Dialog::Pick(Pick::Quota, String::new()) });
        }
        let (sr, _) = iui.allocate_exact_size(vec2(9.0, 22.0), Sense::hover());
        iui.painter().line_segment([sr.center_top(), sr.center_bottom()], Stroke::new(1.0_f32, tk.border));
        if kit::button(&mut iui, Btn::Ghost, Some(Icon::Filter), "").on_hover_text(crate::i18n::tr("Filtros")).clicked() { self.go(Page::Filtros); }
        let vresp = kit::button(&mut iui, Btn::Ghost, Some(Icon::Dots), "Vista");
        let pid = Id::new("view-pop");
        if vresp.clicked() { iui.memory_mut(|m| m.toggle_popup(pid)); }
        let mut s = self.settings.clone();
        egui::popup::popup_above_or_below_widget(&iui, pid, &vresp, egui::AboveOrBelow::Above, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
            ui.set_min_width(220.0);
            kit::menu_heading(ui, "Unidades");
            for (i, u) in ["Automáticas", "KB/s", "MB/s", "kbps", "Mbps"].iter().enumerate() {
                if kit::menu_item(ui, if s.units == i { Some(Icon::Check) } else { None }, u, "", false).clicked() { s.units = i; }
            }
            kit::menu_separator(ui);
            if kit::menu_item(ui, Some(Icon::List), if s.compact { "Filas normales" } else { "Filas compactas" }, "", false).clicked() { s.compact = !s.compact; }
        });
        if s != self.settings { core().update_settings(s); }
    }

    fn info_panel(&mut self, ui: &mut Ui) {
        let tk = t();
        let Some(a) = self.snap.apps.iter().find(|a| a.key == self.selected).cloned().or_else(|| self.snap.apps.first().cloned()) else {
            kit::empty_state(ui, Icon::Apps, "Elige una aplicación", "Sus reglas, su gráfica y sus conexiones aparecen aquí.", None);
            return;
        };
        ui.spacing_mut().item_spacing.x = sp(2.5);
        ui.horizontal(|ui| {
            self.app_icon(ui, 40.0, &a.name, if a.icon_path.is_empty() { &a.path } else { &a.icon_path });
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                kit::semi(ui, &a.name, 17.0, tk.foreground);
                if !a.detail.is_empty() { kit::label(ui, &a.detail, th::XS, tk.muted_fg); }
                kit::label(ui, backend::short_path(if a.path.is_empty() { "Proceso del sistema" } else { &a.path }, 40), th::XXS + 0.5, tk.faint).on_hover_text(&a.path);
            });
        });
        ui.add_space(sp(3.0));
        let mut rule = self.rule_for(&a);
        let before = rule.clone();
        let q = self.quotas.get(&a.path).cloned();
        let blocked_by_blocker = self.known.get(&a.path).map(|k| k.decision != 0).unwrap_or(false);
        let mut open_rule = false;
        let mut open_quota = false;
        kit::section(ui, "", |rows| {
            rows.row("Bloquear", if blocked_by_blocker { "Denegada por el bloqueador" } else { "Entrada y salida · firewall" }, |ui| { kit::switch(ui, &mut rule.blocked); });
            rows.row("Límite de subida", "Real, con QoS de Windows", |ui| {
                if kit::button(ui, Btn::Secondary, None, &if rule.ul_kbps > 0 { format!("{} kbps", rule.ul_kbps) } else { "Sin límite".into() }).clicked() { open_rule = true; }
            });
            rows.row("Límite de bajada", "Real, con el driver incluido", |ui| { kit::label(ui, if rule.dl_kbps > 0 { format!("{} kbps", rule.dl_kbps) } else { "—".into() }, th::XS, tk.muted_fg); });
            rows.row("Prioridad", "Marca DSCP", |ui| {
                egui::ComboBox::from_id_salt(("prio", &a.path)).width(96.0).selected_text(crate::i18n::tr(&rule.priority).to_string()).show_ui(ui, |ui| {
                    for p in store::PRIORITIES { ui.selectable_value(&mut rule.priority, p.to_string(), crate::i18n::tr(p)); }
                });
            });
            rows.row("Cuota", &q.as_ref().map(|q| format!("{} de {} {}", fmt_bytes(q.used), fmt_bytes(q.limit_bytes()), if q.period == 0 { "al día" } else { "al mes" })).unwrap_or_else(|| "Datos antes de actuar".into()), |ui| {
                if kit::button(ui, Btn::Secondary, None, if q.is_some() { "Editar" } else { "Añadir" }).clicked() { open_quota = true; }
            });
            if rule.sched_on { rows.note(&format!("Horario: activa de {} a {}.", rule.from, rule.to)); }
        });
        if rule != before { let allow = before.blocked && !rule.blocked; self.save_rule(rule.clone()); if allow && blocked_by_blocker { core().decide(&a.path, true); } }
        if open_rule { self.dialog = Some(Dialog::Rule(rule.clone(), self.rules.contains_key(&a.path))); }
        if open_quota { self.dialog = Some(Dialog::Quota(q.unwrap_or_else(|| Quota { app: a.name.clone(), path: a.path.clone(), limit_mb: 1024, period: 1, ..Default::default() }), self.quotas.contains_key(&a.path))); }
        // Gráfica de la app
        let units = self.units();
        let data = self.app_ring.clone();
        kit::section(ui, "Tráfico", |rows| {
            rows.full(|ui| {
                ui.horizontal(|ui| {
                    legend(ui, tk.dl, &format!("Bajada {}", fmt_speed(a.dl, units)));
                    legend(ui, tk.ul, &format!("Subida {}", fmt_speed(a.ul, units)));
                });
                kit::area_chart(ui, 84.0, &data, units, if self.snap.etw_ok || self.snap.demo { "Midiendo…" } else { "Sin medición por app (falta administrador)" });
                let today = self.today.apps.get(&a.path).cloned().unwrap_or_default();
                kit::label(ui, format!("Hoy: Bajada {} · Subida {}", fmt_bytes(today.rx), fmt_bytes(today.tx)), th::XS, tk.muted_fg);
            });
        });
        // Conexiones
        let conns: Vec<Conn> = self.app_conns(&a.key).filter(|c| backend::meaningful_remote(&c.remote) || c.proto == "UDP").take(10).cloned().collect();
        kit::section(ui, &format!("Conexiones ({})", a.conns), |rows| {
            if conns.is_empty() { rows.note("Sin conexiones abiertas ahora."); }
            for c in &conns {
                rows.full(|ui| {
                    ui.horizontal(|ui| {
                        let lan = backend::remote_is_lan(&c.remote);
                        let target = if c.remote.is_empty() { c.local.clone() } else { c.remote.clone() };
                        kit::label(ui, format!("{} {}", c.proto, target), th::XS, tk.foreground).on_hover_text(format!("Local {} · {} · PID {}", c.local, c.state, c.pid));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if !c.remote.is_empty() { kit::badge(ui, if lan { "LAN" } else { "Internet" }, if lan { tk.success } else { tk.ul }); }
                        });
                    });
                });
            }
        });
        ui.horizontal_wrapped(|ui| {
            if kit::button(ui, Btn::Secondary, Some(Icon::Folder), "Ubicación").clicked() { crate::system::reveal(&a.path); }
            if kit::button(ui, Btn::Secondary, Some(Icon::Copy), "Copiar ruta").clicked() { ui.ctx().copy_text(a.path.clone()); core().notify("Ruta copiada.", false); }
        });
    }

    // =================== Filtros ===================
    pub fn page_filtros(&mut self, ui: &mut Ui) {
        let tk = t();
        let mut new = false;
        kit::page_header(ui, "Filtros", Page::Filtros.about(), |ui| { new = kit::button(ui, Btn::Primary, Some(Icon::Plus), "Nuevo filtro").clicked(); });
        if new { self.dialog = Some(Dialog::Filter(Filter::default(), None)); }
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut go: Option<usize> = None;
            kit::section(ui, "Vistas fijas", |rows| {
                let descr = ["Todas las apps con red, salvo las ocultas", "Con alguna conexión establecida ahora", "Con puertos abiertos pero sin conexión", "Las que tienen alguna regla guardada", "Las que ocultaste de la lista"];
                for (i, n) in BUILTIN.iter().enumerate() {
                    rows.row(n, descr[i], |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Ver").clicked() { go = Some(i); } });
                }
            });
            let filters = self.settings.filters.clone();
            let mut edit: Option<usize> = None;
            let mut del: Option<usize> = None;
            ui.add_space(sp(1.0));
            if filters.is_empty() {
                kit::section(ui, "Tus filtros", |rows| { rows.full(|ui| { if kit::empty_state(ui, Icon::Filter, "Aún no tienes filtros", "Guarda una vista por nombre, ruta, IP remota, puerto o zona (Internet o red local). Aparece como chip en Actividad.", Some("Crear filtro")) { new = true; } }); });
            } else {
                kit::section(ui, "Tus filtros", |rows| {
                    for (i, f) in filters.iter().enumerate() {
                        let n = self.snap.apps.iter().filter(|a| self.matches_filter(a, f)).count();
                        rows.row(&f.name, &format!("{} «{}» · {n} apps ahora", store::FILTER_FIELDS[f.field.min(4)], f.value), |ui| {
                            if kit::icon_button(ui, Icon::Trash, "Borrar").clicked() { del = Some(i); }
                            if kit::icon_button(ui, Icon::Edit, "Editar").clicked() { edit = Some(i); }
                            if kit::button(ui, Btn::Secondary, Some(Icon::ArrowRight), "Ver").clicked() { go = Some(i + 5); }
                        });
                    }
                });
            }
            kit::wrap_muted(ui, "Los filtros solo cambian lo que ves; para limitar o bloquear usa Reglas.");
            let _ = tk;
            if new { self.dialog = Some(Dialog::Filter(Filter::default(), None)); }
            if let Some(i) = edit { self.dialog = Some(Dialog::Filter(filters[i].clone(), Some(i))); }
            if let Some(i) = del { let mut s = self.settings.clone(); s.filters.remove(i); if self.filter >= 5 { self.filter = 0; } core().update_settings(s); }
            if let Some(i) = go { self.filter = i; self.go(Page::Actividad); }
        });
    }

    // =================== Aplicaciones ===================
    fn all_apps(&self) -> Vec<(String, String)> {
        let mut m: BTreeMap<String, String> = BTreeMap::new();
        for (p, k) in &self.known { m.insert(p.clone(), k.app.clone()); }
        for (p, r) in &self.rules { m.insert(p.clone(), r.app.clone()); }
        for (p, a) in &self.today.apps { if !p.is_empty() && p.contains(['\\', '/']) { m.entry(p.clone()).or_insert(a.app.clone()); } }
        for a in &self.snap.apps { if !a.path.is_empty() { m.insert(a.path.clone(), a.name.clone()); } }
        let mut v: Vec<(String, String)> = m.into_iter().collect();
        v.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
        v
    }
    pub fn page_aplicaciones(&mut self, ui: &mut Ui) {
        let tk = t();
        let all = self.all_apps();
        let online = all.iter().filter(|(p, _)| self.snap.apps.iter().any(|a| &a.path == p)).count();
        kit::page_header(ui, "Aplicaciones", &format!("{} conocidas · {} en línea ahora", all.len(), online), |_| {});
        let q = self.apps_search.to_lowercase();
        let list: Vec<(String, String)> = all.into_iter().filter(|(p, n)| q.is_empty() || n.to_lowercase().contains(&q) || p.to_lowercase().contains(&q)).collect();
        if list.is_empty() { kit::empty_state(ui, Icon::Apps, "Sin aplicaciones", "Cuando una app use la red aparecerá aquí, con sus reglas.", None); return; }
        let width = ui.available_width();
        let cols = [("Aplicación", (width - 520.0).max(200.0)), ("Estado", 96.0), ("Hoy", 90.0), ("Reglas", 210.0), ("", 120.0)];
        let widths: Vec<f32> = cols.iter().map(|c| c.1).collect();
        kit::table_header(ui, &cols);
        let tex = self.textures(ui.ctx(), list.iter().map(|(p, _)| p.clone()));
        let mut open: Option<(String, String, u8)> = None;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, th::row_h() + 1.0, list.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (p, n) in &list[range] {
                let live = self.snap.apps.iter().find(|a| &a.path == p);
                let rule = self.rules.get(p);
                let k = self.known.get(p);
                let summary = match (rule, k.map(|k| k.decision)) {
                    (_, Some(1)) => "Denegada por el bloqueador".to_string(),
                    (_, Some(2)) => "Esperando tu decisión".to_string(),
                    (Some(r), _) => r.summary(),
                    _ => "Sin reglas".to_string(),
                };
                let today = self.today_bytes(p);
                let id = Id::new(("apps", p));
                let tx = tex.get(p).and_then(|t| t.as_ref());
                let mut clicked_btn = None;
                let resp = kit::table_row(ui, id, &widths, self.selected == *p, |ui, i, r| match i {
                    0 => { let ir = Rect::from_center_size(pos2(r.left() + 10.0, r.center().y), Vec2::splat(20.0)); paint_icon(ui, ir, n, tx);
                           kit::cell_text(ui, Rect::from_min_max(pos2(ir.right() + sp(2.5), r.top()), r.max), n, tk.foreground); }
                    1 => { let (c, s) = if live.map(|a| a.established > 0).unwrap_or(false) { (tk.success, "En línea") } else if live.is_some() { (tk.warning, "Abierta") } else { (tk.faint, "Inactiva") };
                           ui.painter().circle_filled(pos2(r.left() + 4.0, r.center().y), 3.5, c); kit::cell_text(ui, Rect::from_min_max(pos2(r.left() + 14.0, r.top()), r.max), s, tk.muted_fg); }
                    2 => kit::cell_text(ui, r, &if today > 0 { fmt_bytes(today) } else { "—".into() }, tk.muted_fg),
                    3 => kit::cell_text(ui, r, &summary, if summary == "Sin reglas" { tk.faint } else { tk.foreground }),
                    _ => { let br = Rect::from_min_size(pos2(r.left(), r.center().y - 12.0), vec2(r.width().min(110.0), 24.0));
                           let b = ui.interact(br, id.with("edit"), Sense::click());
                           ui.painter().rect(br, th::RADIUS, if b.hovered() { tk.hover } else { Color32::TRANSPARENT }, Stroke::new(1.0_f32, tk.border));
                           ui.painter().text(br.center(), Align2::CENTER_CENTER, crate::i18n::tr("Editar reglas"), th::font(th::XS), tk.foreground);
                           if b.clicked() { clicked_btn = Some(1u8); } }
                });
                if resp.clicked() { open = Some((p.clone(), n.clone(), 0)); }
                if let Some(b) = clicked_btn { open = Some((p.clone(), n.clone(), b)); }
                if resp.double_clicked() { open = Some((p.clone(), n.clone(), 1)); }
                if let Some(a) = live.cloned() { resp.context_menu(|ui| self.app_menu(ui, &a)); }
            }
        });
        if let Some((p, n, how)) = open {
            self.selected = p.clone();
            if how == 1 { self.dialog = Some(Dialog::Rule(self.rule_for_path(&p, &n), self.rules.contains_key(&p))); }
        }
    }

    // =================== Redes ===================
    pub fn page_redes(&mut self, ui: &mut Ui) {
        let tk = t();
        let units = self.units();
        kit::page_header(ui, "Redes", Page::Redes.about(), |_| {});
        let s = &self.snap;
        let (lan_rx, lan_tx) = (s.lan_rx_bps.min(s.rx_bps), s.lan_tx_bps.min(s.tx_bps));
        let (net_rx, net_tx) = (s.rx_bps - lan_rx, s.tx_bps - lan_tx);
        let (tl_rx, tl_tx) = (self.today.lan[0], self.today.lan[1]);
        let (ti_rx, ti_tx) = (self.today.total[0].saturating_sub(tl_rx), self.today.total[1].saturating_sub(tl_tx));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = (ui.available_width() - sp(3.0) * 3.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = sp(3.0);
                kit::stat_tile(ui, w, Icon::Globe, "Internet ahora", &format!("Bajada {}", fmt_speed(net_rx, units)), &format!("Subida {}", fmt_speed(net_tx, units)), tk.ul);
                kit::stat_tile(ui, w, Icon::Lan, "Red local ahora", &format!("Bajada {}", fmt_speed(lan_rx, units)), &format!("Subida {}", fmt_speed(lan_tx, units)), tk.success);
                kit::stat_tile(ui, w, Icon::Globe, "Internet hoy", &fmt_bytes(ti_rx + ti_tx), &format!("Bajada {} · Subida {}", fmt_bytes(ti_rx), fmt_bytes(ti_tx)), tk.ul);
                kit::stat_tile(ui, w, Icon::Lan, "Red local hoy", &fmt_bytes(tl_rx + tl_tx), &format!("Bajada {} · Subida {}", fmt_bytes(tl_rx), fmt_bytes(tl_tx)), tk.success);
            });
            ui.add_space(sp(3.0));
            // Apps por zona
            let mut inet: Vec<(String, String, u64)> = Vec::new();
            let mut lan: Vec<(String, String, u64)> = Vec::new();
            for a in &self.snap.apps {
                let l = a.lan_rx + a.lan_tx;
                let i = (a.rx_bytes + a.tx_bytes).saturating_sub(l);
                if i > 0 { inet.push((a.name.clone(), a.path.clone(), i)); }
                if l > 0 { lan.push((a.name.clone(), a.path.clone(), l)); }
            }
            inet.sort_by(|a, b| b.2.cmp(&a.2));
            lan.sort_by(|a, b| b.2.cmp(&a.2));
            let half = (ui.available_width() - sp(4.0)) / 2.0;
            let tex = self.textures(ui.ctx(), inet.iter().chain(lan.iter()).map(|x| x.1.clone()));
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = sp(4.0);
                for (title, list, color) in [("Internet", &inet, tk.ul), ("Red local", &lan, tk.success)] {
                    ui.vertical(|ui| {
                        ui.set_width(half);
                        kit::section(ui, &format!("{title} · apps que más usan"), |rows| {
                            if list.is_empty() { rows.note(if self.snap.etw_ok || self.snap.demo { "Nadie está usando esta zona ahora mismo." } else { "Sin medición por app (abre Grifo como administrador)." }); }
                            let max = list.first().map(|x| x.2).unwrap_or(1).max(1);
                            for (n, p, b) in list.iter().take(6) {
                                rows.full(|ui| {
                                    ui.horizontal(|ui| {
                                        let (r, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                                        paint_icon(ui, r, n, tex.get(p).and_then(|t| t.as_ref()));
                                        kit::label(ui, n, th::SM - 0.5, tk.foreground);
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| kit::label(ui, fmt_speed((*b as f64 / 1.5) as u64, units), th::XS, tk.muted_fg));
                                    });
                                    kit::progress(ui, *b as f32 / max as f32, color);
                                });
                            }
                        });
                    });
                }
            });
            // Destinos
            let mut dest: BTreeMap<String, (bool, usize, Vec<String>)> = BTreeMap::new();
            for c in &self.snap.conns {
                if !backend::meaningful_remote(&c.remote) { continue; }
                let host = c.remote.rsplit_once(':').map(|(h, _)| h.to_string()).unwrap_or(c.remote.clone());
                let e = dest.entry(host).or_insert((backend::remote_is_lan(&c.remote), 0, Vec::new()));
                e.1 += 1;
                if !e.2.contains(&c.app) && e.2.len() < 4 { e.2.push(c.app.clone()); }
            }
            let mut dest: Vec<(String, (bool, usize, Vec<String>))> = dest.into_iter().collect();
            dest.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
            kit::section(ui, &format!("Destinos ({})", dest.len()), |rows| {
                if dest.is_empty() { rows.note("No hay conexiones establecidas con otros equipos ahora."); }
                for (h, (is_lan, n, apps)) in dest.iter().take(24) {
                    rows.row(h, &apps.join(", "), |ui| {
                        kit::label(ui, format!("{n} conex."), th::XS, tk.muted_fg);
                        kit::badge(ui, if *is_lan { "Red local" } else { "Internet" }, if *is_lan { tk.success } else { tk.ul });
                    });
                }
            });
            kit::wrap_muted(ui, "La zona se decide por la dirección: privadas (10.x, 172.16–31.x, 192.168.x, fe80::, fc00::) son red local; el resto, Internet. Los límites por zona aún no están disponibles: QoS de Windows filtra por app, no por destino.");
        });
    }

    // =================== Reglas ===================
    pub fn page_reglas(&mut self, ui: &mut Ui) {
        let tk = t();
        let mut new = false;
        kit::page_header(ui, "Reglas", Page::Reglas.about(), |ui| { new = kit::button(ui, Btn::Primary, Some(Icon::Plus), "Nueva regla").clicked(); });
        let now = store::now();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut s = self.settings.clone();
            kit::section(ui, "Motores", |rows| {
                rows.switch_row("Limitador", "Subida con QoS y bajada con el driver incluido. Apagado, las reglas se guardan pero no actúan.", &mut s.limiter_on);
                rows.switch_row("Bloqueador", "Aplica los bloqueos en el firewall de Windows.", &mut s.blocker_on);
                rows.switch_row("Prioridades", "Marca el tráfico con DSCP según la prioridad.", &mut s.prio_on);
            });
            if s != self.settings { core().update_settings(s); }
            let rules: Vec<Rule> = self.rules.values().cloned().collect();
            if rules.is_empty() {
                kit::section(ui, "Tus reglas", |rows| rows.full(|ui| { if kit::empty_state(ui, Icon::List, "Sin reglas todavía", "Elige una app y ponle un límite de subida, un bloqueo, una prioridad o un horario. Las reglas se vuelven a aplicar solas al abrir Grifo.", Some("Nueva regla")) { new = true; } }));
            } else {
                let tex = self.textures(ui.ctx(), rules.iter().map(|r| r.path.clone()));
                let mut edit: Option<Rule> = None;
                let mut del: Option<Rule> = None;
                let mut save: Option<Rule> = None;
                kit::section(ui, &format!("Tus reglas ({})", rules.len()), |rows| {
                    for r in &rules {
                        let active = r.enabled && store::schedule_active(r, &now);
                        rows.full(|ui| {
                            ui.horizontal(|ui| {
                                let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                                paint_icon(ui, ir, &r.app, tex.get(&r.path).and_then(|t| t.as_ref()));
                                ui.add_space(sp(1.0));
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 1.0;
                                    ui.horizontal(|ui| {
                                        kit::label(ui, &r.app, th::SM, tk.foreground);
                                        if r.sched_on { kit::badge(ui, &format!("{}–{}", r.from, r.to), if active { tk.success } else { tk.faint }); }
                                        if !r.enabled { kit::badge(ui, "Pausada", tk.faint); } else if !active { kit::badge(ui, "Fuera de horario", tk.faint); }
                                    });
                                    kit::label(ui, r.summary(), th::XS, tk.muted_fg);
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if kit::icon_button(ui, Icon::Trash, "Borrar regla").clicked() { del = Some(r.clone()); }
                                    if kit::icon_button(ui, Icon::Edit, "Editar").clicked() { edit = Some(r.clone()); }
                                    let mut on = r.enabled;
                                    if kit::switch(ui, &mut on).on_hover_text(crate::i18n::tr(if on { "Pausar regla" } else { "Activar regla" })).changed() { let mut x = r.clone(); x.enabled = on; save = Some(x); }
                                });
                            });
                        });
                    }
                });
                if let Some(r) = edit { self.dialog = Some(Dialog::Rule(r, true)); }
                if let Some(r) = save { core().set_rule(r); }
                if let Some(r) = del { self.dialog = Some(Dialog::Confirm("Borrar regla".into(), format!("Se quitan las reglas de {} y Windows deja de aplicarlas.", r.app), ConfirmAct::DeleteRule(r.path))); }
            }
            kit::section(ui, "Cómo funcionan", |rows| {
                rows.note("Subida: límite real con QoS de Windows (New-NetQosPolicy). Bajada: Windows no permite limitarla por app con QoS; el valor queda guardado y marcado como no aplicado.");
                rows.note("Horario: la regla solo actúa entre las horas y días que elijas; fuera de ese tramo se retira sola. El motor comprueba cada segundo y medio, también con Grifo en la bandeja.");
                rows.note("Al abrir Grifo como administrador se limpian las reglas viejas de Grifo en Windows y se vuelven a aplicar las guardadas.");
            });
        });
        if new { self.dialog = Some(Dialog::Pick(Pick::Rule, String::new())); }
    }

    // =================== Bloqueador ===================
    pub fn page_bloqueador(&mut self, ui: &mut Ui) {
        let tk = t();
        kit::page_header(ui, "Bloqueador", Page::Bloqueador.about(), |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut s = self.settings.clone();
            kit::section(ui, "", |rows| {
                rows.switch_row("Bloqueador activado", "Apagado, Windows deja pasar a todas (las decisiones se conservan).", &mut s.blocker_on);
                rows.row("Cuando una app nueva quiere conectarse", ["Se permite y queda anotada.", "Queda bloqueada hasta que elijas Permitir o Bloquear.", "Se bloquea sola; puedes permitirla después."][s.blocker_mode.min(2)], |ui| {
                    kit::segmented(ui, &mut s.blocker_mode, &["Permitir", "Preguntar", "Denegar"]);
                });
                rows.switch_row("No tocar las apps de Windows", "Las de C:\\Windows y Defender siempre se permiten.", &mut s.exempt_system);
                rows.note("Grifo detecta una app nueva en la lectura siguiente (unos 1,5 s), así que puede llegar a abrir alguna conexión antes del bloqueo. La primera vez, todas las apps que ya usan la red se dan por permitidas.");
            });
            if s != self.settings { core().update_settings(s); }
            let pending = self.pending.clone();
            if !pending.is_empty() {
                let mut dec: Option<(String, bool)> = None;
                kit::section(ui, &format!("Esperando tu decisión ({})", pending.len()), |rows| {
                    for (p, n) in &pending {
                        rows.row(n, &backend::short_path(p, 70), |ui| {
                            if kit::button(ui, Btn::Danger, Some(Icon::Ban), "Bloquear").clicked() { dec = Some((p.clone(), false)); }
                            if kit::button(ui, Btn::Primary, Some(Icon::Check), "Permitir").clicked() { dec = Some((p.clone(), true)); }
                        });
                    }
                });
                if let Some((p, allow)) = dec { core().decide(&p, allow); }
            }
            // Bloqueadas: por regla o por el bloqueador
            let mut blocked: Vec<(String, String, &str)> = self.known.iter().filter(|(_, k)| k.decision == 1).map(|(p, k)| (p.clone(), k.app.clone(), "Denegada por el bloqueador")).collect();
            for r in self.rules.values().filter(|r| r.blocked) { if !blocked.iter().any(|b| b.0 == r.path) { blocked.push((r.path.clone(), r.app.clone(), "Bloqueada por una regla")); } }
            let mut allow: Option<String> = None;
            kit::section(ui, &format!("Bloqueadas ({})", blocked.len()), |rows| {
                if blocked.is_empty() { rows.note("Ninguna app bloqueada. Bloquea una desde Actividad o con el modo Denegar."); }
                for (p, n, why) in &blocked {
                    rows.row(n, &format!("{why} · {}", backend::short_path(p, 54)), |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::Check), "Permitir").clicked() { allow = Some(p.clone()); } });
                }
            });
            if let Some(p) = allow {
                if let Some(mut r) = self.rules.get(&p).cloned() { r.blocked = false; self.save_rule(r); }
                if self.known.get(&p).map(|k| k.decision != 0).unwrap_or(false) { core().decide(&p, true); }
            }
            let recent: Vec<(String, String)> = { let mut v: Vec<(String, String, String)> = self.known.iter().filter(|(_, k)| k.decision == 0).map(|(p, k)| (k.first_seen.clone(), p.clone(), k.app.clone())).collect(); v.sort_by(|a, b| b.0.cmp(&a.0)); v.into_iter().take(8).map(|x| (x.1, x.2)).collect() };
            let mut block: Option<(String, String)> = None;
            kit::section(ui, &format!("Permitidas ({} conocidas)", self.known.values().filter(|k| k.decision == 0).count()), |rows| {
                for (p, n) in &recent {
                    let seen = self.known.get(p).map(|k| k.first_seen.clone()).unwrap_or_default();
                    rows.row(n, &format!("Vista por primera vez el {seen}"), |ui| { if kit::button(ui, Btn::Secondary, Some(Icon::Ban), "Bloquear").clicked() { block = Some((p.clone(), n.clone())); } });
                }
                if recent.is_empty() { rows.note("Grifo anota aquí cada app que usa la red."); }
            });
            if let Some((p, n)) = block { let mut r = self.rule_for_path(&p, &n); r.blocked = true; self.save_rule(r); }
            let _ = tk;
        });
    }

    // =================== Prioridades ===================
    pub fn page_prioridades(&mut self, ui: &mut Ui) {
        let tk = t();
        kit::page_header(ui, "Prioridades", Page::Prioridades.about(), |_| {});
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let mut s = self.settings.clone();
            kit::section(ui, "", |rows| {
                rows.switch_row("Motor de prioridades", "Crítica = DSCP 46 (EF) · Alta = 34 (AF41) · Normal = sin marca · Baja = 8 (CS1).", &mut s.prio_on);
                rows.note("La prioridad marca los paquetes de cada app con DSCP mediante QoS de Windows. Ayuda cuando tu router o red respetan DSCP (muchos routers con QoS/WMM lo hacen); si no, la marca no cambia nada.");
            });
            if s != self.settings { core().update_settings(s); }
            let cols = store::PRIORITIES;
            let w = (ui.available_width() - sp(3.0) * 3.0) / 4.0;
            let mut change: Option<(String, String, String)> = None;
            let mut add: Option<String> = None;
            let keys: Vec<String> = self.rules.keys().cloned().collect();
            let tex = self.textures(ui.ctx(), keys.into_iter());
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = sp(3.0);
                for p in cols {
                    let color = match p { "Crítica" => tk.destructive, "Alta" => tk.warning, "Normal" => tk.muted_fg, _ => tk.faint };
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        let desc = match p { "Crítica" => "Juegos y llamadas: pasan primero", "Alta" => "Navegador y trabajo", "Normal" => "Todo lo demás", _ => "Descargas y copias: ceden" };
                        kit::card_frame().inner_margin(egui::Margin::same(sp(3.0))).show(ui, |ui| {
                            ui.set_width(w - sp(6.0));
                            ui.set_min_height(240.0);
                            ui.horizontal(|ui| { let (d, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover()); ui.painter().circle_filled(d.center(), 4.0, color); kit::semi(ui, p, th::SM, tk.foreground); });
                            kit::label(ui, desc, th::XS, tk.muted_fg);
                            ui.add_space(sp(2.0));
                            let apps: Vec<Rule> = self.rules.values().filter(|r| r.priority == p).cloned().collect();
                            if p == "Normal" { kit::wrap_muted(ui, "Las apps sin prioridad propia quedan aquí."); }
                            for r in &apps {
                                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 30.0), Sense::click());
                                kit::hover_fill(ui, &resp, Id::new(("prio", &r.path)), th::RADIUS, Color32::TRANSPARENT);
                                paint_icon(ui, Rect::from_center_size(pos2(row.left() + 12.0, row.center().y), Vec2::splat(18.0)), &r.app, tex.get(&r.path).and_then(|t| t.as_ref()));
                                kit::cell_text(ui, Rect::from_min_max(pos2(row.left() + 28.0, row.top()), pos2(row.right() - 20.0, row.bottom())), &r.app, tk.foreground);
                                icons::paint(ui.painter(), Rect::from_center_size(pos2(row.right() - 10.0, row.center().y), Vec2::splat(12.0)), Icon::ChevronDown, tk.faint);
                                resp.context_menu(|ui| {
                                    for q in store::PRIORITIES { if q != p && kit::menu_item(ui, Some(Icon::Bars), &format!("Mover a {q}"), "", false).clicked() { change = Some((r.path.clone(), r.app.clone(), q.into())); ui.close_menu(); } }
                                });
                                if resp.clicked() { change = Some((r.path.clone(), r.app.clone(), store::PRIORITIES[(cols.iter().position(|x| *x == p).unwrap_or(2) + 1) % 4].into())); }
                            }
                            ui.add_space(sp(1.0));
                            if p != "Normal" && kit::button(ui, Btn::Ghost, Some(Icon::Plus), "Añadir app").clicked() { add = Some(p.to_string()); }
                        });
                    });
                }
            });
            kit::wrap_muted(ui, "Clic en una app la pasa a la siguiente prioridad; clic derecho para elegir.");
            if let Some((path, app, prio)) = change { let mut r = self.rule_for_path(&path, &app); r.priority = prio; self.save_rule(r); }
            if let Some(p) = add { self.dialog = Some(Dialog::Pick(Pick::Priority(p), String::new())); }
        });
    }

    // =================== Cuotas ===================
    pub fn page_cuotas(&mut self, ui: &mut Ui) {
        let tk = t();
        let mut new = false;
        kit::page_header(ui, "Cuotas", Page::Cuotas.about(), |ui| { new = kit::button(ui, Btn::Primary, Some(Icon::Plus), "Nueva cuota").clicked(); });
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let quotas: Vec<Quota> = self.quotas.values().cloned().collect();
            if quotas.is_empty() {
                if kit::empty_state(ui, Icon::Gauge, "Sin cuotas", "Una cuota cuenta lo que descarga y envía una app cada día o cada mes (medido con ETW). Al llegar al tope, Grifo limita su subida, la bloquea o solo te avisa. Se reinicia sola al empezar el periodo.", Some("Nueva cuota")) { new = true; }
                return;
            }
            let tex = self.textures(ui.ctx(), quotas.iter().map(|q| q.path.clone()));
            let mut edit = None; let mut del = None; let mut reset = None;
            kit::section(ui, &format!("Tus cuotas ({})", quotas.len()), |rows| {
                for q in &quotas {
                    rows.full(|ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
                            paint_icon(ui, ir, &q.app, tex.get(&q.path).and_then(|t| t.as_ref()));
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                ui.horizontal(|ui| { kit::label(ui, &q.app, th::SM, tk.foreground); if q.triggered { kit::badge(ui, "Alcanzada", tk.warning); } });
                                kit::label(ui, format!("{} de {} {} · al llegar: {}", fmt_bytes(q.used), fmt_bytes(q.limit_bytes()), if q.period == 0 { "hoy" } else { "este mes" }, store::QUOTA_ACTIONS[q.action.min(2)].to_lowercase()), th::XS, tk.muted_fg);
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if kit::icon_button(ui, Icon::Trash, "Borrar cuota").clicked() { del = Some(q.clone()); }
                                if kit::icon_button(ui, Icon::Edit, "Editar").clicked() { edit = Some(q.clone()); }
                                if kit::icon_button(ui, Icon::Refresh, "Reiniciar el contador").clicked() { reset = Some(q.path.clone()); }
                            });
                        });
                        let frac = if q.limit_mb > 0 { q.used as f32 / q.limit_bytes() as f32 } else { 0.0 };
                        kit::progress(ui, frac, if frac >= 1.0 { tk.destructive } else if frac > 0.8 { tk.warning } else { tk.primary });
                    });
                }
            });
            kit::wrap_muted(ui, "El consumo se cuenta aunque Grifo esté en la bandeja. Necesita administrador para medir por app.");
            if let Some(q) = edit { self.dialog = Some(Dialog::Quota(q, true)); }
            if let Some(q) = del { self.dialog = Some(Dialog::Confirm("Borrar cuota".into(), format!("La cuota de {} deja de contar y se retira su acción.", q.app), ConfirmAct::DeleteQuota(q.path))); }
            if let Some(p) = reset { core().reset_quota(&p); }
        });
        if new { self.dialog = Some(Dialog::Pick(Pick::Quota, String::new())); }
    }

    // =================== Estadísticas ===================
    fn stats_days(&mut self) -> Vec<store::DayStats> {
        let n = match self.stats_period { 0 => 1, 1 => 7, _ => 30 };
        let fresh = self.stats_cache.as_ref().map(|(p, at, _)| *p == self.stats_period && at.elapsed() < Duration::from_secs(15)).unwrap_or(false);
        if !fresh {
            let today = store::now().day_number();
            let days: Vec<store::DayStats> = (0..n).rev().map(|k| store::load_day(&store::Now::key_of(today - k as i64))).collect();
            self.stats_cache = Some((self.stats_period, Instant::now(), days));
        }
        let mut days = self.stats_cache.as_ref().map(|c| c.2.clone()).unwrap_or_default();
        if let Some(last) = days.last_mut() { *last = self.today.clone(); }
        days
    }
    pub fn page_estadisticas(&mut self, ui: &mut Ui) {
        let tk = t();
        let mut period = self.stats_period;
        kit::page_header(ui, "Estadísticas", Page::Estadisticas.about(), |ui| { kit::segmented(ui, &mut period, &["Hoy", "7 días", "30 días"]); });
        if period != self.stats_period { self.stats_period = period; self.stats_cache = None; }
        if !self.settings.stats_on {
            if kit::empty_state(ui, Icon::Chart, "Las estadísticas están apagadas", "Actívalas en Ajustes › Estadísticas para guardar el consumo de cada día en este equipo.", Some("Activar")) {
                let mut s = self.settings.clone(); s.stats_on = true; core().update_settings(s);
            }
            return;
        }
        let days = self.stats_days();
        let (rx, tx): (u64, u64) = (days.iter().map(|d| d.total[0]).sum(), days.iter().map(|d| d.total[1]).sum());
        let lan: u64 = days.iter().map(|d| d.lan[0] + d.lan[1]).sum();
        let mut per: HashMap<String, (String, u64, u64)> = HashMap::new();
        for d in &days { for (p, a) in &d.apps { let e = per.entry(p.clone()).or_insert((a.app.clone(), 0, 0)); e.1 += a.rx; e.2 += a.tx; } }
        let mut top: Vec<(String, (String, u64, u64))> = per.into_iter().collect();
        top.sort_by(|a, b| (b.1 .1 + b.1 .2).cmp(&(a.1 .1 + a.1 .2)));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = (ui.available_width() - sp(3.0) * 3.0) / 4.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = sp(3.0);
                kit::stat_tile(ui, w, Icon::Down, "Descargado", &fmt_bytes(rx), ["hoy", "últimos 7 días", "últimos 30 días"][self.stats_period], tk.dl);
                kit::stat_tile(ui, w, Icon::Up, "Enviado", &fmt_bytes(tx), ["hoy", "últimos 7 días", "últimos 30 días"][self.stats_period], tk.ul);
                kit::stat_tile(ui, w, Icon::Lan, "Red local", &fmt_bytes(lan), "incluido en el total", tk.success);
                kit::stat_tile(ui, w, Icon::Apps, "Aplicaciones", &top.len().to_string(), "con tráfico", tk.primary);
            });
            ui.add_space(sp(3.0));
            let (values, labels): (Vec<[u64; 2]>, Vec<String>) = if self.stats_period == 0 {
                (self.today.hours.clone(), (0..24).map(|h| format!("{h:02}h")).collect())
            } else {
                (days.iter().map(|d| d.total).collect(), days.iter().map(|d| d.day.get(5..).unwrap_or("").replace('-', "/")).collect())
            };
            kit::section(ui, if self.stats_period == 0 { "Por hora" } else { "Por día" }, |rows| {
                rows.full(|ui| {
                    ui.horizontal(|ui| { legend(ui, tk.dl, "Bajada"); legend(ui, tk.ul, "Subida"); });
                    kit::bar_chart(ui, 190.0, &values, &labels);
                });
            });
            let total = (rx + tx).max(1);
            let tex = self.textures(ui.ctx(), top.iter().take(15).map(|x| x.0.clone()));
            kit::section(ui, "Aplicaciones que más consumen", |rows| {
                if top.is_empty() { rows.note(if self.snap.etw_ok || self.snap.demo { "Todavía no hay datos de este periodo." } else { "Sin medición por app: abre Grifo como administrador." }); }
                for (p, (n, r, x)) in top.iter().take(15) {
                    rows.full(|ui| {
                        ui.horizontal(|ui| {
                            let (ir, _) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::hover());
                            paint_icon(ui, ir, n, tex.get(p).and_then(|t| t.as_ref()));
                            kit::label(ui, n, th::SM - 0.5, tk.foreground);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                kit::label(ui, format!("{:.0} %", (r + x) as f32 * 100.0 / total as f32), th::XS, tk.faint);
                                ui.add_space(sp(2.0));
                                kit::label(ui, format!("Bajada {} · Subida {}", fmt_bytes(*r), fmt_bytes(*x)), th::XS, tk.muted_fg);
                            });
                        });
                        kit::progress(ui, (r + x) as f32 / top[0].1 .1.saturating_add(top[0].1 .2).max(1) as f32, tk.primary);
                    });
                }
            });
            ui.horizontal(|ui| {
                if kit::button(ui, Btn::Secondary, Some(Icon::Folder), "Abrir los datos (JSON por día)").clicked() { crate::system::open_folder(&store::data_dir().join("stats")); }
                kit::label(ui, format!("Se conservan {} días.", self.settings.history_days), th::XS, tk.muted_fg);
            });
        });
    }

    // =================== Historial ===================
    pub fn page_historial(&mut self, ui: &mut Ui) {
        let tk = t();
        let today_n = store::now().day_number();
        let day = store::Now::key_of(today_n + self.hist_day);
        let mut shift = 0i64;
        kit::page_header(ui, "Historial", Page::Historial.about(), |ui| {
            if kit::button(ui, Btn::Secondary, None, "Hoy").clicked() { shift = -self.hist_day; }
            ui.add_enabled_ui(self.hist_day < 0, |ui| { if kit::icon_button(ui, Icon::ArrowRight, "Día siguiente").clicked() { shift = 1; } });
            kit::semi(ui, if self.hist_day == 0 { format!("Hoy · {day}") } else { day.clone() }, th::SM, tk.foreground);
            if kit::icon_button(ui, Icon::ArrowLeft, "Día anterior").clicked() { shift = -1; }
        });
        if shift != 0 { self.hist_day = (self.hist_day + shift).min(0); self.hist_cache = None; return; }
        if !self.settings.history_on {
            if kit::empty_state(ui, Icon::Clock, "El historial está apagado", "Actívalo para guardar cada conexión nueva (app, destino, zona y si se permitió) en un CSV por día.", Some("Activar")) {
                let mut s = self.settings.clone(); s.history_on = true; core().update_settings(s);
            }
            return;
        }
        let fresh = self.hist_cache.as_ref().map(|(d, at, _)| *d == day && at.elapsed() < Duration::from_secs(4)).unwrap_or(false);
        if !fresh {
            let mut rows = store::read_history(&day);
            if self.hist_day == 0 { rows.extend(core().hist_buf.iter().cloned()); }
            rows.reverse();
            self.hist_cache = Some((day.clone(), Instant::now(), rows));
        }
        let all = self.hist_cache.as_ref().map(|c| c.2.clone()).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = sp(1.5);
            let counts = [all.len(), all.iter().filter(|e| e.zone == "Internet").count(), all.iter().filter(|e| e.zone == "Red local").count(), all.iter().filter(|e| e.action.starts_with("bloq")).count()];
            for (i, n) in ["Todas", "Internet", "Red local", "Bloqueadas"].iter().enumerate() {
                if kit::chip(ui, n, self.hist_zone == i, [None, Some(tk.ul), Some(tk.success), Some(tk.destructive)][i], Some(counts[i])).clicked() { self.hist_zone = i; }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::button(ui, Btn::Secondary, Some(Icon::Folder), "Abrir CSV").clicked() { crate::system::open_folder(&store::data_dir().join("history")); }
            });
        });
        ui.add_space(sp(2.0));
        let q = self.hist_search.to_lowercase();
        let list: Vec<store::HistEntry> = all.into_iter().filter(|e| {
            let z = match self.hist_zone { 1 => e.zone == "Internet", 2 => e.zone == "Red local", 3 => e.action.starts_with("bloq"), _ => true };
            z && (q.is_empty() || e.app.to_lowercase().contains(&q) || e.remote.contains(&q) || e.path.to_lowercase().contains(&q))
        }).collect();
        if list.is_empty() {
            kit::empty_state(ui, Icon::Clock, "Sin conexiones registradas", if self.hist_day == 0 { "Las conexiones nuevas aparecen aquí en cuanto se abren." } else { "Ese día no hay registro (o ya se borró por antigüedad)." }, None);
            return;
        }
        let width = ui.available_width();
        let cols = [("Hora", 84.0), ("Aplicación", (width - 84.0 - 70.0 - 260.0 - 100.0 - 170.0).max(160.0)), ("Protocolo", 70.0), ("Destino", 260.0), ("Zona", 100.0), ("Acción", 170.0)];
        let widths: Vec<f32> = cols.iter().map(|c| c.1).collect();
        kit::table_header(ui, &cols);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show_rows(ui, th::row_h() + 1.0, list.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for (i, e) in list[range.clone()].iter().enumerate() {
                kit::table_row(ui, Id::new(("hist", range.start + i)), &widths, false, |ui, c, r| match c {
                    0 => kit::cell_text(ui, r, &e.time, tk.muted_fg),
                    1 => kit::cell_text(ui, r, &e.app, tk.foreground),
                    2 => kit::cell_text(ui, r, &e.proto, tk.muted_fg),
                    3 => kit::cell_text(ui, r, &e.remote, tk.foreground),
                    4 => kit::cell_text(ui, r, &e.zone, if e.zone == "Red local" { tk.success } else { tk.ul }),
                    _ => kit::cell_text(ui, r, &e.action, if e.action.starts_with("bloq") { tk.destructive } else { tk.muted_fg }),
                });
            }
        });
    }

    // =================== Diálogos ===================
    pub fn dialogs(&mut self, ctx: &egui::Context) {
        let Some(d) = self.dialog.clone() else { return };
        let tk = t();
        let mut next: Option<Option<Dialog>> = None; // Some(None) = cerrar
        match d {
            Dialog::Rule(mut r, exists) => {
                let mut save = false; let mut delete = false;
                let open = kit::dialog(ctx, "rule", &format!("Reglas de {}", r.app), 560.0, |ui| {
                    kit::label(ui, backend::short_path(&r.path, 80), th::XS, tk.faint);
                    ui.add_space(sp(2.0));
                    kit::section(ui, "", |rows| {
                        rows.switch_row("Bloquear la aplicación", "Firewall de Windows, entrada y salida", &mut r.blocked);
                        rows.row("Límite de subida", "Real, con QoS. 0 = sin límite", |ui| { kit::number_field(ui, "ul", &mut r.ul_kbps, 70.0, "kbps"); });
                        rows.full(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.spacing_mut().item_spacing.x = sp(1.5);
                                for (t, v) in [("Sin límite", 0u64), ("256 kbps", 256), ("512 kbps", 512), ("1 Mbps", 1000), ("5 Mbps", 5000), ("20 Mbps", 20000)] {
                                    if kit::chip(ui, t, r.ul_kbps == v, None, None).clicked() { r.ul_kbps = v; }
                                }
                            });
                        });
                        rows.row("Límite de bajada", "Real, con el driver incluido, también con VPN: se frena dentro del túnel. Pide administrador. 0 = sin límite", |ui| { kit::number_field(ui, "dl", &mut r.dl_kbps, 70.0, "kbps"); });
                        rows.row("Prioridad", "Marca DSCP del tráfico de la app", |ui| {
                            let mut i = store::PRIORITIES.iter().position(|p| *p == r.priority).unwrap_or(2);
                            if kit::segmented(ui, &mut i, &store::PRIORITIES) { r.priority = store::PRIORITIES[i].into(); }
                        });
                    });
                    kit::section(ui, "Horario", |rows| {
                        rows.switch_row("Solo en un horario", "Fuera del tramo, la regla se retira sola", &mut r.sched_on);
                        if r.sched_on {
                            rows.row("Desde – hasta", "Formato 24 h. Puede cruzar la medianoche", |ui| {
                                kit::field(ui, &mut r.to, "Hasta", 76.0, None);
                                kit::label(ui, "–", th::SM, tk.muted_fg);
                                kit::field(ui, &mut r.from, "Desde", 76.0, None);
                            });
                            rows.full(|ui| {
                                ui.horizontal(|ui| {
                                    kit::label(ui, "Días", th::SM, tk.foreground);
                                    ui.add_space(sp(2.0));
                                    for (i, d) in store::DAYS.iter().enumerate() { if kit::chip(ui, d, r.days[i], None, None).clicked() { r.days[i] = !r.days[i]; } }
                                });
                            });
                            if store::parse_hm(&r.from).is_none() || store::parse_hm(&r.to).is_none() { rows.note("Escribe las horas como 08:00 o 22:30."); }
                        }
                        rows.switch_row("Regla activa", "Pausada, se conserva pero no actúa", &mut r.enabled);
                    });
                    let mut keep = true;
                    ui.horizontal(|ui| {
                        if exists && kit::button(ui, Btn::Danger, Some(Icon::Trash), "Borrar regla").clicked() { delete = true; }
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.spacing_mut().item_spacing.x = sp(2.0);
                            if kit::button(ui, Btn::Primary, Some(Icon::Check), "Guardar").clicked() { save = true; }
                            if kit::button(ui, Btn::Secondary, None, "Cancelar").clicked() { keep = false; }
                        });
                    });
                    keep
                });
                if save { if store::parse_hm(&r.from).is_none() { r.from = "08:00".into(); } if store::parse_hm(&r.to).is_none() { r.to = "22:00".into(); } self.save_rule(r); next = Some(None); }
                else if delete { core().remove_rule(&r.path); next = Some(None); }
                else if !open { next = Some(None); } else { next = Some(Some(Dialog::Rule(r, exists))); }
            }
            Dialog::Quota(mut q, exists) => {
                let mut save = false;
                let open = kit::dialog(ctx, "quota", &format!("Cuota de {}", q.app), 520.0, |ui| {
                    kit::section(ui, "", |rows| {
                        rows.row("Tope", "Bajada + subida de la app", |ui| { kit::number_field(ui, "quota", &mut q.limit_mb, 80.0, "MB"); });
                        rows.full(|ui| { ui.horizontal_wrapped(|ui| { ui.spacing_mut().item_spacing.x = sp(1.5);
                            for (t, v) in [("500 MB", 500u64), ("1 GB", 1024), ("5 GB", 5120), ("10 GB", 10240), ("50 GB", 51200)] { if kit::chip(ui, t, q.limit_mb == v, None, None).clicked() { q.limit_mb = v; } } }); });
                        rows.row("Periodo", "El contador vuelve a cero al empezar", |ui| { kit::segmented(ui, &mut q.period, &["Por día", "Por mes"]); });
                        rows.row("Al llegar al tope", "", |ui| { kit::segmented(ui, &mut q.action, &["Limitar", "Bloquear", "Avisar"]); });
                        rows.note(match q.action { 0 => "Limita la subida a 512 kbps hasta que empiece el periodo siguiente.", 1 => "Bloquea la app en el firewall hasta el periodo siguiente.", _ => "Solo avisa (en Grifo y en la bandeja)." });
                        if exists { rows.note(&format!("Llevas {} en este periodo.", fmt_bytes(q.used))); }
                    });
                    let mut keep = true;
                    kit::dialog_buttons(ui, |ui| {
                        if kit::button(ui, Btn::Primary, Some(Icon::Check), "Guardar").clicked() { save = true; }
                        if kit::button(ui, Btn::Secondary, None, "Cancelar").clicked() { keep = false; }
                    });
                    keep
                });
                if save { if q.limit_mb == 0 { q.limit_mb = 1024; } core().set_quota(q); next = Some(None); }
                else if !open { next = Some(None); } else { next = Some(Some(Dialog::Quota(q, exists))); }
            }
            Dialog::Filter(mut f, idx) => {
                let mut save = false;
                let open = kit::dialog(ctx, "filter", if idx.is_some() { "Editar filtro" } else { "Nuevo filtro" }, 520.0, |ui| {
                    kit::section(ui, "", |rows| {
                        rows.row("Nombre", "Así aparece el chip en Actividad", |ui| { kit::field(ui, &mut f.name, "Por ejemplo, Juegos", 200.0, None); });
                        rows.row("Condición", "", |ui| {
                            egui::ComboBox::from_id_salt("ffield").width(200.0).selected_text(crate::i18n::tr(store::FILTER_FIELDS[f.field.min(4)])).show_ui(ui, |ui| {
                                for (i, n) in store::FILTER_FIELDS.iter().enumerate() { ui.selectable_value(&mut f.field, i, crate::i18n::tr(n)); }
                            });
                        });
                        if f.field == 4 {
                            rows.row("Zona", "", |ui| { let mut z = if f.value.to_lowercase().contains("local") { 1 } else { 0 }; kit::segmented(ui, &mut z, &["Internet", "Red local"]); f.value = ["Internet", "Red local"][z].into(); });
                        } else {
                            rows.row("Valor", ["Parte del nombre", "Parte de la ruta", "Por ejemplo 142.250.", "Por ejemplo 443", ""][f.field.min(4)], |ui| { kit::field(ui, &mut f.value, "Valor", 200.0, None); });
                        }
                        let n = self.snap.apps.iter().filter(|a| self.matches_filter(a, &f)).count();
                        rows.note(&format!("Ahora coinciden {n} apps."));
                    });
                    let mut keep = true;
                    kit::dialog_buttons(ui, |ui| {
                        ui.add_enabled_ui(!f.name.trim().is_empty(), |ui| { if kit::button(ui, Btn::Primary, Some(Icon::Check), "Guardar").clicked() { save = true; } });
                        if kit::button(ui, Btn::Secondary, None, "Cancelar").clicked() { keep = false; }
                    });
                    keep
                });
                if save {
                    let mut s = self.settings.clone();
                    match idx { Some(i) if i < s.filters.len() => s.filters[i] = f, _ => { s.filters.push(f); self.filter = 4 + s.filters.len(); } }
                    core().update_settings(s);
                    next = Some(None);
                } else if !open { next = Some(None); } else { next = Some(Some(Dialog::Filter(f, idx))); }
            }
            Dialog::Pick(purpose, mut q) => {
                let mut picked: Option<(String, String)> = None;
                let title = match &purpose { Pick::Rule => "Nueva regla · elige la app".to_string(), Pick::Quota => "Nueva cuota · elige la app".to_string(), Pick::Priority(p) => format!("Prioridad {p} · elige la app") };
                let all = self.all_apps();
                let tex = self.textures(ctx, all.iter().map(|x| x.0.clone()));
                let open = kit::dialog(ctx, "pick", &title, 520.0, |ui| {
                    kit::field(ui, &mut q, "Buscar aplicación", ui.available_width(), Some(Icon::Search)).request_focus();
                    ui.add_space(sp(2.0));
                    let ql = q.to_lowercase();
                    let list: Vec<&(String, String)> = all.iter().filter(|(p, n)| ql.is_empty() || n.to_lowercase().contains(&ql) || p.to_lowercase().contains(&ql)).collect();
                    egui::ScrollArea::vertical().max_height(340.0).show(ui, |ui| {
                        if list.is_empty() { kit::muted(ui, "Ninguna app coincide. Abre la app para que use la red y vuelve a buscar."); }
                        for (p, n) in list {
                            let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                            kit::hover_fill(ui, &resp, Id::new(("pick", p)), th::RADIUS, Color32::TRANSPARENT);
                            paint_icon(ui, Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), Vec2::splat(22.0)), n, tex.get(p).and_then(|t| t.as_ref()));
                            ui.painter().text(pos2(r.left() + 40.0, r.center().y - 8.0), Align2::LEFT_CENTER, n, th::font(th::SM), tk.foreground);
                            ui.painter().text(pos2(r.left() + 40.0, r.center().y + 9.0), Align2::LEFT_CENTER, backend::short_path(p, 64), th::font(th::XXS), tk.faint);
                            if resp.clicked() { picked = Some((p.clone(), n.clone())); }
                        }
                    });
                    true
                });
                if let Some((p, n)) = picked {
                    next = Some(match purpose {
                        Pick::Rule => Some(Dialog::Rule(self.rule_for_path(&p, &n), self.rules.contains_key(&p))),
                        Pick::Quota => Some(Dialog::Quota(self.quotas.get(&p).cloned().unwrap_or_else(|| Quota { app: n.clone(), path: p.clone(), limit_mb: 1024, period: 1, ..Default::default() }), self.quotas.contains_key(&p))),
                        Pick::Priority(pr) => { let mut r = self.rule_for_path(&p, &n); r.priority = pr; self.save_rule(r); None }
                    });
                } else if !open { next = Some(None); } else { next = Some(Some(Dialog::Pick(purpose, q))); }
            }
            Dialog::Confirm(title, body, act) => {
                let mut yes = false;
                let open = kit::dialog(ctx, "confirm", &title, 440.0, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(crate::i18n::tr_dyn(&body)).size(th::SM).color(tk.muted_fg)).wrap());
                    let mut keep = true;
                    kit::dialog_buttons(ui, |ui| {
                        if kit::button(ui, Btn::Danger, Some(Icon::Trash), &title).clicked() { yes = true; }
                        if kit::button(ui, Btn::Secondary, None, "Cancelar").clicked() { keep = false; }
                    });
                    keep
                });
                if yes {
                    match act {
                        ConfirmAct::DeleteRule(p) => core().remove_rule(&p),
                        ConfirmAct::DeleteQuota(p) => core().remove_quota(&p),
                        ConfirmAct::ClearStats => {
                            let _ = std::fs::remove_dir_all(store::data_dir().join("stats"));
                            let _ = std::fs::remove_dir_all(store::data_dir().join("history"));
                            let mut c = core(); let day = c.today.day.clone(); c.today = store::DayStats { day, ..Default::default() }; c.hist_buf.clear();
                            c.notify("Estadísticas e historial borrados.", false);
                            self.stats_cache = None; self.hist_cache = None;
                        }
                    }
                    next = Some(None);
                } else if !open { next = Some(None); }
            }
            Dialog::Ask(path, name) => {
                let mut dec: Option<bool> = None; let mut later = false;
                let tex = self.app_texture(ctx, &path);
                let open = kit::dialog(ctx, "ask", "Una app nueva quiere conectarse", 480.0, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                        paint_icon(ui, r, &name, tex.as_ref());
                        ui.vertical(|ui| { kit::semi(ui, &name, 16.0, tk.foreground); kit::label(ui, backend::short_path(&path, 60), th::XS, tk.faint); });
                    });
                    ui.add_space(sp(2.0));
                    kit::wrap_muted(ui, "Está bloqueada mientras decides (modo Preguntar del bloqueador).");
                    let mut keep = true;
                    kit::dialog_buttons(ui, |ui| {
                        if kit::button(ui, Btn::Primary, Some(Icon::Check), "Permitir").clicked() { dec = Some(true); }
                        if kit::button(ui, Btn::Danger, Some(Icon::Ban), "Bloquear").clicked() { dec = Some(false); }
                        if kit::button(ui, Btn::Ghost, None, "Más tarde").clicked() { later = true; }
                    });
                    keep &= !later;
                    keep
                });
                if let Some(allow) = dec { core().decide(&path, allow); next = Some(None); }
                else if !open || later { self.snoozed.push(path); next = Some(None); }
            }
        }
        if let Some(n) = next { self.dialog = n; }
    }
}

fn speed_pill(ui: &mut Ui, ic: Icon, text: &str, color: Color32) {
    let tk = t();
    egui::Frame::none().fill(alpha(color, 0.10)).rounding(th::r(th::PILL)).inner_margin(egui::Margin::symmetric(sp(2.5), sp(1.0))).show(ui, |ui| {
        ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = sp(1.0); icons::icon(ui, ic, 13.0, color); kit::semi(ui, text, th::SM, tk.foreground); });
    });
}
/// Chip de motor (Bloqueador/Limitador/Prioridades): punto verde o gris y clic para alternar.
fn engine_chip(ui: &mut Ui, name: &str, on: &mut bool) {
    let tk = t();
    if kit::chip(ui, name, *on, Some(if *on { tk.success } else { tk.faint }), None).on_hover_text(crate::i18n::tr(if *on { "Activo · clic para pausar" } else { "En pausa · clic para activar" })).clicked() { *on = !*on; }
}
/// Velocidad con su flecha dibujada (nunca un glifo de fuente).
fn speed_cell(ui: &Ui, r: Rect, ic: Icon, text: &str, color: Color32) {
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.left() + 6.0, r.center().y), Vec2::splat(11.0)), ic, color);
    kit::cell_text(ui, Rect::from_min_max(pos2(r.left() + 15.0, r.top()), r.max), text, color);
}
fn legend(ui: &mut Ui, color: Color32, text: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
    ui.painter().rect_filled(r.shrink(1.0), 2.0, color);
    kit::label(ui, text, th::XS, t().muted_fg);
    ui.add_space(sp(2.0));
}
