//! API de la app de empleados, bajo `/api/admin`.
//!
//! Mientras no esté el login de empleados, el acceso se protege con un token
//! compartido (`ADMIN_API_TOKEN`) en `Authorization: Bearer …`. Sin token
//! configurado la API de empleados queda deshabilitada.

use crate::AppState;
use api_types::admin::{NewMessage, PropertyEdit};
use axum::{
    Json, Router,
    extract::{Path, Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use uuid::Uuid;

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/fx", get(fx))
        .route("/dashboard", get(dashboard))
        .route("/portfolio", get(portfolio))
        .route("/payments", get(payments))
        .route("/contracts/{id}", get(contract))
        .route("/contracts/{id}/notes", post(add_note))
        .route("/payments/{id}/reconcile", post(reconcile))
        .route("/conversations", get(conversations))
        .route("/conversations/{id}", get(conversation))
        .route("/conversations/{id}/messages", post(send_message))
        .route("/conversations/{id}/close", post(close_conversation))
        .route("/properties/{id}", get(property).put(update_property))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_token))
        .with_state(state)
}

/// Error de la API: se registra y se devuelve como texto.
pub struct ApiError(StatusCode, String);

impl From<anyhow::Error> for ApiError {
    fn from(err: anyhow::Error) -> Self {
        tracing::error!("{err:#}");
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, "error interno".into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, self.1).into_response()
    }
}

type ApiResult<T> = Result<Json<T>, ApiError>;

fn not_found() -> ApiError {
    ApiError(StatusCode::NOT_FOUND, "no existe".into())
}

fn pool(state: &AppState) -> Result<&db::sqlx::PgPool, ApiError> {
    state.db.as_ref().ok_or(ApiError(
        StatusCode::SERVICE_UNAVAILABLE,
        "la base de datos no está configurada".into(),
    ))
}

async fn require_token(State(state): State<AppState>, req: Request, next: Next) -> Response {
    let Some(expected) = state.admin_token.as_deref() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            "API de empleados deshabilitada: falta ADMIN_API_TOKEN",
        )
            .into_response();
    };
    let given = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    // Comparación en tiempo constante para no filtrar el token por timing.
    let ok = given.is_some_and(|g| {
        g.len() == expected.len()
            && g.bytes()
                .zip(expected.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    });
    if !ok {
        return (StatusCode::UNAUTHORIZED, "token inválido").into_response();
    }
    next.run(req).await
}

async fn fx(State(s): State<AppState>) -> ApiResult<api_types::admin::FxQuote> {
    db::admin::latest_fx(pool(&s)?, "MEP")
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn dashboard(State(s): State<AppState>) -> ApiResult<api_types::admin::Dashboard> {
    Ok(Json(db::admin::dashboard(pool(&s)?).await?))
}

async fn portfolio(State(s): State<AppState>) -> ApiResult<Vec<api_types::admin::PortfolioLot>> {
    Ok(Json(db::admin::portfolio(pool(&s)?).await?))
}

#[derive(Deserialize)]
struct PaymentsQuery {
    contract: Option<Uuid>,
    limit: Option<i64>,
}

async fn payments(
    State(s): State<AppState>,
    axum::extract::Query(q): axum::extract::Query<PaymentsQuery>,
) -> ApiResult<Vec<api_types::admin::PaymentRow>> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    Ok(Json(
        db::admin::payments(pool(&s)?, q.contract, limit).await?,
    ))
}

async fn contract(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<api_types::admin::ContractDetail> {
    db::admin::contract_detail(pool(&s)?, id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn add_note(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMessage>,
) -> Result<StatusCode, ApiError> {
    if body.body.trim().is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "la nota está vacía".into(),
        ));
    }
    db::admin::add_contract_note(pool(&s)?, id, &body.body).await?;
    Ok(StatusCode::CREATED)
}

async fn reconcile(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    if db::admin::reconcile_payment(pool(&s)?, id).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError(
            StatusCode::CONFLICT,
            "el pago no existe o ya estaba conciliado".into(),
        ))
    }
}

async fn conversations(
    State(s): State<AppState>,
) -> ApiResult<Vec<api_types::admin::ConversationSummary>> {
    Ok(Json(db::admin::conversations(pool(&s)?).await?))
}

async fn conversation(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<api_types::admin::ConversationDetail> {
    db::admin::conversation_detail(pool(&s)?, id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn send_message(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(body): Json<NewMessage>,
) -> ApiResult<api_types::admin::Message> {
    if body.body.trim().is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "el mensaje está vacío".into(),
        ));
    }
    db::admin::add_staff_message(pool(&s)?, id, &body.body)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn close_conversation(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    if db::admin::set_conversation_closed(pool(&s)?, id, true).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(not_found())
    }
}

async fn property(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
) -> ApiResult<api_types::admin::PropertyDetail> {
    db::admin::property_detail(pool(&s)?, id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}

async fn update_property(
    State(s): State<AppState>,
    Path(id): Path<Uuid>,
    Json(edit): Json<PropertyEdit>,
) -> ApiResult<api_types::admin::PropertyDetail> {
    if edit.title.trim().is_empty() {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "el título no puede quedar vacío".into(),
        ));
    }
    if edit.price.cents < 0 {
        return Err(ApiError(
            StatusCode::BAD_REQUEST,
            "el precio no puede ser negativo".into(),
        ));
    }
    let pool = pool(&s)?;
    if !db::admin::update_property(pool, id, &edit).await? {
        return Err(not_found());
    }
    db::admin::property_detail(pool, id)
        .await?
        .map(Json)
        .ok_or_else(not_found)
}
