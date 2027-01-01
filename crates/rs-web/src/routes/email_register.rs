//! The May 2011 email registration pages, secure.runescape.com's
//! `m=email-register/` (kept under `/secure/` like the archived site). The
//! 647 lobby links them by the status it shows (proc clientscript_2999), and "Email
//! Help" (www.runescape.com/email_registration.ws, 20110515145009) describes
//! them: "When you register your email address ... you will be sent a code
//! to enter on this page."
//!
//! - `set_address.ws` and `change_settings.ws` need a login: logged out, both
//!   answered 302 to the Secure Login with `mod=email-register&ssl=1&
//!   expired=0&dest=<page>` (20110302013806, 20110302013842).
//! - `enter_code.ws` needed none: the plain "Jagex Ltd." page "Email
//!   Verification" (20110302013918) takes the address and the code and posts
//!   them to `submit_code.ws`.
//! - `resend_codes.ws?type=address` ("If you need us to send new codes to
//!   you") needs a login too (secure.jagex.com 20091224043930).
//!
//! The status is the one the lobby and the bank read
//! (`account_details.email_status`); a change shows at the next login.

use crate::app::{App, AppError};
use crate::routes::recover::typed_code;
use crate::session;
use axum::Form;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use minijinja::context;
use rs_db::{AppealLogin, EmailRegistration, code_from_bits, email_status};
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::{info, warn};

/// How long a code lasts. 2011's emails showed an expiry date
/// (enter_code.ws: "before the expiry date shown in the email"), but no
/// source gives how long: unsourced.
pub const CODE_HOURS: i32 = 48;
/// The least time between two codes for one account (unsourced).
pub const RESEND_SECS: i64 = 60;
/// Groups of 4 in a code, as `XXXX-XXXX-XXXX` (2011's format is unsourced).
const CODE_GROUPS: usize = 3;
/// The longest address taken (RFC 5321's limit on a path).
pub const MAX_EMAIL_LEN: usize = 254;
/// Wrong codes an address may give, here or at the game's login (the same
/// count), before it's "temporarily blocked from submitting any more"
/// (enter_code.ws) for [`FAILURE_WINDOW_SECS`]. The numbers are unsourced.
const MAX_FAILURES: i64 = 5;
const FAILURE_WINDOW_SECS: i32 = 60;
/// The most accounts one address's code is tried against.
const MAX_CANDIDATES: i64 = 5;

/// What the 2011 Create Account screen allowed in an address
/// (proc create_keyboard_handler's email characters).
const EMAIL_CHARS: &str =
    "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!#$%&'*+-/=?^_.{}~@";

/// An address the 2011 client would have taken: its characters, one `@`
/// with something on each side, and a dot in the domain.
pub fn valid_email(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && address.len() <= MAX_EMAIL_LEN
        && address.chars().all(|c| EMAIL_CHARS.contains(c))
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

/// A new code, as `XXXX-XXXX-XXXX`, from the letters a reset code uses (no
/// 0/O or 1/I to mix up).
pub fn new_code() -> anyhow::Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| anyhow::anyhow!("no randomness: {e}"))?;
    Ok(code_from_bits(u128::from_le_bytes(bytes), CODE_GROUPS))
}

/// Why a code couldn't be sent, as the page says it.
pub enum NotSent {
    /// No mail service is set up, or it refused: the page says try later.
    Mail,
    /// A code went out less than [`RESEND_SECS`] ago.
    TooSoon,
}

impl NotSent {
    pub fn says(&self) -> &'static str {
        match self {
            Self::Mail => "Sorry, we couldn't send you an email just now. Please try again later.",
            Self::TooSoon => {
                "A code was sent to you less than a minute ago. Please check your email, or wait a minute and try again."
            }
        }
    }
}

/// Emails `address` a new code and notes it as waiting for `player_id`.
/// The code is stored only once the mail service has taken the email, so a
/// code that never left is never waited for. Any earlier code stops working.
pub async fn send_code(
    app: &App,
    player_id: i64,
    display_name: &str,
    address: &str,
    sent_secs_ago: Option<i64>,
) -> Result<Result<(), NotSent>, AppError> {
    if sent_secs_ago.is_some_and(|secs| secs < RESEND_SECS) {
        return Ok(Err(NotSent::TooSoon));
    }
    let Some(mail) = &app.mail else {
        warn!("No RS_RESEND_API_KEY: couldn't send {display_name} an email registration code");
        return Ok(Err(NotSent::Mail));
    };
    let code = new_code()?;
    let typed = typed_code(&code);
    let Some(code_hash) = app.with_passwords(move |p| p.hash(&typed)).await? else {
        return Err(anyhow::anyhow!("hashing a code failed").into());
    };
    let expiry = app.db.email_code_expiry(CODE_HOURS).await?;
    let body = app.templates.render_text(
        "views/email_register/code_email.txt",
        context! { name => display_name, address, code, expires => expiry.says },
    )?;
    if let Err(e) = mail
        .send(address, "Your RuneScape email registration code", &body)
        .await
    {
        warn!("Couldn't send {display_name} an email registration code: {e:#}");
        return Ok(Err(NotSent::Mail));
    }
    app.db
        .begin_email_registration(player_id, address, &code_hash, expiry.until)
        .await?;
    info!("Sent {display_name} an email registration code");
    Ok(Ok(()))
}

