use crate::{
    auth::password,
    error::AppResult,
    models::{Role, User},
    repo,
    state::AppState,
};

pub struct DemoUser {
    pub full_name: &'static str,
    pub email: &'static str,
    pub password: &'static str,
    pub role: Role,
}

/// Development-only accounts used by the validation workflow.
pub const DEMO_USERS: [DemoUser; 2] = [
    DemoUser {
        full_name: "Admin",
        email: "admin@example.com",
        password: "Admin@12345",
        role: Role::Admin,
    },
    DemoUser {
        full_name: "James Bond",
        email: "jamesbond@example.com",
        password: "Bond@007007",
        role: Role::Staff,
    },
];

/// Creates (or resets) the demo users. Safe to call repeatedly.
pub async fn seed_demo_users(state: &AppState) -> AppResult<Vec<User>> {
    let mut users = Vec::with_capacity(DEMO_USERS.len());
    for demo in &DEMO_USERS {
        let hash = password::hash_password(demo.password.to_owned()).await?;
        let user =
            repo::users::upsert(&state.db, demo.full_name, demo.email, &hash, demo.role).await?;
        users.push(user);
    }
    Ok(users)
}
