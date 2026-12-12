//! Cliente de la API del servidor (`/api/admin`).
//!
//! Es bloqueante a propósito: cada llamada corre en el executor de fondo de
//! GPUI, así la app no necesita tokio.

use std::time::Duration;

use anyhow::{Result, anyhow};
use serde::{Serialize, de::DeserializeOwned};
use ureq::Agent;

#[derive(Clone)]
pub struct Api {
    agent: Agent,
    base: String,
    token: Option<String>,
}

impl Api {
    pub fn new(base: impl Into<String>, token: Option<String>) -> Self {
        let agent: Agent = Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(15)))
            .http_status_as_error(false)
            .user_agent(concat!("AppPropiedades-admin/", env!("CARGO_PKG_VERSION")))
            .build()
            .into();
        Self {
            agent,
            base: base.into().trim_end_matches('/').to_string(),
            token,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    fn url(&self, path: &str) -> String {
        format!("{}/admin{}", self.base, path)
    }

    fn auth(&self) -> String {
        format!("Bearer {}", self.token.as_deref().unwrap_or_default())
    }

    fn check(resp: &mut ureq::http::Response<ureq::Body>) -> Result<()> {
        let status = resp.status();
        if status.is_success() {
            return Ok(());
        }
        let text = resp
            .body_mut()
            .read_to_string()
            .unwrap_or_default()
            .trim()
            .to_string();
        Err(match status.as_u16() {
            401 => anyhow!("El servidor rechazó el token (revisá ADMIN_API_TOKEN)."),
            503 if !text.is_empty() => anyhow!("{text}"),
            _ if !text.is_empty() => anyhow!("{text} ({status})"),
            _ => anyhow!("El servidor respondió {status}"),
        })
    }

    fn net_error(&self, err: ureq::Error) -> anyhow::Error {
        anyhow!("No se pudo conectar con {}: {err}", self.base)
    }

    pub fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let mut resp = self
            .agent
            .get(&self.url(path))
            .header("Authorization", &self.auth())
            .call()
            .map_err(|e| self.net_error(e))?;
        Self::check(&mut resp)?;
        Ok(resp.body_mut().read_json()?)
    }

    pub fn post<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T> {
        let mut resp = self
            .agent
            .post(&self.url(path))
            .header("Authorization", &self.auth())
            .send_json(body)
            .map_err(|e| self.net_error(e))?;
        Self::check(&mut resp)?;
        Ok(resp.body_mut().read_json()?)
    }

    /// POST sin cuerpo de respuesta.
    pub fn post_empty<B: Serialize>(&self, path: &str, body: &B) -> Result<()> {
        let mut resp = self
            .agent
            .post(&self.url(path))
            .header("Authorization", &self.auth())
            .send_json(body)
            .map_err(|e| self.net_error(e))?;
        Self::check(&mut resp)
    }

    pub fn put<B: Serialize, T: DeserializeOwned>(&self, path: &str, body: &B) -> Result<T> {
        let mut resp = self
            .agent
            .put(&self.url(path))
            .header("Authorization", &self.auth())
            .send_json(body)
            .map_err(|e| self.net_error(e))?;
        Self::check(&mut resp)?;
        Ok(resp.body_mut().read_json()?)
    }

    /// Descarga cruda (tiles del mapa), fuera de la API.
    pub fn download(&self, url: &str) -> Result<Vec<u8>> {
        let mut resp = self.agent.get(url).call()?;
        if !resp.status().is_success() {
            return Err(anyhow!("{url}: {}", resp.status()));
        }
        Ok(resp.body_mut().with_config().limit(2 << 20).read_to_vec()?)
    }
}
