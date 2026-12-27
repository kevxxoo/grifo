//! Paleta de comandos (Ctrl+K) con el aspecto de la de Glint: campo arriba, lista con grupos,
//! coincidencia difusa y atajos; Enter ejecuta, Escape cierra.

use crate::glint::{self, Tokens, ACCENTS};
use crate::ui;
use crate::GrifoView;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, rems, App, Context, Div, Entity, FontWeight, KeyBinding, Stateful, Subscription, Window,
};

gpui_kit::actions!(
    grifo_palette,
    [PaletteDown, PaletteUp, PaletteAccept, PaletteCancel]
);

/// El contexto de teclas de la paleta; el del campo de texto va un paso más adentro.
pub const CONTEXT: &str = "Palette";

/// Asocia las teclas de la paleta una sola vez por aplicación.
pub fn bind(cx: &mut App) {
    let mut bindings = Vec::new();
    for context in [CONTEXT, "Palette > Input"] {
        bindings.extend([
            KeyBinding::new("down", PaletteDown, Some(context)),
            KeyBinding::new("up", PaletteUp, Some(context)),
            KeyBinding::new("enter", PaletteAccept, Some(context)),
            KeyBinding::new("escape", PaletteCancel, Some(context)),
            KeyBinding::new("ctrl-k", PaletteCancel, Some(context)),
        ]);
    }
    cx.bind_keys(bindings);
}

/// Estado de la paleta mientras está abierta.
pub struct PaletteOpen {
    pub input: Entity<InputState>,
    pub active: usize,
    pub opened: std::time::Instant,
}

/// Lo que hace un resultado al elegirlo.
#[derive(Clone, Debug, PartialEq)]
pub enum CmdRun {
    Page(usize),
    ToggleLimiter,
    ToggleBlocker,
    TogglePrio,
    ToggleTheme,
    Accent(usize),
    CheckUpdate,
    Donate,
    OpenData,
}

/// Un resultado de la paleta.
#[derive(Clone, Debug)]
pub struct Cmd {
    pub icon: IconName,
    pub label: String,
    pub group: &'static str,
    pub hint: Option<String>,
    pub run: CmdRun,
}

/// Coincidencia difusa: todas las letras de `q` en orden. Puntúa seguidas e inicio de palabra.
pub fn fuzzy(q: &str, text: &str) -> Option<(i32, Vec<usize>)> {
    if q.is_empty() {
        return Some((0, Vec::new()));
    }
    let chars: Vec<char> = text.to_lowercase().chars().collect();
    let mut marks = Vec::new();
    let mut score = 0i32;
    let mut at = 0usize;
    let mut prev: Option<usize> = None;
    for qc in q.chars() {
        let pos = (at..chars.len()).find(|&i| chars[i] == qc || fold(chars[i]) == fold(qc))?;
        score += 10;
        if prev.map(|p| p + 1 == pos).unwrap_or(false) {
            score += 15;
        }
        if pos == 0
            || chars
                .get(pos.wrapping_sub(1))
                .map(|c| !c.is_alphanumeric())
                .unwrap_or(true)
        {
            score += 20;
        }
        marks.push(pos);
        prev = Some(pos);
        at = pos + 1;
    }
    score -= (chars.len() as i32) / 4;
    Some((score, marks))
}

fn fold(c: char) -> char {
    match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        'ñ' => 'n',
        c => c,
    }
}

/// El texto con las letras que coinciden resaltadas en el acento.
fn marked(t: &Tokens, text: &str, marks: &[usize]) -> Div {
    let mut spans: Vec<(String, bool)> = Vec::new();
    for (i, ch) in text.to_lowercase().chars().enumerate() {
        let on = marks.contains(&i);
        match spans.last_mut() {
            Some((s, flag)) if *flag == on => s.push(ch),
            _ => spans.push((ch.to_string(), on)),
        }
    }
    h_flex().min_w_0().flex_none().overflow_hidden().children(spans.into_iter().map(|(s, on)| {
        div()
            .text_size(rems(glint::SM))
            .text_color(if on { t.primary } else { t.foreground })
            .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
            .child(s)
    }))
}

