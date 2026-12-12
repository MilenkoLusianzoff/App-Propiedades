//! Contratos de la API de la app de empleados (`/api/admin`).
//!
//! Los montos viajan en su moneda original; la app muestra la conversión con
//! la cotización que devuelve `/api/admin/fx`.

use crate::LatLng;
use domain::{Money, Operation, PropertyKind, fx::FxRate};
use serde::{Deserialize, Serialize};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

/// Cotización vigente (por ahora, dólar MEP).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxQuote {
    pub kind: String,
    pub rate: FxRate,
    #[serde(with = "time::serde::rfc3339")]
    pub as_of: OffsetDateTime,
    pub source: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PublishStatus {
    Draft,
    Published,
    Reserved,
    Closed,
}

impl PublishStatus {
    pub fn label(self) -> &'static str {
        match self {
            PublishStatus::Draft => "Borrador",
            PublishStatus::Published => "Publicada",
            PublishStatus::Reserved => "Reservada",
            PublishStatus::Closed => "No publicada",
        }
    }
}

/// Estado de un lote de la cartera, en el orden en que importa mirarlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LotStatus {
    /// Alquilada y al día.
    Current,
    /// Alquilada, con una cuota que vence en los próximos 7 días o vence hoy.
    DueSoon,
    /// Alquilada, con cuotas vencidas sin pagar.
    Overdue,
    /// Sin contrato vigente.
    Available,
}

impl LotStatus {
    pub fn label(self) -> &'static str {
        match self {
            LotStatus::Current => "Al día",
            LotStatus::DueSoon => "Vence pronto",
            LotStatus::Overdue => "En mora",
            LotStatus::Available => "Disponible",
        }
    }
}

/// Contrato vigente de un lote, con lo que se muestra al pasar el mouse.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LotContract {
    pub contract_id: Uuid,
    pub code: String,
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub rent: Money,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_payment_at: Option<OffsetDateTime>,
    pub last_payment: Option<Money>,
    pub overdue_debt: Money,
    pub overdue_charges: i64,
    #[serde(with = "iso_date::option")]
    pub next_due_on: Option<Date>,
    #[serde(with = "iso_date::option")]
    pub ends_on: Option<Date>,
}

/// Una propiedad de la cartera: lote de la grilla y pin del mapa.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioLot {
    pub property_id: Uuid,
    pub slug: String,
    pub title: String,
    pub lot_code: Option<String>,
    pub address: String,
    pub unit: Option<String>,
    pub neighborhood: Option<String>,
    pub kind: PropertyKind,
    pub operation: Operation,
    pub publish_status: PublishStatus,
    pub price: Money,
    pub rooms: Option<i16>,
    pub area_m2: Option<i32>,
    pub location: LatLng,
    pub status: LotStatus,
    pub contract: Option<LotContract>,
}

