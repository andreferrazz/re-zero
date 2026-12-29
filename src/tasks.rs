use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "task_status", rename_all = "lowercase")]
pub enum TaskStatus {
    Active,
    Dotted,
    Completed,
    Deleted,
}

#[derive(Debug)]
#[allow(
    dead_code,
    reason = "the pages only show id and text; the other columns are read by tests"
)]
pub struct Task {
    pub id: Uuid,
    pub text: String,
    pub status: TaskStatus,
    pub position: i32,
    pub parent_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub dotted_at: Option<OffsetDateTime>,
    pub completed_at: Option<OffsetDateTime>,
}

#[tracing::instrument(level = "debug", skip_all)]
pub async fn add_task(pool: &PgPool, user_id: Uuid, text: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar!(
        "insert into tasks (user_id, text, position)
    values (
        $1,
        $2,
        (select coalesce(max(position), 0) + 1 from tasks where user_id = $1)
    )
    returning id",
        user_id,
        text
    )
    .fetch_one(pool)
    .await
}

#[tracing::instrument(level = "debug", skip_all, fields(status = ?status))]
pub async fn list_tasks(
    pool: &PgPool,
    user_id: Uuid,
    status: TaskStatus,
) -> sqlx::Result<Vec<Task>> {
    sqlx::query_as!(
        Task,
        r#"select id, 
                  text, 
                  status as "status: TaskStatus", 
                  position, 
                  parent_id, 
                  created_at, 
                  updated_at, 
                  dotted_at, 
                  completed_at 
           from tasks
           where user_id = $1 and status = $2
           order by created_at desc, position desc"#,
        user_id,
        status as TaskStatus
    )
    .fetch_all(pool)
    .await
}

/// Active -> dotted. Returns false when the task is missing, belongs to
/// someone else, or is not active.
#[tracing::instrument(level = "debug", skip_all, fields(task_id= %id))]
pub async fn dot_task(pool: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update tasks set status = 'dotted', dotted_at = now(), updated_at = now()
         where id = $1 and user_id = $2 and status = 'active'",
        id,
        user_id
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() == 1)
}

/// Dotted -> active
#[tracing::instrument(level = "debug", skip_all, fields(task_id= %id))]
pub async fn undot_task(pool: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update tasks set status = 'active', dotted_at = null, updated_at = now()
         where id = $1 and user_id = $2 and status = 'dotted'",
        id,
        user_id
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() == 1)
}

/// Active or dotted -> completed.
#[tracing::instrument(level = "debug", skip_all, fields(task_id= %id))]
pub async fn complete_task(pool: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update tasks set status = 'completed', completed_at = now(), updated_at = now()
         where id = $1 and user_id = $2 and status in ('active', 'dotted')",
        id,
        user_id
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() == 1)
}

/// Active or dotted -> deleted. The row is kept.
#[tracing::instrument(level = "debug", skip_all, fields(task_id= %id))]
pub async fn delete_task(pool: &PgPool, user_id: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update tasks set status = 'deleted', updated_at = now()
         where id = $1 and user_id = $2 and status in ('active', 'dotted')",
        id,
        user_id
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() == 1)
}

/// Changes the text of an active or dotted task.
#[tracing::instrument(level = "debug", skip_all, fields(task_id= %id))]
pub async fn rephrase_task(
    pool: &PgPool,
    user_id: Uuid,
    id: Uuid,
    new_text: &str,
) -> sqlx::Result<bool> {
    let result = sqlx::query!(
        "update tasks
         set text = $3, updated_at = now()
         where id = $1 and user_id = $2 and status in ('active', 'dotted')",
        id,
        user_id,
        new_text
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected() == 1)
}

/// Completes a task and adds a new one with `new_text`, linked to the
/// original through `parent_id`. Both happen or neither does.
/// Returns the new task's id, or None when the original cannot be completed.
#[tracing::instrument(level = "debug", skip_all, fields(task_id= %id))]
pub async fn reenter_task(
    pool: &PgPool,
    user_id: Uuid,
    id: Uuid,
    new_text: &str,
) -> sqlx::Result<Option<Uuid>> {
    let mut tx = pool.begin().await?;

    let completed = sqlx::query!(
        "update tasks
         set status = 'completed', completed_at = now(), updated_at = now()
         where id = $1 and user_id = $2 and status in ('active', 'dotted')",
        id,
        user_id
    )
    .execute(&mut *tx)
    .await?;

    if completed.rows_affected() != 1 {
        return Ok(None);
    }

    let new_id = sqlx::query_scalar!(
        "insert into tasks (user_id, text, position, parent_id)
         values (
             $1,
             $2,
             (select coalesce(max(position), 0) + 1 from tasks where user_id = $1),
             $3
         )
         returning id",
        user_id,
        new_text,
        id
    )
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(Some(new_id))
}

