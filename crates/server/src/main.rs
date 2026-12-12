//! Un solo binario sirve la web pública (Leptos SSR), la API JSON que usa la
//! app de empleados y los webhooks de Mercado Pago, WhatsApp y Gmail.

mod admin;
mod config;
mod routes;

use axum::Router;
use leptos::prelude::*;
use leptos_axum::{LeptosRoutes, generate_route_list};
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
pub struct AppState {
    pub db: Option<db::sqlx::PgPool>,
    /// Token compartido de la API de empleados (provisorio hasta el login).
    pub admin_token: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let cfg = config::Config::from_env();

    // Sin DATABASE_URL el servidor arranca igual (útil para trabajar solo en la web).
    let pool = match &cfg.database_url {
        Some(url) => {
            let pool = db::connect(url).await?;
            db::migrate(&pool).await?;
            if cfg.seed_demo {
                db::demo::seed(&pool).await?;
            }
            Some(pool)
        }
        None => {
            tracing::warn!("DATABASE_URL no está definida: la API de datos queda deshabilitada");
            None
        }
    };
    let state = AppState {
        db: pool,
        admin_token: cfg.admin_api_token.clone(),
    };

    let leptos_options = get_configuration(None)?.leptos_options;
    let addr = leptos_options.site_addr;
    let leptos_routes = generate_route_list(web::App);

    let site = Router::new()
        .leptos_routes(&leptos_options, leptos_routes, {
            let options = leptos_options.clone();
            move || web::shell(options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler(web::shell))
        .with_state(leptos_options);

    let app = Router::new()
        .nest("/api", routes::api(state))
        .merge(site)
        .layer(TraceLayer::new_for_http());

    tracing::info!("escuchando en http://{addr}");
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("apagando");
}
