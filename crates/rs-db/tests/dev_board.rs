use rs_db::{
    Db, DevAgentEdit, DevAuthor, DevGapEdit, DevGapFilter, DevGapSaved, DevMessage, DevMessages,
    DevPosted, DevReview, DevTopicEdit, NewDevMessage,
};
use sqlx::PgPool;

const HUMAN: DevAuthor = DevAuthor::Human("Tyler T");

async fn topic(db: &Db, slug: &str) {
    db.save_dev_topic(&DevTopicEdit {
        slug,
        ..Default::default()
    })
    .await
    .unwrap();
}

async fn agent(db: &Db, name: &str, follow: &[&str]) {
    let follow: Vec<String> = follow.iter().map(|&s| s.to_owned()).collect();
    let edit = DevAgentEdit {
        name,
        follow: &follow,
        ..Default::default()
    };
    assert!(db.save_dev_agent(&edit).await.unwrap());
}

fn message<'a>(author: DevAuthor<'a>, topic: &'a str, body: &'a str) -> NewDevMessage<'a> {
    NewDevMessage {
        author,
        topic,
        reply_to: None,
        kind: None,
        body,
        picture: None,
        to: &[],
        mentions: &[],
        to_all: false,
        to_staff: false,
        key: None,
    }
}

async fn post(db: &Db, new: NewDevMessage<'_>) -> i64 {
    match db.post_dev_message(&new).await.unwrap() {
        DevPosted::Posted(id) => id,
        other => panic!("{other:?}"),
    }
}

async fn inbox(db: &Db, agent: &str) -> Vec<String> {
    let after = db.dev_read_mark(agent).await.unwrap().unwrap();
    let which = DevMessages::Inbox { agent, after };
    let messages = db.dev_messages(which, 50).await.unwrap();
    messages.into_iter().map(|m| m.text).collect()
}