impl GrifoView {
    /// Crea el campo de la paleta y escucha sus cambios.
    pub(crate) fn new_palette_input(window: &mut Window, cx: &mut Context<Self>) -> (Entity<InputState>, Vec<Subscription>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Ir a una sección o ejecutar una acción…"));
        let sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(p) = &mut this.palette {
                    p.active = 0;
                }
                cx.notify();
            }
        });
        (input, vec![sub])
    }

    /// Todos los comandos disponibles ahora mismo.
    pub(crate) fn palette_cmds(&self, cx: &App) -> Vec<Cmd> {
        let mut cmds: Vec<Cmd> = crate::PAGES
            .iter()
            .enumerate()
            .map(|(i, name)| Cmd {
                icon: crate::PAGE_ICONS[i],
                label: format!("Ir a {name}"),
                group: "Secciones",
                hint: None,
                run: CmdRun::Page(i),
            })
            .collect();
        let (lim, blk, pri, theme, accent) = {
            let c = crate::core::core();
            (
                c.settings.limiter_on,
                c.settings.blocker_on,
                c.settings.prio_on,
                c.settings.theme,
                c.settings.accent,
            )
        };
        let dark = glint::tokens(cx).dark;
        cmds.push(Cmd {
            icon: IconName::Gauge,
            label: if lim { "Pausar limitador" } else { "Activar limitador" }.into(),
            group: "Acciones",
            hint: if lim { Some("Activo".into()) } else { None },
            run: CmdRun::ToggleLimiter,
        });
        cmds.push(Cmd {
            icon: IconName::ShieldBan,
            label: if blk { "Pausar bloqueador" } else { "Activar bloqueador" }.into(),
            group: "Acciones",
            hint: if blk { Some("Activo".into()) } else { None },
            run: CmdRun::ToggleBlocker,
        });
        cmds.push(Cmd {
            icon: IconName::ArrowUpDown,
            label: if pri { "Pausar prioridades" } else { "Activar prioridades" }.into(),
            group: "Acciones",
            hint: if pri { Some("Activas".into()) } else { None },
            run: CmdRun::TogglePrio,
        });
        cmds.push(Cmd {
            icon: IconName::SunMoon,
            label: if dark { "Cambiar a tema claro" } else { "Cambiar a tema oscuro" }.into(),
            group: "Acciones",
            hint: Some(if theme == 2 { "Sistema".into() } else { "Fijo".into() }),
            run: CmdRun::ToggleTheme,
        });
        for (i, (name, _, _)) in ACCENTS.iter().enumerate() {
            cmds.push(Cmd {
                icon: IconName::Palette,
                label: format!("Acento {name}"),
                group: "Aspecto",
                hint: if accent == i { Some("Actual".into()) } else { None },
                run: CmdRun::Accent(i),
            });
        }
        cmds.push(Cmd {
            icon: IconName::RefreshCw,
            label: "Comprobar actualizaciones".into(),
            group: "Acciones",
            hint: None,
            run: CmdRun::CheckUpdate,
        });
        cmds.push(Cmd {
            icon: IconName::Heart,
            label: "Ver donar (USDT)".into(),
            group: "Acciones",
            hint: None,
            run: CmdRun::Donate,
        });
        cmds.push(Cmd {
            icon: IconName::FolderOpen,
            label: "Abrir carpeta de datos de Grifo".into(),
            group: "Acciones",
            hint: Some("~/.grifo".into()),
            run: CmdRun::OpenData,
        });
        cmds
    }

    /// Los comandos que coinciden con el texto escrito, ordenados por puntuación.
    pub(crate) fn palette_results(&self, cx: &App) -> Vec<(Cmd, Vec<usize>)> {
        let query = self
            .palette
            .as_ref()
            .map(|p| p.input.read(cx).value().to_string())
            .unwrap_or_default();
        let query = query.trim().to_lowercase();
        let mut scored: Vec<(i32, usize, Cmd, Vec<usize>)> = self
            .palette_cmds(cx)
            .into_iter()
            .enumerate()
            .filter_map(|(i, cmd)| {
                let hay = if cmd.group == "Secciones" {
                    cmd.label.clone()
                } else {
                    format!("{} {}", cmd.group, cmd.label)
                };
                let (score, marks) = fuzzy(&query, &hay)?;
                // Las marcas sobre "grupo + etiqueta" no valen para pintar la etiqueta sola.
                let marks = if cmd.group == "Secciones" || query.is_empty() { marks } else { Vec::new() };
                Some((score, i, cmd, marks))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, c, m)| (c, m)).collect()
    }

    pub(crate) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.palette_input.clone();
        self.palette = Some(PaletteOpen {
            input: input.clone(),
            active: 0,
            opened: std::time::Instant::now(),
        });
        input.update(cx, |state, cx| {
            state.set_value("", window, cx);
            state.focus(window, cx);
        });
        cx.notify();
    }

    pub(crate) fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.palette.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn palette_step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.palette_results(cx).len();
        if let Some(p) = &mut self.palette {
            if len == 0 {
                p.active = 0;
            } else {
                let cur = p.active.min(len - 1) as isize;
                p.active = (cur + delta).rem_euclid(len as isize) as usize;
            }
            cx.notify();
        }
    }

    pub(crate) fn palette_accept(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &self.palette else { return };
        let at = p.active;
        let results = self.palette_results(cx);
        let Some((cmd, _)) = results.get(at).cloned() else {
            return;
        };
        self.close_palette(window, cx);
        self.run_cmd(cmd.run, window, cx);
    }

    /// La paleta dibujada sobre la ventana: fondo atenuado y panel flotante centrado arriba.
    pub(crate) fn palette_overlay(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = glint::tokens(cx).clone();
        let results = self.palette_results(cx);
        let active = self.palette.as_ref().map(|p| p.active).unwrap_or(0).min(results.len().saturating_sub(1));

        let mut list = v_flex().id("palette-list").p(px(6.)).gap(px(1.)).max_h(px(420.)).overflow_y_scrollbar();
        if results.is_empty() {
            list = list.child(
                div()
                    .px(rems(0.75))
                    .py(rems(1.25))
                    .text_size(rems(glint::SM))
                    .text_color(t.muted_foreground)
                    .child("Sin resultados"),
            );
        }
        let mut last_group = "";
        for (i, (cmd, marks)) in results.iter().enumerate() {
            if cmd.group != last_group && !cmd.label.starts_with("Ir a") {
                last_group = cmd.group;
                list = list.child(
                    div()
                        .px(rems(0.75))
                        .pt(rems(0.5))
                        .pb(rems(0.125))
                        .text_size(rems(glint::XXS))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.muted_foreground)
                        .child(cmd.group.to_uppercase()),
                );
            }
            let on = i == active;
            let run = cmd.run.clone();
            list = list.child(
                h_flex()
                    .id(("palette-row", i))
                    .h(px(38.))
                    .px(rems(0.625))
                    .gap(rems(0.625))
                    .rounded(px(glint::RADIUS))
                    .cursor_pointer()
                    .when(on, |d| d.bg(t.selected))
                    .hover(move |s| s.bg(if on { t.selected_hover } else { t.accent }))
                    .child(ui::icon(cmd.icon, 16., if on { t.primary } else { t.muted_foreground }))
                    .child(marked(&t, &cmd.label, marks))
                    .child(div().flex_1())
                    .when_some(cmd.hint.clone(), |d, h| {
                        d.child(
                            div()
                                .text_size(rems(glint::XS))
                                .text_color(t.muted_foreground)
                                .child(h),
                        )
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.close_palette(window, cx);
                        this.run_cmd(run.clone(), window, cx);
                    })),
            );
        }

        let panel = v_flex()
            .id("palette-panel")
            .key_context(CONTEXT)
            .w(px(620.))
            .max_w(gpui_kit::relative(0.92))
            .rounded(px(glint::RADIUS_XL))
            .bg(t.popover)
            .border_1()
            .border_color(t.stroke)
            .text_color(t.popover_foreground)
            .shadow(glint::floating(t.dark))
            .overflow_hidden()
            .occlude()
            .on_action(cx.listener(|this, _: &PaletteDown, _, cx| this.palette_step(1, cx)))
            .on_action(cx.listener(|this, _: &PaletteUp, _, cx| this.palette_step(-1, cx)))
            .on_action(cx.listener(|this, _: &PaletteAccept, window, cx| this.palette_accept(window, cx)))
            .on_action(cx.listener(|this, _: &PaletteCancel, window, cx| this.close_palette(window, cx)))
            .child(
                h_flex()
                    .gap(rems(0.625))
                    .px(rems(0.875))
                    .h(px(52.))
                    .flex_none()
                    .child(ui::icon(IconName::Search, 16., t.muted_foreground))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.palette_input).appearance(false).focus_bordered(false)),
                    )
                    .child(ui::kbd(&t, "Esc")),
            )
            .child(ui::hairline(&t))
            .child(list);

        v_flex()
            .id("palette-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .items_center()
            .pt(px(110.))
            .bg(gpui_kit::hsla(240. / 360., 0.3, 0.02, if t.dark { 0.45 } else { 0.18 }))
            .occlude()
            .child(panel)
    }
}
