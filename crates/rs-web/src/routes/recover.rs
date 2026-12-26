use super::create::check_new_passwords;
use super::sign_in::game_password;
use crate::app::{App, AppError};
use axum::Form;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::Html;
use minijinja::context;
use rs_db::validate_name;
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;

/// Wrong codes an IP may give, here or at the game's login (the same
/// count), before it's refused for [`FAILURE_WINDOW_SECS`].
const MAX_FAILURES: i64 = 5;
const FAILURE_WINDOW_SECS: i32 = 60;

#[derive(Deserialize)]
pub struct RecoverForm {
    #[serde(default)]
    username: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    password: String,
    #[serde(default)]
    password2: String,
}

pub async fn form(State(app): State<Arc<App>>) -> Result<Html<String>, AppError> {
    app.templates.render("views/recover/form.html", context! {})
}

/// The code as staff read it out, however it was typed: `abcd efgh-jklm`
/// is `ABCDEFGHJKLM`.
pub(super) fn typed_code(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Sets a new password with the code staff gave the player.
pub async fn submit(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(form): Form<RecoverForm>,
) -> Result<Html<String>, AppError> {
    const WRONG: &str = "That username and code don't match a password reset. \
                         Check the code. If it's more than 3 days old, send a new recovery request.";
    let ip = app.client_ip(&headers, peer);
    let username = form.username.clone();
    let refill = |error: &str| {
        app.templates
            .render("views/recover/form.html", context! { error, username })
    };
    if let Err(error) = check_new_passwords(&form.password, &form.password2) {
        return refill(&error);
    }
    let Ok(name) = validate_name(&form.username) else {
        return refill(WRONG);
    };
    // Counted as wrong until it's found right.
    let Some(attempt) = app
        .db
        .claim_login_attempt(ip, FAILURE_WINDOW_SECS, MAX_FAILURES)
        .await?
    else {
        return refill(
            "Too many incorrect attempts from your address. Please wait a minute and try again.",
        );
    };
    let Some(reset) = app.db.password_reset(name.hash).await? else {
        return refill(WRONG);
    };
    let code = typed_code(&form.code);
    let code_hash = reset.code_hash.clone();
    let password = game_password(&form.password);
    let checked = app
        .with_passwords(move |p| p.verify(&code, &code_hash).then(|| p.hash(&password)))
        .await?;
    let password_hash = match checked {
        None => return refill(WRONG),
        Some(None) => return Err(anyhow::anyhow!("password hashing failed").into()),
        Some(Some(hash)) => hash,
    };
    app.db.forgive_login_attempt(attempt).await?;
    if !app
        .db
        .redeem_password_reset(name.hash, &reset.code_hash, &password_hash)
        .await?
    {
        return refill(WRONG);
    }
    info!(
        "{} set a new password with a reset code from {}",
        reset.display_name, ip
    );
    app.templates.render(
        "views/recover/done.html",
        context! { username => reset.display_name },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_are_typed_loosely() {
        assert_eq!(typed_code(" abcd-EFGH jklm\n"), "ABCDEFGHJKLM");
        assert_eq!(typed_code("ABCDEFGHJKLM"), "ABCDEFGHJKLM");
    }
}
