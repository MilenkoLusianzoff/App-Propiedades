//! Consultas de la app de empleados: cartera, panel, fichas de contrato,
//! bandeja de mensajes y edición de propiedades.
//!
//! "Hoy" se calcula en hora de Argentina (UTC−3) y se pasa a cada consulta,
//! así el panel y los datos de ejemplo coinciden aunque el servidor corra en UTC.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use api_types::LatLng;
use api_types::admin::*;
use domain::{Currency, Money, Operation, PropertyKind, fx::FxRate};
use sqlx::{AssertSqlSafe, PgPool, Row, postgres::PgRow};
use time::{Date, Duration, Month, OffsetDateTime, UtcOffset};
use uuid::Uuid;

/// Fecha de hoy en Argentina.
pub fn today() -> Date {
    OffsetDateTime::now_utc()
        .to_offset(UtcOffset::from_hms(-3, 0, 0).expect("offset válido"))
        .date()
}

pub fn first_of_month(date: Date) -> Date {
    date.replace_day(1).expect("el día 1 siempre existe")
}

// ---------------------------------------------------------------------------
// Conversión de texto de la base a tipos de dominio.

fn currency(code: &str) -> Currency {
    match code {
        "USD" => Currency::Usd,
        _ => Currency::Ars,
    }
}

fn money(cents: i64, code: &str) -> Money {
    Money::new(cents, currency(code))
}

pub(crate) fn currency_code(c: Currency) -> &'static str {
    c.code()
}

fn property_kind(s: &str) -> PropertyKind {
    match s {
        "house" => PropertyKind::House,
        "ph" => PropertyKind::Ph,
        "land" => PropertyKind::Land,
        "commercial" => PropertyKind::Commercial,
        "office" => PropertyKind::Office,
        _ => PropertyKind::Apartment,
    }
}

pub(crate) fn property_kind_db(k: PropertyKind) -> &'static str {
    match k {
        PropertyKind::House => "house",
        PropertyKind::Apartment => "apartment",
        PropertyKind::Ph => "ph",
        PropertyKind::Land => "land",
        PropertyKind::Commercial => "commercial",
        PropertyKind::Office => "office",
    }
}

fn operation(s: &str) -> Operation {
    if s == "sale" {
        Operation::Sale
    } else {
        Operation::Rent
    }
}

fn operation_db(o: Operation) -> &'static str {
    match o {
        Operation::Sale => "sale",
        Operation::Rent => "rent",
    }
}

fn publish_status(s: &str) -> PublishStatus {
    match s {
        "published" => PublishStatus::Published,
        "reserved" => PublishStatus::Reserved,
        "closed" => PublishStatus::Closed,
        _ => PublishStatus::Draft,
    }
}

fn publish_status_db(s: PublishStatus) -> &'static str {
    match s {
        PublishStatus::Draft => "draft",
        PublishStatus::Published => "published",
        PublishStatus::Reserved => "reserved",
        PublishStatus::Closed => "closed",
    }
}

fn channel(s: &str) -> Channel {
    match s {
        "whatsapp" => Channel::Whatsapp,
        "email" => Channel::Email,
        _ => Channel::Web,
    }
}

fn channel_db(c: Channel) -> &'static str {
    match c {
        Channel::Web => "web",
        Channel::Whatsapp => "whatsapp",
        Channel::Email => "email",
    }
}

fn payment_status(s: &str) -> PaymentStatus {
    match s {
        "to_reconcile" => PaymentStatus::ToReconcile,
        "rejected" => PaymentStatus::Rejected,
        _ => PaymentStatus::Credited,
    }
}

/// Suma un monto a una lista con un total por moneda.
fn add_to(totals: &mut Vec<Money>, m: Money) {
    if m.cents == 0 {
        return;
    }
    match totals.iter_mut().find(|t| t.currency == m.currency) {
        Some(t) => t.cents = t.cents.saturating_add(m.cents),
        None => totals.push(m),
    }
}

/// Estado del lote según la deuda y el próximo vencimiento. Un pago informado
/// que falta conciliar no cuenta como mora: se muestra como "vence pronto".
pub fn lot_status(
    has_contract: bool,
    overdue_cents: i64,
    next_due: Option<Date>,
    has_pending_payment: bool,
    today: Date,
) -> LotStatus {
    if !has_contract {
        LotStatus::Available
    } else if overdue_cents > 0 {
        LotStatus::Overdue
    } else if has_pending_payment || next_due.is_some_and(|d| d <= today + Duration::days(7)) {
        LotStatus::DueSoon
    } else {
        LotStatus::Current
    }
}

// ---------------------------------------------------------------------------
// Cotización

pub async fn latest_fx(pool: &PgPool, kind: &str) -> Result<Option<FxQuote>> {
    let row = sqlx::query(
        "SELECT kind, ars_per_usd_cents, as_of, source FROM fx_rates
         WHERE kind = $1 ORDER BY as_of DESC LIMIT 1",
    )
    .bind(kind)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| FxQuote {
        kind: r.get("kind"),
        rate: FxRate::new(r.get("ars_per_usd_cents")),
        as_of: r.get("as_of"),
        source: r.get("source"),
    }))
}

