-- Esquema inicial de la plataforma inmobiliaria.
-- Montos en centavos (BIGINT) + moneda; nunca en coma flotante.

CREATE EXTENSION IF NOT EXISTS postgis;
CREATE EXTENSION IF NOT EXISTS pg_trgm;

CREATE TYPE user_role       AS ENUM ('client', 'agent', 'admin');
CREATE TYPE operation_kind  AS ENUM ('sale', 'rent');
CREATE TYPE property_kind   AS ENUM ('house', 'apartment', 'ph', 'land', 'commercial', 'office');
CREATE TYPE publish_status  AS ENUM ('draft', 'published', 'reserved', 'closed');
CREATE TYPE currency_code   AS ENUM ('ARS', 'USD');
CREATE TYPE contract_kind   AS ENUM ('rent', 'sale');
CREATE TYPE contract_status AS ENUM ('active', 'finished', 'cancelled');
CREATE TYPE charge_status   AS ENUM ('pending', 'paid', 'overdue', 'cancelled');
CREATE TYPE message_channel AS ENUM ('web', 'whatsapp', 'email');

CREATE TABLE users (
    id             UUID PRIMARY KEY,
    email          TEXT NOT NULL UNIQUE,
    password_hash  TEXT,              -- NULL si entra solo con Google
    full_name      TEXT NOT NULL,
    phone          TEXT,              -- formato E.164 para WhatsApp
    role           user_role NOT NULL DEFAULT 'client',
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    id          TEXT PRIMARY KEY,     -- token aleatorio, va en cookie HttpOnly
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at  TIMESTAMPTZ NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX sessions_user_idx ON sessions(user_id);

CREATE TABLE properties (
    id              UUID PRIMARY KEY,
    slug            TEXT NOT NULL UNIQUE,
    title           TEXT NOT NULL,
    description     TEXT NOT NULL DEFAULT '',
    operation       operation_kind NOT NULL,
    kind            property_kind NOT NULL,
    status          publish_status NOT NULL DEFAULT 'draft',
    price_cents     BIGINT NOT NULL CHECK (price_cents >= 0),
    currency        currency_code NOT NULL,
    rooms           SMALLINT,
    bedrooms        SMALLINT,
    bathrooms       SMALLINT,
    area_m2         INTEGER,
    address         TEXT NOT NULL,
    neighborhood    TEXT,
    city            TEXT NOT NULL,
    location        GEOGRAPHY(POINT, 4326) NOT NULL,
    features        JSONB NOT NULL DEFAULT '{}',
    search          TSVECTOR GENERATED ALWAYS AS (
                        to_tsvector('spanish',
                            coalesce(title, '') || ' ' || coalesce(description, '') || ' ' ||
                            coalesce(neighborhood, '') || ' ' || coalesce(city, ''))
                    ) STORED,
    created_by      UUID REFERENCES users(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX properties_location_idx ON properties USING GIST (location);
CREATE INDEX properties_search_idx   ON properties USING GIN (search);
CREATE INDEX properties_filter_idx   ON properties (status, operation, kind, price_cents);

CREATE TABLE property_media (
    id           UUID PRIMARY KEY,
    property_id  UUID NOT NULL REFERENCES properties(id) ON DELETE CASCADE,
    storage_key  TEXT NOT NULL,       -- clave en R2/S3
    position     INTEGER NOT NULL DEFAULT 0,
    caption      TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX property_media_property_idx ON property_media(property_id, position);

CREATE TABLE favorites (
    user_id      UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    property_id  UUID NOT NULL REFERENCES properties(id) ON DELETE CASCADE,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (user_id, property_id)
);

CREATE TABLE saved_searches (
    id          UUID PRIMARY KEY,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name        TEXT NOT NULL,
    filter      JSONB NOT NULL,       -- api_types::PropertyFilter
    notify      BOOLEAN NOT NULL DEFAULT false,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE contracts (
    id                UUID PRIMARY KEY,
    property_id       UUID NOT NULL REFERENCES properties(id),
    customer_id       UUID NOT NULL REFERENCES users(id),
    kind              contract_kind NOT NULL,
    status            contract_status NOT NULL DEFAULT 'active',
    starts_on         DATE NOT NULL,
    ends_on           DATE,
    amount_cents      BIGINT NOT NULL CHECK (amount_cents >= 0),
    currency          currency_code NOT NULL,
    adjustment_index  TEXT,           -- p. ej. 'ICL', 'IPC'
    adjustment_months SMALLINT,
    document_key      TEXT,           -- PDF del contrato en R2/S3
    created_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX contracts_customer_idx ON contracts(customer_id);
CREATE INDEX contracts_property_idx ON contracts(property_id);

CREATE TABLE charges (
    id            UUID PRIMARY KEY,
    contract_id   UUID NOT NULL REFERENCES contracts(id),
    concept       TEXT NOT NULL,      -- 'Alquiler 2027-01', 'Expensas', ...
    period        DATE,
    due_on        DATE NOT NULL,
    amount_cents  BIGINT NOT NULL CHECK (amount_cents >= 0),
    currency      currency_code NOT NULL,
    status        charge_status NOT NULL DEFAULT 'pending',
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX charges_contract_idx ON charges(contract_id, due_on);

CREATE TABLE payments (
    id             UUID PRIMARY KEY,
    charge_id      UUID NOT NULL REFERENCES charges(id),
    provider       TEXT NOT NULL,     -- 'mercadopago', 'manual'
    external_id    TEXT,              -- id del pago en Mercado Pago
    amount_cents   BIGINT NOT NULL CHECK (amount_cents > 0),
    currency       currency_code NOT NULL,
    paid_at        TIMESTAMPTZ NOT NULL,
    raw            JSONB,             -- respuesta del proveedor, para conciliación
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (provider, external_id)    -- un webhook repetido no duplica el pago
);
CREATE INDEX payments_charge_idx ON payments(charge_id);

CREATE TABLE conversations (
    id           UUID PRIMARY KEY,
    customer_id  UUID NOT NULL REFERENCES users(id),
    property_id  UUID REFERENCES properties(id),
    assigned_to  UUID REFERENCES users(id),
    closed       BOOLEAN NOT NULL DEFAULT false,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX conversations_customer_idx ON conversations(customer_id);

CREATE TABLE messages (
    id               UUID PRIMARY KEY,
    conversation_id  UUID NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    channel          message_channel NOT NULL,
    author_id        UUID REFERENCES users(id),  -- NULL si entró por WhatsApp/email sin usuario
    from_staff       BOOLEAN NOT NULL,
    body             TEXT NOT NULL,
    external_id      TEXT,                       -- id de WhatsApp o de Gmail
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX messages_conversation_idx ON messages(conversation_id, created_at);
CREATE UNIQUE INDEX messages_external_idx ON messages(channel, external_id) WHERE external_id IS NOT NULL;

CREATE TABLE audit_log (
    id          BIGSERIAL PRIMARY KEY,
    actor_id    UUID REFERENCES users(id),
    entity      TEXT NOT NULL,
    entity_id   UUID NOT NULL,
    action      TEXT NOT NULL,
    details     JSONB NOT NULL DEFAULT '{}',
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_entity_idx ON audit_log(entity, entity_id);
