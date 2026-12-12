//! API JSON bajo `/api`. La app de empleados y la web usan los mismos tipos
//! de `api-types`.

use crate::AppState;
use api_types::Health;
use axum::{Json, Router, extract::State, http::StatusCode, routing::get};

pub fn api(state: AppState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/health/db", get(health_db))
        .with_state(state.clone())
        .nest("/admin", crate::admin::router(state))
}

async fn health() -> Json<Health> {
    Json(Health {
        status: "ok".into(),
        version: env!("CARGO_PKG_VERSION").into(),
    })
}

async fn health_db(State(state): State<AppState>) -> StatusCode {
    let Some(pool) = state.db else {
        return StatusCode::SERVICE_UNAVAILABLE;
    };
    match db::sqlx::query("SELECT 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(err) => {
            tracing::error!(%err, "la base no responde");
            StatusCode::SERVICE_UNAVAILABLE
        }
    }
}
