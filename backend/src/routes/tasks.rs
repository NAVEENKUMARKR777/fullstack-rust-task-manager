use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::{get, patch, post},
    Json, Router,
};
use uuid::Uuid;

use crate::{
    auth::{AdminUser, AuthUser},
    dto::{
        AssignTasksRequest, AssignTasksResponse, CreateTaskRequest, MyTasksResponse,
        TaskLimitsResponse, TaskResponse, UpdateTaskRequest,
    },
    error::AppResult,
    extract::AppJson,
    services,
    state::AppState,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/tasks", post(create_task).get(list_tasks))
        .route("/tasks/assign", post(assign_tasks))
        .route("/tasks/view-my-tasks", get(view_my_tasks))
        .route("/tasks/limits", get(task_limits))
        .route("/tasks/{id}", patch(update_task))
}

// The auth extractor runs before the body extractor, so a staff user gets
// 403 even for a malformed body.
async fn create_task(
    State(state): State<AppState>,
    AdminUser(admin): AdminUser,
    AppJson(req): AppJson<CreateTaskRequest>,
) -> AppResult<(StatusCode, Json<TaskResponse>)> {
    let task = services::tasks::create(&state, &admin, req).await?;
    Ok((StatusCode::CREATED, Json(task)))
}

async fn list_tasks(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> AppResult<Json<Vec<TaskResponse>>> {
    Ok(Json(services::tasks::list_all(&state).await?))
}

async fn assign_tasks(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
    AppJson(req): AppJson<AssignTasksRequest>,
) -> AppResult<Json<AssignTasksResponse>> {
    Ok(Json(services::tasks::assign(&state, req).await?))
}

async fn update_task(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
    Path(id): Path<Uuid>,
    AppJson(req): AppJson<UpdateTaskRequest>,
) -> AppResult<Json<TaskResponse>> {
    Ok(Json(services::tasks::update(&state, &user, id, req).await?))
}

async fn view_my_tasks(
    State(state): State<AppState>,
    AuthUser(user): AuthUser,
) -> AppResult<Json<MyTasksResponse>> {
    Ok(Json(services::tasks::view_my_tasks(&state, &user).await?))
}

/// Admin only: the configured limits, so the UI can show "5 / 5" counters.
async fn task_limits(
    State(state): State<AppState>,
    AdminUser(_): AdminUser,
) -> Json<TaskLimitsResponse> {
    Json(TaskLimitsResponse {
        max_tasks: state.config.max_tasks,
        max_tasks_per_assignee: state.config.max_tasks_per_assignee,
    })
}