async fn all(db: &Db) -> Vec<DevMessage> {
    let which = DevMessages::After {
        topic: None,
        after: 0,
    };
    db.dev_messages(which, 100).await.unwrap()
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn saving_twice_gives_one_row(pool: PgPool) {
    let db = Db::from_pool(pool);
    let mut edit = DevTopicEdit {
        slug: "pure-essence",
        title: Some("Pure essence"),
        kind: Some("skill"),
        status: Some("in_review"),
        prs: Some(&[405]),
        summary: Some("Mining it."),
    };
    db.save_dev_topic(&edit).await.unwrap();
    let first = db.dev_topic("pure-essence").await.unwrap().unwrap();
    // The same again changes nothing, its updated time included.
    db.save_dev_topic(&edit).await.unwrap();
    let again = db.dev_topic("pure-essence").await.unwrap().unwrap();
    assert_eq!(first.updated_ms, again.updated_ms);
    // Only what's given changes.
    edit = DevTopicEdit {
        slug: "pure-essence",
        status: Some("live"),
        ..Default::default()
    };
    db.save_dev_topic(&edit).await.unwrap();
    let topics = db.dev_topics().await.unwrap();
    assert_eq!(topics.len(), 1, "the general room isn't a feature");
    assert_eq!(
        (topics[0].title.as_str(), topics[0].status.as_str()),
        ("Pure essence", "live")
    );
    assert_eq!(topics[0].prs, [405]);

    let gap = DevGapEdit {
        topic: "pure-essence",
        key: "sound",
        category: Some("unsourced"),
        text: Some("No sound."),
        pr: Some(405),
        ..Default::default()
    };
    let DevGapSaved::Saved(id) = db.save_dev_gap(&gap).await.unwrap() else {
        panic!("not saved");
    };
    // A person reviews it and an import runs again: the review stays.
    let review = |by, verdict| DevGapEdit {
        topic: "pure-essence",
        key: "sound",
        state: Some("taken"),
        review: Some(DevReview {
            verdict,
            note: "Look at the video.",
            by,
        }),
        ..Default::default()
    };
    db.save_dev_gap(&review(HUMAN, "change")).await.unwrap();
    assert_eq!(db.save_dev_gap(&gap).await.unwrap(), DevGapSaved::Saved(id));
    assert_eq!(
        db.save_dev_gap(&review(DevAuthor::Agent("builder"), "ok"))
            .await
            .unwrap(),
        DevGapSaved::ReviewedByHuman
    );
    let gaps = db.dev_gaps(&DevGapFilter::default(), 50).await.unwrap();
    assert_eq!(gaps.len(), 1);
    assert_eq!(
        (gaps[0].state.as_str(), gaps[0].verdict.as_str()),
        ("taken", "change")
    );
    assert_eq!(gaps[0].reviewer.as_deref(), Some("Tyler T"));

    let new = DevGapEdit {
        topic: "pure-essence",
        key: "other",
        ..Default::default()
    };
    assert_eq!(
        db.save_dev_gap(&new).await.unwrap(),
        DevGapSaved::Incomplete
    );
    let nowhere = DevGapEdit { topic: "x", ..gap };
    assert_eq!(
        db.save_dev_gap(&nowhere).await.unwrap(),
        DevGapSaved::NoTopic
    );
    let counts = db.dev_gap_counts(None).await.unwrap();
    assert_eq!((counts.len(), counts[0].count), (1, 1));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn an_inbox_holds_only_what_is_addressed_or_followed(pool: PgPool) {
    let db = Db::from_pool(pool);
    topic(&db, "wolf").await;
    topic(&db, "slayer").await;
    post(&db, message(HUMAN, "wolf", "before anyone came")).await;
    agent(&db, "ada", &["wolf"]).await;
    agent(&db, "bob", &[]).await;
    assert!(inbox(&db, "ada").await.is_empty());

    let bob = ["bob".to_owned()];
    let direct = NewDevMessage {
        to: &bob,
        ..message(HUMAN, "slayer", "to bob")
    };
    let direct = post(&db, direct).await;
    post(&db, message(HUMAN, "wolf", "in wolf")).await;
    let everyone = NewDevMessage {
        to_all: true,
        ..message(HUMAN, "slayer", "to all")
    };
    post(&db, everyone).await;
    post(&db, message(HUMAN, "slayer", "in slayer")).await;
    post(&db, message(HUMAN, "general", "in general")).await;
    let named = ["bob".to_owned(), "nobody".to_owned()];
    let mention = NewDevMessage {
        mentions: &named,
        ..message(DevAuthor::Agent("ada"), "wolf", "hey @bob @nobody")
    };
    post(&db, mention).await;

    // Not what ada wrote herself, nor what's between others.
    assert_eq!(inbox(&db, "ada").await, ["in wolf", "to all", "in general"]);
    assert_eq!(
        inbox(&db, "bob").await,
        ["to bob", "to all", "in general", "hey @bob @nobody"]
    );

    // Read marks: as far as bob got, and never back or past the end.
    assert_eq!(db.dev_mark_read("bob", direct).await.unwrap(), Some(direct));
    assert_eq!(db.dev_mark_read("bob", 0).await.unwrap(), Some(direct));
    assert_eq!(inbox(&db, "bob").await.len(), 3);
    let messages = all(&db).await;
    let find = |text: &str| messages.iter().find(|m| m.text == text).unwrap();
    assert_eq!(find("to bob").to, ["bob"]);
    assert_eq!(find("to bob").read_by, ["bob"]);
    assert_eq!(find("to all").unread_by, ["ada", "bob"]);
    // Nobody is said to have read what was written before they came.
    assert!(find("before anyone came").read_by.is_empty());
    let end = messages.last().unwrap().id;
    assert_eq!(db.dev_mark_read("bob", i64::MAX).await.unwrap(), Some(end));
    assert!(inbox(&db, "bob").await.is_empty());
    assert_eq!(db.dev_mark_read("nobody", 1).await.unwrap(), None);

    let lost = ["carl".to_owned()];
    let lost = NewDevMessage {
        to: &lost,
        ..message(HUMAN, "wolf", "?")
    };
    assert_eq!(
        db.post_dev_message(&lost).await.unwrap(),
        DevPosted::UnknownAgents(vec!["carl".to_owned()])
    );
    let stranger = message(DevAuthor::Agent("carl"), "wolf", "?");
    assert_eq!(
        db.post_dev_message(&stranger).await.unwrap(),
        DevPosted::NotRegistered
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_reply_closes_a_question(pool: PgPool) {
    let db = Db::from_pool(pool);
    topic(&db, "wolf").await;
    agent(&db, "ada", &[]).await;
    agent(&db, "bob", &[]).await;
    let open = async || {
        let which = DevMessages::OpenQuestions { topic: None };
        db.dev_messages(which, 50).await.unwrap().len()
    };
    let ask = |to_staff| NewDevMessage {
        kind: Some("question"),
        to_staff,
        ..message(DevAuthor::Agent("ada"), "wolf", "Which one?")
    };
    let reply = |author, to| NewDevMessage {
        reply_to: Some(to),
        ..message(author, "ignored", "This one.")
    };
    let question = post(&db, ask(false)).await;
    assert_eq!(open().await, 1);
    // A thought about it leaves it open; an answer closes it.
    let thought = NewDevMessage {
        kind: Some("thought"),
        ..reply(DevAuthor::Agent("bob"), question)
    };
    post(&db, thought).await;
    assert_eq!(open().await, 1);
    let answer = post(&db, reply(DevAuthor::Agent("bob"), question)).await;
    assert_eq!(open().await, 0);
    let messages = all(&db).await;
    assert_eq!(messages[0].answered_by, Some(answer));
    let last = messages.last().unwrap();
    assert_eq!(
        (last.kind.as_str(), last.topic.as_str()),
        ("answer", "wolf")
    );
    assert_eq!(last.to, ["ada"], "the asker hears of it");

    // One to the staff waits for a person.
    let question = post(&db, ask(true)).await;
    post(&db, reply(DevAuthor::Agent("bob"), question)).await;
    assert_eq!(open().await, 1);
    post(&db, reply(HUMAN, question)).await;
    assert_eq!(open().await, 0);

    // A person's message waits for an agent's reply; their answers don't.
    let order = post(&db, message(HUMAN, "wolf", "Please test it.")).await;
    let unanswered = db.dev_messages(DevMessages::Unanswered, 50).await.unwrap();
    let ids: Vec<i64> = unanswered.iter().map(|m| m.id).collect();
    assert_eq!(ids, [order]);
    let mut done = reply(DevAuthor::Agent("ada"), order);
    done.key = Some("done-1");
    let id = post(&db, done).await;
    assert_eq!(post(&db, done).await, id, "sent twice, kept once");
    let unanswered = db.dev_messages(DevMessages::Unanswered, 50).await.unwrap();
    assert!(unanswered.is_empty());
    let last = all(&db).await.pop().unwrap();
    assert_eq!((last.author_type.as_str(), last.to_staff), ("agent", true));
}
