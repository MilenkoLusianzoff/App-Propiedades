//! Conexión a la base y migraciones. Las consultas de cada módulo
//! (propiedades, contratos, pagos, mensajes) se agregan acá.

pub mod catalog;
pub mod seed;

use anyhow::Context;
use sqlx::postgres::{PgPool, PgPoolOptions};

pub use sqlx;

/// Migraciones versionadas en `crates/db/migrations`, incluidas en el binario.
pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

pub async fn connect(database_url: &str) -> anyhow::Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
        .context("no se pudo conectar a PostgreSQL")
}

pub async fn migrate(pool: &PgPool) -> anyhow::Result<()> {
    MIGRATOR.run(pool).await.context("falló la migración")?;
    tracing::info!("migraciones aplicadas");
    Ok(())
}
