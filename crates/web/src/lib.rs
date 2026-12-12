//! Web pública. Cada página se renderiza en el servidor (HTML real para
//! buscadores y vistas previas de links) y después se hidrata en el navegador.

pub mod api;
mod components;
mod format;
mod pages;

use leptos::prelude::*;
use leptos_meta::{Link, MetaTags, Stylesheet, Title, provide_meta_context};
use leptos_router::{
    SsrMode, StaticSegment,
    components::{Route, Router, Routes},
    path,
};

use components::{Footer, Header};
use pages::{AccountPage, DetailPage, HomePage, NotFound, SearchPage};

/// Aplica el tema guardado (o el del sistema) antes de pintar, para que no
/// parpadee, y define el botón de cambio de tema. Funciona sin WASM.
const THEME_SCRIPT: &str = r#"(function(){try{var t=localStorage.getItem('tema');if(t!=='claro'&&t!=='oscuro'){t=window.matchMedia('(prefers-color-scheme: dark)').matches?'oscuro':'claro'}document.documentElement.dataset.tema=t}catch(e){}})();
function cambiarTema(){var d=document.documentElement,t=d.dataset.tema==='oscuro'?'claro':'oscuro';d.dataset.tema=t;try{localStorage.setItem('tema',t)}catch(e){}}"#;

/// Documento HTML completo que envuelve a la app (solo se usa en el servidor).
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="es-AR">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <meta name="color-scheme" content="light dark"/>
                <script inner_html=THEME_SCRIPT></script>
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
        <Stylesheet id="leptos" href="/pkg/app-propiedades.css"/>
        <Link rel="preconnect" href="https://fonts.googleapis.com"/>
        <Link rel="preconnect" href="https://fonts.gstatic.com" crossorigin="anonymous"/>
        <Link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Onest:wght@400;500;600;700;800&display=swap"/>
        <Title formatter=|text| format!("{text} · Umbral Propiedades")/>
        <Router>
            <a href="#contenido" class="skip-link">"Saltar al contenido"</a>
            <Header/>
            <main id="contenido">
                <Routes fallback=|| view! { <NotFound/> }>
                    <Route path=StaticSegment("") view=HomePage ssr=SsrMode::Async/>
                    <Route path=StaticSegment("propiedades") view=SearchPage ssr=SsrMode::Async/>
                    <Route path=path!("/propiedades/:slug") view=DetailPage ssr=SsrMode::Async/>
                    <Route path=StaticSegment("cuenta") view=AccountPage/>
                </Routes>
            </main>
            <Footer/>
        </Router>
    }
}

#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(App);
}
