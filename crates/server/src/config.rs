//! Configuración por variables de entorno (ver `.env.example`).

use api_types::catalog::SiteContact;

pub struct Config {
    pub database_url: Option<String>,
    /// Carga propiedades de ejemplo al arrancar (`SEED_DEMO=1`). Solo desarrollo.
    pub seed_demo: bool,
    /// WhatsApp y email que la web muestra para contactar a la inmobiliaria.
    pub contact: SiteContact,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.trim().is_empty())
}

impl Config {
    pub fn from_env() -> Self {
        Self {
            database_url: var("DATABASE_URL"),
            seed_demo: matches!(var("SEED_DEMO").as_deref(), Some("1" | "true")),
            contact: SiteContact {
                whatsapp: var("CONTACT_WHATSAPP"),
                email: var("CONTACT_EMAIL"),
            },
        }
    }
}
