//! Grifo — control de ancho de banda por aplicación para Windows, Rust nativo sobre GPUI.
//! Visual de Glint (MIT, github.com/shadijhade/glint): tokens de glint-kit (paletas, radios,
//! espaciados, motion) adaptados con acento azul agua; sin marca ni assets de Glint (ver NOTICE).
//! Backend real en `backend` (PowerShell, ETW, QoS, firewall) y motor en `core`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backend;
mod core;
mod store;
mod system;

use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex, Theme, ThemeMode, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, hsla, px, rems, rgb, size, App, Bounds, Context, Div, FontWeight, Hsla, IntoElement,
    Render, ScrollHandle, Window, WindowBounds, WindowOptions,
};
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub fn wake() {}

const PAGES: [&str; 12] = [
    "Actividad", "Filtros", "Aplicaciones", "Redes", "Reglas", "Bloqueador", "Prioridades",
    "Cuotas", "Estadísticas", "Historial", "Ajustes", "Actualizaciones",
];
const GROUPS: [(&str, &[usize]); 3] = [
    ("Tráfico", &[0, 1, 2, 3]),
    ("Control", &[4, 5, 6, 7]),
    ("Registro", &[8, 9]),
];
const ACCENTS: [(u32, &str); 7] = [
    (0x0ea5e9, "Agua"), (0xec4899, "Rosa"), (0x10b981, "Esmeralda"), (0x8b5cf6, "Violeta"),
    (0xf59e0b, "Ámbar"), (0xf87171, "Coral"), (0x0078d4, "Windows"),
];
const DONATE_ADDR: &str = "0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073";

fn hsl(h: f32, s: f32, l: f32) -> Hsla { hsla(h / 360., s / 100., l / 100., 1.) }

fn apply_theme(dark: bool, accent: usize, cx: &mut App) {
    Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, None, cx);
    let acc = rgb(ACCENTS[accent.min(6)].0);
    Theme::update(cx, |theme| {
        let c = &mut theme.colors;
        if dark {
            c.background = hsl(240., 6., 11.); c.foreground = hsl(240., 9., 95.5);
            c.popover = hsl(240., 6., 15.); c.border = hsl(240., 5., 18.);
            c.muted = hsl(240., 5., 16.5); c.muted_foreground = hsl(240., 5., 64.5);
            c.title_bar = hsl(240., 7., 7.5); c.sidebar = hsl(240., 7., 7.5);
            c.primary_foreground = hsl(240., 10., 6.);
        } else {
            c.background = hsl(0., 0., 100.); c.foreground = hsl(240., 10., 10.);
            c.popover = hsl(0., 0., 100.); c.border = hsl(240., 6., 90.);
            c.muted = hsl(240., 6., 95.); c.muted_foreground = hsl(240., 4., 40.);
            c.title_bar = hsl(240., 6., 95.6); c.sidebar = hsl(240., 6., 95.6);
            c.primary_foreground = hsl(0., 0., 100.);
        }
        c.primary = acc.into(); c.ring = acc.into();
        theme.font_family = "Segoe UI Variable Text".into();
        theme.mono_font_family = "Cascadia Mono".into();
        theme.font_size = px(16.); theme.radius = px(6.); theme.radius_lg = px(12.);
        theme.shadow = true;
    });
}

#[derive(Clone)]
struct Pal { bg: Hsla, fg: Hsla, muted: Hsla, muted_fg: Hsla, border: Hsla, pop: Hsla, primary: Hsla, sidebar: Hsla }
impl Pal {
    fn of(cx: &App) -> Self {
        let c = &Theme::global(cx).colors;
        Self { bg: c.background, fg: c.foreground, muted: c.muted, muted_fg: c.muted_foreground,
               border: c.border, pop: c.popover, primary: c.primary, sidebar: c.sidebar }
    }
}

