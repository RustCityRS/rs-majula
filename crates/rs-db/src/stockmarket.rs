use crate::stockbook::{self, Applied, StockmarketOp, status};
use crate::{Db, Error};
use sqlx::{AssertSqlSafe, PgConnection};
use std::collections::BTreeSet;

/// One Grand Exchange slot of a player's, as `stockmarket_slots` keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, sqlx::FromRow)]
pub struct StockmarketSlot {
    pub slot: i16,
    /// The client's offer state byte: the status in bits 0-2, 8 for a sell.
    /// 0 when the slot has no offer but still has things to collect.
    pub state: i16,
    pub obj: i32,
    pub price: i32,
    pub count: i32,
    pub completed_count: i32,
    pub completed_gold: i32,
    /// When the offer was placed: first come, first served.
    pub seq: i64,
    /// The collection box: index-aligned objs and counts, -1 for an empty
    /// space.
    pub collect_objs: Vec<i32>,
    pub collect_counts: Vec<i32>,
    /// When the row last changed (`stockmarket_rev`).
    pub rev: i64,
}

/// A player's slots as the book has them: the slots that hold something,
/// in slot order; the number of their last step the book applied; and when
/// their own steps last changed them (`stockmarket_rev`). A world keeps the
/// newest copy it is told about (see [`StockmarketState::newer_than`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StockmarketState {
    pub slots: Vec<StockmarketSlot>,
    pub op_seq: i64,
    pub rev: i64,
}

impl StockmarketState {
    /// Whether this copy is newer than `held`, slot by slot. Only the
    /// player's own steps add or remove a slot, and they bump `rev`; a
    /// trade only changes a slot, and bumps that slot's `rev`. So a copy
    /// with a higher `rev` is newer, and of two with the same `rev` each
    /// slot's own `rev` says which is newer. Returns the slots to take.
    pub fn newer_than(&self, held: &StockmarketState) -> Option<Vec<i16>> {
        if self.rev > held.rev {
            return Some((0..stockbook::SLOTS as i16).collect());
        }
        if self.rev < held.rev {
            return None;
        }
        let newer: Vec<i16> = self
            .slots
            .iter()
            .filter(|s| {
                held.slots
                    .iter()
                    .find(|h| h.slot == s.slot)
                    .is_none_or(|h| s.rev > h.rev)
            })
            .map(|s| s.slot)
            .collect();
        (!newer.is_empty()).then_some(newer)
    }
}

/// The advisory lock space of the Grand Exchange's objs
/// (`pg_advisory_xact_lock(GE_LOCK, obj)`). Every write to an offer row is
/// made under its obj's lock, held to the end of the transaction, so two
/// worlds never trade the same offers at once, and a row read under the
/// lock is the latest. A transaction takes its objs' locks in obj order,
/// before it writes any offer row, so two never wait on each other in a
/// circle. (A player's own steps also wait on their `stockmarket_players`
/// row, which only their own steps take.)
const GE_LOCK: i32 = 0x4745;

const COLUMNS: &str = "slot, state, obj, price, count, completed_count, completed_gold, seq, \
                       collect_objs, collect_counts, rev";

/// Player `player_id`'s slots and how far the book has got with them.
pub(crate) async fn load_stockmarket_state(
    conn: &mut PgConnection,
    player_id: i64,
) -> Result<StockmarketState, Error> {
    let slots = slots_of(conn, player_id).await?;
    let (op_seq, rev): (i64, i64) =
        sqlx::query_as("SELECT op_seq, rev FROM stockmarket_players WHERE player_id = $1")
            .bind(player_id)
            .fetch_optional(&mut *conn)
            .await?
            .unwrap_or_default();
    Ok(StockmarketState { slots, op_seq, rev })
}

