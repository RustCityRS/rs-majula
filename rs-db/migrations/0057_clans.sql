-- Clans (rev 647): founded at the Clan Camp since the update of 12 April 2011.
-- A player is in at most one clan ("the limitation of one officially registered
-- clan per player", 2011 wiki, Clan Camp rev 525622).
CREATE TABLE clans (
    id           BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name         TEXT        NOT NULL,
    -- The name in lower case: no two clans share one.
    name_key     TEXT        NOT NULL UNIQUE,
    -- "Who can enter chat?": whether guests may join the channel.
    allow_guests BOOLEAN     NOT NULL DEFAULT false,
    -- "Who can talk on chat?" and "Who can kick from chat?": the lowest rank
    -- (-1 is a guest). Every setting starts at Recruit+ (Clan Chat rev 525625).
    rank_talk    SMALLINT    NOT NULL DEFAULT 0,
    rank_kick    SMALLINT    NOT NULL DEFAULT 0,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    -- When its owner last changed its name: once every 28 days (Scribe rev 552581).
    renamed_at   TIMESTAMPTZ
);

CREATE TABLE clan_members (
    player_id  BIGINT      PRIMARY KEY REFERENCES players (id) ON DELETE CASCADE,
    clan_id    BIGINT      NOT NULL REFERENCES clans (id) ON DELETE CASCADE,
    -- 0 Recruit .. 5 General, 100 Admin, 125 Deputy Owner, 126 Owner (cache
    -- enum 3714).
    rank       SMALLINT    NOT NULL DEFAULT 0,
    recruiter  BOOLEAN     NOT NULL DEFAULT false,
    rcw_leader BOOLEAN     NOT NULL DEFAULT false,
    job        TEXT        NOT NULL DEFAULT '',
    joined_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX clan_members_clan ON clan_members (clan_id);

-- The clan's settings the client keeps in its varclansetting table (cache
-- config varclansetting): its motto, motif, colours, time and keywords. A row
-- holds one base variable, whose bits scripts pack and unpack.
CREATE TABLE clan_vars (
    clan_id    BIGINT   NOT NULL REFERENCES clans (id) ON DELETE CASCADE,
    key        INTEGER  NOT NULL,
    -- 0 int, 1 long, 2 string: the client's three value types.
    kind       SMALLINT NOT NULL,
    int_value  BIGINT,
    text_value TEXT,
    PRIMARY KEY (clan_id, key)
);

-- The clan chat's ban list, which the client lists beside the guests ("a
-- capacity of 100 players", Clan Chat rev 525625).
CREATE TABLE clan_bans (
    clan_id   BIGINT      NOT NULL REFERENCES clans (id) ON DELETE CASCADE,
    player_id BIGINT      NOT NULL REFERENCES players (id) ON DELETE CASCADE,
    banned_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (clan_id, player_id)
);
