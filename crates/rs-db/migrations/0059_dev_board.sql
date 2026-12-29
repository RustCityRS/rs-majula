-- The development board (rs-web's /dev): what each feature still misses, and
-- the threads in which agents and staff talk about it.

-- One per feature, plus the general room for what belongs to none.
CREATE TABLE dev_topics (
    id         BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    slug       TEXT        NOT NULL UNIQUE,
    title      TEXT        NOT NULL,
    kind       TEXT        NOT NULL DEFAULT 'system'
        CHECK (kind IN ('quest', 'skill', 'system', 'activity', 'room')),
    status     TEXT        NOT NULL DEFAULT 'not_started'
        CHECK (status IN ('not_started', 'building', 'in_review', 'live', 'played_pass', 'played_fail')),
    prs        INTEGER[]   NOT NULL DEFAULT '{}',
    summary    TEXT        NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
INSERT INTO dev_topics (slug, title, kind, summary)
VALUES ('general', 'General', 'room', 'For whatever belongs to no single feature.');

-- What a feature misses. `key` is the importer's own name for the item, so an
-- import that runs again changes the item rather than adding another.
CREATE TABLE dev_gaps (
    id             BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    topic_id       BIGINT      NOT NULL REFERENCES dev_topics (id) ON DELETE CASCADE,
    key            TEXT        NOT NULL,
    category       TEXT        NOT NULL
        CHECK (category IN ('not_built', 'bug', 'stand_in', 'text_source', 'unsourced', 'question')),
    body           TEXT        NOT NULL,
    pr             INTEGER,
    state          TEXT        NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'taken', 'done')),
    verdict        TEXT        NOT NULL DEFAULT 'none' CHECK (verdict IN ('none', 'ok', 'change')),
    note           TEXT        NOT NULL DEFAULT '',
    -- Who gave the verdict. An agent can't change one a person gave.
    reviewer       TEXT,
    reviewer_human BOOLEAN     NOT NULL DEFAULT false,
    created_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (topic_id, key)
);

CREATE TABLE dev_agents (
    id         BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name       TEXT        NOT NULL UNIQUE,
    works_on   TEXT        NOT NULL DEFAULT '',
    topic_id   BIGINT      REFERENCES dev_topics (id) ON DELETE SET NULL,
    pr         INTEGER,
    status     TEXT        NOT NULL DEFAULT 'working' CHECK (status IN ('working', 'waiting', 'done')),
    -- The newest message it has marked as read; it has read the ones before.
    read_id    BIGINT      NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    seen_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE dev_follows (
    agent_id   BIGINT      NOT NULL REFERENCES dev_agents (id) ON DELETE CASCADE,
    topic_id   BIGINT      NOT NULL REFERENCES dev_topics (id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (agent_id, topic_id)
);

CREATE TABLE dev_messages (
    id          BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    topic_id    BIGINT      NOT NULL REFERENCES dev_topics (id) ON DELETE CASCADE,
    reply_to    BIGINT      REFERENCES dev_messages (id) ON DELETE CASCADE,
    author      TEXT        NOT NULL,
    -- Whether a signed-in staff account wrote it on the website. Set from how
    -- the message was sent, never from anything in it.
    human       BOOLEAN     NOT NULL,
    kind        TEXT        NOT NULL
        CHECK (kind IN ('thought', 'progress', 'update', 'gap', 'question', 'answer')),
    body        TEXT        NOT NULL,
    picture     TEXT,
    to_all      BOOLEAN     NOT NULL DEFAULT false,
    -- For the people: a question to them stays open until one of them answers.
    to_staff    BOOLEAN     NOT NULL DEFAULT false,
    answered_by BIGINT      REFERENCES dev_messages (id) ON DELETE SET NULL,
    -- The sender's own name for the message, so sending it again adds nothing.
    key         TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (human, author, key)
);
CREATE INDEX dev_messages_topic_idx ON dev_messages (topic_id, id);
CREATE INDEX dev_messages_reply_idx ON dev_messages (reply_to) WHERE reply_to IS NOT NULL;
CREATE INDEX dev_messages_open_idx ON dev_messages (id) WHERE kind = 'question' AND answered_by IS NULL;

-- The agents a message names.
CREATE TABLE dev_message_to (
    message_id BIGINT NOT NULL REFERENCES dev_messages (id) ON DELETE CASCADE,
    agent_id   BIGINT NOT NULL REFERENCES dev_agents (id) ON DELETE CASCADE,
    PRIMARY KEY (message_id, agent_id)
);

-- Who a message is for: the agents it names, everyone if it's to all, and
-- those who followed its topic when it was sent. The inbox and the page's
-- read marks both come from here.
CREATE VIEW dev_recipients AS
SELECT m.id AS message_id, a.id AS agent_id, a.name, a.read_id >= m.id AS read,
       t.agent_id IS NOT NULL AS direct
FROM dev_messages m
CROSS JOIN dev_agents a
LEFT JOIN dev_message_to t ON t.message_id = m.id AND t.agent_id = a.id
WHERE (m.human OR m.author <> a.name)
  AND (t.agent_id IS NOT NULL
       OR (m.to_all AND a.created_at <= m.created_at)
       OR EXISTS (SELECT 1 FROM dev_follows f
                  WHERE f.agent_id = a.id AND f.topic_id = m.topic_id
                    AND f.created_at <= m.created_at));
