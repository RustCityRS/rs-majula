//! Sea Slug at 647 (`quests/quest_seaslug`; Caroline and Holgart at Witchaven, Kent on his
//! island, Bailey, Kennith and the fishermen on the platform): 289's quest built from
//! rs-majula-spec 647/quests/sea_slug.toml (2011 wiki, Sea Slug Quest, 2011-05-13). 2011
//! counts life points (the spec's 30 and 40), and Holgart, handed the paste early, says "unless
//! me nose be mistaken". Reward: 1 quest point, 7,175 Fishing xp and an oyster pearl.

#![cfg(all(since_647, before_742))]

use crate::client_packet;
use std::io::Write as _;

use client_packet::ClientPacket;
use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_test::life;
use rs_test::runner;
use rs_test::talk::{Conversation, converse, settexts, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use std::sync::Mutex;

static TURN: Mutex<()> = Mutex::new(());

/// View on the quest list's row (questlist_v4:quests) and the journal's first line (qj1).
const QUEST_LIST: i32 = 190 << 16 | 18;
const SEA_SLUG: i32 = 94;
const JOURNAL_LINE_1: u32 = 275 << 16 | 16;
const BACKPACK: i32 = 149 << 16;
const FISHING: usize = 10;
const FIREMAKING: usize = 11;

/// `^seaslug_started` .. `^seaslug_complete`.
const STARTED: i32 = 1;
const SPOKEN_HOLGART: i32 = 2;
const BOAT_REPAIRED: i32 = 3;
const SPOKEN_KENNITH: i32 = 4;
const SAILED_KENT: i32 = 5;
const SPOKEN_KENT: i32 = 6;
const LIT_TORCH: i32 = 7;
const KENNITH_NEEDS_ESCAPE: i32 = 8;
const PANEL_OPENED: i32 = 9;
const NEED_KENNITH_PATH: i32 = 10;
const SAVED_KENNITH: i32 = 11;
const COMPLETE: i32 = 12;

/// Cache 786's map (region 43_51, its levels one lower in the engine than the map file's; the ladder is forced to be approached from the north, the
/// panel from the east): the platform's arrival, the ladder up (level 1) and its top
/// (level 2), the breakable panel and the crane, both on level 2.
const PLATFORM: (u16, u16) = (2782, 3273);
const LADDER: (u16, u16) = (2784, 3286);
const PANEL: (u16, u16) = (2768, 3289);
const CRANE: (u16, u16) = (2770, 3287);

fn var(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let v = id(engine, "varp", name);
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(v.g2())
        .as_int()
}

fn set_var(engine: &mut Engine, client: &HarnessClient, name: &str, value: i32) {
    let v = id(engine, "varp", name);
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .vars
        .set(v.g2(), VarValue::Int(value));
}

fn login(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    let _ = engine.script_errors.take();
    engine.harness_reset();
    let mut client = engine.harness_login_returning(name).expect("login");
    settle(engine, &mut client, 10);
    set_var(engine, &client, "seaslugquest", stage);
    client
}

fn no_errors(engine: &mut Engine) {
    let errors = engine.script_errors.take();
    assert!(errors.is_empty(), "no script errors: {errors:?}");
}

fn walkable(x: u16, level: u8, z: u16) -> bool {
    !rsmod::is_flagged(x, z, level, 0x100 | 0x200000)
}

fn tele(engine: &mut Engine, client: &mut HarnessClient, (x, z): (u16, u16), level: u8) {
    assert!(
        walkable(x, level, z),
        "({x}, {z}) on level {level} is walkable"
    );
    engine.harness_telejump(client.pid, x, level, z);
    settle(engine, client, 3);
}

/// Every spawned npc of that name: its nid, tile and level.
fn npcs(engine: &Engine, name: &str) -> Vec<(Nid, u16, u16, u8)> {
    let want = id(engine, "npc", name);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == want)
        .map(|n| {
            let c = n.npc.pathing.coord;
            (n.npc.uid.nid(), c.x(), c.z(), c.y())
        })
        .collect()
}
/// Talks to an npc that wanders or stands in a cell: from each walkable tile near it in turn,
/// until one reaches it.
fn talk_near(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let mut last = Conversation::default();
    for attempt in 0..12usize {
        let (nid, x, z, level) = npcs(engine, npc)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("{npc} is spawned"));
        let tiles: Vec<(u16, u16)> = (1i16..=2)
            .flat_map(|r| {
                [
                    (r, 0),
                    (-r, 0),
                    (0, r),
                    (0, -r),
                    (r, r),
                    (-r, -r),
                    (r, -r),
                    (-r, r),
                ]
            })
            .map(|(dx, dz)| (x.wrapping_add_signed(dx), z.wrapping_add_signed(dz)))
            .filter(|&(ax, az)| walkable(ax, level, az))
            .collect();
        assert!(!tiles.is_empty(), "a tile near {npc}");
        let at = tiles[attempt % tiles.len()];
        engine.harness_telejump(client.pid, at.0, level, at.1);
        settle(engine, client, 2);
        talk_to(client, nid);
        // A short look first: a talk that never starts must not idle the client out. The
        // first box's lines are kept for what the talk said.
        let mut first: Vec<String> = Vec::new();
        let mut chat: Vec<String> = Vec::new();
        for _ in 0..10 {
            engine.tick();
            let packets = client.packets();
            first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
            chat.extend(
                HarnessClient::game_messages(&packets)
                    .into_iter()
                    .map(|(_, m)| m),
            );
            if !first.is_empty() {
                break;
            }
        }
        last = Conversation::default();
        last.messages = chat;
        if !first.is_empty() {
            let more = converse(engine, client, choices, 300);
            assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
            first.extend(more.texts);
            last.texts = first;
            last.messages.extend(more.messages);
            return last;
        }
    }
    panic!("{npc} was never reached: {:?}", last.messages);
}
/// The journal's text once View is clicked on the quest's row, its colour tags taken off.
fn journal(engine: &mut Engine, client: &mut HarnessClient) -> String {
    let mut p = ClientPacket::new();
    p.p4(QUEST_LIST).p2_alt3(-1).p2_alt1(SEA_SLUG);
    client.send(ClientProt::IfButton1, &p.finish());
    let mut texts = Vec::new();
    for _ in 0..3 {
        engine.tick();
        texts.extend(settexts(&client.packets()));
    }
    engine.harness_close_modal(client.pid);
    let mut plain = String::new();
    for line in 0..40 {
        let text = texts
            .iter()
            .find(|(c, _)| *c == JOURNAL_LINE_1 + line)
            .map_or("", |(_, t)| t.as_str());
        let mut tag = false;
        for ch in text.chars() {
            match ch {
                '<' => tag = true,
                '>' => tag = false,
                _ if !tag => plain.push(ch),
                _ => {}
            }
        }
        plain.push(' ');
    }
    plain
}

