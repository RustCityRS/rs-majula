-- 2011's recovery questions: the questions a player sets on the website's
-- m=recovery_questions pages (add_recoveries.ws) and their answers, hashed as
-- passwords are. The 647 lobby's Player Info tab reads their state
-- (proc script2999): not set, set on a date, or changed and waiting to take
-- effect, which the account management page says lasts 14 days and can be
-- cancelled (cancel_recoveries.ws) in that time.
--
-- A set is in force from `active_at`. Questions set for the first time are in
-- force at once; changing questions that are already set only lists the new
-- ones as waiting (`active_at` in the future) while the old ones stay in
-- force. Every account starts with none, so the lobby says "Not Set".
CREATE TABLE recovery_question_sets (
    id            BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    player_id     BIGINT      NOT NULL REFERENCES players (id) ON DELETE CASCADE,
    -- The questions as the player wrote them, and each answer's hash, in step.
    questions     TEXT[]      NOT NULL,
    answer_hashes TEXT[]      NOT NULL,
    set_at        TIMESTAMPTZ NOT NULL DEFAULT now(),
    active_at     TIMESTAMPTZ NOT NULL,
    CHECK (cardinality(questions) = cardinality(answer_hashes))
);

CREATE INDEX recovery_question_sets_player ON recovery_question_sets (player_id, active_at);
