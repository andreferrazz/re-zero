use axum::{
    extract::Request,
    http::StatusCode,
    middleware::Next,
    response::{IntoResponse, Response},
};

pub async fn require_same_origin(request: Request, next: Next) -> Response {
    if request.method().is_safe() || is_same_origin(&request) {
        next.run(request).await
    } else {
        tracing::warn!(
            sec_fetch_site = header(&request, "sec-fetch-site"),
            origin = header(&request, "origin"),
            "cross-site request rejected"
        );
        StatusCode::FORBIDDEN.into_response()
    }
}

/// A request header as text, or None when it is missing or not plain text.
fn header<'a>(request: &'a Request, name: &str) -> Option<&'a str> {
    request
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
}

fn is_same_origin(request: &Request) -> bool {
    // Modern browsers say outright where a request came from.
    if let Some(site) = header(request, "sec-fetch-site") {
        return site == "same-origin" || site == "none";
    }

    // Older browsers: compare the Origin header with the host we were asked for.
    match (header(request, "origin"), header(request, "host")) {
        (Some(origin), Some(host)) => {
            let origin_host = origin
                .strip_prefix("https://")
                .or_else(|| origin.strip_prefix("http://"));
            origin_host == Some(host)
        }
        // Neither header: not a browser, so not a cross-site attack.
        (None, _) => true,
        (Some(_), None) => false,
    }
}