fn id(engine: &Engine, kind: &str, name: &str) -> TypeId {
    let map = match kind {
        "obj" => &engine.cache.objs.debugnames,
        "npc" => &engine.cache.npcs.debugnames,
        "loc" => &engine.cache.locs.debugnames,
        "varp" => &engine.cache.varps.debugnames,
        _ => unreachable!(),
    };
    *map.get(name).unwrap_or_else(|| panic!("no {kind} {name}"))
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, name: &str) {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, o, 1);
}

fn held(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    engine
        .harness_player(client.pid)
        .unwrap()
        .invs
        .get(&inv)
        .unwrap()
        .total(o) as i32
}

fn settle(engine: &mut Engine, client: &mut HarnessClient, ticks: usize) {
    for _ in 0..ticks {
        engine.tick();
    }
    client.packets();
}

fn says(t: &Conversation, lines: &[&str]) {
    for line in lines {
        assert!(
            t.said(line),
            "289 has {line:?}; {:?} (chat {:?})",
            t.texts,
            t.messages
        );
    }
}

fn tells(t: &Conversation, line: &str) {
    assert!(
        t.messages.iter().any(|m| m == line),
        "{line:?} expected; chat {:?} (texts {:?})",
        t.messages,
        t.texts
    );
}

fn level_of(engine: &Engine, client: &HarnessClient) -> u8 {
    engine.harness_player(client.pid).unwrap().pathing.coord.y()
}

