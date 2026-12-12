//! App de escritorio para empleados, hecha con GPUI.
//!
//! Habla con el servidor solo a través de la API (`/api`), con login y roles;
//! nunca se conecta directo a la base. Por ahora es el esqueleto de
//! navegación: cada sección se completa en las próximas entregas.

use gpui::{
    App, Bounds, Context, SharedString, Window, WindowBounds, WindowOptions, div, prelude::*, px,
    rgb, size,
};
use gpui_platform::application;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Dashboard,
    Properties,
    Messages,
    Payments,
    Map,
}

impl Section {
    const ALL: [Section; 5] = [
        Section::Dashboard,
        Section::Properties,
        Section::Messages,
        Section::Payments,
        Section::Map,
    ];

    fn label(self) -> &'static str {
        match self {
            Section::Dashboard => "Dashboard",
            Section::Properties => "Propiedades",
            Section::Messages => "Mensajes",
            Section::Payments => "Pagos",
            Section::Map => "Mapa",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Section::Dashboard => "Resumen de cobros, deuda y consultas abiertas.",
            Section::Properties => "Alta y edición de propiedades publicadas en la web.",
            Section::Messages => "Bandeja unificada: chat web, WhatsApp y Gmail.",
            Section::Payments => "Historial de pagos por cliente y por propiedad.",
            Section::Map => {
                "Mapa de OpenStreetMap con pines: click abre la propiedad, hover muestra último pago y deuda."
            }
        }
    }
}

struct AdminApp {
    current: Section,
    api_base: SharedString,
}

impl Render for AdminApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sidebar = div()
            .flex()
            .flex_col()
            .w(px(200.))
            .h_full()
            .p_3()
            .gap_1()
            .bg(rgb(0x1f2933))
            .text_color(rgb(0xe4e7eb))
            .child(div().pb_3().text_lg().child("Inmobiliaria"))
            .children(Section::ALL.into_iter().map(|section| {
                let selected = section == self.current;
                div()
                    .id(section.label())
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .cursor_pointer()
                    .when(selected, |el| el.bg(rgb(0x3e4c59)))
                    .hover(|el| el.bg(rgb(0x323f4b)))
                    .child(section.label())
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.current = section;
                        cx.notify();
                    }))
            }));

        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .p_6()
            .gap_2()
            .bg(rgb(0xf5f7fa))
            .text_color(rgb(0x1f2933))
            .child(div().text_xl().child(self.current.label()))
            .child(self.current.description())
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(0x7b8794))
                    .child(format!("API: {}", self.api_base)),
            );

        div().flex().size_full().child(sidebar).child(content)
    }
}

fn main() {
    // Logs de GPUI y de la app; nivel con RUST_LOG (por defecto, info).
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let api_base: SharedString = std::env::var("ADMIN_API_URL")
        .unwrap_or_else(|_| "http://127.0.0.1:3000/api".into())
        .into();

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1100.), px(720.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| {
                cx.new(|_| AdminApp {
                    current: Section::Dashboard,
                    api_base,
                })
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
