//! The May 2011 recovery questions pages, secure.runescape.com's
//! `m=recovery_questions/` (kept under `/secure/` like the archived site).
//! The 647 lobby links them from its Player Info tab (proc clientscript_2999):
//! `add_recoveries.ws` to set or change the questions, `cancel_recoveries.ws`
//! to cancel changed ones that haven't taken effect.
//!
//! What 2011 sources say:
//! - Logged out, both pages were a 302 to the Secure Login with
//!   `mod=recovery_questions&ssl=1&expired=0&dest=<page>` (Wayback
//!   20100929141134 and 20100929141248, the login forms they led to).
//! - Account Management (20110513125007): "Set Recovery Questions: Set
//!   recovery questions that can be used to recover a lost password or stolen
//!   account", "Cancel Recovery Questions: Cancel pending recovery
//!   questions", and "you can cancel the pending recovery questions within 14
//!   days (and then change your password)".
//! - Password Support (20110524195008): the form takes "your current
//!   password, new questions and answers", with the button "Submit Questions
//!   & Answers".
//! - Wiki "Recovery questions" (revid 549501): you may not set the same
//!   answer for all of the questions; avoid obvious answers; tell no one.
//! - The lobby (proc clientscript_2999) says what each state means: "Not Set",
//!   "Set" with the date they were last set, and "Changed": "Your new
//!   recovery questions will become active on <date>. If you didn't request
//!   this, cancel it and change your password immediately."
//!
//! The logged-in pages themselves were never archived (only their 302s), so
//! their layout, the number of questions and every message not quoted above
//! are unsourced; see the PR. Answers are kept hashed, as passwords are.

use super::sign_in::{SignIn, WRONG, sign_in};
use crate::app::{App, AppError};
use crate::session;
use axum::Form;
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use minijinja::context;
use rs_db::{AppealLogin, PENDING_DAYS, QUESTIONS, RecoveryQuestionsState};
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;

/// The longest question or answer taken (unsourced).
pub const MAX_CHARS: usize = 100;

/// Messages (unsourced wording, except where the 2011 rule is quoted).
pub mod says {
    pub const MISSING: &str = "Please enter every question and its answer.";
    pub const TOO_LONG: &str = "Questions and answers can be at most 100 characters long.";
    /// "you are not allowed to set the same answer for all of the questions"
    /// (wiki, revid 549501).
    pub const SAME: &str = "You cannot set the same answer for all of the questions.";
    pub const NO_PASSWORD: &str = "Please enter your current password.";
    pub const WRONG_PASSWORD: &str = "The password you entered is incorrect.";
}

/// A question or answer as typed, with stray spaces and control characters
/// gone.
fn tidy(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// An answer as it's hashed and, later, checked: whatever its case or
/// spacing (unsourced; passwords were "not case sensitive" in 2011).
pub fn normal_answer(answer: &str) -> String {
    tidy(answer).to_lowercase()
}

/// The questions as kept, and the answers as they're hashed.
#[derive(Debug, PartialEq, Eq)]
pub struct Prepared {
    pub questions: Vec<String>,
    pub answers: Vec<String>,
}

/// Checks what the form sent: every question and answer filled in, none too
/// long, and not one answer for all of them.
pub fn prepare(
    questions: [&str; QUESTIONS],
    answers: [&str; QUESTIONS],
) -> Result<Prepared, &'static str> {
    let questions: Vec<String> = questions.iter().map(|q| tidy(q)).collect();
    let answers: Vec<String> = answers.iter().map(|a| normal_answer(a)).collect();
    if questions.iter().chain(&answers).any(String::is_empty) {
        return Err(says::MISSING);
    }
    if questions
        .iter()
        .chain(&answers)
        .any(|t| t.chars().count() > MAX_CHARS)
    {
        return Err(says::TOO_LONG);
    }
    if answers.iter().all(|a| *a == answers[0]) {
        return Err(says::SAME);
    }
    Ok(Prepared { questions, answers })
}

