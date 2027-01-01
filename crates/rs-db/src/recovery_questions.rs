//! 2011's recovery questions: the questions a player sets on the website
//! (`m=recovery_questions/add_recoveries.ws`) and cancels there
//! (`cancel_recoveries.ws`), and the state the 647 lobby's Player Info tab
//! shows for them (proc clientscript_2999): "Not Set", "Set" with the date they were
//! set, or "Changed" with the date new questions take effect.

use crate::{Db, Error};

/// How many questions a set has: the "5 security questions" of Jagex's own
/// description of the system (wiki "Update:New password recovery system",
/// revid 597110). No capture of the 2011 form itself exists to confirm it.
pub const QUESTIONS: usize = 5;

/// How long new questions wait before they replace ones already set: "you can
/// cancel the pending recovery questions within 14 days" (Account Management,
/// Wayback 20110513125007).
pub const PENDING_DAYS: i32 = 14;

/// Where a player's recovery questions stand, as the pages say it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryQuestionsState {
    /// The date the questions in force took effect, if any are set.
    pub set_on: Option<String>,
    /// The date new questions take effect, while they wait.
    pub pending_on: Option<String>,
}

/// What setting questions did.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct RecoveryQuestionsSet {
    /// Whether they wait to replace questions already set. Questions set for
    /// the first time are in force at once.
    pub pending: bool,
    /// The date they take effect (today if at once).
    pub active_on: String,
}

impl Db {
    /// Player `player_id`'s recovery questions' state. Nothing set is "not
    /// set", as every account starts.
    pub async fn recovery_questions_state(
        &self,
        player_id: i64,
    ) -> Result<RecoveryQuestionsState, Error> {
        let (set_on, pending_on): (Option<String>, Option<String>) = sqlx::query_as(
            "SELECT
                 to_char(max(active_at) FILTER (WHERE active_at <= now()) AT TIME ZONE 'UTC',
                         'FMDD FMMonth YYYY'),
                 to_char(max(active_at) FILTER (WHERE active_at > now()) AT TIME ZONE 'UTC',
                         'FMDD FMMonth YYYY')
             FROM recovery_question_sets WHERE player_id = $1",
        )
        .bind(player_id)
        .fetch_one(&self.pool)
        .await?;
        Ok(RecoveryQuestionsState { set_on, pending_on })
    }

    /// Sets player `player_id`'s recovery questions to `questions`, with each
    /// answer's hash in `answer_hashes`. Questions set for the first time are
    /// in force at once; questions that replace set ones wait
    /// [`PENDING_DAYS`] days, the old ones staying in force, and replace any
    /// that were already waiting. `None` if there's no such player.
    pub async fn set_recovery_questions(
        &self,
        player_id: i64,
        questions: &[String],
        answer_hashes: &[String],
    ) -> Result<Option<RecoveryQuestionsSet>, Error> {
        let mut tx = self.pool.begin().await?;
        // One change at a time for a player.
        let locked: Option<i64> =
            sqlx::query_scalar("SELECT id FROM players WHERE id = $1 FOR UPDATE")
                .bind(player_id)
                .fetch_optional(&mut *tx)
                .await?;
        if locked.is_none() {
            return Ok(None);
        }
        let in_force: Option<i64> = sqlx::query_scalar(
            "SELECT id FROM recovery_question_sets
             WHERE player_id = $1 AND active_at <= now()
             ORDER BY active_at DESC, id DESC LIMIT 1",
        )
        .bind(player_id)
        .fetch_optional(&mut *tx)
        .await?;
        // Everything but the set in force goes: what was waiting is replaced,
        // and older sets are over. The set in force stays until the new one
        // takes over.
        sqlx::query(
            "DELETE FROM recovery_question_sets
             WHERE player_id = $1 AND id IS DISTINCT FROM $2",
        )
        .bind(player_id)
        .bind(in_force)
        .execute(&mut *tx)
        .await?;
        let set = sqlx::query_as(
            "INSERT INTO recovery_question_sets (player_id, questions, answer_hashes, active_at)
             VALUES ($1, $2, $3, now() + CASE WHEN $4::bool THEN make_interval(days => $5) ELSE interval '0' END)
             RETURNING $4::bool AS pending,
                       to_char(active_at AT TIME ZONE 'UTC', 'FMDD FMMonth YYYY') AS active_on",
        )
        .bind(player_id)
        .bind(questions)
        .bind(answer_hashes)
        .bind(in_force.is_some())
        .bind(PENDING_DAYS)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(Some(set))
    }

    /// Cancels the questions waiting to take effect, if any; the ones in
    /// force stay. Returns whether any were waiting.
    pub async fn cancel_recovery_questions(&self, player_id: i64) -> Result<bool, Error> {
        let result = sqlx::query(
            "DELETE FROM recovery_question_sets WHERE player_id = $1 AND active_at > now()",
        )
        .bind(player_id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}
