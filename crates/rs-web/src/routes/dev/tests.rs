//! The board over HTTP, as agents and browsers use it.

use super::To;
use crate::app::{App, HASHING_AT_ONCE, SiteConfig};
use crate::cached::Cached;
use crate::dev_board::DevBoard;
use crate::rate_limit::RateLimit;
use crate::routes;
use crate::session;
use crate::templates::Templates;
use crate::theme::Theme;
use crate::token::SignInTokens;
use reqwest::{Client, RequestBuilder, StatusCode, redirect};
use rs_db::{Db, DevAuthor, DevMessages, DevPosted, NewDevMessage, NewPlayer, Passwords};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::Semaphore;

const TOKEN: &str = "test-token-0123456789-abcdef";
const HASH: &str = "$argon2id$stub";

struct Site {
    app: Arc<App>,
    url: String,
    client: Client,
}

impl Site {
    async fn start(pool: PgPool, token: Option<&str>, public: bool) -> Self {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let site = SiteConfig {
            https: false,
            public_host: "localhost".to_owned(),
            port: 8000,
            real_ip_header: None,
        };
        let app = Arc::new(App {
            db: Db::from_pool(pool),
            media_dir: None,
            passwords: Passwords::new("pepper"),
            hashing: Semaphore::new(HASHING_AT_ONCE),
            templates: Templates::new(
                root.join("templates"),
                false,
                &site.base_url(),
                Theme::Plain,
            ),
            latest_news: Cached::new(Duration::from_secs(1)),
            tokens: SignInTokens::new(),
            sessions: session::tokens("pepper"),
            dev: DevBoard::new("pepper", token, public, &[]),
            mail: None,
            turnstile: None,
            name_checks: RateLimit::new(30, Duration::from_secs(60)),
            worlds: Vec::new(),
            live_worlds: Default::default(),
            wordenc: None,
            site,
            metrics: Default::default(),
        });
        for (name_hash, display_name, staff_mod_level) in
            [(1, "Tyler T", 3), (2, "Player", 0), (3, "Mod", 1)]
        {
            let player = NewPlayer {
                name_hash,
                display_name,
                password_hash: HASH,
                staff_mod_level,
                registration_ip: None,
            };
            assert!(app.db.create_player(&player).await.unwrap());
        }
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let router = routes::router(app.clone(), &root.join("public"));
        let service = router.into_make_service_with_connect_info::<SocketAddr>();
        tokio::spawn(async move { axum::serve(listener, service).await });
        let client = Client::builder()
            .redirect(redirect::Policy::none())
            .build()
            .unwrap();
        Self { app, url, client }
    }

    /// A page as the player with `name_hash` sees it, or no one.
    async fn page(&self, path: &str, player: Option<u64>) -> (StatusCode, String, String) {
        let mut request = self.client.get(format!("{}{path}", self.url));
        if let Some(player) = player {
            request = request.header("Cookie", self.cookie(player).await);
        }
        answer(request).await
    }

    async fn cookie(&self, name_hash: u64) -> String {
        let login = self.app.db.appeal_login(name_hash).await.unwrap().unwrap();
        let cookie = session::set_cookie(&self.app, &login, false);
        cookie
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned()
    }

    /// Sends a form as Tyler T, or another player.
    async fn form(&self, path: &str, player: u64, fields: &[(&str, &str)]) -> StatusCode {
        let request = self
            .client
            .post(format!("{}{path}", self.url))
            .header("Cookie", self.cookie(player).await)
            .form(fields);
        answer(request).await.0
    }

    /// The token in the forms of Tyler T's pages.
    async fn form_token(&self) -> String {
        let (_, _, page) = self.page("/dev", Some(1)).await;
        let from = page.split("name=\"form\" value=\"").nth(1).expect("a form");
        from.split('"').next().unwrap().to_owned()
    }