fn coord(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let c = engine.harness_player(client.pid).unwrap().pathing.coord;
    (c.x(), c.z())
}

/// Whether a loc of that name stands on the tile, on that level.
fn loc_at(engine: &Engine, name: &str, (x, z): (u16, u16), level: u8) -> bool {
    let loc = id(engine, "loc", name);
    engine
        .zones
        .zone(x, level, z)
        .is_some_and(|zone| zone.get_loc(x, z, loc).is_some())
}

/// `OPLOC1` (`p2_alt1(z) p2_alt1(loc) p1(ctrl) p2_alt2(x)`) or `OPLOC2` (`p2_alt1(loc)
/// p1_alt2(ctrl) p2_alt2(z) p2_alt3(x)`) on a loc, taking `choices`.
fn op_loc(
    engine: &mut Engine,
    client: &mut HarnessClient,
    op: u8,
    loc: &str,
    (x, z): (u16, u16),
    choices: &[&str],
) -> Conversation {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    if op == 1 {
        p.p2_alt1(z as i32)
            .p2_alt1(loc.int())
            .p1(0)
            .p2_alt2(x as i32);
        client.send(ClientProt::OpLoc1, &p.finish());
    } else {
        p.p2_alt1(loc.int())
            .p1_alt2(0)
            .p2_alt2(z as i32)
            .p2_alt3(x as i32);
        client.send(ClientProt::OpLoc2, &p.finish());
    }
    shown(engine, client, choices)
}

/// What an op shows: a short look first (an op that only writes to the chat must not idle the
/// client out), then the boxes, taking `choices`.
fn shown(engine: &mut Engine, client: &mut HarnessClient, choices: &[&str]) -> Conversation {
    let mut first: Vec<String> = Vec::new();
    let mut chat: Vec<String> = Vec::new();
    // Long enough for the server to walk the player to the target first.
    for _ in 0..40 {
        engine.tick();
        let packets = client.packets();
        first.extend(settexts(&packets).into_iter().map(|(_, t)| t));
        chat.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, m)| m),
        );
        if !first.is_empty() {
            break;
        }
    }
    let mut t = Conversation {
        messages: chat,
        ..Default::default()
    };
    if !first.is_empty() {
        let more = converse(engine, client, choices, 400);
        assert!(more.unanswered.is_none(), "{:?}", more.unanswered);
        first.extend(more.texts);
        t.messages.extend(more.messages);
    }
    t.texts = first;
    t
}

fn slot_of(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let o = id(engine, "obj", name);
    let inv = *engine.cache.invs.debugnames.get("inv").unwrap();
    let player = engine.harness_player(client.pid).unwrap();
    let inv = player.invs.get(&inv).unwrap();
    (0..28)
        .find(|&s| inv.has_at(s, o))
        .unwrap_or_else(|| panic!("{name} is held")) as i32
}

/// The backpack's first button op on an obj (`[if_button1,inventory:inv]` runs `opheld1`):
/// Blow, Ring, Blow-on.
fn use_item(engine: &mut Engine, client: &mut HarnessClient, obj: &str) -> Conversation {
    click_item(engine, client, obj);
    shown(engine, client, &[])
}

fn click_item(engine: &Engine, client: &mut HarnessClient, obj: &str) {
    let slot = slot_of(engine, client, obj);
    let obj = id(engine, "obj", obj);
    let mut p = ClientPacket::new();
    p.p4(BACKPACK).p2_alt3(obj.int()).p2_alt1(slot);
    client.send(ClientProt::IfButton1, &p.finish());
}

fn xp(engine: &Engine, client: &HarnessClient, skill: usize) -> i32 {
    engine.harness_player(client.pid).unwrap().stats.xp[skill]
}

