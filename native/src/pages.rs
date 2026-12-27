//! Las doce páginas de Grifo con el aspecto de Glint: cabeceras, tarjetas, listas con hover y
//! acciones rápidas. Todo lo que se ve sale del motor real (`core`) y del backend (`backend`).

use crate::glint::{self, Tokens};
use crate::ui::{self, Btn};
use crate::{backend, core, store, system, GrifoView};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{div, px, relative, rems, Context, FontWeight, Hsla};

/// Primera letra de la app para el monograma.
pub fn initials(n: &str) -> String {
    n.chars()
        .filter(|c| c.is_alphanumeric())
        .take(1)
        .collect::<String>()
        .to_uppercase()
}

/// Monograma de la aplicación (círculo con su inicial).
fn app_badge(t: &Tokens, name: &str) -> gpui_kit::Div {
    h_flex()
        .size(px(26.))
        .flex_none()
        .justify_center()
        .rounded(px(glint::RADIUS))
        .bg(t.primary.opacity(0.14))
        .text_color(t.primary)
        .text_size(rems(glint::XS))
        .font_weight(FontWeight::SEMIBOLD)
        .child(initials(name))
}

/// Estado de una fila: hover y, si está activa, selección.
fn row(t: &Tokens, id: impl Into<gpui_kit::ElementId>) -> gpui_kit::Stateful<gpui_kit::Div> {
    h_flex()
        .id(id)
        .w_full()
        .min_h(px(40.))
        .px(rems(0.625))
        .gap(rems(0.5))
        .rounded(px(glint::RADIUS_ROW))
        .hover(move |s| s.bg(t.accent))
}

/// Página actual completa (sin el raíl ni la barra de título).
impl GrifoView {
    pub(crate) fn page_body(&self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let t = glint::tokens(cx).clone();
        let body = v_flex()
            .w_full()
            .max_w(px(1180.))
            .px(rems(1.75))
            .py(rems(1.5))
            .gap(rems(1.0));
        match self.page {
            0 => body.child(self.page_activity(&t, cx)),
            1 => body.child(self.page_filters(&t, cx)),
            2 => body.child(self.page_apps(&t, cx)),
            3 => body.child(self.page_networks(&t, cx)),
            4 => body.child(self.page_rules(&t, cx)),
            5 => body.child(self.page_blocker(&t, cx)),
            6 => body.child(self.page_priorities(&t, cx)),
            7 => body.child(self.page_quotas(&t, cx)),
            8 => body.child(self.page_stats(&t, cx)),
            9 => body.child(self.page_history(&t, cx)),
            10 => body.child(self.page_settings(&t, cx)),
            _ => body.child(self.page_updates(&t, cx)),
        }
    }

    // -----------------------------------------------------------------------
    // 0 · Actividad
    // -----------------------------------------------------------------------
    fn page_activity(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (snap, rules, settings, today) = {
            let c = core::core();
            (
                c.snap.clone(),
                c.rules.clone(),
                c.settings.clone(),
                c.today.clone(),
            )
        };
        let units = settings.units;
        let estado = if snap.demo {
            "Modo demostración"
        } else if snap.etw_ok {
            "Red real de Windows (ETW)"
        } else {
            "Sin medición por app (¿administrador?)"
        };

        let mut page = v_flex().w_full().gap(rems(0.875)).child(
            h_flex()
                .w_full()
                .items_start()
                .gap(rems(1.0))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(ui::page_header(
                            t,
                            "Actividad",
                            format!(
                                "{} aplicaciones · {} conexiones en vivo · {}",
                                snap.apps.len(),
                                snap.conns.len(),
                                estado
                            ),
                        )),
                )
                .child(
                    h_flex()
                        .gap(rems(0.5))
                        .flex_none()
                        .child(self.engine_chip(t, "act-lim", "Limitador", settings.limiter_on, cx))
                        .child(self.engine_chip(t, "act-blk", "Bloqueador", settings.blocker_on, cx))
                        .child(self.engine_chip(t, "act-pri", "Prioridades", settings.prio_on, cx)),
                ),
        );

        // Resumen de velocidad: tres tarjetas como las de Glint.
        let lan_rx = snap.lan_rx_bps.min(snap.rx_bps);
        let lan_tx = snap.lan_tx_bps.min(snap.tx_bps);
        page = page.child(
            h_flex()
                .w_full()
                .gap(rems(0.75))
                .child(ui::stat(
                    t,
                    IconName::ArrowDown,
                    "Bajada ahora",
                    backend::fmt_speed(snap.rx_bps, units),
                    Some(&format!("Internet {} · Red local {}", backend::fmt_speed(snap.rx_bps - lan_rx, units), backend::fmt_speed(lan_rx, units))),
                ))
                .child(ui::stat(
                    t,
                    IconName::ArrowUp,
                    "Subida ahora",
                    backend::fmt_speed(snap.tx_bps, units),
                    Some(&format!("Internet {} · Red local {}", backend::fmt_speed(snap.tx_bps - lan_tx, units), backend::fmt_speed(lan_tx, units))),
                ))
                .child(ui::stat(
                    t,
                    IconName::Database,
                    "Hoy",
                    format!("↓ {} · ↑ {}", backend::fmt_bytes(today.total[0]), backend::fmt_bytes(today.total[1])),
                    Some(&format!("Red local {}", backend::fmt_bytes(today.lan[0] + today.lan[1]))),
                )),
        );

