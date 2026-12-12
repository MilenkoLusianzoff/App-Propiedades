//! Consultas del catálogo público (solo propiedades publicadas).

use api_types::LatLng;
use api_types::catalog::{CatalogQuery, CatalogSort, ListingCard, ListingDetail};
use domain::{ArsPerUsd, Currency, Money, Operation, PropertyKind};
use sqlx::{AssertSqlSafe, PgPool};

// Las consultas con `format!` solo interpolan constantes de este archivo
// (`CARD_COLUMNS`, `PAGE_SIZE`); todo dato del usuario va como parámetro.

/// Máximo de resultados por búsqueda (la paginación viene después).
pub const PAGE_SIZE: i64 = 60;

const CARD_COLUMNS: &str = r#"
    p.slug, p.title, p.operation::text AS operation, p.kind::text AS kind,
    p.price_cents, p.currency::text AS currency, p.rooms, p.bathrooms, p.area_m2,
    p.address, p.neighborhood, p.city,
    ST_Y(p.location::geometry) AS lat, ST_X(p.location::geometry) AS lng,
    p.expenses_cents,
    (SELECT m.storage_key FROM property_media m
      WHERE m.property_id = p.id ORDER BY m.position LIMIT 1) AS cover_key,
    (current_date - p.published_at::date) AS days_published
"#;

#[derive(sqlx::FromRow)]
struct CardRow {
    slug: String,
    title: String,
    operation: String,
    kind: String,
    price_cents: i64,
    currency: String,
    rooms: Option<i16>,
    bathrooms: Option<i16>,
    area_m2: Option<i32>,
    address: String,
    neighborhood: Option<String>,
    city: String,
    lat: f64,
    lng: f64,
    expenses_cents: Option<i64>,
    cover_key: Option<String>,
    days_published: Option<i32>,
}

fn currency(code: &str) -> Currency {
    if code == "USD" {
        Currency::Usd
    } else {
        Currency::Ars
    }
}

impl From<CardRow> for ListingCard {
    fn from(r: CardRow) -> Self {
        ListingCard {
            slug: r.slug,
            title: r.title,
            operation: Operation::parse(&r.operation).unwrap_or(Operation::Sale),
            kind: PropertyKind::parse(&r.kind).unwrap_or(PropertyKind::Apartment),
            price: Money::new(r.price_cents, currency(&r.currency)),
            rooms: r.rooms,
            bathrooms: r.bathrooms,
            area_m2: r.area_m2,
            address: r.address,
            neighborhood: r.neighborhood,
            city: r.city,
            location: LatLng {
                lat: r.lat,
                lng: r.lng,
            },
            expenses: r.expenses_cents.map(|c| Money::new(c, Currency::Ars)),
            // Las fotos viven en R2/S3; la URL pública se arma cuando exista el bucket.
            cover_url: r.cover_key.map(media_url),
            days_published: r.days_published,
        }
    }
}

/// URL pública de una foto a partir de su clave en el almacenamiento.
fn media_url(key: String) -> String {
    match std::env::var("MEDIA_BASE_URL") {
        Ok(base) if !base.is_empty() => format!("{}/{}", base.trim_end_matches('/'), key),
        _ => key,
    }
}

/// Búsqueda con filtros. Devuelve la página de resultados y el total.
///
/// Con cotización MEP, el precio máximo y el orden por precio comparan
/// propiedades en dólares y en pesos; sin cotización solo filtra las que
/// están en la misma moneda del filtro.
pub async fn search(
    pool: &PgPool,
    q: &CatalogQuery,
    mep: Option<ArsPerUsd>,
) -> sqlx::Result<(Vec<ListingCard>, i64)> {
    let text = q
        .text
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_owned);
    let max_cents = q.max_price.map(|units| units.saturating_mul(100));
    let max_currency = q.max_price_currency.unwrap_or(Currency::Usd).code();
    let sort = match q.sort {
        CatalogSort::Newest => "newest",
        CatalogSort::PriceAsc => "price_asc",
        CatalogSort::PriceDesc => "price_desc",
    };

    let sql = format!(
        r#"
        WITH filtered AS (
            SELECT {CARD_COLUMNS},
                   p.published_at,
                   CASE WHEN p.currency = 'USD' THEN p.price_cents
                        ELSE p.price_cents * 100 / COALESCE($7, 100) END AS usd_cents,
                   CASE WHEN p.currency::text = $6 THEN p.price_cents
                        WHEN $7::bigint IS NULL THEN NULL
                        WHEN $6 = 'USD' THEN p.price_cents * 100 / $7
                        ELSE p.price_cents * $7 / 100 END AS price_in_filter_currency
            FROM properties p
            WHERE p.status = 'published'
              AND ($1::text IS NULL OR p.operation::text = $1)
              AND ($2::text IS NULL OR p.kind::text = $2)
              AND ($3::smallint IS NULL OR p.rooms >= $3)
              AND ($4::text IS NULL
                   OR p.search @@ websearch_to_tsquery('spanish', $4)
                   OR unaccent(p.address || ' ' || coalesce(p.neighborhood, '') || ' ' || p.city)
                      ILIKE unaccent('%' || $4 || '%'))
        )
        SELECT *, count(*) OVER () AS total
        FROM filtered
        WHERE $5::bigint IS NULL OR price_in_filter_currency <= $5
        ORDER BY
            CASE WHEN $8 = 'price_asc' THEN usd_cents END ASC,
            CASE WHEN $8 = 'price_desc' THEN usd_cents END DESC,
            published_at DESC NULLS LAST, slug
        LIMIT {PAGE_SIZE}
        "#
    );

    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(flatten)]
        card: CardRow,
        total: i64,
    }

    let rows: Vec<Row> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(q.operation.map(Operation::as_str))
        .bind(q.kind.map(PropertyKind::as_str))
        .bind(q.min_rooms)
        .bind(text)
        .bind(max_cents)
        .bind(max_currency)
        .bind(mep.map(|r| r.0))
        .bind(sort)
        .fetch_all(pool)
        .await?;

    let total = rows.first().map_or(0, |r| r.total);
    Ok((rows.into_iter().map(|r| r.card.into()).collect(), total))
}