pub async fn insert_fx(pool: &PgPool, kind: &str, rate: FxRate, source: &str) -> Result<()> {
    sqlx::query(
        "INSERT INTO fx_rates (kind, ars_per_usd_cents, as_of, source) VALUES ($1, $2, now(), $3)",
    )
    .bind(kind)
    .bind(rate.ars_per_usd_cents)
    .bind(source)
    .execute(pool)
    .await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Saldos de cargos: base de la cartera, el panel y las fichas.

/// Cargos con lo pagado (solo pagos acreditados) y si hay un pago a conciliar.
const CHARGE_BALANCES: &str = "
    SELECT c.id, c.contract_id, c.concept, c.period, c.due_on, c.amount_cents, c.currency::text AS currency,
           COALESCE(SUM(p.amount_cents) FILTER (WHERE p.status = 'credited'), 0)::BIGINT AS paid_cents,
           MAX(p.paid_at) FILTER (WHERE p.status = 'credited') AS paid_at,
           (ARRAY_AGG(p.provider ORDER BY p.paid_at DESC) FILTER (WHERE p.status = 'credited'))[1] AS provider,
           (ARRAY_AGG(p.receipt_number ORDER BY p.paid_at DESC) FILTER (WHERE p.status = 'credited'))[1] AS receipt_number,
           (ARRAY_AGG(p.id ORDER BY p.paid_at DESC) FILTER (WHERE p.status = 'to_reconcile'))[1] AS pending_payment_id
    FROM charges c
    LEFT JOIN payments p ON p.charge_id = c.id
    WHERE c.status <> 'cancelled'
    GROUP BY c.id";

#[derive(Debug, Clone)]
struct ChargeBal {
    id: Uuid,
    contract_id: Uuid,
    concept: String,
    period: Option<Date>,
    due_on: Date,
    amount: Money,
    paid: Money,
    paid_at: Option<OffsetDateTime>,
    provider: Option<String>,
    receipt_number: Option<String>,
    pending_payment_id: Option<Uuid>,
}

impl ChargeBal {
    fn from_row(r: &PgRow) -> Self {
        let cur: String = r.get("currency");
        Self {
            id: r.get("id"),
            contract_id: r.get("contract_id"),
            concept: r.get("concept"),
            period: r.get("period"),
            due_on: r.get("due_on"),
            amount: money(r.get("amount_cents"), &cur),
            paid: money(r.get("paid_cents"), &cur),
            paid_at: r.get("paid_at"),
            provider: r.get("provider"),
            receipt_number: r.get("receipt_number"),
            pending_payment_id: r.get("pending_payment_id"),
        }
    }

    fn remaining(&self) -> i64 {
        (self.amount.cents - self.paid.cents).max(0)
    }

    fn is_paid(&self) -> bool {
        self.remaining() == 0
    }

    /// Mes al que corresponde el cargo (el período o, si falta, el vencimiento).
    fn month(&self) -> Date {
        first_of_month(self.period.unwrap_or(self.due_on))
    }

    fn state(&self, today: Date) -> ChargeState {
        if self.is_paid() {
            ChargeState::Paid
        } else if self.pending_payment_id.is_some() {
            ChargeState::ToReconcile
        } else if self.due_on < today {
            ChargeState::Overdue
        } else {
            ChargeState::Pending
        }
    }

    fn month_state(&self, today: Date) -> MonthState {
        if self.is_paid() {
            let late = self.paid_at.is_some_and(|at| {
                at.to_offset(UtcOffset::from_hms(-3, 0, 0).expect("offset"))
                    .date()
                    > self.due_on
            });
            if late {
                MonthState::PaidLate
            } else {
                MonthState::Paid
            }
        } else if self.due_on < today {
            MonthState::Overdue
        } else if self.due_on == today {
            MonthState::DueToday
        } else {
            MonthState::Pending
        }
    }
}

/// Severidad para combinar varios contratos en un mismo mes.
fn month_rank(s: MonthState) -> u8 {
    match s {
        MonthState::None => 0,
        MonthState::Paid => 1,
        MonthState::Pending => 2,
        MonthState::PaidLate => 3,
        MonthState::DueToday => 4,
        MonthState::Overdue => 5,
    }
}

fn month_cells(charges: &[ChargeBal], months: &[Date], today: Date) -> Vec<MonthCell> {
    months
        .iter()
        .map(|&month| {
            let state = charges
                .iter()
                .filter(|c| c.month() == month && c.concept.starts_with("Alquiler"))
                .map(|c| c.month_state(today))
                .max_by_key(|s| month_rank(*s))
                .unwrap_or(MonthState::None);
            MonthCell { month, state }
        })
        .collect()
}

fn add_months(date: Date, n: i32) -> Date {
    let total = date.year() * 12 + (date.month() as i32 - 1) + n;
    let year = total.div_euclid(12);
    let month = Month::try_from((total.rem_euclid(12) + 1) as u8).expect("mes válido");
    let day = date.day().min(time::util::days_in_month(month, year));
    Date::from_calendar_date(year, month, day).expect("fecha válida")
}

// ---------------------------------------------------------------------------
// Cartera

pub async fn portfolio(pool: &PgPool) -> Result<Vec<PortfolioLot>> {
    let today = today();
    let rows = sqlx::query(PORTFOLIO_SQL)
        .bind(today)
        .fetch_all(pool)
        .await
        .context("consulta de cartera")?;
    Ok(rows.iter().map(|r| portfolio_row(r, today)).collect())
}

const PORTFOLIO_SQL: &str = "
    WITH bal AS (
        SELECT c.id, c.contract_id, c.due_on, c.amount_cents,
               COALESCE(SUM(p.amount_cents) FILTER (WHERE p.status = 'credited'), 0) AS paid,
               COALESCE(BOOL_OR(p.status = 'to_reconcile'), false) AS pending
        FROM charges c LEFT JOIN payments p ON p.charge_id = c.id
        WHERE c.status <> 'cancelled'
        GROUP BY c.id
    ), agg AS (
        SELECT contract_id,
               SUM(GREATEST(amount_cents - paid, 0)) FILTER (WHERE due_on < $1 AND NOT pending)::BIGINT AS overdue,
               COUNT(*) FILTER (WHERE due_on < $1 AND amount_cents > paid AND NOT pending) AS overdue_n,
               MIN(due_on) FILTER (WHERE due_on >= $1 AND amount_cents > paid) AS next_due,
               BOOL_OR(pending AND amount_cents > paid) AS has_pending
        FROM bal GROUP BY contract_id
    ), lastpay AS (
        SELECT DISTINCT ON (ch.contract_id) ch.contract_id, py.paid_at, py.amount_cents, py.currency::text AS currency
        FROM payments py JOIN charges ch ON ch.id = py.charge_id
        WHERE py.status = 'credited'
        ORDER BY ch.contract_id, py.paid_at DESC
    )
    SELECT p.id, p.slug, p.title, p.lot_code, p.address, p.unit, p.neighborhood,
           p.kind::text AS kind, p.operation::text AS operation, p.status::text AS status,
           p.price_cents, p.currency::text AS currency, p.rooms, p.area_m2,
           ST_Y(p.location::geometry) AS lat, ST_X(p.location::geometry) AS lng,
           k.id AS contract_id, k.code, k.customer_id, u.full_name AS tenant_name,
           k.amount_cents AS rent_cents, k.currency::text AS rent_currency, k.ends_on,
           lp.paid_at AS last_paid_at, lp.amount_cents AS last_paid_cents, lp.currency AS last_paid_currency,
           COALESCE(a.overdue, 0)::BIGINT AS overdue, COALESCE(a.overdue_n, 0)::BIGINT AS overdue_n, a.next_due,
           COALESCE(a.has_pending, false) AS has_pending
    FROM properties p
    LEFT JOIN contracts k ON k.property_id = p.id AND k.status = 'active' AND k.kind = 'rent'
    LEFT JOIN users u ON u.id = k.customer_id
    LEFT JOIN agg a ON a.contract_id = k.id
    LEFT JOIN lastpay lp ON lp.contract_id = k.id
    ORDER BY p.lot_code NULLS LAST, p.address, p.unit";

fn portfolio_row(r: &PgRow, today: Date) -> PortfolioLot {
    let contract_id: Option<Uuid> = r.get("contract_id");
    let overdue: i64 = r.get("overdue");
    let next_due: Option<Date> = r.get("next_due");
    let contract = contract_id.map(|contract_id| {
        let rent_cur: String = r.get("rent_currency");
        let last_cur: Option<String> = r.get("last_paid_currency");
        let last_cents: Option<i64> = r.get("last_paid_cents");
        LotContract {
            contract_id,
            code: r
                .get::<Option<String>, _>("code")
                .unwrap_or_else(|| contract_id.to_string()[..8].to_uppercase()),
            tenant_id: r.get("customer_id"),
            tenant_name: r.get("tenant_name"),
            rent: money(r.get("rent_cents"), &rent_cur),
            last_payment_at: r.get("last_paid_at"),
            last_payment: last_cents.zip(last_cur).map(|(c, cur)| money(c, &cur)),
            overdue_debt: money(overdue, &rent_cur),
            overdue_charges: r.get("overdue_n"),
            next_due_on: next_due,
            ends_on: r.get("ends_on"),
        }
    });
    let cur: String = r.get("currency");
    PortfolioLot {
        property_id: r.get("id"),
        slug: r.get("slug"),
        title: r.get("title"),
        lot_code: r.get("lot_code"),
        address: r.get("address"),
        unit: r.get("unit"),
        neighborhood: r.get("neighborhood"),
        kind: property_kind(r.get("kind")),
        operation: operation(r.get("operation")),
        publish_status: publish_status(r.get("status")),
        price: money(r.get("price_cents"), &cur),
        rooms: r.get("rooms"),
        area_m2: r.get("area_m2"),
        location: LatLng {
            lat: r.get("lat"),
            lng: r.get("lng"),
        },
        status: lot_status(
            contract.is_some(),
            overdue,
            next_due,
            r.get("has_pending"),
            today,
        ),
        contract,
    }
}

// ---------------------------------------------------------------------------
// Panel

pub async fn dashboard(pool: &PgPool) -> Result<Dashboard> {
    let today = today();
    let month = first_of_month(today);
    let next_month = add_months(month, 1);

    let charges: Vec<ChargeBal> = sqlx::query(charge_balances_active())
        .fetch_all(pool)
        .await
        .context("saldos de cargos")?
        .iter()
        .map(ChargeBal::from_row)
        .collect();

    let mut expected = Vec::new();
    let mut collected = Vec::new();
    let mut overdue_this_month = Vec::new();
    let mut overdue_total = Vec::new();
    let mut paid_contracts = BTreeMap::<Uuid, bool>::new();
    let mut due_week = std::collections::BTreeSet::new();
    let mut overdue_contracts = std::collections::BTreeSet::new();

    for c in &charges {
        let in_month = c.due_on >= month && c.due_on < next_month;
        if in_month {
            add_to(&mut expected, c.amount);
            add_to(
                &mut collected,
                Money::new(c.paid.cents.min(c.amount.cents), c.amount.currency),
            );
            if c.due_on < today && c.pending_payment_id.is_none() {
                add_to(
                    &mut overdue_this_month,
                    Money::new(c.remaining(), c.amount.currency),
                );
            }
            let entry = paid_contracts.entry(c.contract_id).or_insert(true);
            *entry &= c.is_paid();
        }
        if c.due_on < today && !c.is_paid() && c.pending_payment_id.is_none() {
            add_to(
                &mut overdue_total,
                Money::new(c.remaining(), c.amount.currency),
            );
            overdue_contracts.insert(c.contract_id);
        }
        if !c.is_paid() && c.due_on >= today && c.due_on <= today + Duration::days(7) {
            due_week.insert(c.contract_id);
        }
    }

    let contracts_active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM contracts WHERE status = 'active' AND kind = 'rent'",
    )
    .fetch_one(pool)
    .await?;

    let open_conversations: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM conversations c
         WHERE NOT c.closed AND NOT (SELECT from_staff FROM messages m
             WHERE m.conversation_id = c.id ORDER BY created_at DESC LIMIT 1)",
    )
    .fetch_one(pool)
    .await?;

    let todo = todo_items(pool, today).await?;
    let recent_payments = payments(pool, None, 8).await?;

    Ok(Dashboard {
        month,
        fx: latest_fx(pool, "MEP").await?,
        expected,
        collected,
        overdue_this_month,
        overdue_total,
        contracts_active,
        contracts_paid: paid_contracts.values().filter(|p| **p).count() as i64,
        contracts_due_week: due_week.len() as i64,
        contracts_overdue: overdue_contracts.len() as i64,
        open_conversations,
        todo,
        recent_payments,
    })
}