async fn slots_of(conn: &mut PgConnection, player_id: i64) -> Result<Vec<StockmarketSlot>, Error> {
    sqlx::query_as(AssertSqlSafe(format!(
        "SELECT {COLUMNS} FROM stockmarket_slots WHERE player_id = $1 ORDER BY slot"
    )))
    .bind(player_id)
    .fetch_all(conn)
    .await
}

/// Replaces the Grand Exchange slots of player `player_id` with `slots`.
/// Only for a player the book has never had (a first save imported at
/// registration): every other change is a step ([`apply_stockmarket`]).
pub(crate) async fn store_stockmarket(
    conn: &mut PgConnection,
    player_id: i64,
    slots: &[StockmarketSlot],
) -> Result<(), Error> {
    sqlx::query("DELETE FROM stockmarket_slots WHERE player_id = $1")
        .bind(player_id)
        .execute(&mut *conn)
        .await?;
    for s in slots {
        write_slot(conn, player_id, s).await?;
    }
    Ok(())
}

/// Writes one slot, with a new `rev`.
async fn write_slot(
    conn: &mut PgConnection,
    player_id: i64,
    s: &StockmarketSlot,
) -> Result<(), Error> {
    sqlx::query(
        "INSERT INTO stockmarket_slots (player_id, slot, state, obj, price, count,
             completed_count, completed_gold, seq, collect_objs, collect_counts, rev)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, nextval('stockmarket_rev'))
         ON CONFLICT (player_id, slot) DO UPDATE SET
             state = EXCLUDED.state, obj = EXCLUDED.obj, price = EXCLUDED.price,
             count = EXCLUDED.count, completed_count = EXCLUDED.completed_count,
             completed_gold = EXCLUDED.completed_gold, seq = EXCLUDED.seq,
             collect_objs = EXCLUDED.collect_objs, collect_counts = EXCLUDED.collect_counts,
             rev = EXCLUDED.rev",
    )
    .bind(player_id)
    .bind(s.slot)
    .bind(s.state)
    .bind(s.obj)
    .bind(s.price)
    .bind(s.count)
    .bind(s.completed_count)
    .bind(s.completed_gold)
    .bind(s.seq)
    .bind(&s.collect_objs)
    .bind(&s.collect_counts)
    .execute(conn)
    .await?;
    Ok(())
}

async fn lock_obj(conn: &mut PgConnection, obj: i32) -> Result<(), Error> {
    sqlx::query("SELECT pg_advisory_xact_lock($1, $2)")
        .bind(GE_LOCK)
        .bind(obj)
        .execute(conn)
        .await?;
    Ok(())
}

