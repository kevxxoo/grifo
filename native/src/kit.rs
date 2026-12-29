//! Controles de Grifo con el aspecto de glint-kit (MIT): botones, chips, interruptor, segmentado,
//! campos, tarjetas de ajustes, filas, menús, diálogos, estados vacíos y gráficas.
use crate::i18n::{tr, tr_dyn};
use crate::icons::{self, Icon};
use crate::theme::{self as th, alpha, sp, t};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Id, Rect, Response, RichText, Rounding, Sense, Stroke, Ui, Vec2};

pub fn label(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(tr_dyn(&s.into())).size(size).color(color)).selectable(false))
}
pub fn semi(ui: &mut Ui, s: impl Into<String>, size: f32, color: Color32) -> Response {
    ui.add(egui::Label::new(RichText::new(tr_dyn(&s.into())).size(size).color(color).family(th::semi_family())).selectable(false))
}
pub fn muted(ui: &mut Ui, s: impl Into<String>) -> Response { label(ui, s, th::XS, t().muted_fg) }
pub fn wrap_muted(ui: &mut Ui, s: impl Into<String>) -> Response {
    ui.add(egui::Label::new(RichText::new(tr_dyn(&s.into())).size(th::XS).color(t().muted_fg)).wrap().selectable(false))
}

/// Relleno de hover/pulsado animado con los tiempos de Glint (entra 70 ms, sale 160 ms).
pub fn hover_fill(ui: &Ui, resp: &Response, id: Id, rounding: f32, base: Color32) {
    let k = ui.ctx().animate_bool_with_time(id.with("hv"), resp.hovered(), if resp.hovered() { th::hover_in() } else { th::hover_out() });
    let tk = t();
    if base != Color32::TRANSPARENT { ui.painter().rect_filled(resp.rect, rounding, base); }
    if k > 0.0 { ui.painter().rect_filled(resp.rect, rounding, tk.hover.gamma_multiply(k)); }
    if resp.is_pointer_button_down_on() { ui.painter().rect_filled(resp.rect, rounding, tk.pressed); }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Btn { Primary, Secondary, Ghost, Danger }

pub fn button(ui: &mut Ui, kind: Btn, ic: Option<Icon>, text: &str) -> Response {
    let text_owned = tr_dyn(text);
    let text = text_owned.as_str();
    let tk = t();
    let font = th::font(th::SM);
    let galley = ui.painter().layout_no_wrap(text.to_string(), font, Color32::WHITE);
    let iw = if ic.is_some() { 16.0 + if text.is_empty() { 0.0 } else { sp(2.0) } } else { 0.0 };
    let w = galley.size().x + iw + if text.is_empty() { sp(2.0) * 2.0 - 2.0 } else { sp(3.0) * 2.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(w.max(th::CONTROL_H), th::CONTROL_H), Sense::click());
    if !ui.is_rect_visible(rect) { return resp; }
    let (fill, fg, border) = match kind {
        Btn::Primary => (tk.primary, tk.primary_fg, Color32::TRANSPARENT),
        Btn::Secondary => (if tk.dark { tk.muted } else { tk.card }, tk.foreground, tk.border),
        Btn::Ghost => (Color32::TRANSPARENT, tk.foreground, Color32::TRANSPARENT),
        Btn::Danger => (alpha(tk.destructive, 0.12), tk.destructive, alpha(tk.destructive, 0.35)),
    };
    let enabled = ui.is_enabled();
    if kind == Btn::Secondary && enabled { th::paint_shadows(ui.painter(), rect, th::RADIUS, &th::raised()[..1]); }
    hover_fill(ui, &resp, resp.id, th::RADIUS, fill);
    if kind == Btn::Primary {
        let k = ui.ctx().animate_bool_with_time(resp.id.with("pl"), resp.hovered(), th::hover_in());
        if k > 0.0 { ui.painter().rect_filled(rect, th::RADIUS, alpha(Color32::WHITE, 0.08 * k)); }
    }
    if border != Color32::TRANSPARENT { ui.painter().rect_stroke(rect, th::RADIUS, Stroke::new(1.0_f32, border)); }
    if resp.has_focus() { ui.painter().rect_stroke(rect.expand(2.0), th::RADIUS + 2.0, Stroke::new(1.5_f32, tk.primary)); }
    let fg = if enabled { fg } else { alpha(fg, 0.45) };
    let mut x = rect.center().x - (galley.size().x + iw) / 2.0;
    if let Some(ic) = ic {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(15.0)), ic, fg);
        x += iw;
    }
    if !text.is_empty() { ui.painter().galley_with_override_text_color(pos2(x, rect.center().y - galley.size().y / 2.0), galley, fg); }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