/// `CHARGE_BALANCES` solo de contratos vigentes.
fn charge_balances_active() -> AssertSqlSafe<String> {
    AssertSqlSafe(format!(
        "SELECT b.* FROM ({CHARGE_BALANCES}) b
         JOIN contracts k ON k.id = b.contract_id AND k.status = 'active'"
    ))
}

fn ago(at: OffsetDateTime) -> String {
    let mins = (OffsetDateTime::now_utc() - at).whole_minutes().max(0);
    match mins {
        0..=1 => "recién".into(),
        2..=59 => format!("hace {mins} min"),
        60..=1439 => format!("hace {} h", mins / 60),
        1440..=2879 => "ayer".into(),
        _ => format!("hace {} días", mins / 1440),
    }
}

async fn todo_items(pool: &PgPool, today: Date) -> Result<Vec<TodoItem>> {
    let mut items = Vec::new();

    // Contratos en mora, los de más cuotas adeudadas primero.
    let lots = portfolio(pool).await?;
    let mut overdue: Vec<_> = lots
        .iter()
        .filter_map(|l| l.contract.as_ref().map(|c| (l, c)))
        .filter(|(_, c)| c.overdue_charges > 0)
        .collect();
    overdue.sort_by_key(|(_, c)| std::cmp::Reverse((c.overdue_charges, c.overdue_debt.cents)));
    for (lot, c) in overdue.iter().take(2) {
        let months = if c.overdue_charges == 1 {
            "1 cuota".to_string()
        } else {
            format!("{} cuotas", c.overdue_charges)
        };
        items.push(TodoItem {
            kind: TodoKind::Overdue,
            title: format!("{} debe {months}", lot.full_address()),
            detail: c.tenant_name.clone(),
            amount: Some(c.overdue_debt),
            target: TodoTarget::Contract(c.contract_id),
        });
    }

    // Clientes esperando respuesta.
    for conv in conversations(pool)
        .await?
        .into_iter()
        .filter(|c| c.awaiting_reply && !c.closed)
        .take(2)
    {
        items.push(TodoItem {
            kind: TodoKind::AwaitingReply,
            title: format!("{} espera respuesta", conv.customer_name),
            detail: format!("{}, {}", conv.channel.label(), ago(conv.last_at)),
            amount: None,
            target: TodoTarget::Conversation(conv.conversation_id),
        });
    }

    // Transferencias sin conciliar.
    for p in payments(pool, None, 50)
        .await?
        .into_iter()
        .filter(|p| p.status == PaymentStatus::ToReconcile)
        .take(2)
    {
        items.push(TodoItem {
            kind: TodoKind::Reconcile,
            title: "Transferencia sin conciliar".into(),
            detail: format!("{}, {}", p.tenant_name, p.property_label),
            amount: Some(p.amount),
            target: TodoTarget::Contract(p.contract_id),
        });
    }

    // Contratos que terminan en los próximos 60 días.
    let mut ending: Vec<_> = lots
        .iter()
        .filter_map(|l| l.contract.as_ref().map(|c| (l, c)))
        .filter(|(_, c)| {
            c.ends_on
                .is_some_and(|e| e >= today && e <= today + Duration::days(60))
        })
        .collect();
    ending.sort_by_key(|(_, c)| c.ends_on);
    for (lot, c) in ending.iter().take(2) {
        let end = c.ends_on.expect("filtrado arriba");
        items.push(TodoItem {
            kind: TodoKind::ContractEnding,
            title: format!(
                "Contrato de {} vence el {:02}/{:02}",
                lot.full_address(),
                end.day(),
                end.month() as u8
            ),
            detail: format!("{}, hay que renovar o publicar", c.tenant_name),
            amount: None,
            target: TodoTarget::Contract(c.contract_id),
        });
    }

    Ok(items)
}

