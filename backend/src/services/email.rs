//! Development mail transport. "Sending" an email writes it to the
//! `email_logs` table (readable via `GET /dev/email-logs/latest`) and logs it
//! to the console. A real SMTP transport would replace this function only.

use sqlx::PgExecutor;

use crate::{error::AppResult, models::User, repo};

pub const VERIFICATION_SUBJECT: &str = "Your Task Manager verification code";

pub async fn send_verification_code<'e>(
    db: impl PgExecutor<'e>,
    user: &User,
    code: &str,
    ttl_seconds: i64,
    log_code_to_console: bool,
) -> AppResult<()> {
    let body = format!(
        "Hi {name},\n\nYour verification code is: {code}\n\n\
         It expires in {ttl} and can be used only once. \
         If you did not try to sign in, you can ignore this email.",
        name = user.full_name,
        ttl = human_duration(ttl_seconds),
    );

    repo::email_logs::insert(db, Some(user.id), &user.email, VERIFICATION_SUBJECT, &body).await?;

    if log_code_to_console {
        tracing::info!(to = %user.email, %code, "[dev mail] verification code sent");
    } else {
        tracing::info!(to = %user.email, "verification email sent");
    }
    Ok(())
}

fn human_duration(seconds: i64) -> String {
    match seconds {
        s if s >= 60 && s % 60 == 0 => {
            let m = s / 60;
            format!("{m} minute{}", if m == 1 { "" } else { "s" })
        }
        s => format!("{s} seconds"),
    }
}

#[cfg(test)]
mod tests {
    use super::human_duration;

    #[test]
    fn formats_durations() {
        assert_eq!(human_duration(300), "5 minutes");
        assert_eq!(human_duration(60), "1 minute");
        assert_eq!(human_duration(90), "90 seconds");
    }
}
