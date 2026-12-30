use std::{cell::RefCell, io, sync::Once};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
    response::Response,
};
use sqlx::PgPool;
use tower::ServiceExt;
use tracing_subscriber::fmt::format::FmtSpan;

use crate::{app, auth};

thread_local! {
    /// What the current test has logged. Every test runs on a thread of its
    /// own, so this is one buffer per test.
    static LOGS: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

struct ThreadLogs;

impl io::Write for ThreadLogs {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        LOGS.with_borrow_mut(|logs| logs.extend_from_slice(bytes));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Starts collecting everything this test logs, at every level.
///
/// The subscriber is installed once for the whole test run, not per test:
/// one that exists on a single thread makes tracing skip spans and events
/// at random while other tests run beside it.
fn capture_logs() {
    static INSTALL: Once = Once::new();
    INSTALL.call_once(|| {
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_span_events(FmtSpan::CLOSE)
            .with_ansi(false)
            .with_writer(|| ThreadLogs)
            .init();
        // Code that already ran on other threads decided nothing was
        // listening. Make it ask again.
        tracing::callsite::rebuild_interest_cache();
    });
    LOGS.with_borrow_mut(Vec::clear);
}

fn captured_logs() -> String {
    LOGS.with_borrow(|logs| String::from_utf8_lossy(logs).into_owned())
}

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

/// Adds a task through the form and returns its id, read from the page.
async fn add_task_via_form(app: &Router, cookie: &str, text: &str) -> String {
    let form = format!("text={}", text.replace(' ', "+"));
    send(app, post("/tasks", &form, Some(cookie))).await;

    let body = body_text(send(app, get("/", Some(cookie))).await).await;
    let start = body.find("/tasks/").expect("no task on the page") + "/tasks/".len();
    body[start..start + 36].to_string()
}

/// A GET the way htmx sends it.
fn htmx_get(path: &str, cookie: &str) -> Request<Body> {
    Request::get(path)
        .header(header::COOKIE, cookie)
        .header("HX-Request", "true")
        .body(Body::empty())
        .unwrap()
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
    assert!(body_text(index).await.contains("andre"));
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
    auth::create_user(&pool, "quiet-user", "right-horse-battery")
        .await
        .unwrap();
    let app = app(pool, true);
    capture_logs();

    let form = "username=quiet-user&password=wrong-horse-battery";
    let wrong = send(&app, post("/login", form, None)).await;
    assert!(body_text(wrong).await.contains("Invalid credentials"));

    let form = "username=quiet-user&password=right-horse-battery";
    let right = send(&app, post("/login", form, None)).await;
    assert_eq!(right.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&right), "/");
    let cookie = session_cookie(&right);
    let index = send(&app, get("/", Some(&cookie))).await;
    assert_eq!(index.status(), StatusCode::OK);

    // Both attempts are logged, without the username, either password or
    // the session token.
    let logs = captured_logs();
    assert!(logs.contains("login failed"));
    assert!(logs.contains("login succeeded"));
    let token = cookie.strip_prefix("session=").unwrap();
    for secret in ["quiet-user", "wrong-horse", "right-horse", token] {
        assert!(!logs.contains(secret), "{secret} is in the logs:\n{logs}");
    }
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

#[sqlx::test]
async fn added_task_appears_on_the_index(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);

    let response = send(&app, post("/tasks", "text=Buy+groceries", Some(&cookie))).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/");

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("Buy groceries"), "body was:\n{body}");
    assert!(!body.contains("No tasks yet"));
}

#[sqlx::test]
async fn blank_task_is_ignored(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);

    send(&app, post("/tasks", "text=+++", Some(&cookie))).await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("No tasks yet"), "body was:\n{body}");
}

#[sqlx::test]
async fn task_text_is_escaped(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);

    send(
        &app,
        post(
            "/tasks",
            "text=%3Cscript%3Ealert(1)%3C/script%3E",
            Some(&cookie),
        ),
    )
    .await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(!body.contains("<script>alert(1)"), "body was:\n{body}");
}

#[sqlx::test]
async fn adding_a_task_requires_login(pool: PgPool) {
    let app = app(pool, true);

    let response = send(&app, post("/tasks", "text=Sneaky", None)).await;

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/login");
}