fn set_level(engine: &mut Engine, client: &HarnessClient, skill: usize, level: u16) {
    let player = engine.harness_player_mut(client.pid).unwrap();
    player.stats.levels[skill] = level;
    player.stats.base_levels[skill] = level;
}

/// Caroline asks for help; agreeing starts the quest.
#[test]
fn caroline_starts_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_start", 0);
        let lines = journal(engine, &mut client);
        assert!(lines.contains("Caroline"), "{lines}");
        let t = talk_near(
            engine,
            &mut client,
            "caroline_multi",
            &["I suppose so, how do I get there?"],
        );
        says(
            &t,
            &[
                "Is there any chance you could help me?",
                "My friend Holgart will take you there.",
            ],
        );
        assert_eq!(var(engine, &client, "seaslugquest"), STARTED);
        no_errors(engine);
    });
}

/// With the paste already packed, Holgart says the wiki's line, takes it and mends the boat;
/// the crossing lands on the platform.
#[test]
fn holgart_smells_the_paste_and_sails() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_holgart", STARTED);
        give(engine, &client, 0, "swamppaste");
        let t = talk_near(engine, &mut client, "holgartland", &["Okay, lets do it."]);
        says(
            &t,
            &["In fact, unless me nose be mistaken, you've got some in yer pack."],
        );
        settle(engine, &mut client, 6);
        assert_eq!(var(engine, &client, "seaslugquest"), BOAT_REPAIRED);
        assert_eq!(held(engine, &client, "swamppaste"), 0);
        assert_eq!(coord(engine, &client), PLATFORM);
        no_errors(engine);
    });
}

/// Without the paste, Holgart asks for it and the quest moves to his talk.
#[test]
fn holgart_asks_for_paste() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_nopaste", STARTED);
        let t = talk_near(engine, &mut client, "holgartland", &[]);
        says(&t, &["To fill the holes I'll need some swamp paste."]);
        assert_eq!(var(engine, &client, "seaslugquest"), SPOKEN_HOLGART);
        no_errors(engine);
    });
}

/// Bailey hands over a torch once Kent has spoken.
#[test]
fn bailey_gives_the_torch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_bailey", SPOKEN_KENT);
        let t = talk_near(engine, &mut client, "bailey", &[]);
        says(&t, &["Bailey gives you a torch."]);
        assert_eq!(held(engine, &client, "torch_unlit"), 1);
        no_errors(engine);
    });
}

/// The dry sticks light a torch at 30 Firemaking; Kent's stage then moves to the lit torch.
#[test]
fn dry_sticks_light_the_torch() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_sticks", SPOKEN_KENT);
        give(engine, &client, 0, "torch_unlit");
        give(engine, &client, 1, "dry_sticks");
        set_level(engine, &client, FIREMAKING, 1);
        let t = use_item(engine, &mut client, "dry_sticks");
        tells(&t, "You need a Firemaking level of 30 or above.");
        assert_eq!(var(engine, &client, "seaslugquest"), SPOKEN_KENT);

        set_level(engine, &client, FIREMAKING, 30);
        for _ in 0..80 {
            if var(engine, &client, "seaslugquest") == LIT_TORCH {
                break;
            }
            // No box to wait for: waiting for one would idle the client out.
            click_item(engine, &mut client, "dry_sticks");
            settle(engine, &mut client, 5);
        }
        assert_eq!(var(engine, &client, "seaslugquest"), LIT_TORCH);
        assert_eq!(held(engine, &client, "torch_lit"), 1);
        no_errors(engine);
    });
}

