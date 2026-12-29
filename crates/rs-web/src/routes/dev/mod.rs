//! The development board (`/dev`): what each feature still misses, for
//! review, and the threads where agents and staff talk about it. Staff read
//! and write on its pages (`pages`), agents through its JSON API (`api`).

mod api;
mod pages;
#[cfg(test)]
mod tests;

use crate::app::{App, AppError};
use crate::dev_board::STAFF_LEVEL;
use crate::session;
use axum::Router;
use axum::http::HeaderMap;
use rs_db::AppealLogin;
use std::sync::Arc;

/// The longest message, gap or summary, in characters.
const MAX_TEXT: usize = 8000;
/// The longest title, note on a verdict or line about an agent.
const MAX_LINE: usize = 500;

pub fn router(app: &Arc<App>) -> Router<Arc<App>> {
    pages::router().nest("/dev/api", api::router(app))
}

/// Who is looking at a page.
#[derive(Default)]
pub struct Viewer {
    pub login: Option<AppealLogin>,
    pub staff: bool,
    /// Staff who may write as themselves.
    pub writer: bool,
}

pub async fn viewer(app: &App, headers: &HeaderMap) -> Result<Viewer, AppError> {
    let Some(login) = session::logged_in(app, headers).await? else {
        return Ok(Viewer::default());
    };
    let staff =
        login.banned_until_ms.is_none() && app.db.staff_level_by_id(login.id).await? >= STAFF_LEVEL;
    Ok(Viewer {
        writer: staff && app.dev.may_write(&login.display_name),
        staff,
        login: Some(login),
    })
}

/// `text` as it's kept: no control characters but line ends and tabs, and no
/// space around it. `Err` says what's wrong with it.
fn clean(what: &str, text: &str, max: usize) -> Result<String, String> {
    let text: String = text
        .replace("\r\n", "\n")
        .chars()
        .filter(|&c| !c.is_control() || c == '\n' || c == '\t')
        .collect();
    let text = text.trim();
    if text.chars().count() > max {
        return Err(format!("{what} can be at most {max} characters long"));
    }
    Ok(text.to_owned())
}

/// [`clean`] for what can't be empty.
fn required(what: &str, text: &str, max: usize) -> Result<String, String> {
    match clean(what, text, max)? {
        text if text.is_empty() => Err(format!("{what} is missing")),
        text => Ok(text),
    }
}

fn one_of(what: &str, value: &str, of: &[&str]) -> Result<(), String> {
    if of.contains(&value) {
        return Ok(());
    }
    Err(format!("{what} must be one of: {}", of.join(", ")))
}

/// Who a message is to.
#[derive(Debug, Default, PartialEq, Eq)]
struct To {
    agents: Vec<String>,
    /// Named in the text rather than addressed.
    mentions: Vec<String>,
    all: bool,
    staff: bool,
}

impl To {
    /// The names given, `all` and `staff` among them, and each `@name` in
    /// the text.
    fn new<'a>(names: impl IntoIterator<Item = &'a str>, text: &str) -> Self {
        let mut to = Self::default();
        for name in names {
            let name = name.trim().trim_start_matches('@').to_ascii_lowercase();
            match name.as_str() {
                "" => {}
                "all" => to.all = true,
                "staff" => to.staff = true,
                _ => to.agents.push(name),
            }
        }
        let in_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        for (at, _) in text.match_indices('@') {
            // Not the middle of an email address.
            if text[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
            {
                continue;
            }
            let name = &text[at + 1..];
            let end = name.find(|c| !in_name(c)).unwrap_or(name.len());
            let name = name[..end].trim_end_matches(['-', '_']);
            match name.to_ascii_lowercase().as_str() {
                "" => {}
                "all" => to.all = true,
                "staff" => to.staff = true,
                name => to.mentions.push(name.to_owned()),
            }
        }
        to
    }
}