pub fn icon_button(ui: &mut Ui, ic: Icon, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    hover_fill(ui, &resp, resp.id, th::RADIUS, Color32::TRANSPARENT);
    icons::paint(ui.painter(), Rect::from_center_size(rect.center(), Vec2::splat(16.0)), ic, if ui.is_enabled() { t().foreground } else { t().faint });
    if tip.is_empty() { resp } else { resp.on_hover_text(tr_dyn(tip)) }
}

/// Chip de filtro (las "píldoras" de cabecera de Glint: punto de color, nombre y cuenta).
pub fn chip(ui: &mut Ui, text: &str, selected: bool, dot: Option<Color32>, count: Option<usize>) -> Response {
    let tk = t();
    let font = th::font(th::XS + 0.5);
    let g = ui.painter().layout_no_wrap(tr_dyn(text), font.clone(), tk.foreground);
    let cg = count.map(|c| ui.painter().layout_no_wrap(c.to_string(), font.clone(), tk.muted_fg));
    let w = sp(3.0) * 2.0 + g.size().x + if dot.is_some() { 14.0 } else { 0.0 } + cg.as_ref().map(|c| c.size().x + 6.0).unwrap_or(0.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 26.0), Sense::click());
    hover_fill(ui, &resp, resp.id, th::PILL, if selected { tk.selected } else { Color32::TRANSPARENT });
    ui.painter().rect_stroke(rect, th::PILL, Stroke::new(1.0_f32, if selected { alpha(tk.primary, 0.55) } else { tk.border }));
    let mut x = rect.left() + sp(3.0);
    if let Some(c) = dot { ui.painter().circle_filled(pos2(x + 3.5, rect.center().y), 3.5, c); x += 14.0; }
    let gw = g.size().x;
    ui.painter().galley(pos2(x, rect.center().y - g.size().y / 2.0), g, if selected { tk.foreground } else { tk.foreground });
    if let Some(c) = cg { ui.painter().galley(pos2(x + gw + 6.0, rect.center().y - c.size().y / 2.0), c, tk.muted_fg); }
    resp
}

/// Interruptor de Glint (36 × 20, pomo que se desliza en 160 ms).
pub fn switch(ui: &mut Ui, on: &mut bool) -> Response {
    let tk = t();
    let (rect, mut resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    if resp.clicked() { *on = !*on; resp.mark_changed(); }
    let k = ui.ctx().animate_bool_with_time_and_easing(resp.id, *on, th::base(), th::glide);
    let track = th::mix(if tk.dark { tk.input } else { th::hsl(240.0, 5.0, 84.0) }, tk.primary, k);
    ui.painter().rect_filled(rect, th::PILL, track);
    if resp.hovered() { ui.painter().rect_filled(rect, th::PILL, tk.hover); }
    let knob_on = if tk.dark { th::hsl(240.0, 7.0, 9.0) } else { Color32::WHITE };
    let x = egui::lerp(rect.left() + 11.0..=rect.right() - 11.0, k);
    ui.painter().circle_filled(pos2(x, rect.center().y + 0.5), 8.0, alpha(Color32::BLACK, 0.18));
    ui.painter().circle_filled(pos2(x, rect.center().y), 8.0, th::mix(Color32::WHITE, knob_on, k));
    if resp.has_focus() { ui.painter().rect_stroke(rect.expand(2.0), th::PILL, Stroke::new(1.5_f32, tk.primary)); }
    resp
}

/// Control segmentado de Glint (pista hundida, opción elegida elevada).
pub fn segmented(ui: &mut Ui, value: &mut usize, options: &[&str]) -> bool {
    let tk = t();
    let font = th::font(th::XS + 0.5);
    let widths: Vec<f32> = options.iter().map(|o| ui.painter().layout_no_wrap(tr(o).to_string(), font.clone(), tk.foreground).size().x + sp(3.0) * 2.0).collect();
    let total: f32 = widths.iter().sum::<f32>() + 6.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total, th::CONTROL_H), Sense::hover());
    ui.painter().rect_filled(rect, th::RADIUS_FIELD, tk.muted);
    ui.painter().rect_stroke(rect, th::RADIUS_FIELD, Stroke::new(1.0_f32, tk.border));
    let mut changed = false;
    let mut x = rect.left() + 3.0;
    let id = ui.id().with(("seg", options.len(), options.first().copied().unwrap_or("")));
    let target_x: f32 = 3.0 + widths.iter().take(*value).sum::<f32>();
    let ax = ui.ctx().animate_value_with_time(id, target_x, th::base());
    let sel_w = widths.get(*value).copied().unwrap_or(0.0);
    let aw = ui.ctx().animate_value_with_time(id.with("w"), sel_w, th::base());
    let sel = Rect::from_min_size(pos2(rect.left() + ax, rect.top() + 3.0), vec2(aw, rect.height() - 6.0));
    th::paint_shadows(ui.painter(), sel, th::RADIUS, &th::raised());
    ui.painter().rect_filled(sel, th::RADIUS, if tk.dark { th::hsl(240.0, 5.0, 24.0) } else { Color32::WHITE });
    for (i, o) in options.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(widths[i], rect.height() - 6.0));
        let resp = ui.interact(r, id.with(i), Sense::click());
        if resp.clicked() && *value != i { *value = i; changed = true; }
        if resp.hovered() && *value != i { ui.painter().rect_filled(r, th::RADIUS, tk.hover); }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, tr(o), font.clone(), if *value == i { tk.foreground } else { tk.muted_fg });
        x += widths[i];
    }
    changed
}

