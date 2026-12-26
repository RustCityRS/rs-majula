//! The 2011 site's login (`m=weblogin`). runescape.com kept a player logged
//! in across its pages with a cookie named `session`, which the login form
//! cleared before a new login (its 1 May 2011 response headers); here that
//! cookie carries a signed token naming the player.

use crate::app::{App, AppError};
use crate::token::SignInTokens;
use axum::http::{HeaderMap, HeaderValue, header};
use rs_db::AppealLogin;

/// The cookie's name, as in 2011.
pub const COOKIE: &str = "session";

/// Signed ahead of every session token.
const PURPOSE: &[u8] = b"rs-web 2011 session\0";

/// How long a login lasts without "remember login": the cookie itself ends
/// when the browser closes.
pub const SESSION_SECS: u64 = 12 * 60 * 60;

/// How long a remembered login lasts.
pub const REMEMBER_SECS: u64 = 30 * 24 * 60 * 60;

/// The tokens behind the cookie, under a key made from the server's pepper
/// so a login outlives a restart of the site.
pub fn tokens(pepper: &str) -> SignInTokens {
    SignInTokens::derived(pepper, PURPOSE)
}

/// The `session` cookie's value, if the browser sent one.
pub fn cookie(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, _)| *name == COOKIE)
        .map(|(_, value)| value.trim())
        .filter(|value| !value.is_empty())
}

/// The player this browser is logged in as, if its cookie still holds: it
/// names their row, hasn't run out, and was issued under the password they
/// still have.
pub async fn logged_in(app: &App, headers: &HeaderMap) -> Result<Option<AppealLogin>, AppError> {
    let Some(token) = cookie(headers) else {
        return Ok(None);
    };
    let Some(id) = app.sessions.claimed(token) else {
        return Ok(None);
    };
    let login = app.db.login_by_id(id).await?;
    Ok(login.filter(|l| app.sessions.check(token, l.id, &l.password_hash)))
}

/// The `Set-Cookie` that logs `login` in. Without `remember` it's a cookie
/// for this browser session only.
pub fn set_cookie(app: &App, login: &AppealLogin, remember: bool) -> HeaderValue {
    let secs = if remember {
        REMEMBER_SECS
    } else {
        SESSION_SECS
    };
    let token = app.sessions.issue_for(login.id, &login.password_hash, secs);
    let max_age = if remember {
        format!("; Max-Age={secs}")
    } else {
        String::new()
    };
    cookie_header(app, &token, &max_age)
}

/// The `Set-Cookie` that logs out.
pub fn clear_cookie(app: &App) -> HeaderValue {
    cookie_header(app, "", "; Max-Age=0")
}

fn cookie_header(app: &App, value: &str, max_age: &str) -> HeaderValue {
    let secure = if app.site.https { "; Secure" } else { "" };
    HeaderValue::from_str(&format!(
        "{COOKIE}={value}; Path=/; HttpOnly; SameSite=Lax{secure}{max_age}"
    ))
    .expect("a token is hex")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(cookies: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for c in cookies {
            headers.append(header::COOKIE, HeaderValue::from_str(c).unwrap());
        }
        headers
    }

    #[test]
    fn finds_the_session_cookie_among_others() {
        assert_eq!(cookie(&headers(&["session=abc"])), Some("abc"));
        assert_eq!(
            cookie(&headers(&["settings=x; session=abc; g=1"])),
            Some("abc")
        );
        assert_eq!(
            cookie(&headers(&["settings=x", "session=abc"])),
            Some("abc")
        );
        assert_eq!(cookie(&headers(&["sessions=abc; xsession=d"])), None);
        assert_eq!(cookie(&headers(&["session="])), None);
        assert_eq!(cookie(&headers(&[])), None);
    }
}
