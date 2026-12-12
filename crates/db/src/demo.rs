//! Datos de ejemplo para la app de empleados: una cartera alquilada de 48
//! lotes en Palermo y Villa Crespo, con inquilinos, contratos, cuotas, pagos,
//! conversaciones y la cotización del dólar MEP.
//!
//! Todo se genera relativo a la fecha de hoy, así el panel siempre muestra
//! cuotas por vencer, pagos recientes y alguna mora. Las personas, teléfonos y
//! correos son inventados; las direcciones son calles reales con numeración y
//! coordenadas aproximadas.
//!
//! Se carga con `SEED_DEMO=1` al arrancar el servidor y no hace nada si ya se
//! cargó antes. Nunca usar en producción.

// Montos en centavos: `1_200_00` se lee como 1.200,00.
#![allow(clippy::inconsistent_digit_grouping)]

use anyhow::{Context, Result};
use domain::fx::FxRate;
use sqlx::{PgPool, Postgres, Transaction};
use time::{Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset};
use uuid::Uuid;

use crate::admin::{first_of_month, today};

const MARKER_EMAIL: &str = "lucia.mendez@inmobiliaria.example";

/// Dólar MEP de ejemplo: $ 1.200 por USD.
pub const DEMO_MEP: FxRate = FxRate::new(1_200_00);

struct Street {
    address: &'static str,
    neighborhood: &'static str,
    lat: f64,
    lng: f64,
}

const STREETS: [Street; 12] = [
    Street {
        address: "Gorriti 4521",
        neighborhood: "Palermo Soho",
        lat: -34.5916,
        lng: -58.4262,
    },
    Street {
        address: "Serrano 1290",
        neighborhood: "Villa Crespo",
        lat: -34.5949,
        lng: -58.4341,
    },
    Street {
        address: "Thames 1820",
        neighborhood: "Palermo Soho",
        lat: -34.5878,
        lng: -58.4283,
    },
    Street {
        address: "Darwin 1154",
        neighborhood: "Villa Crespo",
        lat: -34.5930,
        lng: -58.4410,
    },
    Street {
        address: "Soler 3980",
        neighborhood: "Palermo",
        lat: -34.5894,
        lng: -58.4189,
    },
    Street {
        address: "Av. Córdoba 5302",
        neighborhood: "Palermo",
        lat: -34.5907,
        lng: -58.4362,
    },
    Street {
        address: "Honduras 4410",
        neighborhood: "Palermo Soho",
        lat: -34.5938,
        lng: -58.4224,
    },
    Street {
        address: "Malabia 2033",
        neighborhood: "Palermo Soho",
        lat: -34.5866,
        lng: -58.4252,
    },
    Street {
        address: "Guatemala 5120",
        neighborhood: "Palermo Hollywood",
        lat: -34.5838,
        lng: -58.4322,
    },
    Street {
        address: "Uriarte 1675",
        neighborhood: "Palermo Soho",
        lat: -34.5857,
        lng: -58.4290,
    },
    Street {
        address: "Armenia 1940",
        neighborhood: "Palermo Soho",
        lat: -34.5881,
        lng: -58.4238,
    },
    Street {
        address: "Charcas 4870",
        neighborhood: "Palermo",
        lat: -34.5797,
        lng: -58.4293,
    },
];