#[sqlx::test]
async fn dot_then_complete_moves_the_task_through_the_lists(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Easy task").await;

    let response = send(&app, post(&format!("/tasks/{id}/dot"), "", Some(&cookie))).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("Dotted tasks"), "body was:\n{body}");
    assert!(body.contains("No tasks yet"));

    send(
        &app,
        post(&format!("/tasks/{id}/complete"), "", Some(&cookie)),
    )
    .await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(!body.contains("Easy task"), "body was:\n{body}");
}

#[sqlx::test]
async fn delete_removes_the_task_from_the_page(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Delete me").await;

    send(
        &app,
        post(&format!("/tasks/{id}/delete"), "", Some(&cookie)),
    )
    .await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(!body.contains("Delete me"), "body was:\n{body}");
}

#[sqlx::test]
async fn undot_all_empties_the_dotted_list(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Dotted one").await;
    send(&app, post(&format!("/tasks/{id}/dot"), "", Some(&cookie))).await;

    send(&app, post("/tasks/undot-all", "", Some(&cookie))).await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(!body.contains("Dotted tasks"), "body was:\n{body}");
    assert!(body.contains("Dotted one"));
}

#[sqlx::test]
async fn changing_another_users_task_is_not_found(pool: PgPool) {
    let andre = signed_in_user(&pool, "andre").await;
    let other = signed_in_user(&pool, "other").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &andre, "Mine").await;

    let response = send(&app, post(&format!("/tasks/{id}/delete"), "", Some(&other))).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    let body = body_text(send(&app, get("/", Some(&andre))).await).await;
    assert!(body.contains("Mine"));
}

#[sqlx::test]
async fn edit_page_shows_the_task_in_a_text_field(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Vague task").await;

    let page = send(&app, get(&format!("/tasks/{id}/edit"), Some(&cookie))).await;

    let body = body_text(page).await;
    assert!(body.contains(r#"value="Vague task""#), "body was:\n{body}");
    assert!(body.contains(&format!("/tasks/{id}/rephrase")));
}

#[sqlx::test]
async fn rephrase_changes_the_text_on_the_page(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Vague task").await;

    let path = format!("/tasks/{id}/rephrase");
    let response = send(&app, post(&path, "text=Small+step", Some(&cookie))).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("Small step"), "body was:\n{body}");
    assert!(!body.contains("Vague task"));
}

#[sqlx::test]
async fn blank_rephrase_keeps_the_text(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Keep me").await;

    send(
        &app,
        post(&format!("/tasks/{id}/rephrase"), "text=++", Some(&cookie)),
    )
    .await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("Keep me"), "body was:\n{body}");
}

#[sqlx::test]
async fn reenter_replaces_a_dotted_task_with_an_active_one(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Write report").await;
    send(&app, post(&format!("/tasks/{id}/dot"), "", Some(&cookie))).await;

    let path = format!("/tasks/{id}/reenter");
    send(&app, post(&path, "text=Write+intro", Some(&cookie))).await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("Write intro"), "body was:\n{body}");
    assert!(!body.contains("Write report"));
    assert!(!body.contains("Dotted tasks"));
}

