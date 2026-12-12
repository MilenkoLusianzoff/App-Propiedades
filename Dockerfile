# Imagen de producción del servidor (web SSR + API + webhooks).
# Compila la web con cargo-leptos (servidor + WASM de hidratación).
FROM rust:1-bookworm AS build
RUN rustup target add wasm32-unknown-unknown \
 && cargo install --locked cargo-leptos
WORKDIR /app
COPY . .
RUN cargo leptos build --release

# Imagen mínima con glibc y certificados TLS, sin shell ni gestor de paquetes.
FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=build /app/target/release/server /app/server
COPY --from=build /app/target/site /app/site
ENV LEPTOS_SITE_ROOT=site \
    LEPTOS_SITE_ADDR=0.0.0.0:8080 \
    RUST_LOG=info
EXPOSE 8080
CMD ["/app/server"]
