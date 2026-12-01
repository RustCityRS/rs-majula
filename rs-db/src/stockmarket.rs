use crate::{Db, Error};
use sqlx::PgConnection;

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
}

/// The Grand Exchange slots of player `player_id` in slot order, or `None`
/// when they have none.
pub(crate) async fn load_stockmarket(
    conn: &mut PgConnection,
    player_id: i64,
) -> Result<Option<Vec<StockmarketSlot>>, Error> {
    let rows: Vec<StockmarketSlot> = sqlx::query_as(
        "SELECT slot, state, obj, price, count, completed_count, completed_gold, seq,
                collect_objs, collect_counts
         FROM stockmarket_slots WHERE player_id = $1 ORDER BY slot",
    )
    .bind(player_id)
    .fetch_all(conn)
    .await?;
    Ok((!rows.is_empty()).then_some(rows))
}

/// Replaces the Grand Exchange slots of player `player_id` with `slots`
/// (the ones that hold something). Runs in a save's transaction, after its
/// claim on the player's session.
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
        sqlx::query(
            "INSERT INTO stockmarket_slots (player_id, slot, state, obj, price, count,
                 completed_count, completed_gold, seq, collect_objs, collect_counts)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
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
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

impl Db {
    /// Every Grand Exchange guide price, as (obj, price): one fixed day's,
    /// 2011-05-12, the 647 client's build (`stockmarket_prices`, migration
    /// 0053). A world reads them when it connects.
    pub async fn stockmarket_prices(&self) -> Result<Vec<(i32, i32)>, Error> {
        sqlx::query_as("SELECT obj, price FROM stockmarket_prices ORDER BY obj")
            .fetch_all(&self.pool)
            .await
    }
}
