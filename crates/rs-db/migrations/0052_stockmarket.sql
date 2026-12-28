-- Grand Exchange (rev 647): each player's six offer slots and the two-item
-- collection box beside each.
--
-- This table is the one book every world shares, as 2011's one Grand
-- Exchange served every world. A world reads a player's rows with their
-- save when they log in, and writes them with their save, in the same
-- transaction and under the same claim on the player's session
-- (players.online_node), so only the world that holds a player writes their
-- rows. A slot with no offer and nothing to collect has no row.
--
-- state is the client's offer state byte (StockMarketOffer.flags): the
-- status in bits 0-2 (1 submitting, 2 in progress, 5 finished) and 8 for a
-- sell offer. seq orders offers by when they were placed, for the GE's
-- first-come, first-served matching.
CREATE TABLE stockmarket_slots (
    player_id       BIGINT   NOT NULL REFERENCES players (id) ON DELETE CASCADE,
    slot            SMALLINT NOT NULL CHECK (slot BETWEEN 0 AND 5),
    state           SMALLINT NOT NULL,
    obj             INT      NOT NULL,
    price           INT      NOT NULL,
    count           INT      NOT NULL,
    completed_count INT      NOT NULL,
    completed_gold  INT      NOT NULL,
    seq             BIGINT   NOT NULL,
    collect_objs    INT[]    NOT NULL,
    collect_counts  INT[]    NOT NULL,
    PRIMARY KEY (player_id, slot)
);
