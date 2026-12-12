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

El servidor aplica las migraciones al arrancar. Para comprobarlo:

```sh
curl http://127.0.0.1:3000/api/health
curl -i http://127.0.0.1:3000/api/health/db
```

## App de empleados

La app de escritorio (`apps/admin`, GPUI) habla con el servidor por
`/api/admin`. Mientras no exista el login de empleados, la API se protege con un
token compartido: el servidor y la app tienen que tener el mismo
`ADMIN_API_TOKEN` (sin token, el servidor responde 503 en `/api/admin`).

Para probarla con datos de ejemplo:

```sh
# en .env: ADMIN_API_TOKEN=<un valor largo>, SEED_DEMO=1
cargo run -p server        # aplica migraciones y carga la cartera de ejemplo
cargo run -p admin         # en otra terminal, con el mismo .env cargado
```

En Windows (PowerShell), con el `.env` cargado o las variables definidas a mano:

```powershell
$env:ADMIN_API_TOKEN = "el-mismo-token-del-servidor"
cargo run -p admin
```

Variables de la app: `ADMIN_API_URL` (por defecto `http://127.0.0.1:3000/api`),
`ADMIN_API_TOKEN`, `ADMIN_TILE_URL` (tiles del mapa, por defecto OpenStreetMap),
`ADMIN_THEME` (`dia` o `noche`) y `ADMIN_SECTION` (`panel`, `mapa`, `bandeja`,
`pagos`, `web`).

Los datos de ejemplo (`SEED_DEMO=1`) son 48 lotes en Palermo y Villa Crespo con
inquilinos, contratos, cuotas y pagos generados relativos a la fecha del día, más
conversaciones de la bandeja y la cotización del dólar MEP. Nunca activarlo en
producción. Los tiles del mapa se guardan en la carpeta temporal del sistema; el
servidor público de OpenStreetMap sirve para desarrollo, pero en producción hay
que usar un proveedor de tiles propio o pago.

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