/// Campo de texto de Glint: relleno de campo, borde, anillo de acento al enfocar, icono opcional.
pub fn field(ui: &mut Ui, text: &mut String, hint: &str, width: f32, ic: Option<Icon>) -> Response {
    let tk = t();
    let id = ui.id().with(("field", hint));
    let focused = ui.memory(|m| m.has_focus(id.with("te")));
    let frame = egui::Frame::none().fill(if focused { tk.field_focus } else { tk.field }).rounding(th::r(th::RADIUS_FIELD))
        .stroke(Stroke::new(1.0_f32, if focused { tk.primary } else { tk.input })).inner_margin(egui::Margin::symmetric(sp(2.5), 0.0));
    let out = frame.show(ui, |ui| {
        ui.set_width(width - sp(5.0));
        ui.set_height(th::CONTROL_H - 2.0);
        ui.horizontal_centered(|ui| {
            if let Some(ic) = ic { icons::icon(ui, ic, 14.0, tk.muted_fg); }
            let te = egui::TextEdit::singleline(text).id(id.with("te")).frame(false).hint_text(RichText::new(tr(hint)).color(tk.faint))
                .font(th::font(th::SM)).desired_width(ui.available_width()).margin(egui::Margin::symmetric(0.0, 4.0));
            ui.add(te)
        }).inner
    });
    if focused { ui.painter().rect_stroke(out.response.rect.expand(1.5), th::RADIUS_FIELD + 1.5, Stroke::new(2.0_f32, alpha(tk.primary, 0.25))); }
    out.inner
}
pub fn number_field(ui: &mut Ui, salt: &str, v: &mut u64, width: f32, suffix: &str) -> bool {
    let id = ui.id().with(("num", salt));
    let mut s = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| v.to_string());
    if s.parse::<u64>().ok() != Some(*v) && !ui.memory(|m| m.has_focus(id.with("te"))) { s = v.to_string(); }
    let tk = t();
    let mut changed = false;
    ui.horizontal(|ui| {
        let resp = egui::Frame::none().fill(tk.field).rounding(th::r(th::RADIUS_FIELD)).stroke(Stroke::new(1.0_f32, tk.input))
            .inner_margin(egui::Margin::symmetric(sp(2.5), 3.0)).show(ui, |ui| {
                ui.add(egui::TextEdit::singleline(&mut s).id(id.with("te")).frame(false).desired_width(width).font(th::font(th::SM)))
            }).inner;
        if resp.changed() { let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect(); s = digits; if let Ok(n) = s.parse() { *v = n; changed = true; } else if s.is_empty() { *v = 0; changed = true; } }
        if !suffix.is_empty() { muted(ui, suffix); }
    });
    ui.data_mut(|d| d.insert_temp(id, s));
    changed
}

