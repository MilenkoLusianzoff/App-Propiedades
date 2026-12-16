//! Server functions: corren en el servidor y el navegador las llama por HTTP
//! (bajo `/sf/...`) al navegar sin recargar la página.

use api_types::catalog::{CatalogPage, CatalogQuery, HomeData, ListingPage};
use leptos::prelude::*;

#[cfg(feature = "ssr")]
mod ctx {
    use api_types::catalog::SiteContact;
    use db::sqlx::PgPool;
    use leptos::prelude::*;

    pub fn pool() -> Result<PgPool, ServerFnError> {
        use_context::<PgPool>()
            .ok_or_else(|| ServerFnError::new("La base de datos no está configurada."))
    }

    pub fn contact() -> SiteContact {
        use_context::<SiteContact>().unwrap_or_default()
    }

    pub fn db_error(err: db::sqlx::Error) -> ServerFnError {
        tracing::error!(%err, "error de base de datos");
        ServerFnError::new("No pudimos cargar las propiedades. Probá de nuevo en un rato.")
    }
}

#[server(prefix = "/sf", endpoint = "inicio")]
pub async fn load_home() -> Result<HomeData, ServerFnError> {
    let pool = ctx::pool()?;
    let mep = db::catalog::mep_rate(&pool).await;
    let latest = db::catalog::latest(&pool, 8).await.map_err(ctx::db_error)?;
    let total_published = db::catalog::count_published(&pool)
        .await
        .map_err(ctx::db_error)?;
    let top_neighborhoods = db::catalog::top_neighborhoods(&pool, 5)
        .await
        .map_err(ctx::db_error)?;
    Ok(HomeData {
        latest,
        total_published,
        top_neighborhoods,
        mep,
        contact: ctx::contact(),
    })
}

#[server(prefix = "/sf", endpoint = "buscar")]
pub async fn search_listings(query: CatalogQuery) -> Result<CatalogPage, ServerFnError> {
    let pool = ctx::pool()?;
    let mep = db::catalog::mep_rate(&pool).await;
    let (items, total) = db::catalog::search(&pool, &query, mep)
        .await
        .map_err(ctx::db_error)?;
    Ok(CatalogPage { items, total, mep })
}

#[server(prefix = "/sf", endpoint = "propiedad")]
pub async fn load_listing(slug: String) -> Result<Option<ListingPage>, ServerFnError> {
    let pool = ctx::pool()?;
    let Some(detail) = db::catalog::detail(&pool, &slug)
        .await
        .map_err(ctx::db_error)?
    else {
        return Ok(None);
    };
    Ok(Some(ListingPage {
        detail,
        mep: db::catalog::mep_rate(&pool).await,
        contact: ctx::contact(),
    }))
}
