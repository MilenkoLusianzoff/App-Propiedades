//! Piezas compartidas entre páginas: encabezado, pie, tarjetas, precios y mapa.

use api_types::catalog::ListingCard;
use domain::{ArsPerUsd, Operation};
use leptos::prelude::*;

use crate::format;

/// Nombre comercial que se muestra en el encabezado y el pie.
pub const BRAND: &str = "umbral";

#[component]
pub fn Header() -> impl IntoView {
    view! {
        <header class="site-header">
            <div class="container header-row">
                <a href="/" class="brand">{BRAND}</a>
                <nav class="main-nav" aria-label="Principal">
                    <a href="/propiedades?op=sale">"Comprar"</a>
                    <a href="/propiedades?op=rent">"Alquilar"</a>
                    <a href="/propiedades">"Mapa"</a>
                    <a href="#contacto">"Contacto"</a>
                </nav>
                <button
                    type="button"
                    class="icon-btn"
                    onclick="cambiarTema()"
                    aria-label="Cambiar entre modo claro y oscuro"
                    title="Modo claro u oscuro"
                >
                    <svg class="icon-moon" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <path d="M21 12.8A9 9 0 1 1 11.2 3a7 7 0 0 0 9.8 9.8z"></path>
                    </svg>
                    <svg class="icon-sun" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <circle cx="12" cy="12" r="4.5"></circle>
                        <path d="M12 2v2M12 20v2M2 12h2M20 12h2M4.9 4.9l1.4 1.4M17.7 17.7l1.4 1.4M4.9 19.1l1.4-1.4M17.7 6.3l1.4-1.4"></path>
                    </svg>
                </button>
                <a href="/cuenta" class="btn btn-ink header-account">"Mi cuenta"</a>
                // En celulares los links van dentro de este menú desplegable
                // (funciona sin JavaScript).
                <details class="mobile-menu">
                    <summary class="icon-btn" aria-label="Abrir el menú">
                        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                            <path d="M4 7h16M4 12h16M4 17h16"></path>
                        </svg>
                    </summary>
                    <nav class="mobile-menu-panel" aria-label="Menú">
                        <a href="/propiedades?op=sale">"Comprar"</a>
                        <a href="/propiedades?op=rent">"Alquilar"</a>
                        <a href="/propiedades">"Mapa"</a>
                        <a href="#contacto">"Contacto"</a>
                        <a href="/cuenta" class="btn btn-ink">"Mi cuenta"</a>
                    </nav>
                </details>
            </div>
        </header>
    }
}

#[component]
pub fn Footer() -> impl IntoView {
    view! {
        <footer class="site-footer" id="contacto">
            <div class="container footer-row">
                <span>"Umbral Propiedades. Matrícula CUCICBA [N.º]"</span>
                <span>"Av. Santa Fe [dirección], CABA"</span>
            </div>
        </footer>
    }
}

/// Precio en la moneda original arriba y la conversión al MEP abajo.
#[component]
pub fn Price(
    card: ListingCard,
    mep: Option<ArsPerUsd>,
    #[prop(optional)] large: bool,
) -> impl IntoView {
    let main = format::price(card.price, card.operation);
    let converted = format::price_converted(card.price, card.operation, mep);
    view! {
        <span class=if large { "price price-lg" } else { "price" }>
            <strong>{main}</strong>
            {converted.map(|c| view! { <span class="price-alt">{c}</span> })}
        </span>
    }
}

#[component]
pub fn OperationBadge(op: Operation) -> impl IntoView {
    let class = match op {
        Operation::Sale => "badge badge-sale",
        Operation::Rent => "badge badge-rent",
    };
    view! { <span class=class>{op.label()}</span> }
}

/// Foto de portada o, si todavía no hay, un recuadro neutro.
#[component]
pub fn Cover(
    url: Option<String>,
    alt: String,
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    match url {
        Some(src) => view! { <img class=format!("cover {class}") src=src alt=alt loading="lazy"/> }.into_any(),
        None => view! {
            <div class=format!("cover cover-empty {class}") role="img" aria-label="Sin fotos todavía">
                <svg width="28" height="28" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">
                    <path d="M3 10.5 12 3l9 7.5"></path>
                    <path d="M5 9.5V21h14V9.5"></path>
                    <path d="M10 21v-6h4v6"></path>
                </svg>
            </div>
        }
        .into_any(),
    }
}

/// Tarjeta vertical (inicio).
#[component]
pub fn ListingTile(card: ListingCard, mep: Option<ArsPerUsd>) -> impl IntoView {
    let href = format!("/propiedades/{}", card.slug);
    let place = format::place(&card);
    let facts = format::facts(&card);
    let op = card.operation;
    view! {
        <a href=href class="tile">
            <div class="tile-photo">
                <Cover url=card.cover_url.clone() alt=card.title.clone()/>
                <OperationBadge op=op/>
            </div>
            <Price card=card.clone() mep=mep/>
            <span class="tile-place">{place}</span>
            <span class="muted small">{facts}</span>
        </a>
    }
}