fn card(p: &Pal) -> Div {
    div().rounded(px(8.)).border_1().border_color(p.border).bg(p.pop).p(rems(1.))
}
fn title(p: &Pal, t: &str) -> Div {
    div().text_size(rems(1.25)).font_weight(FontWeight::SEMIBOLD).text_color(p.fg).child(t.to_string())
}
fn sub(p: &Pal, t: String) -> Div {
    div().text_size(rems(0.8125)).text_color(p.muted_fg).child(t)
}
fn pill(p: &Pal, t: String, on: bool) -> Div {
    div().px(rems(0.625)).py(rems(0.1875)).rounded_full().text_size(rems(0.75))
        .bg(if on { p.primary.opacity(0.16) } else { p.muted })
        .text_color(if on { p.primary } else { p.muted_fg }).child(t)
}
fn row_line(p: &Pal) -> Div { div().h(px(1.)).w_full().bg(p.border.opacity(0.6)) }

struct GrifoView {
    page: usize,
    scroll: ScrollHandle,
    dark: bool,
    update_text: String,
    update_url: Option<String>,
    update_rx: Option<Receiver<(String, Option<String>)>>,
    checked_once: bool,
}

impl GrifoView {
    fn new(cx: &mut Context<Self>) -> Self {
        let (theme, accent) = { let c = core::core(); (c.settings.theme, c.settings.accent) };
        let dark = match theme { 0 => false, 1 => true, _ => system::system_light().map(|l| !l).unwrap_or(true) };
        apply_theme(dark, accent, cx);
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            if weak.update(cx, |_, cx| cx.notify()).is_err() { break; }
        }).detach();
        Self { page: 0, scroll: ScrollHandle::new(), dark,
               update_text: "Sin comprobar todavía.".into(), update_url: None,
               update_rx: None, checked_once: false }
    }
    fn start_update_check(&mut self) {
        if self.update_rx.is_some() { return; }
        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        self.update_text = "Comprobando…".into();
        std::thread::spawn(move || { let _ = tx.send(backend::check_update()); });
    }
    fn nav_row(&self, p: &Pal, idx: usize, badge: Option<String>, cx: &mut Context<Self>) -> Div {
        let active = self.page == idx;
        h_flex().id(format!("nav-{idx}")).w_full().h(px(30.)).px(rems(0.625)).gap(rems(0.5))
            .rounded(px(6.)).cursor_pointer()
            .when(active, |d| d.bg(p.primary.opacity(0.14)))
            .hover(|s| s.bg(p.muted_fg.opacity(0.08)))
            .on_click(cx.listener(move |this, _, _, cx| { this.page = idx; cx.notify(); }))
            .child(div().size(px(7.)).rounded_full().bg(if active { p.primary } else { p.border }))
            .child(div().flex_1().text_size(rems(0.875))
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .child(PAGES[idx]))
            .when_some(badge, |d, b| d.child(pill(p, b, true)))
    }
    fn switch(&self, p: &Pal, id: &str, label: &str, on: bool,
              f: impl Fn(&mut store::Settings) + 'static, cx: &mut Context<Self>) -> Div {
        let f = std::rc::Rc::new(f);
        h_flex().w_full().py(rems(0.375)).gap(rems(0.75))
            .child(div().flex_1().text_size(rems(0.875)).child(label.to_string()))
            .child(div().id(id.to_string()).w(px(40.)).h(px(22.)).rounded_full().cursor_pointer()
                .bg(if on { p.primary } else { p.muted })
                .child(div().size(px(18.)).mt(px(2.)).rounded_full().bg(rgb(0xffffff))
                    .when(on, |d| d.ml(px(20.)).into_any_element()).when(!on, |d| d.ml(px(2.)).into_any_element()))
                .on_click(cx.listener(move |_, _, _, cx| {
                    let mut c = core::core(); f(&mut c.settings);
                    let s = c.settings.clone(); c.update_settings(s); drop(c); cx.notify();
                })))
    }
    fn btn(&self, p: &Pal, id: &str, label: &str, primary: bool,
           f: impl Fn(&mut Self, &mut Context<Self>) + 'static, cx: &mut Context<Self>) -> Div {
        div().id(id.to_string()).px(rems(0.875)).py(rems(0.4375)).rounded(px(6.)).cursor_pointer()
            .text_size(rems(0.875)).font_weight(FontWeight::SEMIBOLD)
            .bg(if primary { p.primary } else { p.muted })
            .text_color(if primary { rgb(0xffffff) } else { p.fg })
            .hover(|s| s.opacity(0.88))
            .on_click(cx.listener(move |this, _, _, cx| f(this, cx)))
            .child(label.to_string())
    }
}