/// The fishermen smack the player off the ladder for 40 life points; with a lit torch they
/// keep away and the ladder is climbed.
#[test]
fn the_ladder_smacks_without_a_torch_and_passes_with_one() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_ladder", SPOKEN_KENT);
        let seen: Vec<u8> = (0..4)
            .filter(|&l| loc_at(engine, "seaslug_ladder", LADDER, l))
            .collect();
        assert!(seen.contains(&0), "the ladder stands on {seen:?}");
        tele(engine, &mut client, (LADDER.0, LADDER.1 + 1), 0);
        let was = life::get(engine, client.pid);
        let t = op_loc(engine, &mut client, 1, "seaslug_ladder", LADDER, &[]);
        settle(engine, &mut client, 6);
        tells(&t, "and smack you on the head with a fishing rod!");
        // 40 life points, less the natural recovery in the ticks that follow.
        let lost = was - life::get(engine, client.pid);
        assert!((36..=40).contains(&lost), "lost {lost} life points");
        assert_eq!(level_of(engine, &client), 0);

        give(engine, &client, 0, "torch_lit");
        let t = op_loc(engine, &mut client, 1, "seaslug_ladder", LADDER, &[]);
        settle(engine, &mut client, 6);
        tells(&t, "The fishermen seem afraid of your torch.");
        assert_eq!(level_of(engine, &client), 1);
        no_errors(engine);
    });
}

/// Kicking the panel opens it for Kennith, and the crane lowers him: the quest is ready for
/// Caroline.
#[test]
fn the_panel_and_the_crane_save_kennith() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_panel", KENNITH_NEEDS_ESCAPE);
        let seen: Vec<u8> = (0..4)
            .filter(|&l| loc_at(engine, "slug_breakable_panel", PANEL, l))
            .collect();
        assert!(seen.contains(&1), "the panel stands on {seen:?}");
        tele(engine, &mut client, (PANEL.0 + 1, PANEL.1), 1);
        let t = op_loc(engine, &mut client, 1, "slug_breakable_panel", PANEL, &[]);
        settle(engine, &mut client, 8);
        tells(&t, "You kick the loose panel.");
        assert_eq!(var(engine, &client, "seaslugquest"), PANEL_OPENED);

        set_var(engine, &client, "seaslugquest", NEED_KENNITH_PATH);
        // The crane wants a player three tiles or more north of it.
        let at_crane = (-2i16..=2)
            .flat_map(|dx| (3i16..=4).map(move |dz| (dx, dz)))
            .map(|(dx, dz)| (CRANE.0.wrapping_add_signed(dx), CRANE.1 + dz as u16))
            .find(|&(x, z)| walkable(x, 1, z))
            .expect("a tile north of the crane");
        tele(engine, &mut client, at_crane, 1);
        let t = op_loc(engine, &mut client, 1, "seaslug_crane", CRANE, &[]);
        settle(engine, &mut client, 10);
        tells(&t, "You rotate the crane around.");
        assert_eq!(var(engine, &client, "seaslugquest"), SAVED_KENNITH);
        no_errors(engine);
    });
}

/// Caroline's reward: one quest point, 7,175 Fishing xp and an oyster pearl.
#[test]
fn caroline_rewards_the_quest() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        let mut client = login(engine, "ss_reward", SAVED_KENNITH);
        let (qp, fishing) = (var(engine, &client, "qp"), xp(engine, &client, FISHING));
        let t = talk_near(engine, &mut client, "caroline_multi", &[]);
        says(&t, &["Here, take these Oyster pearls as a reward."]);
        settle(engine, &mut client, 3);
        assert_eq!(var(engine, &client, "seaslugquest"), COMPLETE);
        assert_eq!(var(engine, &client, "qp") - qp, 1);
        assert_eq!(xp(engine, &client, FISHING) - fishing, 71_750);
        assert_eq!(held(engine, &client, "bigoysterpearls"), 1);
        engine.harness_close_modal(client.pid);
        settle(engine, &mut client, 2);
        let lines = journal(engine, &mut client);
        assert!(lines.contains("QUEST COMPLETE!"), "{lines}");
        no_errors(engine);
    });
}

/// Walks there with a click on the ground: closed doors and walls stop it.
fn walk(engine: &mut Engine, client: &mut HarnessClient, to: (u16, u16)) {
    client.move_gameclick(to.0, to.1);
    for _ in 0..80 {
        if coord(engine, client) == to {
            break;
        }
        engine.tick();
    }
    client.packets();
    assert_eq!(coord(engine, client), to, "walked there");
}

