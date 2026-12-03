use crate::app::{App, AppError};
use rs_db::{AppealLogin, is_typeable_password, validate_name};
use serde::Deserialize;
use std::net::IpAddr;

/// Wrong passwords an IP may give, on the website or at the game's login
/// (the same count), before it's refused for [`FAILURE_WINDOW_SECS`].
const MAX_FAILURES: i64 = 5;
const FAILURE_WINDOW_SECS: i32 = 60;

#[derive(Deserialize)]
pub struct SignIn {
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
}

/// A password as the game's login block hands it on, which is the only form
/// the game ever checks or stores. From 647 the login block lowercases the
/// password it reads (`LoginBlock::decode` in `rs-protocol`), so a hash made
/// from what was typed here, with its capitals, could never match what a
/// player types at the game; and the game's own hashes are of the lowercase.
/// Before 647 the game keeps the password as typed.
pub fn game_password(password: &str) -> String {
    if cfg!(since_647) {
        password.to_lowercase()
    } else {
        password.to_owned()
    }
}

/// What [`sign_in`] says to a wrong username or password.
pub const WRONG: &str = "Invalid username or password.";

/// The player whose username and password these are, or what to say.
/// Wrong passwords count against the IP alongside the game's own logins,
/// so this can't be used to guess passwords faster than the game allows.
pub async fn sign_in(
    app: &App,
    form: &SignIn,
    ip: IpAddr,
) -> Result<Result<(u64, AppealLogin), &'static str>, AppError> {
    let Ok(name) = validate_name(&form.username) else {
        return Ok(Err(WRONG));
    };
    // Counted as wrong until it's found right.
    let Some(attempt) = app
        .db
        .claim_login_attempt(ip, FAILURE_WINDOW_SECS, MAX_FAILURES)
        .await?
    else {
        return Ok(Err(
            "Too many incorrect logins from your address. Please wait a minute and try again.",
        ));
    };
    // Nobody's password is one the game's login screen couldn't type.
    if !is_typeable_password(&form.password) {
        return Ok(Err(WRONG));
    }
    let Some(login) = app.db.appeal_login(name.hash).await? else {
        return Ok(Err(WRONG));
    };
    let password = game_password(&form.password);
    let hash = login.password_hash.clone();
    if !app
        .with_passwords(move |p| p.verify(&password, &hash))
        .await?
    {
        return Ok(Err(WRONG));
    }
    app.db.forgive_login_attempt(attempt).await?;
    Ok(Ok((name.hash, login)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_db::Passwords;

    /// The password the game's login block hands on for what a player
    /// typed (`LoginBlock::decode`): lowercase from 647.
    fn from_the_login_block(typed: &str) -> String {
        if cfg!(since_647) {
            typed.to_lowercase()
        } else {
            typed.to_owned()
        }
    }

    #[test]
    fn the_website_checks_a_password_the_way_the_games_login_does() {
        let passwords = Passwords::new("pepper");
        // An account the game registered with "Qa647cPassw0rd".
        let stored = passwords
            .hash(&from_the_login_block("Qa647cPassw0rd"))
            .unwrap();
        assert!(passwords.verify(&game_password("Qa647cPassw0rd"), &stored));
        assert!(!passwords.verify(&game_password("Qa647cPassw0rd!"), &stored));
    }

    #[test]
    fn a_password_set_on_the_website_logs_in_at_the_game() {
        let passwords = Passwords::new("pepper");
        let set_here = passwords.hash(&game_password("Hunter2Hunter")).unwrap();
        assert!(passwords.verify(&from_the_login_block("Hunter2Hunter"), &set_here));
    }
}