/// Últimas publicadas, para el inicio.
pub async fn latest(pool: &PgPool, limit: i64) -> sqlx::Result<Vec<ListingCard>> {
    let sql = format!(
        "SELECT {CARD_COLUMNS} FROM properties p WHERE p.status = 'published' \
         ORDER BY p.published_at DESC NULLS LAST, p.slug LIMIT $1"
    );
    let rows: Vec<CardRow> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(limit)
        .fetch_all(pool)
        .await?;
    Ok(rows.into_iter().map(Into::into).collect())
}

pub async fn count_published(pool: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM properties WHERE status = 'published'")
        .fetch_one(pool)
        .await
}

/// Barrios con más propiedades publicadas.
pub async fn top_neighborhoods(pool: &PgPool, limit: i64) -> sqlx::Result<Vec<(String, i64)>> {
    sqlx::query_as(
        "SELECT neighborhood, count(*) FROM properties \
         WHERE status = 'published' AND neighborhood IS NOT NULL \
         GROUP BY neighborhood ORDER BY count(*) DESC, neighborhood LIMIT $1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await
}

/// Ficha de una propiedad publicada por su slug.
pub async fn detail(pool: &PgPool, slug: &str) -> sqlx::Result<Option<ListingDetail>> {
    #[derive(sqlx::FromRow)]
    struct Row {
        #[sqlx(flatten)]
        card: CardRow,
        id: uuid::Uuid,
        description: String,
        bedrooms: Option<i16>,
        year_built: Option<i16>,
        amenities: Vec<String>,
        transit_notes: Option<String>,
    }

    let sql = format!(
        "SELECT {CARD_COLUMNS}, p.id, p.description, p.bedrooms, p.year_built, \
                p.amenities, p.transit_notes \
         FROM properties p WHERE p.slug = $1 AND p.status = 'published'"
    );
    let Some(row): Option<Row> = sqlx::query_as(AssertSqlSafe(sql))
        .bind(slug)
        .fetch_optional(pool)
        .await?
    else {
        return Ok(None);
    };

    let photo_keys: Vec<String> = sqlx::query_scalar(
        "SELECT storage_key FROM property_media WHERE property_id = $1 ORDER BY position",
    )
    .bind(row.id)
    .fetch_all(pool)
    .await?;

    Ok(Some(ListingDetail {
        card: row.card.into(),
        description: row.description,
        bedrooms: row.bedrooms,
        year_built: row.year_built,
        amenities: row.amenities,
        transit_notes: row.transit_notes,
        photo_urls: photo_keys.into_iter().map(media_url).collect(),
    }))
}

/// Dólar MEP vigente. Lee la tabla `fx_rates` que carga la app de empleados;
/// si todavía no existe o está vacía, usa la variable `DOLAR_MEP` (en pesos,
/// p. ej. `1200` o `1200,50`). Sin ninguna de las dos, no hay conversión.
pub async fn mep_rate(pool: &PgPool) -> Option<ArsPerUsd> {
    let from_db: Result<Option<i64>, _> = sqlx::query_scalar(
        "SELECT ars_per_usd_cents FROM fx_rates WHERE kind = 'MEP' ORDER BY as_of DESC LIMIT 1",
    )
    .fetch_optional(pool)
    .await;
    match from_db {
        Ok(Some(cents)) if cents > 0 => Some(ArsPerUsd(cents)),
        _ => mep_from_env(),
    }
}

fn mep_from_env() -> Option<ArsPerUsd> {
    let raw = std::env::var("DOLAR_MEP").ok()?;
    parse_pesos(&raw).filter(|c| *c > 0).map(ArsPerUsd)
}

/// `"1200"` → 120000, `"1200,5"` → 120050, `"1.200,50"` → 120050.
fn parse_pesos(raw: &str) -> Option<i64> {
    let raw = raw.trim().replace('.', "");
    let (units, cents) = match raw.split_once(',') {
        Some((u, c)) => (u, c),
        None => (raw.as_str(), "0"),
    };
    let units: i64 = units.parse().ok()?;
    let cents: i64 = format!("{cents:0<2}").get(..2)?.parse().ok()?;
    Some(units * 100 + cents)
}

#[cfg(test)]
mod tests {
    use super::parse_pesos;

    #[test]
    fn parses_peso_amounts() {
        assert_eq!(parse_pesos("1200"), Some(120_000));
        assert_eq!(parse_pesos("1200,5"), Some(120_050));
        assert_eq!(parse_pesos("1.200,50"), Some(120_050));
        assert_eq!(parse_pesos("abc"), None);
    }
}
