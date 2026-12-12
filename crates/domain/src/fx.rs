//! Cotización del dólar y conversión entre monedas.
//!
//! La cotización se guarda como centavos de peso por 1 USD (1200,00 → 120000)
//! para no usar coma flotante. La conversión redondea al centavo más cercano.

use crate::{Currency, Money};
use serde::{Deserialize, Serialize};

/// Pesos por dólar, en centavos de peso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FxRate {
    pub ars_per_usd_cents: i64,
}

impl FxRate {
    pub const fn new(ars_per_usd_cents: i64) -> Self {
        Self { ars_per_usd_cents }
    }

    /// Convierte `money` a `to`. Si ya está en esa moneda, lo devuelve igual.
    pub fn convert(self, money: Money, to: Currency) -> Money {
        if money.currency == to {
            return money;
        }
        if self.ars_per_usd_cents <= 0 {
            // Sin cotización válida no se puede convertir.
            return Money::zero(to);
        }
        let cents = i128::from(money.cents);
        let rate = i128::from(self.ars_per_usd_cents);
        let converted = match to {
            // USD → ARS: centavos de USD × (centavos de ARS por USD) / 100.
            Currency::Ars => div_round(cents * rate, 100),
            // ARS → USD: centavos de ARS × 100 / (centavos de ARS por USD).
            Currency::Usd => div_round(cents * 100, rate),
        };
        Money::new(converted.clamp(i64::MIN.into(), i64::MAX.into()) as i64, to)
    }

    /// El mismo monto en la otra moneda (ARS ↔ USD).
    pub fn other(self, money: Money) -> Money {
        let to = match money.currency {
            Currency::Ars => Currency::Usd,
            Currency::Usd => Currency::Ars,
        };
        self.convert(money, to)
    }

    /// Suma montos de cualquier moneda expresados en `to`.
    pub fn total_in(self, to: Currency, amounts: &[Money]) -> Money {
        let cents = amounts
            .iter()
            .map(|m| self.convert(*m, to).cents)
            .fold(0i64, i64::saturating_add);
        Money::new(cents, to)
    }
}

/// División entera redondeando a la mitad hacia afuera de cero.
fn div_round(n: i128, d: i128) -> i128 {
    let q = n / d;
    let r = n % d;
    if r.abs() * 2 >= d.abs() {
        q + if (n < 0) ^ (d < 0) { -1 } else { 1 }
    } else {
        q
    }
}

#[cfg(test)]
// Montos en centavos: `450_00` se lee como 450,00.
#[allow(clippy::inconsistent_digit_grouping)]
mod tests {
    use super::*;

    const MEP: FxRate = FxRate::new(120_000);

    #[test]
    fn usd_to_ars() {
        let usd = Money::new(450_00, Currency::Usd);
        assert_eq!(
            MEP.convert(usd, Currency::Ars),
            Money::new(540_000_00, Currency::Ars)
        );
    }

    #[test]
    fn ars_to_usd_rounds() {
        let ars = Money::new(430_000_00, Currency::Ars);
        // 430000 / 1200 = 358,333… → USD 358,33
        assert_eq!(MEP.other(ars), Money::new(358_33, Currency::Usd));
    }

    #[test]
    fn same_currency_is_identity() {
        let ars = Money::new(1, Currency::Ars);
        assert_eq!(MEP.convert(ars, Currency::Ars), ars);
    }

    #[test]
    fn total_mixes_currencies() {
        let total = MEP.total_in(
            Currency::Ars,
            &[
                Money::new(100_00, Currency::Usd),
                Money::new(5_000_00, Currency::Ars),
            ],
        );
        assert_eq!(total, Money::new(125_000_00, Currency::Ars));
    }
}
