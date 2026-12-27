//! Grifo — control de ancho de banda por aplicación para Windows, Rust nativo sobre GPUI.
//! Visual portado de Glint (MIT, github.com/shadijhade/glint): tokens en `glint`, controles en
//! `ui`, paleta de comandos en `palette` y páginas en `pages` (ver NOTICE).
//! Backend real en `backend` (PowerShell, ETW, QoS, firewall) y motor en `core`.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod backend;
mod core;
mod glint;
mod palette;
mod pages;
mod store;
mod system;
mod ui;
#[cfg(test)]
mod tests;

pub use backend::VERSION;
pub use palette::fuzzy;

use glint::Tokens;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex, Icon, TitleBar};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, rems, Bounds, Context, Div, Entity, FocusHandle, FontWeight, KeyBinding, Render,
    Stateful, Subscription, Window, WindowBounds, WindowOptions,
};
use palette::CmdRun;
use std::sync::mpsc::{channel, Receiver};
use std::time::Duration;

pub const PAGES: [&str; 12] = [
    "Actividad",
    "Filtros",
    "Aplicaciones",
    "Redes",
    "Reglas",
    "Bloqueador",
    "Prioridades",
    "Cuotas",
    "Estadísticas",
    "Historial",
    "Ajustes",
    "Actualizaciones",
];

pub const PAGE_ICONS: [IconName; 12] = [
    IconName::Activity,
    IconName::ListFilter,
    IconName::AppWindow,
    IconName::Globe,
    IconName::ScrollText,
    IconName::ShieldBan,
    IconName::ArrowUpDown,
    IconName::Database,
    IconName::ChartColumn,
    IconName::Clock,
    IconName::Settings,
    IconName::RefreshCw,
];

/// Grupos del raíl: (título, páginas).
const GROUPS: [(&str, &[usize]); 3] = [
    ("Tráfico", &[0, 1, 2, 3]),
    ("Control", &[4, 5, 6, 7]),
    ("Registro", &[8, 9]),
];

pub const DONATE_ADDR: &str = "0x471df10930FC4A3Cb2Dc5Fc18ca36464D5503073";

gpui_kit::actions!(grifo, [OpenPalette]);

/// Despierta la interfaz tras un cambio hecho fuera de la ventana (la llama `system`).
pub fn wake() {}

pub struct GrifoView {
    pub(crate) page: usize,
    pub(crate) focus: FocusHandle,
    pub(crate) palette: Option<palette::PaletteOpen>,
    pub(crate) palette_input: Entity<InputState>,
    pub(crate) search_input: Entity<InputState>,
    pub(crate) search_query: String,
    pub(crate) act_filter: usize,
    pub(crate) custom_filter: Option<usize>,
    pub(crate) update_text: String,
    pub(crate) update_url: Option<String>,
    pub(crate) update_rx: Option<Receiver<(String, Option<String>)>>,
    pub(crate) checked_once: bool,
    pub(crate) dark: bool,
    _subs: Vec<Subscription>,
}