impl PortfolioLot {
    /// "Gorriti 4521, 3° B"
    pub fn full_address(&self) -> String {
        match &self.unit {
            Some(unit) => format!("{}, {}", self.address, unit),
            None => self.address.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentStatus {
    Credited,
    ToReconcile,
    Rejected,
}

impl PaymentStatus {
    pub fn label(self) -> &'static str {
        match self {
            PaymentStatus::Credited => "Acreditado",
            PaymentStatus::ToReconcile => "A conciliar",
            PaymentStatus::Rejected => "Rechazado",
        }
    }
}

/// Medio de pago legible a partir del `provider` guardado.
pub fn payment_method_label(provider: &str) -> &'static str {
    match provider {
        "mercadopago" => "Pago en la web",
        "transfer" => "Transferencia",
        "cash" => "Efectivo en oficina",
        _ => "Registro manual",
    }
}

/// Fila de pago para el panel y el historial.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRow {
    pub payment_id: Uuid,
    pub contract_id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    pub paid_at: OffsetDateTime,
    pub tenant_name: String,
    pub property_label: String,
    pub concept: String,
    pub provider: String,
    pub amount: Money,
    pub status: PaymentStatus,
    pub receipt_number: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodoKind {
    /// Contrato con cuotas vencidas.
    Overdue,
    /// Cliente esperando respuesta en la bandeja.
    AwaitingReply,
    /// Transferencia sin conciliar.
    Reconcile,
    /// Contrato que termina en los próximos 60 días.
    ContractEnding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum TodoTarget {
    Contract(Uuid),
    Conversation(Uuid),
}

/// Algo para resolver hoy.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TodoItem {
    pub kind: TodoKind,
    pub title: String,
    pub detail: String,
    pub amount: Option<Money>,
    pub target: TodoTarget,
}

/// Resumen del panel. Los montos van por moneda; la app los convierte.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Dashboard {
    /// Primer día del mes que se resume.
    #[serde(with = "iso_date")]
    pub month: Date,
    pub fx: Option<FxQuote>,
    /// Cuotas del mes.
    pub expected: Vec<Money>,
    /// Pagos acreditados aplicados a cuotas del mes.
    pub collected: Vec<Money>,
    /// Saldo de cuotas del mes que ya vencieron.
    pub overdue_this_month: Vec<Money>,
    /// Deuda vencida total (todos los meses).
    pub overdue_total: Vec<Money>,
    pub contracts_active: i64,
    pub contracts_paid: i64,
    pub contracts_due_week: i64,
    pub contracts_overdue: i64,
    pub open_conversations: i64,
    pub todo: Vec<TodoItem>,
    pub recent_payments: Vec<PaymentRow>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeState {
    Paid,
    /// Hay un pago informado que falta conciliar.
    ToReconcile,
    /// Vence hoy o en el futuro y no está pago.
    Pending,
    Overdue,
}

/// Un cargo del contrato con lo pagado.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Movement {
    pub charge_id: Uuid,
    #[serde(with = "iso_date")]
    pub due_on: Date,
    pub concept: String,
    pub amount: Money,
    pub paid: Money,
    pub state: ChargeState,
    #[serde(with = "time::serde::rfc3339::option")]
    pub paid_at: Option<OffsetDateTime>,
    pub provider: Option<String>,
    pub receipt_number: Option<String>,
    /// Pago a conciliar, si hay.
    pub pending_payment_id: Option<Uuid>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonthState {
    Paid,
    PaidLate,
    DueToday,
    Overdue,
    Pending,
    /// Sin cargo en ese mes (fuera del contrato).
    None,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthCell {
    #[serde(with = "iso_date")]
    pub month: Date,
    pub state: MonthState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpcomingEvent {
    #[serde(with = "iso_date")]
    pub date: Date,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractNote {
    pub author: Option<String>,
    pub body: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// Ficha de un contrato: datos, meses del año, movimientos y deuda.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractDetail {
    pub contract_id: Uuid,
    pub code: String,
    pub property_id: Uuid,
    pub address: String,
    pub unit: Option<String>,
    pub neighborhood: Option<String>,
    pub tenant_id: Uuid,
    pub tenant_name: String,
    pub tenant_email: String,
    pub tenant_phone: Option<String>,
    pub guarantee: Option<String>,
    pub owner_name: Option<String>,
    #[serde(with = "iso_date")]
    pub starts_on: Date,
    #[serde(with = "iso_date::option")]
    pub ends_on: Option<Date>,
    pub rent: Money,
    pub adjustment_index: Option<String>,
    pub adjustment_months: Option<i16>,
    pub due_day: Option<i16>,
    pub expenses_by_tenant: bool,
    /// Año que muestran `months` y `tenant_months`.
    pub year: i32,
    /// Pagos de esta propiedad, mes a mes.
    pub months: Vec<MonthCell>,
    /// Pagos del inquilino en todos sus contratos, mes a mes.
    pub tenant_months: Vec<MonthCell>,
    pub movements: Vec<Movement>,
    pub overdue_debt: Money,
    pub upcoming: Vec<UpcomingEvent>,
    pub notes: Vec<ContractNote>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Web,
    Whatsapp,
    Email,
}

impl Channel {
    pub fn label(self) -> &'static str {
        match self {
            Channel::Web => "Web",
            Channel::Whatsapp => "WhatsApp",
            Channel::Email => "Correo",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationSummary {
    pub conversation_id: Uuid,
    pub customer_name: String,
    pub channel: Channel,
    pub topic: Option<String>,
    pub preview: String,
    #[serde(with = "time::serde::rfc3339")]
    pub last_at: OffsetDateTime,
    /// El último mensaje es del cliente.
    pub awaiting_reply: bool,
    pub closed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub id: Uuid,
    pub from_staff: bool,
    pub author: Option<String>,
    pub channel: Channel,
    pub body: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// Relación del cliente con la inmobiliaria, para la columna derecha.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerContext {
    pub contract_id: Option<Uuid>,
    pub relation: String,
    pub property_label: Option<String>,
    pub status: Option<LotStatus>,
    pub overdue_debt: Option<Money>,
    /// Últimos 6 meses, del más viejo al más nuevo.
    pub last_months: Vec<MonthCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConversationDetail {
    pub summary: ConversationSummary,
    pub customer_id: Uuid,
    pub customer_email: String,
    pub customer_phone: Option<String>,
    pub property_id: Option<Uuid>,
    pub messages: Vec<Message>,
    pub context: CustomerContext,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewMessage {
    pub body: String,
}

/// Propiedad tal como la edita el Editor web.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyEdit {
    pub title: String,
    pub description: String,
    pub operation: Operation,
    pub kind: PropertyKind,
    pub status: PublishStatus,
    pub price: Money,
    pub rooms: Option<i16>,
    pub area_m2: Option<i32>,
    pub featured: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertyDetail {
    pub property_id: Uuid,
    pub slug: String,
    pub address: String,
    pub unit: Option<String>,
    pub neighborhood: Option<String>,
    pub city: String,
    #[serde(flatten)]
    pub edit: PropertyEdit,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// Fechas como "2026-12-12" en JSON.
pub mod iso_date {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    use time::{Date, format_description::well_known::Iso8601};

    pub fn serialize<S: Serializer>(date: &Date, s: S) -> Result<S::Ok, S::Error> {
        let text = date
            .format(&Iso8601::DATE)
            .map_err(serde::ser::Error::custom)?;
        // Iso8601::DATE escribe el año con signo y 6 dígitos (+002026-…).
        s.serialize_str(text.trim_start_matches("+00"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Date, D::Error> {
        let text = String::deserialize(d)?;
        parse(&text).map_err(D::Error::custom)
    }

    pub fn parse(text: &str) -> Result<Date, String> {
        let mut parts = text.splitn(3, '-');
        let mut next = || -> Result<i64, String> {
            parts
                .next()
                .ok_or_else(|| format!("fecha inválida: {text}"))?
                .parse::<i64>()
                .map_err(|_| format!("fecha inválida: {text}"))
        };
        let (y, m, d) = (next()?, next()?, next()?);
        let month = time::Month::try_from(m as u8).map_err(|e| e.to_string())?;
        Date::from_calendar_date(y as i32, month, d as u8).map_err(|e| e.to_string())
    }

    pub mod option {
        use serde::{Deserialize, Deserializer, Serializer};
        use time::Date;

        pub fn serialize<S: Serializer>(date: &Option<Date>, s: S) -> Result<S::Ok, S::Error> {
            match date {
                Some(date) => super::serialize(date, s),
                None => s.serialize_none(),
            }
        }

        pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Date>, D::Error> {
            Option::<String>::deserialize(d)?
                .map(|text| super::parse(&text).map_err(serde::de::Error::custom))
                .transpose()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize, Deserialize, PartialEq, Debug)]
    struct D {
        #[serde(with = "iso_date")]
        d: Date,
    }

    #[test]
    fn iso_date_roundtrip() {
        let d = D {
            d: Date::from_calendar_date(2026, time::Month::December, 3).unwrap(),
        };
        let json = serde_json::to_string(&d).unwrap();
        assert_eq!(json, r#"{"d":"2026-12-03"}"#);
        assert_eq!(serde_json::from_str::<D>(&json).unwrap(), d);
    }
}