/// The page's view of a registration.
fn view(reg: &EmailRegistration) -> minijinja::Value {
    context! {
        status => reg.status,
        email => reg.email.clone(),
        pending => reg.pending.clone(),
        registered => reg.status == email_status::REGISTERED,
        waiting => reg.pending.is_some() && reg.code_hash.is_some(),
    }
}

/// The logged-in player and their registration, or the 2011 Secure Login
/// for module email-register to come back to `dest`.
async fn player(
    app: &App,
    headers: &HeaderMap,
    dest: &str,
) -> Result<Result<(AppealLogin, EmailRegistration), Response>, AppError> {
    let login = session::logged_in(app, headers).await?;
    let found = match login {
        Some(login) => app
            .db
            .email_registration(login.id)
            .await?
            .map(|reg| (login, reg)),
        None => None,
    };
    Ok(found.ok_or_else(|| {
        found_at(&format!(
            "/secure/m=weblogin/loginform.ws?mod=email-register&ssl=1&expired=0&dest={dest}"
        ))
    }))
}

fn found_at(url: &str) -> Response {
    let mut response = StatusCode::FOUND.into_response();
    if let Ok(value) = HeaderValue::from_str(url) {
        response.headers_mut().insert(header::LOCATION, value);
    }
    response
}

/// A signed-in page in the main site's frame.
fn render(
    app: &App,
    page: &str,
    login: &AppealLogin,
    reg: &EmailRegistration,
    message: Option<&str>,
    error: Option<&str>,
) -> Result<Response, AppError> {
    Ok(app
        .templates
        .render(
            &format!("views/email_register/{page}.html"),
            context! {
                user => &login.display_name,
                reg => view(reg),
                message,
                error,
                code_hours => CODE_HOURS,
            },
        )?
        .into_response())
}

pub async fn set_address_form(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let (login, reg) = match player(&app, &headers, "set_address.ws").await? {
        Ok(found) => found,
        Err(to_login) => return Ok(to_login),
    };
    render(&app, "set_address", &login, &reg, None, None)
}

#[derive(Deserialize)]
pub struct AddressForm {
    #[serde(default)]
    email: String,
    #[serde(default)]
    email2: String,
}

/// Messages from the 2011 Create Account screen's email checks
/// (proc create_go), the nearest 2011 wording for the same mistakes.
pub mod says {
    pub const NO_EMAIL: &str = "Please enter your Email address here.";
    pub const BAD_EMAIL: &str = "Please enter a valid Email address.";
    pub const NO_EMAIL2: &str = "Please enter your Email address again here.";
    pub const MISMATCH: &str = "Please ensure both Email addresses match.";
}

/// Checks an address typed twice, as the 2011 Create Account screen did.
pub fn check_address(email: &str, email2: &str) -> Result<(), &'static str> {
    if email.is_empty() {
        Err(says::NO_EMAIL)
    } else if !valid_email(email) {
        Err(says::BAD_EMAIL)
    } else if email2.is_empty() {
        Err(says::NO_EMAIL2)
    } else if !email.eq_ignore_ascii_case(email2) {
        Err(says::MISMATCH)
    } else {
        Ok(())
    }
}

/// What a page says once a code is on its way to `address`.
fn code_sent(address: &str) -> String {
    format!(
        "A code has been sent to {address}. To register this address, enter it and the code on the Enter Code page."
    )
}

pub async fn set_address(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Form(form): Form<AddressForm>,
) -> Result<Response, AppError> {
    let (login, reg) = match player(&app, &headers, "set_address.ws").await? {
        Ok(found) => found,
        Err(to_login) => return Ok(to_login),
    };
    let email = form.email.trim();
    if let Err(error) = check_address(email, form.email2.trim()) {
        return render(&app, "set_address", &login, &reg, None, Some(error));
    }
    match send_code(
        &app,
        login.id,
        &login.display_name,
        email,
        reg.sent_secs_ago,
    )
    .await?
    {
        Ok(()) => {
            let reg = app.db.email_registration(login.id).await?.unwrap_or(reg);
            let message = code_sent(email);
            render(&app, "set_address", &login, &reg, Some(&message), None)
        }
        Err(not_sent) => render(
            &app,
            "set_address",
            &login,
            &reg,
            None,
            Some(not_sent.says()),
        ),
    }
}

pub async fn change_settings_form(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let (login, reg) = match player(&app, &headers, "change_settings.ws").await? {
        Ok(found) => found,
        Err(to_login) => return Ok(to_login),
    };
    render(&app, "change_settings", &login, &reg, None, None)
}

/// A page in the plain "Jagex Ltd." frame enter_code.ws used.
fn plain(
    app: &App,
    page: &str,
    address: &str,
    message: Option<&str>,
    error: Option<&str>,
) -> Result<Response, AppError> {
    Ok(app
        .templates
        .render(
            &format!("views/email_register/{page}.html"),
            context! { address, message, error },
        )?
        .into_response())
}

