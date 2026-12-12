//! Configuración por variables de entorno (ver `.env.example`).

pub struct Config {
    pub database_url: Option<String>,
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: std::env::var("DATABASE_URL").ok().filter(|v| !v.is_empty()),
        }
    }
}