/// Tarjeta horizontal (resultados de búsqueda).
#[component]
pub fn ListingRow(card: ListingCard, mep: Option<ArsPerUsd>) -> impl IntoView {
    let href = format!("/propiedades/{}", card.slug);
    let place = format::place(&card);
    let facts = format::facts(&card);
    let note = format::footnote(&card);
    let op = card.operation;
    view! {
        <a href=href class="row-card">
            <div class="row-photo">
                <Cover url=card.cover_url.clone() alt=card.title.clone()/>
                <OperationBadge op=op/>
            </div>
            <div class="row-body">
                <Price card=card.clone() mep=mep/>
                <span class="row-place">{place}</span>
                <span class="muted small">{facts}</span>
                <span class="muted xsmall row-note">{note}</span>
            </div>
        </a>
    }
}

/// Un pin del mapa.
#[derive(Clone)]
pub struct Pin {
    pub href: String,
    pub label: String,
    pub lat: f64,
    pub lng: f64,
    pub rent: bool,
}

impl Pin {
    pub fn from_card(card: &ListingCard) -> Self {
        Pin {
            href: format!("/propiedades/{}", card.slug),
            label: format::price(card.price, card.operation).replace("/mes", ""),
            lat: card.location.lat,
            lng: card.location.lng,
            rent: card.operation == Operation::Rent,
        }
    }
}

/// Ubica cada pin en porcentajes dentro del recuadro (x, y), conservando
/// la posición relativa entre propiedades.
fn project(pins: &[Pin], x_range: (f64, f64), y_range: (f64, f64)) -> Vec<(f64, f64)> {
    if pins.is_empty() {
        return Vec::new();
    }
    let (mut min_lat, mut max_lat, mut min_lng, mut max_lng) =
        (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
    for p in pins {
        min_lat = min_lat.min(p.lat);
        max_lat = max_lat.max(p.lat);
        min_lng = min_lng.min(p.lng);
        max_lng = max_lng.max(p.lng);
    }
    let span_lat = (max_lat - min_lat).max(1e-6);
    let span_lng = (max_lng - min_lng).max(1e-6);
    pins.iter()
        .map(|p| {
            let fx = if pins.len() == 1 {
                0.5
            } else {
                (p.lng - min_lng) / span_lng
            };
            let fy = if pins.len() == 1 {
                0.5
            } else {
                (max_lat - p.lat) / span_lat
            };
            (
                x_range.0 + fx * (x_range.1 - x_range.0),
                y_range.0 + fy * (y_range.1 - y_range.0),
            )
        })
        .collect()
}

/// Mapa ilustrado con los precios ubicados según sus coordenadas.
/// Es un adelanto: el mapa real con calles (MapLibre + OpenStreetMap) viene después.
#[component]
pub fn PinMap(
    pins: Vec<Pin>,
    /// Zona horizontal donde caen los pines, en % (el inicio deja la izquierda libre).
    #[prop(default = (14.0, 86.0))]
    x_range: (f64, f64),
    #[prop(default = (12.0, 86.0))] y_range: (f64, f64),
    #[prop(optional)] class: &'static str,
) -> impl IntoView {
    let positions = project(&pins, x_range, y_range);
    let markers = pins
        .into_iter()
        .zip(positions)
        .map(|(pin, (x, y))| {
            let class = if pin.rent { "pin pin-rent" } else { "pin" };
            view! {
                <a href=pin.href class=class style=format!("left: {x:.2}%; top: {y:.2}%")>
                    {pin.label}
                </a>
            }
        })
        .collect_view();
    view! {
        <div class=format!("pin-map {class}")>
            <svg class="map-art" viewBox="0 0 1440 600" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
                <rect width="1440" height="600" class="m-land"></rect>
                <path d="M1440 0 L1440 600 L1180 600 C1230 440 1200 300 1290 160 C1330 90 1360 40 1380 0 Z" class="m-water"></path>
                <rect x="780" y="70" width="220" height="150" rx="14" class="m-park"></rect>
                <rect x="560" y="400" width="140" height="120" rx="14" class="m-park"></rect>
                <rect x="140" y="150" width="120" height="90" rx="12" class="m-park"></rect>
                <g class="m-street" stroke-width="6">
                    <path d="M0 120H1300M0 250H1240M0 380H1210M0 510H1190"></path>
                    <path d="M160 0V600M330 0V600M500 0V600M730 0V600M1060 0V600"></path>
                </g>
                <g class="m-street" stroke-width="14">
                    <path d="M0 560 L1180 60"></path>
                    <path d="M620 0V600"></path>
                </g>
            </svg>
            {markers}
        </div>
    }
}

#[component]
pub fn ErrorNotice(message: String) -> impl IntoView {
    view! {
        <div class="notice" role="alert">
            <strong>"Algo salió mal."</strong>
            <span>{message}</span>
        </div>
    }
}
