//! Clans (rev 647): the update of 12 April 2011 let players found a clan at the
//! Clan Camp, recruit clanmates and rank them. A clan is a row with its
//! members, the ban list of its chat channel, and the settings the client keeps
//! in its varclansetting table.

use crate::{Db, Error};

/// The rank of a clan's owner: its highest, on the client's scale (cache enum
/// 3714: Guest -1, Recruit 0, Corporal 1, Sergeant 2, Lieutenant 3, Captain 4,
/// General 5, Admin 100, Deputy Owner 125, Owner 126).
pub const RANK_OWNER: i16 = 126;

/// "Admin": the lowest rank that may change the clan's settings and its
/// clanmates (Clan Settings, 2011 wiki rev 525637: "Players who are ranked
/// admin or above"; the Clan Settings clientscripts hide the controls below
/// it: `clientscript_4292` tests the viewer's rank `>= 100`).
pub const RANK_ADMIN: i16 = 100;

/// "Deputy Owner": takes over the clan when its owner leaves.
pub const RANK_DEPUTY_OWNER: i16 = 125;

/// The ranks the Clan Settings rank drop-down offers (cache enum 3714 as
/// `aif_dropdownbox_setup` lists it for 0..=125: Recruit to General, Admin
/// and Deputy Owner; Guest and Owner are never assigned).
pub const ASSIGNABLE_RANKS: [i16; 8] = [0, 1, 2, 3, 4, 5, RANK_ADMIN, RANK_DEPUTY_OWNER];

/// "Players can add up to 500 players to their clan" (Clan Camp, 2011 wiki
/// rev 525622).
pub const MAX_CLAN_MEMBERS: usize = 500;

/// The varclansetting keys the Clan Settings tab changes (cache config
/// varclansetting: 0 `clan_time_offset_varclan`, 3
/// `clan_general_settings_varclan`).
const KEY_TIME_OFFSET: i32 = 0;
const KEY_GENERAL: i32 = 3;

/// The bits of `clan_general_settings_varclan` the tab changes: recruiting
/// is bit 0 (`clan_is_recruiting_varclan`), the clan time rather than the
/// game time bit 1 (`clan_events_time_varclan`), the home world bits 2 to 9
/// (`clan_homeworld_varclan`).
const GENERAL_RECRUITING: i64 = 1;
const GENERAL_CLAN_TIME: i64 = 1 << 1;
const GENERAL_HOMEWORLD_SHIFT: u32 = 2;
const GENERAL_HOMEWORLD_MASK: i64 = 0xff << GENERAL_HOMEWORLD_SHIFT;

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

/// What a member may change about another, from the Clanmates tab of Clan
/// Settings: the actor must be an admin or above, and either outrank the
/// clanmate or be the owner (the controls the `clansettings_clanmate_details_
/// refresh` clientscript leaves enabled: `viewer >= 100` and `viewer > rank |
/// viewer = 126`).
pub fn may_edit_clanmate(actor: i16, target: i16) -> bool {
    actor >= RANK_ADMIN && (actor == RANK_OWNER || actor > target)
}

/// Whether a member may invite: "a player must have the 'recruiter' title in
/// the clan's settings. All clan members ranked admin or above will have this
/// title by default" (Clan Chat, 2011 wiki rev 525625).
pub fn may_recruit(rank: i16, recruiter: bool) -> bool {
    recruiter || rank >= RANK_ADMIN
}

/// A setting of the clan on the Clan Settings tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClanSetting {
    /// "Who can talk on chat?": -1 (anyone) to 126 (the owner).
    RankTalk(i16),
    /// "Who can kick from chat?": Recruit+ (0) to the owner.
    RankKick(i16),
    /// "Who can enter chat?": anyone, or Recruit+.
    AllowGuests(bool),
    /// "Time zone:": the clan's offset in minutes from UTC.
    TimeOffset(i32),
    /// "Clan recruiting?"
    Recruiting(bool),
    /// "Clan time:" rather than "Game time:".
    ClanTime(bool),
    /// "World:" (0 is not set).
    HomeWorld(u8),
}