#[sqlx::test]
async fn htmx_request_gets_only_the_lists(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    add_task_via_form(&app, &cookie, "Buy milk").await;

    let response = send(&app, htmx_get("/", &cookie)).await;
    assert_eq!(response.headers()[header::VARY], "HX-Request");

    let body = body_text(response).await;
    assert!(body.starts_with(r#"<div id="lists""#), "body was:\n{body}");
    assert!(body.contains("Buy milk"));
    assert!(!body.contains("<html"));
}

#[sqlx::test]
async fn normal_request_still_gets_the_whole_page(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(body.contains("<html"));
    assert!(body.contains(r#"id="add-input""#));
}

#[sqlx::test]
async fn htmx_edit_gets_the_lists_with_the_edit_form(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let id = add_task_via_form(&app, &cookie, "Vague task").await;

    let response = send(&app, htmx_get(&format!("/tasks/{id}/edit"), &cookie)).await;

    let body = body_text(response).await;
    assert!(body.starts_with(r#"<div id="lists""#), "body was:\n{body}");
    assert!(body.contains(r#"value="Vague task""#));
}

#[sqlx::test]
async fn a_link_in_a_task_is_clickable(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    let form = "text=see+%5Bdocs%5D%28https%3A%2F%2Fexample.com%29";
    send(&app, post("/tasks", form, Some(&cookie))).await;

    let body = body_text(send(&app, get("/", Some(&cookie))).await).await;
    assert!(
        body.contains(r#"see <a href="https://example.com""#),
        "body was:\n{body}"
    );
}

/// A GET with extra request headers.
fn get_with(path: &str, headers: &[(header::HeaderName, &str)]) -> Request<Body> {
    let mut request = Request::get(path);
    for (name, value) in headers {
        request = request.header(name, *value);
    }
    request.body(Body::empty()).unwrap()
}

#[sqlx::test]
async fn pages_are_english_by_default(pool: PgPool) {
    let app = app(pool, true);

    let body = body_text(send(&app, get("/login", None)).await).await;
    assert!(body.contains(r#"<html lang="en""#), "body was:\n{body}");
    assert!(body.contains("Sign in to see your tasks"));
    assert!(!body.contains("data-theme="));
}

#[sqlx::test]
async fn a_portuguese_browser_gets_portuguese_pages(pool: PgPool) {
    let app = app(pool, true);
    let request = get_with("/login", &[(header::ACCEPT_LANGUAGE, "pt-BR,pt;q=0.9")]);

    let body = body_text(send(&app, request).await).await;
    assert!(body.contains(r#"<html lang="pt-BR""#), "body was:\n{body}");
    assert!(body.contains("Entre para ver suas tarefas"));
}

#[sqlx::test]
async fn choosing_a_language_sets_a_cookie_and_goes_back(pool: PgPool) {
    let app = app(pool, true);
    let request = Request::post("/prefs/locale")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::REFERER, "https://rezero.test/how-it-works")
        .body(Body::from("locale=pt-BR"))
        .unwrap();

    let response = send(&app, request).await;
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(location(&response), "/how-it-works");

    let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
    assert!(set_cookie.starts_with("locale=pt-BR;"), "was: {set_cookie}");
    assert!(set_cookie.contains("Max-Age=31536000"));
}

#[sqlx::test]
async fn the_language_cookie_wins_over_the_browser(pool: PgPool) {
    let app = app(pool, true);
    let request = get_with(
        "/how-it-works",
        &[
            (header::ACCEPT_LANGUAGE, "pt-BR"),
            (header::COOKIE, "locale=en"),
        ],
    );

    let body = body_text(send(&app, request).await).await;
    assert!(body.contains("How Re-zero works"), "body was:\n{body}");
}

#[sqlx::test]
async fn an_unknown_language_is_refused(pool: PgPool) {
    let app = app(pool, true);
    let response = send(&app, post("/prefs/locale", "locale=fr", None)).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

#[sqlx::test]
async fn language_choice_never_redirects_to_another_site(pool: PgPool) {
    let app = app(pool, true);
    let request = Request::post("/prefs/locale")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::REFERER, "https://evil.test//evil.test/x")
        .body(Body::from("locale=en"))
        .unwrap();

    let response = send(&app, request).await;
    assert_eq!(location(&response), "/");
}

#[sqlx::test]
async fn the_theme_cookie_sets_the_theme_on_the_page(pool: PgPool) {
    let app = app(pool, true);

    let dark = get_with("/login", &[(header::COOKIE, "theme=dark")]);
    let body = body_text(send(&app, dark).await).await;
    assert!(body.contains(r#"data-theme="dark""#), "body was:\n{body}");

    let junk = get_with("/login", &[(header::COOKIE, "theme=purple")]);
    let body = body_text(send(&app, junk).await).await;
    assert!(!body.contains("data-theme="));
}

#[sqlx::test]
async fn the_task_page_is_translated(pool: PgPool) {
    let cookie = signed_in_user(&pool, "andre").await;
    let app = app(pool, true);
    add_task_via_form(&app, &cookie, "Comprar leite").await;

    let cookies = format!("{cookie}; locale=pt-BR");
    let body = body_text(send(&app, get("/", Some(&cookies))).await).await;
    assert!(
        body.contains("Adicionar uma nova tarefa..."),
        "body was:\n{body}"
    );
    assert!(body.contains(">Reformular<"));
    assert!(body.contains(">Sair<"));

    let lists = body_text(send(&app, htmx_get("/", &cookies)).await).await;
    assert!(lists.contains(">Excluir<"), "lists were:\n{lists}");
}

#[sqlx::test]
async fn form_errors_are_translated(pool: PgPool) {
    let app = app(pool, true);
    let request = Request::post("/signup")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header(header::COOKIE, "locale=pt-BR")
        .body(Body::from("username=ana&password=one&confirm_password=two"))
        .unwrap();

    let body = body_text(send(&app, request).await).await;
    assert!(
        body.contains("As senhas não coincidem"),
        "body was:\n{body}"
    );
}

#[sqlx::test]
async fn how_it_works_needs_no_login(pool: PgPool) {
    let app = app(pool, true);

    let response = send(&app, get("/how-it-works", None)).await;
    assert_eq!(response.status(), StatusCode::OK);

    let body = body_text(response).await;
    assert!(body.contains("What is Resistance Zero?"));
    assert!(body.contains("<strong>Add tasks:</strong> Type your tasks"));
}

#[sqlx::test]
async fn the_service_worker_carries_the_asset_version(pool: PgPool) {
    let app = app(pool, true);

    let response = send(&app, get("/service-worker.js", None)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-cache");
    assert!(
        response.headers()[header::CONTENT_TYPE]
            .to_str()
            .unwrap()
            .starts_with("text/javascript")
    );

    let body = body_text(response).await;
    let version = crate::assets::version();
    assert!(body.contains(&format!("const VERSION = '{version}';")));
}

#[sqlx::test]
async fn the_offline_page_needs_no_login(pool: PgPool) {
    let app = app(pool, true);

    let response = send(&app, get("/offline", None)).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(body_text(response).await.contains("You are offline"));
}

#[sqlx::test]
async fn every_response_carries_a_request_id(pool: PgPool) {
    let app = app(pool, true);
    let first = send(&app, get("/login", None)).await;
    let second = send(&app, get("/login", None)).await;
    let id = |response: &Response| {
        response.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_string()
    };
    assert_eq!(id(&first).len(), 36);
    assert_ne!(id(&first), id(&second));
}

#[sqlx::test]
async fn logs_identify_the_request_and_the_user_but_hold_no_secrets(pool: PgPool) {
    let app = app(pool, true);
    capture_logs();

    let form =
        "username=quiet-user&password=right-horse-battery&confirm_password=right-horse-battery";
    let response = send(&app, post("/signup", form, None)).await;
    let cookie = session_cookie(&response);
    let id = add_task_via_form(&app, &cookie, "Buy a surprise gift").await;
    let form = "text=Wrap+the+surprise+gift";
    send(
        &app,
        post(&format!("/tasks/{id}/rephrase"), form, Some(&cookie)),
    )
    .await;
    send(&app, post("/logout", "", Some(&cookie))).await;

    let logs = captured_logs();

    // What should be there: one line per request with its route, the user
    // once known, and the spans around the queries.
    assert!(logs.contains("account created"));
    assert!(logs.contains(r#"route="/tasks/{id}/rephrase""#));
    assert!(logs.contains(&format!("rephrase_task{{task_id={id}}}")));
    assert!(logs.contains("list_tasks{status=Active}"));
    let page_line = logs
        .lines()
        .find(|line| line.contains(r#"route="/""#) && line.contains("status=200"))
        .expect("no log line for the task page");
    assert!(page_line.contains("request_id="));
    assert!(page_line.contains("user_id="));

    // What must never be there.
    let token = cookie.strip_prefix("session=").unwrap();
    for secret in ["quiet-user", "right-horse", "surprise", token] {
        assert!(!logs.contains(secret), "{secret} is in the logs:\n{logs}");
    }
}