/// Applies player `player_id`'s steps that the book has not applied yet,
/// then trades each new offer against the book. Runs in a save's
/// transaction, after its claim on the player's session. `coins` is the
/// coins obj. Every other player whose offer traded is told
/// (`pg_notify('stockmarket', <their name hash>)`), when the transaction
/// commits.
pub(crate) async fn apply_stockmarket(
    conn: &mut PgConnection,
    player_id: i64,
    ops: &[(i64, StockmarketOp)],
    coins: i32,
) -> Result<(), Error> {
    sqlx::query("INSERT INTO stockmarket_players (player_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(player_id)
        .execute(&mut *conn)
        .await?;
    let (applied,): (i64,) =
        sqlx::query_as("SELECT op_seq FROM stockmarket_players WHERE player_id = $1 FOR UPDATE")
            .bind(player_id)
            .fetch_one(&mut *conn)
            .await?;
    let todo: Vec<&(i64, StockmarketOp)> = ops.iter().filter(|(n, _)| *n > applied).collect();
    let Some(last) = todo.iter().map(|(n, _)| *n).max() else {
        return Ok(());
    };
    if coins < 0 {
        // Refunds and trades pay in coins: never write a box without them.
        return Err(Error::Protocol(
            "stockmarket steps without the coins obj".into(),
        ));
    }

    // The objs these steps touch, locked in order before any offer row is
    // written. Only the player's own steps change which obj a slot holds,
    // and they wait on the row locked above.
    let before = slots_of(conn, player_id).await?;
    let mut objs: Vec<i32> = todo
        .iter()
        .filter_map(|(_, op)| match *op {
            StockmarketOp::Place { obj, .. } => Some(obj),
            StockmarketOp::Abort { slot } | StockmarketOp::Take { slot, .. } => {
                before.iter().find(|s| s.slot == slot).map(|s| s.obj)
            }
        })
        .collect();
    objs.sort_unstable();
    objs.dedup();
    for &obj in &objs {
        lock_obj(conn, obj).await?;
    }

    // Read again under the locks: another world may have traded them. Each
    // step is applied in turn, and a new offer trades at once, as in time.
    let mut rows = slots_of(conn, player_id).await?;
    let mut told = BTreeSet::new();
    for (_, op) in todo {
        let seq = match op {
            StockmarketOp::Place { .. } => {
                sqlx::query_scalar("SELECT nextval('stockmarket_seq')")
                    .fetch_one(&mut *conn)
                    .await?
            }
            _ => 0,
        };
        let applied = stockbook::apply(&mut rows, op, coins, seq);
        match applied {
            // A step that no longer fits, such as an abort of an offer that
            // finished first: nothing to do.
            Applied::Nothing => continue,
            Applied::Changed | Applied::Placed => {
                let row = rows
                    .iter()
                    .find(|s| s.slot == op.slot())
                    .expect("the slot stepped on");
                write_slot(conn, player_id, row).await?;
            }
            Applied::Cleared => {
                sqlx::query("DELETE FROM stockmarket_slots WHERE player_id = $1 AND slot = $2")
                    .bind(player_id)
                    .bind(op.slot())
                    .execute(&mut *conn)
                    .await?;
            }
        }
        if let (Applied::Placed, StockmarketOp::Place { obj, .. }) = (applied, *op) {
            told.extend(match_obj(conn, obj, coins).await?);
            rows = slots_of(conn, player_id).await?;
        }
    }
    sqlx::query(
        "UPDATE stockmarket_players SET op_seq = $2, rev = nextval('stockmarket_rev')
         WHERE player_id = $1",
    )
    .bind(player_id)
    .bind(last)
    .execute(&mut *conn)
    .await?;
    notify(conn, told.into_iter().filter(|&p| p != player_id)).await
}

/// Trades the offers of `obj` that cross, oldest first, each at the earlier
/// offer's price (`stockbook::match_offers`), and writes the ones that
/// traded. The caller holds `obj`'s lock. Returns the players whose offers
/// traded.
async fn match_obj(conn: &mut PgConnection, obj: i32, coins: i32) -> Result<BTreeSet<i64>, Error> {
    #[derive(sqlx::FromRow)]
    struct Owned {
        player_id: i64,
        #[sqlx(flatten)]
        slot: StockmarketSlot,
    }
    let rows: Vec<Owned> = sqlx::query_as(AssertSqlSafe(format!(
        "SELECT player_id, {COLUMNS} FROM stockmarket_slots
         WHERE obj = $1 AND state & 7 = $2
         ORDER BY seq, player_id, slot"
    )))
    .bind(obj)
    .bind(status::TRADING)
    .fetch_all(&mut *conn)
    .await?;
    let owners: Vec<i64> = rows.iter().map(|r| r.player_id).collect();
    let mut offers: Vec<StockmarketSlot> = rows.into_iter().map(|r| r.slot).collect();
    let mut traded = BTreeSet::new();
    for i in stockbook::match_offers(&mut offers, coins) {
        write_slot(conn, owners[i], &offers[i]).await?;
        traded.insert(owners[i]);
    }
    Ok(traded)
}

/// Tells every world that players `players`' offers have traded:
/// `pg_notify('stockmarket', <name hash>)`, sent when the transaction
/// commits. The world that holds a player reads their slots again.
async fn notify(
    conn: &mut PgConnection,
    players: impl IntoIterator<Item = i64>,
) -> Result<(), Error> {
    for player_id in players {
        sqlx::query("SELECT pg_notify('stockmarket', name_hash::text) FROM players WHERE id = $1")
            .bind(player_id)
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The channel a world listens on for players whose offers traded; each
/// message is a player's name hash.
pub const STOCKMARKET_CHANNEL: &str = "stockmarket";

/// A world's ear on [`STOCKMARKET_CHANNEL`].
pub struct StockmarketListener(sqlx::postgres::PgListener);

impl StockmarketListener {
    /// The name hash of the next player whose offers traded. `None` when
    /// the connection was lost, and some may have been missed; the listener
    /// connects again on the next call.
    pub async fn recv(&mut self) -> Result<Option<u64>, Error> {
        loop {
            let Some(note) = self.0.try_recv().await? else {
                return Ok(None);
            };
            // Only this module sends on the channel; anything else is skipped.
            if let Ok(name_hash) = note.payload().parse::<i64>() {
                return Ok(Some(name_hash as u64));
            }
        }
    }
}

impl Db {
    /// Listens for players whose offers traded ([`STOCKMARKET_CHANNEL`]).
    /// The listener keeps one of this pool's connections while it lives, so
    /// the pool cannot close until it is dropped: give it a pool of its own.
    pub async fn stockmarket_listen(&self) -> Result<StockmarketListener, Error> {
        let mut listener = sqlx::postgres::PgListener::connect_with(&self.pool).await?;
        listener.listen(STOCKMARKET_CHANNEL).await?;
        Ok(StockmarketListener(listener))
    }

    /// Every Grand Exchange guide price, as (obj, price): one fixed day's,
    /// 2011-05-12, the 647 client's build (`stockmarket_prices`, migration
    /// 0053). A world reads them when it connects.
    pub async fn stockmarket_prices(&self) -> Result<Vec<(i32, i32)>, Error> {
        sqlx::query_as("SELECT obj, price FROM stockmarket_prices ORDER BY obj")
            .fetch_all(&self.pool)
            .await
    }

    /// The Grand Exchange slots of the player with `name_hash`, as the book
    /// has them now, or `None` for no such player.
    pub async fn stockmarket_state(
        &self,
        name_hash: u64,
    ) -> Result<Option<StockmarketState>, Error> {
        // One snapshot: the slots and their revs as of one moment.
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await?;
        let id: Option<i64> = sqlx::query_scalar("SELECT id FROM players WHERE name_hash = $1")
            .bind(name_hash as i64)
            .fetch_optional(&mut *tx)
            .await?;
        let state = match id {
            Some(id) => Some(load_stockmarket_state(&mut tx, id).await?),
            None => None,
        };
        tx.commit().await?;
        Ok(state)
    }

    /// Trades every pair of offers in the book that cross, one obj at a
    /// time: those placed before the book matched (offers saved by a world
    /// without matching). Returns how many objs traded.
    pub async fn stockmarket_match_book(&self, coins: i32) -> Result<usize, Error> {
        if coins < 0 {
            return Err(Error::Protocol(
                "stockmarket matching without the coins obj".into(),
            ));
        }
        let objs: Vec<i32> = sqlx::query_scalar(
            "SELECT DISTINCT obj FROM stockmarket_slots WHERE state & 7 = $1 ORDER BY obj",
        )
        .bind(status::TRADING)
        .fetch_all(&self.pool)
        .await?;
        let mut traded = 0;
        for obj in objs {
            let mut tx = self.pool.begin().await?;
            lock_obj(&mut tx, obj).await?;
            let told = match_obj(&mut tx, obj, coins).await?;
            traded += usize::from(!told.is_empty());
            notify(&mut tx, told).await?;
            tx.commit().await?;
        }
        Ok(traded)
    }
}
