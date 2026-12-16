//! Tipos que viajan por la API. Cambiarlos afecta a la web y a la app de
//! empleados a la vez, así que el compilador avisa en los tres lados.

pub mod catalog;

use domain::{Money, Operation, PropertyKind};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LatLng {
    pub lat: f64,
    pub lng: f64,
}

/// Tarjeta de propiedad en listados y resultados de búsqueda.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PropertySummary {
    pub id: Uuid,
    pub slug: String,
    pub title: String,
    pub operation: Operation,
    pub kind: PropertyKind,
    pub price: Money,
    pub rooms: Option<i16>,
    pub area_m2: Option<i32>,
    pub location: LatLng,
    pub cover_url: Option<String>,
}

/// Filtros de búsqueda; también se guardan como "búsqueda guardada".
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PropertyFilter {
    pub operation: Option<Operation>,
    pub kinds: Vec<PropertyKind>,
    pub min_price_cents: Option<i64>,
    pub max_price_cents: Option<i64>,
    pub min_rooms: Option<i16>,
    pub text: Option<String>,
    /// Centro y radio para "cerca de".
    pub near: Option<LatLng>,
    pub radius_m: Option<u32>,
}

/// Pin del mapa de empleados: lo que se muestra al pasar el mouse.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdminMapPin {
    pub property_id: Uuid,
    pub title: String,
    pub location: LatLng,
    pub tenant_name: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub last_payment_at: Option<OffsetDateTime>,
    pub last_payment: Option<Money>,
    pub overdue_debt: Option<Money>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Health {
    pub status: String,
    pub version: String,
}
