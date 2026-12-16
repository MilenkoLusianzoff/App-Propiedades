//! Textos que se repiten en la web: precios, superficies, antigüedad.

use api_types::catalog::{CatalogQuery, ListingCard, SiteContact};
use domain::{ArsPerUsd, Currency, Money, Operation, PropertyKind};

/// Precio en su moneda original: `US$ 185.000` o `$ 650.000/mes`.
pub fn price(money: Money, op: Operation) -> String {
    let base = money.format_ar();
    match op {
        Operation::Rent => format!("{base}/mes"),
        Operation::Sale => base,
    }
}

/// Conversión al dólar MEP en la otra moneda: `$ 222.000.000 al MEP`.
pub fn price_converted(money: Money, op: Operation, mep: Option<ArsPerUsd>) -> Option<String> {
    let mep = mep?;
    let other = match money.currency {
        Currency::Usd => Currency::Ars,
        Currency::Ars => Currency::Usd,
    };
    let converted = money.convert(other, mep).format_ar_rounded();
    Some(match op {
        Operation::Rent => format!("{converted}/mes al MEP"),
        Operation::Sale => format!("{converted} al MEP"),
    })
}

/// `3 ambientes, 2 baños, 78 m²`.
pub fn facts(card: &ListingCard) -> String {
    let mut parts = Vec::new();
    match card.rooms {
        Some(1) if card.kind == PropertyKind::Apartment => parts.push("Monoambiente".to_string()),
        Some(1) => parts.push("1 ambiente".to_string()),
        Some(n) => parts.push(format!("{n} ambientes")),
        None => parts.push(card.kind.label().to_string()),
    }
    match card.bathrooms {
        Some(1) => parts.push("1 baño".to_string()),
        Some(n) if n > 1 => parts.push(format!("{n} baños")),
        _ => {}
    }
    if let Some(m2) = card.area_m2 {
        parts.push(format!("{m2} m²"));
    }
    parts.join(", ")
}

/// `Gurruchaga 1840, 4.º B, Palermo Soho`.
pub fn place(card: &ListingCard) -> String {
    match &card.neighborhood {
        Some(n) => format!("{}, {n}", card.address),
        None => format!("{}, {}", card.address, card.city),
    }
}

/// `Expensas $ 95.000. Publicado hace 3 días.`
pub fn footnote(card: &ListingCard) -> String {
    let expenses = match card.expenses {
        Some(m) if m.cents > 0 => format!("Expensas {}.", m.format_ar_rounded()),
        _ => "Sin expensas.".to_string(),
    };
    let published = match card.days_published {
        Some(0) => " Publicado hoy.".to_string(),
        Some(1) => " Publicado ayer.".to_string(),
        Some(d) if d > 1 => format!(" Publicado hace {d} días."),
        _ => String::new(),
    };
    format!("{expenses}{published}")
}

/// Plural del tipo para títulos: "departamentos", "casas".
pub fn kind_plural(kind: Option<PropertyKind>) -> &'static str {
    match kind {
        None => "propiedades",
        Some(PropertyKind::Apartment) => "departamentos",
        Some(PropertyKind::House) => "casas",
        Some(PropertyKind::Ph) => "PH",
        Some(PropertyKind::Land) => "terrenos",
        Some(PropertyKind::Commercial) => "locales",
        Some(PropertyKind::Office) => "oficinas",
    }
}

/// Título de resultados: `12 departamentos en venta en Palermo`.
pub fn results_heading(total: i64, q: &CatalogQuery) -> String {
    let what = if total == 1 {
        match q.kind {
            None => "propiedad",
            Some(PropertyKind::Apartment) => "departamento",
            Some(PropertyKind::House) => "casa",
            Some(PropertyKind::Ph) => "PH",
            Some(PropertyKind::Land) => "terreno",
            Some(PropertyKind::Commercial) => "local",
            Some(PropertyKind::Office) => "oficina",
        }
    } else {
        kind_plural(q.kind)
    };
    let op = match q.operation {
        Some(Operation::Sale) => " en venta",
        Some(Operation::Rent) => " en alquiler",
        None => "",
    };
    let place = q
        .text
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(|t| format!(" en {t}"))
        .unwrap_or_default();
    format!(
        "{} {what}{op}{place}",
        domain::group_thousands(total.max(0) as u64)
    )
}

/// Link de WhatsApp con un mensaje ya escrito.
pub fn whatsapp_link(contact: &SiteContact, message: &str) -> Option<String> {
    let number: String = contact
        .whatsapp
        .as_deref()?
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    if number.is_empty() {
        return None;
    }
    Some(format!(
        "https://wa.me/{number}?text={}",
        url_encode(message)
    ))
}

pub fn mailto_link(contact: &SiteContact, subject: &str) -> Option<String> {
    let email = contact.email.as_deref().filter(|e| !e.is_empty())?;
    Some(format!("mailto:{email}?subject={}", url_encode(subject)))
}

/// Codificación de URL mínima (RFC 3986, caracteres no reservados intactos).
pub fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_both_ways() {
        let mep = Some(ArsPerUsd(120_000));
        let sale = Money::new(18_500_000, Currency::Usd);
        assert_eq!(price(sale, Operation::Sale), "US$ 185.000");
        assert_eq!(
            price_converted(sale, Operation::Sale, mep).unwrap(),
            "$ 222.000.000 al MEP"
        );
        let rent = Money::new(65_000_000, Currency::Ars);
        assert_eq!(price(rent, Operation::Rent), "$ 650.000/mes");
        assert_eq!(
            price_converted(rent, Operation::Rent, mep).unwrap(),
            "US$ 542/mes al MEP"
        );
        assert_eq!(price_converted(rent, Operation::Rent, None), None);
    }

    #[test]
    fn heading_reads_naturally() {
        let q = CatalogQuery {
            operation: Some(Operation::Sale),
            kind: Some(PropertyKind::Apartment),
            text: Some("Palermo".into()),
            ..Default::default()
        };
        assert_eq!(
            results_heading(12, &q),
            "12 departamentos en venta en Palermo"
        );
        assert_eq!(results_heading(1, &CatalogQuery::default()), "1 propiedad");
    }

    #[test]
    fn encodes_messages() {
        assert_eq!(url_encode("Hola, ¿sí?"), "Hola%2C%20%C2%BFs%C3%AD%3F");
    }
}