/// Kennith wanders behind the crates, and from some tiles they hide him ("I can't reach
/// that!"): click him again, as a player would, until he answers.
fn talk_kennith(engine: &mut Engine, client: &mut HarnessClient) -> Conversation {
    let was = var(engine, client, "seaslugquest");
    let mut t = talk(engine, client, "kennith", &[]);
    for _ in 0..20 {
        if var(engine, client, "seaslugquest") != was {
            break;
        }
        settle(engine, client, 7);
        t = talk(engine, client, "kennith", &[]);
    }
    t
}

/// Talk-to from where the player stands: the server walks them to the npc.
fn talk(
    engine: &mut Engine,
    client: &mut HarnessClient,
    npc: &str,
    choices: &[&str],
) -> Conversation {
    let level = level_of(engine, client);
    let (px, pz) = coord(engine, client);
    let nid = npcs(engine, npc)
        .into_iter()
        .filter(|n| n.3 == level)
        .min_by_key(|n| n.1.abs_diff(px).max(n.2.abs_diff(pz)))
        .unwrap_or_else(|| panic!("{npc} is spawned on level {level}"))
        .0;
    talk_to(client, nid);
    let t = shown(engine, client, choices);
    settle(engine, client, 6);
    t
}

/// Op 1 on a loc that opens no box (a door, the ladder). `op_loc` waits for one, long enough to
/// idle the client out if the op only updates an interface.
fn click_loc(engine: &mut Engine, client: &mut HarnessClient, loc: &str, (x, z): (u16, u16)) {
    let loc = id(engine, "loc", loc);
    let mut p = ClientPacket::new();
    p.p2_alt1(z as i32)
        .p2_alt1(loc.int())
        .p1(0)
        .p2_alt2(x as i32);
    client.send(ClientProt::OpLoc1, &p.finish());
    for _ in 0..30 {
        engine.tick();
        client.packets();
    }
}

/// Open on a door of the platform (each is its tile's west wall): from one side to the other.
fn open_door(engine: &mut Engine, client: &mut HarnessClient, at: (u16, u16), inwards: bool) {
    click_loc(engine, client, "slug2_village_poordoor", at);
    let want = if inwards { (at.0 - 1, at.1) } else { at };
    assert_eq!(coord(engine, client), want, "through the door at {at:?}");
}

/// The quest's stage after that talk or op.
fn at_stage(engine: &Engine, client: &HarnessClient, want: i32, t: &Conversation) {
    let got = var(engine, client, "seaslugquest");
    let (at, level) = (coord(engine, client), level_of(engine, client));
    let kennith = npcs(engine, "kennith");
    assert!(
        got == want,
        "stage {got}, not {want}: at {at:?} level {level}, kennith {kennith:?}, said {:?} {:?}",
        t.texts,
        t.messages
    );
}

/// Take on a ground obj, walking to it.
fn take(engine: &mut Engine, client: &mut HarnessClient, obj: &str, (x, z): (u16, u16)) {
    let o = id(engine, "obj", obj);
    client.op_obj(3, x, z, o);
    settle(engine, client, 40);
    assert_eq!(held(engine, client, obj), 1, "took {obj} at ({x}, {z})");
}

fn climb(engine: &mut Engine, client: &mut HarnessClient, loc: &str, level: u8) {
    click_loc(engine, client, loc, LADDER);
    settle(engine, client, 20);
    assert_eq!(level_of(engine, client), level, "climbed {loc}");
}

/// The ground floor doors (Bailey's room) and the upper one (Kennith's room).
const BAILEY_DOOR: (u16, u16) = (2768, 3276);
const KENNITH_DOOR: (u16, u16) = (2767, 3285);
/// 289's spawns: the broken glass in Bailey's room and the damp sticks by the ladder.
const GLASS: (u16, u16) = (2765, 3278);
const STICKS: (u16, u16) = (2784, 3289);

