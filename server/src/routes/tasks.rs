use anyhow::Result;
use askama::Template;
use axum::{
    Form,
    extract::{Path, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Redirect, Response},
};
use serde::Deserialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::{CurrentUser, User},
    i18n::Ui,
    tasks::{self, Task, TaskStatus},
};

use super::{AppError, render};

#[derive(Template)]
#[template(path = "index.html")]
struct IndexPage {
    ui: Ui,
    username: String,
    dotted: Vec<Task>,
    active: Vec<Task>,
    editing: Option<Uuid>,
}

impl IndexPage {
    fn is_editing(&self, task: &Task) -> bool {
        self.editing == Some(task.id)
    }
}

/// Only the two lists, for requests made by htmx.
#[derive(Template)]
#[template(path = "_lists.html")]
struct ListsPartial {
    ui: Ui,
    dotted: Vec<Task>,
    active: Vec<Task>,
    editing: Option<Uuid>,
}

impl ListsPartial {
    fn is_editing(&self, task: &Task) -> bool {
        self.editing == Some(task.id)
    }
}

/// htmx marks every request it makes with this header.
fn is_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request")
}

/// The whole page for a normal request, only the lists for htmx.
async fn render_index(
    pool: &PgPool,
    user: User,
    ui: Ui,
    headers: &HeaderMap,
    editing: Option<Uuid>,
) -> Result<Response, AppError> {
    let dotted = tasks::list_tasks(pool, user.id, TaskStatus::Dotted).await?;
    let active = tasks::list_tasks(pool, user.id, TaskStatus::Active).await?;

    let body = if is_htmx(headers) {
        render(ListsPartial {
            ui,
            dotted,
            active,
            editing,
        })
    } else {
        render(IndexPage {
            ui,
            username: user.username,
            dotted,
            active,
            editing,
        })
    };

    Ok(([(header::VARY, "HX-Request")], body).into_response())
}

pub async fn index(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    ui: Ui,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    render_index(&pool, user, ui, &headers, None).await
}

pub async fn edit(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    ui: Ui,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    render_index(&pool, user, ui, &headers, Some(id)).await
}

#[derive(Deserialize)]
pub struct TextForm {
    text: String,
}

pub async fn add(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Form(form): Form<TextForm>,
) -> Result<Redirect, AppError> {
    let text = form.text.trim();

    if !text.is_empty() {
        tasks::add_task(&pool, user.id, text).await?;
    }

    Ok(Redirect::to("/"))
}

/// Back to the list when a task was changed; 404 when it was not there
/// to change.
fn after_change(changed: bool) -> Response {
    if changed {
        Redirect::to("/").into_response()
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}

pub async fn dot(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    Ok(after_change(tasks::dot_task(&pool, user.id, id).await?))
}

pub async fn undot(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    Ok(after_change(tasks::undot_task(&pool, user.id, id).await?))
}

pub async fn complete(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    Ok(after_change(
        tasks::complete_task(&pool, user.id, id).await?,
    ))
}

pub async fn delete(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    Ok(after_change(tasks::delete_task(&pool, user.id, id).await?))
}

pub async fn undot_all(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
) -> Result<Redirect, AppError> {
    tasks::undot_all(&pool, user.id).await?;
    Ok(Redirect::to("/"))
}

pub async fn rephrase(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Form(form): Form<TextForm>,
) -> Result<Response, AppError> {
    let text = form.text.trim();

    if text.is_empty() {
        return Ok(Redirect::to("/").into_response());
    }

    Ok(after_change(
        tasks::rephrase_task(&pool, user.id, id, text).await?,
    ))
}

pub async fn reenter(
    State(pool): State<PgPool>,
    CurrentUser(user): CurrentUser,
    Path(id): Path<Uuid>,
    Form(form): Form<TextForm>,
) -> Result<Response, AppError> {
    let text = form.text.trim();

    if text.is_empty() {
        return Ok(Redirect::to("/").into_response());
    }

    let new_id = tasks::reenter_task(&pool, user.id, id, text).await?;

    Ok(after_change(new_id.is_some()))
}
