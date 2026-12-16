use api_types::catalog::ListingPage;
use leptos::prelude::*;
use leptos_meta::{Meta, Title};
use leptos_router::hooks::use_params_map;

use crate::api::load_listing;
use crate::components::{Cover, ErrorNotice, OperationBadge, Pin, PinMap, Price};
use crate::format;
use crate::pages::NotFound;

#[component]
pub fn DetailPage() -> impl IntoView {
    let params = use_params_map();
    let slug = move || params.read().get("slug").unwrap_or_default();
    let page = Resource::new(slug, load_listing);

    view! {
        <Suspense fallback=|| view! { <div class="container loading">"Cargando…"</div> }>
            {move || Suspend::new(async move {
                match page.await {
                    Ok(Some(p)) => view! { <Detail page=p/> }.into_any(),
                    Ok(None) => view! { <NotFound/> }.into_any(),
                    Err(e) => view! { <div class="container"><ErrorNotice message=e.to_string()/></div> }.into_any(),
                }
            })}
        </Suspense>
    }
}

#[component]
fn Detail(page: ListingPage) -> impl IntoView {
    let ListingPage {
        detail,
        mep,
        contact,
    } = page;
    let card = detail.card.clone();
    let title = card.title.clone();
    let place = format::place(&card);
    let price_text = format::price(card.price, card.operation);
    let meta_description = format!("{price_text}. {}. {}", format::facts(&card), place);

    let mut costs = Vec::new();
    match card.expenses {
        Some(m) if m.cents > 0 => {
            costs.push(format!("Expensas {} por mes.", m.format_ar_rounded()))
        }
        _ => costs.push("Sin expensas.".to_string()),
    }

    let mut tiles: Vec<(String, &'static str)> = Vec::new();
    if let Some(r) = card.rooms {
        tiles.push((r.to_string(), if r == 1 { "Ambiente" } else { "Ambientes" }));
    }
    if let Some(b) = detail.bedrooms.filter(|b| *b > 0) {
        tiles.push((
            b.to_string(),
            if b == 1 { "Dormitorio" } else { "Dormitorios" },
        ));
    }
    if let Some(b) = card.bathrooms {
        tiles.push((b.to_string(), if b == 1 { "Baño" } else { "Baños" }));
    }
    if let Some(a) = card.area_m2 {
        tiles.push((format!("{a} m²"), "Superficie"));
    }
    if let Some(y) = detail.year_built {
        tiles.push((y.to_string(), "Año"));
    }
    let tiles = tiles
        .into_iter()
        .map(|(v, l)| view! { <div class="fact"><b>{v}</b><span>{l}</span></div> })
        .collect_view();

    let amenities = (!detail.amenities.is_empty()).then(|| {
        let chips = detail
            .amenities
            .iter()
            .map(|a| view! { <li class="tag">{a.clone()}</li> })
            .collect_view();
        view! {
            <section class="stack-md">
                <h2 class="h3">"Qué tiene"</h2>
                <ul class="tag-list">{chips}</ul>
            </section>
        }
    });

    let photos = detail.photo_urls.clone();
    let gallery = if photos.is_empty() {
        view! {
            <div class="gallery gallery-empty">
                <Cover url=None alt=title.clone()/>
                <span class="muted small">"Todavía no hay fotos de esta propiedad."</span>
            </div>
        }
        .into_any()
    } else {
        let count = photos.len();
        let cells = photos
            .into_iter()
            .take(5)
            .enumerate()
            .map(|(i, src)| {
                let alt = format!("{title}, foto {}", i + 1);
                view! { <img src=src alt=alt class=if i == 0 { "g-main" } else { "g-cell" } loading=if i == 0 { "eager" } else { "lazy" }/> }
            })
            .collect_view();
        view! {
            <div class="gallery">
                {cells}
                {(count > 5).then(|| view! { <span class="gallery-count">{format!("{count} fotos")}</span> })}
            </div>
        }
        .into_any()
    };

    let message = format!(
        "Hola, me interesa la propiedad \"{}\" ({}).",
        card.title, place
    );
    let whatsapp = format::whatsapp_link(&contact, &message);
    let visit = format::whatsapp_link(
        &contact,
        &format!(
            "Hola, quiero pedir una visita a \"{}\" ({}).",
            card.title, place
        ),
    );
    let mailto = format::mailto_link(&contact, &format!("Consulta: {}", card.title));
    // Barra fija al pie en celulares: precio y el contacto más directo.
    let cta = visit.clone().or_else(|| mailto.clone());
    let cta_price = format::price(card.price, card.operation);
    let no_contact = whatsapp.is_none() && mailto.is_none();
    let pin = vec![Pin::from_card(&card)];

    view! {
        <Title text=title.clone()/>
        <Meta name="description" content=meta_description.clone()/>
        <Meta property="og:title" content=format!("{price_text} · {title}")/>
        <Meta property="og:description" content=meta_description/>
        {detail.photo_urls.first().cloned().map(|src| view! { <Meta property="og:image" content=src/> })}

        <div class="container detail">
            <a href="/propiedades" class="back-link">"← Volver a los resultados"</a>
            {gallery}
            <div class="detail-grid">
                <div class="detail-main">
                    <div class="stack-sm">
                        <OperationBadge op=card.operation/>
                        <h1 class="sr-only">{title.clone()}</h1>
                        <Price card=card.clone() mep=mep large=true/>
                        <p class="detail-place">{place.clone()}</p>
                        <p class="muted">{costs.join(" ")}</p>
                    </div>
                    <div class="facts">{tiles}</div>
                    <section class="stack-md prose">
                        <h2 class="h3">{title.clone()}</h2>
                        <p>{detail.description.clone()}</p>
                    </section>
                    {amenities}
                    <section class="stack-md">
                        <h2 class="h3">"Ubicación"</h2>
                        <PinMap pins=pin class="map-detail"/>
                        {detail.transit_notes.clone().map(|t| view! { <p class="muted">{t}</p> })}
                    </section>
                </div>
                <aside class="contact-card" aria-label="Contacto">
                    <h2 class="h4">"¿Te interesa?"</h2>
                    <p class="muted">"Escribinos y coordinamos una visita, de lunes a sábado."</p>
                    {visit.map(|href| view! { <a href=href class="btn btn-accent btn-lg" target="_blank" rel="noopener">"Pedir una visita"</a> })}
                    <div class="btn-grid">
                        {whatsapp.map(|href| view! { <a href=href class="btn btn-outline" target="_blank" rel="noopener">"WhatsApp"</a> })}
                        {mailto.map(|href| view! { <a href=href class="btn btn-outline">"Email"</a> })}
                    </div>
                    {no_contact.then(|| view! { <p class="muted small">"Pronto vas a poder escribirnos desde acá."</p> })}
                </aside>
            </div>
        </div>
        {cta.map(|href| view! {
            <div class="mobile-cta">
                <strong>{cta_price}</strong>
                <a href=href class="btn btn-accent" target="_blank" rel="noopener">"Pedir una visita"</a>
            </div>
        })}
    }
}