impl Render for GrifoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(rx) = &self.update_rx {
            if let Ok((text, url)) = rx.try_recv() {
                self.update_text = text; self.update_url = url; self.update_rx = None;
            }
        }
        if !self.checked_once {
            self.checked_once = true;
            if core::core().settings.check_updates { self.start_update_check(); }
        }
        let p = Pal::of(cx);
        let (settings, snap, rules, quotas, known, today, pending, notices) = {
            let c = core::core();
            (c.settings.clone(), c.snap.clone(), c.rules.clone(), c.quotas.clone(),
             c.known.clone(), c.today.clone(), c.pending.clone(),
             c.notices.iter().rev().take(3).map(|n| (n.text.clone(), n.warn)).collect::<Vec<_>>())
        };
        let units = settings.units;
        let badges: [Option<String>; 12] = [
            Some(snap.apps.len().to_string()),
            Some(settings.filters.len().to_string()), None, None,
            Some(rules.len().to_string()),
            if pending.is_empty() { None } else { Some(pending.len().to_string()) },
            None, Some(quotas.len().to_string()), None, None, None,
            self.update_url.as_ref().map(|_| "1".to_string()),
        ];

        // ---- Barra lateral (228 px, como la 1.3.0) ----
        let mut rail = v_flex().w(px(228.)).h_full().p(rems(0.625)).gap(rems(0.25)).bg(p.sidebar)
            .child(h_flex().gap(rems(0.625)).px(rems(0.375)).py(rems(0.5))
                .child(div().size(px(26.)).rounded(px(7.)).bg(p.primary))
                .child(v_flex()
                    .child(div().font_weight(FontWeight::BOLD).text_size(rems(1.)).child("Grifo"))
                    .child(sub(&p, "Control de tráfico".into()))));
        for (group, idxs) in GROUPS {
            rail = rail.child(div().px(rems(0.625)).pt(rems(0.75)).pb(rems(0.25))
                .text_size(rems(0.6875)).font_weight(FontWeight::SEMIBOLD).text_color(p.muted_fg)
                .child(group.to_uppercase()));
            for &i in idxs { rail = rail.child(self.nav_row(&p, i, badges[i].clone(), cx)); }
        }
        let estado = if snap.demo { "Modo demostración" } else if snap.etw_ok { "Red real de Windows" } else { "Sin medición por app" };
        rail = rail.child(div().flex_1())
            .child(card(&p).p(rems(0.75)).child(v_flex().gap(rems(0.25))
                .child(sub(&p, estado.into()))
                .child(div().text_size(rems(0.8125)).child(format!("↓ {}", backend::fmt_speed(snap.rx_bps, units))))
                .child(div().text_size(rems(0.8125)).child(format!("↑ {}", backend::fmt_speed(snap.tx_bps, units))))))
            .child(self.nav_row(&p, 10, None, cx))
            .child(self.nav_row(&p, 11, badges[11].clone(), cx));

        // ---- Contenido por apartado ----
        let mut body = v_flex().p(rems(1.25)).gap(rems(0.875));
        match self.page {
            0 => { // Actividad
                body = body.child(title(&p, "Actividad"))
                    .child(sub(&p, format!("{} aplicaciones · {} conexiones en vivo", snap.apps.len(), snap.conns.len())))
                    .child(h_flex().gap(rems(0.5))
                        .child(pill(&p, format!("Limitador {}", if settings.limiter_on { "activo" } else { "pausado" }), settings.limiter_on))
                        .child(pill(&p, format!("Bloqueador {}", if settings.blocker_on { "activo" } else { "pausado" }), settings.blocker_on))
                        .child(pill(&p, format!("Prioridades {}", if settings.prio_on { "activas" } else { "pausadas" }), settings.prio_on)));
                let mut t = card(&p).p(rems(0.5));
                t = t.child(h_flex().px(rems(0.625)).py(rems(0.375)).text_size(rems(0.75)).text_color(p.muted_fg)
                    .child(div().flex_1().child("Aplicación"))
                    .child(div().w(px(110.)).child("Bajada")).child(div().w(px(110.)).child("Subida"))
                    .child(div().w(px(90.)).child("Conex.")));
                for a in snap.apps.iter().take(60) {
                    let rule = rules.get(&a.path);
                    t = t.child(row_line(&p)).child(h_flex().px(rems(0.625)).py(rems(0.4375)).gap(rems(0.5))
                        .child(div().size(px(8.)).rounded_full().bg(p.primary.opacity(0.7)))
                        .child(v_flex().flex_1().min_w_0()
                            .child(div().truncate().text_size(rems(0.875)).child(a.name.clone()))
                            .child(div().truncate().text_size(rems(0.6875)).text_color(p.muted_fg)
                                .child(backend::short_path(&a.path, 64))))
                        .when_some(rule.map(|r| r.summary()), |d, s| d.child(pill(&p, s, true)))
                        .child(div().w(px(110.)).text_size(rems(0.8125)).child(backend::fmt_speed(a.dl, units)))
                        .child(div().w(px(110.)).text_size(rems(0.8125)).child(backend::fmt_speed(a.ul, units)))
                        .child(div().w(px(90.)).text_size(rems(0.8125)).child(a.conns.to_string())));
                }
                if snap.apps.is_empty() { t = t.child(sub(&p, "Primera medición en curso…".into())); }
                body = body.child(t);
            }
            1 => { // Filtros
                body = body.child(title(&p, "Filtros"))
                    .child(sub(&p, "Los filtros solo cambian la vista de Actividad.".into()));
                for name in ["Todo", "En línea", "Sin conexión", "Con regla", "Ocultas"] {
                    body = body.child(card(&p).child(h_flex()
                        .child(div().flex_1().child(name)).child(pill(&p, "Vista fija".into(), false))));
                }
                for f in &settings.filters {
                    body = body.child(card(&p).child(h_flex()
                        .child(div().flex_1().child(f.name.clone()))
                        .child(sub(&p, format!("{} «{}»", store::FILTER_FIELDS[f.field.min(4)], f.value)))));
                }
            }
            2 => { // Aplicaciones
                body = body.child(title(&p, "Aplicaciones"))
                    .child(sub(&p, format!("{} conocidas · {} en línea ahora", known.len(),
                        snap.apps.iter().filter(|a| a.established > 0).count())));
                let mut t = card(&p).p(rems(0.5));
                for (path, k) in known.iter().take(80) {
                    let live = snap.apps.iter().any(|a| &a.path == path && a.established > 0);
                    t = t.child(h_flex().px(rems(0.625)).py(rems(0.4375)).gap(rems(0.5))
                        .child(div().flex_1().truncate().child(k.app.clone()))
                        .child(pill(&p, if live { "En línea".into() } else { "Inactiva".into() }, live))
                        .child(sub(&p, rules.get(path).map(|r| r.summary()).unwrap_or_else(|| "Sin reglas".into()))));
                }
                body = body.child(t);
            }
            3 => { // Redes
                let lan_rx = snap.lan_rx_bps.min(snap.rx_bps); let lan_tx = snap.lan_tx_bps.min(snap.tx_bps);
                body = body.child(title(&p, "Redes")).child(h_flex().gap(rems(0.75))
                    .child(card(&p).flex_1().child(v_flex().gap(rems(0.25)).child(sub(&p, "Internet ahora".into()))
                        .child(div().child(format!("↓ {} · ↑ {}", backend::fmt_speed(snap.rx_bps - lan_rx, units), backend::fmt_speed(snap.tx_bps - lan_tx, units))))))
                    .child(card(&p).flex_1().child(v_flex().gap(rems(0.25)).child(sub(&p, "Red local ahora".into()))
                        .child(div().child(format!("↓ {} · ↑ {}", backend::fmt_speed(lan_rx, units), backend::fmt_speed(lan_tx, units))))))
                    .child(card(&p).flex_1().child(v_flex().gap(rems(0.25)).child(sub(&p, "Hoy".into()))
                        .child(div().child(format!("↓ {} · ↑ {}", backend::fmt_bytes(today.total[0]), backend::fmt_bytes(today.total[1])))))));
                let mut t = card(&p).p(rems(0.5)).child(div().px(rems(0.625)).py(rems(0.375))
                    .font_weight(FontWeight::SEMIBOLD).child(format!("Destinos ({})", snap.conns.len())));
                for c in snap.conns.iter().filter(|c| backend::meaningful_remote(&c.remote)).take(24) {
                    t = t.child(h_flex().px(rems(0.625)).py(rems(0.375)).gap(rems(0.5))
                        .child(div().flex_1().truncate().child(c.remote.clone()))
                        .child(sub(&p, c.app.clone()))
                        .child(pill(&p, if backend::remote_is_lan(&c.remote) { "Red local".into() } else { "Internet".into() }, false)));
                }
                body = body.child(t);
            }
            4 => { // Reglas
                body = body.child(title(&p, "Reglas"))
                    .child(card(&p).child(v_flex()
                        .child(self.switch(&p, "sw-lim", "Limitador (QoS de subida)", settings.limiter_on, |s| s.limiter_on = !s.limiter_on, cx))
                        .child(self.switch(&p, "sw-blk", "Bloqueador (firewall)", settings.blocker_on, |s| s.blocker_on = !s.blocker_on, cx))
                        .child(self.switch(&p, "sw-pri", "Prioridades (DSCP)", settings.prio_on, |s| s.prio_on = !s.prio_on, cx))));
                if rules.is_empty() { body = body.child(card(&p).child(sub(&p, "Sin reglas todavía. Crea una desde Actividad.".into()))); }
                for r in rules.values() {
                    let path = r.path.clone(); let enabled = r.enabled;
                    body = body.child(card(&p).child(h_flex().gap(rems(0.75))
                        .child(v_flex().flex_1().child(div().child(r.app.clone())).child(sub(&p, r.summary())))
                        .child(self.btn(&p, &format!("rule-{path}"), if enabled { "Pausar" } else { "Activar" }, false,
                            move |_, cx| { let mut c = core::core();
                                if let Some(rr) = c.rules.get_mut(&path) { rr.enabled = !enabled; }
                                let rs = c.rules.clone(); if let Some(rr) = rs.get(&path) { c.set_rule(rr.clone()); }
                                drop(c); cx.notify(); }, cx))));
                }
                body = body.child(sub(&p, "La subida se limita con QoS real; la bajada queda guardada porque Windows no la aplica por app.".into()));
            }
            5 => { // Bloqueador
                body = body.child(title(&p, "Bloqueador"))
                    .child(card(&p).child(v_flex()
                        .child(self.switch(&p, "sw-b2", "Bloqueador activado", settings.blocker_on, |s| s.blocker_on = !s.blocker_on, cx))
                        .child(self.switch(&p, "sw-ex", "No tocar las apps de Windows", settings.exempt_system, |s| s.exempt_system = !s.exempt_system, cx))
                        .child(h_flex().gap(rems(0.5)).pt(rems(0.5)).children(
                            ["Permitir", "Preguntar", "Denegar"].iter().enumerate().map(|(i, name)| {
                                let on = settings.blocker_mode == i;
                                div().id(format!("bm-{i}")).px(rems(0.875)).py(rems(0.4375)).rounded(px(6.)).cursor_pointer()
                                    .bg(if on { p.primary } else { p.muted })
                                    .text_color(if on { rgb(0xffffff) } else { p.fg }).child(*name)
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        let mut c = core::core(); c.settings.blocker_mode = i;
                                        let s = c.settings.clone(); c.update_settings(s); drop(c); cx.notify();
                                    }))
                            })))));
                if !pending.is_empty() {
                    body = body.child(div().font_weight(FontWeight::SEMIBOLD)
                        .child(format!("Esperando tu decisión ({})", pending.len())));
                    for (path, name) in &pending {
                        let (p1, p2) = (path.clone(), path.clone());
                        body = body.child(card(&p).child(h_flex().gap(rems(0.75))
                            .child(v_flex().flex_1().child(div().child(name.clone()))
                                .child(sub(&p, backend::short_path(path, 72))))
                            .child(self.btn(&p, &format!("ok-{path}"), "Permitir", true,
                                move |_, cx| { core::core().decide(&p1, true); cx.notify(); }, cx))
                            .child(self.btn(&p, &format!("no-{path}"), "Bloquear", false,
                                move |_, cx| { core::core().decide(&p2, false); cx.notify(); }, cx))));
                    }
                }
                body = body.child(sub(&p, format!("{} aplicaciones conocidas.", known.len())));
            }
            6 => { // Prioridades
                body = body.child(title(&p, "Prioridades"))
                    .child(sub(&p, "Marca DSCP: Crítica 46 · Alta 34 · Normal sin marca · Baja 8. Toca una app para pasarla a la siguiente.".into()));
                let mut cols = h_flex().gap(rems(0.75)).items_start();
                for prio in store::PRIORITIES {
                    let mut col = v_flex().flex_1().gap(rems(0.5))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(prio));
                    for r in rules.values().filter(|r| r.priority == prio) {
                        let path = r.path.clone();
                        col = col.child(card(&p).p(rems(0.625)).id(format!("prio-{path}")).cursor_pointer()
                            .child(div().truncate().child(r.app.clone()))
                            .on_click(cx.listener(move |_, _, _, cx| {
                                let mut c = core::core();
                                if let Some(rr) = c.rules.get_mut(&path) {
                                    let i = store::PRIORITIES.iter().position(|x| *x == rr.priority).unwrap_or(2);
                                    rr.priority = store::PRIORITIES[(i + 1) % 4].into();
                                }
                                let rs = c.rules.clone();
                                if let Some(rr) = rs.get(&path) { c.set_rule(rr.clone()); }
                                drop(c); cx.notify();
                            })));
                    }
                    cols = cols.child(col);
                }
                body = body.child(cols);
            }
            7 => { // Cuotas
                body = body.child(title(&p, "Cuotas"));
                if quotas.is_empty() { body = body.child(card(&p).child(sub(&p, "Sin cuotas. Pon un tope diario o mensual a una app.".into()))); }
                for q in quotas.values() {
                    let frac = if q.limit_bytes() > 0 { (q.used as f32 / q.limit_bytes() as f32).min(1.) } else { 0. };
                    body = body.child(card(&p).child(v_flex().gap(rems(0.375))
                        .child(h_flex().child(div().flex_1().child(q.app.clone()))
                            .when(q.triggered, |d| d.child(pill(&p, "Alcanzada".into(), true))))
                        .child(sub(&p, format!("{} de {} {} · al llegar: {}",
                            backend::fmt_bytes(q.used), backend::fmt_bytes(q.limit_bytes()),
                            if q.period == 0 { "hoy" } else { "este mes" },
                            store::QUOTA_ACTIONS[q.action.min(2)])))
                        .child(div().h(px(6.)).rounded_full().bg(p.muted)
                            .child(div().h_full().rounded_full().bg(p.primary).w(px(600. * frac))))));
                }
            }
            8 => { // Estadísticas
                body = body.child(title(&p, "Estadísticas"))
                    .child(h_flex().gap(rems(0.75))
                        .child(card(&p).flex_1().child(v_flex().child(sub(&p, "Descargado hoy".into()))
                            .child(div().text_size(rems(1.125)).font_weight(FontWeight::SEMIBOLD).child(backend::fmt_bytes(today.total[0])))))
                        .child(card(&p).flex_1().child(v_flex().child(sub(&p, "Enviado hoy".into()))
                            .child(div().text_size(rems(1.125)).font_weight(FontWeight::SEMIBOLD).child(backend::fmt_bytes(today.total[1])))))
                        .child(card(&p).flex_1().child(v_flex().child(sub(&p, "Red local incluida".into()))
                            .child(div().text_size(rems(1.125)).font_weight(FontWeight::SEMIBOLD)
                                .child(backend::fmt_bytes(today.lan[0] + today.lan[1]))))));
                let mut apps: Vec<_> = today.apps.values().collect();
                apps.sort_by_key(|a| std::cmp::Reverse(a.rx + a.tx));
                let mut t = card(&p).p(rems(0.5));
                for a in apps.iter().take(15) {
                    t = t.child(h_flex().px(rems(0.625)).py(rems(0.4375))
                        .child(div().flex_1().truncate().child(a.app.clone()))
                        .child(div().w(px(120.)).child(format!("↓ {}", backend::fmt_bytes(a.rx))))
                        .child(div().w(px(120.)).child(format!("↑ {}", backend::fmt_bytes(a.tx)))));
                }
                body = body.child(t);
            }
            9 => { // Historial
                let rows = store::read_history(&store::now().day_key());
                body = body.child(title(&p, "Historial"))
                    .child(sub(&p, format!("{} conexiones registradas hoy", rows.len())));
                let mut t = card(&p).p(rems(0.5));
                for r in rows.iter().rev().take(60) {
                    t = t.child(h_flex().px(rems(0.625)).py(rems(0.375)).gap(rems(0.5)).text_size(rems(0.8125))
                        .child(div().w(px(80.)).child(r.time.clone()))
                        .child(div().flex_1().truncate().child(r.app.clone()))
                        .child(div().w(px(220.)).truncate().child(r.remote.clone()))
                        .child(pill(&p, r.action.clone(), r.action == "bloqueada")));
                }
                body = body.child(t);
            }
            10 => { // Ajustes
                body = body.child(title(&p, "Ajustes"))
                    .child(card(&p).child(v_flex().gap(rems(0.625))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("Apariencia"))
                        .child(h_flex().gap(rems(0.5)).children(["Claro", "Oscuro", "Sistema"].iter().enumerate().map(|(i, name)| {
                            let on = settings.theme == i;
                            div().id(format!("th-{i}")).px(rems(0.875)).py(rems(0.4375)).rounded(px(6.)).cursor_pointer()
                                .bg(if on { p.primary } else { p.muted })
                                .text_color(if on { rgb(0xffffff) } else { p.fg }).child(*name)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut c = core::core(); c.settings.theme = i;
                                    let s = c.settings.clone(); let accent = s.accent; c.update_settings(s); drop(c);
                                    this.dark = match i { 0 => false, 1 => true,
                                        _ => system::system_light().map(|l| !l).unwrap_or(true) };
                                    apply_theme(this.dark, accent, cx); cx.notify();
                                }))
                        })))
                        .child(sub(&p, "Color de acento".into()))
                        .child(h_flex().gap(rems(0.5)).children(ACCENTS.iter().enumerate().map(|(i, (hex, _))| {
                            div().id(format!("ac-{i}")).size(px(26.)).rounded_full().cursor_pointer().bg(rgb(*hex))
                                .when(settings.accent == i, |d| d.border_2().border_color(p.fg))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut c = core::core(); c.settings.accent = i;
                                    let s = c.settings.clone(); c.update_settings(s); drop(c);
                                    apply_theme(this.dark, i, cx); cx.notify();
                                }))
                        })))
                        .child(self.switch(&p, "sw-compact", "Filas compactas", settings.compact, |s| s.compact = !s.compact, cx))))
                    .child(card(&p).child(v_flex()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child("General"))
                        .child(self.switch(&p, "sw-auto", "Abrir al iniciar Windows", settings.autostart,
                            |s| { s.autostart = !s.autostart; system::set_autostart(s.autostart); }, cx))
                        .child(self.switch(&p, "sw-tray", "Cerrar a la bandeja", settings.close_to_tray, |s| s.close_to_tray = !s.close_to_tray, cx))
                        .child(self.switch(&p, "sw-upd", "Comprobar actualizaciones al abrir", settings.check_updates, |s| s.check_updates = !s.check_updates, cx))
                        .child(self.switch(&p, "sw-stats", "Guardar estadísticas", settings.stats_on, |s| s.stats_on = !s.stats_on, cx))
                        .child(self.switch(&p, "sw-hist", "Guardar historial", settings.history_on, |s| s.history_on = !s.history_on, cx))))
                    .child(self.donate_card(&p, cx));
            }
            _ => { // Actualizaciones
                let checking = self.update_rx.is_some();
                body = body.child(title(&p, "Actualizaciones"))
                    .child(card(&p).child(v_flex().gap(rems(0.625))
                        .child(h_flex().gap(rems(0.75))
                            .child(div().size(px(44.)).rounded(px(10.)).bg(p.primary))
                            .child(v_flex().flex_1()
                                .child(div().font_weight(FontWeight::SEMIBOLD).child(
                                    if self.update_url.is_some() { "Hay una versión nueva de Grifo" } else { "Grifo está al día" }))
                                .child(sub(&p, format!("Instalada {} · {}", backend::VERSION, self.update_text)))))
                        .child(h_flex().gap(rems(0.5))
                            .child(self.btn(&p, "upd-check", if checking { "Comprobando…" } else { "Comprobar ahora" }, false,
                                |this, cx| { this.start_update_check(); cx.notify(); }, cx))
                            .when_some(self.update_url.clone(), |d, url| d.child(
                                self.btn(&p, "upd-dl", "Descargar", true,
                                    move |_, _| system::open_url(&url), cx))))))
                    .child(sub(&p, "Se comprueba al abrir contra GitHub Releases de kevxxoo/grifo.".into()))
                    .child(self.donate_card(&p, cx));
            }
        }

        let mut root = v_flex().size_full().bg(p.bg).text_color(p.fg)
            .child(TitleBar::new().h(px(48.)).bg(p.sidebar).border_b_1().border_color(p.border)
                .child(h_flex().px(rems(0.75)).gap(rems(0.5))
                    .child(sub(&p, "Este equipo".into())).child(sub(&p, "›".into()))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_size(rems(0.875)).child(PAGES[self.page]))))
            .child(h_flex().flex_1().min_h_0().items_start()
                .child(rail)
                .child(div().id("body").flex_1().min_w_0().h_full().overflow_y_scrollbar()
                    .track_scroll(&self.scroll).child(body)));
        if !notices.is_empty() {
            root = root.child(v_flex().absolute().bottom(rems(1.)).right(rems(1.)).gap(rems(0.5))
                .children(notices.iter().map(|(t, warn)| {
                    card(&p).w(px(360.)).child(div().text_size(rems(0.8125))
                        .text_color(if *warn { rgb(0xd97706) } else { p.fg }).child(t.clone()))
                })));
        }
        root
    }
}