/// Moves every dotted task back to active. Returns how many changed.
#[tracing::instrument(level = "debug", skip_all)]
pub async fn undot_all(pool: &PgPool, user_id: Uuid) -> sqlx::Result<u64> {
    let result = sqlx::query!(
        "update tasks
         set status = 'active', dotted_at = null, updated_at = now()
         where user_id = $1 and status = 'dotted'",
        user_id
    )
    .execute(pool)
    .await?;

    Ok(result.rows_affected())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn new_user(pool: &PgPool, username: &str) -> Uuid {
        sqlx::query_scalar!(
            "insert into users (username, password_hash) values ($1, 'x') returning id",
            username
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    /// Reads one task whatever its status, bypassing the list filter.
    async fn get_task(pool: &PgPool, id: Uuid) -> Task {
        sqlx::query_as!(
            Task,
            r#"select id, 
                      text, 
                      status as "status: TaskStatus", 
                      position, 
                      parent_id,
                      created_at, 
                      updated_at, 
                      dotted_at,
                      completed_at
               from tasks
               where id = $1"#,
            id
        )
        .fetch_one(pool)
        .await
        .unwrap()
    }

    #[sqlx::test]
    async fn add_task_creates_an_active_task(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Buy groceries").await.unwrap();
        let tasks = list_tasks(&pool, user, TaskStatus::Active).await.unwrap();
        assert_eq!(tasks.len(), 1);
        let task = &tasks[0];
        assert_eq!(task.id, id);
        assert_eq!(task.text, "Buy groceries");
        assert_eq!(task.status, TaskStatus::Active);
        assert_eq!(task.position, 1);
        assert_eq!(task.parent_id, None);
        assert_eq!(task.dotted_at, None);
        assert_eq!(task.completed_at, None);
        assert_eq!(task.created_at, task.updated_at);
    }

    #[sqlx::test]
    async fn positions_increment_per_user(pool: PgPool) {
        let andre = new_user(&pool, "andre").await;
        let other = new_user(&pool, "other").await;
        add_task(&pool, andre, "First").await.unwrap();
        add_task(&pool, andre, "Second").await.unwrap();
        add_task(&pool, other, "Theirs").await.unwrap();
        let mine = list_tasks(&pool, andre, TaskStatus::Active).await.unwrap();
        let theirs = list_tasks(&pool, other, TaskStatus::Active).await.unwrap();
        let positions: Vec<i32> = mine.iter().map(|task| task.position).collect();
        assert_eq!(positions, [2, 1]);
        assert_eq!(theirs[0].position, 1);
    }

    #[sqlx::test]
    async fn list_is_newest_first(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        add_task(&pool, user, "A").await.unwrap();
        add_task(&pool, user, "B").await.unwrap();
        add_task(&pool, user, "C").await.unwrap();
        let tasks = list_tasks(&pool, user, TaskStatus::Active).await.unwrap();
        let texts: Vec<&str> = tasks.iter().map(|task| task.text.as_str()).collect();
        assert_eq!(texts, ["C", "B", "A"]);
    }

    #[sqlx::test]
    async fn list_only_returns_the_users_own_tasks(pool: PgPool) {
        let andre = new_user(&pool, "andre").await;
        let other = new_user(&pool, "other").await;
        add_task(&pool, andre, "Mine").await.unwrap();
        add_task(&pool, other, "Theirs").await.unwrap();
        let tasks = list_tasks(&pool, andre, TaskStatus::Active).await.unwrap();
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].text, "Mine");
    }

    #[sqlx::test]
    async fn dot_marks_the_task_dotted(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Dot me").await.unwrap();

        assert!(dot_task(&pool, user, id).await.unwrap());

        let task = get_task(&pool, id).await;
        assert_eq!(task.status, TaskStatus::Dotted);
        assert!(task.dotted_at.is_some());
    }

    #[sqlx::test]
    async fn undot_returns_the_task_to_active(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Undot me").await.unwrap();
        dot_task(&pool, user, id).await.unwrap();

        assert!(undot_task(&pool, user, id).await.unwrap());

        let task = get_task(&pool, id).await;
        assert_eq!(task.status, TaskStatus::Active);
        assert_eq!(task.dotted_at, None);
    }

    #[sqlx::test]
    async fn complete_marks_the_task_completed(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Complete me").await.unwrap();
        dot_task(&pool, user, id).await.unwrap();

        assert!(complete_task(&pool, user, id).await.unwrap());

        let task = get_task(&pool, id).await;
        assert_eq!(task.status, TaskStatus::Completed);
        assert!(task.completed_at.is_some());
    }

    #[sqlx::test]
    async fn delete_keeps_the_row_but_hides_the_task(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Delete me").await.unwrap();

        assert!(delete_task(&pool, user, id).await.unwrap());

        assert_eq!(get_task(&pool, id).await.status, TaskStatus::Deleted);
        let active = list_tasks(&pool, user, TaskStatus::Active).await.unwrap();
        assert!(active.is_empty());
    }

    #[sqlx::test]
    async fn a_deleted_task_cannot_be_brought_back(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Gone").await.unwrap();
        delete_task(&pool, user, id).await.unwrap();

        assert!(!dot_task(&pool, user, id).await.unwrap());
        assert!(!complete_task(&pool, user, id).await.unwrap());

        assert_eq!(get_task(&pool, id).await.status, TaskStatus::Deleted);
    }

    #[sqlx::test]
    async fn another_user_cannot_change_the_task(pool: PgPool) {
        let andre = new_user(&pool, "andre").await;
        let other = new_user(&pool, "other").await;
        let id = add_task(&pool, andre, "Mine").await.unwrap();

        assert!(!dot_task(&pool, other, id).await.unwrap());
        assert!(!complete_task(&pool, other, id).await.unwrap());
        assert!(!delete_task(&pool, other, id).await.unwrap());

        assert_eq!(get_task(&pool, id).await.status, TaskStatus::Active);
    }

    #[sqlx::test]
    async fn rephrase_changes_only_the_text(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let id = add_task(&pool, user, "Vague task").await.unwrap();
        let before = get_task(&pool, id).await;

        assert!(
            rephrase_task(&pool, user, id, "Specific small step")
                .await
                .unwrap()
        );

        let after = get_task(&pool, id).await;
        assert_eq!(after.text, "Specific small step");
        assert_eq!(after.status, before.status);
        assert_eq!(after.position, before.position);
        assert_eq!(after.created_at, before.created_at);
    }

    #[sqlx::test]
    async fn reenter_completes_the_original_and_adds_a_child(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let original = add_task(&pool, user, "Write report").await.unwrap();
        dot_task(&pool, user, original).await.unwrap();

        let child = reenter_task(&pool, user, original, "Write report intro")
            .await
            .unwrap()
            .unwrap();

        let original = get_task(&pool, original).await;
        assert_eq!(original.status, TaskStatus::Completed);
        assert!(original.completed_at.is_some());

        let child = get_task(&pool, child).await;
        assert_eq!(child.text, "Write report intro");
        assert_eq!(child.status, TaskStatus::Active);
        assert_eq!(child.parent_id, Some(original.id));
        assert_eq!(child.position, 2);
    }

    #[sqlx::test]
    async fn reenter_of_another_users_task_adds_nothing(pool: PgPool) {
        let andre = new_user(&pool, "andre").await;
        let other = new_user(&pool, "other").await;
        let id = add_task(&pool, andre, "Mine").await.unwrap();

        let result = reenter_task(&pool, other, id, "Stolen").await.unwrap();

        assert_eq!(result, None);
        assert_eq!(get_task(&pool, id).await.status, TaskStatus::Active);
        let theirs = list_tasks(&pool, other, TaskStatus::Active).await.unwrap();
        assert!(theirs.is_empty());
    }

    #[sqlx::test]
    async fn undot_all_returns_every_dotted_task_to_active(pool: PgPool) {
        let user = new_user(&pool, "andre").await;
        let a = add_task(&pool, user, "A").await.unwrap();
        let b = add_task(&pool, user, "B").await.unwrap();
        add_task(&pool, user, "C").await.unwrap();
        dot_task(&pool, user, a).await.unwrap();
        dot_task(&pool, user, b).await.unwrap();

        let changed = undot_all(&pool, user).await.unwrap();

        assert_eq!(changed, 2);
        let dotted = list_tasks(&pool, user, TaskStatus::Dotted).await.unwrap();
        let active = list_tasks(&pool, user, TaskStatus::Active).await.unwrap();
        assert!(dotted.is_empty());
        assert_eq!(active.len(), 3);
    }
}
