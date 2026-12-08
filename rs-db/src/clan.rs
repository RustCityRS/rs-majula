//! Clans (rev 647): the update of 12 April 2011 let players found a clan at the
//! Clan Camp, recruit clanmates and rank them. A clan is a row with its
//! members, the ban list of its chat channel, and the settings the client keeps
//! in its varclansetting table.

use crate::{Db, Error};

/// The rank of a clan's owner: its highest, on the client's scale (cache enum
/// 3714: Guest -1, Recruit 0, Corporal 1, Sergeant 2, Lieutenant 3, Captain 4,
/// General 5, Admin 100, Deputy Owner 125, Owner 126).
pub const RANK_OWNER: i16 = 126;

/// The value of one of a clan's settings, as the client's varclansetting
/// table holds it (`Class169.method1134`: tag 0 int, 1 long, 2 string).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClanVar {
    Int(i32),
    Long(i64),
    Text(String),
}

/// One clanmate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanMember {
    pub name_hash: u64,
    pub display_name: String,
    pub rank: i16,
    pub recruiter: bool,
    pub rcw_leader: bool,
    pub job: String,
}

/// A clan as the client's clan settings show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanRecord {
    pub id: i64,
    pub name: String,
    pub allow_guests: bool,
    pub rank_talk: i16,
    pub rank_kick: i16,
    /// In the order the client lists them: by when they joined.
    pub members: Vec<ClanMember>,
    /// Display names on the channel's ban list.
    pub banned: Vec<String>,
    /// The settings by their varclansetting key, ascending.
    pub vars: Vec<(i32, ClanVar)>,
}

/// What founding a clan came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClanFounded {
    Founded(i64),
    /// Another clan has the name, whatever its case.
    NameTaken,
    /// The founder belongs to a clan already.
    AlreadyInClan,
    /// No such player.
    Unregistered,
}

#[derive(sqlx::FromRow)]
struct ClanRow {
    id: i64,
    name: String,
    allow_guests: bool,
    rank_talk: i16,
    rank_kick: i16,
}

#[derive(sqlx::FromRow)]
struct MemberRow {
    name_hash: i64,
    display_name: String,
    rank: i16,
    recruiter: bool,
    rcw_leader: bool,
    job: String,
}

#[derive(sqlx::FromRow)]
struct VarRow {
    key: i32,
    kind: i16,
    int_value: Option<i64>,
    text_value: Option<String>,
}

impl Db {
    /// The clan the player (by base-37 name) belongs to, with its members,
    /// bans and settings. `None` if they are in none.
    pub async fn clan_of(&self, name_hash: u64) -> Result<Option<ClanRecord>, Error> {
        let row: Option<ClanRow> = sqlx::query_as(
            "SELECT c.id, c.name, c.allow_guests, c.rank_talk, c.rank_kick
             FROM clans c
             JOIN clan_members m ON m.clan_id = c.id
             JOIN players p ON p.id = m.player_id
             WHERE p.name_hash = $1",
        )
        .bind(name_hash as i64)
        .fetch_optional(&self.pool)
        .await?;
        match row {
            Some(row) => self.clan_record(row).await.map(Some),
            None => Ok(None),
        }
    }