impl GrifoView {
    fn donate_card(&self, p: &Pal, cx: &mut Context<Self>) -> Div {
        let qr = qrcodegen::QrCode::encode_text(DONATE_ADDR, qrcodegen::QrCodeEcc::Medium).ok();
        let mut qr_div = v_flex().p(rems(0.5)).rounded(px(8.)).bg(rgb(0xffffff));
        if let Some(q) = qr {
            for y in 0..q.size() {
                qr_div = qr_div.child(h_flex().children((0..q.size()).map(|x| {
                    div().size(px(3.)).bg(if q.get_module(x, y) { rgb(0x000000) } else { rgb(0xffffff) })
                })));
            }
        }
        card(p).child(h_flex().gap(rems(1.)).items_start()
            .child(qr_div)
            .child(v_flex().flex_1().gap(rems(0.375))
                .child(div().font_weight(FontWeight::SEMIBOLD).child("Donar"))
                .child(sub(p, "Grifo es gratis. Si te sirve, puedes apoyar con USDT por BEP20 · BNB Smart Chain. Envía solo por esa red.".into()))
                .child(div().text_size(rems(0.75)).truncate().child(DONATE_ADDR))
                .child(self.btn(p, "donate-copy", "Copiar dirección", false,
                    |_, cx| { cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(DONATE_ADDR.into()));
                              core::core().notify("Dirección copiada al portapapeles.", false); cx.notify(); }, cx))))
    }
}

fn main() {
    let tray = std::env::args().any(|a| a == "--tray");
    if !system::single_instance() { return; }
    let _ = core::core();
    core::start(|| {});
    system::spawn_tray();
    let _ = tray;
    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(1360.), px(860.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1020.), px(640.))),
            ..TitleBar::window_options()
        };
        let _ = gpui_kit::open_window(options, cx, |_, cx| cx.new(GrifoView::new));
        cx.activate(true);
    });
}
