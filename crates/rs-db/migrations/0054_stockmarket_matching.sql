-- Grand Exchange matching (rev 647).
--
-- The book is still stockmarket_slots, which every world shares. Until now a
-- world wrote a player's rows whole with each save. Now offers trade with
-- other players' offers, maybe on the other world, so a world sends the
-- player's own steps instead (place, abort, collect: rs-db stockbook.rs), and
-- the database applies them and matches new offers in the save's transaction.
--
-- stockmarket_players.op_seq: the number of the last step applied, so a save
-- sent twice (its answer lost) is applied once.
-- stockmarket_players.rev and stockmarket_slots.rev: when the player's own
-- steps, and anyone's trade, last changed them (stockmarket_rev). A world
-- keeps the newest copy of a player's slots it is told about.
-- stockmarket_seq: the order offers were placed in, for first come, first
-- served. Offers placed before this migration have their world's clock in
-- milliseconds as seq; the sequence starts above any of those.
ALTER TABLE stockmarket_slots ADD COLUMN rev BIGINT NOT NULL DEFAULT 0;

-- An offer a world saved while it still showed "Submitting offer..." is in
-- the book.
UPDATE stockmarket_slots SET state = (state & 8) | 2 WHERE state & 7 = 1;

CREATE INDEX stockmarket_slots_book ON stockmarket_slots (obj, state, seq);

CREATE TABLE stockmarket_players (
    player_id BIGINT PRIMARY KEY REFERENCES players (id) ON DELETE CASCADE,
    op_seq    BIGINT NOT NULL DEFAULT 0,
    rev       BIGINT NOT NULL DEFAULT 0
);

CREATE SEQUENCE stockmarket_seq START WITH 10000000000000;
CREATE SEQUENCE stockmarket_rev;