/// The logged-in player, or the 2011 Secure Login for module
/// recovery_questions to come back to `dest`.
async fn player(
    app: &App,
    headers: &HeaderMap,
    dest: &str,
) -> Result<Result<AppealLogin, Response>, AppError> {
    Ok(session::logged_in(app, headers).await?.ok_or_else(|| {
        found_at(&format!(
            "/secure/m=weblogin/loginform.ws?mod=recovery_questions&ssl=1&expired=0&dest={dest}"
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

/// The page's view of where the questions stand.
fn view(state: &RecoveryQuestionsState) -> minijinja::Value {
    context! {
        set_on => state.set_on.clone(),
        pending_on => state.pending_on.clone(),
    }
}

fn render(
    app: &App,
    page: &str,
    login: &AppealLogin,
    state: &RecoveryQuestionsState,
    form: Option<&Typed>,
    message: Option<&str>,
    error: Option<&str>,
) -> Result<Response, AppError> {
    let typed = form.map(Typed::view);
    Ok(app
        .templates
        .render(
            &format!("views/recovery_questions/{page}.html"),
            context! {
                user => &login.display_name,
                state => view(state),
                questions => QUESTIONS,
                days => PENDING_DAYS,
                max_chars => MAX_CHARS,
                typed,
                message,
                error,
            },
        )?
        .into_response())
}

/// `add_recoveries.ws`'s form as sent.
#[derive(Deserialize)]
pub struct SetForm {
    #[serde(default)]
    password: String,
    #[serde(default)]
    q1: String,
    #[serde(default)]
    q2: String,
    #[serde(default)]
    q3: String,
    #[serde(default)]
    q4: String,
    #[serde(default)]
    q5: String,
    #[serde(default)]
    a1: String,
    #[serde(default)]
    a2: String,
    #[serde(default)]
    a3: String,
    #[serde(default)]
    a4: String,
    #[serde(default)]
    a5: String,
}

/// The questions typed, to fill the form again after a mistake. Never the
/// answers or the password.
pub struct Typed {
    questions: Vec<String>,
}

impl Typed {
    fn of(form: &SetForm) -> Self {
        Self {
            questions: [&form.q1, &form.q2, &form.q3, &form.q4, &form.q5]
                .iter()
                .map(|q| q.trim().to_owned())
                .collect(),
        }
    }

    fn view(&self) -> minijinja::Value {
        context! { questions => &self.questions }
    }
}

pub async fn set_form(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let login = match player(&app, &headers, "add_recoveries.ws").await? {
        Ok(login) => login,
        Err(to_login) => return Ok(to_login),
    };
    let state = app.db.recovery_questions_state(login.id).await?;
    render(&app, "add_recoveries", &login, &state, None, None, None)
}

pub async fn set(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(form): Form<SetForm>,
) -> Result<Response, AppError> {
    let login = match player(&app, &headers, "add_recoveries.ws").await? {
        Ok(login) => login,
        Err(to_login) => return Ok(to_login),
    };
    let state = app.db.recovery_questions_state(login.id).await?;
    let typed = Typed::of(&form);
    let again = |error: &str| {
        render(
            &app,
            "add_recoveries",
            &login,
            &state,
            Some(&typed),
            None,
            Some(error),
        )
    };
    if form.password.is_empty() {
        return again(says::NO_PASSWORD);
    }
    let prepared = match prepare(
        [&form.q1, &form.q2, &form.q3, &form.q4, &form.q5],
        [&form.a1, &form.a2, &form.a3, &form.a4, &form.a5],
    ) {
        Ok(prepared) => prepared,
        Err(error) => return again(error),
    };
    // The password again, as the page asks, counted against the address like
    // any login.
    let ip = app.client_ip(&headers, peer);
    let confirm = SignIn {
        username: login.display_name.clone(),
        password: form.password.clone(),
    };
    match sign_in(&app, &confirm, ip).await? {
        Ok((_, confirmed)) if confirmed.id == login.id => {}
        Ok(_) => return again(says::WRONG_PASSWORD),
        Err(error) if error == WRONG => return again(says::WRONG_PASSWORD),
        Err(error) => return again(error),
    }
    let answers = prepared.answers;
    let Some(hashes) = app
        .with_passwords(move |p| {
            answers
                .iter()
                .map(|a| p.hash(a))
                .collect::<Option<Vec<String>>>()
        })
        .await?
    else {
        return Err(anyhow::anyhow!("hashing recovery answers failed").into());
    };
    let Some(done) = app
        .db
        .set_recovery_questions(login.id, &prepared.questions, &hashes)
        .await?
    else {
        return Err(anyhow::anyhow!("no player {} to set recovery questions for", login.id).into());
    };
    info!(
        "{} set their recovery questions ({})",
        login.display_name,
        if done.pending { "waiting" } else { "in force" }
    );
    let state = app.db.recovery_questions_state(login.id).await?;
    let message = if done.pending {
        format!(
            "Your new recovery questions will become active on {}. If you didn't request this, cancel it and change your password immediately.",
            done.active_on
        )
    } else {
        "Your recovery questions have been set.".to_owned()
    };
    render(
        &app,
        "add_recoveries",
        &login,
        &state,
        None,
        Some(&message),
        None,
    )
}

pub async fn cancel_form(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
) -> Result<Response, AppError> {
    let login = match player(&app, &headers, "cancel_recoveries.ws").await? {
        Ok(login) => login,
        Err(to_login) => return Ok(to_login),
    };
    let state = app.db.recovery_questions_state(login.id).await?;
    render(&app, "cancel_recoveries", &login, &state, None, None, None)
}

pub async fn cancel(State(app): State<Arc<App>>, headers: HeaderMap) -> Result<Response, AppError> {
    let login = match player(&app, &headers, "cancel_recoveries.ws").await? {
        Ok(login) => login,
        Err(to_login) => return Ok(to_login),
    };
    let cancelled = app.db.cancel_recovery_questions(login.id).await?;
    let state = app.db.recovery_questions_state(login.id).await?;
    if cancelled {
        info!(
            "{} cancelled their new recovery questions",
            login.display_name
        );
        let message = "Your pending recovery questions have been cancelled. If you didn't request them, change your password now.";
        render(
            &app,
            "cancel_recoveries",
            &login,
            &state,
            None,
            Some(message),
            None,
        )
    } else {
        let error = "You have no pending recovery questions to cancel.";
        render(
            &app,
            "cancel_recoveries",
            &login,
            &state,
            None,
            None,
            Some(error),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rs_db::Passwords;

    const QS: [&str; 5] = ["Q one", "Q two", "Q three", "Q four", "Q five"];

    #[test]
    fn five_questions_and_five_different_answers_are_taken() {
        let ok = prepare(QS, ["Red", "Blue ", " green", "Tea  Cup", "Rex"]).unwrap();
        assert_eq!(ok.questions, QS);
        // Answers are kept without case or stray spaces.
        assert_eq!(ok.answers, ["red", "blue", "green", "tea cup", "rex"]);
    }

    #[test]
    fn every_question_and_answer_is_needed() {
        let a = ["a", "b", "c", "d", "e"];
        assert_eq!(prepare(QS, ["a", "b", "c", "d", ""]), Err(says::MISSING));
        assert_eq!(prepare(QS, ["a", "b", "c", "d", "  "]), Err(says::MISSING));
        assert_eq!(prepare(["Q", "Q", "Q", "Q", " "], a), Err(says::MISSING));
        let long = "x".repeat(MAX_CHARS + 1);
        assert_eq!(prepare(["Q", "Q", "Q", "Q", &long], a), Err(says::TOO_LONG));
        assert_eq!(
            prepare(QS, ["a", "b", "c", "d", &long]),
            Err(says::TOO_LONG)
        );
        let edge = "x".repeat(MAX_CHARS);
        assert!(prepare(QS, ["a", "b", "c", "d", &edge]).is_ok());
    }

    /// "you are not allowed to set the same answer for all of the questions"
    /// (wiki "Recovery questions", revid 549501): the same in another case
    /// is the same answer.
    #[test]
    fn one_answer_for_every_question_is_refused() {
        assert_eq!(
            prepare(QS, ["Dog", "dog", " DOG ", "dog", "dog"]),
            Err(says::SAME)
        );
        // Repeating some of them is allowed.
        assert!(prepare(QS, ["dog", "dog", "dog", "dog", "cat"]).is_ok());
    }

    #[test]
    fn control_characters_never_reach_the_database() {
        let ok = prepare(["a\u{0}b", "Q", "Q", "Q", "Q"], ["x", "y", "z", "w", "v"]).unwrap();
        assert_eq!(ok.questions[0], "ab");
    }

    /// What's hashed is what a later check would hash again: the same answer
    /// in another case verifies, another answer doesn't.
    #[test]
    fn answers_are_hashed_without_their_case() {
        let passwords = Passwords::new("pepper");
        let stored = passwords.hash(&normal_answer("  Rex ")).unwrap();
        assert!(!stored.contains("rex"));
        assert!(passwords.verify(&normal_answer("REX"), &stored));
        assert!(!passwords.verify(&normal_answer("fido"), &stored));
    }
}
