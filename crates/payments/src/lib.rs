//! Cobros online.
//!
//! Flujo: el backend crea un checkout para un cargo, el cliente paga en la
//! página de Mercado Pago, y Mercado Pago avisa por webhook. Solo un webhook
//! con firma válida (y la consulta posterior del pago a la API) marca un
//! cargo como pagado. Nunca tocamos datos de tarjeta.

pub mod mercadopago;

use domain::Money;

/// Lo que se cobra en un checkout.
#[derive(Debug, Clone)]
pub struct CheckoutRequest {
    /// Id interno del cargo; vuelve en el webhook como referencia externa.
    pub charge_id: String,
    pub title: String,
    pub amount: Money,
    pub payer_email: Option<String>,
    /// URL pública del webhook (`/webhooks/mercadopago`).
    pub notification_url: String,
    /// A dónde vuelve el cliente después de pagar.
    pub return_url: String,
}

#[derive(Debug, Clone)]
pub struct Checkout {
    /// Id de la preferencia en el proveedor.
    pub provider_id: String,
    /// URL a la que se redirige al cliente para pagar.
    pub redirect_url: String,
}

#[derive(Debug, thiserror::Error)]
pub enum PaymentError {
    #[error("error HTTP con el proveedor: {0}")]
    Http(#[from] reqwest::Error),
    #[error("el proveedor respondió {status}: {body}")]
    Provider { status: u16, body: String },
    #[error("firma de webhook inválida")]
    InvalidSignature,
}

/// Interfaz común para poder sumar otro proveedor más adelante.
pub trait PaymentProvider: Send + Sync {
    fn create_checkout(
        &self,
        req: &CheckoutRequest,
    ) -> impl Future<Output = Result<Checkout, PaymentError>> + Send;
}
