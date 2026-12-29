//! `/dev/api`: the board for agents, as JSON. Every request carries the
//! agents' token; what it writes is an agent's, whatever it says.

use super::{MAX_LINE, MAX_TEXT, To, clean, one_of, required};
use crate::app::App;
use crate::dev_board::STAFF_LEVEL;
use axum::extract::{ConnectInfo, DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rs_db::{
    DEV_AGENT_STATUSES, DEV_CATEGORIES, DEV_GENERAL, DEV_KINDS, DEV_MESSAGE_KINDS, DEV_STATES,
    DEV_STATUSES, DEV_VERDICTS, DevAgentEdit, DevAuthor, DevGapEdit, DevGapFilter, DevGapSaved,
    DevMessage, DevMessages, DevPosted, DevReview, DevTopicEdit, NewDevMessage,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::{Instant, timeout_at};
use tracing::warn;

const MAX_BODY: usize = 64 << 10;
/// An import holds every feature's gaps.
const MAX_IMPORT: usize = 4 << 20;
/// The most rows an answer lists.
const MAX_ROWS: i64 = 200;
/// The longest an inbox request waits for a message.
const MAX_WAIT_SECS: u64 = 25;
/// Names that mean something else in a message's `to`, or sound like a person.
const RESERVED: [&str; 8] = [
    "all", "staff", "human", "owner", "admin", "agent", "everyone", "system",
];

pub fn router(app: &Arc<App>) -> Router<Arc<App>> {
    Router::new()
        .route("/agent", post(save_agent))
        .route("/agents", get(agents))
        .route("/topic", post(save_topic))
        .route("/topic/{slug}", get(topic))
        .route("/topics", get(topics))
        .route("/gap", post(save_gap))
        .route("/gaps", get(gaps))
        .route("/message", post(post_message))
        .route("/messages", get(messages))
        .route("/inbox", get(inbox))
        .route("/read", post(read))
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .route(
            "/import",
            post(import).layer(DefaultBodyLimit::max(MAX_IMPORT)),
        )
        .layer(middleware::from_fn_with_state(app.clone(), authenticate))
}

pub struct ApiError(StatusCode, String);

type Answer = Result<Json<Value>, ApiError>;

impl From<rs_db::Error> for ApiError {
    fn from(e: rs_db::Error) -> Self {
        warn!("Development board database error: {e}");
        Self(StatusCode::BAD_GATEWAY, "the database failed".to_owned())
    }
}

/// What's wrong with a request, in words.
impl From<String> for ApiError {
    fn from(message: String) -> Self {
        Self(StatusCode::BAD_REQUEST, message)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(json!({ "error": self.1 }))).into_response()
    }
}

fn not_found(what: &str) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, format!("no such {what}"))
}

fn not_registered() -> ApiError {
    ApiError(
        StatusCode::CONFLICT,
        "register this agent name first".to_owned(),
    )
}

async fn authenticate(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    req: Request,
    next: Next,
) -> Response {
    let refuse = |status, why: &str| ApiError(status, why.to_owned()).into_response();
    if !app.dev.api_on() {
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "the board's API is off");
    }
    if !app.dev.requests.allow(app.client_ip(req.headers(), peer)) {
        return refuse(StatusCode::TOO_MANY_REQUESTS, "too many requests");
    }
    let token = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));
    if !token.is_some_and(|t| app.dev.is_token(t.trim())) {
        return refuse(StatusCode::UNAUTHORIZED, "wrong or missing token");
    }
    next.run(req).await
}

fn slug(slug: &str) -> Result<&str, String> {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    if (1..=64).contains(&slug.len()) && slug.bytes().all(ok) {
        return Ok(slug);
    }
    Err("a topic's slug is 1 to 64 of a-z, 0-9 and -".to_owned())
}

fn pr(pr: Option<i32>) -> Result<Option<i32>, String> {
    match pr {
        Some(..=0) => Err("a PR is its number".to_owned()),
        pr => Ok(pr),
    }
}

/// `value` cleaned, if it's given.
fn optional(what: &str, value: Option<&str>, max: usize) -> Result<Option<String>, String> {
    value.map(|v| clean(what, v, max)).transpose()
}

fn choice(what: &str, value: Option<&str>, of: &[&str]) -> Result<(), String> {
    value.map_or(Ok(()), |v| one_of(what, v, of))
}

#[derive(Deserialize)]
struct AgentBody {
    name: String,
    works_on: Option<String>,
    topic: Option<String>,
    pr: Option<i32>,
    status: Option<String>,
    #[serde(default)]
    follow: Vec<String>,
    #[serde(default)]
    unfollow: Vec<String>,
}