/// The whole quest as a player does it, from Caroline to her reward: no stage set by hand,
/// every stage through the spawned npcs, the doors, the ladder, the ground items, the wall
/// and the crane. Only the walks across country and the swamp paste are given.
#[test]
fn the_whole_quest_plays_through() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    runner::on_loaded_engine(|engine| {
        // Written past the test capture: the run is in a forked process, and only what
        // reaches its real stdout comes back.
        std::panic::set_hook(Box::new(|panic| {
            let _ = writeln!(std::io::stdout(), "test panicked {panic}");
        }));
        // What the engine warns about (a dropped player says why there).
        let _ = tracing_subscriber::fmt()
            .with_max_level(tracing::Level::WARN)
            .with_ansi(false)
            .with_writer(|| Tagged)
            .try_init();
        let mut client = login(engine, "ss_whole", 0);
        set_level(engine, &client, FIREMAKING, 30);
        let fishing = xp(engine, &client, FISHING);
        let qp = var(engine, &client, "qp");
        let stage = |engine: &Engine, client: &HarnessClient| var(engine, client, "seaslugquest");

        leg(engine, &client, "caroline starts");
        talk_near(
            engine,
            &mut client,
            "caroline_multi",
            &["I suppose so, how do I get there?"],
        );
        assert_eq!(stage(engine, &client), STARTED);
        leg(engine, &client, "holgart sails out");
        give(engine, &client, 0, "swamppaste");
        talk_near(engine, &mut client, "holgartland", &["Okay, lets do it."]);
        settle(engine, &mut client, 6);
        assert_eq!(
            coord(engine, &client),
            PLATFORM,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        assert_eq!(stage(engine, &client), BOAT_REPAIRED);

        leg(engine, &client, "up to kennith");
        // Up to Kennith: no torch is needed yet.
        climb(engine, &mut client, "seaslug_ladder", 1);
        open_door(engine, &mut client, KENNITH_DOOR, true);
        let t = talk_kennith(engine, &mut client);
        at_stage(engine, &client, SPOKEN_KENNITH, &t);
        open_door(engine, &mut client, KENNITH_DOOR, false);
        climb(engine, &mut client, "seaslug_ladder_top", 0);

        leg(engine, &client, "kent island");
        // Holgart rows to Kent's island and back.
        talk(engine, &mut client, "slug2_holgart_jeb", &[]);
        settle(engine, &mut client, 6);
        assert_eq!(
            stage(engine, &client),
            SAILED_KENT,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        talk(engine, &mut client, "kent", &[]);
        settle(engine, &mut client, 10);
        assert_eq!(
            stage(engine, &client),
            SPOKEN_KENT,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        talk(engine, &mut client, "holgartsunkboat", &[]);
        settle(engine, &mut client, 6);
        assert_eq!(
            coord(engine, &client),
            PLATFORM,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );

        leg(engine, &client, "bailey");
        // Bailey's torch, the glass and the sticks.
        open_door(engine, &mut client, BAILEY_DOOR, true);
        talk(engine, &mut client, "bailey", &[]);
        assert_eq!(
            held(engine, &client, "torch_unlit"),
            1,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        leg(engine, &client, "glass");
        take(engine, &mut client, "broken_glass", GLASS);
        leg(engine, &client, "glass taken");
        open_door(engine, &mut client, BAILEY_DOOR, false);
        leg(engine, &client, "sticks");
        take(engine, &mut client, "damp_sticks", STICKS);
        leg(engine, &client, "dry the sticks");
        use_on(engine, &mut client, "broken_glass", "damp_sticks");
        assert_eq!(
            held(engine, &client, "dry_sticks"),
            1,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        leg(engine, &client, "light the torch");
        for _ in 0..80 {
            if stage(engine, &client) == LIT_TORCH {
                break;
            }
            // No box to wait for: waiting for one would idle the client out.
            click_item(engine, &mut client, "dry_sticks");
            settle(engine, &mut client, 5);
        }
        assert_eq!(
            stage(engine, &client),
            LIT_TORCH,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        assert_eq!(
            held(engine, &client, "torch_lit"),
            1,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );

        leg(engine, &client, "kennith refuses");
        // Kennith refuses; the loose wall; he asks how to get down.
        climb(engine, &mut client, "seaslug_ladder", 1);
        open_door(engine, &mut client, KENNITH_DOOR, true);
        let t = talk_kennith(engine, &mut client);
        at_stage(engine, &client, KENNITH_NEEDS_ESCAPE, &t);
        open_door(engine, &mut client, KENNITH_DOOR, false);
        leg(engine, &client, "panel");
        let t = op_loc(engine, &mut client, 1, "slug_breakable_panel", PANEL, &[]);
        settle(engine, &mut client, 30);
        leg(engine, &client, "third talk");
        at_stage(engine, &client, PANEL_OPENED, &t);
        open_door(engine, &mut client, KENNITH_DOOR, true);
        let t = talk_kennith(engine, &mut client);
        at_stage(engine, &client, NEED_KENNITH_PATH, &t);
        open_door(engine, &mut client, KENNITH_DOOR, false);

        leg(engine, &client, "crane");
        // The crane itself blocks the tile straight north of it at this distance.
        walk(engine, &mut client, (CRANE.0 - 1, CRANE.1 + 3));
        let t = op_loc(engine, &mut client, 1, "seaslug_crane", CRANE, &[]);
        settle(engine, &mut client, 20);
        at_stage(engine, &client, SAVED_KENNITH, &t);

        leg(engine, &client, "home");
        climb(engine, &mut client, "seaslug_ladder_top", 0);
        talk(engine, &mut client, "slug2_holgart_jeb", &[]);
        settle(engine, &mut client, 6);
        assert_ne!(coord(engine, &client), PLATFORM);
        talk_near(engine, &mut client, "caroline_multi", &[]);
        settle(engine, &mut client, 6);
        assert_eq!(
            stage(engine, &client),
            COMPLETE,
            "at {:?} stage {}",
            coord(engine, &client),
            stage(engine, &client)
        );
        assert_eq!(var(engine, &client, "qp") - qp, 1);
        assert_eq!(xp(engine, &client, FISHING) - fishing, 71_750);
        assert_eq!(held(engine, &client, "bigoysterpearls"), 1);
        no_errors(engine);
    });
}

/// The engine's log lines, past the test capture and marked so they are kept.
struct Tagged;

impl std::io::Write for Tagged {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut out = std::io::stdout();
        out.write_all(b"test log ")?;
        out.write_all(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        std::io::stdout().flush()
    }
}

/// Names the leg of the path being walked, with where the player is.
fn leg(engine: &Engine, client: &HarnessClient, name: &str) {
    let at = engine.harness_player(client.pid).map(|p| {
        let c = p.pathing.coord;
        format!(
            "({}, {}, {}) heard {:?} acted {:?} dropped {} leaving {} {} {}",
            c.x(),
            c.z(),
            c.y(),
            p.last_response,
            p.last_active,
            p.disconnected_at.is_some(),
            p.logout_requested,
            p.logout_idle_requested,
            p.logout_sent,
        )
    });
    let _ = writeln!(
        std::io::stdout(),
        "test leg {name}: clock {:?} {at:?}",
        engine.clock
    );
}

/// Use one backpack obj on another (`IfButtonT`).
fn use_on(engine: &mut Engine, client: &mut HarnessClient, used: &str, target: &str) {
    let (us, ts) = (
        slot_of(engine, client, used),
        slot_of(engine, client, target),
    );
    let (uo, to) = (id(engine, "obj", used), id(engine, "obj", target));
    let mut p = ClientPacket::new();
    p.p4(BACKPACK)
        .p2_alt1(ts)
        .p2_alt1(us)
        .p2_alt2(uo.int())
        .p4_alt1(BACKPACK)
        .p2(to.int());
    client.send(ClientProt::IfButtonT, &p.finish());
    settle(engine, client, 6);
}
