//! Datos de ejemplo para desarrollo y demos (`SEED_DEMO=1`). Nunca en producción.

use anyhow::Context;
use sqlx::PgPool;

/// Propiedades publicadas de ejemplo. Idempotente: no duplica por slug.
pub async fn properties(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::raw_sql(include_str!("../seeds/properties.sql"))
        .execute(pool)
        .await
        .context("falló el seed de propiedades")?;
    tracing::info!("seed de propiedades aplicado");
    Ok(())
}