/// `enter_code.ws`: open to anyone, as in 2011.
pub async fn enter_code_form(State(app): State<Arc<App>>) -> Result<Response, AppError> {
    plain(&app, "enter_code", "", None, None)
}

#[derive(Deserialize)]
pub struct CodeForm {
    #[serde(default)]
    address: String,
    #[serde(default)]
    code: String,
}

/// `submit_code.ws`: registers the address a code was sent to. Its pages
/// were never captured; what they say is unsourced.
pub async fn submit_code(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(form): Form<CodeForm>,
) -> Result<Response, AppError> {
    const WRONG: &str = "That code does not match the one we sent to that address, or it has \
                         expired. Please check the address and the code and try again.";
    const BLOCKED: &str = "You have submitted too many invalid codes. Please wait a minute \
                           before trying again.";
    let address = form.address.trim();
    if address.is_empty() || form.code.trim().is_empty() {
        let error = "Please enter your email address and the code we sent you.";
        return plain(&app, "enter_code", address, None, Some(error));
    }
    let ip = app.client_ip(&headers, peer);
    let Some(attempt) = app
        .db
        .claim_login_attempt(ip, FAILURE_WINDOW_SECS, MAX_FAILURES)
        .await?
    else {
        return plain(&app, "enter_code", address, None, Some(BLOCKED));
    };
    let candidates = if address.len() <= MAX_EMAIL_LEN {
        app.db.pending_email_codes(address, MAX_CANDIDATES).await?
    } else {
        Vec::new()
    };
    let typed = typed_code(&form.code);
    let hashes: Vec<String> = candidates.iter().map(|c| c.code_hash.clone()).collect();
    let matched = app
        .with_passwords(move |p| hashes.iter().position(|h| p.verify(&typed, h)))
        .await?;
    let Some(found) = matched.map(|i| &candidates[i]) else {
        return plain(&app, "enter_code", address, None, Some(WRONG));
    };
    app.db.forgive_login_attempt(attempt).await?;
    let Some(registered) = app
        .db
        .confirm_email(found.player_id, &found.code_hash)
        .await?
    else {
        // A newer code was sent in the meantime.
        return plain(&app, "enter_code", address, None, Some(WRONG));
    };
    info!("{} registered their email address", found.display_name);
    let message = format!(
        "Thank you. The email address {registered} is now registered to the account {}.",
        found.display_name
    );
    plain(&app, "submit_code", &registered, Some(&message), None)
}

/// `resend_codes.ws?type=address`: a new code for the address waiting for
/// one. What it showed after login was never captured: unsourced.
pub async fn resend_codes(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let (login, reg) = match player(&app, &headers, "resend_codes.ws").await? {
        Ok(found) => found,
        Err(to_login) => return Ok(to_login),
    };
    let Some(pending) = reg.pending.clone() else {
        let message = "There is no email address waiting for a code on your account. \
                       To register one, go to the Email Registration page.";
        return plain(&app, "resend_codes", "", Some(message), None);
    };
    match send_code(
        &app,
        login.id,
        &login.display_name,
        &pending,
        reg.sent_secs_ago,
    )
    .await?
    {
        Ok(()) => plain(
            &app,
            "resend_codes",
            &pending,
            Some(&code_sent(&pending)),
            None,
        ),
        Err(not_sent) => plain(&app, "resend_codes", &pending, None, Some(not_sent.says())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_as_2011s_client_did() {
        assert!(valid_email("zezima@example.com"));
        assert!(valid_email("Zezima.Fan+rs@mail.example.co.uk"));
        for bad in [
            "",
            "zezima",
            "@example.com",
            "zezima@",
            "zezima@example",
            "a@b@c.com",
            "zez ima@example.com",
            "zezima@.com",
            "zezima@example.com.",
            "zéz@example.com",
        ] {
            assert!(!valid_email(bad), "{bad}");
        }
        assert!(!valid_email(&format!("{}@example.com", "a".repeat(250))));
        assert_eq!(check_address("", ""), Err(says::NO_EMAIL));
        assert_eq!(check_address("zezima", ""), Err(says::BAD_EMAIL));
        assert_eq!(
            check_address("zezima@example.com", ""),
            Err(says::NO_EMAIL2)
        );
        assert_eq!(
            check_address("zezima@example.com", "zezima@example.org"),
            Err(says::MISMATCH)
        );
        assert_eq!(
            check_address("Zezima@Example.com", "zezima@example.com"),
            Ok(())
        );
    }

    #[test]
    fn codes_read_out_like_reset_codes() {
        let code = new_code().unwrap();
        assert_eq!(code.len(), 14);
        assert_eq!(code.matches('-').count(), 2);
        assert_eq!(typed_code(&code).len(), 12);
        assert!(!code.contains(['0', 'O', '1', 'I']));
        assert_ne!(new_code().unwrap(), code);
    }
}