    async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        let request = self
            .client
            .post(format!("{}/dev/api/{path}", self.url))
            .bearer_auth(TOKEN)
            .json(&body);
        json_answer(request).await
    }

    async fn ok(&self, path: &str, body: Value) -> Value {
        let (status, answer) = self.post(path, body).await;
        assert_eq!(status, StatusCode::OK, "{path}: {answer}");
        answer
    }

    async fn get(&self, path: &str) -> Value {
        let request = self.client.get(format!("{}/dev/api/{path}", self.url));
        let (status, answer) = json_answer(request.bearer_auth(TOKEN)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {answer}");
        answer
    }
}

/// Status, `Location` and body.
async fn answer(request: RequestBuilder) -> (StatusCode, String, String) {
    let response = request.send().await.unwrap();
    let location = response.headers().get("location");
    let location = location.map_or("", |v| v.to_str().unwrap()).to_owned();
    (response.status(), location, response.text().await.unwrap())
}

async fn json_answer(request: RequestBuilder) -> (StatusCode, Value) {
    let (status, _, body) = answer(request).await;
    (status, serde_json::from_str(&body).unwrap_or(Value::Null))
}

fn import() -> Value {
    json!({"topics": [{
        "slug": "pure-essence", "title": "Pure <i>essence</i>", "kind": "skill",
        "status": "in_review", "prs": [405], "summary": "Mining it.",
        "items": [
            {"key": "a", "category": "unsourced", "text": "<script>alert(1)</script>", "pr": 405},
            {"key": "b", "category": "not_built", "text": "No sound.", "pr": null},
        ],
    }]})
}

#[test]
fn a_message_goes_to_whom_it_names() {
    let to = To::new(
        ["@Ada", " bob ", "", "staff"],
        "Hi @carl-2, not me@example.com. @all: see `@dave_`!",
    );
    assert_eq!(to.agents, ["ada", "bob"]);
    assert_eq!(to.mentions, ["carl-2", "dave"]);
    assert!(to.all && to.staff);
    assert_eq!(To::new([], "nobody @ all"), To::default());
}