/// A change a clan member asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClanEdit {
    /// Save, on the Clanmates tab: the clanmate's rank, job, recruiter and
    /// Rated Clan Wars leader boxes.
    Member {
        target: u64,
        rank: i16,
        job: String,
        recruiter: bool,
        rcw_leader: bool,
    },
    /// Kick, on the Clanmates tab: takes the clanmate out of the clan.
    Remove {
        target: u64,
    },
    /// Leave Clan, on the Clan Chat tab.
    Leave,
    Setting(ClanSetting),
}

/// What a [`ClanEdit`] (or an accepted invitation) came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClanEdited {
    pub applied: bool,
    /// The clan the change was to, as it is now (the player may have left
    /// it); `None` if they were in none.
    pub clan: Option<ClanRecord>,
    /// Those who are no longer in the clan, by name hash.
    pub departed: Vec<u64>,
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

    /// The clan with the id, with its members, bans and settings.
    pub async fn clan_by_id(&self, id: i64) -> Result<Option<ClanRecord>, Error> {
        let row: Option<ClanRow> = sqlx::query_as(
            "SELECT id, name, allow_guests, rank_talk, rank_kick FROM clans WHERE id = $1",
        )
        .bind(id)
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
        self.found_clan_with(owner_hash, name, &[]).await
    }

    /// Founds a clan called `name` with the player as its owner and `founders`
    /// as its co-founders, who are Recruits (the dated 2011 video NClemKJS390
    /// shows the four co-founders with the Recruit icon in the clan list).
    /// One transaction: if the owner or a co-founder is in a clan or not
    /// registered, or the name is taken, nothing is founded.
    pub async fn found_clan_with(
        &self,
        owner_hash: u64,
        name: &str,
        founders: &[u64],
    ) -> Result<ClanFounded, Error> {
        let mut tx = self.pool.begin().await?;
        let mut players = Vec::with_capacity(1 + founders.len());
        for hash in std::iter::once(&owner_hash).chain(founders) {
            let player: Option<(i64,)> =
                sqlx::query_as("SELECT id FROM players WHERE name_hash = $1")
                    .bind(*hash as i64)
                    .fetch_optional(&mut *tx)
                    .await?;
            let Some((player,)) = player else {
                return Ok(ClanFounded::Unregistered);
            };
            let member: Option<(i64,)> =
                sqlx::query_as("SELECT clan_id FROM clan_members WHERE player_id = $1")
                    .bind(player)
                    .fetch_optional(&mut *tx)
                    .await?;
            if member.is_some() || players.contains(&player) {
                return Ok(ClanFounded::AlreadyInClan);
            }
            players.push(player);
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
        for (index, player) in players.into_iter().enumerate() {
            // clock_timestamp(), not now(): the clan lists them in the order
            // they joined, the owner first and the co-founders as they signed.
            sqlx::query(
                "INSERT INTO clan_members (player_id, clan_id, rank, joined_at)
                 VALUES ($1, $2, $3, clock_timestamp())",
            )
            .bind(player)
            .bind(clan)
            .bind(if index == 0 { RANK_OWNER } else { 0 })
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(ClanFounded::Founded(clan))
    }

    /// Whether a clan has the name, whatever its case.
    pub async fn clan_name_taken(&self, name: &str) -> Result<bool, Error> {
        let taken: (bool,) =
            sqlx::query_as("SELECT EXISTS (SELECT 1 FROM clans WHERE name_key = lower($1))")
                .bind(name)
                .fetch_one(&self.pool)
                .await?;
        Ok(taken.0)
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
    /// Changes a clan as one of its members asked, if the rules allow it (see
    /// [`ClanEdit`]); the answer is the member's own clan afterwards.
    pub async fn clan_edit(&self, actor: u64, edit: &ClanEdit) -> Result<ClanEdited, Error> {
        let mut tx = self.pool.begin().await?;
        let Some((clan, rank, _)) = member_in(&mut tx, actor).await? else {
            return Ok(ClanEdited::nothing(None));
        };
        let mut departed = Vec::new();
        let applied = match edit {
            ClanEdit::Member {
                target,
                rank: new_rank,
                job,
                recruiter,
                rcw_leader,
            } => match member_rank(&mut tx, clan, *target).await? {
                Some(target_rank)
                    if may_edit_clanmate(rank, target_rank)
                        && may_assign(target_rank, *new_rank) =>
                {
                    // The owner who demotes themselves hands the clan to the
                    // deputy owner (Clan Chat, 2011 wiki rev 525625).
                    if target_rank == RANK_OWNER
                        && *new_rank != RANK_OWNER
                        && !hand_over_to_deputy(&mut tx, clan).await?
                    {
                        false
                    } else {
                        sqlx::query(
                            "UPDATE clan_members SET rank = $3, job = $4, recruiter = $5, rcw_leader = $6
                             WHERE clan_id = $1
                               AND player_id = (SELECT id FROM players WHERE name_hash = $2)",
                        )
                        .bind(clan)
                        .bind(*target as i64)
                        .bind(*new_rank)
                        .bind(job)
                        .bind(*recruiter)
                        .bind(*rcw_leader)
                        .execute(&mut *tx)
                        .await?;
                        true
                    }
                }
                _ => false,
            },
            ClanEdit::Remove { target } => match member_rank(&mut tx, clan, *target).await? {
                Some(target_rank) if *target != actor && may_edit_clanmate(rank, target_rank) => {
                    remove_member(&mut tx, clan, *target).await?;
                    departed.push(*target);
                    true
                }
                _ => false,
            },
            ClanEdit::Leave => {
                // "If the clan owner leaves the clan, the deputy owner will be
                // promoted to owner" (Clan Settings, 2011 wiki rev 525637). No
                // source says what becomes of a clan whose owner has no
                // deputy owner, so nothing is done for that case.
                let handed_over = rank != RANK_OWNER || hand_over_to_deputy(&mut tx, clan).await?;
                if handed_over {
                    remove_member(&mut tx, clan, actor).await?;
                    departed.push(actor);
                }
                handed_over
            }
            ClanEdit::Setting(setting) => {
                rank >= RANK_ADMIN && change_setting(&mut tx, clan, *setting).await?
            }
        };
        tx.commit().await?;
        Ok(ClanEdited {
            applied,
            clan: self.clan_by_id(clan).await?,
            departed,
        })
    }

    /// Adds the player to the clan they accepted an invitation to, as a
    /// Recruit ("If they accept, they will be added to the clan with the
    /// 'recruit' rank", Clan Camp, 2011 wiki rev 525622), if the clanmate
    /// who invited them still may recruit and the clan has room.
    pub async fn clan_join(
        &self,
        clan: i64,
        inviter: u64,
        player: u64,
    ) -> Result<ClanEdited, Error> {
        let mut tx = self.pool.begin().await?;
        let allowed = match member_in(&mut tx, inviter).await? {
            Some((id, rank, recruiter)) if id == clan => may_recruit(rank, recruiter),
            _ => false,
        };
        let size: (i64,) = sqlx::query_as("SELECT count(*) FROM clan_members WHERE clan_id = $1")
            .bind(clan)
            .fetch_one(&mut *tx)
            .await?;
        let applied = allowed
            && (size.0 as usize) < MAX_CLAN_MEMBERS
            && sqlx::query(
                "INSERT INTO clan_members (player_id, clan_id, rank)
                 SELECT id, $2, 0 FROM players WHERE name_hash = $1
                 ON CONFLICT (player_id) DO NOTHING",
            )
            .bind(player as i64)
            .bind(clan)
            .execute(&mut *tx)
            .await?
            .rows_affected()
                == 1;
        tx.commit().await?;
        Ok(ClanEdited {
            applied,
            clan: self.clan_by_id(clan).await?,
            departed: Vec::new(),
        })
    }
}

impl ClanEdited {
    fn nothing(clan: Option<ClanRecord>) -> Self {
        Self {
            applied: false,
            clan,
            departed: Vec::new(),
        }
    }
}

/// Whether a clanmate of rank `target` may be given `new`: one of the ranks the
/// rank drop-down offers (cache enum 3714; the client offers all of them to any
/// viewer who may edit the clanmate, and no source limits an admin to ranks
/// below their own). The owner's rank is never given. An owner's own rank
/// changes only by handing the clan over ([`hand_over_to_deputy`]): "the
/// current clan owner can ... demote themselves to a rank admin or below"
/// (Clan Chat, 2011 wiki rev 525625); no source covers a demotion to more.
fn may_assign(target: i16, new: i16) -> bool {
    if target == RANK_OWNER {
        return new == RANK_OWNER || (ASSIGNABLE_RANKS.contains(&new) && new <= RANK_ADMIN);
    }
    ASSIGNABLE_RANKS.contains(&new)
}

/// The deputy owner becomes the clan's owner: "To transfer the ownership of a
/// clan to another member, the future owner must first be ranked deputy owner"
/// (Clan Chat, 2011 wiki rev 525625). `false` if the clan has no deputy owner:
/// no source says what happens then.
async fn hand_over_to_deputy(tx: &mut Tx<'_>, clan: i64) -> Result<bool, Error> {
    let deputy: Option<(i64,)> = sqlx::query_as(
        "SELECT player_id FROM clan_members
         WHERE clan_id = $1 AND rank = $2
         ORDER BY joined_at, player_id LIMIT 1",
    )
    .bind(clan)
    .bind(RANK_DEPUTY_OWNER)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((deputy,)) = deputy else {
        return Ok(false);
    };
    sqlx::query("UPDATE clan_members SET rank = $2 WHERE player_id = $1")
        .bind(deputy)
        .bind(RANK_OWNER)
        .execute(&mut **tx)
        .await?;
    Ok(true)
}

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

/// The clan the player belongs to, locked for the change, with their rank and
/// whether they recruit.
async fn member_in(tx: &mut Tx<'_>, player: u64) -> Result<Option<(i64, i16, bool)>, Error> {
    let row: Option<(i64, i16, bool)> = sqlx::query_as(
        "SELECT m.clan_id, m.rank, m.recruiter
         FROM clan_members m JOIN players p ON p.id = m.player_id
         WHERE p.name_hash = $1",
    )
    .bind(player as i64)
    .fetch_optional(&mut **tx)
    .await?;
    if let Some((clan, ..)) = row {
        // One change to a clan at a time.
        sqlx::query("SELECT id FROM clans WHERE id = $1 FOR UPDATE")
            .bind(clan)
            .fetch_one(&mut **tx)
            .await?;
    }
    Ok(row)
}

async fn member_rank(tx: &mut Tx<'_>, clan: i64, player: u64) -> Result<Option<i16>, Error> {
    let row: Option<(i16,)> = sqlx::query_as(
        "SELECT m.rank FROM clan_members m JOIN players p ON p.id = m.player_id
         WHERE m.clan_id = $1 AND p.name_hash = $2",
    )
    .bind(clan)
    .bind(player as i64)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|(rank,)| rank))
}

