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