// ---------------- Tarjetas y filas de ajustes (settings/widgets.rs) ----------------
pub fn card_frame() -> egui::Frame {
    let tk = t();
    egui::Frame::none().fill(tk.card)
        .rounding(th::r(th::RADIUS_LG))
        .stroke(Stroke::new(1.0_f32, tk.border))
}
/// Radio de tarjeta Glint (para sombras coherentes).
pub fn card_radius() -> f32 { th::RADIUS_LG }
/// Sección: título SM semibold encima de una tarjeta con filas separadas por líneas.
pub fn section(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Rows)) {
    if !title.is_empty() {
        ui.add_space(sp(2.0));
        ui.horizontal(|ui| { ui.set_min_height(sp(7.0)); semi(ui, title, th::SM, t().foreground); });
        ui.add_space(sp(1.0));
    }
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = 0.0;
        let mut rows = Rows { ui, n: 0 };
        add(&mut rows);
    });
    ui.add_space(sp(3.0));
}
pub struct Rows<'a> { pub ui: &'a mut Ui, n: usize }
impl Rows<'_> {
    fn divider(&mut self) {
        if self.n > 0 {
            let (r, _) = self.ui.allocate_exact_size(vec2(self.ui.available_width(), 1.0), Sense::hover());
            self.ui.painter().line_segment([pos2(r.left() + sp(4.0), r.center().y), pos2(r.right() - sp(4.0), r.center().y)], Stroke::new(1.0_f32, t().border));
        }
        self.n += 1;
    }
    /// Fila con etiqueta y pista a la izquierda y controles a la derecha.
    pub fn row(&mut self, label_text: &str, hint: &str, controls: impl FnOnce(&mut Ui)) {
        self.divider();
        let tk = t();
        let w = self.ui.available_width();
        egui::Frame::none().inner_margin(egui::Margin::symmetric(sp(4.0), sp(3.0))).show(self.ui, |ui| {
            ui.set_width(w - sp(8.0));
            ui.set_min_height(th::SETTING_ROW_MIN - sp(6.0));
            ui.horizontal(|ui| {
                let left_w = (ui.available_width() * 0.58).max(200.0);
                ui.vertical(|ui| {
                    ui.set_max_width(left_w);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    label(ui, label_text, th::SM, tk.foreground);
                    if !hint.is_empty() { wrap_muted(ui, hint); }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.spacing_mut().item_spacing.x = sp(1.5); controls(ui) });
            });
        });
    }
    pub fn switch_row(&mut self, label_text: &str, hint: &str, on: &mut bool) -> bool {
        let mut changed = false;
        self.row(label_text, hint, |ui| { changed = switch(ui, on).changed(); });
        changed
    }
    /// Contenido libre a lo ancho (con el mismo margen).
    pub fn full(&mut self, add: impl FnOnce(&mut Ui)) {
        self.divider();
        let w = self.ui.available_width();
        egui::Frame::none().inner_margin(egui::Margin::symmetric(sp(4.0), sp(3.0))).show(self.ui, |ui| { ui.set_width(w - sp(8.0)); ui.spacing_mut().item_spacing.y = sp(1.5); add(ui) });
    }
    pub fn note(&mut self, text: &str) {
        self.divider();
        let w = self.ui.available_width();
        egui::Frame::none().inner_margin(egui::Margin::symmetric(sp(4.0), sp(3.0))).show(self.ui, |ui| { ui.set_width(w - sp(8.0)); wrap_muted(ui, text); });
    }
}

/// Cabecera de página: título 22 semibold y descripción, con acciones a la derecha.
pub fn page_header(ui: &mut Ui, title: &str, about: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = sp(0.5);
            semi(ui, title, th::TITLE, t().foreground);
            label(ui, about, th::SM, t().muted_fg);
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.spacing_mut().item_spacing.x = sp(2.0); right(ui) });
    });
    ui.add_space(sp(4.0));
}