/// Últimos pagos; si se pasa un contrato, solo los de ese contrato.
pub async fn payments(
    pool: &PgPool,
    contract: Option<Uuid>,
    limit: i64,
) -> Result<Vec<PaymentRow>> {
    let rows = sqlx::query(
        "SELECT py.id, ch.contract_id, py.paid_at, u.full_name, p.address, p.unit, ch.concept,
                py.provider, py.amount_cents, py.currency::text AS currency, py.status::text AS status,
                py.receipt_number
         FROM payments py
         JOIN charges ch ON ch.id = py.charge_id
         JOIN contracts k ON k.id = ch.contract_id
         JOIN users u ON u.id = k.customer_id
         JOIN properties p ON p.id = k.property_id
         WHERE ($1::uuid IS NULL OR k.id = $1)
         ORDER BY py.paid_at DESC
         LIMIT $2",
    )
    .bind(contract)
    .bind(limit)
    .fetch_all(pool)
    .await
    .context("consulta de pagos")?;
    Ok(rows
        .iter()
        .map(|r| {
            let address: String = r.get("address");
            let unit: Option<String> = r.get("unit");
            let cur: String = r.get("currency");
            PaymentRow {
                payment_id: r.get("id"),
                contract_id: r.get("contract_id"),
                paid_at: r.get("paid_at"),
                tenant_name: r.get("full_name"),
                property_label: match unit {
                    Some(u) => format!("{address}, {u}"),
                    None => address,
                },
                concept: r.get("concept"),
                provider: r.get("provider"),
                amount: money(r.get("amount_cents"), &cur),
                status: payment_status(r.get("status")),
                receipt_number: r.get("receipt_number"),
            }
        })
        .collect())
}

