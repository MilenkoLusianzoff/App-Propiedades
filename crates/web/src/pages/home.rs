use api_types::catalog::HomeData;
use domain::PropertyKind;
use leptos::prelude::*;
use leptos_meta::{Meta, Title};

use crate::api::load_home;
use crate::components::{ErrorNotice, ListingTile, Pin, PinMap};
use crate::format;

#[component]
pub fn HomePage() -> impl IntoView {
    let data = Resource::new(|| (), |_| load_home());
    view! {
        <Title text="Propiedades en venta y alquiler"/>
        <Meta name="description" content="Casas, departamentos y PH en venta y alquiler. Buscá por barrio y mirá los precios en dólares y en pesos."/>
        <Suspense fallback=|| view! { <div class="container loading">"Cargando…"</div> }>
            {move || Suspend::new(async move {
                match data.await {
                    Ok(d) => view! { <Home data=d/> }.into_any(),
                    Err(e) => view! { <div class="container"><ErrorNotice message=e.to_string()/></div> }.into_any(),
                }
            })}
        </Suspense>
    }
}

#[component]
fn Home(data: HomeData) -> impl IntoView {
    let pins: Vec<Pin> = data.latest.iter().take(6).map(Pin::from_card).collect();
    let total = domain::group_thousands(data.total_published.max(0) as u64);
    let mep = data.mep;
    let tiles = data
        .latest
        .iter()
        .take(8)
        .cloned()
        .map(|card| view! { <ListingTile card=card mep=mep/> })
        .collect_view();
    let neighborhoods = data
        .top_neighborhoods
        .iter()
        .map(|(name, count)| {
            let href = format!("/propiedades?q={}", format::url_encode(name));
            view! {
                <a href=href class="list-link">
                    <span>{name.clone()}</span>
                    <span class="muted">{*count}</span>
                </a>
            }
        })
        .collect_view();
    let whatsapp = format::whatsapp_link(&data.contact, "Hola, quería hacer una consulta.");
    let mailto = format::mailto_link(&data.contact, "Consulta desde la web");
    let kinds = [
        PropertyKind::Apartment,
        PropertyKind::House,
        PropertyKind::Ph,
    ]
    .map(|k| view! { <option value=k.as_str()>{k.label()}</option> });

    view! {
        <section class="hero">
            <PinMap pins=pins x_range=(56.0, 90.0) y_range=(14.0, 84.0) class="hero-map"/>
            <div class="container hero-inner">
                <form class="hero-card" method="get" action="/propiedades">
                    <h1>"Buscá dónde querés vivir."</h1>
                    <p class="muted lead">
                        {format!("{total} casas y departamentos en venta y alquiler. ")}
                        "Escribí un barrio o mirá el mapa."
                    </p>
                    <fieldset class="segmented segmented-wide">
                        <legend class="sr-only">"Operación"</legend>
                        <label><input type="radio" name="op" value="sale" checked/><span>"Comprar"</span></label>
                        <label><input type="radio" name="op" value="rent"/><span>"Alquilar"</span></label>
                    </fieldset>
                    <label class="field">
                        "Ubicación"
                        <span class="input-icon">
                            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true">
                                <path d="M12 21s-7-6.2-7-11.5a7 7 0 0 1 14 0C19 14.8 12 21 12 21z"></path>
                                <circle cx="12" cy="9.5" r="2.5"></circle>
                            </svg>
                            <input type="search" name="q" placeholder="Barrio, ciudad o dirección" autocomplete="off"/>
                        </span>
                    </label>
                    <div class="field-row">
                        <label class="field">
                            "Tipo"
                            <select name="tipo">
                                <option value="">"Todos"</option>
                                {kinds}
                            </select>
                        </label>
                        <label class="field">
                            "Ambientes"
                            <select name="amb">
                                <option value="">"Cualquiera"</option>
                                <option value="2">"2 o más"</option>
                                <option value="3">"3 o más"</option>
                                <option value="4">"4 o más"</option>
                            </select>
                        </label>
                    </div>
                    <button type="submit" class="btn btn-accent btn-lg">
                        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" aria-hidden="true">
                            <circle cx="11" cy="11" r="7"></circle>
                            <path d="M20 20l-4-4"></path>
                        </svg>
                        "Buscar propiedades"
                    </button>
                </form>
            </div>
        </section>

        <section class="container section">
            <div class="section-head">
                <div>
                    <h2>"Recién publicadas"</h2>
                    <p class="muted">"Lo último que sumamos, en venta y en alquiler."</p>
                </div>
                <a href="/propiedades" class="link-underline">"Ver todas en el mapa"</a>
            </div>
            <div class="tile-grid">{tiles}</div>
        </section>

        <section class="container section promo-grid">
            <div class="panel">
                <h2 class="h3">"Barrios con más oferta"</h2>
                <div class="link-list">{neighborhoods}</div>
            </div>
            <div class="panel panel-accent">
                <div class="stack-sm">
                    <h2 class="h3">"¿Ya alquilás con nosotros?"</h2>
                    <p>"Mirá tu contrato, pagá el alquiler con Mercado Pago y escribinos sin salir de tu cuenta."</p>
                </div>
                <a href="/cuenta" class="btn btn-on-accent">"Entrar a mi alquiler"</a>
            </div>
            <div class="panel">
                <h2 class="h3">"Hablá con una persona"</h2>
                <p class="muted">"Lunes a sábado de 9 a 19 h. Respondemos en menos de una hora."</p>
                <div class="btn-row">
                    {whatsapp.map(|href| view! { <a href=href class="btn btn-outline" target="_blank" rel="noopener">"WhatsApp"</a> })}
                    {mailto.map(|href| view! { <a href=href class="btn btn-outline">"Email"</a> })}
                </div>
            </div>
        </section>
    }
}
