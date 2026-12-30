//! Pages and files that need no login: the explainer, the offline page,
//! the language choice and the service worker.

use askama::Template;
use axum::{
    Form,
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::CookieJar;
use serde::Deserialize;

use crate::{
    assets,
    i18n::{self, Locale, Ui},
};

use super::render;

#[derive(Template)]
#[template(path = "how-it-works.html")]
struct HowItWorksPage {
    ui: Ui,
}

pub async fn how_it_works(ui: Ui) -> Response {
    render(HowItWorksPage { ui })
}

#[derive(Template)]
#[template(path = "offline.html")]
struct OfflinePage {
    ui: Ui,
}

/// Shown by the service worker when a page cannot be loaded.
pub async fn offline(ui: Ui) -> Response {
    render(OfflinePage { ui })
}

#[derive(Deserialize)]
pub struct LocaleForm {
    locale: String,
}

/// Remembers the chosen language and goes back to the page the form was on.
pub async fn set_locale(
    jar: CookieJar,
    headers: HeaderMap,
    Form(form): Form<LocaleForm>,
) -> Response {
    let Some(locale) = Locale::from_code(&form.locale) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let back = headers
        .get(header::REFERER)
        .and_then(|value| value.to_str().ok())
        .and_then(local_path)
        .unwrap_or("/");

    (jar.add(i18n::locale_cookie(locale)), Redirect::to(back)).into_response()
}

/// The path of a URL, to be followed on this site only. Whatever host the
/// Referer names is dropped, so the redirect can never leave the app.
fn local_path(url: &str) -> Option<&str> {
    let after_scheme = url.split_once("://")?.1;
    let path = &after_scheme[after_scheme.find('/')?..];

    // "//host" would be read by a browser as another site.
    (!path.starts_with("//")).then_some(path)
}

#[derive(Template)]
#[template(path = "service-worker.js", escape = "none")]
struct ServiceWorker {
    version: &'static str,
}

/// The service worker is rendered, not served from `static/`, so that it
/// carries the asset version and changes whenever an asset does.
pub async fn service_worker() -> Response {
    let script = ServiceWorker {
        version: assets::version(),
    };

    match script.render() {
        Ok(body) => (
            [
                (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
                // Browsers must always ask for the current worker.
                (header::CACHE_CONTROL, "no-cache"),
            ],
            body,
        )
            .into_response(),
        Err(err) => {
            tracing::error!(error = %err, "service worker failed to render");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::local_path;

    #[test]
    fn local_path_keeps_only_the_path() {
        assert_eq!(
            local_path("https://a.test/how-it-works"),
            Some("/how-it-works")
        );
        assert_eq!(local_path("http://a.test:8080/?x=1"), Some("/?x=1"));
    }

    #[test]
    fn local_path_refuses_what_could_leave_the_site() {
        assert_eq!(local_path("https://a.test"), None);
        assert_eq!(local_path("/relative"), None);
        assert_eq!(local_path("https://a.test//evil.test/x"), None);
    }
}
