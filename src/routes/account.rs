use std::time::Duration;

use super::render;
use crate::{
    auth::{self, CreateUserError},
    i18n::Ui,
};
use askama::Template;
use axum::{
    Form,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Redirect, Response},
};
use axum_extra::extract::cookie::{Cookie, CookieJar};
use serde::Deserialize;
use sqlx::PgPool;
use tokio::sync::Semaphore;

#[derive(Template)]
#[template(path = "signup.html")]
struct SignupPage {
    ui: Ui,
    username: String,
    error: Option<&'static str>,
}

#[derive(Deserialize)]
pub struct SignupForm {
    username: String,
    password: String,
    confirm_password: String,
}

pub async fn signup_page(ui: Ui) -> Response {
    render(SignupPage {
        ui,
        username: String::new(),
        error: None,
    })
}

pub async fn signup(
    State(pool): State<PgPool>,
    ui: Ui,
    jar: CookieJar,
    Form(form): Form<SignupForm>,
) -> Response {
    let username = form.username.trim();

    if username.is_empty() || form.password.is_empty() {
        return signup_error(ui, username, ui.t.fields_required);
    }
    if form.password != form.confirm_password {
        return signup_error(ui, username, ui.t.passwords_mismatch);
    }

    let user_id = match auth::create_user(&pool, username, &form.password).await {
        Ok(id) => id,
        Err(CreateUserError::UsernameTaken) => {
            return signup_error(ui, username, ui.t.username_taken);
        }
        Err(CreateUserError::Other(err)) => {
            tracing::error!(error = %format_args!("{err:#}"), "could not create user");
            return signup_error(ui, username, ui.t.signup_failed);
        }
    };
    tracing::info!(%user_id, "account created");

    match auth::create_session(&pool, user_id).await {
        Ok(token) => (jar.add(auth::session_cookie(token)), Redirect::to("/")).into_response(),
        Err(err) => {
            tracing::error!(error = %err, "could not create session");
            signup_error(ui, username, ui.t.signup_failed)
        }
    }
}

fn signup_error(ui: Ui, username: &str, error: &'static str) -> Response {
    render(SignupPage {
        ui,
        username: username.to_string(),
        error: Some(error),
    })
}

pub fn signup_allowed() -> bool {
    std::env::var("ALLOW_SIGNUP").is_ok_and(|value| value == "true")
}

static LOGIN_SLOT: Semaphore = Semaphore::const_new(1);
const FAILED_LOGIN_DELAY: Duration = Duration::from_secs(1);

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage {
    ui: Ui,
    username: String,
    error: Option<&'static str>,
    signup_allowed: bool,
}

#[derive(Deserialize)]
pub struct LoginForm {
    username: String,
    password: String,
}

pub async fn login_page(ui: Ui) -> Response {
    render(LoginPage {
        ui,
        username: String::new(),
        error: None,
        signup_allowed: signup_allowed(),
    })
}

pub async fn login(
    State(pool): State<PgPool>,
    ui: Ui,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Response {
    let username = form.username.trim();

    // Only one password check runs at a time. If one is already running,
    // refuse right away instead of queueing.
    let Ok(_slot) = LOGIN_SLOT.try_acquire() else {
        tracing::warn!("login throttled");
        let page = login_error(ui, username, ui.t.too_many_attempts);
        return (StatusCode::TOO_MANY_REQUESTS, page).into_response();
    };

    let user_id = match auth::check_credentials(&pool, username, &form.password).await {
        Ok(Some(id)) => id,
        Ok(None) => {
            // The username is left out on purpose: people type their
            // password into that field by mistake.
            tracing::warn!("login failed");
            // Hold the slot a little longer after a wrong guess
            tokio::time::sleep(FAILED_LOGIN_DELAY).await;
            return login_error(ui, username, ui.t.invalid_credentials);
        }
        Err(err) => {
            tracing::error!(error = %err, "could not check credentials");
            return login_error(ui, username, ui.t.sign_in_failed);
        }
    };

    match auth::create_session(&pool, user_id).await {
        Ok(token) => {
            tracing::info!(%user_id, "login succeeded");
            (jar.add(auth::session_cookie(token)), Redirect::to("/")).into_response()
        }
        Err(err) => {
            tracing::error!(error = %err, "could not create session");
            login_error(ui, username, ui.t.sign_in_failed)
        }
    }
}

fn login_error(ui: Ui, username: &str, error: &'static str) -> Response {
    render(LoginPage {
        ui,
        username: username.to_string(),
        error: Some(error),
        signup_allowed: signup_allowed(),
    })
}

pub async fn logout(State(pool): State<PgPool>, jar: CookieJar) -> Response {
    if let Some(cookie) = jar.get(auth::SESSION_COOKIE)
        && let Err(err) = auth::delete_session(&pool, cookie.value()).await
    {
        tracing::error!(error = %err, "could not delete session");
    }
    let jar = jar.remove(Cookie::build(auth::SESSION_COOKIE).path("/"));
    (jar, Redirect::to("/login")).into_response()
}