const FIRST: [&str; 16] = [
    "Martina",
    "Joaquín",
    "Bruno",
    "Carla",
    "Lucas",
    "Ana",
    "Sofía",
    "Tomás",
    "Diego",
    "Paula",
    "Valentina",
    "Federico",
    "Camila",
    "Nicolás",
    "Julieta",
    "Santiago",
];
const LAST: [&str; 16] = [
    "Ferreyra", "Ríos", "Sosa", "Núñez", "Peralta", "Cabral", "Ledesma", "Aguirre", "Molina",
    "Gómez", "Acosta", "Benítez", "Vera", "Ojeda", "Castro", "Herrera",
];
/// Nombres de los casos fijos (panel y bandeja): no se reusan para otros inquilinos.
const RESERVED_NAMES: [&str; 7] = [
    "Martina Ferreyra",
    "Joaquín Ríos",
    "Bruno Sosa",
    "Carla Núñez",
    "Diego Molina",
    "Paula Gómez",
    "Lucas Peralta",
];
const OWNERS: [&str; 6] = [
    "Raúl Benítez",
    "Graciela Paz",
    "Héctor Ibarra",
    "Inés Montero",
    "Familia Rossi",
    "Marta Quiroga",
];
const MONTHS_ES: [&str; 12] = [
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

/// Cómo paga cada inquilino en los datos de ejemplo.
#[derive(Clone, Copy, PartialEq)]
enum Profile {
    /// Paga antes del vencimiento, incluso las cuotas de los próximos 7 días.
    OnTime,
    /// Paga lo vencido; la próxima cuota vence en `n` días (0 = hoy).
    DueIn(i64),
    /// Debe las últimas `n` cuotas vencidas.
    Owes(usize),
    /// Paga, pero algunos meses tarde.
    Late,
    /// Pagó la última cuota por transferencia y falta conciliarla.
    Reconcile,
}

/// Generador pseudoaleatorio fijo: los mismos datos en cada carga.
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

fn add_months(date: Date, n: i32) -> Date {
    let total = date.year() * 12 + (date.month() as i32 - 1) + n;
    let year = total.div_euclid(12);
    let month = Month::try_from((total.rem_euclid(12) + 1) as u8).expect("mes válido");
    let day = date.day().min(time::util::days_in_month(month, year));
    Date::from_calendar_date(year, month, day).expect("fecha válida")
}

fn at(date: Date, hour: u8, minute: u8) -> OffsetDateTime {
    PrimitiveDateTime::new(date, Time::from_hms(hour, minute, 0).expect("hora válida"))
        .assume_offset(UtcOffset::from_hms(-3, 0, 0).expect("offset válido"))
}

/// Carga los datos de ejemplo si todavía no están.
pub async fn seed(pool: &PgPool) -> Result<()> {
    let already: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
        .bind(MARKER_EMAIL)
        .fetch_one(pool)
        .await?;
    if already {
        tracing::info!("datos de ejemplo ya cargados");
        return Ok(());
    }

    let mut tx = pool.begin().await?;
    insert_all(&mut tx)
        .await
        .context("carga de datos de ejemplo")?;
    tx.commit().await?;
    tracing::info!("datos de ejemplo cargados");
    Ok(())
}

async fn user(
    tx: &mut Transaction<'_, Postgres>,
    name: &str,
    email: &str,
    phone: Option<&str>,
    role: &str,
) -> Result<Uuid> {
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO users (id, email, full_name, phone, role) VALUES ($1, $2, $3, $4, $5::user_role)",
    )
    .bind(id)
    .bind(email)
    .bind(name)
    .bind(phone)
    .bind(role)
    .execute(&mut **tx)
    .await?;
    Ok(id)
}

