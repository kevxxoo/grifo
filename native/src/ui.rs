//! Controles compartidos con el aspecto de Glint sobre gpui-kit: tarjetas, botones, interruptores,
//! controles segmentados, insignias, barras e iconos. Todo sale de `glint::Tokens`, nunca de
//! colores o píxeles escritos a mano en las vistas.

use crate::glint::{self, Tokens};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex, Icon};
use gpui_kit::prelude::*;
use gpui_kit::{
    div, px, relative, rems, Div, ElementId, FontWeight, Hsla, SharedString, Stateful,
};

/// Un icono de Lucide con su tamaño y color.
pub fn icon(name: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(name).size(px(size)).text_color(color)
}

/// Color transparente.
pub fn clear() -> Hsla {
    gpui_kit::hsla(0., 0., 0., 0.)
}

/// Divisor de una hachura (hairline) como los de Glint.
pub fn hairline(t: &Tokens) -> Div {
    div().h(px(1.)).w_full().flex_none().bg(t.stroke)
}

/// Tarjeta que reposa sobre la hoja: relleno `card`, filete fino y sombra suave.
pub fn card(t: &Tokens) -> Div {
    div()
        .rounded(px(glint::RADIUS_LG))
        .bg(t.card)
        .border_1()
        .border_color(t.stroke)
        .shadow(glint::raised(t.dark))
}

/// Tarjeta dentro de una página con su relleno interior.
pub fn panel(t: &Tokens) -> Div {
    card(t).p(rems(1.0))
}

/// Cabecera de página: título grande y subtítulo, como las cabeceras de Glint.
pub fn page_header(t: &Tokens, title: &str, subtitle: impl Into<SharedString>) -> Div {
    v_flex()
        .gap(rems(0.25))
        .child(
            div()
                .text_size(rems(glint::TITLE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.foreground)
                .child(title.to_string()),
        )
        .child(
            div()
                .text_size(rems(glint::SM))
                .text_color(t.muted_foreground)
                .child(subtitle.into()),
        )
}

/// Etiqueta pequeña en mayúsculas que agrupa ajustes o secciones.
pub fn section(t: &Tokens, label: &str) -> Div {
    div()
        .text_size(rems(glint::XXS))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.muted_foreground)
        .child(label.to_uppercase())
}

/// Estilo de un botón.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Btn {
    /// Acento (acción principal).
    Primary,
    /// Relleno suave (acción secundaria).
    Secondary,
    /// Sin fondo hasta el hover.
    Ghost,
    /// Destructivo.
    Danger,
}

fn btn_colors(t: &Tokens, kind: Btn) -> (Hsla, Hsla, Hsla) {
    match kind {
        Btn::Primary => (t.primary, t.primary_foreground, t.primary.opacity(0.88)),
        Btn::Secondary => (t.muted, t.foreground, t.accent),
        Btn::Ghost => (clear(), t.foreground, t.accent),
        Btn::Danger => (t.destructive, t.destructive_foreground, t.destructive.opacity(0.88)),
    }
}

/// Botón con texto (el llamador encadena `.on_click`).
pub fn button(
    t: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: Btn,
) -> Stateful<Div> {
    let (bg, fg, hover) = btn_colors(t, kind);
    h_flex()
        .id(id)
        .h(px(32.))
        .px(rems(0.75))
        .rounded(px(glint::RADIUS))
        .flex_none()
        .gap(rems(0.375))
        .cursor_pointer()
        .bg(bg)
        .text_color(fg)
        .text_size(rems(glint::SM))
        .font_weight(FontWeight::MEDIUM)
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

/// Botón solo con icono (cuadrado de 32 px). El llamador encadena `.on_click`.
pub fn icon_button(
    t: &Tokens,
    id: impl Into<ElementId>,
    name: IconName,
    kind: Btn,
) -> Stateful<Div> {
    let (bg, fg, hover) = btn_colors(t, kind);
    h_flex()
        .id(id)
        .size(px(32.))
        .flex_none()
        .justify_center()
        .rounded(px(glint::RADIUS))
        .cursor_pointer()
        .bg(bg)
        .hover(move |s| s.bg(hover))
        .child(icon(name, 16., fg))
}

/// Interruptor de Glint (40×22). El llamador encadena `.on_click`.
pub fn switch(t: &Tokens, id: impl Into<ElementId>, on: bool) -> Stateful<Div> {
    let thumb = if on { t.primary_foreground } else { t.foreground.opacity(0.85) };
    h_flex()
        .id(id)
        .flex_none()
        .w(px(40.))
        .h(px(22.))
        .p(px(2.))
        .rounded_full()
        .cursor_pointer()
        .when(on, |d| d.justify_end().bg(t.primary))
        .when(!on, |d| d.justify_start().bg(t.muted_foreground.opacity(0.35)))
        .hover(|s| s.opacity(0.9))
        .child(div().size(px(18.)).rounded_full().bg(thumb))
}

/// Fila de un interruptor con etiqueta y ayuda opcional.
pub fn switch_row(
    t: &Tokens,
    label: &str,
    help: Option<&str>,
    sw: Stateful<Div>,
) -> Div {
    h_flex()
        .w_full()
        .gap(rems(0.75))
        .py(rems(0.5))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(rems(0.125))
                .child(div().text_size(rems(glint::SM)).text_color(t.foreground).child(label.to_string()))
                .when_some(help, |d, h| {
                    d.child(
                        div()
                            .text_size(rems(glint::XS))
                            .text_color(t.muted_foreground)
                            .child(h.to_string()),
                    )
                }),
        )
        .child(sw)
}