impl GrifoView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (theme, accent) = {
            let c = core::core();
            (c.settings.theme, c.settings.accent)
        };
        let dark = resolve_dark(theme);
        glint::apply(dark, accent, cx);

        let (palette_input, mut subs) = Self::new_palette_input(window, cx);
        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Buscar aplicación por nombre o ruta…"));
        subs.push(cx.subscribe_in(&search_input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_query = this.search_input.read(cx).value().to_string();
                cx.notify();
            }
        }));

        // Repinta una vez por segundo para refrescar velocidades y estado en vivo.
        cx.spawn(async move |weak, cx| loop {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            if weak.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        })
        .detach();

        let focus = cx.focus_handle();
        window.focus(&focus, cx);

        Self {
            page: 0,
            focus,
            palette: None,
            palette_input,
            search_input,
            search_query: String::new(),
            act_filter: 0,
            custom_filter: None,
            update_text: "Sin comprobar todavía.".into(),
            update_url: None,
            update_rx: None,
            checked_once: false,
            dark,
            _subs: subs,
        }
    }

    pub(crate) fn start_update_check(&mut self) {
        if self.update_rx.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.update_rx = Some(rx);
        self.update_text = "Comprobando…".into();
        std::thread::spawn(move || {
            let _ = tx.send(backend::check_update());
        });
    }

    /// Recalcula si toca tema claro u oscuro y vuelve a aplicar los tokens de Glint.
    pub(crate) fn refresh_theme(&mut self, cx: &mut Context<Self>) {
        let (theme, accent) = {
            let c = core::core();
            (c.settings.theme, c.settings.accent)
        };
        self.dark = resolve_dark(theme);
        glint::apply(self.dark, accent, cx);
    }

    /// Ejecuta un comando de la paleta o de un botón.
    pub(crate) fn run_cmd(&mut self, run: CmdRun, _window: &mut Window, cx: &mut Context<Self>) {
        match run {
            CmdRun::Page(i) => self.page = i.min(PAGES.len() - 1),
            CmdRun::ToggleLimiter => toggle_engine(|s| s.limiter_on = !s.limiter_on),
            CmdRun::ToggleBlocker => toggle_engine(|s| s.blocker_on = !s.blocker_on),
            CmdRun::TogglePrio => toggle_engine(|s| s.prio_on = !s.prio_on),
            CmdRun::ToggleTheme => {
                let next = if self.dark { 0 } else { 1 };
                toggle_engine(move |s| s.theme = next);
                self.refresh_theme(cx);
            }
            CmdRun::Accent(i) => {
                toggle_engine(move |s| s.accent = i);
                self.refresh_theme(cx);
            }
            CmdRun::CheckUpdate => {
                self.page = 11;
                self.start_update_check();
            }
            CmdRun::Donate => self.page = 10,
            CmdRun::OpenData => system::open_folder(&store::data_dir()),
        }
        cx.notify();
    }

    fn nav_row(
        &self,
        t: &Tokens,
        idx: usize,
        badge: Option<String>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let active = self.page == idx;
        h_flex()
            .id(("nav", idx))
            .w_full()
            .h(px(32.))
            .px(rems(0.5))
            .gap(rems(0.625))
            .flex_none()
            .rounded(px(glint::RADIUS))
            .cursor_pointer()
            .when(active, move |d| d.bg(t.current))
            .hover(move |s| s.bg(t.accent))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.page = idx;
                cx.notify();
            }))
            .child(ui::icon(
                PAGE_ICONS[idx],
                16.,
                if active { t.foreground } else { t.muted_foreground },
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(rems(glint::SM))
                    .text_color(if active { t.foreground } else { t.muted_foreground })
                    .font_weight(if active { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                    .child(PAGES[idx]),
            )
            .when_some(badge, |d, b| {
                d.child(
                    div()
                        .flex_none()
                        .text_size(rems(glint::XXS))
                        .text_color(if active { t.foreground } else { t.muted_foreground })
                        .child(b),
                )
            })
    }

    fn rail(&self, t: &Tokens, cx: &mut Context<Self>) -> Div {
        let (lim, blk, pri, filters_n, rules_n, pending_n, quotas_n, hidden_n, known_n, app_n, snack_demo, etw_ok, rx, tx, units) = {
            let c = core::core();
            (
                c.settings.limiter_on,
                c.settings.blocker_on,
                c.settings.prio_on,
                c.settings.filters.len(),
                c.rules.len(),
                c.pending.len(),
                c.quotas.len(),
                c.settings.hidden.len(),
                c.known.len(),
                c.snap.apps.len(),
                c.snap.demo,
                c.snap.etw_ok,
                c.snap.rx_bps,
                c.snap.tx_bps,
                c.settings.units,
            )
        };
        let badges: [Option<String>; 12] = [
            (app_n > 0).then(|| app_n.to_string()),
            (filters_n > 0).then(|| filters_n.to_string()),
            (known_n > 0).then(|| known_n.to_string()),
            None,
            (rules_n > 0).then(|| rules_n.to_string()),
            (pending_n > 0).then(|| pending_n.to_string()),
            None,
            (quotas_n > 0).then(|| quotas_n.to_string()),
            None,
            None,
            None,
            self.update_url.as_ref().map(|_| "1".to_string()),
        ];
        let estado = if snack_demo {
            "Modo demostración"
        } else if etw_ok {
            "Red real de Windows"
        } else {
            "Sin medición por app"
        };

        let mut rail = v_flex()
            .w(px(232.))
            .h_full()
            .flex_none()
            .bg(t.chrome)
            .px(rems(0.5))
            .pb(rems(0.5))
            .gap(px(1.))
            .child(
                h_flex()
                    .gap(rems(0.625))
                    .px(rems(0.5))
                    .pt(rems(0.625))
                    .pb(rems(0.5))
                    .child(
                        h_flex()
                            .size(px(28.))
                            .flex_none()
                            .justify_center()
                            .rounded(px(7.))
                            .bg(t.primary)
                            .child(Icon::new(IconName::Gauge).size(px(17.)).text_color(t.primary_foreground)),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(rems(glint::MD))
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(t.foreground)
                                    .child("Grifo"),
                            )
                            .child(
                                div()
                                    .text_size(rems(glint::XS))
                                    .text_color(t.muted_foreground)
                                    .child("Control de tráfico"),
                            ),
                    ),
            );

        for (group, idxs) in GROUPS {
            rail = rail.child(
                div()
                    .px(rems(0.625))
                    .pt(rems(0.625))
                    .pb(rems(0.25))
                    .text_size(rems(glint::XXS))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.muted_foreground)
                    .child(group.to_uppercase()),
            );
            for &i in idxs {
                rail = rail.child(self.nav_row(t, i, badges[i].clone(), cx));
            }
        }

        // Pie del raíl: estado en vivo, Ajustes y Actualizaciones.
        rail = rail
            .child(div().flex_1())
            .child(
                v_flex()
                    .mx(rems(0.25))
                    .mb(rems(0.375))
                    .px(rems(0.625))
                    .py(rems(0.5))
                    .gap(rems(0.125))
                    .rounded(px(glint::RADIUS_LG))
                    .bg(t.glass)
                    .border_1()
                    .border_color(t.stroke)
                    .child(
                        h_flex()
                            .gap(rems(0.375))
                            .child(
                                div()
                                    .size(px(6.))
                                    .rounded_full()
                                    .bg(if snack_demo { t.warning } else if etw_ok { t.success } else { t.muted_foreground }),
                            )
                            .child(
                                div()
                                    .text_size(rems(glint::XXS))
                                    .text_color(t.muted_foreground)
                                    .truncate()
                                    .child(estado),
                            ),
                    )
                    .child(
                        div()
                            .text_size(rems(glint::XS))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.foreground)
                            .child(format!(
                                "↓ {}   ↑ {}",
                                backend::fmt_speed(rx, units),
                                backend::fmt_speed(tx, units)
                            )),
                    ),
            )
            .child(self.nav_row(t, 10, None, cx))
            .child(self.nav_row(t, 11, badges[11].clone(), cx))
            .when(hidden_n > 0, |d| {
                d.child(
                    div()
                        .px(rems(0.625))
                        .pt(rems(0.25))
                        .text_size(rems(glint::XXS))
                        .text_color(t.muted_foreground)
                        .child(format!("{hidden_n} apps ocultas")),
                )
            });
        let _ = (lim, blk, pri);
        rail
    }

    fn title_bar(&self, t: &Tokens, cx: &mut Context<Self>) -> TitleBar {
        TitleBar::new()
            .h(px(40.))
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(rems(0.75))
                    .gap(rems(0.5))
                    .child(
                        div()
                            .text_size(rems(glint::SM))
                            .text_color(t.muted_foreground)
                            .child("Grifo"),
                    )
                    .child(
                        div()
                            .text_size(rems(glint::SM))
                            .text_color(t.muted_foreground.opacity(0.6))
                            .child("›"),
                    )
                    .child(
                        div()
                            .text_size(rems(glint::SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.foreground)
                            .child(PAGES[self.page]),
                    )
                    .child(div().flex_1())
                    .child(
                        h_flex()
                            .id("open-palette")
                            .h(px(28.))
                            .w(px(280.))
                            .flex_none()
                            .px(rems(0.625))
                            .gap(rems(0.5))
                            .rounded(px(glint::RADIUS))
                            .bg(t.glass)
                            .border_1()
                            .border_color(t.stroke)
                            .cursor_pointer()
                            .hover(move |s| s.bg(t.accent))
                            .on_click(cx.listener(|this, _, window, cx| this.open_palette(window, cx)))
                            .child(ui::icon(IconName::Search, 14., t.muted_foreground))
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(rems(glint::XS))
                                    .text_color(t.muted_foreground)
                                    .child("Buscar o ejecutar…"),
                            )
                            .child(ui::kbd(t, "Ctrl K")),
                    )
                    .child(div().w(px(8.)).flex_none()),
            )
    }

    fn notices(&self, t: &Tokens) -> Option<Div> {
        let notices: Vec<(String, bool)> = {
            let c = core::core();
            c.notices
                .iter()
                .rev()
                .take(3)
                .map(|n| (n.text.clone(), n.warn))
                .collect()
        };
        if notices.is_empty() {
            return None;
        }
        let mut col = v_flex().gap(rems(0.5));
        for (text, warn) in notices {
            col = col.child(
                h_flex()
                    .w(px(360.))
                    .gap(rems(0.625))
                    .px(rems(0.75))
                    .py(rems(0.625))
                    .rounded(px(glint::RADIUS_LG))
                    .bg(t.popover)
                    .border_1()
                    .border_color(t.stroke)
                    .shadow(glint::floating(t.dark))
                    .child(ui::icon(
                        if warn { IconName::TriangleAlert } else { IconName::Info },
                        16.,
                        if warn { t.warning } else { t.primary },
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(rems(glint::XS))
                            .text_color(t.popover_foreground)
                            .child(text),
                    ),
            );
        }
        Some(
            v_flex()
                .absolute()
                .right(rems(1.0))
                .bottom(rems(1.0))
                .child(col),
        )
    }
}