/// Estado vacío: icono en un círculo suave, título y explicación, con acción opcional.
pub fn empty_state(ui: &mut Ui, ic: Icon, title: &str, body: &str, action: Option<&str>) -> bool {
    let tk = t();
    let mut clicked = false;
    ui.vertical_centered(|ui| {
        ui.add_space(sp(10.0));
        let (r, _) = ui.allocate_exact_size(Vec2::splat(56.0), Sense::hover());
        ui.painter().circle_filled(r.center(), 28.0, tk.muted);
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), Vec2::splat(24.0)), ic, tk.muted_fg);
        ui.add_space(sp(3.0));
        semi(ui, title, th::SM + 1.0, tk.foreground);
        ui.add_space(sp(1.0));
        ui.add(egui::Label::new(RichText::new(tr_dyn(body)).size(th::XS + 0.5).color(tk.muted_fg)).wrap().halign(egui::Align::Center));
        if let Some(a) = action { ui.add_space(sp(3.0)); clicked = button(ui, Btn::Secondary, Some(Icon::Plus), a).clicked(); }
        ui.add_space(sp(10.0));
    });
    clicked
}

pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let font = th::font(th::XXS);
    let g = ui.painter().layout_no_wrap(tr_dyn(text), font, color);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + sp(3.0), 18.0), Sense::hover());
    ui.painter().rect_filled(r, th::PILL, alpha(color, 0.14));
    ui.painter().galley(pos2(r.left() + sp(1.5), r.center().y - g.size().y / 2.0), g, color);
    resp
}
pub fn kbd(ui: &mut Ui, text: &str) {
    let tk = t();
    let g = ui.painter().layout_no_wrap(text.to_string(), th::font(th::XS), tk.muted_fg);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + sp(3.0), 24.0), Sense::hover());
    ui.painter().rect(r, th::RADIUS, tk.muted, Stroke::new(1.0_f32, tk.border));
    ui.painter().galley(r.center() - g.size() / 2.0, g, tk.muted_fg);
}

/// Fila de menú de Glint: icono, texto y atajo a la derecha (altura 32, radio 6).
pub fn menu_item(ui: &mut Ui, ic: Option<Icon>, text: &str, hint: &str, danger: bool) -> Response {
    let tk = t();
    let w = ui.available_width().max(220.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    hover_fill(ui, &resp, resp.id, th::RADIUS, Color32::TRANSPARENT);
    let fg = if danger { tk.destructive } else { tk.foreground };
    if let Some(ic) = ic { icons::paint(ui.painter(), Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0)), ic, if danger { tk.destructive } else { tk.muted_fg }); }
    ui.painter().text(pos2(rect.left() + 38.0, rect.center().y), Align2::LEFT_CENTER, tr(text), th::font(th::SM), fg);
    if !hint.is_empty() { ui.painter().text(pos2(rect.right() - 10.0, rect.center().y), Align2::RIGHT_CENTER, tr(hint), th::font(th::XS), tk.muted_fg); }
    resp
}
pub fn menu_heading(ui: &mut Ui, text: &str) {
    ui.add_space(sp(1.0));
    ui.horizontal(|ui| { ui.add_space(sp(2.5)); label(ui, text, th::XS, t().muted_fg); });
}
pub fn menu_separator(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().line_segment([pos2(r.left() + 4.0, r.center().y), pos2(r.right() - 4.0, r.center().y)], Stroke::new(1.0_f32, t().border));
}

/// Diálogo modal de Glint: velo oscuro, tarjeta flotante (radio 10, sombra flotante), entra en 160 ms.
/// Devuelve false si se cerró (Esc, clic fuera o X).
pub fn dialog(ctx: &egui::Context, id: &str, title: &str, width: f32, add: impl FnOnce(&mut Ui) -> bool) -> bool {
    let tk = t();
    let id = Id::new(("dialog", id));
    let k = ctx.animate_bool_with_time_and_easing(id, true, th::base(), th::enter);
    let screen = ctx.screen_rect();
    let mut open = true;
    egui::Area::new(id.with("veil")).order(egui::Order::Foreground).fixed_pos(screen.min).interactable(true).show(ctx, |ui| {
        let resp = ui.allocate_rect(screen, Sense::click());
        ui.painter().rect_filled(screen.shrink(0.5), th::window_radius(ctx), alpha(Color32::BLACK, (if tk.dark { 0.5 } else { 0.28 }) * k));
        if resp.clicked() { open = false; }
    });
    let pos = pos2(screen.center().x - width / 2.0, screen.top() + screen.height() * 0.18 + (1.0 - k) * 10.0);
    egui::Area::new(id.with("card")).order(egui::Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
        ui.set_opacity(k);
        let idx = ui.painter().add(egui::Shape::Noop);
        let resp = egui::Frame::none().fill(tk.popover).rounding(th::r(th::RADIUS_FLOAT)).stroke(Stroke::new(1.0_f32, tk.border))
            .inner_margin(egui::Margin::same(sp(5.0))).show(ui, |ui| {
                ui.set_width(width - sp(10.0));
                ui.horizontal(|ui| {
                    semi(ui, title, th::SM + 2.0, tk.foreground);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { if icon_button(ui, Icon::Close, "Cerrar (Esc)").clicked() { open = false; } });
                });
                ui.add_space(sp(3.0));
                if !add(ui) { open = false; }
            });
        let shapes: Vec<egui::Shape> = th::floating().iter().map(|s| egui::Shape::Rect(s.as_shape(resp.response.rect, Rounding::same(th::RADIUS_FLOAT)))).collect();
        ui.painter().set(idx, egui::Shape::Vec(shapes));
    });
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) { open = false; }
    if !open { ctx.animate_bool_with_time(id, false, 0.0); }
    open
}
/// Fila de botones al pie de un diálogo (alineados a la derecha).
pub fn dialog_buttons(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(sp(4.0));
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| { ui.spacing_mut().item_spacing.x = sp(2.0); add(ui) });
}

