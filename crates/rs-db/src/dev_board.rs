//! The development board (the website's `/dev`): a topic for each feature
//! with the gaps it still has, the threads agents and staff write in, and
//! each agent's inbox.

use crate::{Db, Error};
use serde::Serialize;
use sqlx::{Postgres, Transaction};

pub const DEV_KINDS: [&str; 4] = ["quest", "skill", "system", "activity"];
pub const DEV_STATUSES: [&str; 6] = [
    "not_started",
    "building",
    "in_review",
    "live",
    "played_pass",
    "played_fail",
];
pub const DEV_CATEGORIES: [&str; 6] = [
    "not_built",
    "bug",
    "stand_in",
    "text_source",
    "unsourced",
    "question",
];
pub const DEV_STATES: [&str; 3] = ["open", "taken", "done"];
pub const DEV_VERDICTS: [&str; 3] = ["none", "ok", "change"];
pub const DEV_MESSAGE_KINDS: [&str; 6] =
    ["thought", "progress", "update", "gap", "question", "answer"];
pub const DEV_AGENT_STATUSES: [&str; 3] = ["working", "waiting", "done"];

/// The room for what belongs to no feature. Every agent follows it.
pub const DEV_GENERAL: &str = "general";

/// The advisory lock posting holds, so messages are committed in the order
/// of their ids: a reader who has seen message 7 never misses a late 6.
const POST_LOCK: i64 = 0x6465_765f_706f_7374;

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct DevTopic {
    pub id: i64,
    pub slug: String,
    pub title: String,
    pub kind: String,
    pub status: String,
    pub prs: Vec<i32>,
    pub summary: String,
    pub updated: String,
    pub updated_ms: i64,
    /// Gaps not done yet.
    pub open_gaps: i64,
    pub open_questions: i64,
}

/// A topic to add or change: what's `None` stays as it is.
#[derive(Clone, Debug, Default)]
pub struct DevTopicEdit<'a> {
    pub slug: &'a str,
    pub title: Option<&'a str>,
    pub kind: Option<&'a str>,
    pub status: Option<&'a str>,
    pub prs: Option<&'a [i32]>,
    pub summary: Option<&'a str>,
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct DevGap {
    pub id: i64,
    pub topic: String,
    pub topic_title: String,
    pub key: String,
    pub category: String,
    pub text: String,
    pub pr: Option<i32>,
    pub state: String,
    pub verdict: String,
    pub note: String,
    pub reviewer: Option<String>,
    pub reviewer_human: bool,
    pub updated: String,
    pub updated_ms: i64,
}

/// A gap to add or change, by its topic and key: what's `None` stays as it
/// is. A new one needs its category and text.
#[derive(Clone, Debug, Default)]
pub struct DevGapEdit<'a> {
    pub topic: &'a str,
    pub key: &'a str,
    pub category: Option<&'a str>,
    pub text: Option<&'a str>,
    pub pr: Option<i32>,
    pub state: Option<&'a str>,
    pub review: Option<DevReview<'a>>,
}

#[derive(Clone, Copy, Debug)]
pub struct DevReview<'a> {
    pub verdict: &'a str,
    pub note: &'a str,
    pub by: DevAuthor<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DevGapSaved {
    Saved(i64),
    NoTopic,
    /// A new gap without its category or text.
    Incomplete,
    /// An agent's verdict on one a person has given.
    ReviewedByHuman,
}

#[derive(Clone, Debug, Default)]
pub struct DevGapFilter<'a> {
    pub topic: Option<&'a str>,
    pub category: Option<&'a str>,
    pub state: Option<&'a str>,
    pub after: i64,
}