fn resolve_dark(theme: usize) -> bool {
    match theme {
        0 => false,
        1 => true,
        _ => system::system_light().map(|l| !l).unwrap_or(true),
    }
}

/// Cambia un ajuste en el motor y guarda `settings.json`.
fn toggle_engine(f: impl FnOnce(&mut store::Settings)) {
    let mut c = core::core();
    let mut s = c.settings.clone();
    f(&mut s);
    c.update_settings(s);
}

impl Render for GrifoView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(rx) = &self.update_rx {
            if let Ok((text, url)) = rx.try_recv() {
                self.update_text = text;
                self.update_url = url;
                self.update_rx = None;
            }
        }
        if !self.checked_once {
            self.checked_once = true;
            if core::core().settings.check_updates {
                self.start_update_check();
            }
        }
        let t = glint::tokens(cx).clone();

        let sheet = v_flex()
            .id("page-scroll")
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(t.background)
            .rounded_tl(px(glint::RADIUS_SHEET))
            .border_t_1()
            .border_l_1()
            .border_color(t.stroke)
            .overflow_hidden()
            .overflow_y_scrollbar()
            .child(self.page_body(cx));

        let mut root = v_flex()
            .id("grifo-root")
            .key_context("Grifo")
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(t.chrome)
            .text_color(t.foreground)
            .text_size(rems(glint::SM))
            .overflow_hidden()
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| this.open_palette(window, cx)))
            .child(self.title_bar(&t, cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .items_start()
                    .child(self.rail(&t, cx))
                    .child(sheet),
            );

        if let Some(notices) = self.notices(&t) {
            root = root.child(notices);
        }
        if self.palette.is_some() {
            root = root.child(self.palette_overlay(cx));
        }
        root
    }
}

fn main() {
    let _tray_start = std::env::args().any(|a| a == "--tray");
    if !system::single_instance() {
        return;
    }
    drop(core::core());
    core::start(|| {});
    system::spawn_tray();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            palette::bind(cx);
            cx.bind_keys([KeyBinding::new("ctrl-k", OpenPalette, None)]);
            cx.on_window_closed(|cx, _| cx.quit()).detach();
            let bounds = Bounds::centered(None, gpui_kit::size(px(1360.), px(860.)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(gpui_kit::size(px(1020.), px(640.))),
                ..TitleBar::window_options()
            };
            let _ = gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| GrifoView::new(window, cx))
            });
            cx.activate(true);
        });
}
