//! Piezas visuales compartidas por las secciones.

use domain::{Money, fx::FxRate};
use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, SharedString, Stateful, Window, div,
    prelude::*, px, svg,
};

use crate::format;
use crate::theme::Theme;

/// Íconos de trazo incluidos en el binario (ver `assets/icons`).
pub fn icon(name: &'static str, size: f32, color: Hsla) -> impl IntoElement {
    svg()
        .path(SharedString::from(format!("icons/{name}.svg")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub fn card(t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .bg(t.surface)
        .border_1()
        .border_color(t.line)
        .rounded(px(12.))
        .px(px(24.))
        .py(px(20.))
        .gap(px(14.))
}

pub fn h1(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(24.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

pub fn h2(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(18.))
        .font_weight(FontWeight::BOLD)
        .child(text.into())
}

pub fn muted(t: &Theme, size: f32, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(size))
        .text_color(t.muted)
        .child(text.into())
}

/// Monto en su moneda original y, debajo, la conversión al dólar MEP.
pub fn money_stack(
    t: &Theme,
    amount: Money,
    fx: Option<FxRate>,
    size: f32,
    weight: FontWeight,
    color: Hsla,
) -> Div {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(size))
                .font_weight(weight)
                .text_color(color)
                .child(format::money(amount)),
        )
        .children(
            format::converted(amount, fx)
                .map(|c| div().text_size(px(12.)).text_color(t.muted).child(c)),
        )
}

pub fn badge(text: impl Into<SharedString>, fg: Hsla, bg: Hsla) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(10.))
        .bg(bg)
        .text_color(fg)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
        .child(text.into())
}

pub fn dot(color: Hsla, size: f32) -> Div {
    div().flex_none().size(px(size)).rounded_full().bg(color)
}

/// Botón. `primary` usa el color de acento; si no, es de borde.
pub fn button(
    t: &Theme,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(14.))
        .py(px(9.))
        .rounded(px(8.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .whitespace_nowrap()
        .child(label.into());
    if primary {
        let hover = t.accent.opacity(0.88);
        base.bg(t.accent)
            .text_color(t.surface)
            .hover(move |s| s.bg(hover))
    } else {
        let hover = t.surface2;
        base.bg(t.surface)
            .border_1()
            .border_color(t.line)
            .text_color(t.ink)
            .hover(move |s| s.bg(hover))
    }
}

/// Grupo de botones excluyentes, como el selector Calle / Contrato / Lote.
pub fn segmented<F>(
    t: &Theme,
    id: &'static str,
    options: &[&'static str],
    selected: usize,
    on_pick: F,
) -> Div
where
    F: Fn(usize, &mut Window, &mut App) + Clone + 'static,
{
    let mut group = div()
        .flex()
        .flex_none()
        .p(px(3.))
        .gap(px(2.))
        .rounded(px(8.))
        .bg(t.surface2)
        .border_1()
        .border_color(t.line);
    for (i, label) in options.iter().enumerate() {
        let on = i == selected;
        let pick = on_pick.clone();
        let hover = t.ink;
        let mut item = div()
            .id((id, i))
            .px(px(10.))
            .py(px(4.))
            .rounded(px(6.))
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .whitespace_nowrap()
            .child(*label)
            .on_click(move |_, window, cx| pick(i, window, cx));
        item = if on {
            item.bg(t.surface).text_color(t.ink).shadow_xs()
        } else {
            item.text_color(t.muted).hover(move |s| s.text_color(hover))
        };
        group = group.child(item);
    }
    group
}

/// Bloque "Cargando…" / error / vacío con el mismo aspecto en todas las secciones.
pub fn notice(t: &Theme, text: impl Into<SharedString>, error: bool) -> AnyElement {
    div()
        .p(px(24.))
        .rounded(px(12.))
        .border_1()
        .border_color(if error { t.danger } else { t.line })
        .bg(if error { t.danger_soft } else { t.surface })
        .text_color(if error { t.danger } else { t.muted })
        .text_size(px(14.))
        .child(text.into())
        .into_any_element()
}

/// Leyenda de color: cuadradito + texto.
pub fn legend(
    color_bg: Hsla,
    color_border: Hsla,
    text: &'static str,
    dashed: bool,
    t: &Theme,
) -> Div {
    let mut sw = div()
        .size(px(10.))
        .rounded(px(2.))
        .border_1()
        .border_color(color_border)
        .bg(color_bg);
    if dashed {
        sw = sw.border_dashed();
    }
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .text_size(px(12.))
        .text_color(t.muted)
        .child(sw)
        .child(text)
}
