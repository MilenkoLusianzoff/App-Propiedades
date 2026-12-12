//! Tipos de dominio compartidos por el servidor, la web y la app de empleados.
//! Este crate no hace E/S: solo tipos y reglas puras, fáciles de testear.

pub mod fx;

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
