//! 2011's email registration: an account's contact address and its status,
//! the values the 647 lobby shows (proc clientscript_2999) and the bank counts on
//! (`varclient_1324 > 2`, proc clientscript_3287).

use crate::{Db, Error};

/// The email statuses, as the 647 client numbers them.
pub mod status {
    /// "Unregistered".
    pub const UNREGISTERED: i16 = 0;
    /// "Pending Parental Confirmation": an under-13 account's address. Not
    /// used here (Majula doesn't ask ages).
    pub const PENDING_PARENTAL: i16 = 1;
    /// "Pending Confirmation": an address waits for the code sent to it.
    pub const PENDING: i16 = 2;
    /// "Registered".
    pub const REGISTERED: i16 = 3;
    /// "No longer registered".
    pub const NO_LONGER_REGISTERED: i16 = 4;
}

/// An account's email registration, as the pages need it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct EmailRegistration {
    pub status: i16,
    /// The registered address.
    pub email: Option<String>,
    /// An address waiting for its code.
    pub pending: Option<String>,
    /// That code, hashed as passwords are, while it lasts.
    pub code_hash: Option<String>,
    /// Seconds since the last code was sent, if one was.
    pub sent_secs_ago: Option<i64>,
}

/// A code waiting for an address, as `submit_code.ws` checks it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct PendingCode {
    pub player_id: i64,
    pub display_name: String,
    pub code_hash: String,
}

/// When a code sent now runs out: as Unix seconds, and as the email says it.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct CodeExpiry {
    pub until: i64,
    pub says: String,
}

impl Db {
    /// When a code sent now, good for `hours`, runs out.
    pub async fn email_code_expiry(&self, hours: i32) -> Result<CodeExpiry, Error> {
        sqlx::query_as(
            "SELECT extract(epoch FROM t)::bigint AS until,
                    to_char(t AT TIME ZONE 'UTC', 'FMDD FMMonth YYYY \"at\" HH24:MI \"UTC\"') AS says
             FROM (SELECT now() + make_interval(hours => $1) AS t) AS expiry",
        )
        .bind(hours)
        .fetch_one(&self.pool)
        .await
    }

    /// The codes still waiting for `address` (as typed, any case), newest
    /// first, at most `limit`. Before November 2010 one address could be on
    /// several accounts.
    pub async fn pending_email_codes(
        &self,
        address: &str,
        limit: i64,
    ) -> Result<Vec<PendingCode>, Error> {
        sqlx::query_as(
            "SELECT d.player_id, p.display_name, d.email_code_hash AS code_hash
             FROM account_details d JOIN players p ON p.id = d.player_id
             WHERE lower(d.email_pending) = lower($1) AND d.email_code_until > now()
               AND d.email_code_hash IS NOT NULL
             ORDER BY d.email_code_sent DESC LIMIT $2",
        )
        .bind(address)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
    }

    /// Player `player_id`'s email registration, if there's such a player.
    pub async fn email_registration(
        &self,
        player_id: i64,
    ) -> Result<Option<EmailRegistration>, Error> {
        sqlx::query_as(
            "SELECT email_status AS status, email, email_pending AS pending,
                    CASE WHEN email_code_until > now() THEN email_code_hash END AS code_hash,
                    extract(epoch FROM now() - email_code_sent)::bigint AS sent_secs_ago
             FROM account_details WHERE player_id = $1",
        )
        .bind(player_id)
        .fetch_optional(&self.pool)
        .await
    }

    /// Notes `address` as waiting for the code hashed as `code_hash`, good
    /// until `until` ([`CodeExpiry::until`]), and that the code was sent now. An unregistered account
    /// (or one no longer registered) becomes Pending Confirmation; a
    /// registered one stays Registered, with its address, until the code is
    /// entered. Any earlier code stops working. `false` if no such player.
    pub async fn begin_email_registration(
        &self,
        player_id: i64,
        address: &str,
        code_hash: &str,
        until: i64,
    ) -> Result<bool, Error> {
        let result = sqlx::query(
            "UPDATE account_details
             SET email_pending = $2, email_code_hash = $3,
                 email_code_until = to_timestamp($4),
                 email_code_sent = now(),
                 email_status = CASE WHEN email_status = $5 THEN $5 ELSE $6 END
             WHERE player_id = $1",
        )
        .bind(player_id)
        .bind(address)
        .bind(code_hash)
        .bind(until)
        .bind(status::REGISTERED)
        .bind(status::PENDING)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() == 1)
    }

    /// Registers the pending address, if the code that was checked is still
    /// the one waiting (hashed as `code_hash`) and hasn't run out. Returns
    /// the address registered, or `None` if not.
    pub async fn confirm_email(
        &self,
        player_id: i64,
        code_hash: &str,
    ) -> Result<Option<String>, Error> {
        sqlx::query_scalar(
            "UPDATE account_details
             SET email = email_pending, email_pending = NULL, email_code_hash = NULL,
                 email_code_until = NULL, email_status = $3
             WHERE player_id = $1 AND email_code_hash = $2 AND email_code_until > now()
               AND email_pending IS NOT NULL
             RETURNING email",
        )
        .bind(player_id)
        .bind(code_hash)
        .bind(status::REGISTERED)
        .fetch_optional(&self.pool)
        .await
    }
}
