FROM rust:1.100-slim AS build
WORKDIR /app

# Check queries against the saved metadata in .sqlx, not a live database.
ENV SQLX_OFFLINE=true

COPY Cargo.toml Cargo.lock build.rs ./
COPY .sqlx ./.sqlx
COPY migrations ./migrations
COPY templates ./templates
COPY src ./src

RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/rezero /usr/local/bin/rezero

FROM debian:trixie-slim
WORKDIR /app

RUN useradd --system --no-create-home rezero
USER rezero

COPY --from=build /usr/local/bin/rezero /usr/local/bin/rezero
COPY static ./static

ENV BIND_ADDR=0.0.0.0:8080
EXPOSE 8080

CMD ["rezero"]