        // Filtro activo (guardado).
        if let Some(idx) = self.custom_filter {
            if let Some(f) = settings.filters.get(idx) {
                let label = format!("Filtro «{}» · {} «{}»", f.name, store::FILTER_FIELDS[f.field.min(4)], f.value);
                page = page.child(
                    h_flex()
                        .gap(rems(0.5))
                        .child(ui::badge(t, label, t.primary))
                        .child(
                            ui::button(t, "clear-custom-filter", "Quitar", Btn::Ghost)
                                .h(px(26.))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.custom_filter = None;
                                    this.act_filter = 0;
                                    cx.notify();
                                })),
                        ),
                );
            }
        }

        // Barra de herramientas: buscador + vistas segmentadas.
        let views = ["Todo", "En línea", "Sin conexión", "Con regla", "Ocultas"];
        let mut trough = ui::seg_trough().bg(t.muted);
        for (i, name) in views.iter().enumerate() {
            let active = self.act_filter == i;
            trough = trough.child(
                ui::seg_item(t, ("act-view", i), *name, active).on_click(cx.listener(move |this, _, _, cx| {
                    this.act_filter = i;
                    this.custom_filter = None;
                    cx.notify();
                })),
            );
        }
        page = page.child(
            h_flex()
                .w_full()
                .gap(rems(0.75))
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .h(px(32.))
                        .max_w(px(360.))
                        .px(rems(0.625))
                        .gap(rems(0.5))
                        .rounded(px(glint::RADIUS_FIELD))
                        .bg(t.field)
                        .border_1()
                        .border_color(t.input)
                        .child(ui::icon(IconName::Search, 14., t.muted_foreground))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(gpui_kit::component::input::Input::new(&self.search_input).appearance(false).focus_bordered(false)),
                        ),
                )
                .child(div().flex_1())
                .child(trough),
        );

        // Tabla de aplicaciones.
        let query = self.search_query.trim().to_lowercase();
        let hidden = &settings.hidden;
        let active_custom = self.custom_filter.and_then(|i| settings.filters.get(i)).cloned();

        let mut apps: Vec<&backend::AppRow> = snap
            .apps
            .iter()
            .filter(|a| {
                let is_hidden = hidden.contains(&a.path);
                if self.act_filter == 4 {
                    return is_hidden;
                }
                if is_hidden {
                    return false;
                }
                match self.act_filter {
                    1 => a.established > 0 || a.conns > 0,
                    2 => a.established == 0 && a.conns == 0,
                    3 => rules.contains_key(&a.path),
                    _ => true,
                }
            })
            .filter(|a| {
                if query.is_empty() {
                    return true;
                }
                a.name.to_lowercase().contains(&query) || a.path.to_lowercase().contains(&query)
            })
            .filter(|a| match &active_custom {
                None => true,
                Some(f) => custom_matches(f, a),
            })
            .collect();
        apps.sort_by(|a, b| (b.dl + b.ul).cmp(&(a.dl + a.ul)).then(a.name.cmp(&b.name)));

        let mut table = v_flex().w_full().p(rems(0.375)).child(
            h_flex()
                .w_full()
                .px(rems(0.625))
                .py(rems(0.375))
                .gap(rems(0.5))
                .text_size(rems(glint::XS))
                .text_color(t.muted_foreground)
                .child(div().w(px(26.)).flex_none())
                .child(div().flex_1().min_w_0().child("Aplicación"))
                .child(div().w(px(180.)).flex_none().child("Regla"))
                .child(h_flex().w(px(96.)).flex_none().justify_end().child("Bajada"))
                .child(h_flex().w(px(96.)).flex_none().justify_end().child("Subida"))
                .child(h_flex().w(px(64.)).flex_none().justify_end().child("Conex."))
                .child(div().w(px(68.)).flex_none()),
        );

        if apps.is_empty() {
            table = table.child(ui::empty(
                t,
                IconName::Activity,
                if snap.apps.is_empty() {
                    "Primera medición en curso…"
                } else if self.act_filter == 4 {
                    "No hay aplicaciones ocultas."
                } else {
                    "Ninguna aplicación coincide con el filtro."
                },
            ));
        }

        let show_hidden = self.act_filter == 4;
        for a in apps.iter().take(200) {
            let path = a.path.clone();
            let path_block = a.path.clone();
            let path_hide = a.path.clone();
            let name = a.name.clone();
            let rule = rules.get(&a.path);
            let blocked = rule.map(|r| r.blocked && r.enabled).unwrap_or(false);
            let icon_name = if blocked { IconName::ShieldCheck } else { IconName::ShieldBan };
            let summary = rule.map(|r| r.summary()).unwrap_or_else(|| "Sin regla".into());

            table = table.child(ui::hairline(t)).child(
                row(t, format!("app-row-{path}"))
                    .child(app_badge(t, &a.name))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .py(rems(0.375))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(rems(glint::SM))
                                    .text_color(t.foreground)
                                    .child(a.name.clone()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(rems(glint::XS))
                                    .text_color(t.muted_foreground)
                                    .child(backend::short_path(&a.path, 72)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(180.))
                            .flex_none()
                            .truncate()
                            .text_size(rems(glint::XS))
                            .text_color(if rule.is_some() { t.foreground } else { t.muted_foreground })
                            .child(summary),
                    )
                    .child(
                        h_flex()
                            .w(px(96.))
                            .flex_none()
                            .justify_end()
                            .text_size(rems(glint::SM))
                            .text_color(if a.dl > 0 { t.foreground } else { t.muted_foreground })
                            .child(backend::fmt_speed(a.dl, units)),
                    )
                    .child(
                        h_flex()
                            .w(px(96.))
                            .flex_none()
                            .justify_end()
                            .text_size(rems(glint::SM))
                            .text_color(if a.ul > 0 { t.foreground } else { t.muted_foreground })
                            .child(backend::fmt_speed(a.ul, units)),
                    )
                    .child(
                        h_flex()
                            .w(px(64.))
                            .flex_none()
                            .justify_end()
                            .text_size(rems(glint::SM))
                            .text_color(t.muted_foreground)
                            .child(a.conns.to_string()),
                    )
                    .child(
                        h_flex()
                            .w(px(68.))
                            .flex_none()
                            .justify_end()
                            .gap(px(2.))
                            .when(!show_hidden, |d| {
                                d.child(
                                    ui::icon_button(t, format!("app-block-{path_block}"), icon_name, Btn::Ghost)
                                        .size(px(28.))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            toggle_block(&path_block, &name);
                                            cx.notify();
                                        })),
                                )
                            })
                            .child(
                                ui::icon_button(
                                    t,
                                    format!("app-hide-{path_hide}"),
                                    if show_hidden { IconName::Eye } else { IconName::EyeOff },
                                    Btn::Ghost,
                                )
                                .size(px(28.))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut c = core::core();
                                    let mut s = c.settings.clone();
                                    if show_hidden {
                                        s.hidden.retain(|p| p != &path_hide);
                                    } else if !s.hidden.contains(&path_hide) {
                                        s.hidden.push(path_hide.clone());
                                    }
                                    c.update_settings(s);
                                    drop(c);
                                    cx.notify();
                                })),
                            ),
                    ),
            );
        }

        page.child(ui::card(t).child(table))
    }

    /// Pastilla-botón de un motor (Limitador / Bloqueador / Prioridades) con su interruptor.
    fn engine_chip(
        &self,
        t: &Tokens,
        id: &'static str,
        label: &'static str,
        on: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        h_flex()
            .id(id)
            .h(px(32.))
            .px(rems(0.625))
            .gap(rems(0.5))
            .flex_none()
            .rounded(px(glint::RADIUS))
            .border_1()
            .border_color(if on { t.primary.opacity(0.45) } else { t.stroke })
            .bg(if on { t.primary.opacity(0.12) } else { t.card })
            .cursor_pointer()
            .hover(move |s| s.bg(if on { t.primary.opacity(0.18) } else { t.accent }))
            .on_click(cx.listener(move |_, _, _, cx| {
                let mut c = core::core();
                let mut s = c.settings.clone();
                match id {
                    "act-lim" => s.limiter_on = !s.limiter_on,
                    "act-blk" => s.blocker_on = !s.blocker_on,
                    _ => s.prio_on = !s.prio_on,
                }
                c.update_settings(s);
                drop(c);
                cx.notify();
            }))
            .child(div().size(px(7.)).rounded_full().bg(if on { t.primary } else { t.muted_foreground.opacity(0.5) }))
            .child(
                div()
                    .text_size(rems(glint::SM))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if on { t.foreground } else { t.muted_foreground })
                    .child(label),
            )
    }

    // -----------------------------------------------------------------------
    // 1 · Filtros
    // -----------------------------------------------------------------------
    fn page_filters(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let settings = core::core().settings.clone();
        let mut page = v_flex()
            .w_full()
            .gap(rems(0.875))
            .child(ui::page_header(t, "Filtros", "Los filtros solo cambian la vista de Actividad; no bloquean ni limitan nada."));

        page = page.child(ui::section(t, "Vistas integradas"));
        let mut card = v_flex().p(rems(0.375));
        let views: [(&str, IconName, &str); 5] = [
            ("Todo", IconName::List, "Todas las aplicaciones visibles"),
            ("En línea", IconName::Wifi, "Solo las que tienen conexiones ahora"),
            ("Sin conexión", IconName::WifiOff, "Las que no tienen conexiones"),
            ("Con regla", IconName::ScrollText, "Las que ya tienen una regla"),
            ("Ocultas", IconName::EyeOff, "Las que ocultaste de la lista"),
        ];
        for (i, (name, ic, desc)) in views.iter().enumerate() {
            card = card
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    row(t, ("filters-view", i))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.page = 0;
                            this.act_filter = i;
                            this.custom_filter = None;
                            cx.notify();
                        }))
                        .child(ui::icon(*ic, 16., t.muted_foreground))
                        .child(div().flex_1().text_size(rems(glint::SM)).child(*name))
                        .child(div().text_size(rems(glint::XS)).text_color(t.muted_foreground).child(*desc))
                        .child(ui::icon(IconName::ChevronRight, 14., t.muted_foreground)),
                );
        }
        page = page.child(ui::card(t).child(card));

        page = page.child(ui::section(t, "Filtros guardados"));
        if settings.filters.is_empty() {
            page = page.child(ui::card(t).child(ui::empty(t, IconName::ListFilter, "Sin filtros guardados. Crea uno desde una regla o un destino.")));
        } else {
            let mut saved = v_flex().p(rems(0.375));
            for (i, f) in settings.filters.iter().enumerate() {
                saved = saved
                    .when(i > 0, |d| d.child(ui::hairline(t)))
                    .child(
                        row(t, ("filter-saved", i))
                            .child(ui::icon(IconName::ListFilter, 16., t.primary))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().text_size(rems(glint::SM)).truncate().child(f.name.clone()))
                                    .child(
                                        div()
                                            .text_size(rems(glint::XS))
                                            .text_color(t.muted_foreground)
                                            .truncate()
                                            .child(format!("{} «{}»", store::FILTER_FIELDS[f.field.min(4)], f.value)),
                                    ),
                            )
                            .child(
                                ui::button(t, ("filter-apply", i), "Ver en Actividad", Btn::Secondary)
                                    .h(px(28.))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.page = 0;
                                        this.act_filter = 0;
                                        this.custom_filter = Some(i);
                                        cx.notify();
                                    })),
                            ),
                    );
            }
            page = page.child(ui::card(t).child(saved));
        }
        page
    }

    // -----------------------------------------------------------------------
    // 2 · Aplicaciones
    // -----------------------------------------------------------------------
    fn page_apps(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (snap, known, rules) = {
            let c = core::core();
            (c.snap.clone(), c.known.clone(), c.rules.clone())
        };
        let online = snap.apps.iter().filter(|a| a.established > 0).count();
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Aplicaciones",
            format!("{} conocidas · {} en línea ahora", known.len(), online),
        ));

        if known.is_empty() {
            return page.child(ui::card(t).child(ui::empty(t, IconName::AppWindow, "Todavía no hay aplicaciones conocidas.")));
        }

        let mut list = v_flex().p(rems(0.375));
        for (i, (path, k)) in known.iter().enumerate() {
            let live = snap.apps.iter().any(|a| &a.path == path && a.established > 0);
            let p_block = path.clone();
            let p_allow = path.clone();
            let rule = rules.get(path).map(|r| r.summary());
            let (label, tone) = match k.decision {
                0 => ("Permitida", t.success),
                1 => ("Bloqueada", t.destructive),
                _ => ("Pendiente", t.warning),
            };
            list = list
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    row(t, format!("known-row-{path}"))
                        .child(app_badge(t, &k.app))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().truncate().text_size(rems(glint::SM)).child(k.app.clone()))
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(rems(glint::XS))
                                        .text_color(t.muted_foreground)
                                        .child(rule.unwrap_or_else(|| format!("{} · primera vez {}", backend::short_path(path, 48), k.first_seen))),
                                ),
                        )
                        .when(live, |d| d.child(ui::badge(t, "En línea", t.success)))
                        .child(ui::badge(t, label, tone))
                        .child(
                            if k.decision == 0 {
                                ui::button(t, format!("known-block-{path}"), "Bloquear", Btn::Secondary)
                                    .h(px(28.))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        core::core().decide(&p_block, false);
                                        cx.notify();
                                    }))
                            } else {
                                ui::button(t, format!("known-allow-{path}"), "Permitir", Btn::Secondary)
                                    .h(px(28.))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        core::core().decide(&p_allow, true);
                                        cx.notify();
                                    }))
                            },
                        ),
                );
        }
        page.child(ui::card(t).child(list))
    }

    // -----------------------------------------------------------------------
    // 3 · Redes
    // -----------------------------------------------------------------------
    fn page_networks(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (snap, today, units) = {
            let c = core::core();
            (c.snap.clone(), c.today.clone(), c.settings.units)
        };
        let lan_rx = snap.lan_rx_bps.min(snap.rx_bps);
        let lan_tx = snap.lan_tx_bps.min(snap.tx_bps);

        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Redes",
            "Zonas Internet y Red local por separado: la red local no consume tu enlace.",
        ));
        page = page.child(
            h_flex()
                .w_full()
                .gap(rems(0.75))
                .child(ui::stat(
                    t,
                    IconName::Globe,
                    "Internet ahora",
                    format!("↓ {} · ↑ {}", backend::fmt_speed(snap.rx_bps - lan_rx, units), backend::fmt_speed(snap.tx_bps - lan_tx, units)),
                    None,
                ))
                .child(ui::stat(
                    t,
                    IconName::Wifi,
                    "Red local ahora",
                    format!("↓ {} · ↑ {}", backend::fmt_speed(lan_rx, units), backend::fmt_speed(lan_tx, units)),
                    None,
                ))
                .child(ui::stat(
                    t,
                    IconName::Database,
                    "Hoy",
                    format!("↓ {} · ↑ {}", backend::fmt_bytes(today.total[0]), backend::fmt_bytes(today.total[1])),
                    Some(&format!("Red local {}", backend::fmt_bytes(today.lan[0] + today.lan[1]))),
                )),
        );

        let conns: Vec<&backend::Conn> = snap.conns.iter().filter(|c| backend::meaningful_remote(&c.remote)).collect();
        let mut list = v_flex().p(rems(0.375));
        if conns.is_empty() {
            list = list.child(ui::empty(t, IconName::Globe, "Sin destinos remotos ahora mismo."));
        }
        for (i, c) in conns.iter().take(80).enumerate() {
            let lan = backend::remote_is_lan(&c.remote);
            list = list
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    row(t, ("dest-row", i))
                        .child(ui::icon(if lan { IconName::Wifi } else { IconName::Globe }, 15., if lan { t.success } else { t.muted_foreground }))
                        .child(div().w(px(200.)).flex_none().truncate().text_size(rems(glint::SM)).child(c.remote.clone()))
                        .child(div().flex_1().min_w_0().truncate().text_size(rems(glint::XS)).text_color(t.muted_foreground).child(c.app.clone()))
                        .child(
                            div()
                                .text_size(rems(glint::XS))
                                .text_color(t.muted_foreground)
                                .child(format!("{} · {}", c.proto, c.state)),
                        )
                        .child(ui::badge(t, if lan { "Red local" } else { "Internet" }, if lan { t.success } else { t.primary })),
                );
        }
        page.child(
            ui::card(t).child(
                v_flex()
                    .child(
                        h_flex()
                            .px(rems(1.0))
                            .py(rems(0.625))
                            .justify_between()
                            .child(div().text_size(rems(glint::SM)).font_weight(FontWeight::SEMIBOLD).child("Destinos"))
                            .child(ui::badge(t, conns.len().to_string(), t.muted_foreground)),
                    )
                    .child(ui::hairline(t))
                    .child(list),
            ),
        )
    }

    // -----------------------------------------------------------------------
    // 4 · Reglas
    // -----------------------------------------------------------------------
    fn page_rules(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (rules, settings) = {
            let c = core::core();
            (c.rules.clone(), c.settings.clone())
        };
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Reglas",
            "Límite de subida, bloqueo, prioridad y horario por aplicación. Se reaplican al arrancar.",
        ));

        page = page.child(
            ui::card(t).child(
                v_flex()
                    .p(rems(0.5))
                    .child(ui::switch_row(
                        t,
                        "Limitador (QoS de subida)",
                        Some("La subida se limita de verdad con QoS de Windows; requiere administrador."),
                        ui::switch(t, "sw-lim", settings.limiter_on).on_click(cx.listener(|_, _, _, cx| {
                            let mut c = core::core();
                            let mut s = c.settings.clone();
                            s.limiter_on = !s.limiter_on;
                            c.update_settings(s);
                            drop(c);
                            cx.notify();
                        })),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Bloqueador (firewall de Windows)",
                        Some("Bloquea la entrada y la salida con reglas del firewall; requiere administrador."),
                        ui::switch(t, "sw-blk", settings.blocker_on).on_click(cx.listener(|_, _, _, cx| {
                            let mut c = core::core();
                            let mut s = c.settings.clone();
                            s.blocker_on = !s.blocker_on;
                            c.update_settings(s);
                            drop(c);
                            cx.notify();
                        })),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Prioridades (marca DSCP)",
                        Some("Crítica 46 · Alta 34 · Normal sin marca · Baja 8, con QoS de Windows."),
                        ui::switch(t, "sw-pri", settings.prio_on).on_click(cx.listener(|_, _, _, cx| {
                            let mut c = core::core();
                            let mut s = c.settings.clone();
                            s.prio_on = !s.prio_on;
                            c.update_settings(s);
                            drop(c);
                            cx.notify();
                        })),
                    )),
            ),
        );

        if rules.is_empty() {
            return page.child(ui::card(t).child(ui::empty(
                t,
                IconName::ScrollText,
                "Sin reglas todavía. En Actividad, pulsa el escudo de una app para bloquearla.",
            )));
        }

        let mut list = v_flex().p(rems(0.375));
        for (i, r) in rules.values().enumerate() {
            let path = r.path.clone();
            let path_toggle = r.path.clone();
            let enabled = r.enabled;
            let blocked = r.blocked;
            let path_block = r.path.clone();
            let name_block = r.app.clone();
            list = list
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    row(t, format!("rule-row-{}", r.path))
                        .child(app_badge(t, &r.app))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    h_flex()
                                        .gap(rems(0.375))
                                        .child(div().truncate().text_size(rems(glint::SM)).child(r.app.clone()))
                                        .when(!enabled, |d| d.child(ui::badge(t, "Pausada", t.muted_foreground))),
                                )
                                .child(
                                    div()
                                        .truncate()
                                        .text_size(rems(glint::XS))
                                        .text_color(t.muted_foreground)
                                        .child(r.summary()),
                                ),
                        )
                        .child(
                            ui::icon_button(t, format!("rule-block-{path_block}"), if blocked { IconName::ShieldCheck } else { IconName::ShieldBan }, Btn::Ghost)
                                .size(px(28.))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    toggle_block(&path_block, &name_block);
                                    cx.notify();
                                })),
                        )
                        .child(
                            ui::button(t, format!("rule-toggle-{path}"), if enabled { "Pausar" } else { "Activar" }, Btn::Secondary)
                                .h(px(28.))
                                .on_click(cx.listener(move |_, _, _, cx| {
                                    let mut c = core::core();
                                    let mut rr = c.rules.get(&path_toggle).cloned();
                                    if let Some(r) = &mut rr {
                                        r.enabled = !r.enabled;
                                        c.set_rule(r.clone());
                                    }
                                    drop(c);
                                    cx.notify();
                                })),
                        ),
                );
        }
        page.child(ui::card(t).child(list)).child(
            div()
                .text_size(rems(glint::XS))
                .text_color(t.muted_foreground)
                .child("La subida se limita con QoS real; la bajada queda guardada porque Windows no la aplica por app sin un driver propio."),
        )
    }

    // -----------------------------------------------------------------------
    // 5 · Bloqueador
    // -----------------------------------------------------------------------
    fn page_blocker(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let (settings, pending, known_count) = {
            let c = core::core();
            (c.settings.clone(), c.pending.clone(), c.known.len())
        };
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Bloqueador",
            "Decide qué hace Grifo cuando una aplicación nueva quiere conectarse.",
        ));

        let mut trough = ui::seg_trough().bg(t.muted);
        for (i, name) in ["Permitir", "Preguntar", "Denegar"].iter().enumerate() {
            let active = settings.blocker_mode == i;
            trough = trough.child(
                ui::seg_item(t, ("blocker-mode", i), *name, active).on_click(cx.listener(move |_, _, _, cx| {
                    let mut c = core::core();
                    let mut s = c.settings.clone();
                    s.blocker_mode = i;
                    c.update_settings(s);
                    drop(c);
                    cx.notify();
                })),
            );
        }
        page = page.child(
            ui::card(t).child(
                v_flex()
                    .p(rems(0.5))
                    .child(ui::switch_row(
                        t,
                        "Bloqueador activado",
                        None,
                        ui::switch(t, "sw-blk2", settings.blocker_on).on_click(cx.listener(|_, _, _, cx| {
                            let mut c = core::core();
                            let mut s = c.settings.clone();
                            s.blocker_on = !s.blocker_on;
                            c.update_settings(s);
                            drop(c);
                            cx.notify();
                        })),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "No tocar las aplicaciones de Windows",
                        Some("Las rutas del sistema (System32, Program Files de Windows…) nunca se preguntan ni bloquean."),
                        ui::switch(t, "sw-ex", settings.exempt_system).on_click(cx.listener(|_, _, _, cx| {
                            let mut c = core::core();
                            let mut s = c.settings.clone();
                            s.exempt_system = !s.exempt_system;
                            c.update_settings(s);
                            drop(c);
                            cx.notify();
                        })),
                    ))
                    .child(ui::hairline(t))
                    .child(
                        h_flex()
                            .py(rems(0.5))
                            .gap(rems(0.75))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .child(div().text_size(rems(glint::SM)).child("Modo para apps nuevas"))
                                    .child(
                                        div()
                                            .text_size(rems(glint::XS))
                                            .text_color(t.muted_foreground)
                                            .child(match settings.blocker_mode {
                                                0 => "Toda aplicación nueva se permite sin preguntar.",
                                                1 => "Cada aplicación nueva queda en espera hasta que decidas.",
                                                _ => "Toda aplicación nueva se bloquea automáticamente.",
                                            }),
                                    ),
                            )
                            .child(trough),
                    ),
            ),
        );

        if !pending.is_empty() {
            page = page.child(ui::section(t, &format!("Esperando tu decisión · {}", pending.len())));
            let mut list = v_flex().p(rems(0.375));
            for (i, (path, name)) in pending.iter().enumerate() {
                let p1 = path.clone();
                let p2 = path.clone();
                list = list
                    .when(i > 0, |d| d.child(ui::hairline(t)))
                    .child(
                        row(t, format!("pending-row-{path}"))
                            .child(app_badge(t, name))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().truncate().text_size(rems(glint::SM)).child(name.clone()))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(rems(glint::XS))
                                            .text_color(t.muted_foreground)
                                            .child(backend::short_path(path, 72)),
                                    ),
                            )
                            .child(
                                ui::button(t, format!("pending-allow-{path}"), "Permitir", Btn::Primary)
                                    .h(px(28.))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        core::core().decide(&p1, true);
                                        cx.notify();
                                    })),
                            )
                            .child(
                                ui::button(t, format!("pending-deny-{path}"), "Bloquear", Btn::Secondary)
                                    .h(px(28.))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        core::core().decide(&p2, false);
                                        cx.notify();
                                    })),
                            ),
                    );
            }
            page = page.child(ui::card(t).child(list));
        }

        page.child(
            div()
                .text_size(rems(glint::XS))
                .text_color(t.muted_foreground)
                .child(format!("{known_count} aplicaciones conocidas. Gestiona cada una en Aplicaciones.")),
        )
    }

    // -----------------------------------------------------------------------
    // 6 · Prioridades
    // -----------------------------------------------------------------------
    fn page_priorities(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let rules = core::core().rules.clone();
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Prioridades",
            "Marca DSCP: Crítica 46 · Alta 34 · Normal sin marca · Baja 8. Pulsa una app para pasarla a la siguiente.",
        ));
        let mut cols = h_flex().w_full().gap(rems(0.75)).items_start();
        let tones = [t.destructive, t.warning, t.muted_foreground, t.success];
        for (pi, prio) in store::PRIORITIES.iter().enumerate() {
            let mut col = v_flex().flex_1().min_w_0().gap(rems(0.5)).child(
                h_flex()
                    .gap(rems(0.375))
                    .child(div().size(px(7.)).rounded_full().bg(tones[pi]))
                    .child(div().text_size(rems(glint::SM)).font_weight(FontWeight::SEMIBOLD).child(*prio))
                    .child(div().flex_1())
                    .child(
                        ui::badge(
                            t,
                            rules.values().filter(|r| r.priority == *prio).count().to_string(),
                            t.muted_foreground,
                        ),
                    ),
            );
            for r in rules.values().filter(|r| r.priority == *prio) {
                let path = r.path.clone();
                col = col.child(
                    ui::card(t)
                        .p(rems(0.625))
                        .id(format!("prio-{path}"))
                        .cursor_pointer()
                        .hover(move |s| s.bg(t.selected))
                        .on_click(cx.listener(move |_, _, _, cx| {
                            let mut c = core::core();
                            if let Some(rr) = c.rules.get(&path).cloned() {
                                let mut rr = rr;
                                let i = store::PRIORITIES.iter().position(|x| *x == rr.priority).unwrap_or(2);
                                rr.priority = store::PRIORITIES[(i + 1) % 4].into();
                                c.set_rule(rr);
                            }
                            drop(c);
                            cx.notify();
                        }))
                        .child(div().truncate().text_size(rems(glint::SM)).child(r.app.clone())),
                );
            }
            cols = cols.child(col);
        }
        page.child(cols)
    }

    // -----------------------------------------------------------------------
    // 7 · Cuotas
    // -----------------------------------------------------------------------
    fn page_quotas(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let quotas = core::core().quotas.clone();
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Cuotas",
            "Tope diario o mensual por aplicación: al alcanzarlo se limita, bloquea o solo avisa.",
        ));
        if quotas.is_empty() {
            return page.child(ui::card(t).child(ui::empty(
                t,
                IconName::Database,
                "Sin cuotas. Pon un tope diario o mensual a una app.",
            )));
        }
        let mut list = v_flex().p(rems(0.375));
        for (i, q) in quotas.values().enumerate() {
            let path = q.path.clone();
            let frac = if q.limit_bytes() > 0 {
                (q.used as f32 / q.limit_bytes() as f32).min(1.)
            } else {
                0.
            };
            let tone = if q.triggered { t.destructive } else if frac > 0.8 { t.warning } else { t.primary };
            list = list
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    v_flex()
                        .id(format!("quota-row-{}", q.path))
                        .w_full()
                        .gap(rems(0.375))
                        .px(rems(0.625))
                        .py(rems(0.625))
                        .rounded(px(glint::RADIUS_ROW))
                        .child(
                            h_flex()
                                .gap(rems(0.5))
                                .child(app_badge(t, &q.app))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(div().truncate().text_size(rems(glint::SM)).child(q.app.clone()))
                                        .child(
                                            div()
                                                .text_size(rems(glint::XS))
                                                .text_color(t.muted_foreground)
                                                .child(format!(
                                                    "{} de {} · {} · al llegar: {}",
                                                    backend::fmt_bytes(q.used),
                                                    backend::fmt_bytes(q.limit_bytes()),
                                                    if q.period == 0 { "cada día" } else { "cada mes" },
                                                    store::QUOTA_ACTIONS[q.action.min(2)].to_lowercase()
                                                )),
                                        ),
                                )
                                .when(q.triggered, |d| d.child(ui::badge(t, "Alcanzada", t.destructive)))
                                .child(
                                    ui::button(t, format!("quota-reset-{}", q.path), "Reiniciar", Btn::Secondary)
                                        .h(px(28.))
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            core::core().reset_quota(&path);
                                            cx.notify();
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .h(px(6.))
                                .w_full()
                                .rounded_full()
                                .bg(t.muted)
                                .child(div().h_full().rounded_full().bg(tone).w(relative(frac))),
                        ),
                );
        }
        page.child(ui::card(t).child(list))
    }

    // -----------------------------------------------------------------------
    // 8 · Estadísticas
    // -----------------------------------------------------------------------
    fn page_stats(&self, t: &Tokens, _cx: &mut Context<Self>) -> gpui_kit::Div {
        let today = core::core().today.clone();
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Estadísticas",
            format!("Uso de hoy ({}), guardado por día en ~/.grifo/stats.", today.day),
        ));
        page = page.child(
            h_flex()
                .w_full()
                .gap(rems(0.75))
                .child(ui::stat(t, IconName::ArrowDown, "Descargado hoy", backend::fmt_bytes(today.total[0]), None))
                .child(ui::stat(t, IconName::ArrowUp, "Enviado hoy", backend::fmt_bytes(today.total[1]), None))
                .child(ui::stat(
                    t,
                    IconName::Wifi,
                    "Red local incluida",
                    backend::fmt_bytes(today.lan[0] + today.lan[1]),
                    Some("No consume tu enlace"),
                )),
        );

        let mut apps: Vec<&store::AppBytes> = today.apps.values().collect();
        apps.sort_by(|a, b| (b.rx + b.tx).cmp(&(a.rx + a.tx)));
        let max = apps.first().map(|a| a.rx + a.tx).unwrap_or(0).max(1);

        let mut list = v_flex().p(rems(0.375));
        if apps.is_empty() {
            list = list.child(ui::empty(t, IconName::ChartColumn, "Aún no hay tráfico contabilizado hoy."));
        }
        for (i, a) in apps.iter().take(25).enumerate() {
            let total = a.rx + a.tx;
            let share = total as f32 / max as f32;
            list = list
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    h_flex()
                        .w_full()
                        .gap(rems(0.625))
                        .px(rems(0.625))
                        .py(rems(0.5))
                        .child(app_badge(t, &a.app))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(rems(0.25))
                                .child(
                                    h_flex()
                                        .gap(rems(0.5))
                                        .child(div().flex_1().min_w_0().truncate().text_size(rems(glint::SM)).child(a.app.clone()))
                                        .child(
                                            div()
                                                .flex_none()
                                                .text_size(rems(glint::XS))
                                                .text_color(t.muted_foreground)
                                                .child(format!("↓ {} · ↑ {}", backend::fmt_bytes(a.rx), backend::fmt_bytes(a.tx))),
                                        ),
                                )
                                .child(
                                    div()
                                        .h(px(5.))
                                        .w_full()
                                        .rounded_full()
                                        .bg(t.muted)
                                        .child(div().h_full().rounded_full().bg(t.primary).w(relative(share))),
                                ),
                        )
                        .child(
                            h_flex()
                                .w(px(80.))
                                .flex_none()
                                .justify_end()
                                .text_size(rems(glint::SM))
                                .font_weight(FontWeight::MEDIUM)
                                .child(backend::fmt_bytes(total)),
                        ),
                );
        }
        page.child(ui::card(t).child(list))
    }

    // -----------------------------------------------------------------------
    // 9 · Historial
    // -----------------------------------------------------------------------
    fn page_history(&self, t: &Tokens, _cx: &mut Context<Self>) -> gpui_kit::Div {
        let rows = store::read_history(&store::now().day_key());
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Historial",
            format!("{} conexiones registradas hoy", rows.len()),
        ));
        let mut list = v_flex().p(rems(0.375));
        if rows.is_empty() {
            list = list.child(ui::empty(t, IconName::Clock, "Sin conexiones registradas todavía."));
        }
        for (i, r) in rows.iter().rev().take(150).enumerate() {
            let blocked = r.action.contains("bloqueada") || r.action.contains("denegada");
            list = list
                .when(i > 0, |d| d.child(ui::hairline(t)))
                .child(
                    h_flex()
                        .w_full()
                        .min_h(px(34.))
                        .px(rems(0.625))
                        .gap(rems(0.625))
                        .rounded(px(glint::RADIUS_ROW))
                        .hover(move |s| s.bg(t.accent))
                        .child(
                            div()
                                .w(px(64.))
                                .flex_none()
                                .text_size(rems(glint::XS))
                                .text_color(t.muted_foreground)
                                .child(r.time.clone()),
                        )
                        .child(div().w(px(160.)).flex_none().truncate().text_size(rems(glint::SM)).child(r.app.clone()))
                        .child(div().flex_1().min_w_0().truncate().text_size(rems(glint::XS)).text_color(t.muted_foreground).child(r.remote.clone()))
                        .child(div().flex_none().text_size(rems(glint::XS)).text_color(t.muted_foreground).child(r.zone.clone()))
                        .child(ui::badge(
                            t,
                            r.action.clone(),
                            if blocked { t.destructive } else { t.success },
                        )),
                );
        }
        page.child(ui::card(t).child(list))
    }

    // -----------------------------------------------------------------------
    // 10 · Ajustes
    // -----------------------------------------------------------------------
    fn page_settings(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let settings = core::core().settings.clone();
        let mut page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Ajustes",
            "Apariencia, arranque, bandeja y qué se guarda en ~/.grifo.",
        ));

        // Apariencia
        let mut trough = ui::seg_trough().bg(t.muted);
        for (i, name) in ["Claro", "Oscuro", "Sistema"].iter().enumerate() {
            trough = trough.child(
                ui::seg_item(t, ("theme", i), *name, settings.theme == i).on_click(cx.listener(move |this, _, _, cx| {
                    let mut c = core::core();
                    let mut s = c.settings.clone();
                    s.theme = i;
                    c.update_settings(s);
                    drop(c);
                    this.refresh_theme(cx);
                    cx.notify();
                })),
            );
        }
        let mut swatches = h_flex().gap(rems(0.5));
        for (i, (name, light, dark)) in glint::ACCENTS.iter().enumerate() {
            let tone: Hsla = gpui_kit::rgb(if t.dark { *dark } else { *light }).into();
            let selected = settings.accent == i;
            swatches = swatches.child(
                h_flex()
                    .id(("accent", i))
                    .size(px(26.))
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(tone)
                    .when(selected, |d| d.border_2().border_color(t.foreground))
                    .hover(|s| s.opacity(0.88))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let mut c = core::core();
                        let mut s = c.settings.clone();
                        s.accent = i;
                        c.update_settings(s);
                        drop(c);
                        this.refresh_theme(cx);
                        cx.notify();
                    }))
                    .when(selected, |d| {
                        d.child(ui::icon(IconName::Check, 14., t.primary_foreground))
                    }),
            );
            let _ = name;
        }
        page = page.child(
            ui::card(t).child(
                v_flex()
                    .p(rems(0.5))
                    .gap(rems(0.5))
                    .child(ui::section(t, "Apariencia"))
                    .child(
                        h_flex()
                            .gap(rems(0.75))
                            .py(rems(0.375))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .child(div().text_size(rems(glint::SM)).child("Tema"))
                                    .child(div().text_size(rems(glint::XS)).text_color(t.muted_foreground).child("Claro, oscuro o el de Windows")),
                            )
                            .child(trough),
                    )
                    .child(ui::hairline(t))
                    .child(
                        h_flex()
                            .gap(rems(0.75))
                            .py(rems(0.375))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .child(div().text_size(rems(glint::SM)).child("Color de acento"))
                                    .child(div().text_size(rems(glint::XS)).text_color(t.muted_foreground).child("Botones, selección y foco")),
                            )
                            .child(swatches),
                    )
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Filas compactas",
                        Some("Menos aire en listas y tablas"),
                        ui::switch(t, "sw-compact", settings.compact).on_click(cx.listener(|_, _, _, cx| {
                            let mut c = core::core();
                            let mut s = c.settings.clone();
                            s.compact = !s.compact;
                            c.update_settings(s);
                            drop(c);
                            cx.notify();
                        })),
                    )),
            ),
        );

        // General
        page = page.child(
            ui::card(t).child(
                v_flex()
                    .p(rems(0.5))
                    .child(ui::section(t, "General").pb(rems(0.25)))
                    .child(ui::switch_row(
                        t,
                        "Abrir al iniciar Windows",
                        None,
                        self.setting_switch(t, "sw-auto", settings.autostart, cx, |s| {
                            s.autostart = !s.autostart;
                            system::set_autostart(s.autostart);
                        }),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Cerrar a la bandeja",
                        Some("El icono muestra la velocidad en vivo"),
                        self.setting_switch(t, "sw-tray", settings.close_to_tray, cx, |s| s.close_to_tray = !s.close_to_tray),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Arrancar oculto en la bandeja",
                        None,
                        self.setting_switch(t, "sw-hidden", settings.start_hidden, cx, |s| s.start_hidden = !s.start_hidden),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Comprobar actualizaciones al abrir",
                        Some("Solo contra las versiones oficiales de GitHub (kevxxoo/grifo)"),
                        self.setting_switch(t, "sw-upd", settings.check_updates, cx, |s| s.check_updates = !s.check_updates),
                    )),
            ),
        );

        // Datos
        page = page.child(
            ui::card(t).child(
                v_flex()
                    .p(rems(0.5))
                    .child(ui::section(t, "Datos").pb(rems(0.25)))
                    .child(ui::switch_row(
                        t,
                        "Guardar estadísticas",
                        Some("Totales por app, hora y día en ~/.grifo/stats"),
                        self.setting_switch(t, "sw-stats", settings.stats_on, cx, |s| s.stats_on = !s.stats_on),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Guardar historial de conexiones",
                        Some("CSV por día en ~/.grifo/history"),
                        self.setting_switch(t, "sw-hist", settings.history_on, cx, |s| s.history_on = !s.history_on),
                    ))
                    .child(ui::hairline(t))
                    .child(ui::switch_row(
                        t,
                        "Avisar al alcanzar una cuota",
                        None,
                        self.setting_switch(t, "sw-quota", settings.notify_quota, cx, |s| s.notify_quota = !s.notify_quota),
                    ))
                    .child(ui::hairline(t))
                    .child(
                        h_flex()
                            .py(rems(0.5))
                            .gap(rems(0.75))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .child(div().text_size(rems(glint::SM)).child("Carpeta de datos"))
                                    .child(div().text_size(rems(glint::XS)).text_color(t.muted_foreground).child("settings.json, rules.json, quotas.json…")),
                            )
                            .child(
                                ui::button(t, "open-data", "Abrir ~/.grifo", Btn::Secondary).on_click(cx.listener(
                                    |_, _, _, _| {
                                        system::open_folder(&store::data_dir());
                                    },
                                )),
                            ),
                    ),
            ),
        );

        page.child(self.donate_card(t, cx))
    }

    // -----------------------------------------------------------------------
    // 11 · Actualizaciones
    // -----------------------------------------------------------------------
    fn page_updates(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let checking = self.update_rx.is_some();
        let page = v_flex().w_full().gap(rems(0.875)).child(ui::page_header(
            t,
            "Actualizaciones",
            "Comprueba si hay una versión nueva en GitHub Releases (kevxxoo/grifo).",
        ));
        let has_update = self.update_url.is_some();
        page.child(
            ui::card(t).child(
                h_flex()
                    .p(rems(0.75))
                    .gap(rems(0.75))
                    .child(
                        h_flex()
                            .size(px(44.))
                            .flex_none()
                            .justify_center()
                            .rounded(px(glint::RADIUS_XL))
                            .bg(t.primary.opacity(0.14))
                            .child(ui::icon(if has_update { IconName::Sparkles } else { IconName::Check }, 20., t.primary)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(rems(glint::MD))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(if has_update { "Hay una versión nueva de Grifo" } else { "Grifo está al día" }),
                            )
                            .child(
                                div()
                                    .text_size(rems(glint::XS))
                                    .text_color(t.muted_foreground)
                                    .child(format!("Instalada {} · {}", crate::VERSION, self.update_text)),
                            ),
                    )
                    .child(
                        ui::button(t, "upd-check", if checking { "Comprobando…" } else { "Comprobar ahora" }, Btn::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_update_check();
                                cx.notify();
                            })),
                    )
                    .when_some(self.update_url.clone(), |d, url| {
                        d.child(ui::button(t, "upd-dl", "Descargar", Btn::Primary).on_click(cx.listener(move |_, _, _, _| {
                            system::open_url(&url);
                        })))
                    }),
            ),
        )
        .child(self.donate_card(t, cx))
    }

    /// Tarjeta de donación con código QR de la dirección USDT BEP20.
    pub(crate) fn donate_card(&self, t: &Tokens, cx: &mut Context<Self>) -> gpui_kit::Div {
        let qr = qrcodegen::QrCode::encode_text(crate::DONATE_ADDR, qrcodegen::QrCodeEcc::Medium).ok();
        let mut qr_box = v_flex().p(rems(0.5)).flex_none().rounded(px(glint::RADIUS_LG)).bg(gpui_kit::rgb(0xffffff));
        if let Some(q) = qr {
            for y in 0..q.size() {
                qr_box = qr_box.child(h_flex().children((0..q.size()).map(|x| {
                    div().size(px(3.)).bg(gpui_kit::rgb(if q.get_module(x, y) { 0x000000 } else { 0xffffff }))
                })));
            }
        }
        ui::panel(t).child(
            h_flex()
                .gap(rems(1.0))
                .items_start()
                .child(qr_box)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(rems(0.375))
                        .child(ui::section(t, "Donar"))
                        .child(
                            div()
                                .text_size(rems(glint::SM))
                                .text_color(t.foreground)
                                .child("Grifo es gratis y sin telemetría. Si te sirve, puedes apoyar con USDT por BEP20 (BNB Smart Chain). Envía solo por esa red."),
                        )
                        .child(
                            div()
                                .pt(rems(0.25))
                                .text_size(rems(glint::XS))
                                .text_color(t.muted_foreground)
                                .child(crate::DONATE_ADDR),
                        )
                        .child(
                            ui::button(t, "donate-copy", "Copiar dirección", Btn::Secondary)
                                .mt(rems(0.25))
                                .on_click(cx.listener(|_, _, _, cx| {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                        crate::DONATE_ADDR.into(),
                                    ));
                                    core::core().notify("Dirección copiada al portapapeles.", false);
                                    cx.notify();
                                })),
                        ),
                ),
        )
    }

    /// Fila-interruptor de un ajuste: alterna en `~/.grifo/settings.json` con la función dada.
    fn setting_switch(
        &self,
        t: &Tokens,
        id: &'static str,
        on: bool,
        cx: &mut Context<Self>,
        f: impl Fn(&mut store::Settings) + 'static,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let f = std::rc::Rc::new(f);
        ui::switch(t, id, on).on_click(cx.listener(move |_, _, _, cx| {
            let mut c = core::core();
            let mut s = c.settings.clone();
            f(&mut s);
            c.update_settings(s);
            drop(c);
            cx.notify();
        }))
    }
}

