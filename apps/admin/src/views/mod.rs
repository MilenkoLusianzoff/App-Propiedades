//! Secciones de la app. Cada módulo agrega un `render_*` a `AdminApp`.

pub mod dashboard;
pub mod editor;
pub mod inbox;
pub mod map;
pub mod payments;

use api_types::admin::LotStatus;
use gpui::{AnyView, App, Context, Hsla, SharedString, Window, div, prelude::*, px};

use crate::theme::Theme;

/// Globo de ayuda simple.
pub struct Tip(SharedString);

impl Tip {
    pub fn view(text: impl Into<SharedString>, cx: &mut App) -> AnyView {
        let text = text.into();
        cx.new(|_| Tip(text)).into()
    }
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::get(cx);
        div()
            .font_family(crate::theme::FONT)
            .px(px(10.))
            .py(px(6.))
            .rounded(px(6.))
            .bg(t.ink)
            .text_color(t.surface)
            .text_size(px(12.))
            .child(self.0.clone())
    }
}

/// Colores de un estado de lote: (texto/borde, fondo).
pub fn status_colors(t: &Theme, s: LotStatus) -> (Hsla, Hsla) {
    match s {
        LotStatus::Current => (t.accent, t.accent_soft),
        LotStatus::DueSoon => (t.warn, t.warn_soft),
        LotStatus::Overdue => (t.danger, t.danger_soft),
        LotStatus::Available => (t.muted, t.surface2),
    }
}