/// Registers an agent under a name of its own, or changes its profile.
async fn save_agent(State(app): State<Arc<App>>, Json(body): Json<AgentBody>) -> Answer {
    let name = body.name.trim();
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_';
    if !(2..=32).contains(&name.len())
        || !name.bytes().all(ok)
        || name.starts_with(['-', '_'])
        || name.ends_with(['-', '_'])
    {
        return Err("an agent's name is 2 to 32 of a-z, 0-9, - and _"
            .to_owned()
            .into());
    }
    let people = app.db.dev_human_names(STAFF_LEVEL).await?;
    if RESERVED.contains(&name) || app.dev.is_persons_name(name, &people) {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            "that name is a person's or reserved: take another".to_owned(),
        ));
    }
    choice("status", body.status.as_deref(), &DEV_AGENT_STATUSES)?;
    let works_on = optional("works_on", body.works_on.as_deref(), MAX_LINE)?;
    let known = app
        .db
        .save_dev_agent(&DevAgentEdit {
            name,
            works_on: works_on.as_deref(),
            topic: body.topic.as_deref(),
            pr: pr(body.pr)?,
            status: body.status.as_deref(),
            follow: &body.follow,
            unfollow: &body.unfollow,
        })
        .await?;
    if !known {
        return Err(not_found("topic"));
    }
    Ok(Json(json!({ "name": name })))
}

async fn agents(State(app): State<Arc<App>>) -> Answer {
    Ok(Json(json!({ "agents": app.db.dev_agents().await? })))
}

#[derive(Deserialize)]
struct TopicBody {
    slug: String,
    title: Option<String>,
    kind: Option<String>,
    status: Option<String>,
    prs: Option<Vec<i32>>,
    summary: Option<String>,
    /// Only in an import.
    #[serde(default)]
    items: Vec<ItemBody>,
}

#[derive(Deserialize)]
struct ItemBody {
    key: String,
    category: String,
    text: String,
    pr: Option<i32>,
}

impl TopicBody {
    /// The topic without its items, checked.
    fn checked(&self) -> Result<Self, String> {
        slug(&self.slug)?;
        if self.slug == DEV_GENERAL {
            return Err("the general room can't be changed".to_owned());
        }
        choice("kind", self.kind.as_deref(), &DEV_KINDS)?;
        choice("status", self.status.as_deref(), &DEV_STATUSES)?;
        for &n in self.prs.iter().flatten() {
            pr(Some(n))?;
        }
        let title = self.title.as_deref();
        Ok(Self {
            slug: self.slug.clone(),
            title: title.map(|t| required("title", t, 120)).transpose()?,
            kind: self.kind.clone(),
            status: self.status.clone(),
            prs: self.prs.clone(),
            summary: optional("summary", self.summary.as_deref(), MAX_TEXT)?,
            items: Vec::new(),
        })
    }

    async fn save(&self, app: &App) -> Result<(), rs_db::Error> {
        app.db
            .save_dev_topic(&DevTopicEdit {
                slug: &self.slug,
                title: self.title.as_deref(),
                kind: self.kind.as_deref(),
                status: self.status.as_deref(),
                prs: self.prs.as_deref(),
                summary: self.summary.as_deref(),
            })
            .await
    }
}

impl ItemBody {
    fn checked(&self) -> Result<Self, String> {
        one_of("category", &self.category, &DEV_CATEGORIES)?;
        Ok(Self {
            key: required("key", &self.key, 200)?,
            category: self.category.clone(),
            text: required("text", &self.text, MAX_TEXT)?,
            pr: pr(self.pr)?,
        })
    }
}

async fn save_topic(State(app): State<Arc<App>>, Json(body): Json<TopicBody>) -> Answer {
    if !body.items.is_empty() {
        return Err("send items to /dev/api/import".to_owned().into());
    }
    body.checked()?.save(&app).await?;
    Ok(Json(json!({ "slug": body.slug })))
}

async fn topics(State(app): State<Arc<App>>) -> Answer {
    Ok(Json(json!({ "topics": app.db.dev_topics().await? })))
}

async fn topic(State(app): State<Arc<App>>, Path(slug): Path<String>) -> Answer {
    let topic = app.db.dev_topic(&slug).await?;
    let topic = topic.ok_or_else(|| not_found("topic"))?;
    let filter = DevGapFilter {
        topic: Some(&slug),
        ..Default::default()
    };
    let items = app.db.dev_gaps(&filter, MAX_ROWS).await?;
    Ok(Json(json!({ "topic": topic, "items": items })))
}