/// Alterna el bloqueo de una app creando o actualizando su regla.
fn toggle_block(path: &str, name: &str) {
    let mut c = core::core();
    let mut r = c.rules.get(path).cloned().unwrap_or_else(|| store::Rule {
        app: name.to_string(),
        path: path.to_string(),
        ..Default::default()
    });
    r.blocked = !r.blocked;
    if r.blocked && r.app.is_empty() {
        r.app = name.to_string();
    }
    c.set_rule(r);
}

/// Un filtro guardado como condición sobre una fila de Actividad.
fn custom_matches(f: &store::Filter, a: &backend::AppRow) -> bool {
    let v = f.value.trim().to_lowercase();
    if v.is_empty() {
        return true;
    }
    match f.field {
        0 => a.name.to_lowercase().contains(&v),
        1 => a.path.to_lowercase().contains(&v),
        2 => a.remotes.iter().any(|r| r.to_lowercase().starts_with(&v)),
        3 => a.remotes.iter().any(|r| backend::remote_port(r).map(|p| p.to_string() == v).unwrap_or(false)),
        4 => a.remotes.iter().any(|r| {
            let lan = backend::remote_is_lan(r);
            (v.starts_with("local") && lan) || (v.starts_with("intern") && !lan)
        }),
        _ => true,
    }
}