// ---------------------------------------------------------------------------
// Ficha de contrato

pub async fn contract_detail(pool: &PgPool, id: Uuid) -> Result<Option<ContractDetail>> {
    let today = today();
    let Some(r) = sqlx::query(
        "SELECT k.id, k.code, k.property_id, p.address, p.unit, p.neighborhood,
                k.customer_id, u.full_name, u.email, u.phone, k.guarantee, k.owner_name,
                k.starts_on, k.ends_on, k.amount_cents, k.currency::text AS currency,
                k.adjustment_index, k.adjustment_months, k.due_day, k.expenses_by_tenant
         FROM contracts k
         JOIN properties p ON p.id = k.property_id
         JOIN users u ON u.id = k.customer_id
         WHERE k.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };

    let tenant_id: Uuid = r.get("customer_id");
    let cur: String = r.get("currency");
    let rent = money(r.get("amount_cents"), &cur);
    let starts_on: Date = r.get("starts_on");
    let ends_on: Option<Date> = r.get("ends_on");
    let adjustment_months: Option<i16> = r.get("adjustment_months");
    let adjustment_index: Option<String> = r.get("adjustment_index");

    // Cargos de todos los contratos del inquilino (para la vista por inquilino).
    let tenant_charges: Vec<ChargeBal> = sqlx::query(AssertSqlSafe(format!(
        "SELECT b.* FROM ({CHARGE_BALANCES}) b JOIN contracts k ON k.id = b.contract_id
         WHERE k.customer_id = $1 ORDER BY b.due_on"
    )))
    .bind(tenant_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(ChargeBal::from_row)
    .collect();
    let charges: Vec<ChargeBal> = tenant_charges
        .iter()
        .filter(|c| c.contract_id == id)
        .cloned()
        .collect();

    let year = today.year();
    let months: Vec<Date> = (1..=12u8)
        .map(|m| {
            Date::from_calendar_date(year, Month::try_from(m).expect("mes"), 1).expect("fecha")
        })
        .collect();

    let mut movements: Vec<Movement> = charges
        .iter()
        .filter(|c| c.due_on <= today + Duration::days(31))
        .map(|c| Movement {
            charge_id: c.id,
            due_on: c.due_on,
            concept: c.concept.clone(),
            amount: c.amount,
            paid: c.paid,
            state: c.state(today),
            paid_at: c.paid_at,
            provider: c.provider.clone(),
            receipt_number: c.receipt_number.clone(),
            pending_payment_id: c.pending_payment_id,
        })
        .collect();
    movements.sort_by_key(|m| std::cmp::Reverse(m.due_on));

    let overdue_cents = charges
        .iter()
        .filter(|c| c.due_on < today && c.pending_payment_id.is_none())
        .map(ChargeBal::remaining)
        .sum();

    let mut upcoming = Vec::new();
    if let (Some(step), Some(index)) = (adjustment_months, &adjustment_index)
        && step > 0
    {
        let mut next = starts_on;
        while next <= today {
            next = add_months(next, step.into());
        }
        if ends_on.is_none_or(|e| next < e) {
            upcoming.push(UpcomingEvent {
                date: next,
                label: format!("Ajuste por {index}"),
            });
        }
    }
    if let Some(next_charge) = charges.iter().find(|c| c.due_on > today && !c.is_paid()) {
        upcoming.push(UpcomingEvent {
            date: next_charge.due_on,
            label: format!("Vence {}", next_charge.concept.to_lowercase()),
        });
    }
    if let Some(end) = ends_on.filter(|e| *e >= today) {
        upcoming.push(UpcomingEvent {
            date: end,
            label: "Fin del contrato".into(),
        });
    }
    upcoming.sort_by_key(|e| e.date);

    let notes = sqlx::query(
        "SELECT u.full_name, n.body, n.created_at FROM contract_notes n
         LEFT JOIN users u ON u.id = n.author_id
         WHERE n.contract_id = $1 ORDER BY n.created_at DESC LIMIT 20",
    )
    .bind(id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|n| ContractNote {
        author: n.get("full_name"),
        body: n.get("body"),
        created_at: n.get("created_at"),
    })
    .collect();

    Ok(Some(ContractDetail {
        contract_id: id,
        code: r
            .get::<Option<String>, _>("code")
            .unwrap_or_else(|| id.to_string()[..8].to_uppercase()),
        property_id: r.get("property_id"),
        address: r.get("address"),
        unit: r.get("unit"),
        neighborhood: r.get("neighborhood"),
        tenant_id,
        tenant_name: r.get("full_name"),
        tenant_email: r.get("email"),
        tenant_phone: r.get("phone"),
        guarantee: r.get("guarantee"),
        owner_name: r.get("owner_name"),
        starts_on,
        ends_on,
        rent,
        adjustment_index,
        adjustment_months,
        due_day: r.get("due_day"),
        expenses_by_tenant: r.get("expenses_by_tenant"),
        year,
        months: month_cells(&charges, &months, today),
        tenant_months: month_cells(&tenant_charges, &months, today),
        movements,
        overdue_debt: Money::new(overdue_cents, rent.currency),
        upcoming,
        notes,
    }))
}

pub async fn add_contract_note(pool: &PgPool, contract: Uuid, body: &str) -> Result<()> {
    let body = body.trim();
    if body.is_empty() {
        bail!("la nota está vacía");
    }
    sqlx::query("INSERT INTO contract_notes (id, contract_id, body) VALUES ($1, $2, $3)")
        .bind(Uuid::new_v4())
        .bind(contract)
        .bind(body)
        .execute(pool)
        .await?;
    Ok(())
}

/// Marca un pago a conciliar como acreditado. Devuelve `false` si no existía
/// o ya no estaba pendiente.
pub async fn reconcile_payment(pool: &PgPool, payment: Uuid) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let charge: Option<Uuid> = sqlx::query_scalar(
        "UPDATE payments SET status = 'credited'
         WHERE id = $1 AND status = 'to_reconcile' RETURNING charge_id",
    )
    .bind(payment)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(charge) = charge else {
        return Ok(false);
    };
    sqlx::query(
        "UPDATE charges c SET status = 'paid'
         WHERE c.id = $1 AND c.amount_cents <= (SELECT COALESCE(SUM(amount_cents), 0)
             FROM payments WHERE charge_id = c.id AND status = 'credited')",
    )
    .bind(charge)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Bandeja

pub async fn conversations(pool: &PgPool) -> Result<Vec<ConversationSummary>> {
    let rows = sqlx::query(
        "SELECT c.id, u.full_name, c.topic, c.closed, m.channel::text AS channel, m.body,
                m.created_at, m.from_staff
         FROM conversations c
         JOIN users u ON u.id = c.customer_id
         JOIN LATERAL (SELECT channel, body, created_at, from_staff FROM messages
                       WHERE conversation_id = c.id ORDER BY created_at DESC LIMIT 1) m ON true
         ORDER BY c.closed, m.created_at DESC",
    )
    .fetch_all(pool)
    .await
    .context("consulta de conversaciones")?;
    Ok(rows.iter().map(conversation_summary).collect())
}

fn conversation_summary(r: &PgRow) -> ConversationSummary {
    let from_staff: bool = r.get("from_staff");
    ConversationSummary {
        conversation_id: r.get("id"),
        customer_name: r.get("full_name"),
        channel: channel(r.get("channel")),
        topic: r.get("topic"),
        preview: r.get("body"),
        last_at: r.get("created_at"),
        awaiting_reply: !from_staff,
        closed: r.get("closed"),
    }
}

pub async fn conversation_detail(pool: &PgPool, id: Uuid) -> Result<Option<ConversationDetail>> {
    let today = today();
    let Some(r) = sqlx::query(
        "SELECT c.id, u.full_name, c.topic, c.closed, m.channel::text AS channel, m.body,
                m.created_at, m.from_staff, c.customer_id, u.email, u.phone, c.property_id
         FROM conversations c
         JOIN users u ON u.id = c.customer_id
         JOIN LATERAL (SELECT channel, body, created_at, from_staff FROM messages
                       WHERE conversation_id = c.id ORDER BY created_at DESC LIMIT 1) m ON true
         WHERE c.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let summary = conversation_summary(&r);
    let customer_id: Uuid = r.get("customer_id");
    let property_id: Option<Uuid> = r.get("property_id");

    let messages = sqlx::query(
        "SELECT m.id, m.from_staff, u.full_name, m.channel::text AS channel, m.body, m.created_at
         FROM messages m LEFT JOIN users u ON u.id = m.author_id
         WHERE m.conversation_id = $1 ORDER BY m.created_at",
    )
    .bind(id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|m| {
        let from_staff: bool = m.get("from_staff");
        Message {
            id: m.get("id"),
            from_staff,
            author: if from_staff { m.get("full_name") } else { None },
            channel: channel(m.get("channel")),
            body: m.get("body"),
            created_at: m.get("created_at"),
        }
    })
    .collect();

    // Contexto: contrato vigente del cliente o la propiedad consultada.
    let lots = portfolio(pool).await?;
    let rented = lots.iter().find(|l| {
        l.contract
            .as_ref()
            .is_some_and(|c| c.tenant_id == customer_id)
    });
    let context = if let Some(lot) = rented {
        let c = lot.contract.as_ref().expect("filtrado arriba");
        let first = add_months(first_of_month(today), -5);
        let months: Vec<Date> = (0..6).map(|i| add_months(first, i)).collect();
        let charges: Vec<ChargeBal> = sqlx::query(AssertSqlSafe(format!(
            "SELECT * FROM ({CHARGE_BALANCES}) b WHERE b.contract_id = $1"
        )))
        .bind(c.contract_id)
        .fetch_all(pool)
        .await?
        .iter()
        .map(ChargeBal::from_row)
        .collect();
        CustomerContext {
            contract_id: Some(c.contract_id),
            relation: "Alquila".into(),
            property_label: Some(lot.full_address()),
            status: Some(lot.status),
            overdue_debt: Some(c.overdue_debt),
            last_months: month_cells(&charges, &months, today),
        }
    } else {
        let consulted = property_id.and_then(|p| lots.iter().find(|l| l.property_id == p));
        CustomerContext {
            contract_id: None,
            relation: if consulted.is_some() {
                "Consulta por".into()
            } else {
                "Sin contrato".into()
            },
            property_label: consulted.map(|l| l.full_address()),
            status: None,
            overdue_debt: None,
            last_months: Vec::new(),
        }
    };

    Ok(Some(ConversationDetail {
        summary,
        customer_id,
        customer_email: r.get("email"),
        customer_phone: r.get("phone"),
        property_id,
        messages,
        context,
    }))
}

/// Guarda la respuesta de un empleado por el mismo canal del último mensaje.
/// El envío real por WhatsApp o Gmail lo hace el worker (pendiente).
pub async fn add_staff_message(
    pool: &PgPool,
    conversation: Uuid,
    body: &str,
) -> Result<Option<Message>> {
    let body = body.trim();
    if body.is_empty() {
        bail!("el mensaje está vacío");
    }
    let Some(last_channel) = sqlx::query_scalar::<_, String>(
        "SELECT channel::text FROM messages WHERE conversation_id = $1
         ORDER BY created_at DESC LIMIT 1",
    )
    .bind(conversation)
    .fetch_optional(pool)
    .await?
    else {
        return Ok(None);
    };
    let id = Uuid::new_v4();
    let created_at: OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO messages (id, conversation_id, channel, from_staff, body)
         VALUES ($1, $2, $3::message_channel, true, $4) RETURNING created_at",
    )
    .bind(id)
    .bind(conversation)
    .bind(&last_channel)
    .bind(body)
    .fetch_one(pool)
    .await?;
    sqlx::query("UPDATE conversations SET updated_at = now() WHERE id = $1")
        .bind(conversation)
        .execute(pool)
        .await?;
    let ch = channel(&last_channel);
    debug_assert_eq!(channel_db(ch), last_channel);
    Ok(Some(Message {
        id,
        from_staff: true,
        author: None,
        channel: ch,
        body: body.to_string(),
        created_at,
    }))
}

pub async fn set_conversation_closed(pool: &PgPool, id: Uuid, closed: bool) -> Result<bool> {
    let done =
        sqlx::query("UPDATE conversations SET closed = $2, updated_at = now() WHERE id = $1")
            .bind(id)
            .bind(closed)
            .execute(pool)
            .await?;
    Ok(done.rows_affected() > 0)
}

// ---------------------------------------------------------------------------
// Editor web

pub async fn property_detail(pool: &PgPool, id: Uuid) -> Result<Option<PropertyDetail>> {
    let row = sqlx::query(
        "SELECT id, slug, address, unit, neighborhood, city, title, description,
                operation::text AS operation, kind::text AS kind, status::text AS status,
                price_cents, currency::text AS currency, rooms, area_m2, featured, updated_at
         FROM properties WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|r| {
        let cur: String = r.get("currency");
        PropertyDetail {
            property_id: r.get("id"),
            slug: r.get("slug"),
            address: r.get("address"),
            unit: r.get("unit"),
            neighborhood: r.get("neighborhood"),
            city: r.get("city"),
            edit: PropertyEdit {
                title: r.get("title"),
                description: r.get("description"),
                operation: operation(r.get("operation")),
                kind: property_kind(r.get("kind")),
                status: publish_status(r.get("status")),
                price: money(r.get("price_cents"), &cur),
                rooms: r.get("rooms"),
                area_m2: r.get("area_m2"),
                featured: r.get("featured"),
            },
            updated_at: r.get("updated_at"),
        }
    }))
}

