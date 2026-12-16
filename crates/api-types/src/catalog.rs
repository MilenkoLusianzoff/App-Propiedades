//! Catálogo público: lo que la web de clientes muestra en listados y fichas.

use domain::{ArsPerUsd, Currency, Money, Operation, PropertyKind};
use serde::{Deserialize, Serialize};

use crate::LatLng;

/// Tarjeta de una propiedad publicada (listados, mapa, inicio).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingCard {
    pub slug: String,
    pub title: String,
    pub operation: Operation,
    pub kind: PropertyKind,
    pub price: Money,
    pub rooms: Option<i16>,
    pub bathrooms: Option<i16>,
    pub area_m2: Option<i32>,
    pub address: String,
    pub neighborhood: Option<String>,
    pub city: String,
    pub location: LatLng,
    /// Expensas mensuales en pesos.
    pub expenses: Option<Money>,
    pub cover_url: Option<String>,
    /// Días desde que se publicó (0 = hoy).
    pub days_published: Option<i32>,
}

/// Ficha completa de una propiedad.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingDetail {
    pub card: ListingCard,
    pub description: String,
    pub bedrooms: Option<i16>,
    pub year_built: Option<i16>,
    pub amenities: Vec<String>,
    pub transit_notes: Option<String>,
    pub photo_urls: Vec<String>,
}

/// Orden de los resultados.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalogSort {
    #[default]
    Newest,
    PriceAsc,
    PriceDesc,
}

impl CatalogSort {
    pub fn as_str(self) -> &'static str {
        match self {
            CatalogSort::Newest => "nuevas",
            CatalogSort::PriceAsc => "menor_precio",
            CatalogSort::PriceDesc => "mayor_precio",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "nuevas" => Some(CatalogSort::Newest),
            "menor_precio" => Some(CatalogSort::PriceAsc),
            "mayor_precio" => Some(CatalogSort::PriceDesc),
            _ => None,
        }
    }
}

/// Filtros de la búsqueda pública. Plano a propósito: viaja en la URL.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CatalogQuery {
    pub operation: Option<Operation>,
    pub kind: Option<PropertyKind>,
    /// Barrio, dirección o palabras de la descripción.
    pub text: Option<String>,
    pub min_rooms: Option<i16>,
    /// Precio máximo en unidades enteras (sin centavos) de `max_price_currency`.
    pub max_price: Option<i64>,
    pub max_price_currency: Option<Currency>,
    pub sort: CatalogSort,
}

/// Cómo contactar a la inmobiliaria.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SiteContact {
    /// Número de WhatsApp en formato internacional, solo dígitos (5491112345678).
    pub whatsapp: Option<String>,
    pub email: Option<String>,
}

/// Resultado de una búsqueda.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogPage {
    pub items: Vec<ListingCard>,
    pub total: i64,
    /// Dólar MEP vigente, si hay cotización cargada.
    pub mep: Option<ArsPerUsd>,
}

/// Datos de la página de inicio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HomeData {
    pub latest: Vec<ListingCard>,
    pub total_published: i64,
    /// Barrios con más propiedades publicadas: (barrio, cantidad).
    pub top_neighborhoods: Vec<(String, i64)>,
    pub mep: Option<ArsPerUsd>,
    pub contact: SiteContact,
}

/// Ficha de propiedad con lo necesario para mostrarla.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingPage {
    pub detail: ListingDetail,
    pub mep: Option<ArsPerUsd>,
    pub contact: SiteContact,
}