fn slugify(text: &str) -> String {
    let mut out = String::new();
    for ch in text.to_lowercase().chars() {
        let ch = match ch {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            c => c,
        };
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_matches('-').to_string()
}

async fn insert_all(tx: &mut Transaction<'_, Postgres>) -> Result<()> {
    let today = today();
    let now = OffsetDateTime::now_utc();
    let mut rng = Lcg(20261212);

    sqlx::query(
        "INSERT INTO fx_rates (kind, ars_per_usd_cents, as_of, source) VALUES ('MEP', $1, now(), 'ejemplo')",
    )
    .bind(DEMO_MEP.ars_per_usd_cents)
    .execute(&mut **tx)
    .await?;

    let lucia = user(tx, "Lucía Méndez", MARKER_EMAIL, None, "admin").await?;
    let andres = user(
        tx,
        "Andrés Paz",
        "andres.paz@inmobiliaria.example",
        None,
        "agent",
    )
    .await?;

    let mut receipt = 0;
    let mut name_seq = 0usize;
    let mut martina_contract = None;
    let mut tenants = std::collections::HashMap::<String, Uuid>::new();

    for i in 0..48usize {
        let b = i % 12;
        let row = i / 12;
        let street = &STREETS[b];
        let lot_code = format!("{}-{:02}", (b'A' + row as u8) as char, b + 1);
        let floor = row * 2 + (b % 2) + 1;
        let letter = ['A', 'B', 'C', 'D'][(i + row) % 4];
        let is_ph = street.address.starts_with("Soler");
        let unit = if is_ph {
            format!("PH {}", row + 1)
        } else if b == 3 && row == 0 {
            "PB".to_string()
        } else {
            format!("{floor}° {letter}")
        };

        // Casos fijos que aparecen en el panel y en la bandeja.
        let (unit, tenant_name, profile, available, for_sale) = match (b, row) {
            (0, 1) => (
                "3° B".to_string(),
                Some("Martina Ferreyra"),
                Profile::Owes(2),
                false,
                false,
            ),
            (1, 1) => (
                "4° C".into(),
                Some("Joaquín Ríos"),
                Profile::OnTime,
                false,
                false,
            ),
            (2, 0) => (
                "2° B".into(),
                Some("Bruno Sosa"),
                Profile::OnTime,
                false,
                false,
            ),
            (3, 0) => (unit, Some("Carla Núñez"), Profile::OnTime, false, false),
            (4, 1) => (unit, None, Profile::OnTime, true, true),
            (5, 3) => (
                "7° A".into(),
                Some("Diego Molina"),
                Profile::Reconcile,
                false,
                false,
            ),
            (11, 3) => (
                "9° B".into(),
                Some("Paula Gómez"),
                Profile::OnTime,
                false,
                false,
            ),
            _ => {
                let profile = match i % 16 {
                    3 => Profile::Owes(1),
                    10 => Profile::Owes(3),
                    5 | 13 => Profile::DueIn((i % 5) as i64),
                    7 => Profile::DueIn(0),
                    1 | 9 => Profile::Late,
                    _ => Profile::OnTime,
                };
                let available = matches!(i, 7 | 22 | 33 | 44);
                (unit, None, profile, available, false)
            }
        };

        let rooms: i16 = if is_ph { 4 } else { 1 + (i % 3) as i16 };
        let area: i32 = 32 + rooms as i32 * 18 + (i % 7) as i32;
        let kind = if is_ph { "ph" } else { "apartment" };
        // Alquiler mensual actual: entre $ 350.000 y $ 650.000, redondeado a mil.
        let rent_cents: i64 = (350_000 + (rng.range(0, 300) * 1_000)) * 100;
        let (operation, price_cents, currency) = if for_sale {
            ("sale", 185_000_00i64, "USD")
        } else {
            ("rent", rent_cents, "ARS")
        };
        let status = if available { "published" } else { "closed" };
        let kind_label = if is_ph { "PH" } else { "Departamento" };
        let title = if for_sale {
            format!(
                "PH de {rooms} ambientes con terraza en {}",
                street.neighborhood
            )
        } else {
            format!(
                "{kind_label} de {rooms} {} en {}",
                if rooms == 1 { "ambiente" } else { "ambientes" },
                street.neighborhood
            )
        };
        let description = format!(
            "{kind_label} de {area} m² en {}, {}. Luminoso, a metros de transporte.",
            street.address, street.neighborhood
        );
        // Un poco de dispersión para que los pines del mismo edificio no se tapen.
        let lat = street.lat + (row as f64 - 1.5) * 0.00012;
        let lng = street.lng + (row as f64 - 1.5) * 0.00009;
        let property_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO properties (id, slug, title, description, operation, kind, status, price_cents,
                 currency, rooms, bedrooms, bathrooms, area_m2, address, unit, neighborhood, city,
                 location, lot_code, featured, created_by)
             VALUES ($1, $2, $3, $4, $5::operation_kind, $6::property_kind, $7::publish_status, $8,
                 $9::currency_code, $10, $11, 1, $12, $13, $14, $15, 'CABA',
                 ST_SetSRID(ST_MakePoint($16, $17), 4326)::geography, $18, $19, $20)",
        )
        .bind(property_id)
        .bind(format!("cartera-{}-{}", slugify(street.address), slugify(&unit)))
        .bind(&title)
        .bind(&description)
        .bind(operation)
        .bind(kind)
        .bind(status)
        .bind(price_cents)
        .bind(currency)
        .bind(rooms)
        .bind((rooms - 1).max(1))
        .bind(area)
        .bind(street.address)
        .bind(&unit)
        .bind(street.neighborhood)
        .bind(lng)
        .bind(lat)
        .bind(&lot_code)
        .bind(available && i % 2 == 0)
        .bind(lucia)
        .execute(&mut **tx)
        .await?;

        if available {
            continue;
        }

        // Inquilino.
        let name = match tenant_name {
            Some(n) => n.to_string(),
            None => loop {
                // Combinaciones nombre/apellido sin repetir ni pisar los casos fijos.
                name_seq += 1;
                let candidate = format!(
                    "{} {}",
                    FIRST[(name_seq * 7) % 16],
                    LAST[(name_seq * 3 + name_seq / 16) % 16]
                );
                if !RESERVED_NAMES.contains(&candidate.as_str())
                    && !tenants.contains_key(&candidate)
                {
                    break candidate;
                }
            },
        };
        let tenant = match tenants.get(&name) {
            Some(id) => *id,
            None => {
                let email = format!("{}@correo.example", slugify(&name).replace('-', "."));
                let phone = format!("+54 11 {:04} {:04}", 4000 + i * 37, 1000 + i * 113);
                let id = user(tx, &name, &email, Some(&phone), "client").await?;
                tenants.insert(name.clone(), id);
                id
            }
        };

        // Contrato de 36 meses; uno termina en 34 días para que aparezca para renovar.
        let due_day: u8 = match profile {
            Profile::DueIn(n) => (today + Duration::days(n)).day().min(28),
            _ => [5, 10, 10, 10, 15][i % 5],
        };
        let ends_on = if (b, row) == (2, 0) {
            today + Duration::days(34)
        } else {
            add_months(first_of_month(today), 6 + (i % 24) as i32)
        };
        let starts_on = add_months(ends_on, -36).replace_day(1).expect("día 1");
        let contract_id = Uuid::new_v4();
        let code = format!("C-{}", 1000 + i * 17);
        let adjustment = if i % 3 == 0 { "ICL" } else { "IPC" };
        sqlx::query(
            "INSERT INTO contracts (id, property_id, customer_id, kind, status, starts_on, ends_on,
                 amount_cents, currency, adjustment_index, adjustment_months, code, guarantee,
                 owner_name, due_day, expenses_by_tenant)
             VALUES ($1, $2, $3, 'rent', 'active', $4, $5, $6, 'ARS', $7, 3, $8, $9, $10, $11, $12)",
        )
        .bind(contract_id)
        .bind(property_id)
        .bind(tenant)
        .bind(starts_on)
        .bind(ends_on)
        .bind(rent_cents)
        .bind(adjustment)
        .bind(&code)
        .bind(if i % 2 == 0 {
            "Seguro de caución"
        } else {
            "Garantía propietaria"
        })
        .bind(OWNERS[i % OWNERS.len()])
        .bind(due_day as i16)
        .bind(i % 4 != 0)
        .execute(&mut **tx)
        .await?;
        if name == "Martina Ferreyra" {
            martina_contract = Some(contract_id);
        }

        // Cuotas desde hace 14 meses (o desde el inicio) hasta el mes que viene.
        let first_month = std::cmp::max(
            first_of_month(starts_on),
            add_months(first_of_month(today), -14),
        );
        let mut charges = Vec::new();
        let mut month = first_month;
        while month <= add_months(first_of_month(today), 1) {
            let due_on = month.replace_day(due_day).expect("día válido");
            // Ajuste trimestral: hacia atrás, cada trimestre 6 % menos.
            let quarters_back = ((first_of_month(today).year() - month.year()) * 12
                + (first_of_month(today).month() as i32 - month.month() as i32))
                .max(0)
                / 3;
            let amount = (rent_cents as f64 / 1.06f64.powi(quarters_back) / 100_000.0).round()
                as i64
                * 100_000;
            charges.push((Uuid::new_v4(), month, due_on, amount));
            month = add_months(month, 1);
        }

        let overdue_idx: Vec<usize> = charges
            .iter()
            .enumerate()
            .filter(|(_, c)| c.2 < today)
            .map(|(k, _)| k)
            .collect();
        let owes: Vec<usize> = match profile {
            Profile::Owes(n) => overdue_idx.iter().rev().take(n).copied().collect(),
            _ => Vec::new(),
        };
        let reconcile = match profile {
            Profile::Reconcile => overdue_idx.last().copied(),
            _ => None,
        };

        for (k, (charge_id, month, due_on, amount)) in charges.iter().enumerate() {
            let concept = format!("Alquiler de {}", MONTHS_ES[month.month() as usize - 1]);
            let pay_now = if *due_on < today {
                !owes.contains(&k)
            } else {
                // Los que pagan al día adelantan lo que vence en los próximos 7 días.
                profile == Profile::OnTime && *due_on <= today + Duration::days(7)
            };
            let paid = pay_now && reconcile != Some(k);
            let charge_status = if paid {
                "paid"
            } else if *due_on < today {
                "overdue"
            } else {
                "pending"
            };
            sqlx::query(
                "INSERT INTO charges (id, contract_id, concept, period, due_on, amount_cents, currency, status)
                 VALUES ($1, $2, $3, $4, $5, $6, 'ARS', $7::charge_status)",
            )
            .bind(charge_id)
            .bind(contract_id)
            .bind(&concept)
            .bind(month)
            .bind(due_on)
            .bind(amount)
            .bind(charge_status)
            .execute(&mut **tx)
            .await?;

            if paid || reconcile == Some(k) {
                let late = profile == Profile::Late && k % 3 == 1;
                let day = if late {
                    *due_on + Duration::days(rng.range(2, 9))
                } else {
                    *due_on - Duration::days(rng.range(0, 6))
                };
                let mut paid_at = at(day, rng.range(8, 20) as u8, rng.range(0, 59) as u8);
                if paid_at > now {
                    paid_at = now - Duration::minutes(rng.range(20, 600));
                }
                let (provider, status) = if reconcile == Some(k) {
                    ("transfer", "to_reconcile")
                } else {
                    match rng.range(0, 19) {
                        0..=11 => ("mercadopago", "credited"),
                        12..=16 => ("transfer", "credited"),
                        _ => ("cash", "credited"),
                    }
                };
                receipt += 1;
                sqlx::query(
                    "INSERT INTO payments (id, charge_id, provider, external_id, amount_cents, currency,
                         paid_at, status, receipt_number)
                     VALUES ($1, $2, $3, $4, $5, 'ARS', $6, $7::payment_status, $8)",
                )
                .bind(Uuid::new_v4())
                .bind(charge_id)
                .bind(provider)
                .bind(format!("demo-{receipt}"))
                .bind(amount)
                .bind(paid_at)
                .bind(status)
                .bind((status == "credited").then(|| format!("R-{receipt:04}")))
                .execute(&mut **tx)
                .await?;
            }
        }
    }

    if let Some(contract) = martina_contract {
        sqlx::query(
            "INSERT INTO contract_notes (id, contract_id, author_id, body, created_at)
             VALUES ($1, $2, $3, $4, now() - interval '3 hours')",
        )
        .bind(Uuid::new_v4())
        .bind(contract)
        .bind(lucia)
        .bind("Pidió pagar la deuda en dos cuotas. Lo ve Andrés con el propietario el lunes.")
        .execute(&mut **tx)
        .await?;
    }

    // Conversaciones de la bandeja.
    let lucas = user(
        tx,
        "Lucas Peralta",
        "lucas.peralta@correo.example",
        Some("+54 11 5823 4410"),
        "client",
    )
    .await?;
    tenants.insert("Lucas Peralta".into(), lucas);
    let soler: Uuid =
        sqlx::query_scalar("SELECT id FROM properties WHERE operation = 'sale' LIMIT 1")
            .fetch_one(&mut **tx)
            .await?;

    // (cliente, propiedad consultada, tema, cerrada, mensajes: (del staff, canal, texto, minutos atrás))
    type Msg = (bool, &'static str, &'static str, i64);
    type Conv = (&'static str, Option<Uuid>, &'static str, bool, Vec<Msg>);
    let convs: Vec<Conv> = vec![
        (
            "Lucas Peralta",
            Some(soler),
            "consulta",
            false,
            vec![
                (
                    false,
                    "whatsapp",
                    "Hola, vi el PH de Soler 3980 en la web. ¿Se puede visitar el martes a la tarde?",
                    190,
                ),
                (
                    false,
                    "whatsapp",
                    "Somos dos adultos y un perro chico.",
                    186,
                ),
            ],
        ),
        (
            "Martina Ferreyra",
            None,
            "pagos",
            false,
            vec![
                (
                    true,
                    "email",
                    "Hola Martina, te recordamos que quedan cuotas pendientes. Podés pagar desde tu cuenta en la web.",
                    26 * 60,
                ),
                (
                    false,
                    "email",
                    "Hola, les escribo por la deuda. ¿Puedo pagar en dos cuotas este mes y el que viene?",
                    290,
                ),
            ],
        ),
        (
            "Carla Núñez",
            None,
            "reclamo",
            false,
            vec![(
                false,
                "web",
                "Hay humedad en la pared del baño desde la lluvia del jueves. Adjunto fotos.",
                20 * 60,
            )],
        ),
        (
            "Diego Molina",
            None,
            "pagos",
            false,
            vec![(
                false,
                "whatsapp",
                "Ya transferí la cuota, les mando el comprobante.",
                27 * 60,
            )],
        ),
        (
            "Paula Gómez",
            None,
            "contrato",
            false,
            vec![
                (
                    false,
                    "email",
                    "¿Cuánto queda el alquiler con el ajuste del mes que viene?",
                    3 * 24 * 60,
                ),
                (
                    true,
                    "email",
                    "Hola Paula, con el ajuste trimestral te lo confirmamos apenas salga el índice.",
                    3 * 24 * 60 - 45,
                ),
            ],
        ),
        (
            "Joaquín Ríos",
            None,
            "pagos",
            true,
            vec![
                (
                    false,
                    "web",
                    "Pagué desde la web, ¿me pueden mandar el recibo?",
                    5 * 24 * 60,
                ),
                (
                    true,
                    "web",
                    "Listo Joaquín, ya lo tenés en tu cuenta.",
                    5 * 24 * 60 - 30,
                ),
            ],
        ),
    ];

    for (name, property, topic, closed, msgs) in convs {
        let Some(customer) = tenants.get(name).copied() else {
            continue;
        };
        let conv = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO conversations (id, customer_id, property_id, assigned_to, closed, topic)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(conv)
        .bind(customer)
        .bind(property)
        .bind(andres)
        .bind(closed)
        .bind(topic)
        .execute(&mut **tx)
        .await?;
        for (from_staff, ch, body, mins_ago) in msgs {
            sqlx::query(
                "INSERT INTO messages (id, conversation_id, channel, author_id, from_staff, body, created_at)
                 VALUES ($1, $2, $3::message_channel, $4, $5, $6, $7)",
            )
            .bind(Uuid::new_v4())
            .bind(conv)
            .bind(ch)
            .bind(if from_staff { Some(lucia) } else { None })
            .bind(from_staff)
            .bind(body)
            .bind(now - Duration::minutes(mins_ago))
            .execute(&mut **tx)
            .await?;
        }
    }

    Ok(())
}
