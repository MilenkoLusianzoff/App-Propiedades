//! App de escritorio para empleados, hecha con GPUI.
//!
//! Habla con el servidor solo a través de la API (`/api/admin`); nunca se
//! conecta directo a la base. Variables de entorno:
//!
//! - `ADMIN_API_URL`: base de la API (por defecto `http://127.0.0.1:3000/api`).
//! - `ADMIN_API_TOKEN`: el mismo token que tiene configurado el servidor.
//! - `ADMIN_TILE_URL`: servidor de tiles del mapa (por defecto OpenStreetMap).
//! - `ADMIN_THEME`: `dia` o `noche` para forzar el modo al abrir.
//! - `ADMIN_SECTION`: sección inicial (`panel`, `mapa`, `bandeja`, `pagos`, `web`).

mod api;
mod app;
mod assets;
mod format;
mod input;
mod theme;
mod ui;
mod views;

use gpui::{App, Bounds, WindowAppearance, WindowBounds, WindowOptions, prelude::*, px, size};
use gpui_platform::application;

use crate::app::{AdminApp, Section};
use crate::theme::Theme;

fn main() {
    // Logs de GPUI y de la app; nivel con RUST_LOG (por defecto, info).
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let api_base =
        std::env::var("ADMIN_API_URL").unwrap_or_else(|_| "http://127.0.0.1:3000/api".into());
    let token = std::env::var("ADMIN_API_TOKEN")
        .ok()
        .filter(|t| !t.is_empty());
    if token.is_none() {
        log::warn!("ADMIN_API_TOKEN no está definida: el servidor va a rechazar los pedidos");
    }
    let api = api::Api::new(api_base, token);

    application()
        .with_assets(assets::Assets)
        .run(move |cx: &mut App| {
            theme::load_fonts(cx);
            input::bind_keys(cx);

            let dark = match std::env::var("ADMIN_THEME").as_deref() {
                Ok("noche" | "dark") => true,
                Ok("dia" | "día" | "light") => false,
                _ => matches!(
                    cx.window_appearance(),
                    WindowAppearance::Dark | WindowAppearance::VibrantDark
                ),
            };
            cx.set_global(if dark { Theme::night() } else { Theme::day() });

            let section = match std::env::var("ADMIN_SECTION").as_deref() {
                Ok("mapa") => Section::Map,
                Ok("bandeja") => Section::Inbox,
                Ok("pagos") => Section::Payments,
                Ok("web") => Section::Web,
                _ => Section::Dashboard,
            };

            let bounds = Bounds::centered(None, size(px(1440.), px(940.)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(gpui::TitlebarOptions {
                        title: Some("Inmobiliaria · Empleados".into()),
                        ..Default::default()
                    }),
                    window_min_size: Some(size(px(1024.), px(640.))),
                    ..Default::default()
                },
                move |window, cx| {
                    cx.new(|cx| {
                        let mut app = AdminApp::new(api, window, cx);
                        if section != Section::Dashboard {
                            app.go(section, cx);
                        }
                        app
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
