//! Tipos de dominio compartidos por el servidor, la web y la app de empleados.
//! Este crate no hace E/S: solo tipos y reglas puras, fáciles de testear.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Moneda de un monto. Los montos nunca se guardan como `float`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Currency {
    Ars,
    Usd,
}

impl Currency {
    pub fn code(self) -> &'static str {
        match self {
            Currency::Ars => "ARS",
            Currency::Usd => "USD",
        }
    }
}

/// Monto en centavos más su moneda.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Money {
    pub cents: i64,
    pub currency: Currency,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum MoneyError {
    #[error("no se pueden operar montos en {0} y {1}")]
    CurrencyMismatch(&'static str, &'static str),
    #[error("desbordamiento al operar montos")]
    Overflow,
}

impl Money {
    pub const fn new(cents: i64, currency: Currency) -> Self {
        Self { cents, currency }
    }

    pub const fn zero(currency: Currency) -> Self {
        Self { cents: 0, currency }
    }

    pub fn checked_add(self, other: Money) -> Result<Money, MoneyError> {
        self.same_currency(other)?;
        self.cents
            .checked_add(other.cents)
            .map(|cents| Money::new(cents, self.currency))
            .ok_or(MoneyError::Overflow)
    }

    pub fn checked_sub(self, other: Money) -> Result<Money, MoneyError> {
        self.same_currency(other)?;
        self.cents
            .checked_sub(other.cents)
            .map(|cents| Money::new(cents, self.currency))
            .ok_or(MoneyError::Overflow)
    }

    fn same_currency(self, other: Money) -> Result<(), MoneyError> {
        if self.currency == other.currency {
            Ok(())
        } else {
            Err(MoneyError::CurrencyMismatch(
                self.currency.code(),
                other.currency.code(),
            ))
        }
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sign = if self.cents < 0 { "-" } else { "" };
        let abs = self.cents.unsigned_abs();
        write!(
            f,
            "{sign}{} {}.{:02}",
            self.currency.code(),
            abs / 100,
            abs % 100
        )
    }
}

/// Cotización del dólar: cuántos centavos de peso vale 1 US$.
/// Ej.: dólar MEP a $ 1.200 → `ArsPerUsd(120_000)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ArsPerUsd(pub i64);

impl Money {
    /// Convierte a la otra moneda con la cotización dada (redondeo al centavo).
    pub fn convert(self, to: Currency, rate: ArsPerUsd) -> Money {
        if self.currency == to || rate.0 <= 0 {
            return self;
        }
        let cents = self.cents as i128;
        let rate = rate.0 as i128;
        let converted = match to {
            // US$ → $: centavos de dólar × (centavos de peso por dólar) / 100
            Currency::Ars => div_round(cents * rate, 100),
            // $ → US$: centavos de peso × 100 / (centavos de peso por dólar)
            Currency::Usd => div_round(cents * 100, rate),
        };
        Money::new(
            converted.clamp(i64::MIN as i128, i64::MAX as i128) as i64,
            to,
        )
    }

    /// Formato argentino para mostrar: `US$ 185.000`, `$ 1.234,50`.
    /// Los centavos se muestran solo si no son cero.
    pub fn format_ar(self) -> String {
        self.format_inner(false)
    }

    /// Igual que [`Money::format_ar`] pero redondeado a la unidad.
    pub fn format_ar_rounded(self) -> String {
        self.format_inner(true)
    }

    fn format_inner(self, round: bool) -> String {
        let symbol = match self.currency {
            Currency::Ars => "$",
            Currency::Usd => "US$",
        };
        let sign = if self.cents < 0 { "-" } else { "" };
        let abs = self.cents.unsigned_abs();
        let (units, cents) = if round {
            ((abs + 50) / 100, 0)
        } else {
            (abs / 100, abs % 100)
        };
        let units = group_thousands(units);
        if cents == 0 {
            format!("{sign}{symbol} {units}")
        } else {
            format!("{sign}{symbol} {units},{cents:02}")
        }
    }
}

fn div_round(n: i128, d: i128) -> i128 {
    let q = n / d;
    let r = n % d;
    if r.abs() * 2 >= d.abs() {
        q + n.signum() * d.signum()
    } else {
        q
    }
}

