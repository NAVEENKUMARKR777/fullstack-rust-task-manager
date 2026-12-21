use sqlx::PgExecutor;
use uuid::Uuid;

use crate::models::{TaskPriority, TaskStatus, TaskWithAssignee};

const TASK_SELECT: &str = "SELECT t.id, t.title, t.description, t.status, t.priority,
        t.created_by_id, t.assigned_to_id, a.email AS assigned_to_email,
        t.created_at, t.updated_at
    FROM tasks t
    LEFT JOIN users a ON a.id = t.assigned_to_id";

/// Key of the transaction-scoped advisory lock taken by every operation that
/// checks a task limit. It serializes those checks, so two concurrent requests
/// cannot both see "4 of 5" and together create a sixth task.
const TASK_LIMITS_LOCK_KEY: i64 = 0x7461_736b_6c69_6d74; // b"tasklimt"

pub struct NewTask<'a> {
    pub title: &'a str,
    pub description: Option<&'a str>,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    pub created_by_id: Uuid,
}

pub struct TaskPatch<'a> {
    pub title: Option<&'a str>,
    pub description: Option<&'a str>,
    pub status: Option<TaskStatus>,
    pub priority: Option<TaskPriority>,
}

pub async fn insert<'e>(
    db: impl PgExecutor<'e>,
    task: &NewTask<'_>,
) -> Result<TaskWithAssignee, sqlx::Error> {
    // A new task has no assignee, so the joined email is always NULL.
    sqlx::query_as::<_, TaskWithAssignee>(
        "INSERT INTO tasks (id, title, description, status, priority, created_by_id)
         VALUES ($1, $2, $3, $4, $5, $6)
         RETURNING id, title, description, status, priority, created_by_id,
                   assigned_to_id, NULL::text AS assigned_to_email, created_at, updated_at",
    )
    .bind(Uuid::new_v4())
    .bind(task.title)
    .bind(task.description)
    .bind(task.status)
    .bind(task.priority)
    .bind(task.created_by_id)
    .fetch_one(db)
    .await
}

pub async fn find_by_id<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
) -> Result<Option<TaskWithAssignee>, sqlx::Error> {
    sqlx::query_as::<_, TaskWithAssignee>(&format!("{TASK_SELECT} WHERE t.id = $1"))
        .bind(id)
        .fetch_optional(db)
        .await
}

pub async fn list_all<'e>(db: impl PgExecutor<'e>) -> Result<Vec<TaskWithAssignee>, sqlx::Error> {
    sqlx::query_as::<_, TaskWithAssignee>(&format!("{TASK_SELECT} ORDER BY t.created_at, t.id"))
        .fetch_all(db)
        .await
}

pub async fn list_by_ids<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
) -> Result<Vec<TaskWithAssignee>, sqlx::Error> {
    sqlx::query_as::<_, TaskWithAssignee>(&format!(
        "{TASK_SELECT} WHERE t.id = ANY($1) ORDER BY t.created_at, t.id"
    ))
    .bind(ids)
    .fetch_all(db)
    .await
}

/// Tasks assigned to one user, most important first.
pub async fn list_for_assignee<'e>(
    db: impl PgExecutor<'e>,
    user_id: Uuid,
) -> Result<Vec<TaskWithAssignee>, sqlx::Error> {
    sqlx::query_as::<_, TaskWithAssignee>(&format!(
        "{TASK_SELECT} WHERE t.assigned_to_id = $1
         ORDER BY t.priority DESC, t.created_at, t.id"
    ))
    .bind(user_id)
    .fetch_all(db)
    .await
}

/// Locks the given tasks (inside a transaction) and returns `(id, current assignee)`.
pub async fn lock_assignees<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
) -> Result<Vec<(Uuid, Option<Uuid>)>, sqlx::Error> {
    sqlx::query_as::<_, (Uuid, Option<Uuid>)>(
        "SELECT id, assigned_to_id FROM tasks WHERE id = ANY($1) FOR UPDATE",
    )
    .bind(ids)
    .fetch_all(db)
    .await
}

pub async fn set_assignee<'e>(
    db: impl PgExecutor<'e>,
    ids: &[Uuid],
    assignee_id: Uuid,
) -> Result<u64, sqlx::Error> {
    let result =
        sqlx::query("UPDATE tasks SET assigned_to_id = $2, updated_at = now() WHERE id = ANY($1)")
            .bind(ids)
            .bind(assignee_id)
            .execute(db)
            .await?;
    Ok(result.rows_affected())
}

/// Applies the non-`None` fields of the patch. Returns false if the task does not exist.
pub async fn update<'e>(
    db: impl PgExecutor<'e>,
    id: Uuid,
    patch: &TaskPatch<'_>,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query(
        "UPDATE tasks
            SET title = COALESCE($2, title),
                description = COALESCE($3, description),
                status = COALESCE($4, status),
                priority = COALESCE($5, priority),
                updated_at = now()
          WHERE id = $1",
    )
    .bind(id)
    .bind(patch.title)
    .bind(patch.description)
    .bind(patch.status)
    .bind(patch.priority)
    .execute(db)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Must run inside a transaction; released automatically at commit/rollback.
pub async fn lock_limits<'e>(db: impl PgExecutor<'e>) -> Result<(), sqlx::Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(TASK_LIMITS_LOCK_KEY)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn count_all<'e>(db: impl PgExecutor<'e>) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar("SELECT count(*) FROM tasks")
        .fetch_one(db)
        .await
}

/// Tasks assigned to `assignee_id`, not counting the ids in `exclude`.
pub async fn count_assigned_excluding<'e>(
    db: impl PgExecutor<'e>,
    assignee_id: Uuid,
    exclude: &[Uuid],
) -> Result<i64, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT count(*) FROM tasks WHERE assigned_to_id = $1 AND NOT (id = ANY($2))",
    )
    .bind(assignee_id)
    .bind(exclude)
    .fetch_one(db)
    .await
}
