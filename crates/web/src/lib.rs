//! Web pública. Cada página se renderiza en el servidor (HTML real para
//! buscadores y vistas previas de links) y después se hidrata en el navegador.

use leptos::prelude::*;
use leptos_meta::{MetaTags, Title, provide_meta_context};
use leptos_router::{
    StaticSegment,
    components::{Route, Router, Routes},
};

/// Documento HTML completo que envuelve a la app (solo se usa en el servidor).
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="es">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();

    view! {
        <Title text="Propiedades en venta y alquiler"/>
        <Router>
            <main>
                <Routes fallback=|| view! { <NotFound/> }>
                    <Route path=StaticSegment("") view=HomePage/>
                    <Route path=StaticSegment("propiedades") view=SearchPage/>
                </Routes>
            </main>
        </Router>
    }
}

#[component]
fn HomePage() -> impl IntoView {
    view! {
        <h1>"Encontrá tu próxima propiedad"</h1>
        <p>"Casas, departamentos y locales en venta y alquiler."</p>
        <a href="/propiedades">"Ver propiedades"</a>
    }
}

#[component]
fn SearchPage() -> impl IntoView {
    view! {
        <Title text="Buscar propiedades"/>
        <h1>"Propiedades"</h1>
        <p>"Acá van los filtros, el listado y el mapa."</p>
    }
}

#[component]
fn NotFound() -> impl IntoView {
    view! { <h1>"Página no encontrada"</h1> }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