/// `1234567` → `"1.234.567"`.
pub fn group_thousands(n: u64) -> String {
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

/// Venta o alquiler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Sale,
    Rent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropertyKind {
    House,
    Apartment,
    Ph,
    Land,
    Commercial,
    Office,
}

impl Operation {
    /// Valor en la base y en la URL (`sale`, `rent`).
    pub fn as_str(self) -> &'static str {
        match self {
            Operation::Sale => "sale",
            Operation::Rent => "rent",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "sale" => Some(Operation::Sale),
            "rent" => Some(Operation::Rent),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Operation::Sale => "Venta",
            Operation::Rent => "Alquiler",
        }
    }
}

impl PropertyKind {
    pub const ALL: [PropertyKind; 6] = [
        PropertyKind::Apartment,
        PropertyKind::House,
        PropertyKind::Ph,
        PropertyKind::Land,
        PropertyKind::Commercial,
        PropertyKind::Office,
    ];

    /// Valor en la base y en la URL.
    pub fn as_str(self) -> &'static str {
        match self {
            PropertyKind::House => "house",
            PropertyKind::Apartment => "apartment",
            PropertyKind::Ph => "ph",
            PropertyKind::Land => "land",
            PropertyKind::Commercial => "commercial",
            PropertyKind::Office => "office",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            PropertyKind::House => "Casa",
            PropertyKind::Apartment => "Departamento",
            PropertyKind::Ph => "PH",
            PropertyKind::Land => "Terreno",
            PropertyKind::Commercial => "Local",
            PropertyKind::Office => "Oficina",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Client,
    Agent,
    Admin,
}

impl Role {
    pub fn is_staff(self) -> bool {
        matches!(self, Role::Agent | Role::Admin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeStatus {
    Pending,
    Paid,
    Overdue,
    Cancelled,
}

/// Un cargo (cuota, expensa) con lo que ya se le aplicó en pagos.
#[derive(Debug, Clone, Copy)]
pub struct ChargeBalance {
    pub amount: Money,
    pub paid: Money,
    pub overdue: bool,
}

/// Deuda vencida: suma de (monto - pagado) de los cargos vencidos.
pub fn overdue_debt(currency: Currency, charges: &[ChargeBalance]) -> Result<Money, MoneyError> {
    charges
        .iter()
        .filter(|c| c.overdue)
        .try_fold(Money::zero(currency), |acc, c| {
            let remaining = c.amount.checked_sub(c.paid)?;
            if remaining.cents > 0 {
                acc.checked_add(remaining)
            } else {
                Ok(acc)
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ars(cents: i64) -> Money {
        Money::new(cents, Currency::Ars)
    }

    #[test]
    fn money_display() {
        assert_eq!(ars(123_456).to_string(), "ARS 1234.56");
        assert_eq!(ars(-5).to_string(), "-ARS 0.05");
    }

    #[test]
    fn money_format_ar() {
        assert_eq!(
            Money::new(18_500_000, Currency::Usd).format_ar(),
            "US$ 185.000"
        );
        assert_eq!(ars(123_450).format_ar(), "$ 1.234,50");
        assert_eq!(ars(65_000_000).format_ar(), "$ 650.000");
        assert_eq!(ars(99).format_ar_rounded(), "$ 1");
        assert_eq!(group_thousands(999), "999");
        assert_eq!(group_thousands(1_000), "1.000");
    }

    #[test]
    fn money_convert_with_mep() {
        let mep = ArsPerUsd(120_000); // $ 1.200
        let usd = Money::new(18_500_000, Currency::Usd);
        assert_eq!(usd.convert(Currency::Ars, mep), ars(22_200_000_000));
        assert_eq!(
            ars(65_000_000).convert(Currency::Usd, mep),
            Money::new(54_167, Currency::Usd)
        );
        assert_eq!(usd.convert(Currency::Usd, mep), usd);
    }

    #[test]
    fn money_rejects_mixed_currencies() {
        let usd = Money::new(100, Currency::Usd);
        assert!(ars(100).checked_add(usd).is_err());
    }

    #[test]
    fn overdue_debt_counts_only_unpaid_overdue() {
        let charges = [
            ChargeBalance {
                amount: ars(10_000),
                paid: ars(4_000),
                overdue: true,
            },
            ChargeBalance {
                amount: ars(10_000),
                paid: ars(10_000),
                overdue: true,
            },
            ChargeBalance {
                amount: ars(10_000),
                paid: ars(0),
                overdue: false,
            },
            ChargeBalance {
                amount: ars(5_000),
                paid: ars(6_000),
                overdue: true,
            },
        ];
        assert_eq!(overdue_debt(Currency::Ars, &charges).unwrap(), ars(6_000));
    }
}
