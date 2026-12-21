//! Request and response bodies: the public JSON contract of the API.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::models::{EmailLog, Role, TaskPriority, TaskStatus, TaskWithAssignee, User};

// ---------- users ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserResponse {
    pub id: Uuid,
    pub full_name: String,
    pub email: String,
    pub role: Role,
    pub created_at: DateTime<Utc>,
}

impl From<&User> for UserResponse {
    fn from(u: &User) -> Self {
        Self {
            id: u.id,
            full_name: u.full_name.clone(),
            email: u.email.clone(),
            role: u.role,
            created_at: u.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct SeedResponse {
    pub message: String,
    pub users: Vec<UserResponse>,
}

// ---------- auth ----------

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResponse {
    pub login_challenge_id: Uuid,
    pub expires_at: DateTime<Utc>,
    pub message: String,
}

#[derive(Debug, Deserialize)]
pub struct VerifyTwoFactorRequest {
    pub login_challenge_id: Uuid,
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct TokenResponse {
    pub access_token: String,
    pub token_type: &'static str,
    pub expires_in: i64,
    pub user: UserResponse,
}

// ---------- tasks ----------

#[derive(Debug, Deserialize)]
pub struct CreateTaskRequest {
    pub title: String,
    pub description: Option<String>,
    #[serde(default)]
    pub priority: TaskPriority,
    #[serde(default)]
    pub status: TaskStatus,
}

#[derive(Debug, Deserialize)]
pub struct AssignTasksRequest {
    pub task_ids: Vec<Uuid>,
    pub assignee_email: String,
}

#[derive(Debug, Default, Deserialize)]
pub struct UpdateTaskRequest {
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<TaskStatus>,
    pub priority: Option<TaskPriority>,
}

impl UpdateTaskRequest {
    pub fn is_empty(&self) -> bool {
        self.title.is_none()
            && self.description.is_none()
            && self.status.is_none()
            && self.priority.is_none()
    }

    /// True when the patch touches anything other than `status`.
    pub fn changes_more_than_status(&self) -> bool {
        self.title.is_some() || self.description.is_some() || self.priority.is_some()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskResponse {
    pub id: Uuid,
    pub title: String,
    pub status: TaskStatus,
    pub priority: TaskPriority,
    /// Email of the assignee, if any.
    pub assigned_to: Option<String>,
    pub description: Option<String>,
    pub created_by_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<TaskWithAssignee> for TaskResponse {
    fn from(t: TaskWithAssignee) -> Self {
        Self {
            id: t.id,
            title: t.title,
            status: t.status,
            priority: t.priority,
            assigned_to: t.assigned_to_email,
            description: t.description,
            created_by_id: t.created_by_id,
            created_at: t.created_at,
            updated_at: t.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct AssignTasksResponse {
    pub message: String,
    pub assigned_to: String,
    pub tasks: Vec<TaskResponse>,
}

/// Validation-flow limits; `null` means unlimited.
#[derive(Debug, Serialize)]
pub struct TaskLimitsResponse {
    pub max_tasks: Option<i64>,
    pub max_tasks_per_assignee: Option<i64>,
}

// ---------- view-my-tasks ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksUser {
    pub email: String,
    pub full_name: String,
    pub role: Role,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskSummary {
    pub total_assigned_tasks: usize,
}

/// The cacheable part of the view-my-tasks response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksPayload {
    pub user: MyTasksUser,
    pub tasks: Vec<TaskResponse>,
    pub summary: TaskSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheInfo {
    pub hit: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MyTasksResponse {
    pub user: MyTasksUser,
    pub tasks: Vec<TaskResponse>,
    pub summary: TaskSummary,
    pub cache: CacheInfo,
}

impl MyTasksResponse {
    pub fn new(payload: MyTasksPayload, hit: bool) -> Self {
        Self {
            user: payload.user,
            tasks: payload.tasks,
            summary: payload.summary,
            cache: CacheInfo { hit },
        }
    }
}

// ---------- dev ----------

#[derive(Debug, Serialize)]
pub struct EmailLogResponse {
    pub id: Uuid,
    pub to_email: String,
    pub subject: String,
    pub body: String,
    /// The one-time code parsed out of the email body, for convenience.
    pub verification_code: Option<String>,
    pub created_at: DateTime<Utc>,
}

impl From<EmailLog> for EmailLogResponse {
    fn from(e: EmailLog) -> Self {
        Self {
            verification_code: crate::services::two_factor::extract_code(&e.body),
            id: e.id,
            to_email: e.to_email,
            subject: e.subject,
            body: e.body,
            created_at: e.created_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub message: String,
}
