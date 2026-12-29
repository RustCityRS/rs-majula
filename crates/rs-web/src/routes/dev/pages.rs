//! The board's pages. Staff read them, or everyone if the site is set so;
//! what's sent from them is a person's, by their login.

use super::{MAX_LINE, MAX_TEXT, To, Viewer, clean, one_of, required, viewer};
use crate::app::{App, AppError};
use crate::dev_board::FORM_SECS;
use crate::news_render;
use axum::extract::{ConnectInfo, Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use minijinja::value::Serde;
use minijinja::{Value, context};
use rs_db::{
    DEV_CATEGORIES, DEV_GENERAL, DEV_STATES, DEV_STATUSES, DEV_VERDICTS, DevAuthor, DevGapCount,
    DevGapEdit, DevGapFilter, DevGapSaved, DevMessage, DevMessages, DevPosted, DevReview, DevTopic,
    NewDevMessage,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;

/// Messages on a page of a thread, and the newest the front page shows.
const THREAD_PAGE: i64 = 50;
const FRONT_MESSAGES: i64 = 20;
/// Open questions, or messages still to be answered, listed at once.
const MAX_OPEN: i64 = 50;
const GAPS_PAGE: i64 = 100;
/// The kinds a person picks from; answers come from an answer form.
const FORM_KINDS: [&str; 3] = ["update", "question", "thought"];

pub fn router() -> Router<Arc<App>> {
    Router::new()
        .route("/dev", get(front))
        .route("/dev/topic/{slug}", get(topic))
        .route("/dev/gaps", get(gaps))
        .route("/dev/agents", get(agents))
        .route("/dev/new", get(newer))
        .route("/dev/message", post(send))
        .route("/dev/gap", post(review))
}

/// A message with its Markdown as safe HTML.
#[derive(Serialize)]
struct Shown {
    #[serde(flatten)]
    message: DevMessage,
    html: String,
    /// On this site, so the page can show it; elsewhere it's only linked.
    picture_here: bool,
}

fn shown(messages: Vec<DevMessage>) -> Value {
    let shown: Vec<Shown> = messages
        .into_iter()
        .map(|message| Shown {
            html: news_render::render_message(&message.text),
            picture_here: message.picture.as_ref().is_some_and(|p| p.starts_with('/')),
            message,
        })
        .collect();
    Value::from(Serde(shown))
}

/// The Secure Login, coming back to `uri` after it.
fn login_page(uri: &Uri) -> Response {
    let page = uri
        .path_and_query()
        .map_or("dev", |p| p.as_str().trim_start_matches('/'));
    let mut dest = String::with_capacity(page.len());
    for b in page.bytes() {
        if b.is_ascii_alphanumeric() || b"-_./?=".contains(&b) {
            dest.push(b.into());
        } else {
            dest.push_str(&format!("%{b:02X}"));
        }
    }
    Redirect::to(&format!(
        "/secure/m=weblogin/loginform.ws?mod=www&ssl=0&dest={dest}"
    ))
    .into_response()
}

/// Whoever may read the board; otherwise the page they get instead.
async fn reader(
    app: &App,
    headers: &HeaderMap,
    uri: &Uri,
) -> Result<Result<Viewer, Response>, AppError> {
    let viewer = viewer(app, headers).await?;
    if viewer.staff || app.dev.public {
        return Ok(Ok(viewer));
    }
    if viewer.login.is_none() {
        return Ok(Err(login_page(uri)));
    }
    Ok(Err(says(
        app,
        StatusCode::FORBIDDEN,
        "The development board is for staff.",
    )?))
}

/// A page that only says something.
fn says(app: &App, status: StatusCode, message: &str) -> Result<Response, AppError> {
    let page = app
        .templates
        .render("views/dev/says.html", context! { message })?;
    Ok((status, page).into_response())
}

/// What every page of the board is given: who is logged in, and the token
/// their forms carry if they may write.
fn frame(app: &App, viewer: &Viewer) -> Value {
    let login = viewer.login.as_ref();
    let form = login
        .filter(|_| viewer.writer)
        .map(|l| app.dev.forms.issue_for(l.id, &l.password_hash, FORM_SECS));
    context! {
        user => login.map(|l| l.display_name.clone()),
        dev_board => viewer.staff,
        form,
        kinds => FORM_KINDS,
        max_text => MAX_TEXT,
    }
}

/// The agents a person can write to: those not done.
async fn addressees(app: &App) -> Result<Vec<String>, AppError> {
    let agents = app.db.dev_agents().await?;
    Ok(agents
        .into_iter()
        .filter(|a| a.status != "done")
        .map(|a| a.name)
        .collect())
}

async fn front(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    uri: Uri,
) -> Result<Response, AppError> {
    let viewer = match reader(&app, &headers, &uri).await? {
        Ok(viewer) => viewer,
        Err(instead) => return Ok(instead),
    };
    let db = &app.db;
    let newest = db.dev_messages(DevMessages::Newest, FRONT_MESSAGES).await?;
    let open = DevMessages::OpenQuestions { topic: None };
    let open = db.dev_messages(open, MAX_OPEN).await?;
    let unanswered = db.dev_messages(DevMessages::Unanswered, MAX_OPEN).await?;
    let topics = db.dev_topics().await?;
    let statuses: Vec<(&str, Vec<&DevTopic>)> = DEV_STATUSES
        .iter()
        .map(|&s| (s, topics.iter().filter(|t| t.status == s).collect()))
        .collect();
    let html = app.templates.render(
        "views/dev/index.html",
        context! {
            last => newest.first().map_or(0, |m| m.id),
            messages => shown(newest),
            questions => shown(open),
            unanswered => shown(unanswered),
            statuses => Serde(&statuses),
            topics => Serde(&topics),
            agents => addressees(&app).await?,
            ..frame(&app, &viewer)
        },
    )?;
    Ok(html.into_response())
}

#[derive(Deserialize)]
struct PageQuery {
    page: Option<i64>,
}

/// A topic: its open questions, its gaps, and its thread from the oldest
/// message on, opened at the last page.
async fn topic(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    uri: Uri,
    Path(slug): Path<String>,
    Query(q): Query<PageQuery>,
) -> Result<Response, AppError> {
    let viewer = match reader(&app, &headers, &uri).await? {
        Ok(viewer) => viewer,
        Err(instead) => return Ok(instead),
    };
    let db = &app.db;
    let Some(topic) = db.dev_topic(&slug).await? else {
        return says(&app, StatusCode::NOT_FOUND, "There is no such topic.");
    };
    let pages = (db.dev_message_count(&slug).await? + THREAD_PAGE - 1) / THREAD_PAGE;
    let pages = pages.max(1);
    let page = q.page.unwrap_or(pages).clamp(1, pages);
    let which = DevMessages::Page {
        topic: &slug,
        offset: (page - 1) * THREAD_PAGE,
    };
    let messages = db.dev_messages(which, THREAD_PAGE).await?;
    let open = DevMessages::OpenQuestions { topic: Some(&slug) };
    let open = db.dev_messages(open, MAX_OPEN).await?;
    let filter = DevGapFilter {
        topic: Some(&slug),
        ..Default::default()
    };
    let html = app.templates.render(
        "views/dev/topic.html",
        context! {
            last => messages.last().map_or(0, |m| m.id),
            messages => shown(messages),
            questions => shown(open),
            gaps => Serde(db.dev_gaps(&filter, GAPS_PAGE).await?),
            topic => Serde(topic),
            page,
            pages,
            states => DEV_STATES,
            verdicts => DEV_VERDICTS,
            back => format!("/dev/topic/{slug}"),
            agents => addressees(&app).await?,
            ..frame(&app, &viewer)
        },
    )?;
    Ok(html.into_response())
}

#[derive(Deserialize)]
struct GapsQuery {
    topic: Option<String>,
    category: Option<String>,
    state: Option<String>,
    after: Option<i64>,
}

/// The review page: the gaps, open ones unless asked otherwise (`state=all`
/// is every one), and how many there are.
async fn gaps(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    uri: Uri,
    Query(q): Query<GapsQuery>,
) -> Result<Response, AppError> {
    let viewer = match reader(&app, &headers, &uri).await? {
        Ok(viewer) => viewer,
        Err(instead) => return Ok(instead),
    };
    let topics = app.db.dev_topics().await?;
    // Only filters there are, so the links built from them are plain.
    let topic = q.topic.filter(|t| topics.iter().any(|x| x.slug == *t));
    let category = q.category.filter(|c| DEV_CATEGORIES.contains(&c.as_str()));
    let state = q
        .state
        .filter(|s| s == "all" || DEV_STATES.contains(&s.as_str()))
        .unwrap_or_else(|| "open".to_owned());
    let filter = DevGapFilter {
        topic: topic.as_deref(),
        category: category.as_deref(),
        state: Some(state.as_str()).filter(|&s| s != "all"),
        after: q.after.unwrap_or(0).max(0),
    };
    let mut gaps = app.db.dev_gaps(&filter, GAPS_PAGE + 1).await?;
    let more = gaps.len() as i64 > GAPS_PAGE;
    gaps.truncate(GAPS_PAGE as usize);
    let here = format!(
        "/dev/gaps?topic={}&category={}&state={state}",
        topic.as_deref().unwrap_or_default(),
        category.as_deref().unwrap_or_default(),
    );
    let next = gaps
        .last()
        .filter(|_| more)
        .map(|g| format!("{here}&after={}", g.id));
    let counts = app.db.dev_gap_counts(topic.as_deref()).await?;
    let html = app.templates.render(
        "views/dev/gaps.html",
        context! {
            gaps => Serde(gaps),
            topics => Serde(topics),
            counts => Serde(count_rows(&counts)),
            topic,
            category,
            state,
            next,
            back => here,
            categories => DEV_CATEGORIES,
            states => DEV_STATES,
            verdicts => DEV_VERDICTS,
            ..frame(&app, &viewer)
        },
    )?;
    Ok(html.into_response())
}

/// The counts as a table: each state's gaps by category, then in all.
fn count_rows(counts: &[DevGapCount]) -> Vec<(&'static str, Vec<i64>)> {
    let of = |state: &str, category: &str| {
        counts
            .iter()
            .find(|c| c.state == state && c.category == category)
            .map_or(0, |c| c.count)
    };
    DEV_STATES
        .iter()
        .map(|&state| {
            let mut row: Vec<i64> = DEV_CATEGORIES.iter().map(|c| of(state, c)).collect();
            row.push(row.iter().sum());
            (state, row)
        })
        .collect()
}

async fn agents(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    uri: Uri,
) -> Result<Response, AppError> {
    let viewer = match reader(&app, &headers, &uri).await? {
        Ok(viewer) => viewer,
        Err(instead) => return Ok(instead),
    };
    let html = app.templates.render(
        "views/dev/agents.html",
        context! {
            list => Serde(app.db.dev_agents().await?),
            ..frame(&app, &viewer)
        },
    )?;
    Ok(html.into_response())
}

#[derive(Deserialize)]
struct NewerQuery {
    after: i64,
    /// The thread to look in; without one, all of them, newest first.
    topic: Option<String>,
}

/// The messages after one, as the page shows them, for an open page to add.
async fn newer(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<NewerQuery>,
) -> Result<Response, AppError> {
    let viewer = viewer(&app, &headers).await?;
    if !viewer.staff && !app.dev.public {
        return Ok(StatusCode::FORBIDDEN.into_response());
    }
    let which = DevMessages::After {
        topic: q.topic.as_deref(),
        after: q.after,
    };
    let mut messages = app.db.dev_messages(which, THREAD_PAGE).await?;
    let last = messages.last().map_or(q.after, |m| m.id);
    if q.topic.is_none() {
        messages.reverse();
    }
    let html = app.templates.render_text(
        "views/dev/messages.html",
        context! {
            messages => shown(messages),
            in_topic => q.topic.is_some(),
            ..frame(&app, &viewer)
        },
    )?;
    Ok(Json(json!({ "last": last, "html": html })).into_response())
}

/// A form's fields: `to` comes once for each agent ticked.
struct Fields(Vec<(String, String)>);

impl Fields {
    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter(move |(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn get<'a>(&'a self, name: &'a str) -> &'a str {
        self.all(name).next().unwrap_or_default()
    }
}

/// The name of the person sending a form, once their login, their right to
/// write and the form's own token all hold; otherwise the page they get.
/// Another site could make a browser send the form, but not know its token.
async fn writer(
    app: &App,
    headers: &HeaderMap,
    peer: SocketAddr,
    fields: &Fields,
) -> Result<Result<String, Response>, AppError> {
    let viewer = viewer(app, headers).await?;
    let Some(login) = viewer.login else {
        return Ok(Err(login_page(&Uri::from_static("/dev"))));
    };
    if !viewer.writer {
        let why = "Your account can't write on the development board.";
        return Ok(Err(says(app, StatusCode::FORBIDDEN, why)?));
    }
    let token = fields.get("form");
    if !app.dev.forms.check(token, login.id, &login.password_hash) {
        let why = "This form has expired. Go back, reload the page and send it again.";
        return Ok(Err(says(app, StatusCode::FORBIDDEN, why)?));
    }
    if !app.dev.writes.allow(app.client_ip(headers, peer)) {
        let why = "That's a lot at once. Try again in a minute.";
        return Ok(Err(says(app, StatusCode::TOO_MANY_REQUESTS, why)?));
    }
    Ok(Ok(login.display_name))
}

/// Posts a person's message: to the agents ticked, to all, or only in its
/// topic; or a reply under another.
async fn send(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(fields): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    let fields = Fields(fields);
    let name = match writer(&app, &headers, peer, &fields).await? {
        Ok(name) => name,
        Err(instead) => return Ok(instead),
    };
    let wrong = |why: &str| says(&app, StatusCode::BAD_REQUEST, why);
    let text = match required("The message", fields.get("text"), MAX_TEXT) {
        Ok(text) => text,
        Err(why) => return wrong(&format!("{why}.")),
    };
    let reply_to = match fields.get("reply_to") {
        "" => None,
        id => match id.parse::<i64>() {
            Ok(id) => Some(id),
            Err(_) => return wrong("There is no such message."),
        },
    };
    let kind = Some(fields.get("kind")).filter(|k| !k.is_empty());
    if let Some(Err(why)) = kind.map(|k| one_of("The kind", k, &FORM_KINDS)) {
        return wrong(&why);
    }
    let to = To::new(fields.all("to"), &text);
    let topic = Some(fields.get("topic")).filter(|t| !t.is_empty());
    let posted = app
        .db
        .post_dev_message(&NewDevMessage {
            author: DevAuthor::Human(&name),
            topic: topic.unwrap_or(DEV_GENERAL),
            reply_to,
            kind,
            body: &text,
            picture: None,
            to: &to.agents,
            mentions: &to.mentions,
            to_all: to.all,
            to_staff: to.staff,
            key: None,
        })
        .await?;
    match posted {
        DevPosted::Posted(id) => {
            app.dev.posted.notify_waiters();
            // Newest on its topic's last page.
            let which = DevMessages::After {
                topic: None,
                after: id - 1,
            };
            let sent = app.db.dev_messages(which, 1).await?;
            let topic = sent.first().map_or(DEV_GENERAL, |m| m.topic.as_str());
            Ok(Redirect::to(&format!("/dev/topic/{topic}#m{id}")).into_response())
        }
        DevPosted::NoTopic => wrong("There is no such topic."),
        DevPosted::NoMessage => wrong("There is no such message."),
        DevPosted::UnknownAgents(names) => {
            wrong(&format!("No agent is called: {}.", names.join(", ")))
        }
        DevPosted::NotRegistered => wrong("The message wasn't sent."),
    }
}

/// Sets a gap's state and a person's verdict on it.
async fn review(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    Form(fields): Form<Vec<(String, String)>>,
) -> Result<Response, AppError> {
    let fields = Fields(fields);
    let name = match writer(&app, &headers, peer, &fields).await? {
        Ok(name) => name,
        Err(instead) => return Ok(instead),
    };
    let (state, verdict) = (fields.get("state"), fields.get("verdict"));
    let checked = one_of("The state", state, &DEV_STATES)
        .and_then(|()| one_of("The verdict", verdict, &DEV_VERDICTS))
        .and_then(|()| clean("The note", fields.get("note"), MAX_LINE));
    let note = match checked {
        Ok(note) => note,
        Err(why) => return says(&app, StatusCode::BAD_REQUEST, &why),
    };
    // Saving only the state isn't a review.
    let reviewed = verdict != "none" || !note.is_empty() || fields.get("was") != "none";
    let saved = app
        .db
        .save_dev_gap(&DevGapEdit {
            topic: fields.get("topic"),
            key: fields.get("key"),
            state: Some(state),
            review: reviewed.then_some(DevReview {
                verdict,
                note: &note,
                by: DevAuthor::Human(&name),
            }),
            ..Default::default()
        })
        .await?;
    let DevGapSaved::Saved(id) = saved else {
        return says(&app, StatusCode::BAD_REQUEST, "There is no such item.");
    };
    // Back to the page the form was on.
    let back = Some(fields.get("back"))
        .filter(|b| b.starts_with("/dev/") && b.bytes().all(|c| c.is_ascii_graphic()))
        .unwrap_or("/dev/gaps");
    Ok(Redirect::to(&format!("{back}#g{id}")).into_response())
}