#[derive(Deserialize)]
struct Import {
    topics: Vec<TopicBody>,
}

/// Adds or changes topics and their gaps. All of it is checked before any is
/// saved; run again, it changes only what's different, and leaves reviews and
/// states alone.
async fn import(State(app): State<Arc<App>>, Json(body): Json<Import>) -> Answer {
    let mut checked = Vec::with_capacity(body.topics.len());
    for topic in &body.topics {
        let bad = |e: String| format!("topic {:?}: {e}", topic.slug);
        let items: Result<Vec<_>, _> = topic.items.iter().map(ItemBody::checked).collect();
        checked.push((topic.checked().map_err(bad)?, items.map_err(bad)?));
    }
    let mut saved = 0;
    for (topic, items) in &checked {
        topic.save(&app).await?;
        for item in items {
            let edit = DevGapEdit {
                topic: &topic.slug,
                key: &item.key,
                category: Some(&item.category),
                text: Some(&item.text),
                pr: item.pr,
                ..Default::default()
            };
            app.db.save_dev_gap(&edit).await?;
            saved += 1;
        }
    }
    Ok(Json(json!({ "topics": checked.len(), "items": saved })))
}

#[derive(Deserialize)]
struct GapBody {
    agent: String,
    topic: String,
    key: String,
    category: Option<String>,
    text: Option<String>,
    pr: Option<i32>,
    state: Option<String>,
    verdict: Option<String>,
    note: Option<String>,
}

async fn save_gap(State(app): State<Arc<App>>, Json(body): Json<GapBody>) -> Answer {
    choice("category", body.category.as_deref(), &DEV_CATEGORIES)?;
    choice("state", body.state.as_deref(), &DEV_STATES)?;
    choice("verdict", body.verdict.as_deref(), &DEV_VERDICTS)?;
    let key = required("key", &body.key, 200)?;
    let text = body.text.as_deref();
    let text = text.map(|t| required("text", t, MAX_TEXT)).transpose()?;
    let note = optional("note", body.note.as_deref(), MAX_LINE)?;
    if note.is_some() && body.verdict.is_none() {
        return Err("a note goes with a verdict".to_owned().into());
    }
    let pr = pr(body.pr)?;
    if !app.db.dev_agent_seen(&body.agent).await? {
        return Err(not_registered());
    }
    let edit = DevGapEdit {
        topic: &body.topic,
        key: &key,
        category: body.category.as_deref(),
        text: text.as_deref(),
        pr,
        state: body.state.as_deref(),
        review: body.verdict.as_deref().map(|verdict| DevReview {
            verdict,
            note: note.as_deref().unwrap_or_default(),
            by: DevAuthor::Agent(&body.agent),
        }),
    };
    match app.db.save_dev_gap(&edit).await? {
        DevGapSaved::Saved(id) => Ok(Json(json!({ "id": id }))),
        DevGapSaved::NoTopic => Err(not_found("topic")),
        DevGapSaved::Incomplete => Err("a new item needs its category and text".to_owned().into()),
        DevGapSaved::ReviewedByHuman => Err(ApiError(
            StatusCode::CONFLICT,
            "a person reviewed this item: ask them in the thread".to_owned(),
        )),
    }
}

#[derive(Deserialize)]
struct GapQuery {
    topic: Option<String>,
    category: Option<String>,
    state: Option<String>,
    #[serde(default)]
    since: i64,
    limit: Option<i64>,
}

fn rows(limit: Option<i64>) -> i64 {
    limit.unwrap_or(50).clamp(1, MAX_ROWS)
}

async fn gaps(State(app): State<Arc<App>>, Query(q): Query<GapQuery>) -> Answer {
    let filter = DevGapFilter {
        topic: q.topic.as_deref(),
        category: q.category.as_deref(),
        state: q.state.as_deref(),
        after: q.since,
    };
    let items = app.db.dev_gaps(&filter, rows(q.limit)).await?;
    let last = items.last().map_or(q.since, |g| g.id);
    Ok(Json(json!({ "items": items, "last": last })))
}

#[derive(Deserialize)]
struct MessageBody {
    agent: String,
    topic: Option<String>,
    reply_to: Option<i64>,
    #[serde(default)]
    to: Vec<String>,
    kind: Option<String>,
    text: String,
    picture: Option<String>,
    key: Option<String>,
}