    async fn clan_record(&self, row: ClanRow) -> Result<ClanRecord, Error> {
        let members: Vec<MemberRow> = sqlx::query_as(
            "SELECT p.name_hash, p.display_name, m.rank, m.recruiter, m.rcw_leader, m.job
             FROM clan_members m JOIN players p ON p.id = m.player_id
             WHERE m.clan_id = $1
             ORDER BY m.joined_at, m.player_id",
        )
        .bind(row.id)
        .fetch_all(&self.pool)
        .await?;
        let banned: Vec<(String,)> = sqlx::query_as(
            "SELECT p.display_name
             FROM clan_bans b JOIN players p ON p.id = b.player_id
             WHERE b.clan_id = $1
             ORDER BY b.banned_at, b.player_id",
        )
        .bind(row.id)
        .fetch_all(&self.pool)
        .await?;
        let vars: Vec<VarRow> = sqlx::query_as(
            "SELECT key, kind, int_value, text_value FROM clan_vars
             WHERE clan_id = $1 ORDER BY key",
        )
        .bind(row.id)
        .fetch_all(&self.pool)
        .await?;
        Ok(ClanRecord {
            id: row.id,
            name: row.name,
            allow_guests: row.allow_guests,
            rank_talk: row.rank_talk,
            rank_kick: row.rank_kick,
            members: members
                .into_iter()
                .map(|m| ClanMember {
                    name_hash: m.name_hash as u64,
                    display_name: m.display_name,
                    rank: m.rank,
                    recruiter: m.recruiter,
                    rcw_leader: m.rcw_leader,
                    job: m.job,
                })
                .collect(),
            banned: banned.into_iter().map(|(name,)| name).collect(),
            vars: vars
                .into_iter()
                .filter_map(|v| {
                    let value = match v.kind {
                        0 => ClanVar::Int(v.int_value? as i32),
                        1 => ClanVar::Long(v.int_value?),
                        2 => ClanVar::Text(v.text_value?),
                        _ => return None,
                    };
                    Some((v.key, value))
                })
                .collect(),
        })
    }

    /// Founds a clan called `name` with the player as its owner.
    pub async fn found_clan(&self, owner_hash: u64, name: &str) -> Result<ClanFounded, Error> {
        let mut tx = self.pool.begin().await?;
        let owner: Option<(i64,)> = sqlx::query_as("SELECT id FROM players WHERE name_hash = $1")
            .bind(owner_hash as i64)
            .fetch_optional(&mut *tx)
            .await?;
        let Some((owner,)) = owner else {
            return Ok(ClanFounded::Unregistered);
        };
        let member: Option<(i64,)> =
            sqlx::query_as("SELECT clan_id FROM clan_members WHERE player_id = $1")
                .bind(owner)
                .fetch_optional(&mut *tx)
                .await?;
        if member.is_some() {
            return Ok(ClanFounded::AlreadyInClan);
        }
        let clan: Option<(i64,)> = sqlx::query_as(
            "INSERT INTO clans (name, name_key) VALUES ($1, lower($1))
             ON CONFLICT (name_key) DO NOTHING RETURNING id",
        )
        .bind(name)
        .fetch_optional(&mut *tx)
        .await?;
        let Some((clan,)) = clan else {
            return Ok(ClanFounded::NameTaken);
        };
        sqlx::query("INSERT INTO clan_members (player_id, clan_id, rank) VALUES ($1, $2, $3)")
            .bind(owner)
            .bind(clan)
            .bind(RANK_OWNER)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(ClanFounded::Founded(clan))
    }

    /// Adds the player to the clan at `rank`. `false` if they belong to a
    /// clan already or are not registered.
    pub async fn add_clan_member(
        &self,
        clan_id: i64,
        name_hash: u64,
        rank: i16,
    ) -> Result<bool, Error> {
        let added = sqlx::query(
            "INSERT INTO clan_members (player_id, clan_id, rank)
             SELECT id, $2, $3 FROM players WHERE name_hash = $1
             ON CONFLICT (player_id) DO NOTHING",
        )
        .bind(name_hash as i64)
        .bind(clan_id)
        .bind(rank)
        .execute(&self.pool)
        .await?;
        Ok(added.rows_affected() == 1)
    }

    /// Sets one of the clan's settings.
    pub async fn set_clan_var(&self, clan_id: i64, key: i32, value: &ClanVar) -> Result<(), Error> {
        let (kind, int_value, text_value) = match value {
            ClanVar::Int(v) => (0i16, Some(i64::from(*v)), None),
            ClanVar::Long(v) => (1, Some(*v), None),
            ClanVar::Text(v) => (2, None, Some(v.as_str())),
        };
        sqlx::query(
            "INSERT INTO clan_vars (clan_id, key, kind, int_value, text_value)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (clan_id, key) DO UPDATE
             SET kind = $3, int_value = $4, text_value = $5",
        )
        .bind(clan_id)
        .bind(key)
        .bind(kind)
        .bind(int_value)
        .bind(text_value)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
