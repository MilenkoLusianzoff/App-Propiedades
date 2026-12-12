//! Configuración por variables de entorno (ver `.env.example`).

pub struct Config {
    pub database_url: Option<String>,
    /// Carga los datos de ejemplo al arrancar (`SEED_DEMO=1`). Solo para desarrollo.
    pub seed_demo: bool,
    /// Token de la API de empleados; sin él, `/api/admin` responde 503.
    pub admin_api_token: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").ok().filter(|v| !v.is_empty()),
            seed_demo: matches!(
                std::env::var("SEED_DEMO").as_deref(),
                Ok("1" | "true" | "yes")
            ),
            admin_api_token: std::env::var("ADMIN_API_TOKEN")
                .ok()
                .filter(|v| !v.is_empty()),
        }
    }
}
