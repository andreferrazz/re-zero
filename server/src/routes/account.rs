use std::time::Duration;

use super::render;
use crate::auth::{self, CreateUserError};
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
    username: String,
    error: Option<&'static str>,
}

#[derive(Deserialize)]
pub struct SignupForm {
    username: String,
    password: String,
    confirm_password: String,
}

pub async fn signup_page() -> Response {
    render(SignupPage {
        username: String::new(),
        error: None,
    })
}

pub async fn signup(
    State(pool): State<PgPool>,
    jar: CookieJar,
    Form(form): Form<SignupForm>,
) -> Response {
    let username = form.username.trim();

    if username.is_empty() || form.password.is_empty() {
        return signup_error(username, "Username and password are required");
    }
    if form.password != form.confirm_password {
        return signup_error(username, "Passwords do not match");
    }

    let user_id = match auth::create_user(&pool, username, &form.password).await {
        Ok(id) => id,
        Err(CreateUserError::UsernameTaken) => {
            return signup_error(username, "Username already taken");
        }
        Err(CreateUserError::Other(err)) => {
            tracing::error!("could not create user: {err}");
            return signup_error(username, "Failed to create account");
        }
    };

    match auth::create_session(&pool, user_id).await {
        Ok(token) => (jar.add(auth::session_cookie(token)), Redirect::to("/")).into_response(),
        Err(err) => {
            tracing::error!("could not create session: {err}");
            signup_error(username, "Failed to create account")
        }
    }
}

fn signup_error(username: &str, error: &'static str) -> Response {
    render(SignupPage {
        username: username.to_string(),
        error: Some(error),
    })
}

pub fn signup_allowed() -> bool {
    std::env::var("ALLOWED_SIGNUP").is_ok_and(|value| value == "true")
}

static LOGIN_SLOT: Semaphore = Semaphore::const_new(1);
const FAILED_LOGIN_DELAY: Duration = Duration::from_secs(1);

#[derive(Template)]
#[template(path = "login.html")]
struct LoginPage {
    username: String,
    error: Option<&'static str>,
    signup_allowed: bool,
}

#[derive(Deserialize)]
pub struct LoginForm {
    username: String,
    password: String,
}

pub async fn login_page() -> Response {
    render(LoginPage {
        username: String::new(),
        error: None,
        signup_allowed: signup_allowed(),
    })
}

pub async fn login(
    State(pool): State<PgPool>,
    jar: CookieJar,
    Form(form): Form<LoginForm>,
) -> Response {
    let username = form.username.trim();

    // Only one password check runs at a time. If one is already running,
    // refuse right away instead of queueing.
    let Ok(_slot) = LOGIN_SLOT.try_acquire() else {
        let page = login_error(username, "Too many attempts, try again in a moment");
        return (StatusCode::TOO_MANY_REQUESTS, page).into_response();
    };

    let user_id = match auth::check_credentials(&pool, username, &form.password).await {
        Ok(Some(id)) => id,
        Ok(None) => {
            // Hold the slot a little longer after a wrong guess
            tokio::time::sleep(FAILED_LOGIN_DELAY).await;
            return login_error(username, "Invalid credentials");
        }
        Err(err) => {
            tracing::error!("could not check credentials: {err}");
            return login_error(username, "Failed to sign in");
        }
    };

    match auth::create_session(&pool, user_id).await {
        Ok(token) => (jar.add(auth::session_cookie(token)), Redirect::to("/")).into_response(),
        Err(err) => {
            tracing::error!("could not create session: {err}");
            login_error(username, "Failed to sign in")
        }
    }
}

fn login_error(username: &str, error: &'static str) -> Response {
    render(LoginPage {
        username: username.to_string(),
        error: Some(error),
        signup_allowed: signup_allowed(),
    })
}

pub async fn logout(State(pool): State<PgPool>, jar: CookieJar) -> Response {
    if let Some(cookie) = jar.get(auth::SESSION_COOKIE)
        && let Err(err) = auth::delete_session(&pool, cookie.value()).await
    {
        tracing::error!("could not delete session: {err}");
    }
    let jar = jar.remove(Cookie::build(auth::SESSION_COOKIE).path("/"));
    (jar, Redirect::to("/login")).into_response()
}