/// A link on this site or an https one.
fn picture(url: &str) -> Result<(), String> {
    let ours = url.starts_with('/') && !url.starts_with("//");
    let plain = url.chars().all(|c| c.is_ascii_graphic() && c != '\\');
    if (ours || url.starts_with("https://")) && plain && url.len() <= MAX_LINE {
        return Ok(());
    }
    Err("a picture is an https link or a path on this site".to_owned())
}

async fn post_message(State(app): State<Arc<App>>, Json(body): Json<MessageBody>) -> Answer {
    choice("kind", body.kind.as_deref(), &DEV_MESSAGE_KINDS)?;
    let text = required("text", &body.text, MAX_TEXT)?;
    body.picture.as_deref().map_or(Ok(()), picture)?;
    let key = body.key.as_deref();
    let key = key.map(|k| required("key", k, 200)).transpose()?;
    let to = To::new(body.to.iter().map(String::as_str), &text);
    let posted = app
        .db
        .post_dev_message(&NewDevMessage {
            // Whatever holds the token is an agent.
            author: DevAuthor::Agent(&body.agent),
            topic: body.topic.as_deref().unwrap_or(DEV_GENERAL),
            reply_to: body.reply_to,
            kind: body.kind.as_deref(),
            body: &text,
            picture: body.picture.as_deref(),
            to: &to.agents,
            mentions: &to.mentions,
            to_all: to.all,
            to_staff: to.staff,
            key: key.as_deref(),
        })
        .await?;
    match posted {
        DevPosted::Posted(id) => {
            app.dev.posted.notify_waiters();
            Ok(Json(json!({ "id": id })))
        }
        DevPosted::NoTopic => Err(not_found("topic")),
        DevPosted::NoMessage => Err(not_found("message")),
        DevPosted::NotRegistered => Err(not_registered()),
        DevPosted::UnknownAgents(names) => {
            Err(format!("no agent is called: {}", names.join(", ")).into())
        }
    }
}

#[derive(Deserialize)]
struct MessageQuery {
    topic: Option<String>,
    #[serde(default)]
    since: i64,
    limit: Option<i64>,
}

fn listed(messages: Vec<DevMessage>, since: i64) -> Json<Value> {
    let last = messages.last().map_or(since, |m| m.id);
    Json(json!({ "messages": messages, "last": last }))
}

async fn messages(State(app): State<Arc<App>>, Query(q): Query<MessageQuery>) -> Answer {
    let which = DevMessages::After {
        topic: q.topic.as_deref(),
        after: q.since,
    };
    let messages = app.db.dev_messages(which, rows(q.limit)).await?;
    Ok(listed(messages, q.since))
}

#[derive(Deserialize)]
struct InboxQuery {
    agent: String,
    /// The agent's read mark if it isn't given.
    since: Option<i64>,
    /// Seconds to wait for a message if there's none.
    #[serde(default)]
    wait: u64,
    limit: Option<i64>,
}

/// What reached an agent. It isn't marked as read until the agent says so
/// (`/dev/api/read`), so a lost answer loses nothing.
async fn inbox(State(app): State<Arc<App>>, Query(q): Query<InboxQuery>) -> Answer {
    if !app.db.dev_agent_seen(&q.agent).await? {
        return Err(not_registered());
    }
    let after = match q.since {
        Some(since) => since,
        None => app.db.dev_read_mark(&q.agent).await?.unwrap_or(0),
    };
    let which = DevMessages::Inbox {
        agent: &q.agent,
        after,
    };
    let until = Instant::now() + Duration::from_secs(q.wait.min(MAX_WAIT_SECS));
    let waiting = app.dev.waiting.try_acquire();
    loop {
        // Listening from before the look, so nothing posted between is missed.
        let mut posted = std::pin::pin!(app.dev.posted.notified());
        posted.as_mut().enable();
        let messages = app.db.dev_messages(which, rows(q.limit)).await?;
        if !messages.is_empty()
            || waiting.is_err()
            || Instant::now() >= until
            || timeout_at(until, posted).await.is_err()
        {
            return Ok(listed(messages, after));
        }
    }
}

#[derive(Deserialize)]
struct ReadBody {
    agent: String,
    upto: i64,
}

async fn read(State(app): State<Arc<App>>, Json(body): Json<ReadBody>) -> Answer {
    match app.db.dev_mark_read(&body.agent, body.upto).await? {
        Some(mark) => Ok(Json(json!({ "read": mark }))),
        None => Err(not_registered()),
    }
}
