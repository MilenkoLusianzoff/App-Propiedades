//! Proceso en segundo plano. Por ahora solo un ciclo periódico; acá van a
//! vivir los avisos de vencimiento, el marcado de cargos vencidos, la
//! conciliación con Mercado Pago y el envío de WhatsApp/Gmail con reintentos.

use std::time::Duration;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    let url = std::env::var("DATABASE_URL")?;
    let pool = db::connect(&url).await?;

    let mut tick = tokio::time::interval(Duration::from_secs(60));
    loop {
        tokio::select! {
            _ = tick.tick() => {
                // Marca como vencidos los cargos pendientes cuya fecha ya pasó.
                let updated = db::sqlx::query(
                    "UPDATE charges SET status = 'overdue' \
                     WHERE status = 'pending' AND due_on < CURRENT_DATE",
                )
                .execute(&pool)
                .await?
                .rows_affected();
                if updated > 0 {
                    tracing::info!(updated, "cargos marcados como vencidos");
                }
            }
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("apagando worker");
                return Ok(());
            }
        }
    }
}