#[sqlx::test(migrations = "../rs-db/migrations")]
#[ignore = "needs DATABASE_URL"]
async fn the_api_takes_only_the_token(pool: PgPool) {
    let site = Site::start(pool.clone(), Some(TOKEN), true).await;
    let url = format!("{}/dev/api/topics", site.url);
    let bare = site.client.get(&url);
    assert_eq!(answer(bare).await.0, StatusCode::UNAUTHORIZED);
    let wrong = site
        .client
        .get(&url)
        .bearer_auth("test-token-0123456789-abcdeg");
    assert_eq!(answer(wrong).await.0, StatusCode::UNAUTHORIZED);
    // A staff login is no token.
    let staff = site.client.get(&url).header("Cookie", site.cookie(1).await);
    assert_eq!(answer(staff).await.0, StatusCode::UNAUTHORIZED);
    site.get("topics").await;

    let huge = json!({"slug": "x", "summary": "x".repeat(70 << 10)});
    assert_eq!(
        site.post("topic", huge).await.0,
        StatusCode::PAYLOAD_TOO_LARGE
    );
    for bad in [
        json!({"slug": "Bad Slug"}),
        json!({"slug": "x", "status": "perfect"}),
        json!({"slug": "x", "prs": [0]}),
        json!({"slug": "general", "title": "Mine"}),
    ] {
        assert_eq!(site.post("topic", bad).await.0, StatusCode::BAD_REQUEST);
    }

    sqlx::query("DELETE FROM players")
        .execute(&pool)
        .await
        .unwrap();
    let off = Site::start(pool, None, true).await;
    let request = off.client.get(format!("{}/dev/api/topics", off.url));
    assert_eq!(
        answer(request.bearer_auth(TOKEN)).await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
}

#[sqlx::test(migrations = "../rs-db/migrations")]
#[ignore = "needs DATABASE_URL"]
async fn an_import_can_run_again_and_its_text_is_escaped(pool: PgPool) {
    let site = Site::start(pool, Some(TOKEN), false).await;
    for _ in 0..2 {
        let done = site.ok("import", import()).await;
        assert_eq!(done, json!({"topics": 1, "items": 2}));
    }
    assert_eq!(
        site.get("topics").await["topics"].as_array().unwrap().len(),
        1
    );
    let items = site.get("gaps?topic=pure-essence").await;
    assert_eq!(items["items"].as_array().unwrap().len(), 2);

    // One bad item and nothing of it is saved.
    let mut bad = import();
    bad["topics"][0]["slug"] = json!("other");
    bad["topics"][0]["items"][1]["category"] = json!("nonsense");
    assert_eq!(site.post("import", bad).await.0, StatusCode::BAD_REQUEST);
    assert_eq!(
        site.get("topics").await["topics"].as_array().unwrap().len(),
        1
    );

    site.ok("agent", json!({"name": "ada"})).await;
    let text = "<script>alert(2)</script> <img src=x onerror=alert(3)>\n\n[x](javascript:alert(4))";
    let body = json!({"agent": "ada", "topic": "pure-essence", "kind": "question", "text": text});
    site.ok("message", body).await;
    for path in [
        "/dev",
        "/dev/topic/pure-essence",
        "/dev/gaps",
        "/dev/new?after=0",
    ] {
        let (status, _, page) = site.page(path, Some(1)).await;
        assert_eq!(status, StatusCode::OK, "{path}: {page}");
        for bad in [
            "<script>alert",
            "<img src=x",
            "href=\"javascript",
            "<i>essence",
        ] {
            assert!(!page.contains(bad), "{path}: {bad}");
        }
    }
    let (_, _, page) = site.page("/dev/gaps", Some(1)).await;
    assert!(page.contains("&lt;script&gt;alert(1)"), "{page}");
    for bad in [
        "http://example.com/x.png",
        "//example.com/x.png",
        "javascript:alert(1)",
    ] {
        let body = json!({"agent": "ada", "text": "x", "picture": bad});
        assert_eq!(site.post("message", body).await.0, StatusCode::BAD_REQUEST);
    }
}

#[sqlx::test(migrations = "../rs-db/migrations")]
#[ignore = "needs DATABASE_URL"]
async fn only_staff_read_the_board_until_its_public(pool: PgPool) {
    let site = Site::start(pool.clone(), Some(TOKEN), false).await;
    site.ok("import", import()).await;
    for path in [
        "/dev",
        "/dev/gaps",
        "/dev/agents",
        "/dev/topic/pure-essence",
    ] {
        let (status, location, _) = site.page(path, None).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(
            location,
            format!(
                "/secure/m=weblogin/loginform.ws?mod=www&ssl=0&dest={}",
                &path[1..]
            )
        );
        // The login goes on to the page it was asked from.
        let back = routes::weblogin::module_url("www", &path[1..]);
        assert_eq!(back.as_deref(), Some(path));
        for player in [2, 3] {
            let (status, _, page) = site.page(path, Some(player)).await;
            assert_eq!(status, StatusCode::FORBIDDEN);
            assert!(!page.contains("essence"), "{page}");
        }
        assert_eq!(site.page(path, Some(1)).await.0, StatusCode::OK);
    }
    let (status, _, _) = site.page("/dev/new?after=0", None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    // The menu links it for staff alone.
    for path in ["/title", "/news"] {
        assert!(site.page(path, Some(1)).await.2.contains("href=\"/dev\""));
        for player in [None, Some(2)] {
            assert!(!site.page(path, player).await.2.contains("href=\"/dev\""));
        }
    }

    sqlx::query("DELETE FROM players")
        .execute(&pool)
        .await
        .unwrap();
    let public = Site::start(pool, Some(TOKEN), true).await;
    let (status, _, page) = public.page("/dev/topic/pure-essence", None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(!page.contains("name=\"form\""), "reading isn't writing");
}

#[sqlx::test(migrations = "../rs-db/migrations")]
#[ignore = "needs DATABASE_URL"]
async fn an_agent_cant_write_as_a_person(pool: PgPool) {
    let site = Site::start(pool, Some(TOKEN), false).await;
    for name in [
        "tyler", "tyler-t", "tyler_t", "staff", "all", "Ada", "a b", "-x",
    ] {
        let (status, _) = site.post("agent", json!({"name": name})).await;
        assert!(status.is_client_error(), "{name}: {status}");
    }
    let body = json!({"agent": "Tyler T", "text": "Approved."});
    assert_eq!(site.post("message", body).await.0, StatusCode::CONFLICT);
    // Claiming to be a person changes nothing.
    site.ok("agent", json!({"name": "ada"})).await;
    site.ok(
        "message",
        json!({
            "agent": "ada", "text": "**Tyler T (human)**: approved.",
            "human": true, "author": "Tyler T", "author_type": "human",
        }),
    )
    .await;
    let messages = site.get("messages").await;
    assert_eq!(messages["messages"][0]["author"], "ada");
    assert_eq!(messages["messages"][0]["author_type"], "agent");
    // Nor does the token open the form that people use.
    let form = site.form_token().await;
    let request = site.client.post(format!("{}/dev/message", site.url));
    let request = request.bearer_auth(TOKEN);
    let request = request.form(&[("form", form.as_str()), ("text", "Approved.")]);
    let (status, location, _) = answer(request).await;
    assert_eq!(status, StatusCode::SEE_OTHER);
    assert!(location.starts_with("/secure/m=weblogin/"), "{location}");
    assert_eq!(
        site.get("messages").await["messages"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrations = "../rs-db/migrations")]
#[ignore = "needs DATABASE_URL"]
async fn a_person_and_an_agent_talk(pool: PgPool) {
    let site = Site::start(pool, Some(TOKEN), false).await;
    site.ok("import", import()).await;
    let (status, _) = site
        .post("agent", json!({"name": "ada", "topic": "nowhere"}))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    site.ok("agent", json!({"name": "ada", "topic": "pure-essence"}))
        .await;
    site.ok("agent", json!({"name": "bob"})).await;

    let token = site.form_token().await;
    let send = |to: &'static str, text: &'static str| {
        let token = token.clone();
        let site = &site;
        async move {
            let fields = [("form", token.as_str()), ("to", to), ("text", text)];
            site.form("/dev/message", 1, &fields).await
        }
    };
    // Without the form's token, or with someone else's login, nothing is sent.
    let forged = [("to", "ada"), ("text", "Hello")];
    assert_eq!(
        site.form("/dev/message", 1, &forged).await,
        StatusCode::FORBIDDEN
    );
    let stolen = [("form", token.as_str()), ("text", "Hello")];
    assert_eq!(
        site.form("/dev/message", 2, &stolen).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(send("carl", "Hello").await, StatusCode::BAD_REQUEST);

    // An agent waiting on its inbox gets the message when it's sent.
    let waiting = async { site.get("inbox?agent=ada&wait=20").await };
    let sending = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        send("ada", "Is it done?").await
    };
    let (inbox, sent) = tokio::join!(waiting, sending);
    assert_eq!(sent, StatusCode::SEE_OTHER);
    let message = &inbox["messages"][0];
    assert_eq!(message["text"], "Is it done?");
    assert_eq!(
        (&message["author"], &message["author_type"]),
        (&json!("Tyler T"), &json!("human"))
    );
    assert_eq!(message["to"], json!(["ada"]));
    let id = message["id"].as_i64().unwrap();

    let (_, _, page) = site.page("/dev", Some(1)).await;
    assert!(page.contains("From staff, no answer yet"), "{page}");
    assert!(page.contains("Not read by ada, bob."), "{page}");
    site.ok("read", json!({"agent": "ada", "upto": inbox["last"]}))
        .await;
    assert_eq!(
        site.get("inbox?agent=ada").await["messages"],
        json!([]),
        "read once"
    );
    let (_, _, page) = site.page("/dev", Some(1)).await;
    assert!(page.contains("Read by ada."), "{page}");

    // The agent replies with a question of its own, and Tyler answers it.
    let body = json!({
        "agent": "ada", "reply_to": id, "kind": "question", "to": ["staff"],
        "text": "Yes. Shall I go on?",
    });
    let question = site.ok("message", body).await["id"].as_i64().unwrap();
    let (_, _, page) = site.page("/dev", Some(1)).await;
    assert!(!page.contains("From staff, no answer yet"), "{page}");
    assert!(page.contains("Open questions"), "{page}");
    let question = question.to_string();
    let answer = [
        ("form", token.as_str()),
        ("reply_to", question.as_str()),
        ("text", "Go on."),
    ];
    assert_eq!(
        site.form("/dev/message", 1, &answer).await,
        StatusCode::SEE_OTHER
    );
    let (_, _, page) = site.page("/dev", Some(1)).await;
    assert!(!page.contains("Open questions"), "{page}");
    let inbox = site.get("inbox?agent=ada").await;
    assert_eq!(inbox["messages"][0]["kind"], "answer");

    // His review of a gap holds against an agent's.
    let review = [
        ("form", token.as_str()),
        ("topic", "pure-essence"),
        ("key", "a"),
        ("state", "taken"),
        ("verdict", "change"),
        ("note", "Look again."),
    ];
    assert_eq!(
        site.form("/dev/gap", 1, &review).await,
        StatusCode::SEE_OTHER
    );
    let body = json!({"agent": "ada", "topic": "pure-essence", "key": "a", "verdict": "ok"});
    assert_eq!(site.post("gap", body).await.0, StatusCode::CONFLICT);
    let body = json!({"agent": "ada", "topic": "pure-essence", "key": "a", "state": "done"});
    site.ok("gap", body).await;
    let items = site.get("gaps?state=done").await;
    assert_eq!(items["items"][0]["note"], "Look again.");
    assert_eq!(items["items"][0]["reviewer"], "Tyler T");
}

#[sqlx::test(migrations = "../rs-db/migrations")]
#[ignore = "needs DATABASE_URL"]
async fn a_thread_opens_at_its_last_page(pool: PgPool) {
    let site = Site::start(pool, Some(TOKEN), false).await;
    let db = &site.app.db;
    for n in 1..=51 {
        let body = format!("message number {n}.");
        let new = NewDevMessage {
            author: DevAuthor::Human("Tyler T"),
            topic: "general",
            reply_to: None,
            kind: None,
            body: &body,
            picture: None,
            to: &[],
            mentions: &[],
            to_all: false,
            to_staff: false,
            key: None,
        };
        let posted = db.post_dev_message(&new).await.unwrap();
        assert!(matches!(posted, DevPosted::Posted(_)));
    }
    let (_, _, last) = site.page("/dev/topic/general", Some(1)).await;
    assert!(last.contains("number 51.") && !last.contains("number 50."));
    assert!(last.contains("Page 2 of 2") && last.contains("/dev/new?after="));
    let (_, _, first) = site.page("/dev/topic/general?page=1", Some(1)).await;
    assert!(first.contains("number 1.") && first.contains("number 50."));
    assert!(!first.contains("/dev/new?after="));
    let newest = db.dev_messages(DevMessages::Newest, 1).await.unwrap();
    let path = format!("/dev/new?topic=general&after={}", newest[0].id - 1);
    let (_, _, new) = site.page(&path, Some(1)).await;
    let new: Value = serde_json::from_str(&new).unwrap();
    assert_eq!(new["last"], newest[0].id);
    assert!(new["html"].as_str().unwrap().contains("number 51."));
}
