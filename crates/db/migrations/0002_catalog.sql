-- Datos de la ficha pública que no estaban en el esquema inicial.

CREATE EXTENSION IF NOT EXISTS unaccent;

ALTER TABLE properties
    ADD COLUMN expenses_cents  BIGINT CHECK (expenses_cents >= 0),   -- expensas mensuales, en pesos
    ADD COLUMN year_built      SMALLINT,
    ADD COLUMN amenities       TEXT[] NOT NULL DEFAULT '{}',          -- 'Balcón', 'Cochera', ...
    ADD COLUMN transit_notes   TEXT,                                  -- "Subte D a 8 cuadras..."
    ADD COLUMN published_at    TIMESTAMPTZ;

-- Listados públicos: publicadas, más nuevas primero.
CREATE INDEX properties_published_idx ON properties (published_at DESC) WHERE status = 'published';
