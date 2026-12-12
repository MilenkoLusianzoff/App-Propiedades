//! Integración con Mercado Pago (Checkout Pro + notificaciones webhook).

use crate::{Checkout, CheckoutRequest, PaymentError, PaymentProvider};
use hmac::{Hmac, Mac};
use serde::Deserialize;
use serde_json::json;
use sha2::Sha256;
use subtle::ConstantTimeEq;

const API_BASE: &str = "https://api.mercadopago.com";

#[derive(Clone)]
pub struct MercadoPago {
    http: reqwest::Client,
    access_token: String,
    webhook_secret: String,
}

impl MercadoPago {
    pub fn new(access_token: impl Into<String>, webhook_secret: impl Into<String>) -> Self {
        Self {
            http: reqwest::Client::new(),
            access_token: access_token.into(),
            webhook_secret: webhook_secret.into(),
        }
    }

    /// Verifica el header `x-signature` de una notificación.
    ///
    /// `data_id` es el parámetro `data.id` de la URL y `request_id` el header
    /// `x-request-id`.
    pub fn verify_webhook(
        &self,
        x_signature: &str,
        request_id: &str,
        data_id: &str,
    ) -> Result<(), PaymentError> {
        verify_signature(&self.webhook_secret, x_signature, request_id, data_id)
    }
}

#[derive(Deserialize)]
struct PreferenceResponse {
    id: String,
    init_point: String,
}

impl PaymentProvider for MercadoPago {
    async fn create_checkout(&self, req: &CheckoutRequest) -> Result<Checkout, PaymentError> {
        // Mercado Pago recibe el precio unitario como decimal.
        let unit_price = req.amount.cents as f64 / 100.0;
        let mut body = json!({
            "items": [{
                "id": req.charge_id,
                "title": req.title,
                "quantity": 1,
                "currency_id": req.amount.currency.code(),
                "unit_price": unit_price,
            }],
            "external_reference": req.charge_id,
            "notification_url": req.notification_url,
            "back_urls": {
                "success": req.return_url,
                "pending": req.return_url,
                "failure": req.return_url,
            },
            "auto_return": "approved",
        });
        if let Some(email) = &req.payer_email {
            body["payer"] = json!({ "email": email });
        }

        let res = self
            .http
            .post(format!("{API_BASE}/checkout/preferences"))
            .bearer_auth(&self.access_token)
            .header("X-Idempotency-Key", &req.charge_id)
            .json(&body)
            .send()
            .await?;

        let status = res.status();
        if !status.is_success() {
            return Err(PaymentError::Provider {
                status: status.as_u16(),
                body: res.text().await.unwrap_or_default(),
            });
        }
        let pref: PreferenceResponse = res.json().await?;
        Ok(Checkout {
            provider_id: pref.id,
            redirect_url: pref.init_point,
        })
    }
}

/// Firma de Mercado Pago: `x-signature: ts=<ts>,v1=<hmac>` donde el HMAC-SHA256
/// se calcula sobre `id:<data.id>;request-id:<x-request-id>;ts:<ts>;`.
pub fn verify_signature(
    secret: &str,
    x_signature: &str,
    request_id: &str,
    data_id: &str,
) -> Result<(), PaymentError> {
    let mut ts = None;
    let mut v1 = None;
    for part in x_signature.split(',') {
        match part.trim().split_once('=') {
            Some(("ts", v)) => ts = Some(v.trim()),
            Some(("v1", v)) => v1 = Some(v.trim()),
            _ => {}
        }
    }
    let (ts, v1) = ts.zip(v1).ok_or(PaymentError::InvalidSignature)?;
    let expected = hex::decode(v1).map_err(|_| PaymentError::InvalidSignature)?;

    // Los ids alfanuméricos se firman en minúsculas.
    let data_id = data_id.to_lowercase();
    let manifest = format!("id:{data_id};request-id:{request_id};ts:{ts};");

    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes())
        .map_err(|_| PaymentError::InvalidSignature)?;
    mac.update(manifest.as_bytes());
    let computed = mac.finalize().into_bytes();

    if computed.as_slice().ct_eq(&expected).into() {
        Ok(())
    } else {
        Err(PaymentError::InvalidSignature)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sign(secret: &str, manifest: &str) -> String {
        let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).unwrap();
        mac.update(manifest.as_bytes());
        hex::encode(mac.finalize().into_bytes())
    }

    #[test]
    fn accepts_valid_signature() {
        let sig = sign("secreto", "id:abc123;request-id:req-1;ts:1700000000;");
        let header = format!("ts=1700000000,v1={sig}");
        assert!(verify_signature("secreto", &header, "req-1", "ABC123").is_ok());
    }

    #[test]
    fn rejects_tampered_signature() {
        let sig = sign("secreto", "id:abc123;request-id:req-1;ts:1700000000;");
        let header = format!("ts=1700000000,v1={sig}");
        assert!(verify_signature("otro", &header, "req-1", "abc123").is_err());
        assert!(verify_signature("secreto", &header, "req-2", "abc123").is_err());
        assert!(verify_signature("secreto", "ts=1", "req-1", "abc123").is_err());
    }
}
