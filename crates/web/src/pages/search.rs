use api_types::catalog::{CatalogPage, CatalogQuery, CatalogSort};
use domain::{Currency, Operation, PropertyKind};
use leptos::prelude::*;
use leptos_meta::{Meta, Title};
use leptos_router::hooks::use_query_map;
use leptos_router::params::ParamsMap;

use crate::api::search_listings;
use crate::components::{ErrorNotice, ListingRow, Pin, PinMap};
use crate::format;

/// Lee los filtros de la URL: `?op=sale&tipo=apartment&q=Palermo&amb=3&hasta=250000&moneda=usd&orden=menor_precio`.
pub fn query_from_params(p: &ParamsMap) -> CatalogQuery {
    let get = |k: &str| {
        p.get(k)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let operation = get("op").and_then(|v| Operation::parse(&v));
    let max_price_currency = match get("moneda").as_deref() {
        Some("ars") => Some(Currency::Ars),
        Some("usd") => Some(Currency::Usd),
        _ => None,
    };
    CatalogQuery {
        operation,
        kind: get("tipo").and_then(|v| PropertyKind::parse(&v)),
        text: get("q"),
        min_rooms: get("amb")
            .and_then(|v| v.parse().ok())
            .filter(|n: &i16| *n > 0),
        max_price: get("hasta")
            .map(|v| v.replace(['.', ' '], ""))
            .and_then(|v| v.parse().ok())
            .filter(|n: &i64| *n > 0),
        max_price_currency: max_price_currency.or(Some(default_currency(operation))),
        sort: get("orden")
            .and_then(|v| CatalogSort::parse(&v))
            .unwrap_or_default(),
    }
}

/// Ventas se piensan en dólares y alquileres en pesos.
fn default_currency(op: Option<Operation>) -> Currency {
    match op {
        Some(Operation::Rent) => Currency::Ars,
        _ => Currency::Usd,
    }
}

#[component]
pub fn SearchPage() -> impl IntoView {
    let params = use_query_map();
    let query = Memo::new(move |_| query_from_params(&params.read()));
    let results = Resource::new(move || query.get(), search_listings);

    view! {
        <Title text="Buscar propiedades"/>
        <Meta name="description" content="Propiedades en venta y alquiler con filtros por barrio, tipo, ambientes y precio."/>
        {move || view! { <Filters q=query.get()/> }}
        <Transition fallback=|| view! { <div class="container loading">"Buscando…"</div> }>
            {move || Suspend::new(async move {
                let q = query.get_untracked();
                match results.await {
                    Ok(page) => view! { <Results page=page q=q/> }.into_any(),
                    Err(e) => view! { <div class="container"><ErrorNotice message=e.to_string()/></div> }.into_any(),
                }
            })}
        </Transition>
    }
}

/// Barra de filtros. Es un formulario GET común: funciona sin JavaScript y
/// los cambios en botones y listas se aplican solos.
#[component]
fn Filters(q: CatalogQuery) -> impl IntoView {
    let op = q.operation;
    let currency = q.max_price_currency.unwrap_or(default_currency(op));
    let kind_options = PropertyKind::ALL.map(
        |k| view! { <option value=k.as_str() selected=q.kind == Some(k)>{k.label()}</option> },
    );
    let rooms = q.min_rooms.unwrap_or(0);
    let room_options = [(0, "Cualquiera"), (1, "1 o más"), (2, "2 o más"), (3, "3 o más"), (4, "4 o más")]
        .map(|(n, label)| view! { <option value=if n == 0 { String::new() } else { n.to_string() } selected=rooms == n>{label}</option> });
    let sort_options = [
        (CatalogSort::Newest, "Más nuevas"),
        (CatalogSort::PriceAsc, "Menor precio"),
        (CatalogSort::PriceDesc, "Mayor precio"),
    ]
    .map(|(s, label)| view! { <option value=s.as_str() selected=q.sort == s>{label}</option> });
    let active = [
        q.kind.is_some(),
        q.min_rooms.is_some(),
        q.max_price.is_some(),
        q.sort != CatalogSort::Newest,
    ]
    .into_iter()
    .filter(|on| *on)
    .count();
    let toggle_label = if active == 0 {
        "Filtros".to_string()
    } else {
        format!("Filtros ({active})")
    };

    view! {
        <form class="filters" method="get" action="/propiedades">
            <div class="container-wide filters-row">
                <label class="search-box">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <circle cx="11" cy="11" r="7"></circle>
                        <path d="M20 20l-4-4"></path>
                    </svg>
                    <span class="sr-only">"Buscar por barrio o dirección"</span>
                    <input type="search" name="q" value=q.text.clone().unwrap_or_default() placeholder="Barrio, ciudad o dirección"/>
                </label>
                <fieldset class="segmented">
                    <legend class="sr-only">"Operación"</legend>
                    <label><input type="radio" name="op" value="" checked=op.is_none() onchange="this.form.requestSubmit()"/><span>"Todas"</span></label>
                    <label><input type="radio" name="op" value="sale" checked=op == Some(Operation::Sale) onchange="this.form.requestSubmit()"/><span>"Venta"</span></label>
                    <label><input type="radio" name="op" value="rent" checked=op == Some(Operation::Rent) onchange="this.form.requestSubmit()"/><span>"Alquiler"</span></label>
                </fieldset>
                // En pantallas chicas el resto de los filtros se pliega detrás de
                // este botón. El checkbox no tiene `name`: no viaja en la URL.
                <input type="checkbox" id="ver-filtros" class="toggle-input" aria-controls="filtros-extra"/>
                <label for="ver-filtros" class="btn btn-outline filters-toggle">
                    <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                        <path d="M4 6h16M7 12h10M10 18h4"></path>
                    </svg>
                    {toggle_label}
                </label>
                <div class="filter-extra" id="filtros-extra">
                <label class="chip-field">
                    <span>"Tipo"</span>
                    <select name="tipo" onchange="this.form.requestSubmit()">
                        <option value="">"Todos"</option>
                        {kind_options}
                    </select>
                </label>
                <label class="chip-field">
                    <span>"Ambientes"</span>
                    <select name="amb" onchange="this.form.requestSubmit()">{room_options}</select>
                </label>
                <div class="chip-field price-field">
                    <label for="hasta">"Hasta"</label>
                    <fieldset class="segmented segmented-sm">
                        <legend class="sr-only">"Moneda del precio"</legend>
                        <label><input type="radio" name="moneda" value="usd" checked=currency == Currency::Usd/><span>"US$"</span></label>
                        <label><input type="radio" name="moneda" value="ars" checked=currency == Currency::Ars/><span>"$"</span></label>
                    </fieldset>
                    <input id="hasta" type="text" inputmode="numeric" name="hasta" placeholder="Sin límite"
                        value=q.max_price.map(|p| domain::group_thousands(p.max(0) as u64)).unwrap_or_default()/>
                </div>
                <label class="chip-field">
                    <span>"Ordenar"</span>
                    <select name="orden" onchange="this.form.requestSubmit()">{sort_options}</select>
                </label>
                <button type="submit" class="btn btn-accent">"Buscar"</button>
                <a href="/propiedades" class="btn btn-ghost">"Limpiar"</a>
                </div>
            </div>
        </form>
    }
}

#[component]
fn Results(page: CatalogPage, q: CatalogQuery) -> impl IntoView {
    let heading = format::results_heading(page.total, &q);
    let shown = page.items.len() as i64;
    let more = (page.total > shown)
        .then(|| format!("Mostramos las primeras {shown}. Ajustá los filtros para ver el resto."));
    let pins: Vec<Pin> = page.items.iter().map(Pin::from_card).collect();
    let mep = page.mep;
    let empty = page.items.is_empty();
    let rows = page
        .items
        .into_iter()
        .map(|card| view! { <ListingRow card=card mep=mep/> })
        .collect_view();

    view! {
        // Lista o mapa en celulares y tablets (sin JavaScript); en pantallas
        // anchas se ven los dos lado a lado.
        <input type="radio" name="vista" id="vista-lista" class="toggle-input" checked/>
        <input type="radio" name="vista" id="vista-mapa" class="toggle-input"/>
        <div class="view-switch" role="group" aria-label="Ver resultados como">
            <label for="vista-lista" class="view-lista">
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                    <path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"></path>
                </svg>
                "Lista"
            </label>
            <label for="vista-mapa" class="view-mapa">
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                    <path d="M9 4 3 6v14l6-2 6 2 6-2V4l-6 2-6-2zM9 4v14M15 6v14"></path>
                </svg>
                "Mapa"
            </label>
        </div>
        <div class="results-layout">
            <section class="results-list" aria-labelledby="results-title">
                <h1 id="results-title" class="results-title">{heading}</h1>
                {more.map(|m| view! { <p class="muted small">{m}</p> })}
                {empty.then(|| view! {
                    <div class="empty">
                        <h2 class="h3">"No encontramos propiedades con esos filtros"</h2>
                        <p class="muted">"Probá con otro barrio, menos ambientes o un precio más alto."</p>
                        <a href="/propiedades" class="btn btn-outline">"Ver todas"</a>
                    </div>
                })}
                {rows}
            </section>
            <section class="results-map" aria-label="Ubicación de los resultados">
                <PinMap pins=pins class="map-fill"/>
                <span class="map-note">"Ubicación aproximada. Mapa interactivo próximamente."</span>
            </section>
        </div>
    }
}