// ---------------- Gráficas ----------------
pub fn grid_lines(ui: &Ui, rect: Rect, n: usize) {
    for k in 1..n { let y = rect.top() + rect.height() * k as f32 / n as f32;
        ui.painter().line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], Stroke::new(1.0_f32, t().stroke)); }
}
/// Área de tráfico con dos series (bajada rellena, subida en línea).
pub fn area_chart(ui: &mut Ui, height: f32, data: &[(u64, u64)], units: usize, empty: &str) {
    let tk = t();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    grid_lines(ui, rect, 4);
    if data.len() < 2 { ui.painter().text(rect.center(), Align2::CENTER_CENTER, tr(empty), th::font(th::XS), tk.muted_fg); return; }
    let maxv = data.iter().map(|d| d.0.max(d.1)).max().unwrap_or(1024).max(1024);
    let max = maxv as f32 * 1.15;
    let pt = |i: usize, v: u64| pos2(rect.left() + i as f32 / (data.len() - 1) as f32 * rect.width(), rect.bottom() - 2.0 - (v as f32 / max) * (rect.height() - 8.0));
    for (idx, color) in [(0usize, tk.dl), (1usize, tk.ul)] {
        let pts: Vec<egui::Pos2> = data.iter().enumerate().map(|(i, d)| pt(i, if idx == 0 { d.0 } else { d.1 })).collect();
        if idx == 0 {
            // Relleno en franjas verticales (el polígono no es convexo)
            let mut mesh = egui::Mesh::default();
            let fill = alpha(color, 0.16);
            for (i, p) in pts.iter().enumerate() {
                mesh.colored_vertex(*p, fill);
                mesh.colored_vertex(pos2(p.x, rect.bottom()), alpha(color, 0.0));
                if i > 0 { let b = (i as u32 - 1) * 2; mesh.add_triangle(b, b + 1, b + 2); mesh.add_triangle(b + 1, b + 3, b + 2); }
            }
            ui.painter().add(egui::Shape::mesh(mesh));
        }
        ui.painter().add(egui::Shape::line(pts, Stroke::new(1.8_f32, color)));
    }
    ui.painter().text(pos2(rect.right() - 2.0, rect.top() + 7.0), Align2::RIGHT_CENTER, crate::backend::fmt_speed(maxv, units), th::font(th::XXS), tk.faint);
    if let Some(p) = resp.hover_pos() {
        let i = (((p.x - rect.left()) / rect.width()) * (data.len() - 1) as f32).round().clamp(0.0, (data.len() - 1) as f32) as usize;
        let x = pt(i, 0).x;
        ui.painter().line_segment([pos2(x, rect.top()), pos2(x, rect.bottom())], Stroke::new(1.0_f32, tk.input));
        resp.on_hover_text(tr_dyn(&format!("Bajada {}   Subida {}", crate::backend::fmt_speed(data[i].0, units), crate::backend::fmt_speed(data[i].1, units))));
    }
}
/// Barras apiladas bajada/subida con etiquetas debajo.
pub fn bar_chart(ui: &mut Ui, height: f32, values: &[[u64; 2]], labels: &[String]) {
    let tk = t();
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let plot = Rect::from_min_max(rect.min, pos2(rect.right(), rect.bottom() - 18.0));
    grid_lines(ui, plot, 4);
    let max = values.iter().map(|v| v[0] + v[1]).max().unwrap_or(0).max(1) as f32 * 1.1;
    let n = values.len().max(1);
    let slot = plot.width() / n as f32;
    let bw = (slot * 0.62).clamp(3.0, 28.0);
    let mut hovered = None;
    for (i, v) in values.iter().enumerate() {
        let cx = plot.left() + slot * (i as f32 + 0.5);
        let h_rx = v[0] as f32 / max * plot.height();
        let h_tx = v[1] as f32 / max * plot.height();
        let r_rx = Rect::from_min_max(pos2(cx - bw / 2.0, plot.bottom() - h_rx), pos2(cx + bw / 2.0, plot.bottom()));
        let r_tx = Rect::from_min_max(pos2(cx - bw / 2.0, plot.bottom() - h_rx - h_tx), pos2(cx + bw / 2.0, plot.bottom() - h_rx));
        let hit = Rect::from_min_max(pos2(cx - slot / 2.0, plot.top()), pos2(cx + slot / 2.0, plot.bottom()));
        let hov = resp.hover_pos().map(|p| hit.contains(p)).unwrap_or(false);
        if hov { hovered = Some(i); ui.painter().rect_filled(hit, th::RADIUS_SM, tk.hover); }
        ui.painter().rect_filled(r_rx, Rounding { nw: 0.0, ne: 0.0, sw: 2.0, se: 2.0 }, tk.dl);
        ui.painter().rect_filled(r_tx, Rounding { nw: 2.0, ne: 2.0, sw: 0.0, se: 0.0 }, tk.ul);
        let every = (n / 12).max(1);
        if let Some(l) = labels.get(i) { if i % every == 0 { ui.painter().text(pos2(cx, rect.bottom() - 7.0), Align2::CENTER_CENTER, l, th::font(th::XXS), tk.faint); } }
    }
    if let Some(i) = hovered {
        let v = values[i];
        resp.on_hover_text(tr_dyn(&format!("{}\nBajada {}   Subida {}", labels.get(i).cloned().unwrap_or_default(), crate::backend::fmt_bytes(v[0]), crate::backend::fmt_bytes(v[1]))));
    }
}
/// Barra de progreso fina (cuotas).
pub fn progress(ui: &mut Ui, frac: f32, color: Color32) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(r, th::PILL, t().muted);
    let mut f = r; f.set_width(r.width() * frac.clamp(0.0, 1.0));
    if f.width() > 0.5 { ui.painter().rect_filled(f, th::PILL, color); }
}
/// Mosaico de cifra (Estadísticas, Redes).
pub fn stat_tile(ui: &mut Ui, width: f32, ic: Icon, title: &str, value: &str, sub: &str, color: Color32) {
    let tk = t();
    let idx = ui.painter().add(egui::Shape::Noop);
    let resp = card_frame().inner_margin(egui::Margin::same(sp(4.0))).show(ui, |ui| {
        ui.set_width(width - sp(8.0) - 2.0);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = sp(0.5);
            ui.horizontal(|ui| { icons::icon(ui, ic, 15.0, color); label(ui, title, th::XS, tk.muted_fg); });
            ui.add_space(sp(1.0));
            semi(ui, value, th::HERO, tk.foreground);
            if !sub.is_empty() { label(ui, sub, th::XS, tk.muted_fg); }
        });
    });
    let shapes: Vec<egui::Shape> = th::raised().iter().map(|s| egui::Shape::Rect(s.as_shape(resp.response.rect, Rounding::same(card_radius())))).collect();
    ui.painter().set(idx, egui::Shape::Vec(shapes));
}
/// Cabecera de tabla (texto XS apagado) sobre columnas de ancho fijo.
pub fn table_header(ui: &mut Ui, cols: &[(&str, f32)]) {
    let tk = t();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (name, w) in cols {
            let (r, _) = ui.allocate_exact_size(vec2(*w, 28.0), Sense::hover());
            ui.painter().text(pos2(r.left() + sp(2.0), r.center().y), Align2::LEFT_CENTER, tr(name), th::font(th::XS), tk.muted_fg);
        }
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, tk.border));
}
/// Cabecera de tabla ordenable: cada columna es clicable (mano + hover),
/// la activa lleva flecha de dirección en el acento. Devuelve la columna
/// tocada. `active` = (columna, ascendente).
pub fn sortable_table_header(ui: &mut Ui, cols: &[(&str, f32)], active: Option<(usize, bool)>) -> Option<usize> {
    let tk = t();
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for (i, (name, w)) in cols.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(vec2(*w, 28.0), Sense::click());
            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
            let is_active = active.map(|(c, _)| c) == Some(i);
            if is_active {
                ui.painter().rect_filled(r.shrink2(vec2(1.0, 3.0)), th::RADIUS_SM, tk.selected);
            } else if resp.hovered() {
                ui.painter().rect_filled(r.shrink2(vec2(1.0, 3.0)), th::RADIUS_SM, tk.hover);
            }
            let color = if is_active { tk.primary } else if resp.hovered() { tk.foreground } else { tk.muted_fg };
            let g = ui.painter().layout_no_wrap(tr(name).to_string(), th::font(th::XS), color);
            let tx = r.left() + sp(2.0);
            ui.painter().galley(pos2(tx, r.center().y - g.size().y / 2.0), g.clone(), color);
            // Flecha pintada (no glifo): dirección en la activa, pista tenue al pasar el ratón.
            if is_active || resp.hovered() {
                let asc = if is_active { active.unwrap().1 } else { false };
                let cx = (tx + g.size().x + 9.0).min(r.right() - 7.0);
                let cy = r.center().y;
                let (top, bot) = if asc { (cy - 3.0, cy + 3.0) } else { (cy + 3.0, cy - 3.0) };
                let pts = vec![pos2(cx - 4.0, bot), pos2(cx + 4.0, bot), pos2(cx, top)];
                ui.painter().add(egui::Shape::convex_polygon(pts, if is_active { tk.primary } else { tk.faint }, Stroke::NONE));
            }
            let tip = if is_active {
                if active.unwrap().1 { format!("Ordenado por {name}, de menor a mayor · toca para invertir, otra vez para el orden de siempre") }
                else { format!("Ordenado por {name}, de mayor a menor · toca para invertir, otra vez para el orden de siempre") }
            } else { format!("Ordenar por {name}") };
            if resp.on_hover_text(tr_dyn(&tip)).clicked() { clicked = Some(i); }
        }
    });
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().line_segment([r.left_center(), r.right_center()], Stroke::new(1.0_f32, tk.border));
    clicked
}
/// Fila de tabla clicable con hover/selección de Glint. `cells` pinta cada celda en su rectángulo.
pub fn table_row(ui: &mut Ui, id: Id, widths: &[f32], selected: bool, mut cells: impl FnMut(&mut Ui, usize, Rect)) -> Response {
    let tk = t();
    let total: f32 = widths.iter().sum();
    let (rect, resp) = ui.allocate_exact_size(vec2(total.max(ui.available_width()), th::row_h()), Sense::click());
    if !ui.is_rect_visible(rect) { return resp; }
    let base = if selected { if resp.hovered() { tk.selected_hover } else { tk.selected } } else { Color32::TRANSPARENT };
    let k = ui.ctx().animate_bool_with_time(id.with("hv"), resp.hovered() && !selected, if resp.hovered() { th::hover_in() } else { th::hover_out() });
    if base != Color32::TRANSPARENT { ui.painter().rect_filled(rect, th::RADIUS_ROW, base); }
    if k > 0.0 { ui.painter().rect_filled(rect, th::RADIUS_ROW, tk.hover.gamma_multiply(k)); }
    let mut x = rect.left();
    for (i, w) in widths.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top()), vec2(*w, rect.height()));
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink2(vec2(sp(2.0), 0.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        cells(&mut child, i, r.shrink2(vec2(sp(2.0), 0.0)));
        x += w;
    }
    resp
}
pub fn cell_text(ui: &Ui, r: Rect, s: &str, color: Color32) {
    let g = ui.painter().layout(tr_dyn(s), th::font(th::SM - 0.5), color, f32::INFINITY);
    let clip = ui.painter().with_clip_rect(r);
    clip.galley(pos2(r.left(), r.center().y - g.size().y / 2.0), g, color);
}