/// Who wrote something, by how it was sent: a signed-in staff account on the
/// website, or an agent through the API.
#[derive(Clone, Copy, Debug)]
pub enum DevAuthor<'a> {
    Human(&'a str),
    Agent(&'a str),
}

impl<'a> DevAuthor<'a> {
    fn parts(self) -> (&'a str, bool) {
        match self {
            Self::Human(name) => (name, true),
            Self::Agent(name) => (name, false),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NewDevMessage<'a> {
    pub author: DevAuthor<'a>,
    /// Ignored for a reply, which goes where the message it answers is.
    pub topic: &'a str,
    pub reply_to: Option<i64>,
    /// `None` is an answer under a question and an update elsewhere.
    pub kind: Option<&'a str>,
    pub body: &'a str,
    pub picture: Option<&'a str>,
    /// Agents by name; all must be registered.
    pub to: &'a [String],
    /// Names from the text: those that aren't agents are only text.
    pub mentions: &'a [String],
    pub to_all: bool,
    pub to_staff: bool,
    pub key: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DevPosted {
    Posted(i64),
    NoTopic,
    NoMessage,
    /// The agent posting isn't registered.
    NotRegistered,
    UnknownAgents(Vec<String>),
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct DevMessage {
    pub id: i64,
    pub topic: String,
    pub topic_title: String,
    pub reply_to: Option<i64>,
    pub reply_author: Option<String>,
    pub author: String,
    /// `human` or `agent`, from how it was sent.
    pub author_type: String,
    pub kind: String,
    pub text: String,
    pub picture: Option<String>,
    pub to_all: bool,
    pub to_staff: bool,
    /// The agents it names.
    pub to: Vec<String>,
    /// Of everyone it reaches, who has read it and who hasn't.
    pub read_by: Vec<String>,
    pub unread_by: Vec<String>,
    pub answered_by: Option<i64>,
    pub at: String,
    pub at_ms: i64,
}

/// Which messages to list.
#[derive(Clone, Copy, Debug)]
pub enum DevMessages<'a> {
    /// Oldest first, after `after`, in one topic or all.
    After {
        topic: Option<&'a str>,
        after: i64,
    },
    /// Oldest first, from the `offset`th of a topic's.
    Page {
        topic: &'a str,
        offset: i64,
    },
    Newest,
    /// Unanswered, oldest first, in one topic or all.
    OpenQuestions {
        topic: Option<&'a str>,
    },
    /// Written by a person (answers apart), with no agent's reply yet.
    Unanswered,
    /// What reached an agent after `after`, oldest first.
    Inbox {
        agent: &'a str,
        after: i64,
    },
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct DevAgent {
    pub name: String,
    pub works_on: String,
    pub topic: Option<String>,
    pub topic_title: Option<String>,
    pub pr: Option<i32>,
    pub status: String,
    pub follows: Vec<String>,
    pub read_id: i64,
    /// Messages it hasn't marked as read.
    pub unread: i64,
    pub seen: String,
    pub seen_secs: i64,
}

/// An agent's profile: what's `None` stays as it is.
#[derive(Clone, Debug, Default)]
pub struct DevAgentEdit<'a> {
    pub name: &'a str,
    pub works_on: Option<&'a str>,
    pub topic: Option<&'a str>,
    pub pr: Option<i32>,
    pub status: Option<&'a str>,
    pub follow: &'a [String],
    pub unfollow: &'a [String],
}

/// A count of the gaps in one state and category.
#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct DevGapCount {
    pub state: String,
    pub category: String,
    pub count: i64,
}

macro_rules! stamp {
    ($column:literal) => {
        concat!(
            "to_char(",
            $column,
            " AT TIME ZONE 'UTC', 'DD-Mon-YYYY HH24:MI')"
        )
    };
}

macro_rules! topic_query {
    () => {
        concat!(
            "SELECT t.id, t.slug, t.title, t.kind, t.status, t.prs, t.summary, ",
            stamp!("t.updated_at"),
            " AS updated, ",
            ms!("t.updated_at"),
            " AS updated_ms,
              (SELECT count(*) FROM dev_gaps g WHERE g.topic_id = t.id AND g.state <> 'done') AS open_gaps,
              (SELECT count(*) FROM dev_messages m WHERE m.topic_id = t.id
                 AND m.kind = 'question' AND m.answered_by IS NULL) AS open_questions
             FROM dev_topics t"
        )
    };
}

macro_rules! message_query {
    ($rest:literal) => {
        concat!(
            "SELECT m.id, t.slug AS topic, t.title AS topic_title, m.reply_to,
              (SELECT p.author FROM dev_messages p WHERE p.id = m.reply_to) AS reply_author,
              m.author, CASE WHEN m.human THEN 'human' ELSE 'agent' END AS author_type,
              m.kind, m.body AS text, m.picture, m.to_all, m.to_staff,
              ARRAY(SELECT r.name FROM dev_recipients r
                    WHERE r.message_id = m.id AND r.direct ORDER BY r.name) AS \"to\",
              ARRAY(SELECT r.name FROM dev_recipients r
                    WHERE r.message_id = m.id AND r.read ORDER BY r.name) AS read_by,
              ARRAY(SELECT r.name FROM dev_recipients r
                    WHERE r.message_id = m.id AND NOT r.read ORDER BY r.name) AS unread_by,
              m.answered_by, ",
            stamp!("m.created_at"),
            " AS at, ",
            ms!("m.created_at"),
            " AS at_ms
             FROM dev_messages m JOIN dev_topics t ON t.id = m.topic_id ",
            $rest
        )
    };
}

impl Db {
    /// Every feature's topic (not the general room), by title.
    pub async fn dev_topics(&self) -> Result<Vec<DevTopic>, Error> {
        sqlx::query_as(concat!(
            topic_query!(),
            " WHERE t.kind <> 'room' ORDER BY lower(t.title), t.id"
        ))
        .fetch_all(&self.pool)
        .await
    }

    pub async fn dev_topic(&self, slug: &str) -> Result<Option<DevTopic>, Error> {
        sqlx::query_as(concat!(topic_query!(), " WHERE t.slug = $1"))
            .bind(slug)
            .fetch_optional(&self.pool)
            .await
    }

    /// Adds or changes a topic. Its updated time moves only if something
    /// did. The general room stays as it is.
    pub async fn save_dev_topic(&self, edit: &DevTopicEdit<'_>) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO dev_topics AS t (slug, title, kind, status, prs, summary)
             VALUES ($1, coalesce($2, $1), coalesce($3, 'system'), coalesce($4, 'not_started'),
                     coalesce($5, '{}'::int[]), coalesce($6, ''))
             ON CONFLICT (slug) DO UPDATE SET
                 title = coalesce($2, t.title), kind = coalesce($3, t.kind),
                 status = coalesce($4, t.status), prs = coalesce($5, t.prs),
                 summary = coalesce($6, t.summary), updated_at = now()
             WHERE t.kind <> 'room'
               AND (t.title, t.kind, t.status, t.prs, t.summary) IS DISTINCT FROM
                   (coalesce($2, t.title), coalesce($3, t.kind), coalesce($4, t.status),
                    coalesce($5, t.prs), coalesce($6, t.summary))",
        )
        .bind(edit.slug)
        .bind(edit.title)
        .bind(edit.kind)
        .bind(edit.status)
        .bind(edit.prs)
        .bind(edit.summary)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Adds or changes a gap by its topic and key.
    pub async fn save_dev_gap(&self, edit: &DevGapEdit<'_>) -> Result<DevGapSaved, Error> {
        let mut tx = self.pool.begin().await?;
        let topic: Option<i64> =
            sqlx::query_scalar("SELECT id FROM dev_topics WHERE slug = $1 FOR UPDATE")
                .bind(edit.topic)
                .fetch_optional(&mut *tx)
                .await?;
        let Some(topic) = topic else {
            return Ok(DevGapSaved::NoTopic);
        };
        let old: Option<(i64, bool)> = sqlx::query_as(
            "SELECT id, reviewer_human FROM dev_gaps WHERE topic_id = $1 AND key = $2",
        )
        .bind(topic)
        .bind(edit.key)
        .fetch_optional(&mut *tx)
        .await?;
        let review = edit.review.map(|r| (r.verdict, r.note, r.by.parts()));
        let (id, by_human) = match old {
            Some(old) => old,
            None => {
                let (Some(category), Some(text)) = (edit.category, edit.text) else {
                    return Ok(DevGapSaved::Incomplete);
                };
                let id = sqlx::query_scalar(
                    "INSERT INTO dev_gaps (topic_id, key, category, body)
                     VALUES ($1, $2, $3, $4) RETURNING id",
                )
                .bind(topic)
                .bind(edit.key)
                .bind(category)
                .bind(text)
                .fetch_one(&mut *tx)
                .await?;
                (id, false)
            }
        };
        if by_human && matches!(review, Some((_, _, (_, false)))) {
            return Ok(DevGapSaved::ReviewedByHuman);
        }
        sqlx::query(
            "UPDATE dev_gaps g SET
                 category = coalesce($2, g.category), body = coalesce($3, g.body),
                 pr = coalesce($4, g.pr), state = coalesce($5, g.state),
                 verdict = coalesce($6, g.verdict), note = coalesce($7, g.note),
                 reviewer = coalesce($8, g.reviewer),
                 reviewer_human = coalesce($9, g.reviewer_human), updated_at = now()
             WHERE g.id = $1
               AND (g.category, g.body, g.pr, g.state, g.verdict, g.note, g.reviewer, g.reviewer_human)
                   IS DISTINCT FROM
                   (coalesce($2, g.category), coalesce($3, g.body), coalesce($4, g.pr),
                    coalesce($5, g.state), coalesce($6, g.verdict), coalesce($7, g.note),
                    coalesce($8, g.reviewer), coalesce($9, g.reviewer_human))",
        )
        .bind(id)
        .bind(edit.category)
        .bind(edit.text)
        .bind(edit.pr)
        .bind(edit.state)
        .bind(review.map(|r| r.0))
        .bind(review.map(|r| r.1))
        .bind(review.map(|r| r.2.0))
        .bind(review.map(|r| r.2.1))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(DevGapSaved::Saved(id))
    }

    /// Gaps by id, after `filter.after`.
    pub async fn dev_gaps(
        &self,
        filter: &DevGapFilter<'_>,
        limit: i64,
    ) -> Result<Vec<DevGap>, Error> {
        sqlx::query_as(concat!(
            "SELECT g.id, t.slug AS topic, t.title AS topic_title, g.key, g.category,
                    g.body AS text, g.pr, g.state, g.verdict, g.note, g.reviewer, g.reviewer_human, ",
            stamp!("g.updated_at"),
            " AS updated, ",
            ms!("g.updated_at"),
            " AS updated_ms
             FROM dev_gaps g JOIN dev_topics t ON t.id = g.topic_id
             WHERE g.id > $1 AND ($2::text IS NULL OR t.slug = $2)
               AND ($3::text IS NULL OR g.category = $3) AND ($4::text IS NULL OR g.state = $4)
             ORDER BY g.id LIMIT $5"
        ))
        .bind(filter.after)
        .bind(filter.topic)
        .bind(filter.category)
        .bind(filter.state)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
    }

    /// How many gaps there are of each state and category, in one topic or
    /// all.
    pub async fn dev_gap_counts(&self, topic: Option<&str>) -> Result<Vec<DevGapCount>, Error> {
        sqlx::query_as(
            "SELECT g.state, g.category, count(*) AS count
             FROM dev_gaps g JOIN dev_topics t ON t.id = g.topic_id
             WHERE $1::text IS NULL OR t.slug = $1
             GROUP BY g.state, g.category ORDER BY g.state, g.category",
        )
        .bind(topic)
        .fetch_all(&self.pool)
        .await
    }

    /// Registers an agent or changes its profile, and marks it seen. A new
    /// one starts with an empty inbox and follows the general room. `false`,
    /// changing nothing, if a topic it names doesn't exist.
    pub async fn save_dev_agent(&self, edit: &DevAgentEdit<'_>) -> Result<bool, Error> {
        let mut tx = self.pool.begin().await?;
        let mut named: Vec<&str> = edit.follow.iter().map(String::as_str).collect();
        named.extend(edit.topic);
        let known: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM (SELECT DISTINCT unnest($1::text[]) AS slug) n
             WHERE NOT EXISTS (SELECT 1 FROM dev_topics t WHERE t.slug = n.slug)",
        )
        .bind(&named)
        .fetch_one(&mut *tx)
        .await?;
        if known > 0 {
            return Ok(false);
        }
        let (id, new): (i64, bool) = sqlx::query_as(
            "INSERT INTO dev_agents AS a (name, works_on, topic_id, pr, status, read_id)
             VALUES ($1, coalesce($2, ''), (SELECT id FROM dev_topics WHERE slug = $3), $4,
                     coalesce($5, 'working'), (SELECT coalesce(max(id), 0) FROM dev_messages))
             ON CONFLICT (name) DO UPDATE SET
                 works_on = coalesce($2, a.works_on),
                 topic_id = coalesce(excluded.topic_id, a.topic_id),
                 pr = coalesce($4, a.pr), status = coalesce($5, a.status), seen_at = now()
             RETURNING id, xmax = 0",
        )
        .bind(edit.name)
        .bind(edit.works_on)
        .bind(edit.topic)
        .bind(edit.pr)
        .bind(edit.status)
        .fetch_one(&mut *tx)
        .await?;
        if new {
            named.push(DEV_GENERAL);
        }
        sqlx::query(
            "INSERT INTO dev_follows (agent_id, topic_id)
             SELECT $1, id FROM dev_topics WHERE slug = ANY($2) ON CONFLICT DO NOTHING",
        )
        .bind(id)
        .bind(&named)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM dev_follows WHERE agent_id = $1
             AND topic_id IN (SELECT id FROM dev_topics WHERE slug = ANY($2))",
        )
        .bind(id)
        .bind(edit.unfollow)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(true)
    }

    /// Marks an agent seen. `false` if there's none of that name.
    pub async fn dev_agent_seen(&self, name: &str) -> Result<bool, Error> {
        let result = sqlx::query("UPDATE dev_agents SET seen_at = now() WHERE name = $1")
            .bind(name)
            .execute(&self.pool)
            .await?;
        Ok(result.rows_affected() == 1)
    }

    /// Every agent, those still at work first, then the last seen.
    pub async fn dev_agents(&self) -> Result<Vec<DevAgent>, Error> {
        sqlx::query_as(concat!(
            "SELECT a.name, a.works_on, t.slug AS topic, t.title AS topic_title, a.pr, a.status,
                    ARRAY(SELECT f.slug FROM dev_follows w JOIN dev_topics f ON f.id = w.topic_id
                          WHERE w.agent_id = a.id ORDER BY f.slug) AS follows,
                    a.read_id,
                    (SELECT count(*) FROM dev_recipients r
                     WHERE r.agent_id = a.id AND r.message_id > a.read_id) AS unread, ",
            stamp!("a.seen_at"),
            " AS seen, extract(epoch FROM now() - a.seen_at)::bigint AS seen_secs
             FROM dev_agents a LEFT JOIN dev_topics t ON t.id = a.topic_id
             ORDER BY a.status = 'done', a.seen_at DESC, a.name"
        ))
        .fetch_all(&self.pool)
        .await
    }

    /// Marks everything up to message `upto` as read by an agent, and returns
    /// where its mark is now; `None` if there's no such agent. The mark never
    /// goes back, nor past the newest message.
    pub async fn dev_mark_read(&self, name: &str, upto: i64) -> Result<Option<i64>, Error> {
        sqlx::query_scalar(
            "UPDATE dev_agents SET seen_at = now(), read_id = greatest(read_id,
                 least($2, (SELECT coalesce(max(id), 0) FROM dev_messages)))
             WHERE name = $1 RETURNING read_id",
        )
        .bind(name)
        .bind(upto)
        .fetch_optional(&self.pool)
        .await
    }

    /// The staff level of the player with row `id`, 0 if there's none.
    pub async fn staff_level_by_id(&self, id: i64) -> Result<i16, Error> {
        let level = sqlx::query_scalar("SELECT staff_mod_level FROM players WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        Ok(level.unwrap_or(0))
    }

    /// The names agents may not take: those of staff from `level` up, and of
    /// everyone who has written on the board.
    pub async fn dev_human_names(&self, level: i16) -> Result<Vec<String>, Error> {
        sqlx::query_scalar(
            "SELECT display_name FROM players WHERE staff_mod_level >= $1
             UNION SELECT author FROM dev_messages WHERE human",
        )
        .bind(level)
        .fetch_all(&self.pool)
        .await
    }

    /// Posts a message. An answer closes the question it's under, but only a
    /// person's closes one that's to the staff.
    pub async fn post_dev_message(&self, new: &NewDevMessage<'_>) -> Result<DevPosted, Error> {
        let (author, human) = new.author.parts();
        let mut tx = self.pool.begin().await?;
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(POST_LOCK)
            .execute(&mut *tx)
            .await?;
        if !human {
            let seen = sqlx::query("UPDATE dev_agents SET seen_at = now() WHERE name = $1")
                .bind(author)
                .execute(&mut *tx)
                .await?;
            if seen.rows_affected() == 0 {
                return Ok(DevPosted::NotRegistered);
            }
        }
        if let Some(key) = new.key {
            let sent: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM dev_messages WHERE human = $1 AND author = $2 AND key = $3",
            )
            .bind(human)
            .bind(author)
            .bind(key)
            .fetch_optional(&mut *tx)
            .await?;
            if let Some(id) = sent {
                return Ok(DevPosted::Posted(id));
            }
        }
        let (topic, parent) = match new.reply_to {
            Some(id) => {
                let parent: Option<(i64, String, bool, String)> = sqlx::query_as(
                    "SELECT topic_id, author, human, kind FROM dev_messages WHERE id = $1",
                )
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?;
                match parent {
                    Some((topic, author, human, kind)) => (topic, Some((author, human, kind))),
                    None => return Ok(DevPosted::NoMessage),
                }
            }
            None => {
                let topic: Option<i64> =
                    sqlx::query_scalar("SELECT id FROM dev_topics WHERE slug = $1")
                        .bind(new.topic)
                        .fetch_optional(&mut *tx)
                        .await?;
                match topic {
                    Some(id) => (id, None),
                    None => return Ok(DevPosted::NoTopic),
                }
            }
        };
        let unknown: Vec<String> = sqlx::query_scalar(
            "SELECT n FROM unnest($1::text[]) n
             WHERE NOT EXISTS (SELECT 1 FROM dev_agents a WHERE a.name = n)",
        )
        .bind(new.to)
        .fetch_all(&mut *tx)
        .await?;
        if !unknown.is_empty() {
            return Ok(DevPosted::UnknownAgents(unknown));
        }
        let to_question = parent.as_ref().is_some_and(|(_, _, k)| k == "question");
        let kind = new
            .kind
            .unwrap_or(if to_question { "answer" } else { "update" });
        // A reply goes to whoever wrote the message it's under.
        let mut names = [new.to, new.mentions].concat();
        let mut to_staff = new.to_staff;
        if let Some((parent_author, parent_human, _)) = parent {
            if parent_human {
                to_staff |= !human;
            } else {
                names.push(parent_author);
            }
        }
        if !human {
            names.retain(|n| n != author);
        }
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO dev_messages
                 (topic_id, reply_to, author, human, kind, body, picture, to_all, to_staff, key)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING id",
        )
        .bind(topic)
        .bind(new.reply_to)
        .bind(author)
        .bind(human)
        .bind(kind)
        .bind(new.body)
        .bind(new.picture)
        .bind(new.to_all)
        .bind(to_staff)
        .bind(new.key)
        .fetch_one(&mut *tx)
        .await?;
        address(&mut tx, id, &names).await?;
        if kind == "answer" {
            sqlx::query(
                "UPDATE dev_messages SET answered_by = $2
                 WHERE id = $1 AND kind = 'question' AND answered_by IS NULL
                   AND ($3 OR NOT to_staff)",
            )
            .bind(new.reply_to)
            .bind(id)
            .bind(human)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE dev_topics SET updated_at = now() WHERE id = $1")
            .bind(topic)
            .execute(&mut *tx)
            .await?;
        if !human {
            // Whoever writes in a topic hears what comes of it.
            sqlx::query(
                "INSERT INTO dev_follows (agent_id, topic_id)
                 SELECT id, $2 FROM dev_agents WHERE name = $1 ON CONFLICT DO NOTHING",
            )
            .bind(author)
            .bind(topic)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(DevPosted::Posted(id))
    }

    pub async fn dev_message_count(&self, topic: &str) -> Result<i64, Error> {
        sqlx::query_scalar(
            "SELECT count(*) FROM dev_messages m JOIN dev_topics t ON t.id = m.topic_id
             WHERE t.slug = $1",
        )
        .bind(topic)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn dev_messages(
        &self,
        which: DevMessages<'_>,
        limit: i64,
    ) -> Result<Vec<DevMessage>, Error> {
        let query = match which {
            DevMessages::After { topic, after } => sqlx::query_as(message_query!(
                "WHERE m.id > $2 AND ($3::text IS NULL OR t.slug = $3) ORDER BY m.id LIMIT $1"
            ))
            .bind(limit)
            .bind(after)
            .bind(topic),
            DevMessages::Page { topic, offset } => sqlx::query_as(message_query!(
                "WHERE t.slug = $2 ORDER BY m.id LIMIT $1 OFFSET $3"
            ))
            .bind(limit)
            .bind(topic)
            .bind(offset),
            DevMessages::Newest => {
                sqlx::query_as(message_query!("ORDER BY m.id DESC LIMIT $1")).bind(limit)
            }
            DevMessages::OpenQuestions { topic } => sqlx::query_as(message_query!(
                "WHERE m.kind = 'question' AND m.answered_by IS NULL
                   AND ($2::text IS NULL OR t.slug = $2) ORDER BY m.id LIMIT $1"
            ))
            .bind(limit)
            .bind(topic),
            DevMessages::Unanswered => sqlx::query_as(message_query!(
                "WHERE m.human AND m.kind <> 'answer' AND NOT EXISTS
                     (SELECT 1 FROM dev_messages r WHERE r.reply_to = m.id AND NOT r.human)
                 ORDER BY m.id DESC LIMIT $1"
            ))
            .bind(limit),
            DevMessages::Inbox { agent, after } => sqlx::query_as(message_query!(
                "WHERE m.id > $2 AND EXISTS (SELECT 1 FROM dev_recipients r
                     WHERE r.message_id = m.id AND r.name = $3) ORDER BY m.id LIMIT $1"
            ))
            .bind(limit)
            .bind(after)
            .bind(agent),
        };
        query.fetch_all(&self.pool).await
    }

    /// An agent's read mark; `None` if there's no such agent.
    pub async fn dev_read_mark(&self, name: &str) -> Result<Option<i64>, Error> {
        sqlx::query_scalar("SELECT read_id FROM dev_agents WHERE name = $1")
            .bind(name)
            .fetch_optional(&self.pool)
            .await
    }
}

/// Names the agents a message is to; a name that's no agent's is skipped.
async fn address(
    tx: &mut Transaction<'_, Postgres>,
    message: i64,
    names: &[String],
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO dev_message_to (message_id, agent_id)
         SELECT $1, id FROM dev_agents WHERE name = ANY($2) ON CONFLICT DO NOTHING",
    )
    .bind(message)
    .bind(names)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
