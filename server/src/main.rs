mod assets;
mod auth;
mod routes;
mod security;

#[cfg(test)]
mod http_tests;

use std::env;

use anyhow::Context;
use askama::Template;
use axum::{
    Router,
    extract::State,
    http::StatusCode,
    middleware,
    response::Response,
    routing::{get, post},
};
use sqlx::postgres::{PgPool, PgPoolOptions};
use tower_http::{
    services::ServeDir,
    trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer},
};
use tracing::Level;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    tracing_subscriber::fmt::init();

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

    tracing::info!("removed {removed} expired sessions");
    tracing::info!("asset version {}", assets::version());
    let app = app(pool, routes::account::signup_allowed());
    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    tracing::info!("listening on http://{bind_addr}");
    axum::serve(listener, app).await?;
    Ok(())
}

fn app(pool: PgPool, allow_signup: bool) -> Router {
    let mut app = Router::new()
        .route("/healthz", get(healthz))
        .route("/", get(index))
        .route(
            "/login",
            get(routes::account::login_page).post(routes::account::login),
        )
        .route("/logout", post(routes::account::logout));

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
                .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
                .on_response(DefaultOnResponse::new().level(Level::INFO)),
        )
        .with_state(pool)
}

async fn healthz(State(pool): State<PgPool>) -> StatusCode {
    match sqlx::query("select 1").execute(&pool).await {
        Ok(_) => StatusCode::OK,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[derive(Template)]
#[template(path = "index.html")]
struct IndexPage {
    username: String,
}

async fn index(auth::CurrentUser(user): auth::CurrentUser) -> Response {
    routes::render(IndexPage {
        username: user.username,
    })
}
