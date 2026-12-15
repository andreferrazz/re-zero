pub mod account;

use askama::Template;
use axum::{
    http::StatusCode,
    response::{Html, IntoResponse, Response},
};

pub fn render(page: impl Template) -> Response {
    match page.render() {
        Ok(html) => Html(html).into_response(),
        Err(err) => {
            tracing::error!("template failed to render: {err}");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}
