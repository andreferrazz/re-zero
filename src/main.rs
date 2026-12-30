mod assets;
mod auth;
mod i18n;
mod linkify;
mod routes;
mod security;
mod tasks;

#[cfg(test)]
mod http_tests;

use std::{env, time::Duration};

use anyhow::Context;
use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::StatusCode,
    middleware,
    response::Response,
    routing::{get, post},
};
use sqlx::postgres::{PgPool, PgPoolOptions};
use tower_http::{
    request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer},
    services::ServeDir,
    trace::TraceLayer,
};
use tracing::{Span, field};
use tracing_subscriber::{EnvFilter, fmt::format::FmtSpan};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    init_logging();

    let database_url = env::var("DATABASE_URL").context("DATABASE_URL is not set")?;
    let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .context("could not connect to Postgres")?;

    sqlx::migrate!()
        .run(&pool)
        .await
        .context("migrations failed")?;

    let removed = auth::delete_expired_sessions(&pool)
        .await
        .context("could not delete expired sessions")?;

    tracing::info!(removed, "removed expired sessions");
    tracing::info!(version = assets::version(), "asset version");
    let app = app(pool, routes::account::signup_allowed());
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("listening on http://{bind_addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let json = env::var("LOG_FORMAT").is_ok_and(|value| value == "json");
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_span_events(FmtSpan::CLOSE);

    if json {
        builder.json().init();
    } else {
        builder.init();
    }
}

fn app(pool: PgPool, allow_signup: bool) -> Router {
    let mut app = Router::new()
        .route("/healthz", get(healthz))
        .route("/", get(routes::tasks::index))
        .route("/tasks", post(routes::tasks::add))
        .route("/tasks/undot-all", post(routes::tasks::undot_all))
        .route("/tasks/{id}/dot", post(routes::tasks::dot))
        .route("/tasks/{id}/undot", post(routes::tasks::undot))
        .route("/tasks/{id}/complete", post(routes::tasks::complete))
        .route("/tasks/{id}/delete", post(routes::tasks::delete))
        .route("/tasks/{id}/edit", get(routes::tasks::edit))
        .route("/tasks/{id}/rephrase", post(routes::tasks::rephrase))
        .route("/tasks/{id}/reenter", post(routes::tasks::reenter))
        .route(
            "/login",
            get(routes::account::login_page).post(routes::account::login),
        )
        .route("/logout", post(routes::account::logout))
        .route("/how-it-works", get(routes::pages::how_it_works))
        .route("/offline", get(routes::pages::offline))
        .route("/prefs/locale", post(routes::pages::set_locale))
        .route("/service-worker.js", get(routes::pages::service_worker));

    if allow_signup {
        app = app.route(
            "/signup",
            get(routes::account::signup_page).post(routes::account::signup),
        );
    }

    app.fallback_service(ServeDir::new("static"))
        .layer(middleware::from_fn(security::require_same_origin))
        .layer(
            TraceLayer::new_for_http()
                .make_span_with(request_span)
                .on_response(record_response),
        )
        .layer(PropagateRequestIdLayer::x_request_id())
        .layer(SetRequestIdLayer::x_request_id(MakeRequestUuid))
        .with_state(pool)
}

async fn healthz(State(pool): State<PgPool>) -> StatusCode {
    match sqlx::query("select 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

/// The span every log line of one request sits in. The fields left empty
/// are filled in later, once they are known.
fn request_span(request: &Request) -> Span {
    let request_id = request
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok());
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map(MatchedPath::as_str);
    tracing::info_span!(
        "request",
        request_id,
        method = %request.method(),
        route,
        path = request.uri().path(),
        user_id = field::Empty,
        status = field::Empty,
        latency_ms = field::Empty,
    )
}

fn record_response(response: &Response, latency: Duration, span: &Span) {
    span.record("status", response.status().as_u16());
    span.record("latency_ms", latency.as_micros() as f64 / 1000.0);
}
