//! Formatos en castellano rioplatense: montos, fechas y horas.

use domain::{Currency, Money, fx::FxRate};
use time::{Date, OffsetDateTime, UtcOffset, Weekday};

/// Hora de Argentina (UTC−3, sin horario de verano).
pub fn ar(at: OffsetDateTime) -> OffsetDateTime {
    at.to_offset(UtcOffset::from_hms(-3, 0, 0).expect("offset válido"))
}

pub fn today() -> Date {
    ar(OffsetDateTime::now_utc()).date()
}

fn thousands(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// "$ 1.234.567" o "USD 1.234", redondeado a la unidad.
pub fn money(m: Money) -> String {
    let units = (m.cents.unsigned_abs() + 50) / 100;
    let sign = if m.cents < 0 && units > 0 { "-" } else { "" };
    match m.currency {
        Currency::Ars => format!("{sign}$ {}", thousands(units)),
        Currency::Usd => format!("{sign}USD {}", thousands(units)),
    }
}

/// El mismo monto en la otra moneda, si hay cotización.
pub fn converted(m: Money, fx: Option<FxRate>) -> Option<String> {
    fx.map(|fx| money(fx.other(m)))
}

/// Suma montos de distintas monedas en pesos.
pub fn total_ars(amounts: &[Money], fx: Option<FxRate>) -> Money {
    match fx {
        Some(fx) => fx.total_in(Currency::Ars, amounts),
        None => Money::new(
            amounts
                .iter()
                .filter(|m| m.currency == Currency::Ars)
                .map(|m| m.cents)
                .sum(),
            Currency::Ars,
        ),
    }
}

pub const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

pub const MONTHS_SHORT: [&str; 12] = [
    "Ene", "Feb", "Mar", "Abr", "May", "Jun", "Jul", "Ago", "Sep", "Oct", "Nov", "Dic",
];

pub fn month_name(d: Date) -> &'static str {
    MONTHS[d.month() as usize - 1]
}

pub fn month_short(d: Date) -> &'static str {
    MONTHS_SHORT[d.month() as usize - 1]
}

fn weekday(d: Weekday) -> &'static str {
    match d {
        Weekday::Monday => "Lunes",
        Weekday::Tuesday => "Martes",
        Weekday::Wednesday => "Miércoles",
        Weekday::Thursday => "Jueves",
        Weekday::Friday => "Viernes",
        Weekday::Saturday => "Sábado",
        Weekday::Sunday => "Domingo",
    }
}

/// "Sábado 12 de diciembre"
pub fn long_date(d: Date) -> String {
    format!("{} {} de {}", weekday(d.weekday()), d.day(), month_name(d))
}

/// "12/12/2026"
pub fn date(d: Date) -> String {
    format!("{:02}/{:02}/{}", d.day(), d.month() as u8, d.year())
}

/// "12/12"
pub fn day_month(d: Date) -> String {
    format!("{:02}/{:02}", d.day(), d.month() as u8)
}

/// "12/12 10:42"
pub fn date_time(at: OffsetDateTime) -> String {
    let at = ar(at);
    format!(
        "{} {:02}:{:02}",
        day_month(at.date()),
        at.hour(),
        at.minute()
    )
}

/// "14:52", "Ayer" o "Jue", como en la bandeja.
pub fn short_when(at: OffsetDateTime) -> String {
    let at = ar(at);
    let today = today();
    if at.date() == today {
        format!("{:02}:{:02}", at.hour(), at.minute())
    } else if at.date().next_day() == Some(today) {
        "Ayer".into()
    } else if (today - at.date()).whole_days() < 7 {
        weekday(at.weekday()).chars().take(3).collect()
    } else {
        day_month(at.date())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn money_formats() {
        assert_eq!(
            money(Money::new(1_842_000_000, Currency::Ars)),
            "$ 18.420.000"
        );
        assert_eq!(money(Money::new(1_535_000, Currency::Usd)), "USD 15.350");
        assert_eq!(money(Money::new(99, Currency::Ars)), "$ 1");
        assert_eq!(money(Money::new(0, Currency::Ars)), "$ 0");
    }

    #[test]
    fn weekday_abbreviation_handles_accents() {
        // "Miércoles" tiene una tilde en el tercer byte.
        let wed: String = weekday(Weekday::Wednesday).chars().take(3).collect();
        assert_eq!(wed, "Mié");
    }

    #[test]
    fn converted_uses_rate() {
        let fx = Some(FxRate::new(120_000));
        assert_eq!(
            converted(Money::new(43_000_000, Currency::Ars), fx).as_deref(),
            Some("USD 358")
        );
    }
}