async fn remove_member(tx: &mut Tx<'_>, clan: i64, player: u64) -> Result<(), Error> {
    sqlx::query(
        "DELETE FROM clan_members
         WHERE clan_id = $1 AND player_id = (SELECT id FROM players WHERE name_hash = $2)",
    )
    .bind(clan)
    .bind(player as i64)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn int_var(tx: &mut Tx<'_>, clan: i64, key: i32) -> Result<i64, Error> {
    let row: Option<(Option<i64>,)> =
        sqlx::query_as("SELECT int_value FROM clan_vars WHERE clan_id = $1 AND key = $2")
            .bind(clan)
            .bind(key)
            .fetch_optional(&mut **tx)
            .await?;
    Ok(row.and_then(|(v,)| v).unwrap_or(0))
}

async fn put_int_var(tx: &mut Tx<'_>, clan: i64, key: i32, value: i64) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO clan_vars (clan_id, key, kind, int_value) VALUES ($1, $2, 0, $3)
         ON CONFLICT (clan_id, key) DO UPDATE SET kind = 0, int_value = $3, text_value = NULL",
    )
    .bind(clan)
    .bind(key)
    .bind(value)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Sets one of the Clan Settings tab's settings; `false` if the value is not
/// one the tab offers.
async fn change_setting(tx: &mut Tx<'_>, clan: i64, setting: ClanSetting) -> Result<bool, Error> {
    match setting {
        // Enum 3725 (talk) offers Anyone (-1) to Owner; enum 3716 (kick)
        // Recruit+ to Owner, and enum 3718 (enter) Recruit+ or Anyone.
        ClanSetting::RankTalk(rank) if rank == -1 || is_rank_threshold(rank) => {
            sqlx::query("UPDATE clans SET rank_talk = $2 WHERE id = $1")
                .bind(clan)
                .bind(rank)
                .execute(&mut **tx)
                .await?;
        }
        ClanSetting::RankKick(rank) if is_rank_threshold(rank) => {
            sqlx::query("UPDATE clans SET rank_kick = $2 WHERE id = $1")
                .bind(clan)
                .bind(rank)
                .execute(&mut **tx)
                .await?;
        }
        ClanSetting::AllowGuests(allow) => {
            sqlx::query("UPDATE clans SET allow_guests = $2 WHERE id = $1")
                .bind(clan)
                .bind(allow)
                .execute(&mut **tx)
                .await?;
        }
        // Enum 3711: -12:00 to +12:00 in half hours.
        ClanSetting::TimeOffset(minutes)
            if (-720..=720).contains(&minutes) && minutes % 30 == 0 =>
        {
            put_int_var(tx, clan, KEY_TIME_OFFSET, i64::from(minutes)).await?;
        }
        ClanSetting::Recruiting(on) => {
            let general = int_var(tx, clan, KEY_GENERAL).await?;
            let general = if on {
                general | GENERAL_RECRUITING
            } else {
                general & !GENERAL_RECRUITING
            };
            put_int_var(tx, clan, KEY_GENERAL, general).await?;
        }
        ClanSetting::ClanTime(on) => {
            let general = int_var(tx, clan, KEY_GENERAL).await?;
            let general = if on {
                general | GENERAL_CLAN_TIME
            } else {
                general & !GENERAL_CLAN_TIME
            };
            put_int_var(tx, clan, KEY_GENERAL, general).await?;
        }
        ClanSetting::HomeWorld(world) => {
            let general = int_var(tx, clan, KEY_GENERAL).await?;
            let general =
                general & !GENERAL_HOMEWORLD_MASK | i64::from(world) << GENERAL_HOMEWORLD_SHIFT;
            put_int_var(tx, clan, KEY_GENERAL, general).await?;
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// A rank the "who can" settings take: Recruit to General, Admin, Deputy
/// Owner, Owner.
fn is_rank_threshold(rank: i16) -> bool {
    (0..=5).contains(&rank) || [RANK_ADMIN, RANK_DEPUTY_OWNER, RANK_OWNER].contains(&rank)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn admins_edit_those_they_outrank_and_the_owner_edits_anyone() {
        assert!(!may_edit_clanmate(5, 0), "a general is no admin");
        assert!(may_edit_clanmate(RANK_ADMIN, 5));
        assert!(!may_edit_clanmate(RANK_ADMIN, RANK_ADMIN), "equals");
        assert!(!may_edit_clanmate(RANK_ADMIN, RANK_OWNER));
        assert!(may_edit_clanmate(RANK_DEPUTY_OWNER, RANK_ADMIN));
        assert!(
            may_edit_clanmate(RANK_OWNER, RANK_OWNER),
            "the owner, themselves"
        );
    }

    #[test]
    fn admins_recruit_and_so_do_those_marked_recruiters() {
        assert!(may_recruit(RANK_ADMIN, false));
        assert!(may_recruit(0, true));
        assert!(!may_recruit(5, false));
    }

    #[test]
    fn a_rank_given_is_one_the_list_offers() {
        assert!(may_assign(0, 5));
        assert!(
            may_assign(0, RANK_DEPUTY_OWNER),
            "no source limits an admin to ranks below theirs"
        );
        assert!(may_assign(0, RANK_ADMIN));
        assert!(!may_assign(0, RANK_OWNER), "never an owner");
        assert!(!may_assign(0, -1), "never a guest");
        assert!(!may_assign(0, 50), "no such rank");
    }

    #[test]
    fn an_owner_stays_one_or_demotes_to_admin_or_below() {
        assert!(may_assign(RANK_OWNER, RANK_OWNER));
        assert!(may_assign(RANK_OWNER, RANK_ADMIN));
        assert!(may_assign(RANK_OWNER, 3));
        assert!(!may_assign(RANK_OWNER, RANK_DEPUTY_OWNER));
        assert!(!may_assign(RANK_OWNER, -1));
    }
}
