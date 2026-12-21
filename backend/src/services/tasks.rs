use std::collections::HashSet;

use uuid::Uuid;

use crate::{
    dto::{
        AssignTasksRequest, AssignTasksResponse, CreateTaskRequest, MyTasksPayload,
        MyTasksResponse, MyTasksUser, TaskResponse, TaskSummary, UpdateTaskRequest,
    },
    error::{AppError, AppResult},
    models::User,
    repo::{
        self,
        tasks::{NewTask, TaskPatch},
    },
    services::auth::normalize_email,
    state::AppState,
};

const MAX_TITLE_CHARS: usize = 200;
const MAX_DESCRIPTION_CHARS: usize = 2000;
const MAX_TASKS_PER_ASSIGNMENT: usize = 100;

fn validate_title(title: &str) -> AppResult<&str> {
    let title = title.trim();
    if title.is_empty() {
        return Err(AppError::BadRequest("Title is required".into()));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(AppError::BadRequest(format!(
            "Title must be at most {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(title)
}

fn validate_description(description: Option<&str>) -> AppResult<Option<&str>> {
    let description = description.map(str::trim).filter(|d| !d.is_empty());
    if description.is_some_and(|d| d.chars().count() > MAX_DESCRIPTION_CHARS) {
        return Err(AppError::BadRequest(format!(
            "Description must be at most {MAX_DESCRIPTION_CHARS} characters"
        )));
    }
    Ok(description)
}

/// Admin only (enforced by the `AdminUser` extractor in the route).
/// Rejected with 409 once `MAX_TASKS` tasks exist.
pub async fn create(
    state: &AppState,
    admin: &User,
    req: CreateTaskRequest,
) -> AppResult<TaskResponse> {
    let title = validate_title(&req.title)?;
    let description = validate_description(req.description.as_deref())?;

    let mut tx = state.db.begin().await?;
    if let Some(max) = state.config.max_tasks {
        repo::tasks::lock_limits(&mut *tx).await?;
        let existing = repo::tasks::count_all(&mut *tx).await?;
        if existing >= max {
            return Err(AppError::Conflict(format!(
                "Task limit reached: at most {max} tasks can be created, and {existing} already exist."
            )));
        }
    }

    let task = repo::tasks::insert(
        &mut *tx,
        &NewTask {
            title,
            description,
            status: req.status,
            priority: req.priority,
            created_by_id: admin.id,
        },
    )
    .await?;
    tx.commit().await?;
    Ok(task.into())
}

pub async fn list_all(state: &AppState) -> AppResult<Vec<TaskResponse>> {
    let tasks = repo::tasks::list_all(&state.db).await?;
    Ok(tasks.into_iter().map(Into::into).collect())
}

/// Assigns tasks to one user in a single transaction, then invalidates the
/// cache of the new assignee and of everyone who lost a task. All-or-nothing:
/// rejected with 409 if the assignee would exceed `MAX_TASKS_PER_ASSIGNEE`.
pub async fn assign(state: &AppState, req: AssignTasksRequest) -> AppResult<AssignTasksResponse> {
    let mut seen = HashSet::new();
    let task_ids: Vec<Uuid> = req
        .task_ids
        .into_iter()
        .filter(|id| seen.insert(*id))
        .collect();
    if task_ids.is_empty() {
        return Err(AppError::BadRequest("task_ids must not be empty".into()));
    }
    if task_ids.len() > MAX_TASKS_PER_ASSIGNMENT {
        return Err(AppError::BadRequest(format!(
            "At most {MAX_TASKS_PER_ASSIGNMENT} tasks can be assigned at once"
        )));
    }

    let email = normalize_email(&req.assignee_email);
    let assignee = repo::users::find_by_email(&state.db, &email)
        .await?
        .ok_or_else(|| AppError::NotFound(format!("No user with email {email}")))?;

    let mut tx = state.db.begin().await?;
    // Lock order is always advisory lock -> task rows, so this cannot deadlock.
    if state.config.max_tasks_per_assignee.is_some() {
        repo::tasks::lock_limits(&mut *tx).await?;
    }
    let current = repo::tasks::lock_assignees(&mut *tx, &task_ids).await?;
    if current.len() != task_ids.len() {
        let found: HashSet<Uuid> = current.iter().map(|(id, _)| *id).collect();
        let missing: Vec<String> = task_ids
            .iter()
            .filter(|id| !found.contains(id))
            .map(Uuid::to_string)
            .collect();
        return Err(AppError::NotFound(format!(
            "Tasks not found: {}",
            missing.join(", ")
        )));
    }

    if let Some(max) = state.config.max_tasks_per_assignee {
        // Tasks in this batch that the assignee already holds are not new.
        let others =
            repo::tasks::count_assigned_excluding(&mut *tx, assignee.id, &task_ids).await?;
        let already_in_batch = current
            .iter()
            .filter(|(_, prev)| *prev == Some(assignee.id))
            .count() as i64;
        let would_have = others + task_ids.len() as i64;
        if would_have > max {
            return Err(AppError::Conflict(format!(
                "Assignment limit reached: {name} can have at most {max} assigned tasks. \
                 They have {current_count} now; this would make {would_have}.",
                name = assignee.full_name,
                current_count = others + already_in_batch,
            )));
        }
    }

    repo::tasks::set_assignee(&mut *tx, &task_ids, assignee.id).await?;
    tx.commit().await?;

    let previous_assignees = current.into_iter().filter_map(|(_, prev)| prev);
    state
        .cache
        .invalidate(previous_assignees.chain([assignee.id]))
        .await;

    let tasks = repo::tasks::list_by_ids(&state.db, &task_ids).await?;
    Ok(AssignTasksResponse {
        message: format!("Assigned {} task(s) to {}", tasks.len(), assignee.email),
        assigned_to: assignee.email,
        tasks: tasks.into_iter().map(Into::into).collect(),
    })
}

/// Admins may change any field. The assignee may change only the status of
/// their own task. Invalidates the assignee's cached list.
pub async fn update(
    state: &AppState,
    actor: &User,
    task_id: Uuid,
    req: UpdateTaskRequest,
) -> AppResult<TaskResponse> {
    if req.is_empty() {
        return Err(AppError::BadRequest("Nothing to update".into()));
    }

    let task = repo::tasks::find_by_id(&state.db, task_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Task not found".into()))?;

    if !actor.is_admin() {
        if task.assigned_to_id != Some(actor.id) {
            return Err(AppError::Forbidden(
                "You can only update tasks assigned to you".into(),
            ));
        }
        if req.changes_more_than_status() {
            return Err(AppError::Forbidden(
                "Staff users can only change the status of a task".into(),
            ));
        }
    }

    let title = req.title.as_deref().map(validate_title).transpose()?;
    let description = match req.description.as_deref() {
        Some(d) => Some(validate_description(Some(d))?.unwrap_or("")),
        None => None,
    };

    repo::tasks::update(
        &state.db,
        task_id,
        &TaskPatch {
            title,
            description,
            status: req.status,
            priority: req.priority,
        },
    )
    .await?;

    state.cache.invalidate(task.assigned_to_id).await;

    let updated = repo::tasks::find_by_id(&state.db, task_id)
        .await?
        .ok_or_else(|| AppError::NotFound("Task not found".into()))?;
    Ok(updated.into())
}

/// Tasks assigned to `user`, served from the per-user cache when possible.
pub async fn view_my_tasks(state: &AppState, user: &User) -> AppResult<MyTasksResponse> {
    if let Some(payload) = state.cache.get::<MyTasksPayload>(user.id).await {
        return Ok(MyTasksResponse::new(payload, true));
    }

    let tasks = repo::tasks::list_for_assignee(&state.db, user.id).await?;
    let payload = MyTasksPayload {
        user: MyTasksUser {
            email: user.email.clone(),
            full_name: user.full_name.clone(),
            role: user.role,
        },
        summary: TaskSummary {
            total_assigned_tasks: tasks.len(),
        },
        tasks: tasks.into_iter().map(Into::into).collect(),
    };
    state.cache.set(user.id, &payload).await;
    Ok(MyTasksResponse::new(payload, false))
}
