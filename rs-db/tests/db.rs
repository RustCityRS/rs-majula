use rs_db::{
    ACTIVITY_STEP_MS, AccountDeleted, AppealFiled, CROWDED_ADDRESS, CROWDED_BROWSER, ChatLog,
    Claim, ClanFounded, ClanVar, Db, HISCORE_CATEGORIES, LobbyVisit, LogBatch, LoginAdmission,
    LoginDevice, MAX_OTHERS, MIN_RANKED_LEVEL, ModAction, NewAppeal, NewPlayer, NewRecovery,
    NewReplay, NewSnapshot, PlayerName, PlayerSave, RECOVERIES_PER_ADDRESS, RECOVERIES_WAITING,
    RESET_LOCKED, Reconciled, RecoveryAnswers, RecoveryDecided, RecoveryFiled, ReplayChunk,
    ReplayReport, ReplayStore, Sanctions, SavePoint, SaveResult, ScriptErrorLog, SessionLog,
    TimelineCursor, Turns, WealthEvent, WorldEndpoint, WorldStatus, log_type, refusal, transfer,
};
use rs_db::{ClanEdit, ClanSetting};
use rs_util::base37::to_userhash;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, query};
use std::collections::BTreeMap;
use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::join;
use tokio::task::JoinSet;

fn claimed(save: Option<PlayerSave>) -> Claim {
    let chat_filters = save
        .as_ref()
        .map_or([0; 3], |s| [s.public_chat, s.private_chat, s.trade_chat]);
    Claim::Claimed {
        save: save.map(Box::new),
        took_over: None,
        chat_filters,
    }
}

fn player(name_hash: u64) -> NewPlayer<'static> {
    NewPlayer {
        name_hash,
        display_name: Box::leak(format!("Test {name_hash}").into_boxed_str()),
        password_hash: "$argon2id$stub",
        staff_mod_level: 2,
        registration_ip: None,
    }
}

