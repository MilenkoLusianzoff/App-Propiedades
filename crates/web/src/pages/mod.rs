mod detail;
mod home;
mod search;

pub use detail::DetailPage;
pub use home::HomePage;
pub use search::SearchPage;

use leptos::prelude::*;
use leptos_meta::Title;

/// Cuenta del cliente: favoritos, búsquedas guardadas y alquiler (próxima entrega).
#[component]
pub fn AccountPage() -> impl IntoView {
    view! {
        <Title text="Mi cuenta"/>
        <div class="container section narrow">
            <h1>"Tu cuenta, muy pronto"</h1>
            <p class="muted lead">
                "Vas a poder guardar favoritos y búsquedas, ver tu contrato de alquiler, pagar con Mercado Pago y escribirnos desde acá."
            </p>
            <a href="/propiedades" class="btn btn-accent">"Mientras tanto, ver propiedades"</a>
        </div>
    }
}

#[component]
pub fn NotFound() -> impl IntoView {
    #[cfg(feature = "ssr")]
    if let Some(resp) = use_context::<leptos_axum::ResponseOptions>() {
        resp.set_status(http::StatusCode::NOT_FOUND);
    }
    view! {
        <Title text="Página no encontrada"/>
        <div class="container section narrow">
            <h1>"No encontramos esa página"</h1>
            <p class="muted lead">"Puede que la propiedad ya no esté publicada."</p>
            <a href="/propiedades" class="btn btn-accent">"Ver propiedades disponibles"</a>
        </div>
    }
}
