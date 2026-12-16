# App-Propiedades

Plataforma inmobiliaria: web pública para buscar propiedades en venta y alquiler,
cuentas de clientes (favoritos, búsquedas guardadas, contratos y pagos con
Mercado Pago) y una app de escritorio para empleados.

Todo está escrito en Rust. La decisión de arquitectura completa está en el
documento de arquitectura del proyecto.

## Estructura

| Carpeta | Qué es |
| --- | --- |
| `crates/domain` | Tipos y reglas de negocio puras (montos en centavos, deuda vencida, roles). |
| `crates/api-types` | Contratos JSON de la API, compartidos por servidor, web y app de empleados. |
| `crates/db` | PostgreSQL + PostGIS con SQLx. Migraciones en `crates/db/migrations`. |
| `crates/payments` | Cobros con Mercado Pago: checkout y verificación de firma de webhooks. |
| `crates/web` | Web pública con Leptos (SSR + hidratación). |
| `crates/server` | Binario Axum: sirve la web, la API (`/api`) y los webhooks. |
| `crates/worker` | Tareas en segundo plano (cargos vencidos, avisos, conciliación). |
| `apps/admin` | App de escritorio para empleados con GPUI. |

## Requisitos

- Rust estable reciente (`rustup update stable`); GPUI sigue la última versión.
- Docker, para la base local.
- Opcional: [`cargo-leptos`](https://github.com/leptos-rs/cargo-leptos) para
  compilar la web con hidratación y recarga en vivo.
- Linux, para la app de empleados: `libxkbcommon-dev libwayland-dev libxcb1-dev
  libvulkan-dev libfontconfig-dev` (ver `.github/workflows/ci.yml`).

## Arrancar en local

```sh
cp .env.example .env
docker compose up -d                 # PostgreSQL 17 + PostGIS en :5432
set -a; . ./.env; set +a

cargo leptos watch                   # web + API en http://127.0.0.1:3000
# o, sin cargo-leptos (solo SSR, sin hidratación):
cargo run -p server

cargo run -p admin                   # app de empleados
cargo run -p worker                  # tareas en segundo plano
```

La web pública necesita `cargo-leptos` (`cargo install --locked cargo-leptos`)
para compilar los estilos (`crates/web/style/main.css`) y el WASM de hidratación.
Con `SEED_DEMO=1` el servidor carga 17 propiedades de ejemplo en CABA
(`crates/db/seeds/properties.sql`).

### Web pública

| Ruta | Qué muestra |
| --- | --- |
| `/` | Buscador, recién publicadas, barrios con más oferta y contacto. |
| `/propiedades` | Resultados con filtros en la URL: `op` (`sale`/`rent`), `tipo`, `q` (barrio o dirección), `amb`, `hasta` + `moneda` (`usd`/`ars`), `orden`. |
| `/propiedades/{slug}` | Ficha con precio, características, ubicación y contacto por WhatsApp o email. |
| `/cuenta` | Lugar reservado para la cuenta del cliente (próxima entrega). |

Los precios se muestran en su moneda original y, debajo, convertidos al dólar
MEP. La cotización sale de la tabla `fx_rates` (la carga la app de empleados);
mientras no haya, se usa `DOLAR_MEP` del `.env`. Las páginas se renderizan en el
servidor (sirven sin JavaScript y para buscadores) y se hidratan en el navegador;
las server functions viven bajo `/sf`.

El servidor aplica las migraciones al arrancar. Para comprobarlo:

```sh
curl http://127.0.0.1:3000/api/health
curl -i http://127.0.0.1:3000/api/health/db
```

## Calidad

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo build` en la raíz compila todo menos la app de empleados (que necesita
librerías gráficas); para ella usá `cargo build -p admin`.

## Despliegue

`Dockerfile` construye una imagen con el servidor y los archivos de la web.
Variables de entorno en `.env.example`. El `.env` real nunca se sube al repo.
