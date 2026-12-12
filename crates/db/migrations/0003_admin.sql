-- Datos que necesita la app de empleados: cotización del dólar, rótulos de la
-- cartera (unidad, lote, código de contrato), conciliación de pagos y notas.

-- Cotización vigente = la última por `kind` según `as_of`.
CREATE TABLE fx_rates (
    id                 BIGSERIAL PRIMARY KEY,
    kind               TEXT NOT NULL,          -- 'MEP'
    ars_per_usd_cents  BIGINT NOT NULL CHECK (ars_per_usd_cents > 0),
    as_of              TIMESTAMPTZ NOT NULL,
    source             TEXT,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX fx_rates_kind_idx ON fx_rates(kind, as_of DESC);

-- Rótulos de la cartera: "3° B" y el lote interno "A-01".
ALTER TABLE properties ADD COLUMN unit     TEXT;
ALTER TABLE properties ADD COLUMN lot_code TEXT UNIQUE;
ALTER TABLE properties ADD COLUMN featured BOOLEAN NOT NULL DEFAULT false;

ALTER TABLE contracts ADD COLUMN code               TEXT UNIQUE;   -- 'C-1017'
ALTER TABLE contracts ADD COLUMN guarantee          TEXT;          -- 'Seguro de caución'
ALTER TABLE contracts ADD COLUMN owner_name         TEXT;          -- propietario
ALTER TABLE contracts ADD COLUMN due_day            SMALLINT CHECK (due_day BETWEEN 1 AND 28);
ALTER TABLE contracts ADD COLUMN expenses_by_tenant BOOLEAN NOT NULL DEFAULT true;

-- Un pago entra acreditado (Mercado Pago, efectivo) o a conciliar
-- (transferencia que hay que verificar). Solo los acreditados cancelan deuda.
CREATE TYPE payment_status AS ENUM ('credited', 'to_reconcile', 'rejected');
ALTER TABLE payments ADD COLUMN status         payment_status NOT NULL DEFAULT 'credited';
ALTER TABLE payments ADD COLUMN receipt_number TEXT UNIQUE;

CREATE TABLE contract_notes (
    id           UUID PRIMARY KEY,
    contract_id  UUID NOT NULL REFERENCES contracts(id) ON DELETE CASCADE,
    author_id    UUID REFERENCES users(id),
    body         TEXT NOT NULL,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX contract_notes_contract_idx ON contract_notes(contract_id, created_at DESC);

-- Tema de la conversación para filtrar la bandeja: 'consulta', 'pagos', 'reclamo', 'contrato'.
ALTER TABLE conversations ADD COLUMN topic TEXT;