/// Fondo de un control segmentado.
pub fn seg_trough() -> Div {
    h_flex().flex_none().p(px(2.)).gap(px(2.)).rounded(px(glint::RADIUS_FIELD))
}

/// Una opción de un control segmentado (el llamador encadena `.on_click`).
pub fn seg_item(
    t: &Tokens,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
) -> Stateful<Div> {
    h_flex()
        .id(id)
        .h(px(28.))
        .px(rems(0.625))
        .flex_none()
        .rounded(px(glint::RADIUS_SM))
        .cursor_pointer()
        .text_size(rems(glint::SM))
        .when(active, |d| {
            d.bg(t.raised)
                .text_color(t.foreground)
                .font_weight(FontWeight::MEDIUM)
                .shadow(glint::raised(t.dark))
        })
        .when(!active, |d| {
            d.text_color(t.muted_foreground)
                .hover(move |s| s.text_color(t.foreground))
        })
        .child(label.into())
}

/// Insignia suave con el color indicado.
pub fn badge(t: &Tokens, label: impl Into<SharedString>, tone: Hsla) -> Div {
    div()
        .px(px(7.))
        .py(px(1.5))
        .rounded_full()
        .flex_none()
        .text_size(rems(glint::XXS))
        .font_weight(FontWeight::MEDIUM)
        .bg(tone.opacity(0.16))
        .text_color(tone)
        .child(label.into())
}

/// Barra de progreso fina.
pub fn progress(t: &Tokens, frac: f32) -> Div {
    div()
        .h(px(6.))
        .w_full()
        .rounded_full()
        .bg(t.muted)
        .child(
            div()
                .h_full()
                .rounded_full()
                .bg(t.primary)
                .w(relative(frac.clamp(0., 1.))),
        )
}

/// Tarjeta de cifra: icono, etiqueta y valor grande.
pub fn stat(t: &Tokens, name: IconName, label: &str, value: impl Into<SharedString>, hint: Option<&str>) -> Div {
    let hint: Option<String> = hint.map(|h| h.to_string());
    panel(t)
        .flex_1()
        .min_w_0()
        .child(
            h_flex()
                .gap(rems(0.625))
                .items_start()
                .child(
                    h_flex()
                        .size(px(30.))
                        .flex_none()
                        .justify_center()
                        .rounded(px(glint::RADIUS))
                        .bg(t.primary.opacity(0.14))
                        .child(icon(name, 16., t.primary)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(rems(0.125))
                        .child(
                            div()
                                .text_size(rems(glint::XS))
                                .text_color(t.muted_foreground)
                                .child(label.to_string()),
                        )
                        .child(
                            div()
                                .text_size(rems(glint::LG))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.foreground)
                                .truncate()
                                .child(value.into()),
                        )
                        .when_some(hint, |d, h| {
                            d.child(
                                div()
                                    .text_size(rems(glint::XS))
                                    .text_color(t.muted_foreground)
                                    .truncate()
                                    .child(h),
                            )
                        }),
                ),
        )
}

/// Mensaje vacío con icono, centrado en su tarjeta.
pub fn empty(t: &Tokens, name: IconName, text: &str) -> Div {
    v_flex()
        .w_full()
        .items_center()
        .gap(rems(0.5))
        .py(rems(1.75))
        .child(icon(name, 22., t.muted_foreground.opacity(0.7)))
        .child(
            div()
                .text_size(rems(glint::SM))
                .text_color(t.muted_foreground)
                .child(text.to_string()),
        )
}

/// Tecla o atajo en una cápsula fina, como los de Glint (Esc, Ctrl+K…).
pub fn kbd(t: &Tokens, label: &str) -> Div {
    div()
        .px(rems(0.375))
        .py(px(1.))
        .rounded(px(glint::RADIUS_SM))
        .border_1()
        .border_color(t.border)
        .text_size(rems(glint::XXS))
        .text_color(t.muted_foreground)
        .child(label.to_string())
}