pub async fn update_property(pool: &PgPool, id: Uuid, edit: &PropertyEdit) -> Result<bool> {
    if edit.title.trim().is_empty() {
        bail!("el título no puede quedar vacío");
    }
    if edit.price.cents < 0 {
        bail!("el precio no puede ser negativo");
    }
    let done = sqlx::query(
        "UPDATE properties SET title = $2, description = $3, operation = $4::operation_kind,
                kind = $5::property_kind, status = $6::publish_status, price_cents = $7,
                currency = $8::currency_code, rooms = $9, area_m2 = $10, featured = $11,
                updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(edit.title.trim())
    .bind(&edit.description)
    .bind(operation_db(edit.operation))
    .bind(property_kind_db(edit.kind))
    .bind(publish_status_db(edit.status))
    .bind(edit.price.cents)
    .bind(currency_code(edit.price.currency))
    .bind(edit.rooms)
    .bind(edit.area_m2)
    .bind(edit.featured)
    .execute(pool)
    .await?;
    Ok(done.rows_affected() > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u8, d: u8) -> Date {
        Date::from_calendar_date(y, Month::try_from(m).unwrap(), d).unwrap()
    }

    #[test]
    fn add_months_clamps_day() {
        assert_eq!(add_months(date(2026, 1, 31), 1), date(2026, 2, 28));
        assert_eq!(add_months(date(2026, 12, 10), 1), date(2027, 1, 10));
        assert_eq!(add_months(date(2026, 1, 10), -1), date(2025, 12, 10));
    }

    #[test]
    fn lot_status_rules() {
        let today = date(2026, 12, 12);
        assert_eq!(
            lot_status(false, 0, None, false, today),
            LotStatus::Available
        );
        assert_eq!(lot_status(true, 1, None, false, today), LotStatus::Overdue);
        assert_eq!(
            lot_status(true, 0, Some(date(2026, 12, 15)), false, today),
            LotStatus::DueSoon
        );
        assert_eq!(
            lot_status(true, 0, Some(date(2027, 1, 10)), false, today),
            LotStatus::Current
        );
        assert_eq!(lot_status(true, 0, None, true, today), LotStatus::DueSoon);
    }
}
