use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use sqlx::PgPool;
use tower::ServiceExt;

use crate::{app, auth};

async fn send(app: &Router, request: Request<Body>) -> Response {
    app.clone().oneshot(request).await.unwrap()
}

fn get(path: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request = Request::get(path);
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::empty()).unwrap()
}

fn post(path: &str, form: &str, cookie: Option<&str>) -> Request<Body> {
    let mut request =
        Request::post(path).header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
    if let Some(cookie) = cookie {
        request = request.header(header::COOKIE, cookie);
    }
    request.body(Body::from(form.to_string())).unwrap()
}

fn location(response: &Response) -> &str {
    response.headers()[header::LOCATION].to_str().unwrap()
}

/// The `session=...` pair from a response's Set-Cookie header.
fn session_cookie(response: &Response) -> String {
    let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    set_cookie.split(';').next().unwrap().to_string()
}

async fn body_text(response: Response) -> String {
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

/// A user with a live session, created without going through the forms.
async fn signed_in_user(pool: &PgPool, username: &str) -> String {
    let id = auth::create_user(pool, username, "pw").await.unwrap();
    let token = auth::create_session(pool, id).await.unwrap();
    format!("{}={token}", auth::SESSION_COOKIE)
}

#[sqlx::test]
async fn index_redirects_to_login_when_logged_out(pool: PgPool) {
    let app = app(pool, true);
    let response = send(&app, get("/", None)).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/login");
}

#[sqlx::test]
async fn signup_logs_the_user_in(pool: PgPool) {
    let app = app(pool, true);
    let form = "username=andre&password=pw&confirm_password=pw";
    let response = send(&app, post("/signup", form, None)).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/");
    let cookie = session_cookie(&response);
    let index = send(&app, get("/", Some(&cookie))).await;
    assert_eq!(index.status(), StatusCode::OK);
    assert!(body_text(index).await.contains("Signed in as andre"));
}

#[sqlx::test]
async fn signup_rejects_a_taken_username(pool: PgPool) {
    auth::create_user(&pool, "andre", "pw").await.unwrap();
    let app = app(pool, true);
    let form = "username=andre&password=other&confirm_password=other";
    let response = send(&app, post("/signup", form, None)).await;
    assert!(body_text(response).await.contains("Username already taken"));
}

#[sqlx::test]
async fn signup_rejects_mismatched_passwords(pool: PgPool) {
    let app = app(pool, true);
    let form = "username=andre&password=one&confirm_password=two";
    let response = send(&app, post("/signup", form, None)).await;
    let body = body_text(response).await;
    assert!(body.contains("Passwords do not match"));
}

#[sqlx::test]
async fn signup_does_not_exist_when_disabled(pool: PgPool) {
    let app = app(pool, false);
    let response = send(&app, get("/signup", None)).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

// The only test that posts to /login: the login handler allows one
// password check at a time, so two such tests would refuse each other.
#[sqlx::test]
async fn login_rejects_a_wrong_password_and_accepts_the_right_one(pool: PgPool) {
    auth::create_user(&pool, "andre", "pw").await.unwrap();
    let app = app(pool, true);
    let wrong = send(&app, post("/login", "username=andre&password=nope", None)).await;
    assert!(body_text(wrong).await.contains("Invalid credentials"));
    let right = send(&app, post("/login", "username=andre&password=pw", None)).await;
    assert_eq!(right.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&right), "/");
    let cookie = session_cookie(&right);
    let index = send(&app, get("/", Some(&cookie))).await;
    assert_eq!(index.status(), StatusCode::OK);
}

#[sqlx::test]
async fn logout_ends_the_session(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let response = send(&app, post("/logout", "", Some(&cookie))).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/login");
    let index = send(&app, get("/", Some(&cookie))).await;
    assert_eq!(index.status(), StatusCode::SEE_OTHER);
}

#[sqlx::test]
async fn cross_site_post_is_rejected(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let mut request = post("/logout", "", Some(&cookie));
    request
        .headers_mut()
        .insert("sec-fetch-site", "cross-site".parse().unwrap());
    let response = send(&app, request).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let index = send(&app, get("/", Some(&cookie))).await;
    assert_eq!(index.status(), StatusCode::OK);
}