fn save() -> PlayerSave {
    PlayerSave {
        x: 3222,
        z: 3218,
        body: vec![0, 10, 18, 26, 33, 36, 42],
        colors: vec![1, 2, 3, 4, 5],
        stats: vec![1154; 21],
        levels: vec![10; 21],
        afk_zones: vec![7, 8],
        varp_ids: vec![281, 1000],
        varp_values: vec![1000, -1],
        inv_types: vec![93, 93, 94],
        inv_slots: vec![0, 27, 3],
        inv_objs: vec![995, 1351, 1277],
        inv_counts: vec![i32::MAX, 1, 1],
        exit_x: 3221,
        exit_z: 3218,
        ..Default::default()
    }
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn players_see_change_export_and_delete_their_account(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let sql = |q: &'static str| {
        let pool = pool.clone();
        async move { sqlx::query(q).execute(&pool).await.unwrap() }
    };
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(42)
    })
    .await
    .unwrap();
    db.create_player(&player(43)).await.unwrap();
    sql(
        "INSERT INTO login_logs (player_id, node_id, ip, web, platform)
         SELECT id, 10, '203.0.113.7', true, 'Windows' FROM players WHERE name_hash = 42",
    )
    .await;
    // The social server keeps its lists in the same database on a world.
    sql("CREATE TABLE friends (owner_hash BIGINT PRIMARY KEY, friend_hashes BIGINT[] NOT NULL)")
        .await;
    let friend = to_userhash("zezima") as i64;
    sqlx::query("INSERT INTO friends VALUES (42, ARRAY[$1])")
        .bind(friend)
        .execute(&pool)
        .await
        .unwrap();
    sql(
        "CREATE TABLE friendchat_settings (owner_hash BIGINT PRIMARY KEY, name TEXT,
         enter_rank SMALLINT NOT NULL, talk_rank SMALLINT NOT NULL, kick_rank SMALLINT NOT NULL,
         loot_rank SMALLINT NOT NULL, coinshare BOOLEAN NOT NULL)",
    )
    .await;
    sql("CREATE TABLE friendchat_ranks (owner_hash BIGINT, friend_hash BIGINT, rank SMALLINT NOT NULL,
         PRIMARY KEY (owner_hash, friend_hash))")
    .await;
    sql("INSERT INTO friendchat_settings VALUES (42, 'Spoons', -1, 0, 7, -1, false)").await;
    sql("INSERT INTO friendchat_ranks VALUES (42, 43, 4)").await;

    let account = db.account(42).await.unwrap().unwrap();
    assert!(!account.staff && !account.online && !account.banned && !account.muted);
    let logins = db.account_logins(42, 50).await.unwrap();
    assert_eq!(logins.len(), 1);
    assert_eq!((logins[0].ip.as_str(), logins[0].node), ("203.0.113.7", 10));

    // Only from the password it still has.
    assert!(
        !db.change_password(42, "$argon2id$wrong", "$argon2id$new")
            .await
            .unwrap()
    );
    assert!(
        db.change_password(42, "$argon2id$stub", "$argon2id$new")
            .await
            .unwrap()
    );

    let json = db.export_account(42).await.unwrap().unwrap();
    assert!(
        json.contains("203.0.113.7") && json.contains("Zezima"),
        "{json}"
    );
    assert!(!json.contains("argon2id"), "{json}");
    assert!(json.contains(r#""email_status": 0"#), "{json}");
    assert!(
        json.contains(r#""name": "Spoons""#) && json.contains(r#""friend": "Test 43""#),
        "{json}"
    );
    // Worlds by the number players know: node 10 is world 1.
    assert!(
        json.contains(r#""world": 1"#) && !json.contains("node_id"),
        "{json}"
    );
    assert!(db.export_account(7).await.unwrap().is_none());

    // Not staff, nor while logged in, banned or muted.
    assert_eq!(db.delete_account(43).await.unwrap(), AccountDeleted::Staff);
    sql("UPDATE players SET online_node = 10 WHERE name_hash = 42").await;
    assert_eq!(db.delete_account(42).await.unwrap(), AccountDeleted::Online);
    sql("UPDATE players SET online_node = NULL, muted_until = now() + interval '1 day' WHERE name_hash = 42").await;
    assert_eq!(
        db.delete_account(42).await.unwrap(),
        AccountDeleted::Sanctioned
    );
    sql("UPDATE players SET muted_until = NULL WHERE name_hash = 42").await;
    assert_eq!(
        db.delete_account(42).await.unwrap(),
        AccountDeleted::Deleted
    );
    assert!(db.account(42).await.unwrap().is_none());
    let left: (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM login_logs), (SELECT count(*) FROM friends),
                (SELECT count(*) FROM friendchat_settings), (SELECT count(*) FROM friendchat_ranks)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(left, (0, 0, 0, 0));
    assert_eq!(db.delete_account(42).await.unwrap(), AccountDeleted::Gone);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn names_are_unique(pool: PgPool) {
    let db = Db::from_pool(pool);
    assert!(db.create_player(&player(42)).await.unwrap());
    assert!(!db.create_player(&player(42)).await.unwrap());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn credentials_round_trip(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    assert!(db.find_credentials(42, 1).await.unwrap().is_none());

    db.create_player(&player(42)).await.unwrap();
    let creds = db.find_credentials(42, 1).await.unwrap().unwrap();
    assert_eq!(creds.password_hash, "$argon2id$stub");
    assert_eq!(creds.staff_mod_level, 2);
    assert!(!creds.banned);
    assert_eq!((creds.last_login_ms, creds.last_login_ipv4), (None, None));
    assert_eq!((creds.member, creds.jcoins), (false, 0));
    db.grant_membership(42).await.unwrap();
    assert!(db.find_credentials(42, 1).await.unwrap().unwrap().member);

    let device = LoginDevice::default();
    let v4: IpAddr = "192.0.2.1".parse().unwrap();
    db.record_login(42, 10, v4, None, &device, None)
        .await
        .unwrap();
    let creds = db.find_credentials(42, 1).await.unwrap().unwrap();
    assert!(creds.last_login_ms.is_some());
    assert_eq!(creds.last_login_ipv4, Some(0xC000_0201));
    db.record_login(42, -11, "192.0.2.9".parse().unwrap(), None, &device, None)
        .await
        .unwrap();
    let world = db.find_credentials(42, 1).await.unwrap().unwrap();
    assert_eq!(world.last_login_ipv4, Some(0xC000_0201));
    let lobby = db.find_credentials(42, -11).await.unwrap().unwrap();
    assert_eq!(lobby.last_login_ipv4, Some(0xC000_0209));
    db.record_login(42, 10, "2001:db8::1".parse().unwrap(), None, &device, None)
        .await
        .unwrap();
    assert_eq!(
        db.find_credentials(42, 1)
            .await
            .unwrap()
            .unwrap()
            .last_login_ipv4,
        None
    );
    db.record_login(42, 10, v4, None, &device, Some(refusal::MULTILOG))
        .await
        .unwrap();
    assert_eq!(
        db.find_credentials(42, 1)
            .await
            .unwrap()
            .unwrap()
            .last_login_ipv4,
        None
    );

    sqlx::query("UPDATE players SET banned_until = now() + interval '1 day'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.find_credentials(42, 1).await.unwrap().unwrap().banned);

    sqlx::query("UPDATE players SET banned_until = now() - interval '1 day'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!db.find_credentials(42, 1).await.unwrap().unwrap().banned);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn new_accounts_get_lobby_details_that_staff_can_change(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    assert!(db.lobby_account(42).await.unwrap().is_none());
    db.create_player(&player(42)).await.unwrap();
    let account = db.lobby_account(42).await.unwrap().unwrap();
    assert_eq!(account.display_name, player(42).display_name);
    assert_eq!(account.gender, None);
    assert!(!account.subscribed && !account.underage && account.account_guardian);
    // Unregistered, as every account starts, and no recovery questions.
    assert_eq!(account.email_status, 0);
    assert_eq!(account.recovery_days, None);
    assert_eq!(
        (account.members_until_ms, account.date_of_birth_days),
        (None, None)
    );

    sqlx::query(
        "UPDATE account_details SET email_status = 0, account_guardian = false,
             date_of_birth = '1970-01-11', jcoins = 5",
    )
    .execute(&pool)
    .await
    .unwrap();
    let account = db.lobby_account(42).await.unwrap().unwrap();
    assert!(!account.account_guardian);
    assert_eq!(account.email_status, 0);
    assert_eq!(db.find_credentials(42, 1).await.unwrap().unwrap().jcoins, 5);
    assert_eq!(account.date_of_birth_days, Some(10));
    assert!(!account.underage);
    sqlx::query("UPDATE account_details SET date_of_birth = current_date - 365")
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.lobby_account(42).await.unwrap().unwrap().underage);
}

async fn muted_ms(db: &Db, name_hash: u64) -> Option<i64> {
    let creds = db.find_credentials(name_hash, 1).await.unwrap();
    creds.unwrap().muted_ms
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn mutes_respect_rank_and_expire(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    // `player()` is a J-Mod; 7 is a regular player.
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(7)
    })
    .await
    .unwrap();
    assert_eq!(muted_ms(&db, 7).await, None);
    assert_eq!(db.sanctions(&[7, 42, 99]).await.unwrap().len(), 2);

    // A P-Mod can't mute a J-Mod, or an unknown name.
    assert_eq!(db.mute_player(42, 48, 1).await.unwrap(), None);
    assert_eq!(db.mute_player(99, 48, 1).await.unwrap(), None);

    let hours = |ms: i64| (ms + 60_000) / 3_600_000;
    let ms = db.mute_player(7, 48, 1).await.unwrap().unwrap();
    assert_eq!(hours(ms), 48);
    assert_eq!(hours(muted_ms(&db, 7).await.unwrap()), 48);

    // A shorter mute doesn't cut a longer one short.
    let ms = db.mute_player(7, 1, 1).await.unwrap().unwrap();
    assert_eq!(hours(ms), 48);

    let mut mutes: Vec<_> = db
        .sanctions(&[7, 42])
        .await
        .unwrap()
        .into_iter()
        .map(|s| (s.name_hash, s.muted_ms.is_some()))
        .collect();
    mutes.sort();
    assert_eq!(mutes, [(7, true), (42, false)]);

    sqlx::query("UPDATE players SET muted_until = now() - interval '1 day'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(muted_ms(&db, 7).await, None);
    assert_eq!(
        db.sanctions(&[7]).await.unwrap(),
        vec![Sanctions {
            name_hash: 7,
            muted_ms: None,
            banned: false
        }]
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn moderation_respects_rank_and_is_logged(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    // `player()` is a J-Mod; 7 is a regular player.
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(7)
    })
    .await
    .unwrap();
    let state = |db: Db| async move {
        let s = db.sanctions(&[7]).await.unwrap().remove(0);
        (s.muted_ms.map(|ms| (ms + 60_000) / 3_600_000), s.banned)
    };

    // A J-Mod can't act on a J-Mod, an unknown name, or themselves.
    assert!(
        !db.moderate(42, 2, 42, ModAction::Kick, None, 10)
            .await
            .unwrap()
    );
    assert!(
        !db.moderate(42, 2, 99, ModAction::Unban, None, 10)
            .await
            .unwrap()
    );

    assert!(
        db.moderate(42, 2, 7, ModAction::Mute { hours: 48 }, None, 10)
            .await
            .unwrap()
    );
    assert_eq!(state(db.clone()).await, (Some(48), false));
    // A command sets the length outright, shorter included.
    assert!(
        db.moderate(42, 2, 7, ModAction::Mute { hours: 2 }, None, 10)
            .await
            .unwrap()
    );
    assert_eq!(state(db.clone()).await, (Some(2), false));
    assert!(
        db.moderate(42, 2, 7, ModAction::Unmute, None, 10)
            .await
            .unwrap()
    );
    assert!(
        db.moderate(42, 2, 7, ModAction::Ban { hours: 24 }, None, 10)
            .await
            .unwrap()
    );
    assert_eq!(state(db.clone()).await, (None, true));
    assert!(db.find_credentials(7, 1).await.unwrap().unwrap().banned);
    assert!(
        db.moderate(42, 2, 7, ModAction::Unban, None, 10)
            .await
            .unwrap()
    );
    assert_eq!(state(db.clone()).await, (None, false));
    assert!(
        db.moderate(42, 2, 7, ModAction::Kick, None, 10)
            .await
            .unwrap()
    );

    let logged: Vec<(String, Option<i32>, i16)> = sqlx::query_as(
        "SELECT l.action, l.hours, l.node_id FROM moderation_logs l
         JOIN players m ON m.id = l.moderator_id AND m.name_hash = 42
         JOIN players t ON t.id = l.target_id AND t.name_hash = 7
         ORDER BY l.id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let row = |action: &str, hours| (action.to_owned(), hours, 10);
    assert_eq!(
        logged,
        vec![
            row("mute", Some(48)),
            row("mute", Some(2)),
            row("unmute", None),
            row("ban", Some(24)),
            row("unban", None),
            row("kick", None),
        ]
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn bans_keep_the_longest(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    assert!(!db.ban_player(42, 48).await.unwrap());
    db.create_player(&player(42)).await.unwrap();

    assert!(db.ban_player(42, 48).await.unwrap());
    assert!(db.find_credentials(42, 1).await.unwrap().unwrap().banned);
    assert!(db.ban_player(42, 1).await.unwrap());
    let hours: f64 = sqlx::query_scalar(
        "SELECT extract(epoch FROM banned_until - now())::float8 / 3600 FROM players",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(hours > 47.0);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn snapshots_need_a_registered_reporter(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let snapshot = NewSnapshot {
        reporter_name_hash: 42,
        // Need not be registered.
        offender_name_hash: 99,
        reason: 11,
        node_id: 10,
        x: 3222,
        z: 3218,
        y: 0,
        muted: true,
    };
    assert!(!db.record_snapshot(&snapshot).await.unwrap());

    db.create_player(&player(42)).await.unwrap();
    assert!(db.record_snapshot(&snapshot).await.unwrap());
    let row: (i64, i16, i16, i16, bool) =
        sqlx::query_as("SELECT offender_name_hash, reason, node_id, x, muted FROM snapshots")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row, (99, 11, 10, 3222, true));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn abuse_reports_page_newest_first(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&player(43)).await.unwrap();
    for (offender, reason) in [(99, 6), (43, 0), (99, 11)] {
        let snapshot = NewSnapshot {
            reporter_name_hash: 42,
            offender_name_hash: offender,
            reason,
            node_id: 10,
            x: 3222,
            z: 3218,
            y: 0,
            muted: false,
        };
        assert!(db.record_snapshot(&snapshot).await.unwrap());
    }

    let all = db.abuse_reports(None, None, 10).await.unwrap();
    assert_eq!(all.iter().map(|r| r.reason).collect::<Vec<_>>(), [11, 0, 6]);
    assert_eq!(all[0].reporter, player(42).display_name);
    // Only registered offenders have a name on record.
    assert_eq!(all[0].offender, None);
    assert_eq!(all[1].offender.as_deref(), Some(player(43).display_name));

    let against = db.abuse_reports(Some(99), None, 10).await.unwrap();
    assert_eq!(against.len(), 2);
    let older = db
        .abuse_reports(Some(99), Some(against[0].id), 10)
        .await
        .unwrap();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].reason, 6);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn logs_are_recorded_in_order(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    let chat = |name_hash, to_name_hash: Option<u64>, message: &str| ChatLog {
        name_hash,
        channel: to_name_hash.map_or(0, |_| 1),
        to_name_hash,
        x: 3222,
        z: 3218,
        y: 0,
        message: message.to_owned(),
    };
    let session = |name_hash, event_type, event: &str| SessionLog {
        name_hash,
        x: 3222,
        z: 3218,
        y: 0,
        event_type,
        event: event.to_owned(),
    };
    let script_error = |name_hash, npc: Option<&str>, count| ScriptErrorLog {
        first_ms: 1_800_000_000_000,
        last_ms: 1_800_000_060_000,
        count,
        script: "[opnpc1,man]".to_owned(),
        file: "man.rs2".to_owned(),
        line: 12,
        message: "Stack underflow".to_owned(),
        trace: "[proc,talk] - talk.rs2:4".to_owned(),
        name_hash,
        npc: npc.map(str::to_owned),
        x: 3222,
        z: 3218,
        y: 0,
        replay_id: name_hash.map(|_| 7),
        replay_ms: name_hash.map(|_| 1_500),
    };
    let wealth = |name_hash, item: &str, count, value| WealthEvent {
        name_hash,
        x: 3222,
        z: 3218,
        y: 0,
        event_type: 6,
        item: item.to_owned(),
        count,
        value,
        counterpart: None,
    };
    db.record_logs(
        10,
        &LogBatch {
            chat: vec![
                chat(42, None, "hello"),
                // Not registered: skipped.
                chat(99, None, "lost"),
                chat(42, Some(99), "psst"),
            ],
            sessions: vec![
                session(42, 1, "Quest complete: Clock Tower"),
                session(99, 0, "lost"),
                session(42, 0, "Player died"),
            ],
            wealth: vec![wealth(42, "bronze_axe", 1, 16), wealth(99, "lost", 1, 1)],
            script_errors: vec![
                script_error(Some(42), None, 3),
                script_error(None, Some("goblin"), 50),
                // Not registered: kept, on no one.
                script_error(Some(99), None, 1),
            ],
        },
    )
    .await
    .unwrap();
    db.record_logs(10, &LogBatch::default()).await.unwrap();

    let rows: Vec<(Option<i64>, i16, String)> =
        sqlx::query_as("SELECT to_name_hash, node_id, message FROM chat_logs ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            (None, 10, "hello".to_owned()),
            (Some(99), 10, "psst".to_owned()),
        ]
    );
    let rows: Vec<(i16, String)> =
        sqlx::query_as("SELECT event_type, event FROM session_logs ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            (1, "Quest complete: Clock Tower".to_owned()),
            (0, "Player died".to_owned()),
        ]
    );
    let rows: Vec<(i16, i16, String, i32, i32)> =
        sqlx::query_as("SELECT node_id, event_type, item, count, value FROM wealth_events")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows, vec![(10, 6, "bronze_axe".to_owned(), 1, 16)]);

    let groups = db.script_error_groups(1_700_000_000_000, 10).await.unwrap();
    assert_eq!(groups.len(), 1);
    let group = &groups[0];
    assert_eq!((group.count, group.players, group.line), (54, 1, 12));
    assert_eq!(group.npcs, ["goblin"]);
    assert_eq!(group.nodes, [10]);
    assert_eq!(
        (group.first_ms, group.last_ms),
        (1_800_000_000_000, 1_800_000_060_000)
    );
    assert!(
        db.script_error_groups(1_900_000_000_000, 10)
            .await
            .unwrap()
            .is_empty()
    );
    let records = db
        .script_error_records("[opnpc1,man]", 12, "Stack underflow", 10)
        .await
        .unwrap();
    assert_eq!(records.len(), 3);
    let on_player = records.iter().find(|r| r.player.is_some()).unwrap();
    assert_eq!(
        (on_player.replay_id, on_player.replay_ms, on_player.count),
        (Some(7), Some(1_500), 3)
    );
    assert_eq!(
        records
            .iter()
            .filter(|r| r.player.is_none() && r.npc.is_none())
            .count(),
        1
    );
    // The group shows the latest row's file and trace.
    let later = ScriptErrorLog {
        last_ms: 1_800_000_120_000,
        file: "man2.rs2".to_owned(),
        trace: "[proc,greet] - greet.rs2:9".to_owned(),
        ..script_error(None, None, 1)
    };
    db.record_logs(
        10,
        &LogBatch {
            script_errors: vec![later],
            ..LogBatch::default()
        },
    )
    .await
    .unwrap();
    let group = &db.script_error_groups(1_700_000_000_000, 10).await.unwrap()[0];
    assert_eq!(
        (group.file.as_str(), group.trace.as_str(), group.count),
        ("man2.rs2", "[proc,greet] - greet.rs2:9", 55)
    );
    // Old ones are pruned, a batch at a time.
    sqlx::query("UPDATE script_errors SET last_at = now() - interval '40 days' WHERE count <> 50")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.prune_script_errors(30, 2).await.unwrap(), 3);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM script_errors")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn logout_is_reported_to_other_worlds(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    let left = |node| {
        let db = db.clone();
        async move {
            db.find_credentials(42, node)
                .await
                .unwrap()
                .unwrap()
                .left_other_world_ms
        }
    };
    // Never logged out.
    assert_eq!(left(1).await, None);

    db.claim_session(42, 1, 60).await.unwrap();
    assert_eq!(
        db.store_logout_save(42, 1, &save()).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(db.load_save(42).await.unwrap().unwrap(), save());
    // The same world doesn't count; another world sees a fresh logout.
    assert_eq!(left(1).await, None);
    assert!(left(2).await.unwrap() < 5_000);

    sqlx::query("UPDATE players SET last_logout_at = now() - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(left(2).await.unwrap() >= 60_000);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn save_requires_a_player(pool: PgPool) {
    let db = Db::from_pool(pool);
    assert_eq!(
        db.store_save(42, 1, &save()).await.unwrap(),
        SaveResult::Unregistered
    );
    assert_eq!(
        db.store_logout_save(42, 1, &save()).await.unwrap(),
        SaveResult::Unregistered
    );
    assert_eq!(
        db.claim_session(42, 1, 60).await.unwrap(),
        Claim::Unregistered
    );
    assert!(db.load_save(42).await.unwrap().is_none());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn save_round_trips_and_overwrites(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    // Registered but never saved: the engine applies new-player defaults.
    assert_eq!(db.claim_session(42, 1, 60).await.unwrap(), claimed(None));

    let first = save();
    assert_eq!(
        db.store_save(42, 1, &first).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(db.load_save(42).await.unwrap().unwrap(), first);

    let second = PlayerSave {
        x: 3094,
        playtime: 600,
        inv_types: vec![],
        inv_slots: vec![],
        inv_objs: vec![],
        inv_counts: vec![],
        ..first
    };
    assert_eq!(
        db.store_save(42, 1, &second).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(db.load_save(42).await.unwrap().unwrap(), second);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn only_the_owning_world_saves(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    // Nobody owns the session: every save is refused.
    assert_eq!(
        db.store_save(42, 1, &save()).await.unwrap(),
        SaveResult::NotOwner
    );

    db.claim_session(42, 1, 60).await.unwrap();
    // World 1 is alive (fresh heartbeat), so world 2 can't claim or save.
    db.report_world_status(1, 1, false).await.unwrap();
    assert_eq!(
        db.claim_session(42, 2, 60).await.unwrap(),
        Claim::Busy { node: 1 }
    );
    assert_eq!(
        db.store_save(42, 2, &save()).await.unwrap(),
        SaveResult::NotOwner
    );
    assert_eq!(
        db.store_logout_save(42, 2, &save()).await.unwrap(),
        SaveResult::NotOwner
    );
    assert!(db.load_save(42).await.unwrap().is_none());

    // The logout save ends the session; world 2 then claims and sees it.
    assert_eq!(
        db.store_logout_save(42, 1, &save()).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(
        db.store_save(42, 1, &save()).await.unwrap(),
        SaveResult::NotOwner
    );
    assert_eq!(
        db.claim_session(42, 2, 60).await.unwrap(),
        claimed(Some(save()))
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn dead_worlds_lose_their_sessions(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.claim_session(42, 1, 60).await.unwrap();
    db.report_world_status(1, 1, false).await.unwrap();

    sqlx::query("UPDATE world_status SET updated_at = now() - interval '2 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        db.claim_session(42, 2, 60).await.unwrap(),
        Claim::Claimed {
            save: None,
            took_over: Some(1),
            chat_filters: [0; 3],
        }
    );
    // The dead world's late saves are refused.
    assert_eq!(
        db.store_save(42, 1, &save()).await.unwrap(),
        SaveResult::NotOwner
    );
    assert_eq!(
        db.store_save(42, 2, &save()).await.unwrap(),
        SaveResult::Stored
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn sessions_are_released_and_reconciled(pool: PgPool) {
    let db = Db::from_pool(pool);
    for hash in [1, 2, 3, 4] {
        db.create_player(&player(hash)).await.unwrap();
        db.claim_session(hash, 1, 60).await.unwrap();
    }
    db.report_world_status(1, 1, false).await.unwrap();

    assert!(db.release_session(4, 1).await.unwrap());
    assert!(!db.release_session(4, 1).await.unwrap());
    // Only the owner can release.
    assert!(!db.release_session(3, 2).await.unwrap());

    // 1 is online, 2 is mid-login, 3 was leaked; 4 was taken by world 2.
    db.claim_session(4, 2, 60).await.unwrap();
    let fixed = db.reconcile_sessions(1, &[1, 4], &[2]).await.unwrap();
    assert_eq!(
        fixed,
        Reconciled {
            released: vec![3],
            lost: vec![4],
        }
    );
    assert_eq!(
        db.store_save(1, 1, &save()).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(
        db.store_save(3, 1, &save()).await.unwrap(),
        SaveResult::NotOwner
    );

    // A restart ends everything the world still owned, as a logout, except
    // players with data still on its disk.
    assert_eq!(db.release_node_sessions(1, &[2]).await.unwrap(), 1);
    assert_eq!(
        db.store_save(2, 1, &save()).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(db.release_node_sessions(1, &[]).await.unwrap(), 1);
    assert_eq!(
        db.store_save(1, 1, &save()).await.unwrap(),
        SaveResult::NotOwner
    );
    let creds = db.find_credentials(1, 2).await.unwrap().unwrap();
    assert!(creds.left_other_world_ms.is_some());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn imports_only_fill_an_empty_offline_player(pool: PgPool) {
    let db = Db::from_pool(pool);
    assert!(!db.import_save(42, &save()).await.unwrap());
    db.create_player(&player(42)).await.unwrap();
    assert!(db.import_save(42, &save()).await.unwrap());
    // Never over an existing save.
    assert!(!db.import_save(42, &PlayerSave::default()).await.unwrap());
    assert_eq!(db.load_save(42).await.unwrap().unwrap(), save());

    db.create_player(&player(43)).await.unwrap();
    db.claim_session(43, 1, 60).await.unwrap();
    assert!(!db.import_save(43, &save()).await.unwrap());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn login_attempts_are_counted_before_they_are_checked(pool: PgPool) {
    let db = Db::from_pool(pool);
    let ip: IpAddr = "203.0.113.7".parse().unwrap();
    // All at once, as if checked in parallel: no more than 5 get through
    // (fewer, even none, when refused ones are counted for a moment), and
    // no more after them.
    let mut claims = JoinSet::new();
    for _ in 0..20 {
        let db = db.clone();
        claims.spawn(async move { db.claim_login_attempt(ip, 60, 5).await.unwrap() });
    }
    let mut held: Vec<_> = claims.join_all().await.into_iter().flatten().collect();
    assert!(held.len() <= 5, "{}", held.len());
    while let Some(attempt) = db.claim_login_attempt(ip, 60, 5).await.unwrap() {
        held.push(attempt);
    }
    assert_eq!(held.len(), 5);
    // The refused ones don't count, and a right one is taken back.
    assert_eq!(db.recent_login_failures(ip, 60).await.unwrap(), 5);
    db.forgive_login_attempt(held.pop().unwrap()).await.unwrap();
    assert_eq!(db.recent_login_failures(ip, 60).await.unwrap(), 4);
    assert!(db.claim_login_attempt(ip, 60, 5).await.unwrap().is_some());
    assert!(db.claim_login_attempt(ip, 60, 5).await.unwrap().is_none());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn login_failures_are_counted_per_ip(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let ip: IpAddr = "203.0.113.7".parse().unwrap();
    let other: IpAddr = "2001:db8::1".parse().unwrap();
    for _ in 0..3 {
        db.record_login_failure(ip).await.unwrap();
    }
    db.record_login_failure(other).await.unwrap();
    assert_eq!(db.recent_login_failures(ip, 60).await.unwrap(), 3);
    assert_eq!(db.recent_login_failures(other, 60).await.unwrap(), 1);

    sqlx::query(
        "UPDATE login_failures SET at = now() - interval '2 minutes'
         WHERE ip = '203.0.113.7'::inet",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(db.recent_login_failures(ip, 60).await.unwrap(), 0);
    db.prune_login_failures(60).await.unwrap();
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM login_failures")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn registrations_are_counted_per_ip(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let ip: IpAddr = "203.0.113.7".parse().unwrap();
    let other: IpAddr = "2001:db8::1".parse().unwrap();

    for (hash, from) in [(1, Some(ip)), (2, Some(ip)), (3, Some(other)), (4, None)] {
        let new = NewPlayer {
            registration_ip: from,
            ..player(hash)
        };
        db.create_player(&new).await.unwrap();
    }
    let name = |n: &str| rs_db::validate_name(n).unwrap();
    assert!(
        db.name_taken(&PlayerName {
            hash: 1,
            ..name("Nobody")
        })
        .await
        .unwrap()
    );
    assert!(
        db.name_taken(&name("Test 2")).await.unwrap(),
        "another player's display name"
    );
    assert!(!db.name_taken(&name("Nobody")).await.unwrap());
    assert!(
        !db.create_player(&NewPlayer {
            name_hash: 98,
            display_name: "Test 3",
            ..player(98)
        })
        .await
        .unwrap(),
        "a registration can't take another player's display name"
    );
    assert_eq!(db.recent_registrations(ip, 1).await.unwrap(), 2);
    assert_eq!(db.recent_registrations(other, 1).await.unwrap(), 1);
    // IPv6 counts by /64, and IPv4 by the address alone.
    let neighbour: IpAddr = "2001:db8::ffff:1".parse().unwrap();
    let next_net: IpAddr = "2001:db8:0:1::1".parse().unwrap();
    assert_eq!(db.recent_registrations(neighbour, 1).await.unwrap(), 1);
    assert_eq!(db.recent_registrations(next_net, 1).await.unwrap(), 0);
    let next_ip: IpAddr = "203.0.113.8".parse().unwrap();
    assert_eq!(db.recent_registrations(next_ip, 1).await.unwrap(), 0);

    // Registrations older than the window don't count.
    sqlx::query("UPDATE players SET created_at = now() - interval '2 hours' WHERE name_hash = 1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.recent_registrations(ip, 1).await.unwrap(), 1);
    assert_eq!(db.recent_registrations(ip, 24).await.unwrap(), 2);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn news_pages_and_neighbours(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    assert_eq!(db.news_categories().await.unwrap().len(), 7);

    // Posts 1..=5 alternate categories 1 and 2.
    for i in 1..=5 {
        sqlx::query(
            "INSERT INTO news_posts (category_id, title, content, created_at)
             VALUES ($1, $2, '<b>hi</b>', '2004-03-01T12:00:00Z')",
        )
        .bind(if i % 2 == 1 { 1i16 } else { 2 })
        .bind(format!("post {i}"))
        .execute(&pool)
        .await
        .unwrap();
    }

    let all = db.news_page(None, 0, 3).await.unwrap();
    assert_eq!(all.iter().map(|p| p.id).collect::<Vec<_>>(), vec![5, 4, 3]);
    assert_eq!(all[0].short_date, "1-Mar-2004");
    assert_eq!(all[0].category_name, "Game Updates");

    let updates = db.news_page(Some(1), 1, 10).await.unwrap();
    assert_eq!(updates.iter().map(|p| p.id).collect::<Vec<_>>(), vec![3, 1]);

    let post = db.news_post(3).await.unwrap().unwrap();
    assert_eq!(post.long_date, "1st March 2004");
    assert_eq!((post.prev_id, post.next_id), (Some(1), Some(5)));
    let first = db.news_post(1).await.unwrap().unwrap();
    assert_eq!((first.prev_id, first.next_id), (None, Some(3)));
    assert!(db.news_post(99).await.unwrap().is_none());
}

#[sqlx::test(migrations = false)]
#[ignore = "needs DATABASE_URL"]
async fn schema_check_tracks_this_build(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let all: Vec<i64> = rs_db::MIGRATOR.iter().map(|m| m.version).collect();
    assert_eq!(db.pending_migrations().await.unwrap(), all);

    db.migrate().await.unwrap();
    assert!(db.pending_migrations().await.unwrap().is_empty());

    // A newer build's migration doesn't make this one stale.
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (99999, 'future', true, decode('00', 'hex'), 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(db.pending_migrations().await.unwrap().is_empty());

    sqlx::query("UPDATE _sqlx_migrations SET checksum = decode('00', 'hex') WHERE version = $1")
        .bind(all[0])
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.pending_migrations().await.is_err());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn world_status_goes_stale(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.report_world_status(10, 3, false).await.unwrap();
    db.report_world_status(11, 0, false).await.unwrap();
    // The latest heartbeat says whether it's in maintenance.
    db.report_world_status(10, 5, true).await.unwrap();
    sqlx::query(
        "UPDATE world_status SET updated_at = now() - interval '1 minute' WHERE node_id = 11",
    )
    .execute(&pool)
    .await
    .unwrap();

    let live = db.live_worlds(30).await.unwrap();
    assert_eq!(
        live,
        vec![WorldStatus {
            node_id: 10,
            players: 5,
            maintenance: true,
        }]
    );

    // A touch renews the heartbeat but keeps the player count.
    db.touch_world(11).await.unwrap();
    db.touch_world(12).await.unwrap();
    let mut live = db.live_worlds(30).await.unwrap();
    live.sort_by_key(|w| w.node_id);
    assert_eq!(
        live.iter()
            .map(|w| (w.node_id, w.players))
            .collect::<Vec<_>>(),
        vec![(10, 5), (11, 0), (12, 0)]
    );

    db.retire_world(10).await.unwrap();
    assert!(
        !db.live_worlds(30)
            .await
            .unwrap()
            .iter()
            .any(|w| w.node_id == 10)
    );
}

/// Registers a player and logs them in and out with these stats (XP x10,
/// indexed by stat id).
/// The player's rank on the Attack table.
async fn attack_rank(db: &Db, name_hash: u64) -> i64 {
    let ranks = db.player_hiscores(name_hash).await.unwrap().unwrap();
    ranks.rank(1).unwrap().rank
}

async fn ranked(db: &Db, name_hash: u64, name: &'static str, staff: i16, stats: &[(usize, i32)]) {
    db.create_player(&NewPlayer {
        display_name: name,
        staff_mod_level: staff,
        ..player(name_hash)
    })
    .await
    .unwrap();
    resave(db, name_hash, stats).await;
}

fn stats_save(stats: &[(usize, i32)]) -> PlayerSave {
    let mut all = vec![0; 21];
    for &(stat, xp) in stats {
        all[stat] = xp;
    }
    PlayerSave {
        stats: all,
        ..save()
    }
}

/// Logs a player in and out with these stats.
async fn resave(db: &Db, name_hash: u64, stats: &[(usize, i32)]) {
    db.claim_session(name_hash, 1, 60).await.unwrap();
    assert_eq!(
        db.store_logout_save(name_hash, 1, &stats_save(stats))
            .await
            .unwrap(),
        SaveResult::Stored
    );
}

fn names(page: &[rs_db::HiscoreEntry]) -> Vec<&str> {
    page.iter().map(|e| e.name.as_str()).collect()
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn hiscores_rank_saved_stats(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    // Attack 99 (13,034,431 XP) + Hitpoints 10.
    ranked(&db, 1, "Maxed", 0, &[(0, 130_344_310), (3, 11_540)]).await;
    // Attack 40 + Runecrafting 30.
    ranked(
        &db,
        2,
        "Middle",
        0,
        &[(0, 372_240), (3, 11_540), (20, 133_630)],
    )
    .await;
    // Same Attack as Middle, reached later.
    ranked(&db, 3, "Second", 0, &[(0, 372_240), (3, 11_540)]).await;
    // Never ranked: a J-Mod, and a banned player.
    ranked(&db, 4, "Jmod", 2, &[(0, 200_000_000)]).await;
    ranked(&db, 5, "Banned", 0, &[(0, 200_000_000)]).await;
    sqlx::query("UPDATE players SET banned_until = now() + interval '1 day' WHERE name_hash = 5")
        .execute(&pool)
        .await
        .unwrap();

    let attack = db.hiscores_page(1, 0, 10).await.unwrap();
    assert_eq!(names(&attack), ["Maxed", "Middle", "Second"]);
    assert_eq!(
        (attack[0].rank, attack[0].level, attack[0].xp),
        (1, 99, 13_034_431)
    );
    assert_eq!(db.hiscores_count(1).await.unwrap(), 3);

    // Overall: total level over every skill (untrained ones count as 1).
    let skills = HISCORE_CATEGORIES.len() as i16 - 1;
    let overall = db.hiscores_page(0, 0, 10).await.unwrap();
    assert_eq!(names(&overall), ["Maxed", "Middle", "Second"]);
    assert_eq!(overall[0].level, 99 + 10 + (skills - 2));
    assert_eq!(overall[1].level, 40 + 10 + 30 + (skills - 3));

    // Untrained skills aren't ranked.
    assert_eq!(
        names(&db.hiscores_page(21, 0, 10).await.unwrap()),
        ["Middle"]
    );
    let second = db.player_hiscores(3).await.unwrap().unwrap();
    assert_eq!(second.name, "Second");
    assert_eq!(second.rank(1).unwrap().rank, 3);
    assert!(second.rank(21).is_none());

    // Saving unchanged XP keeps your place; gaining XP moves you.
    resave(&db, 2, &[(0, 372_240), (3, 11_540), (20, 133_630)]).await;
    assert_eq!(
        db.player_hiscores(2)
            .await
            .unwrap()
            .unwrap()
            .rank(1)
            .unwrap()
            .rank,
        2
    );
    resave(&db, 3, &[(0, 372_241), (3, 11_540)]).await;
    assert_eq!(
        db.player_hiscores(3)
            .await
            .unwrap()
            .unwrap()
            .rank(1)
            .unwrap()
            .rank,
        2
    );

    // An autosave doesn't touch the hiscores; the logout save does.
    db.claim_session(2, 1, 60).await.unwrap();
    let more = stats_save(&[(0, 130_344_310), (3, 11_540), (20, 133_630)]);
    assert_eq!(
        db.store_save(2, 1, &more).await.unwrap(),
        SaveResult::Stored
    );
    let middle = db.player_hiscores(2).await.unwrap().unwrap();
    assert_eq!(middle.rank(1).unwrap().rank, 3);
    assert_eq!(
        db.store_logout_save(2, 1, &more).await.unwrap(),
        SaveResult::Stored
    );
    let middle = db.player_hiscores(2).await.unwrap().unwrap();
    assert_eq!(middle.rank(1).unwrap().rank, 2);

    assert!(db.player_hiscores(4).await.unwrap().is_none());
    assert!(db.player_hiscores(5).await.unwrap().is_none());
    assert!(db.player_hiscores(99).await.unwrap().is_none());

    // Paging carries the absolute rank.
    let tail = db.hiscores_page(1, 1, 10).await.unwrap();
    assert_eq!(tail.iter().map(|e| e.rank).collect::<Vec<_>>(), [2, 3]);
}

/// From 2011 a skill's table starts at level 30, as runescape.com's did; the
/// earlier sites rank any trained skill. Overall has no floor.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn hiscores_rank_skills_from_their_floor(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    // Attack 30 (13,363 XP) and Defence 29 (12,031 XP).
    ranked(
        &db,
        1,
        "Thirty",
        0,
        &[(0, 133_630), (1, 120_310), (3, 11_540)],
    )
    .await;
    assert_eq!(
        names(&db.hiscores_page(1, 0, 10).await.unwrap()),
        ["Thirty"]
    );
    let defence = db.hiscores_page(2, 0, 10).await.unwrap();
    let ranks = db.player_hiscores(1).await.unwrap().unwrap();
    assert!(ranks.rank(0).is_some());
    assert!(ranks.rank(1).is_some());
    if MIN_RANKED_LEVEL == 30 {
        assert!(defence.is_empty());
        assert_eq!(db.hiscores_count(2).await.unwrap(), 0);
        assert!(ranks.rank(2).is_none());
    } else {
        assert_eq!(names(&defence), ["Thirty"]);
        assert_eq!(ranks.rank(2).unwrap().rank, 1);
    }
}

/// The migration's SQL backfill builds the same rows a save does. It knows
/// the 2004 skills only, as the database it ran on held 2004 saves.
#[cfg(before_647)]
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn hiscores_backfill_matches_saves(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    ranked(
        &db,
        1,
        "Maxed",
        0,
        &[(0, 130_344_310), (3, 11_540), (20, 2_000_000_000)],
    )
    .await;
    ranked(&db, 2, "Fresh", 0, &[(3, 11_540)]).await;
    ranked(
        &db,
        3,
        "Odd",
        0,
        &[(0, 830), (17, 99_999), (18, 5_000), (19, 5_000)],
    )
    .await;

    let rows = "SELECT player_id, category, level, xp FROM hiscores ORDER BY 1, 2";
    let saved: Vec<(i64, i16, i16, i64)> = sqlx::query_as(rows).fetch_all(&pool).await.unwrap();
    assert_eq!(saved.len(), 3 * 20);

    let migration = include_str!("../migrations/0005_hiscores.sql");
    let backfill = &migration[migration.find("WITH skills").unwrap()..];
    sqlx::query("DELETE FROM hiscores")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(backfill).execute(&pool).await.unwrap();
    let backfilled: Vec<(i64, i16, i16, i64)> =
        sqlx::query_as(rows).fetch_all(&pool).await.unwrap();
    assert_eq!(backfilled, saved);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn replays_are_started_and_stored_together(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    let replay = |id, name_hash| NewReplay {
        id,
        name_hash,
        node_id: 10,
        revision: "289".into(),
    };
    // The unregistered player's isn't started.
    let started = db
        .start_replays(&[replay(1, 42), replay(2, 42), replay(3, 7)])
        .await
        .unwrap();
    assert_eq!(started, 2);

    let chunk = |seq, data: &[u8]| ReplayChunk {
        seq,
        start_ms: seq * 30_000,
        end_ms: (seq + 1) * 30_000,
        data: data.to_vec(),
    };
    let report = |score, flags: &[&str]| ReplayReport {
        score,
        flags: flags.iter().map(|&f| f.to_owned()).collect(),
        stats: "{}".into(),
    };
    db.store_replays(&[
        ReplayStore {
            id: 1,
            chunks: vec![chunk(0, b"ab"), chunk(1, b"cde")],
            duration_ms: 60_000,
            report: Some(report(40, &["no_heartbeat", "anti_afk"])),
            ended: false,
            complete: true,
            activity: Some(vec![0b101]),
        },
        ReplayStore {
            id: 2,
            chunks: vec![chunk(0, b"x")],
            duration_ms: 30_000,
            report: Some(report(0, &[])),
            ended: true,
            complete: false,
            activity: None,
        },
        // Not started: dropped.
        ReplayStore {
            id: 3,
            chunks: vec![chunk(0, b"y")],
            ..ReplayStore::default()
        },
    ])
    .await
    .unwrap();
    // No verdict and no chunks: only the duration moves.
    db.store_replays(&[ReplayStore {
        id: 1,
        duration_ms: 61_000,
        complete: true,
        ..ReplayStore::default()
    }])
    .await
    .unwrap();
    // The activity kept is the last sent.
    let activity: Option<Vec<u8>> = sqlx::query_scalar("SELECT activity FROM replays WHERE id = 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(activity, Some(vec![0b101]));

    let one = db.replay(1).await.unwrap().unwrap();
    assert_eq!((one.duration_ms, one.bytes, one.score), (61_000, 5, 40));
    assert_eq!(one.flags, ["no_heartbeat", "anti_afk"]);
    assert!(one.ended_ms.is_none() && one.complete);
    let chunks = db.replay_chunks(1).await.unwrap();
    assert_eq!(
        chunks.iter().map(|c| c.data.as_slice()).collect::<Vec<_>>(),
        [b"ab".as_slice(), b"cde"]
    );
    let two = db.replay(2).await.unwrap().unwrap();
    assert!(two.flags.is_empty() && two.ended_ms.is_some() && !two.complete);
    assert!(db.replay(3).await.unwrap().is_none());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn replays_store_list_and_prune(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let replay = |id, name_hash| NewReplay {
        id,
        name_hash,
        node_id: 10,
        revision: "289".into(),
    };
    // Only registered players are recorded.
    assert!(!db.start_replay(&replay(1, 42)).await.unwrap());
    db.create_player(&player(42)).await.unwrap();
    assert!(db.start_replay(&replay(1, 42)).await.unwrap());
    assert!(db.start_replay(&replay(2, 42)).await.unwrap());

    let chunk = |seq, data: &[u8]| ReplayChunk {
        seq,
        start_ms: seq * 30_000,
        end_ms: (seq + 1) * 30_000,
        data: data.to_vec(),
    };
    let clean = ReplayReport::default();
    db.store_replay(
        1,
        Some(&chunk(0, b"abc")),
        30_000,
        Some(&clean),
        false,
        true,
    )
    .await
    .unwrap();
    let flagged = ReplayReport {
        score: 40,
        flags: vec!["no_heartbeat".into()],
        stats: "{}".into(),
    };
    db.store_replay(
        1,
        Some(&chunk(1, b"defg")),
        41_000,
        Some(&flagged),
        false,
        true,
    )
    .await
    .unwrap();
    // No verdict with it: the last one stays.
    db.store_replay(1, None, 41_000, None, true, true)
        .await
        .unwrap();
    // A chunk for a recording that isn't there is dropped.
    db.store_replay(99, Some(&chunk(0, b"x")), 1, Some(&clean), true, true)
        .await
        .unwrap();

    let one = db.replay(1).await.unwrap().unwrap();
    assert_eq!(one.player, player(42).display_name);
    assert_eq!((one.duration_ms, one.bytes, one.score), (41_000, 7, 40));
    assert_eq!(one.flags, ["no_heartbeat"]);
    assert!(one.ended_ms.is_some() && one.complete);
    let chunks = db.replay_chunks(1).await.unwrap();
    assert_eq!(
        chunks.iter().map(|c| c.data.as_slice()).collect::<Vec<_>>(),
        [b"abc".as_slice(), b"defg"]
    );

    assert_eq!(
        db.replays(Some(42), false, None, None, 10)
            .await
            .unwrap()
            .len(),
        2
    );
    let only_flagged = db.replays(None, true, None, None, 10).await.unwrap();
    assert_eq!(only_flagged.iter().map(|r| r.id).collect::<Vec<_>>(), [1]);

    sqlx::query("UPDATE replays SET started_at = now() - interval '8 days' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.prune_replays(7, 100).await.unwrap(), 1);
    assert!(db.replay(1).await.unwrap().is_none());
    assert!(db.replay_chunks(1).await.unwrap().is_empty());
    assert!(db.replay(2).await.unwrap().is_some());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn only_the_newest_sessions_played_are_read(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    for id in 1..=3 {
        db.start_replay(&NewReplay {
            id,
            name_hash: 42,
            node_id: 10,
            revision: "289".into(),
        })
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE replays SET started_at = now() - id * interval '1 hour', duration_ms = id,
                stats = '{\"endReason\":\"kick\",\"returnMs\":' || id || '}'",
    )
    .execute(&pool)
    .await
    .unwrap();
    let played = db.played_since(42, 0, 2).await.unwrap();
    // The newest two (ids 2 and 1), oldest first.
    assert_eq!(
        played.iter().map(|p| p.duration_ms).collect::<Vec<_>>(),
        [2, 1]
    );
    assert_eq!(played[0].end_reason.as_deref(), Some("kick"));
    assert_eq!(played[0].return_ms, Some(2));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn replays_compact_once_over(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    for id in [1, 2, 3, 4] {
        let replay = NewReplay {
            id,
            name_hash: 42,
            node_id: if id == 4 { 11 } else { 10 },
            revision: "289".into(),
        };
        db.start_replay(&replay).await.unwrap();
    }
    let chunk = |seq, data: &[u8]| ReplayChunk {
        seq,
        start_ms: seq * 30_000,
        end_ms: (seq + 1) * 30_000,
        data: data.to_vec(),
    };
    let clean = ReplayReport::default();
    for id in [1, 2, 4] {
        for (seq, data) in [(0, b"abc".as_slice()), (2, b"defg")] {
            db.store_replay(
                id,
                Some(&chunk(seq, data)),
                90_000,
                Some(&clean),
                seq == 2,
                true,
            )
            .await
            .unwrap();
        }
    }
    // Still going on (3), over too recently (2) or another world's (4):
    // left alone.
    db.store_replay(3, Some(&chunk(0, b"x")), 1, Some(&clean), false, true)
        .await
        .unwrap();
    db.store_replay(3, Some(&chunk(1, b"y")), 2, Some(&clean), false, true)
        .await
        .unwrap();
    sqlx::query("UPDATE replays SET ended_at = now() - interval '10 minutes' WHERE id IN (1, 4)")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.replays_to_compact(10, 300, 10).await.unwrap(), [1]);

    let whole = ReplayChunk {
        seq: 0,
        start_ms: 0,
        end_ms: 90_000,
        data: b"ab".to_vec(),
    };
    db.compact_replay(1, 2, &whole).await.unwrap();
    let chunks = db.replay_chunks(1).await.unwrap();
    assert_eq!(chunks.len(), 1);
    assert_eq!((chunks[0].seq, chunks[0].end_ms), (0, 90_000));
    assert_eq!(chunks[0].data, b"ab");
    assert_eq!(db.replay(1).await.unwrap().unwrap().bytes, 2);
    assert_eq!(db.replay_bytes(1).await.unwrap(), 2);
    assert_eq!(db.replay_bytes(99).await.unwrap(), 0);
    assert!(db.replays_to_compact(10, 300, 10).await.unwrap().is_empty());

    // A world that stopped without ending its recording: compacted after an
    // hour without a chunk.
    sqlx::query("UPDATE replays SET updated_at = now() - interval '2 hours' WHERE id = 3")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.replays_to_compact(10, 300, 10).await.unwrap(), [3]);
    db.skip_compacting(3).await.unwrap();
    assert!(db.replays_to_compact(10, 300, 10).await.unwrap().is_empty());

    // A chunk stored after compacting: compacted again.
    db.store_replay(1, Some(&chunk(3, b"h")), 120_000, Some(&clean), true, true)
        .await
        .unwrap();
    sqlx::query("UPDATE replays SET ended_at = now() - interval '10 minutes' WHERE id = 1")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.replays_to_compact(10, 300, 10).await.unwrap(), [1]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn old_logs_are_pruned(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    let chat = || ChatLog {
        name_hash: 42,
        channel: 0,
        to_name_hash: None,
        x: 3222,
        z: 3218,
        y: 0,
        message: "hi".to_owned(),
    };
    let session = |event_type| SessionLog {
        name_hash: 42,
        x: 3222,
        z: 3218,
        y: 0,
        event_type,
        event: "event".to_owned(),
    };
    let wealth = || WealthEvent {
        name_hash: 42,
        x: 3222,
        z: 3218,
        y: 0,
        event_type: transfer::DROP,
        item: "coins".to_owned(),
        count: 1,
        value: 1,
        counterpart: None,
    };
    let batch = || LogBatch {
        chat: vec![chat(), chat(), chat()],
        sessions: vec![session(0), session(log_type::STAFF_COMMAND)],
        wealth: vec![wealth(), wealth()],
        script_errors: Vec::new(),
    };
    db.record_logs(10, &batch()).await.unwrap();
    for sql in [
        "UPDATE chat_logs SET created_at = now() - interval '100 days'",
        "UPDATE session_logs SET created_at = now() - interval '100 days'",
        "UPDATE wealth_events SET created_at = now() - interval '100 days'",
    ] {
        sqlx::query(sql).execute(&pool).await.unwrap();
    }
    db.record_logs(10, &batch()).await.unwrap();

    // A row at a time, so every table takes a few deletes.
    assert_eq!(db.prune_logs(90, 1).await.unwrap(), 3 + 1 + 2);
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM chat_logs), (SELECT count(*) FROM session_logs),
                (SELECT count(*) FROM wealth_events)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    // The old staff command is kept.
    assert_eq!(counts, (3, 3, 2));
    assert_eq!(db.prune_logs(90, 1).await.unwrap(), 0);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn moderation_reasons_are_logged(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(7)
    })
    .await
    .unwrap();
    let ban = ModAction::Ban { hours: 48 };
    assert!(
        db.moderate(42, 2, 7, ban, Some(" Macroing (offence 1) "), 10)
            .await
            .unwrap()
    );
    assert!(
        db.moderate(42, 2, 7, ModAction::Unban, Some("  "), 10)
            .await
            .unwrap()
    );
    let history = db
        .moderation_history(Some(7), None, None, 10)
        .await
        .unwrap();
    let reasons: Vec<Option<&str>> = history.iter().map(|m| m.reason.as_deref()).collect();
    assert_eq!(reasons, [None, Some("Macroing (offence 1)")]);
    let by = |moderator| db.moderation_history(None, Some(moderator), None, 10);
    assert_eq!(by(42).await.unwrap().len(), 2);
    assert!(by(7).await.unwrap().is_empty());
}

/// Moves every login back a day, and each address's and install's latest
/// login with them.
async fn logins_a_day_ago(pool: &PgPool) {
    for sql in [
        "UPDATE login_logs SET created_at = now() - interval '1 day'",
        "UPDATE login_ips SET last_at = now() - interval '1 day'",
        "UPDATE login_uids SET last_at = now() - interval '1 day'",
    ] {
        sqlx::query(sql).execute(pool).await.unwrap();
    }
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn logins_link_accounts_by_address(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let a: IpAddr = "203.0.113.7".parse().unwrap();
    let b: IpAddr = "2001:db8::1".parse().unwrap();
    let c: IpAddr = "198.51.100.2".parse().unwrap();
    // 1 registered from a; 4 registered from a but never logged in.
    for (hash, from) in [(1, Some(a)), (2, None), (3, None), (4, Some(a)), (5, None)] {
        db.create_player(&NewPlayer {
            staff_mod_level: 0,
            registration_ip: from,
            ..player(hash)
        })
        .await
        .unwrap();
    }
    for (hash, ip) in [(1, a), (1, a), (2, a), (2, b), (3, b), (5, c), (99, c)] {
        db.record_login(hash, 10, ip, None, &LoginDevice::default(), None)
            .await
            .unwrap();
    }

    let addresses = db.login_addresses(1, 10).await.unwrap();
    assert_eq!(addresses.len(), 1);
    assert_eq!(
        (addresses[0].ip.as_str(), addresses[0].logins),
        ("203.0.113.7", 2)
    );
    // 2 logged in from it and 4 registered from it.
    assert_eq!(addresses[0].others, 2);

    let names = |links: Vec<rs_db::LinkedAccount>| {
        let mut names: Vec<(i64, Vec<String>)> =
            links.into_iter().map(|l| (l.logins, l.shared)).collect();
        names.sort();
        names
    };
    // 1 shares a with 2 (a login) and 4 (a registration); not 3, who only
    // shares b with 2.
    assert_eq!(
        names(db.linked_accounts(1, 10).await.unwrap()),
        vec![
            (0, vec!["203.0.113.7".to_owned()]),
            (1, vec!["203.0.113.7".to_owned()]),
        ]
    );
    assert_eq!(db.linked_accounts(2, 10).await.unwrap().len(), 3);
    assert!(db.linked_accounts(5, 10).await.unwrap().is_empty());

    // Bans show on the linked account.
    sqlx::query("UPDATE players SET banned_until = now() + interval '1 day' WHERE name_hash = 3")
        .execute(&pool)
        .await
        .unwrap();
    let banned = db.linked_accounts(2, 10).await.unwrap();
    assert_eq!(
        banned
            .iter()
            .filter(|l| l.banned_until_ms.is_some())
            .count(),
        1
    );

    // Old logins are pruned, and the links only they made.
    assert_eq!(db.linked_accounts(3, 10).await.unwrap().len(), 1);
    for sql in [
        "UPDATE login_logs SET created_at = now() - interval '200 days' WHERE ip = $1::inet",
        "UPDATE login_ips SET last_at = now() - interval '200 days' WHERE ip = $1::inet",
    ] {
        sqlx::query(sql)
            .bind(b.to_string())
            .execute(&pool)
            .await
            .unwrap();
    }
    assert_eq!(db.prune_login_logs(180, 1).await.unwrap(), 2);
    assert!(db.login_addresses(3, 10).await.unwrap().is_empty());
    assert!(db.linked_accounts(3, 10).await.unwrap().is_empty());
    assert_eq!(db.login_addresses(1, 10).await.unwrap().len(), 1);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn logins_link_accounts_by_client(pool: PgPool) {
    let db = Db::from_pool(pool);
    let home: IpAddr = "203.0.113.7".parse().unwrap();
    let vpn: IpAddr = "198.51.100.2".parse().unwrap();
    let cafe: IpAddr = "192.0.2.9".parse().unwrap();
    const NAMES: [&str; 4] = ["One", "Two", "Three", "Four"];
    for (hash, name) in (1..).zip(NAMES) {
        db.create_player(&NewPlayer {
            display_name: name,
            ..player(hash)
        })
        .await
        .unwrap();
    }
    // 2 shares 1's install from another address; 3 shares both; 4 nothing.
    for (hash, ip, uid) in [
        (1, home, Some(77)),
        (2, vpn, Some(77)),
        (2, vpn, Some(77)),
        (3, home, Some(77)),
        (4, cafe, Some(88)),
        (4, home, None),
    ] {
        db.record_login(hash, 10, ip, uid, &LoginDevice::default(), None)
            .await
            .unwrap();
    }
    let links = db.linked_accounts(1, 10).await.unwrap();
    let by_name = |hash: usize| {
        links
            .iter()
            .find(|l| l.display_name == NAMES[hash - 1])
            .map(|l| (l.shared.clone(), l.shared_clients, l.logins))
    };
    // 3 shares the most, so it comes first.
    assert_eq!(links[0].display_name, "Three", "{links:?}");
    assert_eq!(by_name(3), Some((vec!["203.0.113.7".to_owned()], 1, 1)));
    assert_eq!(by_name(2), Some((Vec::new(), 1, 2)));
    // 4 only shares the address; its own install doesn't count.
    assert_eq!(by_name(4), Some((vec!["203.0.113.7".to_owned()], 0, 1)));
    // No uid links nobody.
    assert!(
        db.linked_accounts(4, 10)
            .await
            .unwrap()
            .iter()
            .all(|l| l.shared_clients == 0)
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn devices_group_logins_with_their_addresses(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for (hash, name) in [(1, "One"), (2, "Two")] {
        db.create_player(&NewPlayer {
            display_name: name,
            ..player(hash)
        })
        .await
        .unwrap();
    }
    let home: IpAddr = "203.0.113.7".parse().unwrap();
    let work: IpAddr = "198.51.100.2".parse().unwrap();
    let phone = LoginDevice {
        web: true,
        user_agent: Some("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)".into()),
        platform: None,
        language: Some("en-GB".into()),
        touch: true,
        ..LoginDevice::default()
    };
    let desktop = LoginDevice::default();
    for (hash, ip, uid, device) in [
        (1, home, Some(5), &phone),
        (1, work, Some(5), &phone),
        (1, home, None, &desktop),
        // 2 borrows 1's phone.
        (2, home, Some(5), &phone),
    ] {
        db.record_login(hash, 10, ip, uid, device, None)
            .await
            .unwrap();
    }
    let mut devices = db.login_devices(1, 10).await.unwrap();
    devices.sort_by_key(|d| d.logins);
    assert_eq!(devices.len(), 2, "{devices:?}");
    let (desk, mobile) = (&devices[0], &devices[1]);
    assert_eq!((desk.web, desk.uid, desk.others), (Some(false), None, 0));
    assert_eq!(desk.ips, ["203.0.113.7"]);
    assert_eq!(
        (mobile.web, mobile.touch, mobile.uid),
        (Some(true), true, Some(5))
    );
    assert_eq!((mobile.logins, mobile.addresses, mobile.others), (2, 2, 1));
    assert_eq!(mobile.language.as_deref(), Some("en-GB"));
    let mut ips = mobile.ips.clone();
    ips.sort();
    assert_eq!(ips, ["198.51.100.2", "203.0.113.7"]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn crowded_addresses_link_nobody(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let last = 2 + CROWDED_ADDRESS as u64;
    for hash in 1..=last {
        let name = format!("Player {hash}");
        db.create_player(&NewPlayer {
            display_name: &name,
            staff_mod_level: if hash == 1 { 2 } else { 0 },
            ..player(hash)
        })
        .await
        .unwrap();
    }
    let ip = IpAddr::from([203, 0, 113, 1]);
    let device = LoginDevice::default();
    db.record_login(2, 10, ip, None, &device, None)
        .await
        .unwrap();
    logins_a_day_ago(&pool).await;
    assert!(
        db.moderate(1, 2, 2, ModAction::Ban { hours: 48 }, Some("Botting"), 10)
            .await
            .unwrap()
    );
    // As many accounts as an address may have, the banned one among them:
    // every other one linked to it.
    for hash in 3..last {
        db.record_login(hash, 10, ip, None, &device, None)
            .await
            .unwrap();
    }
    let evasion = db.ban_evasion(7, 0, 50).await.unwrap();
    assert_eq!(evasion.len(), CROWDED_ADDRESS as usize - 1);
    assert_eq!(db.banned_links(3).await.unwrap().len(), 1);
    assert_eq!(
        db.link_between(2, 3).await.unwrap().as_deref(),
        Some("address")
    );
    assert_eq!(
        db.link_chain(2, 1, 50).await.unwrap().len(),
        CROWDED_ADDRESS as usize - 1
    );
    assert_eq!(
        db.linked_accounts(3, 50).await.unwrap().len(),
        CROWDED_ADDRESS as usize - 1
    );

    // One more and it's crowded: nobody is linked through it.
    db.record_login(last, 10, ip, None, &device, None)
        .await
        .unwrap();
    assert!(db.ban_evasion(7, 0, 50).await.unwrap().is_empty());
    assert!(db.banned_links(3).await.unwrap().is_empty());
    assert_eq!(db.link_between(2, 3).await.unwrap(), None);
    assert!(db.link_chain(2, 1, 50).await.unwrap().is_empty());
    assert!(db.linked_accounts(3, 50).await.unwrap().is_empty());
    // It still says how many share it.
    assert_eq!(
        db.login_addresses(3, 10).await.unwrap()[0].others,
        CROWDED_ADDRESS
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn crowded_browsers_link_nobody(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let last = 2 + CROWDED_BROWSER as u64;
    for hash in 1..=last {
        let name = format!("Player {hash}");
        db.create_player(&NewPlayer {
            display_name: &name,
            staff_mod_level: if hash == 1 { 2 } else { 0 },
            ..player(hash)
        })
        .await
        .unwrap();
    }
    // Each from an address of its own, on one browser.
    let ip = |hash: u64| IpAddr::from([10, 0, (hash >> 8) as u8, hash as u8]);
    let device = LoginDevice::default();
    db.record_login(2, 10, ip(2), Some(77), &device, None)
        .await
        .unwrap();
    logins_a_day_ago(&pool).await;
    assert!(
        db.moderate(1, 2, 2, ModAction::Ban { hours: 48 }, Some("Botting"), 10)
            .await
            .unwrap()
    );
    for hash in 3..last {
        db.record_login(hash, 10, ip(hash), Some(77), &device, None)
            .await
            .unwrap();
    }
    let evasion = db.ban_evasion(7, 0, 50).await.unwrap();
    assert_eq!(evasion.len(), CROWDED_BROWSER as usize - 1);
    assert!(evasion.iter().all(|e| e.via == "browser"));
    assert_eq!(db.banned_links(3).await.unwrap().len(), 1);
    assert_eq!(
        db.link_between(2, 3).await.unwrap().as_deref(),
        Some("browser")
    );
    assert_eq!(
        db.link_chain(2, 1, 50).await.unwrap().len(),
        CROWDED_BROWSER as usize - 1
    );
    assert_eq!(
        db.linked_accounts(3, 50).await.unwrap().len(),
        CROWDED_BROWSER as usize - 1
    );

    db.record_login(last, 10, ip(last), Some(77), &device, None)
        .await
        .unwrap();
    assert!(db.ban_evasion(7, 0, 50).await.unwrap().is_empty());
    assert!(db.banned_links(3).await.unwrap().is_empty());
    assert_eq!(db.link_between(2, 3).await.unwrap(), None);
    assert!(db.link_chain(2, 1, 50).await.unwrap().is_empty());
    assert!(db.linked_accounts(3, 50).await.unwrap().is_empty());
    assert_eq!(
        db.login_devices(3, 10).await.unwrap()[0].others,
        CROWDED_BROWSER
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn others_are_counted_only_so_far(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let ip = IpAddr::from([203, 0, 113, 9]);
    let device = LoginDevice::default();
    for hash in 1..=MAX_OTHERS as u64 + 3 {
        let name = format!("Player {hash}");
        db.create_player(&NewPlayer {
            display_name: &name,
            ..player(hash)
        })
        .await
        .unwrap();
        db.record_login(hash, 10, ip, Some(5), &device, None)
            .await
            .unwrap();
    }
    assert_eq!(
        db.login_addresses(1, 10).await.unwrap()[0].others,
        MAX_OTHERS + 1
    );
    assert_eq!(
        db.login_devices(1, 10).await.unwrap()[0].others,
        MAX_OTHERS + 1
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn banned_accounts_chain_through_browsers_and_addresses(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    const NAMES: [&str; 5] = ["Mod", "Banned", "Alt", "Friend", "Far"];
    for (hash, name) in (1..).zip(NAMES) {
        db.create_player(&NewPlayer {
            display_name: name,
            staff_mod_level: if hash == 1 { 2 } else { 0 },
            ..player(hash)
        })
        .await
        .unwrap();
    }
    let ip = |n: u8| IpAddr::from([203, 0, 113, n]);
    let device = LoginDevice::default();
    // Before the ban: Banned (2) plays on browser 9 at home; Friend (4)
    // visits that home; Far (5) shares an address with Friend.
    for (hash, at, uid) in [(2, 1, Some(9)), (4, 1, None), (4, 2, None), (5, 2, None)] {
        db.record_login(hash, 10, ip(at), uid, &device, None)
            .await
            .unwrap();
    }
    logins_a_day_ago(&pool).await;
    assert!(
        db.moderate(1, 2, 2, ModAction::Ban { hours: 48 }, Some("Botting"), 10)
            .await
            .unwrap()
    );
    // After it: Alt (3) logs in on Banned's browser from somewhere else.
    db.record_login(3, 10, ip(3), Some(9), &device, None)
        .await
        .unwrap();

    let alt = db.banned_links(3).await.unwrap();
    assert_eq!(alt.len(), 1, "{alt:?}");
    assert_eq!(
        (alt[0].name.as_str(), alt[0].via.as_str()),
        ("Banned", "browser")
    );
    assert!(alt[0].after_ban && alt[0].banned_ms.is_some());
    let friend = db.banned_links(4).await.unwrap();
    assert_eq!(friend.len(), 1, "{friend:?}");
    assert_eq!(friend[0].via, "address");
    assert!(!friend[0].after_ban);
    assert!(db.banned_links(5).await.unwrap().is_empty());

    let chain = db.link_chain(2, 3, 50).await.unwrap();
    let found: Vec<(&str, u8, &str, &str)> = chain
        .iter()
        .map(|c| (c.name.as_str(), c.depth, c.via.as_str(), c.link.as_str()))
        .collect();
    assert_eq!(
        found,
        [
            ("Alt", 1, "Banned", "browser"),
            ("Friend", 1, "Banned", "address"),
            ("Far", 2, "Friend", "address"),
        ]
    );
    assert!(chain.iter().all(|c| c.banned_until_ms.is_none()));
    assert_eq!(db.link_chain(2, 1, 50).await.unwrap().len(), 2);
    assert_eq!(db.link_chain(2, 3, 1).await.unwrap().len(), 1);

    let evasion = db.ban_evasion(7, 0, 10).await.unwrap();
    assert_eq!(evasion.len(), 1, "{evasion:?}");
    assert_eq!(
        (evasion[0].name.as_str(), evasion[0].banned.as_str()),
        ("Alt", "Banned")
    );
    assert_eq!((evasion[0].logins, evasion[0].via.as_str()), (1, "browser"));

    // Alt then plays at Banned's home on that browser (one login, linked
    // both ways), and Friend visits that home again: an address link.
    db.record_login(3, 10, ip(1), Some(9), &device, None)
        .await
        .unwrap();
    db.record_login(4, 10, ip(1), None, &device, None)
        .await
        .unwrap();
    let evasion = db.ban_evasion(7, 0, 10).await.unwrap();
    let found: Vec<(&str, &str, i64)> = evasion
        .iter()
        .map(|e| (e.name.as_str(), e.via.as_str(), e.logins))
        .collect();
    assert_eq!(found, [("Friend", "address", 1), ("Alt", "browser", 2)]);

    // Two accounts at a time: a shared browser first, else an address.
    assert_eq!(
        db.link_between(2, 3).await.unwrap().as_deref(),
        Some("browser")
    );
    assert_eq!(
        db.link_between(4, 5).await.unwrap().as_deref(),
        Some("address")
    );
    assert_eq!(db.link_between(3, 5).await.unwrap(), None);
    let staff = db.staff_accounts().await.unwrap();
    assert_eq!(staff.len(), 1);
    assert_eq!(
        (staff[0].name.as_str(), staff[0].staff_mod_level),
        ("Mod", 2)
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn timeline_merges_every_log_and_pages(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(7)
    })
    .await
    .unwrap();
    db.record_login(
        7,
        10,
        "203.0.113.7".parse().unwrap(),
        None,
        &LoginDevice::default(),
        None,
    )
    .await
    .unwrap();
    let at = |x| (x, 3218, 0);
    let (x, z, y) = at(3222);
    db.record_logs(
        10,
        &LogBatch {
            chat: vec![
                ChatLog {
                    name_hash: 7,
                    channel: 0,
                    to_name_hash: None,
                    x,
                    z,
                    y,
                    message: "hello".to_owned(),
                },
                ChatLog {
                    name_hash: 7,
                    channel: 1,
                    to_name_hash: Some(42),
                    x,
                    z,
                    y,
                    message: "psst".to_owned(),
                },
            ],
            sessions: vec![SessionLog {
                name_hash: 7,
                x,
                z,
                y,
                event_type: 0,
                event: "Deposited coins x5 into bank".to_owned(),
            }],
            wealth: vec![WealthEvent {
                name_hash: 7,
                x,
                z,
                y,
                event_type: 5,
                item: "coins".to_owned(),
                count: 5,
                value: 5,
                counterpart: None,
            }],
            script_errors: vec![],
        },
    )
    .await
    .unwrap();
    db.moderate(42, 2, 7, ModAction::Mute { hours: 2 }, Some("Spam"), 10)
        .await
        .unwrap();
    // One against them, one they sent.
    for (reporter, offender) in [(42, 7), (7, 42)] {
        db.record_snapshot(&NewSnapshot {
            reporter_name_hash: reporter,
            offender_name_hash: offender,
            reason: 6,
            node_id: 10,
            x,
            z,
            y,
            muted: false,
        })
        .await
        .unwrap();
    }

    let every: Vec<String> = rs_db::TIMELINE_KINDS
        .iter()
        .map(|k| k.to_string())
        .collect();
    let all = db.timeline(7, &every, None, 100).await.unwrap();
    let mut kinds: Vec<&str> = all.iter().map(|r| r.kind.as_str()).collect();
    kinds.sort();
    assert_eq!(
        kinds,
        [
            "chat",
            "chat",
            "login",
            "moderation",
            "report",
            "reported",
            "session",
            "wealth"
        ]
    );
    assert!(all.windows(2).all(|w| w[0].at_ms >= w[1].at_ms));
    let moderation = all.iter().find(|r| r.kind == "moderation").unwrap();
    assert_eq!(moderation.other.as_deref(), Some(player(42).display_name));
    assert_eq!(moderation.detail.as_deref(), Some("Spam"));
    assert_eq!(moderation.hours, Some(2));
    let login = all.iter().find(|r| r.kind == "login").unwrap();
    assert_eq!(login.text.as_deref(), Some("203.0.113.7"));

    // Paging two at a time reads the same rows in the same order, even
    // though many share a millisecond.
    let mut paged = Vec::new();
    let mut cursor: Option<TimelineCursor> = None;
    loop {
        let page = db.timeline(7, &every, cursor.as_ref(), 2).await.unwrap();
        let Some(last) = page.last() else { break };
        cursor = Some(TimelineCursor {
            at_ms: last.at_ms,
            kind: last.kind.clone(),
            id: last.id,
        });
        paged.extend(page);
    }
    let key = |r: &rs_db::TimelineRow| (r.kind.clone(), r.id);
    assert_eq!(
        paged.iter().map(key).collect::<Vec<_>>(),
        all.iter().map(key).collect::<Vec<_>>()
    );

    // Only the kinds asked for; none known reads nothing.
    let chat = db
        .timeline(7, &["chat".to_owned()], None, 100)
        .await
        .unwrap();
    assert_eq!(chat.len(), 2);
    assert_eq!(chat.iter().filter(|r| r.other_hash == Some(42)).count(), 1);
    assert!(
        db.timeline(7, &["nope".to_owned()], None, 100)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(db.timeline(99, &every, None, 100).await.unwrap().is_empty());

    // Account age comes with the credentials.
    let creds = db.find_credentials(7, 10).await.unwrap().unwrap();
    assert!((0..60_000).contains(&creds.age_ms));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn appeals_are_filed_once_and_decided(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(7)
    })
    .await
    .unwrap();
    let appeal = |sanction| NewAppeal {
        name_hash: 7,
        sanction,
        statement: "It wasn't me",
        ip: Some("203.0.113.7".parse().unwrap()),
    };

    // Nothing to appeal yet.
    assert_eq!(
        db.file_appeal(&appeal("ban")).await.unwrap(),
        AppealFiled::NotSanctioned
    );
    let login = db.appeal_login(7).await.unwrap().unwrap();
    assert_eq!((login.muted_until_ms, login.banned_until_ms), (None, None));

    // A moderator's ban: the appeal knows who set it, and why.
    let ban = ModAction::Ban { hours: 48 };
    assert!(
        db.moderate(42, 2, 7, ban, Some("Macroing"), 10)
            .await
            .unwrap()
    );
    let AppealFiled::Filed { id } = db.file_appeal(&appeal("ban")).await.unwrap() else {
        panic!("expected a filed appeal");
    };
    assert_eq!(
        db.file_appeal(&appeal("ban")).await.unwrap(),
        AppealFiled::AlreadyOpen { id }
    );
    let waiting = db.waiting_appeals(10).await.unwrap();
    assert_eq!(waiting.len(), 1);
    let filed = &waiting[0];
    assert_eq!(filed.issued_by.as_deref(), Some(player(42).display_name));
    assert_eq!(filed.reason.as_deref(), Some("Macroing"));
    assert_eq!(filed.statement, "It wasn't me");
    assert!(filed.decision.is_none() && filed.case_id.is_none());

    // Taken into a case, then decided.
    assert!(db.link_appeal(id, 12).await.unwrap());
    assert!(db.waiting_appeals(10).await.unwrap().is_empty());
    assert!(
        db.decide_appeal(id, "upheld", "Stands.", "Kim")
            .await
            .unwrap()
    );
    assert!(
        !db.decide_appeal(id + 99, "upheld", "", "Kim")
            .await
            .unwrap()
    );
    let mine = db.appeals_of(7).await.unwrap();
    assert_eq!(mine[0].case_id, Some(12));
    assert_eq!(mine[0].decision.as_deref(), Some("upheld"));
    assert_eq!(mine[0].decided_by.as_deref(), Some("Kim"));

    // The same ban can't be appealed again; a new one can.
    assert_eq!(
        db.file_appeal(&appeal("ban")).await.unwrap(),
        AppealFiled::AlreadyDecided { id }
    );
    assert!(
        db.moderate(42, 2, 7, ModAction::Ban { hours: 24 }, None, 10)
            .await
            .unwrap()
    );
    assert!(matches!(
        db.file_appeal(&appeal("ban")).await.unwrap(),
        AppealFiled::Filed { .. }
    ));

    // An abuse report's mute has no moderator on record.
    db.mute_player(7, 48, 3).await.unwrap();
    let AppealFiled::Filed { id: mute } = db.file_appeal(&appeal("mute")).await.unwrap() else {
        panic!("expected a filed appeal");
    };
    let mute = db
        .appeals_of(7)
        .await
        .unwrap()
        .into_iter()
        .find(|a| a.id == mute)
        .unwrap();
    assert_eq!(mute.issued_by, None);
    assert_eq!(mute.sanction, "mute");
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn staff_above_a_level_are_left_out(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&player(43)).await.unwrap();
    // A player, and an admin.
    sqlx::query("UPDATE players SET staff_mod_level = (name_hash - 42) * 2")
        .execute(&pool)
        .await
        .unwrap();
    let chat = |name_hash, to_name_hash: Option<u64>, message: &str| ChatLog {
        name_hash,
        channel: to_name_hash.map_or(0, |_| 1),
        to_name_hash,
        x: 3222,
        z: 3218,
        y: 0,
        message: message.to_owned(),
    };
    let logs = LogBatch {
        chat: vec![
            chat(42, None, "public"),
            chat(42, Some(43), "to the admin"),
            chat(43, None, "from the admin"),
        ],
        ..Default::default()
    };
    db.record_logs(10, &logs).await.unwrap();
    let said =
        |rows: Vec<rs_db::ChatRecord>| rows.into_iter().map(|c| c.message).collect::<Vec<_>>();
    assert_eq!(
        said(
            db.chat_history(None, None, None, None, Some(1), 10)
                .await
                .unwrap()
        ),
        ["public"]
    );
    assert_eq!(
        db.chat_history(None, None, None, None, Some(2), 10)
            .await
            .unwrap()
            .len(),
        3
    );

    let replay = |id, name_hash| NewReplay {
        id,
        name_hash,
        node_id: 10,
        revision: "289".into(),
    };
    db.start_replay(&replay(1, 42)).await.unwrap();
    db.start_replay(&replay(2, 43)).await.unwrap();
    let ids = |rows: Vec<rs_db::ReplayRecord>| rows.into_iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(
        ids(db.replays(None, false, None, Some(1), 10).await.unwrap()),
        [1]
    );
    assert_eq!(
        db.replays(None, false, None, None, 10).await.unwrap().len(),
        2
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn chat_feeds_on_from_a_message(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    let chat = |message: &str| ChatLog {
        name_hash: 42,
        channel: 0,
        to_name_hash: None,
        x: 3222,
        z: 3218,
        y: 0,
        message: message.to_owned(),
    };
    let batch = |lines: &[&str]| LogBatch {
        chat: lines.iter().map(|m| chat(m)).collect(),
        ..Default::default()
    };
    db.record_logs(10, &batch(&["one", "two"])).await.unwrap();
    db.record_logs(11, &batch(&["three"])).await.unwrap();
    let newest = db
        .chat_history(None, None, None, None, None, 10)
        .await
        .unwrap();
    let first = newest.last().unwrap().id;
    let messages =
        |rows: Vec<rs_db::ChatRecord>| rows.into_iter().map(|c| c.message).collect::<Vec<_>>();
    // Newer than the first, oldest first.
    assert_eq!(
        messages(
            db.chat_history(None, None, None, Some(first), None, 10)
                .await
                .unwrap()
        ),
        ["two", "three"]
    );
    assert_eq!(
        messages(
            db.chat_history(None, Some(11), None, Some(first), None, 10)
                .await
                .unwrap()
        ),
        ["three"]
    );
    assert!(
        db.chat_history(None, None, None, Some(newest[0].id), None, 10)
            .await
            .unwrap()
            .is_empty()
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn replay_chunks_page_from_a_seq(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    db.start_replay(&NewReplay {
        id: 1,
        name_hash: 42,
        node_id: 10,
        revision: "289".into(),
    })
    .await
    .unwrap();
    let clean = ReplayReport::default();
    // Seq 1 was empty, so never stored.
    for seq in [0, 2, 3] {
        let chunk = ReplayChunk {
            seq,
            start_ms: seq * 2000,
            end_ms: (seq + 1) * 2000,
            data: vec![seq as u8],
        };
        db.store_replay(1, Some(&chunk), (seq + 1) * 2000, Some(&clean), false, true)
            .await
            .unwrap();
    }
    let seqs = |chunks: Vec<ReplayChunk>| chunks.into_iter().map(|c| c.seq).collect::<Vec<_>>();
    assert_eq!(seqs(db.replay_chunks_from(1, 1).await.unwrap()), [2, 3]);
    assert_eq!(seqs(db.replay_chunks_from(1, 3).await.unwrap()), [3]);
    assert!(db.replay_chunks_from(1, 4).await.unwrap().is_empty());
    assert_eq!(seqs(db.replay_chunks_page(1, 0, 2).await.unwrap()), [0, 2]);
    assert_eq!(seqs(db.replay_chunks_page(1, 3, 2).await.unwrap()), [3]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn anticheat_leaders_rank_and_trend(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for name_hash in [1, 2, 3] {
        db.create_player(&NewPlayer {
            staff_mod_level: 0,
            ..player(name_hash)
        })
        .await
        .unwrap();
    }
    let report = |score, flags: &[&str]| ReplayReport {
        score,
        flags: flags.iter().map(|f| (*f).to_owned()).collect(),
        stats: "{}".into(),
    };
    // (id, player, hours ago, score, flags)
    let sessions: [(i64, u64, i32, i16, &[&str]); 6] = [
        (1, 1, 20, 40, &["no_heartbeat"]),
        (2, 1, 2, 100, &["modified_client", "no_heartbeat"]),
        (3, 2, 5, 20, &["robotic_click_timing"]),
        (4, 2, 3, 0, &[]),
        (5, 3, 1, 0, &[]),
        // Before the window.
        (6, 3, 30, 100, &["modified_client"]),
    ];
    for (id, name_hash, hours, score, flags) in sessions {
        db.start_replay(&NewReplay {
            id,
            name_hash,
            node_id: 10,
            revision: "289".into(),
        })
        .await
        .unwrap();
        db.store_replay(id, None, 60_000, Some(&report(score, flags)), true, true)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE replays SET started_at = now() - make_interval(hours => $2) WHERE id = $1",
        )
        .bind(id)
        .bind(hours)
        .execute(&pool)
        .await
        .unwrap();
    }
    let since = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64)
        - 24 * 3_600_000;
    let leaders = db.anticheat_leaders(since, 4, None, 10).await.unwrap();
    let summary: Vec<_> = leaders
        .iter()
        .map(|l| (l.sessions, l.flagged, l.max_score, l.total_score))
        .collect();
    assert_eq!(summary, [(2, 2, 100, 140), (2, 1, 20, 20)]);
    assert_eq!(leaders[0].flags, ["modified_client", "no_heartbeat"]);
    // Six-hour stretches: 20 hours ago, then 2 hours ago.
    assert_eq!(leaders[0].trend, [40, 0, 0, 100]);
    assert_eq!(leaders[1].trend, [0, 0, 0, 20]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn account_activity_covers_recent_accounts(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let ip: IpAddr = "203.0.113.7".parse().unwrap();
    for name_hash in [1, 2] {
        db.create_player(&NewPlayer {
            staff_mod_level: 0,
            registration_ip: Some(ip),
            ..player(name_hash)
        })
        .await
        .unwrap();
    }
    // Staff aren't listed.
    db.create_player(&player(3)).await.unwrap();
    db.record_login(1, 10, ip, None, &LoginDevice::default(), None)
        .await
        .unwrap();
    db.record_login(3, 10, ip, None, &LoginDevice::default(), None)
        .await
        .unwrap();
    db.start_replay(&NewReplay {
        id: 1,
        name_hash: 1,
        node_id: 10,
        revision: "289".into(),
    })
    .await
    .unwrap();
    let report = ReplayReport {
        score: 20,
        flags: vec!["robotic_click_timing".into()],
        stats: r#"{"clickRhythm":0.05}"#.into(),
    };
    db.store_replay(1, None, 90_000, Some(&report), true, true)
        .await
        .unwrap();
    sqlx::query("UPDATE players SET created_at = now() - interval '30 days' WHERE name_hash = 2")
        .execute(&pool)
        .await
        .unwrap();

    let since = (SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64)
        - 7 * 86_400_000;
    let accounts = db.account_activity(since, 10).await.unwrap();
    // Account 2 registered before the window and hasn't logged in since.
    assert_eq!(accounts.len(), 1);
    let a = &accounts[0];
    assert_eq!(a.registration_ip.as_deref(), Some("203.0.113.7"));
    assert_eq!(a.login_ips, ["203.0.113.7"]);
    assert_eq!(
        (a.sessions, a.play_ms, a.flagged, a.max_score),
        (1, 90_000, 1, 20)
    );
    assert_eq!(a.rhythm, Some(0.05));
    assert_eq!(a.hours.len(), 24);
    assert_eq!(a.hours.iter().sum::<i32>(), 1);
}

/// Moves every save point `mins` into the past.
async fn age_points(pool: &PgPool, mins: i32) {
    sqlx::query("UPDATE save_history SET saved_at = saved_at - make_interval(mins => $1)")
        .bind(mins)
        .execute(pool)
        .await
        .unwrap();
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn saves_keep_a_history_to_roll_back_to(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    let at = |x| PlayerSave { x, ..save() };
    let kinds = |points: &[SavePoint]| points.iter().map(|p| p.kind.clone()).collect::<Vec<_>>();

    // A session's first save is kept; the next ones within the hour aren't.
    db.claim_session(42, 1, 60).await.unwrap();
    db.store_save(42, 1, &at(1)).await.unwrap();
    db.store_save(42, 1, &at(2)).await.unwrap();
    // Nor a logout soon after: the older point is from before it.
    db.store_logout_save(42, 1, &at(3)).await.unwrap();
    let points = db.save_points(42, None, None, 10).await.unwrap();
    assert_eq!(kinds(&points), ["session"]);
    let (point, kept) = db.save_point(42, points[0].id).await.unwrap().unwrap();
    assert_eq!((point.node_id, kept.x), (1, 1));
    assert_eq!(kept, at(1));

    // Later, a logout is kept, and a session save an hour on.
    age_points(&pool, 20).await;
    db.claim_session(42, 1, 60).await.unwrap();
    db.store_logout_save(42, 1, &at(4)).await.unwrap();
    db.claim_session(42, 1, 60).await.unwrap();
    db.store_save(42, 1, &at(5)).await.unwrap();
    age_points(&pool, 61).await;
    db.store_save(42, 1, &at(6)).await.unwrap();
    db.store_logout_save(42, 1, &at(7)).await.unwrap();
    let points = db.save_points(42, None, None, 10).await.unwrap();
    assert_eq!(kinds(&points), ["session", "logout", "session"]);

    // A staff change keeps the save it replaces, with who and why.
    db.claim_session(42, 1, 60).await.unwrap();
    assert_eq!(
        db.store_edit_save(42, 1, &at(8), "Jordan: rollback")
            .await
            .unwrap(),
        SaveResult::Stored
    );
    let newest = &db.save_points(42, None, None, 10).await.unwrap()[0];
    assert_eq!(
        (newest.kind.as_str(), newest.note.as_deref()),
        ("staff", Some("Jordan: rollback"))
    );
    assert_eq!(
        db.save_point(42, newest.id).await.unwrap().unwrap().1,
        at(7)
    );
    assert_eq!(db.load_save(42).await.unwrap().unwrap(), at(8));

    // Paging, and points are only another player's own.
    let older = db.save_points(42, Some(newest.id), None, 10).await.unwrap();
    assert_eq!(older.len(), 3);
    // The newest point from by a moment.
    let by = db
        .save_points(42, None, Some(older[1].saved_ms), 10)
        .await
        .unwrap();
    assert_eq!(by[0].id, older[1].id);
    db.create_player(&player(43)).await.unwrap();
    assert!(db.save_point(43, newest.id).await.unwrap().is_none());

    // Pruning keeps the newest few.
    age_points(&pool, 60 * 24 * 40).await;
    assert_eq!(db.prune_save_history(30, 2, 1).await.unwrap(), 2);
    assert_eq!(db.save_points(42, None, None, 10).await.unwrap().len(), 2);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn progress_is_each_point_then_the_save_now(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    assert!(db.save_progress(42, 10).await.unwrap().is_empty());
    let with_xp = |xp| {
        let mut save = save();
        save.stats[0] = xp;
        save
    };
    db.claim_session(42, 1, 60).await.unwrap();
    db.store_save(42, 1, &with_xp(100)).await.unwrap();
    age_points(&pool, 61).await;
    db.store_save(42, 1, &with_xp(200)).await.unwrap();
    db.store_save(42, 1, &with_xp(300)).await.unwrap();
    let rows = db.save_progress(42, 10).await.unwrap();
    let seen: Vec<(&str, i32)> = rows.iter().map(|r| (r.kind.as_str(), r.stats[0])).collect();
    assert_eq!(seen, [("session", 100), ("session", 200), ("now", 300)]);
    assert!(rows.windows(2).all(|w| w[0].saved_ms <= w[1].saved_ms));
    assert_eq!(rows[2].inv_objs.len(), rows[2].inv_counts.len());
    // The newest points only, and always the save now.
    let newest = db.save_progress(42, 1).await.unwrap();
    assert_eq!(
        newest.iter().map(|r| r.stats[0]).collect::<Vec<_>>(),
        [200, 300]
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn activity_counts_session_logs_by_hour(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&player(43)).await.unwrap();
    let event = |name_hash| SessionLog {
        name_hash,
        x: 3222,
        z: 3218,
        y: 0,
        event_type: 0,
        event: "Deposited coins x5 into bank".to_owned(),
    };
    let logs = LogBatch {
        sessions: vec![event(42), event(42), event(43)],
        ..Default::default()
    };
    db.record_logs(10, &logs).await.unwrap();
    // One of them from two days ago.
    sqlx::query(
        "UPDATE session_logs SET created_at = created_at - interval '2 days'
         WHERE id = (SELECT min(id) FROM session_logs)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let hours = db.activity_hours(42, 30).await.unwrap();
    assert_eq!(hours.len(), 2);
    assert!(hours.iter().all(|(ms, _)| ms % 3_600_000 == 0));
    assert_eq!(hours.iter().map(|(_, n)| n).sum::<i64>(), 2);
    assert!(hours[0].0 < hours[1].0);
    assert_eq!(db.activity_hours(42, 1).await.unwrap().len(), 1);
    assert!(db.activity_hours(44, 30).await.unwrap().is_empty());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn password_resets_are_redeemed_once(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    assert!(db.password_reset(42).await.unwrap().is_none());
    assert!(
        !db.issue_password_reset(43, "code", 72, false)
            .await
            .unwrap()
    );

    // Without a lock the old password keeps working until it's redeemed.
    assert!(
        db.issue_password_reset(42, "code", 72, false)
            .await
            .unwrap()
    );
    let creds = db.find_credentials(42, 1).await.unwrap().unwrap();
    assert_eq!(creds.password_hash, "$argon2id$stub");
    let record = db.player_record(42).await.unwrap().unwrap();
    assert!(record.reset_until_ms.is_some());
    assert_eq!(
        db.password_reset(42).await.unwrap().unwrap().code_hash,
        "code"
    );

    // A new reset replaces it, and can lock the password now.
    assert!(db.issue_password_reset(42, "new", 72, true).await.unwrap());
    assert_eq!(
        db.find_credentials(42, 1)
            .await
            .unwrap()
            .unwrap()
            .password_hash,
        RESET_LOCKED
    );
    assert!(
        !db.redeem_password_reset(42, "code", "$argon2id$new")
            .await
            .unwrap()
    );
    assert!(
        db.redeem_password_reset(42, "new", "$argon2id$new")
            .await
            .unwrap()
    );
    assert!(
        !db.redeem_password_reset(42, "new", "$argon2id$again")
            .await
            .unwrap()
    );
    assert_eq!(
        db.find_credentials(42, 1)
            .await
            .unwrap()
            .unwrap()
            .password_hash,
        "$argon2id$new"
    );
    assert!(db.password_reset(42).await.unwrap().is_none());

    // One that ran out can't be redeemed.
    db.issue_password_reset(42, "late", 1, false).await.unwrap();
    sqlx::query("UPDATE players SET reset_code_until = now() - interval '1 minute'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.password_reset(42).await.unwrap().is_none());
    assert!(
        !db.redeem_password_reset(42, "late", "$argon2id$late")
            .await
            .unwrap()
    );
    assert!(
        db.player_record(42)
            .await
            .unwrap()
            .unwrap()
            .reset_until_ms
            .is_none()
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn only_dead_worlds_sessions_are_released(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    assert!(db.session_owner(42).await.unwrap().is_none());
    assert_eq!(db.release_dead_session(42, 60).await.unwrap(), None);

    db.claim_session(42, 1, 60).await.unwrap();
    db.report_world_status(1, 1, false).await.unwrap();
    let owner = db.session_owner(42).await.unwrap().unwrap();
    assert_eq!(owner.node, 1);
    assert!(owner.since_ms.is_some());
    assert!(owner.heartbeat_age_ms.unwrap() < 5000);
    // Alive: kept.
    assert_eq!(db.release_dead_session(42, 60).await.unwrap(), None);

    sqlx::query("UPDATE world_status SET updated_at = now() - interval '2 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.release_dead_session(42, 60).await.unwrap(), Some(1));
    assert!(db.session_owner(42).await.unwrap().is_none());

    // A world with no heartbeat at all is dead too.
    db.claim_session(42, 7, 60).await.unwrap();
    assert_eq!(
        db.session_owner(42)
            .await
            .unwrap()
            .unwrap()
            .heartbeat_age_ms,
        None
    );
    assert_eq!(db.release_dead_session(42, 60).await.unwrap(), Some(7));
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn wealth_events_are_found_by_id(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&player(43)).await.unwrap();
    let logs = LogBatch {
        wealth: vec![WealthEvent {
            name_hash: 42,
            x: 3222,
            z: 3218,
            y: 0,
            event_type: 5,
            item: "dragon_med_helm".to_owned(),
            count: 1,
            value: 100_000,
            counterpart: None,
        }],
        ..Default::default()
    };
    db.record_logs(2, &logs).await.unwrap();
    let rows = db
        .timeline(42, &["wealth".to_owned()], None, 10)
        .await
        .unwrap();
    let id = rows[0].id;
    let found = db.wealth_event(42, id).await.unwrap().unwrap();
    assert_eq!(
        (found.item.as_str(), found.count, found.node_id),
        ("dragon_med_helm", 1, 2)
    );
    assert!(db.wealth_event(43, id).await.unwrap().is_none());
}

/// Registers a non-staff player called `name`.
async fn named(db: &Db, name_hash: u64, name: &'static str) {
    db.create_player(&NewPlayer {
        display_name: name,
        staff_mod_level: 0,
        ..player(name_hash)
    })
    .await
    .unwrap();
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn items_are_traced_back_through_players(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    named(&db, 41, "Origin").await;
    named(&db, 42, "Mid").await;
    named(&db, 43, "Mule").await;
    named(&db, 44, "Feeder").await;
    let event = |name_hash, event_type, item: &str, count, value, to| WealthEvent {
        name_hash,
        x: 3200,
        z: 3200,
        y: 0,
        event_type,
        item: item.to_owned(),
        count,
        value,
        counterpart: to,
    };
    let logs = LogBatch {
        wealth: vec![
            event(41, 6, "rune_axe", 1, 2000, None),
            event(41, transfer::DROP, "rune_axe", 1, 2000, None),
            event(42, transfer::TAKE, "rune_axe", 1, 2000, None),
            event(42, transfer::TRADE, "rune_axe", 1, 2000, Some(43)),
            event(44, transfer::TRADE, "coins", 1000, 1000, Some(43)),
            event(42, transfer::STAKE, "coins", 500, 500, Some(43)),
            event(43, transfer::TRADE, "lobster", 1, 10, Some(42)),
        ],
        ..Default::default()
    };
    db.record_logs(10, &logs).await.unwrap();
    // A minute apart, in the order they happened; then a trade of two items
    // at once, which is one handover.
    sqlx::query(
        "UPDATE wealth_events SET created_at = now()
             - make_interval(mins => (SELECT max(id) FROM wealth_events)::int - id::int + 1)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let axe = ["rune_axe".to_owned(), "cert_rune_axe".to_owned()];
    let both = LogBatch {
        wealth: vec![
            event(44, transfer::TRADE, "coins", 100, 100, Some(43)),
            event(44, transfer::TRADE, "bread", 1, 4, Some(43)),
        ],
        ..Default::default()
    };
    db.record_logs(10, &both).await.unwrap();

    let sources = db.item_sources(43, &axe, None, 10).await.unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(
        (sources[0].event_type, sources[0].from_name.as_deref()),
        (transfer::TRADE, Some("Mid"))
    );

    // Mule had it from Mid, who picked up what Origin dropped, who bought it.
    let trace = db.item_trace(43, &axe, 4, 10, 100, None).await.unwrap();
    let steps: Vec<_> = trace
        .iter()
        .map(|s| {
            (
                s.holder.as_str(),
                s.depth,
                s.parent,
                s.source.event_type,
                s.source.from_name.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        steps,
        [
            ("Mule", 0, None, transfer::TRADE, Some("Mid")),
            ("Mid", 1, Some(0), transfer::TAKE, Some("Origin")),
            ("Origin", 2, Some(1), 6, None),
        ]
    );
    // Not back through staff above the one looking.
    sqlx::query("UPDATE players SET staff_mod_level = 2 WHERE name_hash = 42")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        db.item_trace(43, &axe, 4, 10, 100, Some(1))
            .await
            .unwrap()
            .len(),
        1
    );
    // Only so far back.
    assert_eq!(
        db.item_trace(43, &axe, 1, 10, 100, None)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        db.item_trace(99, &axe, 4, 10, 100, None)
            .await
            .unwrap()
            .is_empty()
    );

    // Who hands Mule what, and what passes between their partners.
    let graph = db.trade_graph(43, 0, 10).await.unwrap();
    let names: Vec<_> = graph.accounts.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Mule", "Mid", "Feeder"]);
    let edges: Vec<_> = graph
        .edges
        .iter()
        .map(|e| (e.from.as_str(), e.to.as_str(), e.value, e.handovers))
        .collect();
    assert_eq!(
        edges,
        [
            ("Mid", "Mule", 2500, 2),
            ("Feeder", "Mule", 1104, 2),
            ("Mule", "Mid", 10, 1)
        ]
    );
    assert_eq!(
        graph.edges[0].items,
        [("rune_axe".to_owned(), 1), ("coins".to_owned(), 500)]
    );

    // Fed by two, giving little back.
    let receivers = db.top_receivers(0, 2, 10).await.unwrap();
    assert_eq!(receivers.len(), 1);
    assert_eq!(
        (
            receivers[0].name.as_str(),
            receivers[0].givers,
            receivers[0].received,
            receivers[0].given
        ),
        ("Mule", 2, 3604, 10)
    );
    assert_eq!(receivers[0].handovers, 4);

    // Mule's timeline has what they were handed, and from whom.
    let rows = db
        .timeline(43, &["wealth".to_owned()], None, 10)
        .await
        .unwrap();
    let received: Vec<_> = rows
        .iter()
        .filter(|r| r.detail.as_deref() == Some("received"))
        .map(|r| (r.text.as_deref(), r.other.as_deref()))
        .collect();
    assert_eq!(
        received,
        [
            (Some("bread"), Some("Feeder")),
            (Some("coins"), Some("Feeder")),
            (Some("coins"), Some("Mid")),
            (Some("coins"), Some("Feeder")),
            (Some("rune_axe"), Some("Mid"))
        ]
    );
    let gave = rows.iter().find(|r| r.detail.is_none()).unwrap();
    assert_eq!(
        (gave.text.as_deref(), gave.other.as_deref()),
        (Some("lobster"), Some("Mid"))
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn holders_and_totals_come_from_saves(pool: PgPool) {
    let db = Db::from_pool(pool);
    named(&db, 42, "Rich").await;
    named(&db, 43, "Saver").await;
    db.claim_session(42, 1, 60).await.unwrap();
    db.store_logout_save(42, 1, &save()).await.unwrap();
    let saver = PlayerSave {
        inv_types: vec![93, 95],
        inv_slots: vec![0, 0],
        inv_objs: vec![995, 995],
        inv_counts: vec![50, 100],
        ..save()
    };
    db.claim_session(43, 1, 60).await.unwrap();
    db.store_logout_save(43, 1, &saver).await.unwrap();

    let holders = db.item_holders(&[995], 1, 10).await.unwrap();
    let seen: Vec<_> = holders
        .iter()
        .map(|h| {
            (
                h.name.as_str(),
                h.total,
                h.inv_types.clone(),
                h.inv_counts.clone(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (
                "Rich",
                i64::from(i32::MAX),
                vec![93],
                vec![i64::from(i32::MAX)]
            ),
            ("Saver", 150, vec![95, 93], vec![100, 50]),
        ]
    );
    assert_eq!(db.item_holders(&[995], 151, 10).await.unwrap().len(), 1);
    assert_eq!(
        db.item_totals(&[995, 1351, 4151]).await.unwrap(),
        [
            rs_db::ItemTotal {
                obj: 995,
                total: i64::from(i32::MAX) + 150,
                holders: 2
            },
            rs_db::ItemTotal {
                obj: 1351,
                total: 1,
                holders: 1
            },
        ]
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn staff_keep_players_off_the_hiscores(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    ranked(&db, 1, "Maxed", 0, &[(0, 130_344_310)]).await;
    ranked(&db, 2, "Cheater", 0, &[(0, 372_240), (10, 372_240)]).await;
    // Player moderators are ranked; Jagex moderators and maintainers aren't.
    ranked(&db, 3, "Jmod", 2, &[(0, 200_000_000)]).await;
    ranked(&db, 4, "Dev", 3, &[(0, 200_000_000)]).await;
    // Level 30: 2011's tables start there.
    ranked(&db, 5, "Pmod", 1, &[(0, 133_630)]).await;
    assert_eq!(
        names(&db.hiscores_page(1, 0, 10).await.unwrap()),
        ["Maxed", "Cheater", "Pmod"]
    );
    // The staff ahead don't count towards a rank.
    assert_eq!(attack_rank(&db, 1).await, 1);
    assert_eq!(attack_rank(&db, 5).await, 3);

    // Their attack entry removed: still on the others.
    assert!(db.change_hiscores(2, None, &[1], &[]).await.unwrap());
    assert_eq!(
        names(&db.hiscores_page(1, 0, 10).await.unwrap()),
        ["Maxed", "Pmod"]
    );
    assert_eq!(
        names(&db.hiscores_page(11, 0, 10).await.unwrap()),
        ["Cheater"]
    );
    assert_eq!(attack_rank(&db, 5).await, 2);
    let standing = db.hiscore_standing(2).await.unwrap().unwrap();
    assert_eq!(
        (standing.hidden, standing.removed.clone()),
        (false, vec![1])
    );
    let rank = |category| {
        standing
            .rows
            .iter()
            .find(|r| r.category == category)
            .unwrap()
            .rank
    };
    assert_eq!((rank(1), rank(11)), (None, Some(1)));

    // Hidden from every table, then let back on.
    db.change_hiscores(2, Some(true), &[], &[]).await.unwrap();
    assert!(db.hiscores_page(11, 0, 10).await.unwrap().is_empty());
    assert!(db.player_hiscores(2).await.unwrap().is_none());
    let kept = db.hiscores_kept_off(10).await.unwrap();
    assert_eq!(
        kept.iter()
            .map(|k| (k.name.as_str(), k.hidden, k.removed.clone()))
            .collect::<Vec<_>>(),
        [("Cheater", true, vec![1])]
    );
    db.change_hiscores(2, Some(false), &[], &[1]).await.unwrap();
    assert_eq!(
        names(&db.hiscores_page(1, 0, 10).await.unwrap()),
        ["Maxed", "Cheater", "Pmod"]
    );
    assert!(db.hiscores_kept_off(10).await.unwrap().is_empty());
    assert_eq!(attack_rank(&db, 5).await, 3);

    // A banned player is left off until the ban runs out.
    let ban = |until: &'static str| {
        let pool = pool.clone();
        async move {
            sqlx::query(until).execute(&pool).await.unwrap();
        }
    };
    ban("UPDATE players SET banned_until = now() + interval '1 day' WHERE name_hash = 1").await;
    assert_eq!(attack_rank(&db, 5).await, 2);
    ban("UPDATE players SET banned_until = now() - interval '1 day' WHERE name_hash = 1").await;
    assert_eq!(attack_rank(&db, 5).await, 3);

    assert!(!db.change_hiscores(99, Some(true), &[], &[]).await.unwrap());
    assert!(db.hiscore_standing(99).await.unwrap().is_none());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn recovery_requests_are_limited_decided_and_redeemed(pool: PgPool) {
    let db = Db::from_pool(pool);
    let home: IpAddr = "203.0.113.7".parse().unwrap();
    let away: IpAddr = "198.51.100.2".parse().unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        registration_ip: Some(home),
        ..player(7)
    })
    .await
    .unwrap();
    db.create_player(&NewPlayer {
        display_name: "Other",
        staff_mod_level: 0,
        ..player(8)
    })
    .await
    .unwrap();
    let phone = LoginDevice {
        web: true,
        user_agent: Some("Mobile Safari".into()),
        touch: true,
        ..LoginDevice::default()
    };
    db.record_login(7, 10, home, Some(77), &phone, None)
        .await
        .unwrap();
    db.record_login(8, 10, home, None, &LoginDevice::default(), None)
        .await
        .unwrap();
    let answers = RecoveryAnswers {
        created_month: Some("2026-03".into()),
        last_played: Some("2026-01-02".into()),
        device: Some("phone".into()),
        items: Some("Rune scimitar".into()),
        ..RecoveryAnswers::default()
    };
    let request = |name_hash, ip| NewRecovery {
        name_hash,
        key_hash: "$argon2id$key",
        reason: "hijacked",
        details: "Someone changed my password",
        passwords_given: 2,
        password_matched: false,
        answers: &answers,
        ip,
        uids: &[77],
        user_agent: Some("Mobile Safari"),
        platform: None,
        language: None,
    };

    assert_eq!(
        db.file_recovery(&request(9, home)).await.unwrap(),
        RecoveryFiled::NoSuchPlayer
    );
    let RecoveryFiled::Filed { id } = db.file_recovery(&request(7, home)).await.unwrap() else {
        panic!("expected a filed request");
    };
    let record = db.recovery(id).await.unwrap().unwrap();
    assert_eq!(record.player, player(7).display_name);
    assert_eq!(record.answers, answers);
    assert_eq!(record.ip, "203.0.113.7");
    assert_eq!(record.reset_until_ms, None);

    // What its logins say: sent from the browser and address they play on.
    let facts = db
        .recovery_facts(
            id,
            7,
            &record.ip,
            &record.uids,
            Some("Mobile Safari"),
            None,
            None,
            Some("2026-01-02"),
        )
        .await
        .unwrap()
        .unwrap();
    assert!(facts.registered_from_ip);
    assert_eq!((facts.logins, facts.from_ip, facts.from_network), (1, 1, 1));
    assert_eq!(
        (facts.from_browser, facts.same_agent, facts.phone_logins),
        (1, 1, 1)
    );
    // Its only login came after the day they say they last played, so
    // from an address it hadn't used before then.
    assert_eq!((facts.logins_since, facts.new_addresses_since), (1, 1));
    assert_eq!(facts.other_requests, 0);
    assert_eq!(
        db.accounts_seen_from(7, &record.ip, &record.uids, 10)
            .await
            .unwrap(),
        ["Other"]
    );

    // An address only sends so many a day.
    for _ in 1..RECOVERIES_PER_ADDRESS {
        assert!(matches!(
            db.file_recovery(&request(7, home)).await.unwrap(),
            RecoveryFiled::Filed { .. }
        ));
    }
    assert_eq!(
        db.file_recovery(&request(7, home)).await.unwrap(),
        RecoveryFiled::TooManyFromAddress
    );
    let facts = db
        .recovery_facts(id, 7, "198.51.100.2", &[], None, None, None, None)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((facts.from_ip, facts.from_browser), (0, 0));
    assert_eq!(
        (facts.other_requests, facts.other_requests_elsewhere),
        (2, 2)
    );
    assert!(matches!(
        db.file_recovery(&request(7, away)).await.unwrap(),
        RecoveryFiled::Filed { .. }
    ));

    // Taken in, then approved: the key redeems a reset, and the old
    // password is locked.
    assert_eq!(db.waiting_recoveries(10).await.unwrap().len(), 4);
    assert!(db.link_recovery(id, 12).await.unwrap());
    assert_eq!(db.waiting_recoveries(10).await.unwrap().len(), 3);
    assert_eq!(
        db.decide_recovery(id, true, "Approved.", "Kim", 72)
            .await
            .unwrap(),
        RecoveryDecided::Decided
    );
    let creds = db.find_credentials(7, 10).await.unwrap().unwrap();
    assert_eq!(creds.password_hash, RESET_LOCKED);
    let reset = db.password_reset(7).await.unwrap().unwrap();
    assert_eq!(reset.code_hash, "$argon2id$key");
    assert!(
        db.recovery(id)
            .await
            .unwrap()
            .unwrap()
            .reset_until_ms
            .is_some()
    );
    assert_eq!(
        db.decide_recovery(id, true, "", "Kim", 72).await.unwrap(),
        RecoveryDecided::AlreadyApproved
    );
    assert!(
        db.redeem_password_reset(7, &reset.code_hash, "$argon2id$new")
            .await
            .unwrap()
    );
    assert_eq!(db.recovery(id).await.unwrap().unwrap().reset_until_ms, None);

    // Denying an approval takes back a reset still unredeemed.
    let RecoveryFiled::Filed { id: second } = db.file_recovery(&request(7, away)).await.unwrap()
    else {
        panic!("expected a filed request");
    };
    db.decide_recovery(second, true, "", "Kim", 72)
        .await
        .unwrap();
    assert!(db.password_reset(7).await.unwrap().is_some());
    assert_eq!(
        db.decide_recovery(second, false, "We can't confirm it's yours.", "Kim", 72)
            .await
            .unwrap(),
        RecoveryDecided::Decided
    );
    assert!(db.password_reset(7).await.unwrap().is_none());
    assert_eq!(
        db.decide_recovery(second + 99, false, "", "Kim", 72)
            .await
            .unwrap(),
        RecoveryDecided::NotFound
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn strangers_cant_crowd_out_an_owners_recovery(pool: PgPool) {
    let db = Db::from_pool(pool);
    let home: IpAddr = "203.0.113.7".parse().unwrap();
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(7)
    })
    .await
    .unwrap();
    db.record_login(7, 10, home, Some(77), &LoginDevice::default(), None)
        .await
        .unwrap();
    let answers = RecoveryAnswers::default();
    let request = |ip, uids| NewRecovery {
        name_hash: 7,
        key_hash: "$argon2id$key",
        reason: "forgot",
        details: "I forgot my password",
        passwords_given: 0,
        password_matched: false,
        answers: &answers,
        ip,
        uids,
        user_agent: None,
        platform: None,
        language: None,
    };
    for i in 0..RECOVERIES_WAITING {
        let stranger = IpAddr::from([198, 51, 100, i as u8]);
        assert!(matches!(
            db.file_recovery(&request(stranger, &[])).await.unwrap(),
            RecoveryFiled::Filed { .. }
        ));
    }
    let stranger = IpAddr::from([198, 51, 100, 99]);
    assert_eq!(
        db.recovery_refusal(7, stranger, &[]).await.unwrap(),
        Some(RecoveryFiled::TooManyWaiting)
    );
    assert_eq!(
        db.file_recovery(&request(stranger, &[])).await.unwrap(),
        RecoveryFiled::TooManyWaiting
    );
    // From where they played, by address or by browser, it's taken.
    assert_eq!(db.recovery_refusal(7, home, &[]).await.unwrap(), None);
    assert_eq!(db.recovery_refusal(7, stranger, &[77]).await.unwrap(), None);
    assert!(matches!(
        db.file_recovery(&request(stranger, &[77])).await.unwrap(),
        RecoveryFiled::Filed { .. }
    ));
    assert_eq!(
        db.recovery_refusal(9, home, &[]).await.unwrap(),
        Some(RecoveryFiled::NoSuchPlayer)
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn staff_messages_are_read_by_their_player_only(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for hash in [7, 8] {
        db.create_player(&NewPlayer {
            staff_mod_level: 0,
            ..player(hash)
        })
        .await
        .unwrap();
    }
    let first = db
        .send_staff_message(7, "Mod Ash", "Your appeal", "We looked again.")
        .await
        .unwrap()
        .unwrap();
    let second = db
        .send_staff_message(7, "Mod Ash", "Welcome", "Hello")
        .await
        .unwrap()
        .unwrap();
    db.send_staff_message(8, "Mod Ash", "Other", "Hi")
        .await
        .unwrap()
        .unwrap();
    assert!(
        db.send_staff_message(9, "Mod Ash", "Nobody", "Hi")
            .await
            .unwrap()
            .is_none()
    );

    // Theirs, newest first, unread until opened.
    let row = |hash: u64| {
        let db = &db;
        async move { db.appeal_login(hash).await.unwrap().unwrap().id }
    };
    let (seven, eight) = (row(7).await, row(8).await);
    assert_eq!(db.login_by_id(seven).await.unwrap().unwrap().id, seven);
    let theirs = db.messages_of(seven, 10).await.unwrap();
    assert_eq!(
        theirs.iter().map(|m| m.id).collect::<Vec<_>>(),
        [second, first]
    );
    assert!(theirs.iter().all(|m| !m.read));
    // The game's welcome screen counts what's unread.
    let unread = |hash: u64| {
        let db = &db;
        async move {
            let creds = db.find_credentials(hash, 1).await.unwrap().unwrap();
            creds.unread_messages
        }
    };
    assert_eq!((unread(7).await, unread(8).await), (2, 1));
    // Only its player opens it.
    assert!(db.open_message(eight, first).await.unwrap().is_none());
    assert!(
        db.staff_message(first)
            .await
            .unwrap()
            .unwrap()
            .read_ms
            .is_none()
    );
    let opened = db.open_message(seven, first).await.unwrap().unwrap();
    assert_eq!(opened.body, "We looked again.");
    let seen = db.staff_message(first).await.unwrap().unwrap();
    assert!(seen.read_ms.is_some());
    assert_eq!(unread(7).await, 1);
    assert_eq!(
        (seen.player.as_str(), seen.staff_name.as_str()),
        (player(7).display_name, "Mod Ash")
    );
    assert!(db.messages_of(seven, 10).await.unwrap()[1].read);

    // The console's list: newest first, paged, and filtered to one player.
    let all = db.staff_messages(None, None, 10).await.unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(
        db.staff_messages(None, Some(second), 10).await.unwrap()[0].id,
        first
    );
    assert_eq!(db.staff_messages(Some(8), None, 10).await.unwrap().len(), 1);

    // In their export without who sent them, and gone with the account.
    let json = db.export_account(7).await.unwrap().unwrap();
    assert!(
        json.contains("Your appeal") && json.contains("read_at"),
        "{json}"
    );
    assert!(!json.contains("Mod Ash"), "{json}");
    assert_eq!(db.delete_account(7).await.unwrap(), AccountDeleted::Deleted);
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM staff_messages")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(left, 1);
}

/// Sets `name_hash`'s latest login to have started (and ended, if given)
/// that many minutes ago.
async fn login_at(pool: &PgPool, name_hash: u64, started_mins: i32, ended_mins: Option<i32>) {
    sqlx::query(
        "UPDATE login_logs SET created_at = now() - make_interval(mins => $2),
                ended_at = now() - make_interval(mins => $3)
         WHERE id = (SELECT max(l.id) FROM login_logs l JOIN players p ON p.id = l.player_id
                     WHERE p.name_hash = $1)",
    )
    .bind(name_hash as i64)
    .bind(started_mins)
    .bind(ended_mins)
    .execute(pool)
    .await
    .unwrap();
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn sessions_played_at_once_are_found(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    named(&db, 1, "Main").await;
    named(&db, 2, "Alt").await;
    named(&db, 3, "Sibling").await;
    named(&db, 4, "Twin").await;
    named(&db, 5, "Stranger").await;
    let home: IpAddr = "203.0.113.7".parse().unwrap();
    let laptop = LoginDevice {
        web: true,
        fingerprint: Some(-42),
        ..LoginDevice::default()
    };
    for (hash, ip, uid, device) in [
        (1, home, 77, &laptop),
        (2, home, 77, &laptop),
        // The same laptop in a private window: a new browser id, elsewhere.
        (4, "198.51.100.9".parse().unwrap(), 55, &laptop),
        (5, "192.0.2.1".parse().unwrap(), 99, &LoginDevice::default()),
    ] {
        db.record_login(hash, 10, ip, Some(uid), device, None)
            .await
            .unwrap();
        db.claim_session(hash, 10, 60).await.unwrap();
    }
    sqlx::query("UPDATE login_logs SET created_at = now() - interval '10 minutes'")
        .execute(&pool)
        .await
        .unwrap();
    let online: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM players p JOIN login_logs l ON l.id = p.online_login",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(online, 4);

    let found = db.multilogging(None, 1, 60, 3, 50).await.unwrap();
    let pair = |a: &str, b: &str| {
        found
            .iter()
            .find(|r| r.name == a && r.other == b)
            .unwrap_or_else(|| panic!("no {a}/{b} in {found:?}"))
            .clone()
    };
    let main_alt = pair("Main", "Alt");
    assert_eq!(
        (main_alt.via.as_str(), main_alt.sessions, main_alt.live),
        ("browser", 1, true)
    );
    assert!(main_alt.overlap_ms >= 9 * 60_000, "{main_alt:?}");
    assert_eq!(main_alt.nodes, vec![10]);
    assert_eq!(pair("Main", "Twin").via, "fingerprint");
    assert_eq!(pair("Alt", "Twin").via, "fingerprint");
    assert!(!found.iter().any(|r| r.other == "Stranger"), "{found:?}");
    assert_eq!(found.len(), 3);
    let twin = db.multilogging(Some(4), 1, 60, 3, 50).await.unwrap();
    assert_eq!(twin.len(), 2);
    assert!(twin.iter().all(|r| r.other == "Twin"));
    // Staff above the ceiling are left out.
    sqlx::query("UPDATE players SET staff_mod_level = 2 WHERE name_hash = 4")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(db.multilogging(None, 1, 60, 1, 50).await.unwrap().len(), 1);

    // A logout ends the session: still found, no longer live.
    assert_eq!(
        db.store_logout_save(2, 10, &save()).await.unwrap(),
        SaveResult::Stored
    );
    let ended: (bool, bool) = sqlx::query_as(
        "SELECT l.ended_at IS NOT NULL, p.online_login IS NULL FROM login_logs l
         JOIN players p ON p.id = l.player_id WHERE p.name_hash = 2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(ended, (true, true));
    let found = db.multilogging(None, 1, 60, 3, 50).await.unwrap();
    let main_alt = found.iter().find(|r| r.other == "Alt").unwrap();
    assert!(!main_alt.live);

    // Another account turned away from the same browser while Main plays.
    assert_eq!(
        db.online_from_browser(3, 77).await.unwrap().as_deref(),
        Some("Main")
    );
    assert_eq!(db.online_from_browser(1, 77).await.unwrap(), None);
    db.record_login(3, 10, home, Some(77), &laptop, Some(refusal::MULTILOG))
        .await
        .unwrap();
    // A claim never takes a refused login for its session.
    db.claim_session(3, 10, 60).await.unwrap();
    let current: Option<i64> =
        sqlx::query_scalar("SELECT online_login FROM players WHERE name_hash = 3")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(current, None);
    db.release_session(3, 10).await.unwrap();
    let found = db.multilogging(None, 1, 60, 3, 50).await.unwrap();
    let tried = found.iter().find(|r| r.other == "Sibling").unwrap();
    assert_eq!((tried.attempts, tried.sessions), (1, 0));

    // Sessions apart, or overlapping less than the minimum, aren't.
    login_at(&pool, 1, 60, Some(30)).await;
    login_at(&pool, 4, 32, Some(29)).await;
    let found = db.multilogging(None, 1, 300, 3, 50).await.unwrap();
    assert!(!found.iter().any(|r| r.other == "Twin"), "{found:?}");
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn items_passed_between_linked_accounts_are_found(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    named(&db, 1, "Main").await;
    named(&db, 2, "Alt").await;
    named(&db, 3, "Dropper").await;
    named(&db, 4, "Taker").await;
    named(&db, 5, "Buddy").await;
    let home: IpAddr = "203.0.113.7".parse().unwrap();
    let device = LoginDevice::default();
    // Main and Alt on one browser; the others each on their own.
    for (hash, ip, uid) in [
        (1, home, 77),
        (2, home, 77),
        (3, "198.51.100.3".parse().unwrap(), 3),
        (4, "198.51.100.4".parse().unwrap(), 4),
        (5, "198.51.100.5".parse().unwrap(), 5),
    ] {
        db.record_login(hash, 10, ip, Some(uid), &device, None)
            .await
            .unwrap();
    }
    // Main played, dropped, logged out; Alt logged in and took it.
    login_at(&pool, 1, 30, Some(19)).await;
    login_at(&pool, 2, 18, None).await;
    // Dropper left right after dropping, and Taker came straight on.
    login_at(&pool, 3, 40, Some(11)).await;
    login_at(&pool, 4, 10, None).await;

    let event = |name_hash, event_type, item: &str, value, to| WealthEvent {
        name_hash,
        x: 3210,
        z: 3240,
        y: 0,
        event_type,
        item: item.to_owned(),
        count: 1,
        value,
        counterpart: to,
    };
    // Each with how many minutes ago it happened.
    let events = [
        (event(1, transfer::DROP, "rune_scimitar", 15000, None), 20),
        (event(2, transfer::TAKE, "rune_scimitar", 15000, None), 15),
        (event(1, 7, "rune_platebody", 39000, None), 14),
        (event(2, 6, "rune_platebody", 65000, None), 13),
        (event(2, transfer::STAKE, "coins", 5000, Some(1)), 12),
        (event(1, transfer::TRADE, "lobster", 150, Some(5)), 12),
        (event(3, transfer::DROP, "dragon_med_helm", 60000, None), 12),
        (event(4, transfer::TAKE, "dragon_med_helm", 60000, None), 9),
        (event(3, transfer::DROP, "bones", 1, None), 12),
        (event(4, transfer::TAKE, "bones", 1, None), 9),
    ];
    for (e, mins) in events {
        let (item, event_type) = (e.item.clone(), e.event_type);
        let batch = LogBatch {
            wealth: vec![e],
            ..Default::default()
        };
        db.record_logs(10, &batch).await.unwrap();
        sqlx::query(
            "UPDATE wealth_events SET created_at = now() - make_interval(mins => $1)
             WHERE item = $2 AND event_type = $3",
        )
        .bind(mins)
        .bind(item)
        .bind(event_type)
        .execute(&pool)
        .await
        .unwrap();
    }

    let found = db.linked_transfers(None, 1, 50_000, 3, 50).await.unwrap();
    // By pair, whatever UTC days they fell on: (via, transfers, swaps, methods).
    type Pair = (String, i64, i64, Vec<String>);
    let mut pairs: BTreeMap<(String, String), Pair> = Default::default();
    for r in &found {
        let p = pairs.entry((r.from.clone(), r.to.clone())).or_insert((
            r.via.clone(),
            0,
            0,
            Vec::new(),
        ));
        p.1 += r.transfers;
        p.2 += r.swaps;
        p.3.extend(r.methods.iter().cloned());
        p.3.sort();
        p.3.dedup();
    }
    let get = |a: &str, b: &str| {
        pairs
            .get(&(a.to_owned(), b.to_owned()))
            .unwrap_or_else(|| panic!("no {a} -> {b} in {found:?}"))
            .clone()
    };
    let methods = |m: &[&str]| m.iter().map(|m| m.to_string()).collect::<Vec<_>>();
    assert_eq!(
        get("Main", "Alt"),
        ("browser".into(), 2, 1, methods(&["drop", "shop"]))
    );
    assert_eq!(
        get("Alt", "Main"),
        ("browser".into(), 1, 0, methods(&["stake"]))
    );
    // Not linked at all: only the hand-off worth enough.
    assert_eq!(
        get("Dropper", "Taker"),
        ("timing".into(), 1, 1, methods(&["drop"]))
    );
    assert_eq!(pairs.len(), 3, "{found:?}");
    let taker = db
        .linked_transfers(Some(4), 1, 50_000, 3, 50)
        .await
        .unwrap();
    assert!(taker.iter().all(|r| r.to == "Taker"), "{taker:?}");
    // A run just after UTC midnight splits Main's hand-offs over two days.
    let mut main: Vec<_> = found
        .iter()
        .filter(|r| r.from == "Main")
        .flat_map(|r| r.items.iter().cloned())
        .collect();
    main.sort();
    main.dedup();
    assert_eq!(main, ["rune_platebody", "rune_scimitar"]);
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn accounts_played_in_turns_are_told_apart(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    named(&db, 1, "Main").await;
    named(&db, 2, "Alt").await;
    let replay = |id, name_hash| NewReplay {
        id,
        name_hash,
        node_id: 10,
        revision: "289".into(),
    };
    db.start_replays(&[replay(1, 1), replay(2, 2)])
        .await
        .unwrap();
    // An hour each, started together: Main acts in the first ten minutes of
    // every twenty, Alt in the other ten, a click every 9 seconds.
    let moments = 1200usize;
    let bits = |on: &dyn Fn(usize) -> bool| {
        let mut bytes = vec![0u8; moments.div_ceil(8)];
        for i in (0..moments).filter(|&i| on(i) && i % 3 == 0) {
            bytes[i >> 3] |= 1 << (i & 7);
        }
        bytes
    };
    let store = |id, activity| ReplayStore {
        id,
        duration_ms: (moments as u32 * ACTIVITY_STEP_MS) as i32,
        complete: true,
        activity: Some(activity),
        ..ReplayStore::default()
    };
    db.store_replays(&[
        store(1, bits(&|i| (i / 200) % 2 == 0)),
        store(2, bits(&|i| (i / 200) % 2 == 1)),
    ])
    .await
    .unwrap();
    sqlx::query("UPDATE replays SET started_at = now() - interval '2 hours'")
        .execute(&pool)
        .await
        .unwrap();
    let ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM players ORDER BY name_hash")
        .fetch_all(&pool)
        .await
        .unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64;
    let day = 24 * 3600 * 1000;
    let turns = db
        .turns_between(ids[0], ids[1], now - day, now)
        .await
        .unwrap();
    assert_eq!((turns.moments, turns.both), (1200, 0), "{turns:?}");
    assert!(turns.alternating(), "{turns:?}");
    // Outside their sessions there's nothing to compare.
    let before = db
        .turns_between(ids[0], ids[1], now - 2 * day, now - day)
        .await
        .unwrap();
    assert_eq!(before, Turns::default());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn lobby_handoff_is_bound_to_one_authenticated_client_and_destination(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    db.report_world_status(10, 7, false).await.unwrap();
    db.advertise_world(
        10,
        &WorldEndpoint {
            id: 1,
            address: "world.example".into(),
            revision: 742,
            members: true,
            location: "Canada".into(),
            country: 38,
            activity: Some("Clan Wars".into()),
        },
        60,
    )
    .await
    .unwrap();
    db.report_world_status(11, 0, false).await.unwrap();
    let duplicate = WorldEndpoint {
        id: 1,
        address: "other.example".into(),
        revision: 742,
        members: false,
        location: "Otherworld".into(),
        country: 225,
        activity: None,
    };
    assert!(db.advertise_world(11, &duplicate, 60).await.is_err());
    db.retire_world(11).await.unwrap();
    assert!(db.start_lobby(-11, 123, 60).await.unwrap());
    assert!(!db.start_lobby(-11, 456, 60).await.unwrap());
    assert!(db.start_lobby(-12, 456, 60).await.unwrap());
    assert_eq!(db.live_worlds(60).await.unwrap().len(), 1);
    assert!(db.lobby_worlds(647, 60).await.unwrap().is_empty());
    let world = &db.lobby_worlds(742, 60).await.unwrap()[0];
    assert_eq!(world.players, 7);
    assert_eq!(
        (
            world.location.as_str(),
            world.country,
            world.activity.as_deref()
        ),
        ("Canada", 38, Some("Clan Wars"))
    );
    let ip: IpAddr = "192.0.2.1".parse().unwrap();
    let visit = LobbyVisit {
        client_session: 77,
        revision: 742,
    };
    let lobby = LoginAdmission {
        ip,
        max_per_ip: 1,
        allow_direct: false,
        visit: Some(visit),
        lobby_instance: Some(123),
    };
    let world = LoginAdmission {
        lobby_instance: None,
        ..lobby
    };
    assert_eq!(
        db.claim_login(
            42,
            10,
            60,
            Some(LoginAdmission {
                visit: None,
                ..world
            })
        )
        .await
        .unwrap(),
        Claim::BadSession
    );
    assert_eq!(
        db.claim_login(42, 10, 60, Some(world)).await.unwrap(),
        Claim::BadSession
    );
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        claimed(None)
    );
    assert_eq!(
        db.claim_login(
            42,
            -12,
            60,
            Some(LoginAdmission {
                lobby_instance: Some(456),
                ..lobby
            })
        )
        .await
        .unwrap(),
        Claim::Busy { node: -11 }
    );
    db.leave_lobby(42, -11, 456, None, None).await.unwrap();
    assert_eq!(
        db.claim_login(42, 10, 60, Some(world)).await.unwrap(),
        Claim::Busy { node: -11 }
    );
    db.leave_lobby(42, -11, 123, Some((visit, ip, Some(10))), None)
        .await
        .unwrap();
    let back = LoginAdmission {
        lobby_instance: Some(456),
        ..lobby
    };
    for bad in [
        LoginAdmission {
            visit: None,
            ..back
        },
        LoginAdmission {
            ip: "192.0.2.2".parse().unwrap(),
            ..back
        },
        LoginAdmission {
            visit: Some(LobbyVisit {
                client_session: 78,
                ..visit
            }),
            ..back
        },
        LoginAdmission {
            visit: Some(LobbyVisit {
                revision: 647,
                ..visit
            }),
            ..back
        },
    ] {
        assert_eq!(
            db.claim_login(42, -12, 60, Some(bad)).await.unwrap(),
            Claim::BadSession
        );
    }
    assert_eq!(
        db.claim_login(42, -12, 60, Some(back)).await.unwrap(),
        claimed(None)
    );
    let handoff: bool = sqlx::query_scalar(
        "SELECT num_nonnulls(lobby_until, lobby_session, lobby_ip, lobby_revision, lobby_target) > 0
         FROM players WHERE name_hash = 42",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!handoff);
    db.leave_lobby(42, -12, 456, Some((visit, ip, Some(10))), None)
        .await
        .unwrap();
    for (node, bad) in [
        (
            11,
            LoginAdmission {
                allow_direct: true,
                ..world
            },
        ),
        (11, world),
        (
            10,
            LoginAdmission {
                ip: "192.0.2.2".parse().unwrap(),
                ..world
            },
        ),
        (
            10,
            LoginAdmission {
                visit: Some(LobbyVisit {
                    client_session: 78,
                    ..visit
                }),
                ..world
            },
        ),
        (
            10,
            LoginAdmission {
                visit: Some(LobbyVisit {
                    revision: 647,
                    ..visit
                }),
                ..world
            },
        ),
    ] {
        assert_eq!(
            db.claim_login(42, node, 60, Some(bad)).await.unwrap(),
            Claim::BadSession
        );
    }
    assert_eq!(
        db.claim_login(42, 10, 60, Some(world)).await.unwrap(),
        claimed(None)
    );
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        Claim::Busy { node: 10 }
    );
    db.store_logout_save(42, 10, &save()).await.unwrap();
    let online_ip: Option<String> =
        sqlx::query_scalar("SELECT host(online_ip) FROM players WHERE name_hash = 42")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        online_ip, None,
        "a world logout ends the address with the session"
    );
    assert_eq!(
        db.claim_login(42, 10, 60, Some(world)).await.unwrap(),
        Claim::BadSession
    );
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        claimed(None)
    );
    db.leave_lobby(42, -11, 123, Some((visit, ip, None)), None)
        .await
        .unwrap();
    let legacy = LoginAdmission {
        allow_direct: true,
        visit: None,
        ..world
    };
    assert_eq!(
        db.claim_login(42, 10, 60, Some(legacy)).await.unwrap(),
        Claim::BadSession
    );
    query("UPDATE players SET lobby_until = now() - interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        db.claim_login(42, 10, 60, Some(world)).await.unwrap(),
        Claim::BadSession
    );
    assert_eq!(db.load_save(42).await.unwrap(), Some(save()));
    query("UPDATE world_status SET updated_at = now() - interval '2 minutes' WHERE node_id = -11")
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.start_lobby(-11, 789, 60).await.unwrap());
    assert!(!db.renew_lobby(-11, 123, 0, 60).await.unwrap());
    db.stop_lobby(-11, 123).await.unwrap();
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        Claim::BadSession
    );
    assert!(db.renew_lobby(-11, 789, 0, 60).await.unwrap());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn lobbies_release_their_players_when_stopped_or_taken_over(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    assert!(db.start_lobby(-11, 1, 60).await.unwrap());
    let lobby = LoginAdmission {
        ip: "192.0.2.1".parse().unwrap(),
        max_per_ip: 1,
        allow_direct: false,
        visit: Some(LobbyVisit {
            client_session: 77,
            revision: 742,
        }),
        lobby_instance: Some(1),
    };
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        claimed(None)
    );
    query("UPDATE world_status SET updated_at = now() - interval '2 minutes' WHERE node_id = -11")
        .execute(&pool)
        .await
        .unwrap();
    assert!(db.start_lobby(-11, 2, 60).await.unwrap());
    assert!(db.session_owner(42).await.unwrap().is_none());

    let lobby = LoginAdmission {
        lobby_instance: Some(2),
        ..lobby
    };
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        claimed(None)
    );
    db.stop_lobby(-11, 1).await.unwrap();
    assert_eq!(
        db.session_owner(42).await.unwrap().map(|owner| owner.node),
        Some(-11)
    );
    db.stop_lobby(-11, 2).await.unwrap();
    assert!(db.session_owner(42).await.unwrap().is_none());
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn lobby_and_world_share_an_atomic_address_limit(pool: PgPool) {
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&NewPlayer {
        display_name: "Second",
        ..player(43)
    })
    .await
    .unwrap();
    db.report_world_status(10, 0, false).await.unwrap();
    assert!(db.start_lobby(-11, 1, 60).await.unwrap());
    let a = LoginAdmission {
        ip: "2001:db8::1".parse().unwrap(),
        max_per_ip: 1,
        allow_direct: true,
        visit: None,
        lobby_instance: None,
    };
    let b = LoginAdmission {
        ip: "2001:db8::2".parse().unwrap(),
        lobby_instance: Some(1),
        ..a
    };
    let (a, b) = join!(
        db.claim_login(42, 10, 60, Some(a)),
        db.claim_login(43, -11, 60, Some(b))
    );
    let claims = [a.unwrap(), b.unwrap()];
    assert!(claims.contains(&Claim::IpLimit));
    assert!(claims.contains(&claimed(None)));
    db.create_player(&NewPlayer {
        display_name: "Third",
        ..player(44)
    })
    .await
    .unwrap();
    let a = LoginAdmission {
        ip: "192.0.2.11".parse().unwrap(),
        max_per_ip: 1,
        allow_direct: true,
        visit: None,
        lobby_instance: None,
    };
    let b = LoginAdmission {
        ip: "192.0.2.12".parse().unwrap(),
        lobby_instance: Some(1),
        ..a
    };
    let (world, lobby) = join!(
        db.claim_login(44, 10, 60, Some(a)),
        db.claim_login(44, -11, 60, Some(b))
    );
    match (world.unwrap(), lobby.unwrap()) {
        (Claim::Claimed { .. }, Claim::Busy { node: 10 })
        | (Claim::Busy { node: -11 }, Claim::Claimed { .. }) => {}
        other => panic!("concurrent account claims: {other:?}"),
    }
}

/// A raised address limit (a test server's bots behind one address): three
/// accounts from one address may play, the fourth is refused, and one leaving
/// lets it in.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_raised_address_limit_admits_that_many_players(pool: PgPool) {
    let db = Db::from_pool(pool);
    let names = ["Bot one", "Bot two", "Bot three", "Bot four"];
    for (hash, name) in (60..).zip(names) {
        db.create_player(&NewPlayer {
            display_name: name,
            ..player(hash)
        })
        .await
        .unwrap();
    }
    db.report_world_status(10, 0, false).await.unwrap();
    let admission = LoginAdmission {
        ip: "203.0.113.7".parse().unwrap(),
        max_per_ip: 3,
        allow_direct: true,
        visit: None,
        lobby_instance: None,
    };
    for hash in 60..63 {
        assert_eq!(
            db.claim_login(hash, 10, 60, Some(admission)).await.unwrap(),
            claimed(None),
            "player {hash} plays"
        );
    }
    assert_eq!(
        db.claim_login(63, 10, 60, Some(admission)).await.unwrap(),
        Claim::IpLimit
    );
    let other = LoginAdmission {
        ip: "198.51.100.1".parse().unwrap(),
        ..admission
    };
    assert_eq!(
        db.claim_login(63, 10, 60, Some(other)).await.unwrap(),
        claimed(None),
        "another address keeps its own count"
    );
    assert!(db.release_session(63, 10).await.unwrap());
    assert!(db.release_session(60, 10).await.unwrap());
    assert_eq!(
        db.claim_login(63, 10, 60, Some(admission)).await.unwrap(),
        claimed(None),
        "a player leaving frees a place"
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn chat_filters_live_on_the_account(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    sqlx::query("UPDATE account_details SET public_chat = 1, private_chat = 2, trade_chat = 3")
        .execute(&pool)
        .await
        .unwrap();
    // No save yet: the claim still carries the account's filters.
    assert_eq!(
        db.claim_session(42, 1, 60).await.unwrap(),
        Claim::Claimed {
            save: None,
            took_over: None,
            chat_filters: [1, 2, 3],
        }
    );

    let filtered = PlayerSave {
        public_chat: 2,
        private_chat: 1,
        trade_chat: 0,
        ..save()
    };
    assert_eq!(
        db.store_save(42, 1, &filtered).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(db.load_save(42).await.unwrap().unwrap(), filtered);
    let kept: (i16, i16, i16) = sqlx::query_as(
        "SELECT public_chat, private_chat, trade_chat FROM save_history ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        kept,
        (2, 1, 0),
        "a save point keeps the filters it was saved with"
    );
    assert!(db.release_session(42, 1).await.unwrap());

    let lobby = LoginAdmission {
        ip: "192.0.2.1".parse().unwrap(),
        max_per_ip: 3,
        allow_direct: true,
        visit: None,
        lobby_instance: Some(456),
    };
    assert!(db.start_lobby(-11, 456, 60).await.unwrap());
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        Claim::Claimed {
            save: None,
            took_over: None,
            chat_filters: [2, 1, 0],
        }
    );
    // A lobby that never had the player's filters leaves them alone.
    db.leave_lobby(42, -11, 456, None, None).await.unwrap();
    assert_eq!(
        db.claim_login(42, -11, 60, Some(lobby)).await.unwrap(),
        Claim::Claimed {
            save: None,
            took_over: None,
            chat_filters: [2, 1, 0],
        }
    );
    db.leave_lobby(42, -11, 456, None, Some([0, 2, 1]))
        .await
        .unwrap();
    assert_eq!(db.load_save(42).await.unwrap().unwrap().private_chat, 2);
    assert_eq!(db.load_save(42).await.unwrap().unwrap().trade_chat, 1);
}

/// Players claiming one display name while others register it, all at once:
/// exactly one of them gets it. Registrations start first in even rounds and
/// last in odd ones, so each kind wins some rounds.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_name_raced_for_goes_to_one_player(pool: PgPool) {
    let racing = PgPoolOptions::new()
        .max_connections(10)
        .connect_with((*pool.connect_options()).clone())
        .await
        .unwrap();
    let db = Db::from_pool(racing);
    for hash in 1..=8 {
        db.create_player(&player(hash)).await.unwrap();
    }
    let mut registered = 0;
    for round in 0..20 {
        let name = rs_db::validate_name(&format!("Racer {round}")).unwrap();
        let claims = (1..=8).map(|hash| {
            let (db, name) = (db.clone(), name.clone());
            tokio::spawn(async move { db.claim_display_name(hash, &name).await.unwrap() })
        });
        let registrations = (0..2).map(|_| {
            let (db, name) = (db.clone(), name.clone());
            tokio::spawn(async move {
                db.create_player(&NewPlayer {
                    name_hash: name.hash,
                    display_name: &name.display,
                    ..player(name.hash)
                })
                .await
                .unwrap()
            })
        });
        let racers: Vec<_> = if round % 2 == 0 {
            registrations.chain(claims).collect()
        } else {
            claims.chain(registrations).collect()
        };
        let mut won = 0;
        for racer in racers {
            won += usize::from(racer.await.unwrap());
        }
        let holders: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM players WHERE lower(display_name) = lower($1)",
        )
        .bind(&name.display)
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!((won, holders), (1, 1), "round {round}");
        let by_registration: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM players WHERE name_hash = $1)")
                .bind(name.hash as i64)
                .fetch_one(&pool)
                .await
                .unwrap();
        registered += usize::from(by_registration);
    }
    assert!(
        (1..20).contains(&registered),
        "{registered} of 20 rounds went to a registration"
    );
}

/// A registration whose display name is another player's name is refused,
/// though its own name differs: `a__b` shows as "A B", the name of `a_b`.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_registration_cannot_show_another_players_name(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let a_b = to_userhash("a_b");
    db.create_player(&NewPlayer {
        name_hash: a_b,
        display_name: "A B",
        ..player(a_b)
    })
    .await
    .unwrap();
    assert!(
        db.claim_display_name(a_b, &rs_db::validate_name("Zed").unwrap())
            .await
            .unwrap()
    );
    sqlx::query("UPDATE players SET display_name_changed_at = now() - interval '36 days'")
        .execute(&pool)
        .await
        .unwrap();
    let doubled = to_userhash("a__b");
    assert_ne!(doubled, a_b);
    assert!(
        !db.create_player(&NewPlayer {
            name_hash: doubled,
            display_name: "A B",
            ..player(doubled)
        })
        .await
        .unwrap()
    );
}

/// The rules of Clan Settings (2011 wiki: Clan Settings rev 525637, Clan Chat
/// rev 525625, Clan Camp rev 525622): admins and above change the settings and
/// the clanmates they outrank, recruiters bring in Recruits, and an owner who
/// leaves or demotes themselves hands the clan to its deputy.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn clan_members_change_their_clan_by_the_rules(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for hash in [71, 72, 73, 74, 75, 76] {
        db.create_player(&player(hash)).await.unwrap();
    }
    let ClanFounded::Founded(clan) = db.found_clan(71, "The Spoons").await.unwrap() else {
        panic!("founded");
    };
    // 72 an admin, 73 a recruiter, 74 a recruit, 76 a general.
    assert!(db.add_clan_member(clan, 72, 100).await.unwrap());
    assert!(db.add_clan_member(clan, 73, 0).await.unwrap());
    assert!(db.add_clan_member(clan, 74, 0).await.unwrap());
    assert!(db.add_clan_member(clan, 76, 5).await.unwrap());
    sqlx::query("UPDATE clan_members SET recruiter = true WHERE player_id = (SELECT id FROM players WHERE name_hash = 73)")
        .execute(&pool)
        .await
        .unwrap();
    let rank_of = |record: &rs_db::ClanRecord, hash: u64| {
        record
            .members
            .iter()
            .find(|m| m.name_hash == hash)
            .map(|m| m.rank)
    };

    // Below admin, nothing about the clan changes; outside it, nothing at all.
    let talk = ClanEdit::Setting(ClanSetting::RankTalk(3));
    assert!(!db.clan_edit(76, &talk).await.unwrap().applied);
    let outsider = db.clan_edit(75, &talk).await.unwrap();
    assert!(!outsider.applied && outsider.clan.is_none());

    // An admin sets the settings, which the table's variables hold as the
    // client's scripts read them: the general settings variable (3) packs
    // recruiting (bit 0), clan time (bit 1) and the home world (bits 2-9).
    for setting in [
        ClanSetting::RankTalk(3),
        ClanSetting::RankKick(100),
        ClanSetting::AllowGuests(true),
        ClanSetting::TimeOffset(-90),
        ClanSetting::Recruiting(true),
        ClanSetting::ClanTime(true),
        ClanSetting::HomeWorld(25),
    ] {
        let done = db.clan_edit(72, &ClanEdit::Setting(setting)).await.unwrap();
        assert!(done.applied, "{setting:?}");
    }
    let record = db.clan_of(72).await.unwrap().unwrap();
    assert_eq!((record.rank_talk, record.rank_kick), (3, 100));
    assert!(record.allow_guests);
    assert_eq!(
        record.vars,
        [(0, ClanVar::Int(-90)), (3, ClanVar::Int(1 | 2 | 25 << 2))]
    );
    let off = db
        .clan_edit(72, &ClanEdit::Setting(ClanSetting::Recruiting(false)))
        .await
        .unwrap();
    assert!(off.applied);
    assert_eq!(
        off.clan.unwrap().vars[1],
        (3, ClanVar::Int(2 | 25 << 2)),
        "only its own bit"
    );
    // Values the lists don't offer.
    for setting in [
        ClanSetting::RankKick(-1),
        ClanSetting::RankTalk(50),
        ClanSetting::TimeOffset(45),
    ] {
        assert!(
            !db.clan_edit(72, &ClanEdit::Setting(setting))
                .await
                .unwrap()
                .applied
        );
    }

    // Clanmates: an admin changes a lower rank, to any rank the list offers.
    let member = |target: u64, rank: i16| ClanEdit::Member {
        target,
        rank,
        job: "Elder".into(),
        recruiter: true,
        rcw_leader: true,
    };
    let done = db.clan_edit(72, &member(74, 3)).await.unwrap();
    assert!(done.applied);
    let record = done.clan.unwrap();
    let changed = record.members.iter().find(|m| m.name_hash == 74).unwrap();
    assert_eq!(
        (
            changed.rank,
            changed.job.as_str(),
            changed.recruiter,
            changed.rcw_leader
        ),
        (3, "Elder", true, true)
    );
    assert!(
        !db.clan_edit(72, &member(73, -1)).await.unwrap().applied,
        "no such rank"
    );
    assert!(
        !db.clan_edit(72, &member(73, 50)).await.unwrap().applied,
        "no such rank"
    );
    assert!(
        !db.clan_edit(72, &member(73, 126)).await.unwrap().applied,
        "never an owner"
    );
    // No source limits an admin to ranks below their own: Admin and Deputy
    // Owner are on the list the client offers.
    let done = db.clan_edit(72, &member(73, 125)).await.unwrap();
    assert_eq!(rank_of(&done.clan.unwrap(), 73), Some(125));
    assert!(
        !db.clan_edit(72, &member(73, 0)).await.unwrap().applied,
        "an admin cannot change a deputy owner"
    );
    assert!(
        !db.clan_edit(72, &member(71, 5)).await.unwrap().applied,
        "the owner"
    );
    assert!(
        !db.clan_edit(76, &member(74, 0)).await.unwrap().applied,
        "a general is no admin"
    );
    assert!(
        !db.clan_edit(72, &member(75, 0)).await.unwrap().applied,
        "not in the clan"
    );
    // The owner changes any rank on the list.
    let done = db.clan_edit(71, &member(73, 100)).await.unwrap();
    assert_eq!(rank_of(&done.clan.unwrap(), 73), Some(100));
    let done = db.clan_edit(71, &member(73, 125)).await.unwrap();
    assert_eq!(rank_of(&done.clan.unwrap(), 73), Some(125));

    // Kick: an admin takes out a general, not the owner, not themselves.
    assert!(
        !db.clan_edit(72, &ClanEdit::Remove { target: 71 })
            .await
            .unwrap()
            .applied
    );
    assert!(
        !db.clan_edit(72, &ClanEdit::Remove { target: 72 })
            .await
            .unwrap()
            .applied
    );
    assert!(
        !db.clan_edit(76, &ClanEdit::Remove { target: 74 })
            .await
            .unwrap()
            .applied
    );
    let done = db
        .clan_edit(72, &ClanEdit::Remove { target: 76 })
        .await
        .unwrap();
    assert!(done.applied);
    assert_eq!(done.departed, [76]);
    assert_eq!(db.clan_of(76).await.unwrap(), None);

    // Invitations: the invitee joins at Recruit, once, on the word of a
    // clanmate who may recruit (here 74, marked a recruiter above).
    for hash in [77, 78] {
        db.create_player(&player(hash)).await.unwrap();
    }
    let joined = db.clan_join(clan, 74, 75).await.unwrap();
    assert!(joined.applied);
    assert_eq!(rank_of(&joined.clan.unwrap(), 75), Some(0));
    assert!(
        !db.clan_join(clan, 74, 75).await.unwrap().applied,
        "one clan each"
    );
    // A Recruit who is no recruiter cannot bring anyone in, nor can an outsider.
    assert!(db.add_clan_member(clan, 77, 0).await.unwrap());
    assert!(!db.clan_join(clan, 77, 78).await.unwrap().applied);
    assert!(!db.clan_join(clan, 76, 78).await.unwrap().applied);
    assert_eq!(db.clan_of(78).await.unwrap(), None);

    // The owner leaves: the deputy owner (73) is promoted. The new owner has no
    // deputy, and no source says what happens then: nothing is done.
    let left = db.clan_edit(71, &ClanEdit::Leave).await.unwrap();
    assert!(left.applied);
    assert_eq!(left.departed, [71]);
    let record = left.clan.unwrap();
    assert_eq!(rank_of(&record, 73), Some(126));
    assert_eq!(rank_of(&record, 71), None);
    assert_eq!(db.clan_of(71).await.unwrap(), None);
    assert!(!db.clan_edit(73, &ClanEdit::Leave).await.unwrap().applied);
    assert!(
        !db.clan_edit(73, &member(73, 100)).await.unwrap().applied,
        "no deputy owner to hand the clan to"
    );
    // The owner demotes themselves to Admin or below ("Changing Clan Owner",
    // Clan Chat rev 525625): the deputy owner (74) becomes the owner.
    assert!(db.clan_edit(73, &member(74, 125)).await.unwrap().applied);
    assert!(
        !db.clan_edit(73, &member(73, 125)).await.unwrap().applied,
        "no source for a demotion to Deputy Owner"
    );
    let done = db.clan_edit(73, &member(73, 100)).await.unwrap();
    assert!(done.applied);
    let record = done.clan.unwrap();
    assert_eq!(rank_of(&record, 74), Some(126));
    assert_eq!(rank_of(&record, 73), Some(100));
    // Anyone else leaves.
    let left = db.clan_edit(73, &ClanEdit::Leave).await.unwrap();
    assert!(left.applied);
    assert_eq!(db.clan_of(73).await.unwrap(), None);
}

/// Founding a clan from a full charter: the owner and four co-founders join in
/// one go, the co-founders as Recruits, and a refused founding leaves nothing.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_clan_is_founded_with_its_four_co_founders(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for hash in [81, 82, 83, 84, 85, 86, 87] {
        db.create_player(&player(hash)).await.unwrap();
    }
    assert!(!db.clan_name_taken("Spoons").await.unwrap());
    // One of the co-founders is in a clan already: nothing is founded.
    let ClanFounded::Founded(other) = db.found_clan(86, "Forks").await.unwrap() else {
        panic!("founded");
    };
    assert!(db.clan_name_taken("forks").await.unwrap());
    assert_eq!(
        db.found_clan_with(81, "Spoons", &[82, 83, 84, 86])
            .await
            .unwrap(),
        ClanFounded::AlreadyInClan
    );
    assert_eq!(db.clan_of(81).await.unwrap(), None);
    assert!(!db.clan_name_taken("Spoons").await.unwrap());
    // A taken name, whatever its case.
    assert_eq!(
        db.found_clan_with(81, "FORKS", &[82, 83, 84, 85])
            .await
            .unwrap(),
        ClanFounded::NameTaken
    );
    assert_eq!(db.clan_of(82).await.unwrap(), None);
    // Not registered, and the same player twice.
    assert_eq!(
        db.found_clan_with(81, "Spoons", &[82, 83, 84, 99])
            .await
            .unwrap(),
        ClanFounded::Unregistered
    );
    assert_eq!(
        db.found_clan_with(81, "Spoons", &[82, 83, 84, 82])
            .await
            .unwrap(),
        ClanFounded::AlreadyInClan
    );

    let ClanFounded::Founded(clan) = db
        .found_clan_with(81, "Spoons", &[82, 83, 84, 85])
        .await
        .unwrap()
    else {
        panic!("founded");
    };
    assert_ne!(clan, other);
    let record = db.clan_of(83).await.unwrap().expect("in the clan");
    assert_eq!(record.name, "Spoons");
    let members: Vec<(u64, i16)> = record
        .members
        .iter()
        .map(|m| (m.name_hash, m.rank))
        .collect();
    assert_eq!(
        members,
        [(81, 126), (82, 0), (83, 0), (84, 0), (85, 0)],
        "the owner, then the co-founders as Recruits, as they signed"
    );
}

#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_changed_display_name_is_held_for_35_days(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    let name = |n: &str| rs_db::validate_name(n).unwrap();
    db.create_player(&player(42)).await.unwrap();
    db.create_player(&player(43)).await.unwrap();

    assert!(db.claim_display_name(42, &name("zezima")).await.unwrap());
    let row: (String, Option<String>, bool) = sqlx::query_as(
        "SELECT display_name, previous_display_name, display_name_changed_at IS NOT NULL
         FROM players WHERE name_hash = 42",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        row,
        ("Zezima".to_string(), Some("Test 42".to_string()), true)
    );

    // A change of case only is no rename.
    assert!(db.claim_display_name(42, &name("ZEZIMA")).await.unwrap());
    let previous: Option<String> =
        sqlx::query_scalar("SELECT previous_display_name FROM players WHERE name_hash = 42")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(previous.as_deref(), Some("Test 42"));

    let held = name("Test 42");
    assert!(!db.display_name_free(43, &held).await.unwrap());
    assert!(!db.claim_display_name(43, &held).await.unwrap());
    assert!(db.name_taken(&held).await.unwrap());
    assert!(
        !db.create_player(&NewPlayer {
            name_hash: held.hash,
            display_name: &held.display,
            ..player(held.hash)
        })
        .await
        .unwrap()
    );
    // Its owner can take it back.
    assert!(db.display_name_free(42, &held).await.unwrap());

    sqlx::query("UPDATE players SET display_name_changed_at = now() - interval '36 days'")
        .execute(&pool)
        .await
        .unwrap();
    assert!(!db.name_taken(&held).await.unwrap());
    assert!(db.claim_display_name(43, &held).await.unwrap());
}

const COINS: i32 = 995;
const COAL: i32 = 453;

fn place(slot: i16, sell: bool, obj: i32, count: i32, price: i32) -> rs_db::StockmarketOp {
    rs_db::StockmarketOp::Place {
        slot,
        sell,
        obj,
        count,
        price,
    }
}

/// A save that carries the Grand Exchange steps `ops`.
fn steps(ops: &[(i64, rs_db::StockmarketOp)]) -> PlayerSave {
    PlayerSave {
        stockmarket_ops: ops.to_vec(),
        stockmarket_coins: COINS,
        ..save()
    }
}

/// The book's copy of player `name_hash`'s slots.
async fn book(db: &Db, name_hash: u64) -> rs_db::StockmarketState {
    db.stockmarket_state(name_hash).await.unwrap().unwrap()
}

/// The slot's box as (obj, count) pairs.
fn boxed(s: &rs_db::StockmarketSlot) -> Vec<(i32, i32)> {
    s.collect_objs
        .iter()
        .zip(&s.collect_counts)
        .map(|(&o, &n)| (o, n))
        .collect()
}

/// A player's Grand Exchange steps go with their save: applied only for the
/// world that holds their session, each once though a save is sent again,
/// and read back by the login that claims it. A save without steps leaves
/// the slots alone. An import (a first save) writes them whole.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn a_players_steps_go_with_their_save(pool: PgPool) {
    use rs_db::StockmarketOp::{Abort, Take};
    let db = Db::from_pool(pool);
    db.create_player(&player(42)).await.unwrap();
    db.claim_session(42, 1, 60).await.unwrap();

    let placed = [
        (1, place(1, true, COAL, 1000, 228)),
        (2, place(4, false, 1333, 1, 15_000)),
    ];
    assert_eq!(
        db.store_save(42, 1, &steps(&placed)).await.unwrap(),
        SaveResult::Stored
    );
    let held = book(&db, 42).await;
    assert_eq!(held.op_seq, 2);
    assert_eq!(
        held.slots.iter().map(|s| s.slot).collect::<Vec<_>>(),
        [1, 4]
    );
    let coal = &held.slots[0];
    assert_eq!(
        (coal.state, coal.obj, coal.count, coal.price),
        (2 | 8, COAL, 1000, 228)
    );
    assert!(
        coal.seq >= 10_000_000_000_000,
        "the book's order, after any older offer"
    );
    assert!(held.slots[1].seq > coal.seq, "placed after");
    assert_eq!(
        db.load_save(42).await.unwrap().unwrap().stockmarket,
        Some(held.slots.clone())
    );

    // World 2 doesn't hold the session: refused, and nothing is applied.
    assert_eq!(
        db.store_save(42, 2, &steps(&[(3, Abort { slot: 1 })]))
            .await
            .unwrap(),
        SaveResult::NotOwner
    );
    assert_eq!(book(&db, 42).await.slots, held.slots);

    // A save without steps leaves them, and the next login reads them.
    assert_eq!(
        db.store_logout_save(42, 1, &save()).await.unwrap(),
        SaveResult::Stored
    );
    match db.claim_session(42, 2, 60).await.unwrap() {
        Claim::Claimed {
            save: Some(save), ..
        } => {
            assert_eq!(save.stockmarket, Some(held.slots.clone()));
            assert_eq!(save.stockmarket_op_seq, 2);
            assert_eq!(save.stockmarket_rev, held.rev);
        }
        _ => panic!("expected the save"),
    }

    // Sent again with a new step (its answer was lost): only the new step.
    let again = [placed[0], placed[1], (3, Abort { slot: 1 })];
    assert_eq!(
        db.store_save(42, 2, &steps(&again)).await.unwrap(),
        SaveResult::Stored
    );
    let aborted = book(&db, 42).await;
    assert_eq!(aborted.op_seq, 3);
    assert_eq!(aborted.slots.len(), 2, "no offer placed twice");
    assert_eq!(aborted.slots[0].state, 5 | 8);
    assert_eq!(
        boxed(&aborted.slots[0]),
        [(COAL, 1000), (-1, 0)],
        "the coal back"
    );
    assert!(aborted.rev > held.rev);
    assert!(aborted.slots[0].rev > held.slots[0].rev);
    assert_eq!(aborted.slots[1], held.slots[1], "the other slot untouched");

    // Collected: the finished offer is gone.
    let take = Take {
        slot: 1,
        obj: COAL,
        count: 1000,
    };
    assert_eq!(
        db.store_save(42, 2, &steps(&[(4, take)])).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(book(&db, 42).await.slots, [held.slots[1].clone()]);

    // Every step sent again (an old save's answer was lost): the emptied
    // slot stays empty. Placed a second time, the coal would be sold twice.
    let all = [placed[0], placed[1], (3, Abort { slot: 1 }), (4, take)];
    assert_eq!(
        db.store_save(42, 2, &steps(&all)).await.unwrap(),
        SaveResult::Stored
    );
    assert_eq!(
        book(&db, 42).await.slots,
        [held.slots[1].clone()],
        "applied once"
    );

    // An import writes a first save's slots whole.
    db.create_player(&player(43)).await.unwrap();
    let imported = PlayerSave {
        stockmarket: Some(vec![held.slots[1].clone()]),
        ..save()
    };
    assert!(db.import_save(43, &imported).await.unwrap());
    let theirs = book(&db, 43).await;
    assert_eq!(theirs.slots.len(), 1);
    assert_eq!((theirs.slots[0].slot, theirs.slots[0].obj), (4, 1333));
}

/// Offers that cross trade at the earlier offer's price, oldest first, bit
/// by bit; the buyer gets the difference back, in the box's first space,
/// then the objs. Each other player whose offer traded is told on the
/// `stockmarket` channel. Offers that do not cross wait.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn crossing_offers_trade_at_the_earlier_offers_price(pool: PgPool) {
    let db = Db::from_pool(pool);
    for p in 1..=3 {
        db.create_player(&player(p)).await.unwrap();
        db.claim_session(p, 1, 60).await.unwrap();
    }
    let mut listener = db.stockmarket_listen().await.unwrap();

    // 10 coal on sale at 213; then 4 wanted at 214.
    db.store_save(1, 1, &steps(&[(1, place(0, true, COAL, 10, 213))]))
        .await
        .unwrap();
    db.store_save(2, 1, &steps(&[(1, place(0, false, COAL, 4, 214))]))
        .await
        .unwrap();
    let buy = &book(&db, 2).await.slots[0];
    assert_eq!(
        (buy.state, buy.completed_count, buy.completed_gold),
        (5, 4, 852)
    );
    assert_eq!(
        boxed(buy),
        [(COINS, 4), (COAL, 4)],
        "the change, then the coal"
    );
    let sale = &book(&db, 1).await.slots[0];
    assert_eq!(
        (sale.state, sale.completed_count, sale.completed_gold),
        (2 | 8, 4, 852)
    );
    assert_eq!(boxed(sale), [(COINS, 852), (-1, 0)]);
    let told = tokio::time::timeout(std::time::Duration::from_secs(5), listener.recv())
        .await
        .expect("a notice")
        .unwrap();
    assert_eq!(
        told,
        Some(1),
        "the seller's world is told; the buyer's has the answer"
    );

    // A cheaper sale placed later waits its turn: 8 wanted at 220 take the
    // first sale's 6 at 213, then 2 of the second's at 200.
    db.store_save(3, 1, &steps(&[(1, place(0, true, COAL, 10, 200))]))
        .await
        .unwrap();
    db.store_save(2, 1, &steps(&[(2, place(1, false, COAL, 8, 220))]))
        .await
        .unwrap();
    let buy = &book(&db, 2).await.slots[1];
    assert_eq!((buy.state, buy.completed_count), (5, 8));
    assert_eq!(buy.completed_gold, 6 * 213 + 2 * 200);
    assert_eq!(boxed(buy), [(COINS, 6 * 7 + 2 * 20), (COAL, 8)]);
    assert_eq!(
        book(&db, 1).await.slots[0].state,
        5 | 8,
        "the first sale is done"
    );
    let second = &book(&db, 3).await.slots[0];
    assert_eq!((second.state, second.completed_count), (2 | 8, 2));
    let mut told = Vec::new();
    while let Ok(note) =
        tokio::time::timeout(std::time::Duration::from_millis(500), listener.recv()).await
    {
        told.push(note.unwrap().unwrap());
    }
    told.sort_unstable();
    assert_eq!(told, [1, 3]);

    // A buy below every price waits.
    db.store_save(1, 1, &steps(&[(2, place(1, false, COAL, 5, 199))]))
        .await
        .unwrap();
    let waiting = &book(&db, 1).await.slots[1];
    assert_eq!((waiting.state, waiting.completed_count), (2, 0));
}

/// World 1 and World 2 share the book. Players on each place offers for
/// the same coal at once: each coal trades once, and no coins or coal are
/// made or lost.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn two_worlds_placing_crossing_offers_at_once_trade_each_coal_once(pool: PgPool) {
    use rs_db::StockmarketOp::{Abort, Take};
    let db = Db::from_pool(pool);
    let world = |p: u64| if p.is_multiple_of(2) { 2 } else { 1 };
    for p in 1..=4 {
        db.create_player(&player(p)).await.unwrap();
        db.claim_session(p, world(p), 60).await.unwrap();
    }
    // Each player's next step number.
    let mut next = [0i64; 5];
    let mut step = |p: usize| {
        next[p] += 1;
        next[p]
    };
    for round in 0..10 {
        let obj = COAL + round * 2;
        // A sale on World 1 and a buy on World 2 at once, then a buy on
        // each world at once for what is left.
        let sale = steps(&[(step(1), place(0, true, obj, 10, 200))]);
        let buy = steps(&[(step(2), place(0, false, obj, 7, 210))]);
        let (a, b) = join!(db.store_save(1, 1, &sale), db.store_save(2, 2, &buy));
        assert_eq!(
            (a.unwrap(), b.unwrap()),
            (SaveResult::Stored, SaveResult::Stored)
        );
        let (buy3, buy4) = (
            steps(&[(step(3), place(0, false, obj, 7, 205))]),
            steps(&[(step(4), place(0, false, obj, 7, 205))]),
        );
        let (c, d) = join!(db.store_save(3, 1, &buy3), db.store_save(4, 2, &buy4));
        assert_eq!(
            (c.unwrap(), d.unwrap()),
            (SaveResult::Stored, SaveResult::Stored)
        );

        let mut slots = Vec::new();
        for p in 1..=4 {
            slots.push(book(&db, p).await.slots[0].clone());
        }
        let sold = slots[0].completed_count;
        let bought: i32 = slots[1..].iter().map(|s| s.completed_count).sum();
        assert_eq!((sold, bought), (10, 10), "round {round}: each coal once");
        let in_boxes = |obj: i32| -> i64 {
            slots
                .iter()
                .flat_map(boxed)
                .filter(|&(o, _)| o == obj)
                .map(|(_, n)| n as i64)
                .sum()
        };
        assert_eq!(
            in_boxes(obj),
            10,
            "round {round}: the coal, in the buyers' boxes"
        );
        // The buyers paid 7 x 210 and 2 x 7 x 205 up front: it is in the
        // boxes, or still held by the buys.
        let held: i64 = slots[1..]
            .iter()
            .map(|s| (s.count - s.completed_count) as i64 * s.price as i64)
            .sum();
        assert_eq!(
            in_boxes(COINS) + held,
            7 * 210 + 2 * 7 * 205,
            "round {round}: coins kept"
        );
        assert_eq!(
            slots[0].completed_gold,
            slots[1..].iter().map(|s| s.completed_gold).sum::<i32>(),
            "round {round}: the seller got what the buyers paid"
        );

        // Each player aborts and collects everything, for the next round.
        for p in 1..=4 {
            let ops = [
                (step(p), Abort { slot: 0 }),
                (
                    step(p),
                    Take {
                        slot: 0,
                        obj: COINS,
                        count: i32::MAX,
                    },
                ),
                (
                    step(p),
                    Take {
                        slot: 0,
                        obj,
                        count: i32::MAX,
                    },
                ),
            ];
            let p = p as u64;
            assert_eq!(
                db.store_save(p, world(p), &steps(&ops)).await.unwrap(),
                SaveResult::Stored
            );
            assert!(
                book(&db, p).await.slots.is_empty(),
                "round {round}: player {p} cleared"
            );
        }
    }
}

/// Offers saved before the book matched (by a world without matching)
/// trade when a world connects.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn the_book_trades_offers_saved_before_it_matched(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for p in 1..=2 {
        db.create_player(&player(p)).await.unwrap();
    }
    for (p, state, price, seq) in [(1u64, 2 | 8, 200, 5i64), (2, 2, 230, 9)] {
        query(
            "INSERT INTO stockmarket_slots (player_id, slot, state, obj, price, count, \
             completed_count, completed_gold, seq, collect_objs, collect_counts) \
             SELECT id, 0, $2, $3, $4, 5, 0, 0, $5, '{-1,-1}', '{0,0}' FROM players WHERE name_hash = $1",
        )
        .bind(p as i64)
        .bind(state as i16)
        .bind(COAL)
        .bind(price)
        .bind(seq)
        .execute(&pool)
        .await
        .unwrap();
    }
    assert_eq!(db.stockmarket_match_book(COINS).await.unwrap(), 1);
    let sale = &book(&db, 1).await.slots[0];
    assert_eq!(
        (sale.state, sale.completed_gold),
        (5 | 8, 1000),
        "at the older sale's 200"
    );
    let buy = &book(&db, 2).await.slots[0];
    assert_eq!(boxed(buy), [(COINS, 150), (COAL, 5)]);
    assert_eq!(
        db.stockmarket_match_book(COINS).await.unwrap(),
        0,
        "nothing left"
    );
}

/// The player row `name_hash` was given.
async fn player_id(pool: &PgPool, name_hash: u64) -> i64 {
    sqlx::query_scalar("SELECT id FROM players WHERE name_hash = $1")
        .bind(name_hash as i64)
        .fetch_one(pool)
        .await
        .unwrap()
}

/// 2011's statuses: Unregistered, then Pending Confirmation once an address
/// is entered, then Registered once its code is. Changing the address keeps
/// the old one registered until the new code is entered.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn email_registration_moves_through_2011s_statuses(pool: PgPool) {
    use rs_db::email_status::{PENDING, REGISTERED, UNREGISTERED};
    let db = Db::from_pool(pool.clone());
    db.create_player(&player(42)).await.unwrap();
    let id = player_id(&pool, 42).await;
    let reg = |db: Db| async move { db.email_registration(id).await.unwrap().unwrap() };

    let fresh = reg(db.clone()).await;
    assert_eq!(
        (fresh.status, fresh.email, fresh.pending),
        (UNREGISTERED, None, None)
    );
    assert_eq!((fresh.code_hash, fresh.sent_secs_ago), (None, None));
    assert!(db.email_registration(id + 1).await.unwrap().is_none());

    // The email says when its code runs out.
    let expiry = db.email_code_expiry(48).await.unwrap();
    let now: i64 = sqlx::query_scalar("SELECT extract(epoch FROM now())::bigint")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!((expiry.until - now - 48 * 3600).abs() <= 5, "{expiry:?}");
    assert!(
        expiry.says.ends_with(" UTC") && expiry.says.contains(" at "),
        "{expiry:?}"
    );
    let until = expiry.until;

    assert!(
        db.begin_email_registration(id, "Zezima@Example.com", "hash1", until)
            .await
            .unwrap()
    );
    let pending = reg(db.clone()).await;
    assert_eq!(pending.status, PENDING);
    assert_eq!(pending.pending.as_deref(), Some("Zezima@Example.com"));
    assert_eq!(pending.code_hash.as_deref(), Some("hash1"));
    assert!(matches!(pending.sent_secs_ago, Some(0..=5)), "{pending:?}");
    // enter_code.ws finds it by the address, in any case.
    let found = db
        .pending_email_codes("zezima@example.COM", 5)
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].player_id, found[0].code_hash.as_str()),
        (id, "hash1")
    );
    assert!(
        db.pending_email_codes("other@example.com", 5)
            .await
            .unwrap()
            .is_empty()
    );

    // Only the code still waiting registers it.
    assert_eq!(db.confirm_email(id, "hash0").await.unwrap(), None);
    assert_eq!(reg(db.clone()).await.status, PENDING);
    assert_eq!(
        db.confirm_email(id, "hash1").await.unwrap().as_deref(),
        Some("Zezima@Example.com")
    );
    let registered = reg(db.clone()).await;
    assert_eq!(registered.status, REGISTERED);
    assert_eq!(registered.email.as_deref(), Some("Zezima@Example.com"));
    assert_eq!((registered.pending, registered.code_hash), (None, None));
    assert_eq!(db.confirm_email(id, "hash1").await.unwrap(), None);

    // A new address: still Registered, with the old one, until its code.
    db.begin_email_registration(id, "new@example.com", "hash2", until)
        .await
        .unwrap();
    let changing = reg(db.clone()).await;
    assert_eq!(changing.status, REGISTERED);
    assert_eq!(changing.email.as_deref(), Some("Zezima@Example.com"));
    assert_eq!(changing.pending.as_deref(), Some("new@example.com"));
    assert_eq!(
        db.confirm_email(id, "hash2").await.unwrap().as_deref(),
        Some("new@example.com")
    );

    // A code that has run out does nothing, and isn't offered.
    db.create_player(&player(43)).await.unwrap();
    let other = player_id(&pool, 43).await;
    db.begin_email_registration(other, "late@example.com", "hash3", now - 1)
        .await
        .unwrap();
    let late = db.email_registration(other).await.unwrap().unwrap();
    assert_eq!((late.status, late.code_hash), (PENDING, None));
    assert_eq!(db.confirm_email(other, "hash3").await.unwrap(), None);
    assert!(
        db.pending_email_codes("late@example.com", 5)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        !db.begin_email_registration(other + 100, "x@example.com", "h", until)
            .await
            .unwrap()
    );

    // Before November 2010 two accounts could share an address: both codes
    // are offered, the newest first.
    db.create_player(&player(44)).await.unwrap();
    db.create_player(&player(45)).await.unwrap();
    let (first, second) = (player_id(&pool, 44).await, player_id(&pool, 45).await);
    for (player, hash) in [(first, "hash4"), (second, "hash5")] {
        db.begin_email_registration(player, "Shared@example.com", hash, until)
            .await
            .unwrap();
    }
    let shared = db
        .pending_email_codes("shared@example.com", 5)
        .await
        .unwrap();
    let ids: Vec<_> = shared.iter().map(|c| c.player_id).collect();
    assert_eq!(ids, [second, first]);
    assert_eq!(
        db.pending_email_codes("shared@example.com", 1)
            .await
            .unwrap()
            .len(),
        1
    );

    // The column only holds the client's five values.
    assert!(
        sqlx::query("UPDATE account_details SET email_status = 5")
            .execute(&pool)
            .await
            .is_err()
    );
}

/// 2011's recovery questions: a new account has none ("Not Set" in the
/// lobby), the first set is in force at once, a change waits 14 days with the
/// old set still in force and can be cancelled, and what the lobby reads is
/// the day the set in force took effect, or while a change waits, the day it
/// will.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn recovery_questions_are_not_set_until_the_player_sets_them(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    db.create_player(&NewPlayer {
        staff_mod_level: 0,
        ..player(42)
    })
    .await
    .unwrap();
    let id = player_id(&pool, 42).await;
    let day = |db: Db| async move { db.lobby_account(42).await.unwrap().unwrap().recovery_days };
    let today: i32 =
        sqlx::query_scalar("SELECT (now() AT TIME ZONE 'UTC')::date - DATE '1970-01-01'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let sets = || async {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM recovery_question_sets")
            .fetch_one(&pool)
            .await
            .unwrap()
    };
    let questions = |tag: &str| {
        (1..=5)
            .map(|n| format!("{tag} question {n}"))
            .collect::<Vec<_>>()
    };
    let hashes = |tag: &str| {
        (1..=5)
            .map(|n| format!("$argon2id$secret-{tag}-{n}"))
            .collect::<Vec<_>>()
    };

    // A brand-new account has none: the lobby is sent day 0, "Not Set".
    let fresh = db.recovery_questions_state(id).await.unwrap();
    assert_eq!((fresh.set_on, fresh.pending_on), (None, None));
    assert_eq!(day(db.clone()).await, None);
    assert!(!db.cancel_recovery_questions(id).await.unwrap());
    assert!(
        db.set_recovery_questions(id + 100, &questions("x"), &hashes("x"))
            .await
            .unwrap()
            .is_none()
    );

    // The first set is in force at once: "Set", with today's date.
    let first = db
        .set_recovery_questions(id, &questions("first"), &hashes("first"))
        .await
        .unwrap()
        .unwrap();
    assert!(!first.pending);
    let state = db.recovery_questions_state(id).await.unwrap();
    assert_eq!(state.set_on.as_deref(), Some(first.active_on.as_str()));
    assert_eq!(state.pending_on, None);
    assert_eq!(day(db.clone()).await, Some(today));

    // A change waits 14 days: the lobby says "Changed" with the day it
    // takes effect, and the first set stays in force until then.
    let second = db
        .set_recovery_questions(id, &questions("second"), &hashes("second"))
        .await
        .unwrap()
        .unwrap();
    assert!(second.pending);
    let state = db.recovery_questions_state(id).await.unwrap();
    assert_eq!(state.set_on.as_deref(), Some(first.active_on.as_str()));
    assert_eq!(state.pending_on.as_deref(), Some(second.active_on.as_str()));
    assert_eq!(day(db.clone()).await, Some(today + 14));
    assert_eq!(sets().await, 2);

    // Another change replaces the one waiting; the one in force stays.
    let third = db
        .set_recovery_questions(id, &questions("third"), &hashes("third"))
        .await
        .unwrap()
        .unwrap();
    assert!(third.pending);
    assert_eq!(sets().await, 2);
    let waiting: Vec<String> =
        sqlx::query_scalar("SELECT questions[1] FROM recovery_question_sets ORDER BY active_at")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(waiting, ["first question 1", "third question 1"]);

    // The export lists the questions and when they took effect, never the
    // answers' hashes.
    let json = db.export_account(42).await.unwrap().unwrap();
    assert!(
        json.contains("third question 1") && !json.contains("secret"),
        "{json}"
    );

    // Cancelling drops what waits, and "Set" is back with its first date.
    assert!(db.cancel_recovery_questions(id).await.unwrap());
    assert!(!db.cancel_recovery_questions(id).await.unwrap());
    assert_eq!(sets().await, 1);
    let state = db.recovery_questions_state(id).await.unwrap();
    assert_eq!(state.set_on.as_deref(), Some(first.active_on.as_str()));
    assert_eq!(state.pending_on, None);
    assert_eq!(day(db.clone()).await, Some(today));

    // Once a waiting change's day comes, it is the set in force, dated then,
    // and the next change pushes the old sets out.
    db.set_recovery_questions(id, &questions("fourth"), &hashes("fourth"))
        .await
        .unwrap();
    // (Back-dated: the first set has been in force for a month, and the
    // waiting one's 14 days ended yesterday.)
    sqlx::query("UPDATE recovery_question_sets SET active_at = now() - interval '30 days' WHERE questions[1] = 'first question 1'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE recovery_question_sets SET active_at = now() - interval '1 day' WHERE questions[1] = 'fourth question 1'")
        .execute(&pool)
        .await
        .unwrap();
    let state = db.recovery_questions_state(id).await.unwrap();
    assert!(state.set_on.is_some() && state.pending_on.is_none());
    assert_eq!(day(db.clone()).await, Some(today - 1));
    db.set_recovery_questions(id, &questions("fifth"), &hashes("fifth"))
        .await
        .unwrap();
    assert_eq!(sets().await, 2);
    let kept: Vec<String> =
        sqlx::query_scalar("SELECT questions[1] FROM recovery_question_sets ORDER BY active_at")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(kept, ["fourth question 1", "fifth question 1"]);

    // They go with the account.
    sqlx::query("DELETE FROM players WHERE id = $1")
        .bind(id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(sets().await, 0);
}

/// A clan is founded by one player, who owns it; no two share a name (whatever
/// its case) and a player is in one at most. Its members, ban list and
/// settings read back in the order the client lists them.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn clans_are_founded_and_read_with_their_members(pool: PgPool) {
    let db = Db::from_pool(pool.clone());
    for hash in [61, 62, 63, 64] {
        db.create_player(&player(hash)).await.unwrap();
    }
    assert_eq!(db.clan_of(61).await.unwrap(), None);
    assert_eq!(
        db.found_clan(99, "Nobody").await.unwrap(),
        ClanFounded::Unregistered
    );

    let ClanFounded::Founded(clan) = db.found_clan(61, "The Spoons").await.unwrap() else {
        panic!("founded");
    };
    assert_eq!(
        db.found_clan(62, "the spoons").await.unwrap(),
        ClanFounded::NameTaken
    );
    assert_eq!(
        db.found_clan(61, "Forks").await.unwrap(),
        ClanFounded::AlreadyInClan
    );

    assert!(db.add_clan_member(clan, 62, 0).await.unwrap());
    assert!(db.add_clan_member(clan, 63, 100).await.unwrap());
    assert!(
        !db.add_clan_member(clan, 62, 5).await.unwrap(),
        "one clan each"
    );
    db.set_clan_var(clan, 1, &ClanVar::Text("Eat soup".into()))
        .await
        .unwrap();
    db.set_clan_var(clan, 3, &ClanVar::Int(0x10)).await.unwrap();
    db.set_clan_var(clan, 3, &ClanVar::Int(0x12)).await.unwrap();
    sqlx::query(
        "INSERT INTO clan_bans (clan_id, player_id)
         SELECT $1, id FROM players WHERE name_hash = 64",
    )
    .bind(clan)
    .execute(&pool)
    .await
    .unwrap();

    let record = db.clan_of(62).await.unwrap().unwrap();
    assert_eq!(record.name, "The Spoons");
    assert!(!record.allow_guests);
    assert_eq!((record.rank_talk, record.rank_kick), (0, 0));
    let members: Vec<_> = record
        .members
        .iter()
        .map(|m| (m.name_hash, m.display_name.as_str(), m.rank))
        .collect();
    assert_eq!(
        members,
        [
            (61, "Test 61", 126),
            (62, "Test 62", 0),
            (63, "Test 63", 100)
        ]
    );
    assert_eq!(record.banned, ["Test 64"]);
    assert_eq!(
        record.vars,
        [
            (1, ClanVar::Text("Eat soup".into())),
            (3, ClanVar::Int(0x12))
        ]
    );
    assert_eq!(db.clan_of(64).await.unwrap(), None);
}

/// The Grand Exchange's guide prices are 2011-05-12's (migration 0053): one
/// for each of the 3,415 objs cache 786 lists on the exchange
/// (`stockmarket=yes`). Coal is 214 gp, a rune scimitar 15,300 gp and a red
/// partyhat 1,400,000,000 gp on the RuneScape Wiki's history for that day.
#[sqlx::test]
#[ignore = "needs DATABASE_URL"]
async fn the_guide_prices_are_2011_05_12s(pool: PgPool) {
    let db = Db::from_pool(pool);
    let prices: BTreeMap<i32, i32> = db.stockmarket_prices().await.unwrap().into_iter().collect();
    assert_eq!(prices.len(), 3415);
    assert_eq!(prices.get(&453), Some(&214), "coal");
    assert_eq!(prices.get(&1333), Some(&15_300), "rune scimitar");
    assert_eq!(prices.get(&1038), Some(&1_400_000_000), "red partyhat");
    assert_eq!(prices.get(&995), None, "coins are not on the exchange");
    assert!(prices.values().all(|&p| p > 0));
}
