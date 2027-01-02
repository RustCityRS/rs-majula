//! Unstable Foundations' start (docs/647-unstable-foundations.md, build plan stages 1 and 3).
//!
//! - Character creation's end (`[queue,character_created]`) sets varp 281 to 5, the start value
//!   of quest config 131 (`op3_counted_g2_g4_g4=1,281,5,1000`), not 1001.
//! - It puts the player in their own copy of the cellar, square 57_77, on local (30, 9): the
//!   2011 recordings' minimaps fit there (design note 3.5 #1).
//! - The plank, ground obj 15276, lies on local (35, 15) (3.5 #2).
//! - The Mentor plays (3.5 #6).
//! - Sir Vant (8850) stands on local (32, 16), the north doorway, and his squire on (33, 15), and
//!   neither wanders off (the 2011 minimaps show them there at 8.5 s and 80 s).
//! - In the dragon cutscene the player backs off to (28, 12) by the west wall, the squire says
//!   "Uh-oh!", walks south along x = 33, says "Help!" and goes to the ladder's foot, and in
//!   shot 5 the dragon's fireball burns him: he is gone a tick after it lands, his kit lies on
//!   (32, 13) and the ladder on (32, 12) is the burnt one; in shot 7 the player panics, seq 12270
//!   (refs GAPS 18, timed against 4KO2h2xPtdM).
//! - A region is freed the tick its last player leaves; logging back in mid-tutorial builds a fresh one
//!   for the step and puts the player back on the tile they left from, as 289's tutorial resumes
//!   them (no source says where 2011 put them).

#![cfg(since_647)]

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_entity::player::StaffModLevel;
use rs_grid::CoordGrid;
use rs_pack::cache::VarValue;
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_test::names::com;
use rs_test::names::{BACKPACK, INVENTORY};
use rs_test::runner;
use rs_test::server;
use rs_test::talk::{converse, converse_until, talk_to};
use rs_util::Nid;
use rs_ver::TypeId;
use rs_vm::subject::ScriptSubject;

// This suite runs in both test binaries: `crate::MEMBERS` says whether its worlds are
// members' worlds. tests/free/main.rs runs it on a free-to-play world, as World 1 runs
// (`--members false`).

/// Square 57_77's south-west tile.
const SQUARE: (u16, u16) = (57 * 64, 77 * 64);
const NONE: i32 = 0xFFFF;
const OPTIONS: u16 = 261;
const CONTROLS: u16 = 897;
const CUTSCENES: u16 = 899;
/// The cutscene camera's shot (cs2 2765, on interface 899).
const SHOT: u16 = 1007;
const TASK_SIDE: u16 = 1056;
const COMBAT_SIDE: u16 = 884;
/// The task system's pinned Task (cs2 3973 draws it).
const PINNED_TASK: u16 = 8576;
/// The task system popup's Task (cs2 3968).
const POPUP_TASK: u16 = 1425;
/// The side tab the yellow arrow flashes, + 1 (cs2 117).
const FLASH_SIDE: u16 = 3756;

fn varpbit(engine: &Engine, client: &HarnessClient, id: u16) -> i32 {
    let bit = engine.cache.varpbits.get_by_id(TypeId::new(id)).unwrap();
    let value = engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(bit.basevar)
        .as_int() as u32;
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    ((value >> bit.start_bit) & ((1u64 << width) - 1) as u32) as i32
}

fn is_open(engine: &Engine, client: &HarnessClient, iface: u16) -> bool {
    engine
        .harness_player(client.pid)
        .unwrap()
        .is_interface_open(iface)
}

/// An arrow key on the Controls overlay's listener: IF_BUTTON1 on 897:0.
fn arrow_key(client: &mut HarnessClient) {
    client.if_button(1, i32::from(CONTROLS) << 16, NONE as u16, TypeId::NULL);
}

/// The run orb (topstat_run 750:1, op 1): turns run on with full energy.
#[cfg(before_742)]
fn run_orb(client: &mut HarnessClient) {
    client.if_button(
        1,
        com("topstat_run:run_background"),
        NONE as u16,
        TypeId::NULL,
    );
}

/// A click on the floor near the player: the first walkable tile of a few nearby.
fn walk_near(engine: &Engine, client: &mut HarnessClient) {
    let here = engine.harness_player(client.pid).unwrap().pathing.coord;
    let (x, z) = [(2i32, 0i32), (-2, 0), (0, 2), (0, -2), (1, 1), (-1, -1)]
        .into_iter()
        .map(|(a, b)| {
            (
                (i32::from(here.x()) + a) as u16,
                (i32::from(here.z()) + b) as u16,
            )
        })
        .find(|&(tx, tz)| !rsmod::is_flagged(tx, tz, 0, 0x100 | 0x200000))
        .expect("a walkable tile nearby");
    client.move_gameclick(x, z);
}

fn varp(engine: &Engine, name: &str) -> u16 {
    engine.cache.varps.get_by_debugname(name).unwrap().id.g2()
}

fn progress(engine: &Engine, client: &HarnessClient) -> i32 {
    let id = varp(engine, "tutorial");
    engine
        .harness_player(client.pid)
        .unwrap()
        .vars
        .get(id)
        .as_int()
}

/// The square 57_77 tile the player stands on a copy of, as local (x, z).
fn cellar_tile(engine: &Engine, client: &HarnessClient) -> Option<(u16, u16)> {
    let coord = engine.harness_player(client.pid)?.pathing.coord;
    let source = engine.regions.source(coord)?;
    Some((source.x() - SQUARE.0, source.z() - SQUARE.1))
}

fn shot(engine: &Engine, client: &HarnessClient) -> i32 {
    engine
        .harness_player(client.pid)
        .unwrap()
        .varcs
        .get(SHOT)
        .as_int()
}

/// The world tile of the first npc of a type, if one is in the world.
fn npc_tile(engine: &Engine, name: &str) -> Option<(u16, u16)> {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)
        .map(|n| (n.npc.pathing.coord.x(), n.npc.pathing.coord.z()))
}

/// The world tile of the tutorial's Roddeck: the one in a region copy, not Lumbridge's (one npc
/// type, 8867).
fn roddeck_tile(engine: &Engine) -> Option<(u16, u16)> {
    let id = engine
        .cache
        .npcs
        .get_by_debugname("roddeck_8867")
        .unwrap()
        .id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .map(|n| n.npc.pathing.coord)
        .find(|coord| engine.regions.source(*coord).is_some())
        .map(|coord| (coord.x(), coord.z()))
}

/// An npc's tile and its spawn tile as the cellar's local (x, z), and its mode.
type NpcTrace = ((u16, u16), (u16, u16), Option<u8>);

/// The first npc of a type, traced.
fn npc_trace(engine: &Engine, name: &str) -> Option<NpcTrace> {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let npc = &engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)?
        .npc;
    Some((
        local(engine, (npc.pathing.coord.x(), npc.pathing.coord.z())),
        local(engine, (npc.spawn_coord.x(), npc.spawn_coord.z())),
        npc.interaction.target_op,
    ))
}

/// The fine coords an npc was last told to face (npc_facesquare): compare with
/// `CoordGrid::fine` of the tile (u16, so they wrap at these world coords).
fn npc_face(engine: &Engine, name: &str) -> Option<(u16, u16)> {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let npc = &engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .find(|n| n.npc.uid.id() == id)?
        .npc;
    Some((npc.info.orientation_x?, npc.info.orientation_z?))
}

/// Whether the first npc of a type is turned to someone (chatnpc's face mode keeps its target).
fn npc_has_target(engine: &Engine, name: &str) -> bool {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .any(|n| n.npc.uid.id() == id && n.npc.interaction.target.is_some())
}

/// A world tile of the cellar copy as square 57_77's local (x, z).
fn local(engine: &Engine, (x, z): (u16, u16)) -> (u16, u16) {
    let source = engine
        .regions
        .source(CoordGrid::new(x, 0, z))
        .expect("in the cellar copy");
    (source.x() - SQUARE.0, source.z() - SQUARE.1)
}

/// The world tile of the cellar copy's local (0, 0): Sir Vant stands on local (32, 16) (as 8850,
/// 8851 while the dragon cutscene changes him, or 8852 once he keeps the dragon's attention).
fn cellar_origin(engine: &Engine) -> (u16, u16) {
    let (x, z) = npc_tile(engine, "tutorial3_knight_waitingforbattle")
        .or_else(|| npc_tile(engine, "tutorial3_knight_battle"))
        .or_else(|| npc_tile(engine, "tutorial3_knight_distracting"))
        .expect("Sir Vant in the cellar");
    assert_eq!(local(engine, (x, z)), (32, 16));
    (x - 32, z - 16)
}

/// The ids of the locs whose south-west tile is (x, z), on level 0.
fn loc_ids(engine: &Engine, x: u16, z: u16) -> Vec<TypeId> {
    let Some(zone) = engine.zones.zone(x, 0, z) else {
        return Vec::new();
    };
    zone.locs
        .iter()
        .filter(|loc| {
            let coord = loc.world_coord(zone.coord);
            (coord.x(), coord.z()) == (x, z)
        })
        .map(|loc| loc.id())
        .collect()
}

/// One tick of a cutscene: its shot, its packets, and where the squire stands.
type CutsceneTick = (i32, Vec<(u16, Vec<u8>)>, Option<(u16, u16)>);

/// One tick of the collapse: the shot, whether "Wow!" went out, the door open, Roddeck there, s038.
type CollapseTick = (i32, bool, bool, bool, bool);

/// The index of the first tick showing `shot`.
fn shots_start(ticks: &[CutsceneTick], shot: i32) -> usize {
    ticks.iter().position(|(now, _, _)| *now == shot).unwrap()
}

/// Where `packets` set the TASK COMPLETE! popup (varc 1425) to `task`.
fn popup_at(packets: &[(u16, Vec<u8>)], task: i32) -> Option<usize> {
    packets
        .iter()
        .position(|p| server::varcs(std::slice::from_ref(p)).contains(&(POPUP_TASK, task)))
}

/// Where `packets` last put varc 1007 back at 0: a cutscene's release.
fn shot_zero_at(packets: &[(u16, Vec<u8>)]) -> Option<usize> {
    packets
        .iter()
        .rposition(|p| server::varcs(std::slice::from_ref(p)).contains(&(SHOT, 0)))
}

/// The tick packet `i` went out on, counted in PLAYER_INFOs. A tick's Immediate packets (varps,
/// varcs) are written as its scripts run, then its PLAYER_INFO and NPC_INFO, then its Buffered
/// ones (interfaces, clientscripts, the minimap): `buffered` says which kind packet `i` is.
fn tick_of(packets: &[(u16, Vec<u8>)], i: usize, buffered: bool) -> usize {
    let infos = packets[..i]
        .iter()
        .filter(|(op, _)| *op == ServerProt::PlayerInfo as u16)
        .count();
    if buffered { infos - 1 } else { infos }
}

/// What is wrong with a cellar cutscene's release, if anything: the minimap back and `task`'s
/// TASK COMPLETE! on the tick varc 1007 is back at 0.
fn release_fault(packets: &[(u16, Vec<u8>)], task: i32) -> Option<String> {
    let minimap = packets
        .iter()
        .rposition(|(op, b)| *op == ServerProt::MinimapToggle as u16 && b[0] == 0);
    let zero = shot_zero_at(packets);
    let banner = popup_at(packets, task);
    let (Some(z), Some(m), Some(b)) = (zero, minimap, banner) else {
        return Some(format!(
            "varc 1007 at 0 {zero:?}, minimap {minimap:?}, banner {banner:?}"
        ));
    };
    let (zt, mt, bt) = (
        tick_of(packets, z, false),
        tick_of(packets, m, true),
        tick_of(packets, b, false),
    );
    if zt == mt && zt == bt {
        return None;
    }
    Some(format!(
        "varc 1007 at 0 is packet {z} (tick {zt}), the minimap {m} (tick {mt}), the banner {b} (tick {bt}): {}",
        around(packets, z.min(m).min(b), z.max(m).max(b))
    ))
}

/// The opcodes of packets `a..=b` and two either side, PLAYER_INFO as "PI".
fn around(packets: &[(u16, Vec<u8>)], a: usize, b: usize) -> String {
    (a.saturating_sub(2)..(b + 3).min(packets.len()))
        .map(|i| {
            if packets[i].0 == ServerProt::PlayerInfo as u16 {
                format!("{i}:PI")
            } else {
                format!("{i}:{}", packets[i].0)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether a tick's packets carry `text` (an NPC_INFO say is the bare string).
fn sent_text(packets: &[(u16, Vec<u8>)], text: &str) -> bool {
    let text = text.as_bytes();
    packets
        .iter()
        .any(|(_, body)| body.windows(text.len()).any(|w| w == text))
}

/// Whether a tick's NPC_INFO carries an anim block for `seq`: the id once for each of its four
/// channels (info.rs's 0x80 npc block), each the high byte then the low byte plus 128 on 647, a
/// 2-byte smart on 742.
fn npc_anim_sent(packets: &[(u16, Vec<u8>)], seq: u16) -> bool {
    let [hi, lo] = seq.to_be_bytes();
    #[cfg(before_742)]
    let block = [hi, lo.wrapping_add(128)].repeat(4);
    #[cfg(since_742)]
    let block = [hi, lo].repeat(4);
    packets
        .iter()
        .any(|(_, body)| body.windows(block.len()).any(|w| w == block))
}

/// Whether a tick's packets play synth sound `id` (SYNTH_SOUND).
fn synth_sent(packets: &[(u16, Vec<u8>)], id: u16) -> bool {
    server::synths(packets).iter().any(|(s, _)| *s == id)
}

/// The voice-over clips a tick's packets play.
fn speech(packets: &[(u16, Vec<u8>)]) -> Vec<u16> {
    packets
        .iter()
        .filter(|(op, _)| *op == ServerProt::VorbisSpeechSound as u16)
        .map(|(_, body)| u16::from_be_bytes([body[0], body[1]]))
        .collect()
}

/// Whether every voice line (VORBIS_SPEECH_SOUND) comes straight after a VORBIS_SPEECH_STOP: the
/// 647 client plays speech sounds side by side, so the last line must be stopped first.
fn each_voice_stops_the_last(packets: &[(u16, Vec<u8>)]) -> bool {
    packets.iter().enumerate().all(|(i, (op, _))| {
        *op != ServerProt::VorbisSpeechSound as u16
            || (i > 0 && packets[i - 1].0 == ServerProt::VorbisSpeechStop as u16)
    })
}

fn create_character(engine: &mut Engine, client: &mut HarnessClient) -> Vec<(u16, Vec<u8>)> {
    let uid = engine.harness_player(client.pid).unwrap().uid;
    engine
        .run_script_by_name(
            "[queue,character_created]",
            Some(ScriptSubject::Player(uid)),
            None,
            Some(true),
            Some(true),
            None,
        )
        .expect("character_created");
    for _ in 0..3 {
        engine.tick();
    }
    client.packets()
}

/// The HINT_ARROW packets among `packets`, as (slot, type, model): type 1 points at an npc,
/// 0 clears the slot; the model (or none) is drawn at the player's feet.
fn hints(packets: &[(u16, Vec<u8>)]) -> Vec<(u8, u8, u16)> {
    server::of(packets, ServerProt::HintArrow)
        .map(|b| {
            #[cfg(before_742)]
            let model = u16::from_be_bytes([b[10], b[11]]);
            #[cfg(since_742)]
            let model = i32::from_be_bytes([b[10], b[11], b[12], b[13]]) as u16;
            (b[0] >> 5, b[0] & 0x1F, model)
        })
        .collect()
}

/// Whether `packets` run clientscript 115 (switchside) with side 1, the task system.
fn switched_to_task(packets: &[(u16, Vec<u8>)]) -> bool {
    server::scripts(packets).contains(&(115, vec![server::Arg::Int(1)]))
}

/// Whether `packets` run clientscript 4097 on the pack's hint layer with "Click to equip.".
fn equip_hint_shown(packets: &[(u16, Vec<u8>)]) -> bool {
    server::scripts(packets)
        .iter()
        .any(|(s, args)| *s == 4097 && args.contains(&server::Arg::Str("Click to equip.".into())))
}

/// Whether `packets` hide the pack's hint layer (inventory:1).
fn equip_hint_hidden(packets: &[(u16, Vec<u8>)]) -> bool {
    server::hides(packets).contains(&(BACKPACK | 1, true))
}

/// The hint ring (cache 786 model 40497), as uf.constant's ^uf_hint_ring.
const HINT_RING: u16 = 40497;

/// The character design screen's grids (playerdesign4, interface 1028): a style or a colour is
/// picked by the slot clicked, which the engine gives `[if_button1,...]` and refuses a plain
/// `[if_button,...]` (rs-vm `allows_last_slot`). Two slots a grid, since the screen opens on a
/// random hair and hair colour.
#[test]
fn character_creation_grids_pick_by_the_slot_clicked() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login("uf_designer").expect("login");
        run_ticks(engine, &mut client, 3);
        let click = |engine: &mut Engine, client: &mut HarnessClient, name: &str, slot: i32| {
            let c = com(&format!("playerdesign4:{name}"));
            client.if_button(1, c, slot as u16, TypeId::NULL);
            run_ticks(engine, client, 2);
        };
        let varc = |engine: &Engine, client: &HarnessClient, id: u16| {
            engine
                .harness_player(client.pid)
                .unwrap()
                .varcs
                .get(id)
                .as_int()
        };
        // The hair page, then its styles: enum_3304's slots 0 and 1 are
        // struct_746 "Short" (idkit_5) and struct_747 "Close-cropped" (idkit_6).
        click(engine, &mut client, "hair", NONE);
        click(engine, &mut client, "menu", 0);
        assert_eq!(varc(engine, &client, 1008), 5, "playerdesign3_head");
        click(engine, &mut client, "menu", 1);
        assert_eq!(varc(engine, &client, 1008), 6, "playerdesign3_head");
        // The hair page's colours: enum_2345's slots 0 and 1 are 20 and 19.
        click(engine, &mut client, "colours", 0);
        assert_eq!(varc(engine, &client, 1015), 20, "playerdesign3_haircol");
        click(engine, &mut client, "colours", 1);
        assert_eq!(varc(engine, &client, 1015), 19, "playerdesign3_haircol");
        // The skin colours: enum_748's slots 0 and 1 are 9 and 8.
        click(engine, &mut client, "skincolours", 0);
        assert_eq!(varc(engine, &client, 1019), 9, "playerdesign3_skincol");
        click(engine, &mut client, "skincolours", 1);
        assert_eq!(varc(engine, &client, 1019), 8, "playerdesign3_skincol");
    });
}

/// The design screen's two pages (8jKH_7To46o 2011-05-11 @0:10-0:55, Qh_-AMJpVd0 2011-05-10
/// @0:45-2:39): Select Style shows Continue alone and Customise Character Back and Confirm, which
/// cache 786's clientscripts do when varbit 8246 is set. The server keeps the page bit the client
/// sets on Continue and Back, so a varp resend (a gender change) cannot take it back a page.
#[test]
#[cfg(before_742)]
fn character_creation_shows_continue_alone_on_select_style() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login("uf_pages").expect("login");
        run_ticks(engine, &mut client, 3);
        let bit = |engine: &Engine, client: &HarnessClient, name: &str| {
            varpbit_named(engine, client, name)
        };
        assert_eq!(
            bit(engine, &client, "character_creation_multipage"),
            1,
            "two pages: Confirm waits for Customise Character"
        );
        assert_eq!(bit(engine, &client, "character_creation_page"), 0);
        let click = |engine: &mut Engine, client: &mut HarnessClient, name: &str| {
            client.if_button(
                1,
                com(&format!("playerdesign4:{name}")),
                NONE as u16,
                TypeId::NULL,
            );
            run_ticks(engine, client, 2);
        };
        // A style, then Continue to Customise Character.
        click(engine, &mut client, "role0");
        click(engine, &mut client, "com_115");
        assert_eq!(bit(engine, &client, "character_creation_page"), 1);
        // A gender change on that page: the varp goes out again and keeps the page.
        click(engine, &mut client, "female");
        assert_eq!(bit(engine, &client, "character_creation_female"), 1);
        assert_eq!(
            bit(engine, &client, "character_creation_page"),
            1,
            "still Customise Character"
        );
        click(engine, &mut client, "back");
        assert_eq!(bit(engine, &client, "character_creation_page"), 0);
    });
}

/// Confirm on Customise Character opens the name page, not the cellar (8jKH_7To46o @0:54-1:00,
/// Qh_-AMJpVd0 @2:39): the character is created when the name is accepted.
#[test]
#[cfg(before_742)]
fn confirm_opens_the_character_name_page() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login("uf_namer").expect("login");
        run_ticks(engine, &mut client, 3);
        let click = |engine: &mut Engine, client: &mut HarnessClient, name: &str| {
            client.if_button(
                1,
                com(&format!("playerdesign4:{name}")),
                NONE as u16,
                TypeId::NULL,
            );
            run_ticks(engine, client, 3)
        };
        click(engine, &mut client, "role0");
        click(engine, &mut client, "com_115");
        let confirmed = click(engine, &mut client, "confirm");
        assert!(
            server::scripts(&confirmed)
                .iter()
                .any(|(id, _)| *id == 3943),
            "the name page's clientscript (cs2 3943) runs"
        );
        assert_eq!(progress(engine, &client), 0, "not created before a name");
        assert!(is_open(engine, &client, 1028), "the design screen stays up");
        // The name the player types is claimed (p_setdisplayname); with no database in the
        // harness the claim stays pending, so the cellar waits for its answer.
        let mut text = vec![];
        text.extend_from_slice(b"Uf Namer");
        text.push(rs_ver::STRING_TERMINATOR);
        client.send(ClientProt::ResumePStringDialog, &text);
        run_ticks(engine, &mut client, 3);
        assert_eq!(progress(engine, &client), 0, "still no character");
        let state = engine
            .harness_player(client.pid)
            .unwrap()
            .state
            .active_script
            .as_ref()
            .map(|s| s.execution);
        assert_eq!(
            state,
            Some(rs_vm::state::ExecutionState::DisplayNamePending),
            "waiting on the name's claim"
        );
    });
}

#[test]
fn character_creation_starts_unstable_foundations_in_the_cellar() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine.harness_login("uf_newcomer").expect("login");
        engine.tick();
        client.packets();
        assert_eq!(
            progress(engine, &client),
            0,
            "a new account designs its character first"
        );
        // While the character is designed, Destiny plays and no region track is played or
        // unlocked (Qh_-AMJpVd0, GAPS 6): a new account's spawn square is not its music.
        for _ in 0..4 {
            engine.tick();
        }
        let early = client.packets();
        let destiny = *engine.cache.midi_ids.get("destiny").unwrap();
        let song = varp(engine, "currentsong");
        assert_eq!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .vars
                .get(song)
                .as_int(),
            destiny as i32,
            "Destiny plays during character creation"
        );
        assert!(
            !early
                .iter()
                .any(|(op, body)| *op == ServerProt::MessageGame as u16
                    && body.windows(14).any(|w| w == b"You have unloc")),
            "no music unlocked during character creation"
        );

        let created = create_character(engine, &mut client);
        // The task system's "six Tasks" advice stays dismissed (varc 1421, cs2 3973): none of
        // 4KO2h2xPtdM, 8jKH_7To46o and Qh_-AMJpVd0 shows it over a Task.
        #[cfg(before_742)]
        assert!(
            server::varcs(&created).contains(&(1421, 1)),
            "{:?}",
            server::varcs(&created)
        );
        assert_eq!(
            hints(&created),
            vec![(0, 1, HINT_RING)],
            "a hint on Sir Vant, the ring at the player's feet"
        );
        // Creation sets quest config 131's start value, 5; the Controls overlay takes it to 6.
        assert_eq!(progress(engine, &client), 6, "the Controls overlay's stage");
        assert_eq!(
            cellar_tile(engine, &client),
            Some((30, 9)),
            "the start tile"
        );

        let player = engine.harness_player(client.pid).unwrap();
        let here = player.pathing.coord;
        let (x, z) = (here.x() + 5, here.z() + 6);
        let plank = engine
            .cache
            .objs
            .get_by_debugname("tutorial3_plank")
            .unwrap()
            .id;
        assert!(
            engine
                .zones
                .find_obj(x, 0, z, plank, Some(player.uid.username37()))
                .is_some(),
            "the plank on local (35, 15)"
        );

        let mentor = *engine.cache.midi_ids.get("the mentor").unwrap();
        let song = varp(engine, "currentsong");
        assert_eq!(
            player.vars.get(song).as_int(),
            mentor as i32,
            "The Mentor plays"
        );

        // The side panel: the task system and options only (8jKH_7To46o @56), Rotate Your Camera
        // pinned, the Controls overlay up.
        assert!(is_open(engine, &client, TASK_SIDE), "the task system tab");
        assert!(is_open(engine, &client, OPTIONS), "the options tab");
        assert!(!is_open(engine, &client, INVENTORY), "no inventory tab yet");
        assert!(is_open(engine, &client, CONTROLS), "the Controls overlay");
        assert_eq!(
            varpbit(engine, &client, PINNED_TASK),
            3522,
            "Rotate Your Camera"
        );
        assert_eq!(
            varpbit(engine, &client, FLASH_SIDE),
            2,
            "the arrow at the task tab"
        );

        // An arrow key turns the camera: Rotate Your Camera is done.
        arrow_key(&mut client);
        let mut turned = Vec::new();
        for _ in 0..2 {
            engine.tick();
            turned.extend(client.packets());
        }
        assert_eq!(
            hints(&turned),
            vec![(0, 0, 0)],
            "the ring goes with the camera turned"
        );
        assert_eq!(
            progress(engine, &client),
            7,
            "Rotate Your Camera done (cs2 3227)"
        );
        assert!(!is_open(engine, &client, CONTROLS), "the overlay closes");
        let popup = engine
            .harness_player(client.pid)
            .unwrap()
            .varcs
            .get(POPUP_TASK)
            .as_int();
        assert_eq!(popup, 3522, "TASK COMPLETE! Rotate Your Camera");
        assert_eq!(
            varpbit(engine, &client, PINNED_TASK),
            3500,
            "Talk to Sir Vant"
        );
        assert_eq!(varpbit(engine, &client, FLASH_SIDE), 0, "no arrow after");

        // Talk to Sir Vant: "Hello!" and his warning, each with its voiced take (s001, s002).
        let vant = engine
            .cache
            .npcs
            .get_by_debugname("tutorial3_knight_waitingforbattle")
            .unwrap()
            .id;
        let nid = engine
            .npc_list
            .npcs
            .iter()
            .flatten()
            .find(|n| n.npc.uid.id() == vant)
            .map(|n| n.npc.uid.nid())
            .expect("Sir Vant in the cellar");
        talk_to(&mut client, nid);
        let talk = converse(engine, &mut client, &[], 80);
        assert!(talk.said("Hello!"), "{:?}", talk.texts);
        assert!(
            talk.said("Wait a moment - there's a dragon coming!"),
            "{:?}",
            talk.texts
        );
        let clips: Vec<u16> = talk
            .packets
            .iter()
            .filter(|(op, _)| *op == ServerProt::VorbisSpeechSound as u16)
            .map(|(_, body)| u16::from_be_bytes([body[0], body[1]]))
            .collect();
        assert_eq!(
            clips[..2],
            [1850, 770],
            "the male voice's Hello. and Sir Vant's line"
        );
        assert_eq!(
            progress(engine, &client),
            9,
            "talked; the dragon cutscene's stage"
        );

        // The dragon cutscene: the client's camera shots 1-10 in 2011's order and lengths
        // (4KO2h2xPtdM 16.98-53.72, GAPS 17b), then back to play. Shot 1 began during the talk.
        // Each tick from here: the shot after it, what it sent and where the squire stood.
        // The talk's op script is still suspended through the cutscene, so the player stays locked
        // facing Sir Vant (647: the client side-steps and backs away only under that lock).
        let pid = client.pid;
        let face = |engine: &Engine| engine.harness_player(pid).unwrap().info.face_entity;
        assert_eq!(
            face(engine),
            Some(nid.raw()),
            "facing Sir Vant as the cutscene opens"
        );
        let mut ticks: Vec<CutsceneTick> = vec![(
            shot(engine, &client),
            Vec::new(),
            npc_tile(engine, "tutorial3_squire"),
        )];
        let mut squire_face = vec![npc_face(engine, "tutorial3_squire")];
        let mut goblin = vec![npc_tile(engine, "tutorial3_goblin")];
        // The dragon is tutorial3_dragon_reverse (8860) while it backs away in shot 8.
        let dragon_now = |engine: &Engine| {
            let reverse = npc_tile(engine, "tutorial3_dragon_reverse");
            (
                reverse.or_else(|| npc_tile(engine, "tutorial3_dragon_initial")),
                reverse.is_some(),
            )
        };
        let (tile, reverse) = dragon_now(engine);
        let mut dragon = vec![tile];
        let mut reversed = vec![reverse];
        // Shot 10 holds until s003 is continued (1.7 s to 5.5 s in seven 2010-2011 recordings):
        // eight ticks of it here, more than any timer of ours ran, with nothing ending it.
        let mut held = 0;
        for _ in 0..80 {
            assert!(
                is_open(engine, &client, CUTSCENES),
                "interface 899 runs the camera"
            );
            engine.tick();
            let packets = client.packets();
            let now = shot(engine, &client);
            ticks.push((now, packets, npc_tile(engine, "tutorial3_squire")));
            squire_face.push(npc_face(engine, "tutorial3_squire"));
            goblin.push(npc_tile(engine, "tutorial3_goblin"));
            let (tile, reverse) = dragon_now(engine);
            dragon.push(tile);
            reversed.push(reverse);
            assert_ne!(now, 0, "the cutscene ends only when s003 is continued");
            if now == 10 {
                held += 1;
                if held == 8 {
                    break;
                }
            }
        }
        let mut shots: Vec<(i32, u32)> = Vec::new();
        for (now, _, _) in &ticks {
            match shots.last_mut() {
                Some((last, n)) if last == now => *n += 1,
                _ => shots.push((*now, 1)),
            }
        }
        let order: Vec<i32> = shots.iter().map(|(shot, _)| *shot).collect();
        assert_eq!(order, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10], "{shots:?}");
        let lengths: Vec<u32> = shots[1..9].iter().map(|(_, n)| *n).collect();
        assert_eq!(lengths, vec![6, 3, 13, 6, 7, 4, 4, 9], "{shots:?}");
        assert_eq!(shots[9], (10, 8), "shot 10 for as long as s003 is unread");

        // The dragon stands through shot 3 and runs to the wall as shot 4 opens, two tiles a
        // tick, to (30, 18): 4KO2h2xPtdM has it at the wall 2.44-2.54 s after the cut @25.96,
        // seven tiles on.
        let four = shots_start(&ticks, 4);
        let walk: Vec<Option<(u16, u16)>> = dragon[four..four + 6]
            .iter()
            .map(|tile| tile.map(|tile| local(engine, tile)))
            .collect();
        assert_eq!(
            walk,
            vec![
                Some((30, 25)),
                Some((30, 23)),
                Some((30, 21)),
                Some((30, 19)),
                Some((30, 18)),
                Some((30, 18)),
            ],
            "the dragon runs to the wall from shot 4's first tick"
        );
        // It keeps that tile through shots 5 to 7, tutorial3_dragon_reverse from two ticks before
        // shot 8. In shot 8 it backs away from Sir Vant at a run, moving from the shot's first
        // tick: a size-5 npc steps along x, then z, so two tiles west, two north and one north,
        // on (28, 21) from the shot's third tick (4KO2h2xPtdM @44.1-46.4, every 0.2 s). As shot
        // 9 opens it is tutorial3_dragon_initial again on (28, 19), where shot 10 has it (@46.3,
        // @52.2-52.8, and the minimap @55-104).
        let eight = shots_start(&ticks, 8);
        let nine = shots_start(&ticks, 9);
        let ten = shots_start(&ticks, 10);
        assert!(
            dragon[four + 4..eight]
                .iter()
                .all(|tile| tile.map(|tile| local(engine, tile)) == Some((30, 18))),
            "the dragon over Sir Vant until shot 8"
        );
        assert!(
            reversed[..eight - 2].iter().all(|reverse| !reverse),
            "tutorial3_dragon_initial until it backs away"
        );
        let back: Vec<(Option<(u16, u16)>, bool)> = (eight - 2..=nine)
            .map(|at| (dragon[at].map(|tile| local(engine, tile)), reversed[at]))
            .collect();
        assert_eq!(
            back,
            vec![
                (Some((30, 18)), true),
                (Some((30, 18)), true),
                (Some((28, 18)), true),
                (Some((28, 20)), true),
                (Some((28, 21)), true),
                (Some((28, 21)), true),
                (Some((28, 19)), false),
            ],
            "the dragon backs away through shot 8 and is put on (28, 19) as shot 9 opens"
        );
        assert!(
            (nine..ten).all(|at| {
                dragon[at].map(|tile| local(engine, tile)) == Some((28, 19)) && !reversed[at]
            }),
            "the dragon north-west of Sir Vant through shot 9"
        );
        // Shot 9: the goblin's "Ooh, shiny!" with its clip; shot 10: Sir Vant's s003 with his.
        let shiny = ticks[nine..nine + 9]
            .iter()
            .position(|(_, packets, _)| sent_text(packets, "Ooh, shiny!"))
            .expect("Ooh, shiny! in shot 9");
        assert_eq!(
            shiny, 5,
            "Ooh, shiny! five ticks into shot 9 (4KO2: the cut @46.41, the overhead @49.5)"
        );
        assert_eq!(
            speech(&ticks[nine + shiny].1),
            vec![1215],
            "the goblin's take"
        );
        // The goblin drops in beside the pillar as the shot opens (seq 9965), and is rummaging in
        // the bag a tick before the shot ends (seq 9963; 4KO2 @46.5-46.9 and @51.5).
        assert!(
            npc_anim_sent(&ticks[nine].1, 9965),
            "the goblin's drop as shot 9 opens"
        );
        let rummage = ticks[nine..nine + 9]
            .iter()
            .position(|(_, packets, _)| npc_anim_sent(packets, 9963));
        assert_eq!(rummage, Some(8), "the goblin's rummage on shot 9's tick 8");
        // Its walk to the bag is asked for on tick 3 and moves it on tick 4, one tick before the
        // overhead (4KO2: it starts to turn and walk @48.73-48.80, the overhead is up @49.47).
        assert!(goblin[nine].is_some(), "the goblin is in as shot 9 opens");
        let walk = goblin[nine..nine + 9]
            .iter()
            .position(|tile| *tile != goblin[nine]);
        assert_eq!(
            walk,
            Some(4),
            "the goblin leaves the pillar on shot 9's tick 4"
        );
        // Its mutters wait for the rummage: "Ooh, shiny!" stays overhead to the shot's end.
        assert!(
            !ticks[nine..nine + 9].iter().any(|(_, packets, _)| {
                ["Heh heh heh.", "Mine, all mine!", "Ooh!", "Me get rich!"]
                    .iter()
                    .any(|line| sent_text(packets, line))
            }),
            "no mutter replaces Ooh, shiny! inside shot 9"
        );
        let ten = shots_start(&ticks, 10);
        assert!(
            sent_text(&ticks[ten].1, "I need some help over here!"),
            "s003 as shot 10 opens"
        );
        assert_eq!(speech(&ticks[ten].1), vec![882], "Sir Vant's s003 take");
        assert_eq!(
            progress(engine, &client),
            9,
            "still the cutscene's stage until s003 is read"
        );
        assert_eq!(
            face(engine),
            Some(nid.raw()),
            "still facing Sir Vant under s003"
        );
        // s003 continued. The tick that takes it has the camera back (varc 1007 = 0, with 899
        // still open for its hook), the minimap back and TASK COMPLETE! Talk to Sir Vant, as 2011
        // has them in the frame the box goes (4KO2h2xPtdM @53.7; 8jKH_7To46o @128.7-129.3);
        // 899 closes a tick later.
        let read = converse(engine, &mut client, &[], 1);
        assert_eq!(
            shot(engine, &client),
            10,
            "shot 10 until the continue is taken"
        );
        engine.tick();
        let release = client.packets();
        assert_eq!(shot(engine, &client), 0, "the camera released on that tick");
        assert!(
            release
                .iter()
                .any(|(op, b)| *op == ServerProt::MinimapToggle as u16 && b[0] == 0),
            "the minimap back on the release's tick"
        );
        assert!(
            popup_at(&release, 3500).is_some(),
            "TASK COMPLETE! on the release's tick"
        );
        assert!(
            is_open(engine, &client, CUTSCENES),
            "899 still open on the tick its hook runs"
        );
        engine.tick();
        assert!(
            !is_open(engine, &client, CUTSCENES),
            "899 closed a tick after the release"
        );
        let after: Vec<(u16, Vec<u8>)> = read
            .packets
            .into_iter()
            .chain(release)
            .chain(client.packets())
            .collect();
        assert_eq!(
            hints(&after),
            vec![(0, 1, HINT_RING)],
            "the hint on Sir Vant again after s003"
        );
        assert_eq!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .varcs
                .get(POPUP_TASK)
                .as_int(),
            3500,
            "TASK COMPLETE! Talk to Sir Vant"
        );
        assert_eq!(face(engine), None, "the lock ends with the talk's script");
        assert_eq!(progress(engine, &client), 10, "Assist Sir Vant");
        assert_eq!(
            varpbit(engine, &client, PINNED_TASK),
            3501,
            "Assist Sir Vant pinned"
        );

        assert_eq!(
            cellar_tile(engine, &client),
            Some((28, 12)),
            "the player backed off to the west wall"
        );

        // The squire's part, timed against 4KO2 at 30 fps (GAPS 18): "Uh-oh!" in shot 1, "Help!" a
        // tick into shot 2, the fireball a tick before shot 5, "Aaargh!" a tick into it, then he
        // burns and his kit lies on (32, 13).
        let shot_at = |n: i32| ticks.iter().position(|(shot, _, _)| *shot == n).unwrap();
        let (two, five) = (shot_at(2), shot_at(5));
        let uh_oh = std::iter::once(&talk.packets)
            .chain(ticks[..two].iter().map(|(_, packets, _)| packets))
            .any(|packets| sent_text(packets, "Uh-oh!"));
        assert!(uh_oh, "Uh-oh! in shot 1");
        let early: Vec<u16> = std::iter::once(&talk.packets)
            .chain(ticks[..two].iter().map(|(_, packets, _)| packets))
            .flat_map(|packets| speech(packets))
            .collect();
        assert_eq!(early, vec![1850, 770, 1319], "then his Uh-oh take");
        // Each voice line stops the one before it (VORBIS_SPEECH_STOP, then the line's take).
        assert!(each_voice_stops_the_last(&talk.packets));
        assert!(
            ticks
                .iter()
                .all(|(_, packets, _)| each_voice_stops_the_last(packets))
        );
        assert!(
            sent_text(&ticks[two + 1].1, "Help!"),
            "Help! a tick into shot 2"
        );
        assert_eq!(speech(&ticks[two + 1].1), vec![1284], "his Help! take");
        assert_eq!(
            ticks[two].2.map(|tile| local(engine, tile)),
            Some((33, 13)),
            "south along x = 33 by shot 2"
        );
        assert_eq!(
            ticks[five].2.map(|tile| local(engine, tile)),
            Some((32, 13)),
            "at the ladder's foot in shot 5"
        );
        // MAP_PROJANIM (zone prot 14) rides in the tick's UPDATE_ZONE_PARTIAL_ENCLOSED: its spotanim
        // is the u16 after the coord, dx, dz and target.
        let fire = |packets: &[(u16, Vec<u8>)]| {
            packets
                .iter()
                .filter(|(op, _)| *op == ServerProt::UpdateZonePartialEnclosed as u16)
                .any(|(_, body)| {
                    (0..body.len()).any(|i| {
                        body[i] == ZoneProt::MapProjAnim as u8
                            && body.get(i + 6..i + 8) == Some(&2148u16.to_be_bytes()[..])
                    })
                })
        };
        let fired: Vec<usize> = (0..ticks.len()).filter(|&i| fire(&ticks[i].1)).collect();
        assert_eq!(
            fired,
            vec![five - 1],
            "the fireball leaves a tick before shot 5"
        );
        // Shot 5 opens on him facing the fire, the doorway (32, 17), not Sir Vant on (32, 16)
        // behind it (4KO2 @33.9; in-client ufdragon17 he faced away till his "Aaargh!").
        let origin = cellar_origin(engine);
        assert_eq!(
            squire_face[five],
            Some((
                CoordGrid::fine(origin.0 + 32, 1),
                CoordGrid::fine(origin.1 + 17, 1)
            )),
            "the squire faces the fire as shot 5 opens"
        );
        // Seq 12226 (raise the shield and vanish, 0.56 s; NPC_INFO's anim block, as Sir Vant's
        // swing below) with his "Aaargh!" as the fire lands, not as shot 5 opens: there it hid him
        // before the fire came (in-client ufdragon18).
        #[cfg(before_742)]
        let shield = [0x2F, 0xC2u8.wrapping_add(128)].repeat(4);
        #[cfg(since_742)]
        let shield = [0x2Fu8, 0xC2].repeat(4);
        let hides = |packets: &[(u16, Vec<u8>)]| {
            packets.iter().any(|(op, body)| {
                *op == ServerProt::NpcInfo as u16 && body.windows(8).any(|w| w == shield)
            })
        };
        assert!(
            !hides(&ticks[five].1) && hides(&ticks[five + 1].1),
            "the squire's seq 12226 a tick into shot 5"
        );
        assert!(
            sent_text(&ticks[five + 1].1, "Aaargh!"),
            "Aaargh! a tick into shot 5"
        );
        assert_eq!(speech(&ticks[five + 1].1), vec![1292], "his scream");
        assert!(ticks[five + 2].2.is_some(), "he burns a tick later");
        assert!(ticks[five + 3].2.is_none(), "and is gone the tick after");

        // Shot 7: the player's panic, seq 12270, from the shot's first tick (PLAYER_INFO's anim
        // block carries it four times).
        let panic = 12270u16.to_be_bytes().repeat(4);
        let seven = shot_at(7);
        assert!(
            ticks[seven]
                .1
                .iter()
                .any(|(op, body)| *op == ServerProt::PlayerInfo as u16
                    && body.windows(8).any(|w| w == panic)),
            "the player's panic, seq 12270, as shot 7 opens"
        );

        // The dragon's roar, seq 12259, starts on shot 2's last tick: its head thrust (the seq's
        // roar sound, 43 cycles in) comes 0.25-0.5 s after shot 3 opens (4KO2 @24.6-24.8 against
        // the cut @24.3; vGlx cut ~@33.1, thrust @33.35-33.5).
        let three = shot_at(3);
        assert!(
            npc_anim_sent(&ticks[three - 1].1, 12259),
            "the roar starts a tick before shot 3"
        );
        assert!(
            !npc_anim_sent(&ticks[three].1, 12259),
            "and is not restarted as shot 3 opens"
        );

        // Shot 6: Sir Vant's swing, seq 12232, from the shot's first tick.
        let six = shot_at(6);
        assert!(
            npc_anim_sent(&ticks[six].1, 12232),
            "Sir Vant's swing, seq 12232, as shot 6 opens"
        );

        let origin = cellar_origin(engine);
        let at = |x: u16, z: u16| (origin.0 + x, origin.1 + z);
        let receiver = engine.harness_player(client.pid).unwrap().uid.username37();
        for name in ["bronze_platebody", "bronze_sq_shield", "bronze_sword"] {
            let id = engine.cache.objs.get_by_debugname(name).unwrap().id;
            let (x, z) = at(32, 13);
            assert!(
                engine.zones.find_obj(x, 0, z, id, Some(receiver)).is_some(),
                "{name} on (32, 13)"
            );
        }
        let burnt = engine
            .cache
            .locs
            .get_by_debugname("tutorial3_cellar_ladder_breaking")
            .unwrap()
            .id;
        let (x, z) = at(32, 12);
        assert!(
            loc_ids(engine, x, z).contains(&burnt),
            "the ladder burnt: {:?}",
            loc_ids(engine, x, z)
        );

        let mut later = Vec::new();
        for _ in 0..60 {
            engine.tick();
            later.extend(client.packets());
        }
        // The goblin mutters as it rummages, a 1-in-8 chance a tick. Sixty ticks went by without
        // a line once on CI (run 43461102110), so the wait goes on until one is heard.
        let muttered = |packets: &[(u16, Vec<u8>)]| {
            ["Heh heh heh.", "Mine, all mine!", "Ooh!", "Me get rich!"]
                .iter()
                .any(|line| sent_text(packets, line))
        };
        for tick in 0..340 {
            if muttered(&later) {
                break;
            }
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            later.extend(client.packets());
        }
        assert!(muttered(&later), "the goblin talks to itself at the bag");
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle").map(|tile| local(engine, tile)),
            Some((32, 16)),
            "Sir Vant keeps his tile"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_squire"),
            None,
            "the squire is gone"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_goblin").map(|tile| local(engine, tile)),
            Some((34, 13)),
            "the goblin at Sir Vant's bag"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_dragon_initial").map(|tile| local(engine, tile)),
            Some((28, 19)),
            "the dragon stays at the wall north-west of Sir Vant"
        );
    });
}

fn cheat(client: &mut HarnessClient, input: &str) {
    client.client_cheat(input);
}

/// The index of the npc of a type nearest the first harness player (the static world can hold
/// the same type as a copy, Explorer Jack's house).
fn npc_nid(engine: &Engine, name: &str) -> Nid {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let me = engine
        .player_list
        .players
        .iter()
        .flatten()
        .next()
        .map(|p| p.player.pathing.coord);
    engine
        .npc_list
        .npcs
        .iter()
        .flatten()
        .filter(|n| n.npc.uid.id() == id)
        .min_by_key(|n| {
            me.map(|c| {
                let d = n.npc.pathing.coord;
                (i32::from(d.x()) - i32::from(c.x())).abs()
                    + (i32::from(d.z()) - i32::from(c.z())).abs()
            })
            .unwrap_or(0)
        })
        .map(|n| n.npc.uid.nid())
        .unwrap_or_else(|| panic!("{name} in the world"))
}

fn obj_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.objs.get_by_debugname(name).unwrap().id
}

fn run_ticks(engine: &mut Engine, client: &mut HarnessClient, n: usize) -> Vec<(u16, Vec<u8>)> {
    let mut out = Vec::new();
    for tick in 0..n {
        // A client says it is still there; the harness drops one silent for too long.
        if tick % 10 == 0 {
            client.send(ClientProt::NoTimeout, &[]);
        }
        engine.tick();
        out.extend(client.packets());
    }
    out
}

/// Take (OPOBJ3) on a ground obj at world (x, z).
fn take(client: &mut HarnessClient, obj: u16, x: u16, z: u16) {
    client.op_obj(3, x, z, TypeId::new(obj));
}

/// Wear / Wield (op 2) on a backpack slot.
fn wear(client: &mut HarnessClient, obj: u16, slot: u16) {
    client.if_button(2, i32::from(INVENTORY) << 16, slot, TypeId::new(obj));
}

/// Op 1 on a loc at world (x, z).
fn oploc1(client: &mut HarnessClient, loc: TypeId, x: u16, z: u16) {
    client.op_loc(1, x, z, loc);
}

/// Op 1 on an npc (OPNPC1).
fn opnpc1(client: &mut HarnessClient, nid: Nid) {
    client.op_npc(1, nid);
}

/// A backpack item used on a loc at world (x, z).
fn use_on_loc(client: &mut HarnessClient, obj: u16, slot: u16, loc: TypeId, x: u16, z: u16) {
    client.op_loc_t(
        x,
        z,
        loc,
        i32::from(INVENTORY) << 16,
        slot,
        TypeId::new(obj),
    );
}

fn slot_of(engine: &Engine, client: &HarnessClient, obj: u16) -> Option<u16> {
    let player = engine.harness_player(client.pid).unwrap();
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    let inv = player.invs.get(&inv)?;
    (0..28u16).find(|&slot| inv.get(slot).map(|o| o.obj) == Some(TypeId::new(obj)))
}

/// A fresh character in the cellar, put at step `stage` of varp 281 (::ufstage rebuilds the
/// cellar as a login at that step would).
fn at_stage(engine: &mut Engine, name: &str, stage: i32) -> HarnessClient {
    engine.harness_reset();
    let mut client = engine.harness_login(name).expect("login");
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Maintainer;
    engine.tick();
    client.packets();
    create_character(engine, &mut client);
    cheat(&mut client, &format!("~ufstage {stage}"));
    // The creation's cellar goes the tick the player leaves it, with its Sir Vant and the rest,
    // so npc lookups find this cellar's.
    let packets = run_ticks(engine, &mut client, 5);
    assert_eq!(progress(engine, &client), stage);
    if (10..45).contains(&stage) {
        assert!(
            npc_anim_sent(&packets, 9963),
            "a cellar built with the goblin in it has it rummaging"
        );
    }
    // Back to a player's level: the engine counts isolated (staff) players as they log in, and
    // a level raised after it would be taken off that count at logout.
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .staff_mod_level = StaffModLevel::Normal;
    client
}

/// Build plan stage 4: Sir Vant's s004-s005, the squire's gear, Equip Yourself, the goblin
/// (4KO2h2xPtdM @60-96, refs GAPS 19).
#[test]
fn the_squires_gear_and_the_goblin() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_gear", 10);
        let origin = cellar_origin(engine);
        let at = |x: u16, z: u16| (origin.0 + x, origin.1 + z);

        talk_to(
            &mut client,
            npc_nid(engine, "tutorial3_knight_waitingforbattle"),
        );
        // In the doorway he faces north, to the dragon, and does not turn to the player while he
        // talks (4KO2h2xPtdM @61-74: his shield's front to a camera north of him, the player
        // behind him).
        let north = Some((
            CoordGrid::fine(origin.0 + 32, 1),
            CoordGrid::fine(origin.1 + 20, 1),
        ));
        assert_eq!(
            npc_face(engine, "tutorial3_knight_waitingforbattle"),
            north,
            "Sir Vant faces north in the doorway"
        );
        let talk = converse(engine, &mut client, &[], 200);
        assert_eq!(
            npc_face(engine, "tutorial3_knight_waitingforbattle"),
            north,
            "Sir Vant still faces north after the talk"
        );
        assert!(
            !npc_has_target(engine, "tutorial3_knight_waitingforbattle"),
            "Sir Vant did not turn to the player"
        );
        assert!(talk.said(
            "Thank goodness you're here! My squire's dead, and there's a goblin going through my bag!"
        ));
        assert!(talk.said(
            "I can't turn my back on this dragon. I need you to take my squire's equipment and deal with the goblin!"
        ));
        assert_eq!(speech(&talk.packets), vec![887, 807]);
        assert_eq!(progress(engine, &client), 15, "Gather the Squire's Gear");
        let mut later = talk.packets.clone();
        later.extend(run_ticks(engine, &mut client, 4));
        assert_eq!(
            hints(&later),
            vec![(0, 2, HINT_RING)],
            "the hint on the gear, the ring"
        );

        // The gear: the inventory, its arrow and TASK COMPLETE come with the third piece.
        let (gx, gz) = at(32, 13);
        let kit =
            ["bronze_platebody", "bronze_sq_shield", "bronze_sword"].map(|n| obj_id(engine, n));
        let mut gathering = Vec::new();
        for (i, obj) in kit.iter().enumerate() {
            take(&mut client, obj.g2(), gx, gz);
            gathering = run_ticks(engine, &mut client, 12);
            if i < 2 {
                assert_eq!(progress(engine, &client), 15);
                assert!(!is_open(engine, &client, INVENTORY), "no inventory yet");
                assert!(!equip_hint_shown(&gathering), "no hint before the third");
            }
        }
        assert_eq!(progress(engine, &client), 20, "Equip Yourself");
        assert!(is_open(engine, &client, INVENTORY), "the inventory tab");
        assert_eq!(
            varpbit(engine, &client, FLASH_SIDE),
            5,
            "the arrow at the inventory tab"
        );
        // The pack's "Click to equip." box with the third piece (4KO2h2xPtdM @80.0).
        assert!(equip_hint_shown(&gathering), "Click to equip.");

        // Not yet armed: Sir Vant stops the attack.
        let goblin = npc_nid(engine, "tutorial3_goblin");
        opnpc1(&mut client, goblin);
        let stopped = converse(engine, &mut client, &[], 60);
        assert!(stopped.said(
            "Wait, you're not properly armed. You should equip all the kit you've picked up."
        ));

        let mut wearing = Vec::new();
        for (i, obj) in kit.iter().enumerate() {
            let slot = slot_of(engine, &client, obj.g2()).expect("in the backpack");
            wear(&mut client, obj.g2(), slot);
            let worn = run_ticks(engine, &mut client, 2);
            // The box goes with the first piece worn (4KO2h2xPtdM @81.5) and stays away.
            assert_eq!(equip_hint_hidden(&worn), i == 0, "piece {i}");
            assert!(!equip_hint_shown(&worn));
            wearing.extend(worn);
            if i < 2 {
                assert_eq!(progress(engine, &client), 25 + 5 * i as i32);
                // Combat comes with the sword in hand (4KO2h2xPtdM @82.00), worn last here.
                assert!(!is_open(engine, &client, COMBAT_SIDE), "no combat tab yet");
            }
        }
        run_ticks(engine, &mut client, 2);
        assert_eq!(progress(engine, &client), 35, "Kill the Goblin");
        assert!(is_open(engine, &client, COMBAT_SIDE), "the combat tab");
        assert!(is_open(engine, &client, 387), "the worn equipment tab");
        assert_eq!(
            varpbit(engine, &client, FLASH_SIDE),
            6,
            "the arrow at worn equipment"
        );
        // The ring moves to the goblin as the third piece goes on (the equip runs in a script
        // with no region selected: ufrest13's "no active_region").
        assert!(
            hints(&wearing).contains(&(0, 1, HINT_RING)),
            "{:?}",
            hints(&wearing)
        );

        // The fight. 2011's goblin stands and turns to the player as the player's first swing
        // starts, and hits every 3 ticks from its square, the first two ticks after that swing
        // (4KO2h2xPtdM 2011-04-30: turned @96.55, hit @97.13, its hits @97.67, 99.55, 101.4;
        // Kw7h2jY9ANQ 2011-05-13: its seven hits @198.1-209.1 against the player's six).
        const GOBLIN_ATTACK: u16 = 6184;
        const GOBLIN_ATTACK_SOUND: u16 = 469;
        const RUMMAGE: u16 = 9963;
        const MUTTERS: [&str; 4] = ["Heh heh heh.", "Mine, all mine!", "Ooh!", "Me get rich!"];
        let home = npc_tile(engine, "tutorial3_goblin").expect("the goblin");
        let bag = Some((CoordGrid::fine(home.0 + 1, 1), CoordGrid::fine(home.1, 1)));
        assert_eq!(npc_face(engine, "tutorial3_goblin"), bag, "at the bag");
        assert!(!npc_has_target(engine, "tutorial3_goblin"));
        opnpc1(&mut client, goblin);
        let (mut faced, mut turned, mut swing) = (None, None, None);
        for tick in 0..60 {
            engine.tick();
            let now = client.packets();
            let player = engine.harness_player(client.pid).unwrap().pathing.coord;
            let to_player = Some((
                CoordGrid::fine(player.x(), 1),
                CoordGrid::fine(player.z(), 1),
            ));
            if faced.is_none() && npc_face(engine, "tutorial3_goblin") == to_player {
                faced = Some(tick);
            }
            if turned.is_none() && npc_has_target(engine, "tutorial3_goblin") {
                turned = Some(tick);
            }
            if npc_anim_sent(&now, GOBLIN_ATTACK) {
                swing = Some(tick);
                break;
            }
        }
        let first = faced.expect("the goblin turns to the player");
        assert_eq!(turned, Some(first + 1), "and keeps facing them");
        assert_eq!(swing, Some(first + 2), "its first swing");

        // Left alone it goes back to the bag, even with the player in reach (the 2011 wiki's
        // page, 2011-04-16). When: no source; here 289's 8 ticks after the last hit.
        let (wx, wz) = at(30, 9);
        walk_to(&mut client, wx, wz);
        let mut back = None;
        for tick in 0..12 {
            engine.tick();
            let now = client.packets();
            assert!(
                !npc_anim_sent(&now, GOBLIN_ATTACK),
                "no swing at a player out of reach (tick {tick})"
            );
            assert_eq!(npc_tile(engine, "tutorial3_goblin"), Some(home));
            if back.is_none() && !npc_has_target(engine, "tutorial3_goblin") {
                back = Some(tick);
                assert!(npc_anim_sent(&now, RUMMAGE), "rummaging again");
                assert_eq!(npc_face(engine, "tutorial3_goblin"), bag);
            }
        }
        assert_eq!(back, Some(5), "back at the bag 8 ticks after the hit");

        // The fight, to the goblin's end and Sir Vant's s007.
        opnpc1(&mut client, goblin);
        let mut packets = Vec::new();
        let mut swings: Vec<usize> = Vec::new();
        let mut unbroken = false;
        for tick in 0..900 {
            if tick % 20 == 0 {
                client.send(ClientProt::NoTimeout, &[]);
            }
            engine.tick();
            let now = client.packets();
            let fighting = npc_has_target(engine, "tutorial3_goblin");
            if let Some(tile) = npc_tile(engine, "tutorial3_goblin") {
                assert_eq!(tile, home, "it never leaves its square");
            }
            if fighting {
                for line in MUTTERS {
                    assert!(!sent_text(&now, line), "{line} in a fight (tick {tick})");
                }
            } else {
                unbroken = false;
            }
            // By its attack's sound: on a tick the player's hit lands too, the goblin's defend
            // anim (set later in the tick, same priority or higher) takes the swing's place.
            if synth_sent(&now, GOBLIN_ATTACK_SOUND) {
                if unbroken {
                    assert_eq!(tick - swings[swings.len() - 1], 3, "a swing every 3 ticks");
                }
                swings.push(tick);
                unbroken = true;
            }
            packets.extend(now);
            if progress(engine, &client) == 45 {
                break;
            }
        }
        assert!(swings.len() >= 2, "it fights back: {swings:?}");
        packets.extend(run_ticks(engine, &mut client, 2));
        assert_eq!(progress(engine, &client), 45, "Find Out Sir Vant's Plan");
        assert_eq!(
            npc_tile(engine, "tutorial3_goblin"),
            None,
            "the goblin is dead"
        );
        assert!(sent_text(
            &packets,
            "Thank you! Now to deal with the dragon."
        ));
        assert!(speech(&packets).contains(&730));
    });
}

/// Build plan stages 5-6: the plan (s009-s012), the quest list tab, the meat, the wall and the
/// ramp.
#[test]
fn sir_vants_plan_the_meat_and_the_ramp() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_plan", 45);
        let origin = cellar_origin(engine);
        let at = |x: u16, z: u16| (origin.0 + x, origin.1 + z);

        talk_to(
            &mut client,
            npc_nid(engine, "tutorial3_knight_waitingforbattle"),
        );
        let plan = converse(engine, &mut client, &[], 300);
        for line in [
            "This dragon's a tougher customer than I'd expected, but I know a way we can defeat it.",
            "We're going to lure the dragon there and then collapse the roof on top of it.",
            "The dragon will eat it and fall asleep.",
            "Once you've got the drugged meat you'll need to climb over the wall next to me.",
        ] {
            assert!(plan.said(line), "{line}");
        }
        assert_eq!(speech(&plan.packets), vec![732, 943, 806, 726]);
        // From the plan's last line he keeps the dragon's attention: cache 786's Sir Vant 8852.
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_distracting").map(|t| local(engine, t)),
            Some((32, 16)),
            "Sir Vant distracting the dragon"
        );
        assert_eq!(npc_tile(engine, "tutorial3_knight_waitingforbattle"), None);
        // Turned to the dragon's middle tile, and not to the player by the line that follows the
        // change (4KO2h2xPtdM @117.6-120, @131.5-136.6: his back to the player south of him).
        assert_eq!(
            npc_face(engine, "tutorial3_knight_distracting"),
            Some((
                CoordGrid::fine(origin.0 + 30, 1),
                CoordGrid::fine(origin.1 + 21, 1)
            )),
            "Sir Vant faces the dragon after the plan"
        );
        assert!(
            !npc_has_target(engine, "tutorial3_knight_distracting"),
            "Sir Vant did not turn to the player"
        );
        // The camera cuts to the pillars for the second line and to the food bowl for the third,
        // and is the player's again for the fourth (4KO2h2xPtdM @112.9, @114.7, @116.0): each
        // line's voice clip, with the camera packets around it. A shot's two packets follow its
        // line's clip: the engine writes camera moves at the end of the tick (update_map), and
        // cam_reset at once.
        let (moveto, lookat, reset, voice) = (
            ServerProt::CamMoveTo as u16,
            ServerProt::CamLookAt as u16,
            ServerProt::CamReset as u16,
            ServerProt::VorbisSpeechSound as u16,
        );
        let shots: Vec<u16> = plan
            .packets
            .iter()
            .filter(|(op, _)| [moveto, lookat, reset, voice].contains(op))
            .map(|(op, body)| {
                if *op == voice {
                    u16::from_be_bytes([body[0], body[1]])
                } else {
                    *op
                }
            })
            .collect();
        assert_eq!(
            shots,
            vec![732, 943, moveto, lookat, 806, moveto, lookat, reset, 726],
            "two shots, then the player's camera"
        );
        assert_eq!(progress(engine, &client), 50, "Check your Quest Journal");
        #[cfg(before_742)]
        {
            assert!(is_open(engine, &client, 190), "the quest list tab");
            assert_eq!(varpbit(engine, &client, FLASH_SIDE), 4);
        }
        // 742 has no quest tab: the arrow is at the Noticeboard's stone.
        #[cfg(since_742)]
        assert_eq!(varpbit(engine, &client, FLASH_SIDE), 2);

        // The journal (quest list row 147), the world map (then its close) and the compass
        // ("Face North").
        let button = |client: &mut HarnessClient, name: &str, slot: i32| {
            client.if_button(1, com(name), slot as u16, TypeId::NULL);
        };
        // The tab clicked at its arrow: the arrow stops (4KO2h2xPtdM @118-120; worn equipment's
        // @85.5-86.5).
        #[cfg(before_742)]
        button(&mut client, "toplevel:stone3", NONE);
        #[cfg(since_742)]
        button(&mut client, "toplevel:stone1", NONE);
        run_ticks(engine, &mut client, 2);
        assert_eq!(varpbit(engine, &client, FLASH_SIDE), 0, "the tab clicked");
        assert_eq!(varpbit(engine, &client, 4895), 3, "tutorial_version");
        // The arrow moves to the quest's row: the client draws it at 55 on an Unstable
        // Foundations account (clientscript 1661; 4KO2h2xPtdM @119.0-120.0).
        #[cfg(before_742)]
        let journal = {
            assert_eq!(progress(engine, &client), 55, "the quest list opened");
            button(&mut client, "questlist_v4:quests", 147);
            run_ticks(engine, &mut client, 3)
        };
        // 742: "Open Noticeboard", then the Featured page's Quests box, which has no row for the
        // quest and opens its journal.
        #[cfg(since_742)]
        let journal = {
            button(&mut client, "interface_1056:com_55", NONE);
            run_ticks(engine, &mut client, 2);
            button(&mut client, "interface_1345:com_23", NONE);
            run_ticks(engine, &mut client, 3)
        };
        assert_eq!(progress(engine, &client), 60, "Check your World Map");
        assert_eq!(
            varpbit(engine, &client, FLASH_SIDE),
            19,
            "the arrow at the globe"
        );
        assert!(
            switched_to_task(&journal),
            "a new Task brings the panel to the task system (4KO2h2xPtdM @83.75, @103.75)"
        );
        engine.harness_close_modal(client.pid);
        // 742: the Noticeboard's full-screen toplevel gives the gameframe back at the tick's end.
        #[cfg(since_742)]
        run_ticks(engine, &mut client, 1);
        button(&mut client, "toplevel:worldmap_icon", NONE);
        let map = run_ticks(engine, &mut client, 3);
        // The map opens on the cellar the copy was made from (square 57_77, the "Tutorial
        // Cellar" areas), not the copy's own tiles, with the arrow at its close button.
        let here = engine
            .harness_player(client.pid)
            .unwrap()
            .varcs
            .get(622)
            .as_int();
        let (hx, hz) = ((here >> 14) & 0x3FFF, here & 0x3FFF);
        assert!(
            (57 * 64..58 * 64).contains(&hx) && (77 * 64..78 * 64).contains(&hz),
            "varc 622 on square 57_77, not the copy: {hx},{hz}"
        );
        let closearrow = com("worldmap:closearrow");
        assert!(
            server::hides(&map).iter().any(|(c, _)| *c == closearrow),
            "the arrow at the world map's close button (755:45)"
        );
        button(&mut client, "worldmap:close", NONE);
        run_ticks(engine, &mut client, 3);
        assert_eq!(progress(engine, &client), 62, "Realign your Minimap");
        button(&mut client, "toplevel:compass_clickzone", NONE);
        run_ticks(engine, &mut client, 3);
        assert_eq!(progress(engine, &client), 65, "Climb the Wall");

        // The bag: one parcel of meat.
        let bag = engine
            .cache
            .locs
            .get_by_debugname("tutorial3_knights_bag")
            .unwrap()
            .id;
        let (bx, bz) = at(35, 13);
        oploc1(&mut client, bag, bx, bz);
        let search = converse(engine, &mut client, &[], 60);
        assert!(search.said(
            "The bag contains several parcels of meat, all wrapped up in paper. You take one."
        ));
        let meat = obj_id(engine, "tutorial3_meat");
        assert!(slot_of(engine, &client, meat.g2()).is_some(), "the meat");

        // The wall (Climb the Wall at 65: the quest journal, world map and minimap steps between
        // are their own stage).
        let ropes = varp(engine, "tutorial");
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .vars
            .set(ropes, VarValue::Int(65));
        run_ticks(engine, &mut client, 2);
        let wall = engine
            .cache
            .locs
            .get_by_debugname("tutorial3_cellar_barricade_clickarea")
            .unwrap()
            .id;
        let (wx, wz) = at(35, 16);
        oploc1(&mut client, wall, wx, wz);
        let high = converse(engine, &mut client, &[], 60);
        assert!(high.said("Even this low section of the wall is too high for you to climb over."));
        assert_eq!(progress(engine, &client), 70, "Make a Ramp");

        let plank = obj_id(engine, "tutorial3_plank");
        let (px, pz) = at(35, 15);
        take(&mut client, plank.g2(), px, pz);
        run_ticks(engine, &mut client, 12);
        let slot = slot_of(engine, &client, plank.g2()).expect("the plank");
        use_on_loc(&mut client, plank.g2(), slot, wall, wx, wz);
        let ramp = converse(engine, &mut client, &[], 60);
        assert!(ramp.said("You use the plank to construct a crude ramp."));
        assert_eq!(progress(engine, &client), 75, "Climb the Wall, the ramp up");
        assert!(slot_of(engine, &client, plank.g2()).is_none());
    });
}

/// The cellar copy's local (0, 0), from the player's own tile.
fn player_origin(engine: &Engine, client: &HarnessClient) -> (u16, u16) {
    let coord = engine.harness_player(client.pid).unwrap().pathing.coord;
    let (lx, lz) = cellar_tile(engine, client).expect("in the cellar");
    (coord.x() - lx, coord.z() - lz)
}

fn give(engine: &mut Engine, client: &HarnessClient, slot: u16, obj: u16, num: u32) {
    let inv = engine.cache.invs.get_by_debugname("inv").unwrap().id;
    engine
        .harness_player_mut(client.pid)
        .unwrap()
        .invs
        .get_mut(&inv)
        .unwrap()
        .set(slot, TypeId::new(obj), num);
}

fn loc_id(engine: &Engine, name: &str) -> TypeId {
    engine.cache.locs.get_by_debugname(name).unwrap().id
}

fn varpbit_named(engine: &Engine, client: &HarnessClient, name: &str) -> i32 {
    let id = engine.cache.varpbits.get_by_debugname(name).unwrap().id;
    varpbit(engine, client, id.g2())
}

/// Op 1 (the held item's first op) on a backpack slot.
fn held1(client: &mut HarnessClient, obj: u16, slot: u16) {
    client.if_button(1, i32::from(INVENTORY) << 16, slot, TypeId::new(obj));
}

/// A backpack item used on another (IF_BUTTONT).
fn use_on_item(client: &mut HarnessClient, used: (u16, u16), target: (u16, u16)) {
    let backpack = i32::from(INVENTORY) << 16;
    client.if_button_t(
        backpack,
        used.1,
        TypeId::new(used.0),
        backpack,
        target.1,
        TypeId::new(target.0),
    );
}

/// A backpack item used on an npc (OPNPCT).
fn use_on_npc(client: &mut HarnessClient, obj: u16, slot: u16, nid: Nid) {
    client.op_npc_t(nid, i32::from(INVENTORY) << 16, slot, TypeId::new(obj));
}

/// Advances the engine until the conversation's boxes stop, answering them, then waits out a cutscene's
/// silence and answers what follows, up to `max` ticks in all.
fn play_out(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    max: usize,
) -> (Vec<String>, Vec<(u16, Vec<u8>)>) {
    let mut texts = Vec::new();
    let mut packets = Vec::new();
    let mut spent = 0;
    while spent < max {
        match engine.harness_player(client.pid) {
            Some(_) => {}
            None => panic!(
                "player gone after {spent} ticks; texts {texts:?}; messages {:?}",
                HarnessClient::game_messages(&packets)
            ),
        }
        let talk = converse(engine, client, choices, 30);
        let quiet = talk.texts.is_empty();
        texts.extend(talk.texts);
        packets.extend(talk.packets);
        spent += 30;
        if quiet {
            let more = run_ticks(engine, client, 10);
            texts.extend(rs_test::talk::settexts(&more).into_iter().map(|(_, t)| t));
            packets.extend(more);
            spent += 10;
            if !is_open(engine, client, CUTSCENES) && spent > 60 {
                break;
            }
        }
    }
    (texts, packets)
}

fn said(texts: &[String], needle: &str) -> bool {
    let joined = texts.join(" ").replace("<br>", " ");
    joined.contains(needle)
}

/// Build plan stage 7: the meat in the bowl and the sleep cutscene (4KO2h2xPtdM @190-237).
#[test]
fn the_dragon_is_put_to_sleep() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_sleep", 80);
        let origin = player_origin(engine, &client);
        // A login at 80 finds Sir Vant keeping the dragon's attention (8852).
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_distracting").map(|t| local(engine, t)),
            Some((32, 16))
        );
        let meat = obj_id(engine, "tutorial3_meat");
        give(engine, &client, 0, meat.g2(), 1);
        engine.harness_telejump(client.pid, origin.0 + 17, 0, origin.1 + 37);
        run_ticks(engine, &mut client, 3);
        use_on_loc(
            &mut client,
            meat.g2(),
            0,
            loc_id(engine, "tutorial3_foodbowl_west"),
            origin.0 + 17,
            origin.1 + 35,
        );
        // The meat shows in the bowl once it is put there, three ticks into the player's
        // animation (4KO2h2xPtdM @197.45-199.0; in the bowl @200.2 to @223.65).
        let early = run_ticks(engine, &mut client, 2);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_meatplacement"), 0);
        assert!(
            slot_of(engine, &client, meat.g2()).is_some(),
            "still in the hand"
        );
        let mut first = early;
        first.extend(run_ticks(engine, &mut client, 4));
        assert_eq!(
            varpbit_named(engine, &client, "tutorial3_meatplacement"),
            1,
            "the meat in the bowl"
        );
        // Tick by tick to the fade, for the dragon's way north: the shot and its tile.
        let mut texts: Vec<String> = rs_test::talk::settexts(&first)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        let mut packets = first;
        let mut trail: Vec<(i32, Option<(u16, u16)>)> = Vec::new();
        let mut vant: Vec<(u16, u16)> = Vec::new();
        for _ in 0..120 {
            let talk = converse(engine, &mut client, &[], 1);
            texts.extend(talk.texts);
            packets.extend(talk.packets);
            let now = shot(engine, &client);
            let tile = npc_tile(engine, "tutorial3_dragon_initial").map(|t| local(engine, t));
            trail.push((now, tile));
            if now == 101 {
                vant.extend(
                    npc_tile(engine, "tutorial3_knight_distracting").map(|t| local(engine, t)),
                );
            }
            if now == 106 {
                break;
            }
        }
        let (more_texts, more) = play_out(engine, &mut client, &[], 256);
        texts.extend(more_texts);
        packets.extend(more);
        // One walk north from the wall, (28, 19), to the nest's row, (29, 33): a step east on
        // shot 102's third tick, then up x 29 a tile a tick. 4KO2h2xPtdM has it about (29, 26)
        // facing north as shot 103 opens (@211.12) and about (29, 33), all but still, through
        // shot 104 (@215.45-216.35): ours is a tile short of each as the shot opens.
        let opens = |n: i32| trail.iter().position(|(now, _)| *now == n).unwrap();
        let way: Vec<(u16, u16)> = trail[opens(102)..opens(105)]
            .iter()
            .filter_map(|(_, tile)| *tile)
            .collect();
        assert!(
            way.windows(2).all(|w| w[1].1 - w[0].1 <= 1
                && (w[1].0 == 29 || w[1] == w[0])
                && w[1].1 >= w[0].1),
            "north up x 29, a tile a tick: {trail:?}"
        );
        assert_eq!(trail[opens(103)].1, Some((29, 25)), "{trail:?}");
        assert_eq!(trail[opens(104)].1, Some((29, 32)), "{trail:?}");
        assert_eq!(trail[opens(105)].1, Some((29, 33)), "{trail:?}");
        assert!(said(&texts, "It's smelled the meat! Hide!"), "{texts:?}");
        assert!(
            said(
                &texts,
                "Well done. Come out of hiding and I'll tell you what we're doing next."
            ),
            "{texts:?}"
        );
        assert!(sent_text(&packets, "Grub's up! Shoo!"));
        // Shot 101: Sir Vant is in the doorway as he shouts and a tile west of it, by its west
        // post, two ticks on (4KO2h2xPtdM @203.67 in the doorway, @204.37 beside the post).
        assert_eq!(vant.first(), Some(&(32, 16)), "{vant:?}");
        assert_eq!(vant.get(2), Some(&(31, 16)), "{vant:?}");
        assert_eq!(vant.last(), Some(&(31, 16)), "{vant:?}");
        // 2011's shots (4KO2h2xPtdM, cuts @202.67, 206.27, 211.04, 215.35, 216.45): clientscript
        // 2762's 101 to 105, the fade 106, then 107, by varc 1007.
        let mut sent_shots: Vec<i32> = server::varcs(&packets)
            .into_iter()
            .filter(|(v, _)| *v == SHOT)
            .map(|(_, n)| n)
            .collect();
        sent_shots.dedup();
        assert_eq!(sent_shots, vec![101, 102, 103, 104, 105, 106, 107, 0]);
        // No hint points at Sir Vant after it: 4KO2h2xPtdM has no ring at the player's feet
        // (@245.2-248.2) and no arrow over him (@247.2-251.2).
        assert!(
            hints(&packets).iter().all(|hint| hint.1 != 1),
            "{:?}",
            hints(&packets)
        );
        // Stage 2's cellar is built in 106's black: 2011's "Loading - please wait." @233.
        let at_shot = |n: i32| {
            packets
                .iter()
                .position(|p| server::varcs(std::slice::from_ref(p)).contains(&(SHOT, n)))
                .unwrap()
        };
        let (fade, last) = (at_shot(106), at_shot(107));
        assert!(
            packets[fade..last]
                .iter()
                .any(|(op, _)| *op == ServerProt::RebuildRegion as u16),
            "the cellar rebuilt in the fade"
        );
        // Shot 105: the dragon circles and lies down on its nest by seq 12254 alone
        // (4KO2h2xPtdM @227.25-230.8), not by turns and seq 14260.
        let nest = at_shot(105);
        assert!(
            npc_anim_sent(&packets[nest..fade], 12254),
            "seq 12254 in shot 105"
        );
        assert!(!npc_anim_sent(&packets, 14260), "seq 14260 is not played");
        // TASK COMPLETE! Put the Dragon to Sleep (varc 1425 = 3510, by VARC_LARGE
        // `p4_alt1 value, p2_alt3 varc`) comes as the cutscene closes, once s020 is continued:
        // 4KO2h2xPtdM has no banner over shot 107 @236-244.6 and its first frame @244.9, with
        // the camera back on the player.
        let banner = packets
            .iter()
            .position(|p| server::varcs(std::slice::from_ref(p)).contains(&(POPUP_TASK, 3510)))
            .expect("TASK COMPLETE! Put the Dragon to Sleep");
        assert!(
            banner > at_shot(0),
            "the banner after the cutscene closes, not over shot 107"
        );
        assert_eq!(
            release_fault(&packets, 3510),
            None,
            "the minimap and the banner with the camera's release (4KO2h2xPtdM @244.9)"
        );
        let clips = speech(&packets);
        for clip in [715, 850, 958] {
            assert!(clips.contains(&clip), "clip {clip} in {clips:?}");
        }
        assert_eq!(progress(engine, &client), 93, "Talk to Sir Vant Again");
        // The camera is given back once more after 899 is gone: a web client run left it on shot
        // 107's cutscene camera with the interface closed (4KO2h2xPtdM @244.9 has it back).
        let overlays = [
            com("toplevel:mainoverlay"),
            com("toplevel_fullscreen:mainoverlay"),
        ];
        let closed = packets
            .iter()
            .rposition(|p| {
                p.0 == ServerProt::IfClosesub as u16
                    && server::closes(std::slice::from_ref(p))
                        .iter()
                        .any(|c| overlays.contains(c))
            })
            .expect("899 closed");
        assert!(
            packets[closed..]
                .iter()
                .any(|(op, _)| *op == ServerProt::CamReset as u16),
            "the camera reset after 899 closed"
        );
        // The dragon eats it: from @227.9, the first frame the bowl shows again past the dragon,
        // it is the bowl with the bone that the cellar starts with.
        assert_eq!(
            varpbit_named(engine, &client, "tutorial3_meatplacement"),
            0,
            "the meat eaten, the bone bowl again"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_dragon_sleeping").map(|t| local(engine, t)),
            Some((18, 33)),
            "the dragon asleep on its nest"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_knight").map(|t| local(engine, t)),
            Some((25, 30)),
            "Sir Vant by the pillars, at ease (8848)"
        );
        // Facing west, as shot 107's walk from his bag leaves him (4KO2h2xPtdM @240-244).
        assert_eq!(
            npc_face(engine, "tutorial3_knight"),
            Some((
                CoordGrid::fine(origin.0 + 24, 1),
                CoordGrid::fine(origin.1 + 30, 1)
            )),
            "Sir Vant faces west by the pillars"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            None,
            "not as he stood in the doorway"
        );
        assert!(
            !is_open(engine, &client, CUTSCENES),
            "the camera is the player's again"
        );
        // The minimap black for the cutscene (4KO2h2xPtdM @203-244.81), and back after it.
        let toggles: Vec<u8> = packets
            .iter()
            .filter(|(op, _)| *op == ServerProt::MinimapToggle as u16)
            .map(|(_, b)| b[0])
            .collect();
        assert_eq!(toggles.first(), Some(&2), "{toggles:?}");
        assert_eq!(toggles.last(), Some(&0), "{toggles:?}");
        // In the hole, the recess in the wall south of the nest (4KO2h2xPtdM @245.4), from where
        // talking to Sir Vant walks on to the pillars.
        assert_eq!(cellar_tile(engine, &client), Some((20, 29)), "in the hole");
        talk_to(&mut client, npc_nid(engine, "tutorial3_knight"));
        let next = converse(engine, &mut client, &[], 60);
        assert!(
            next.said("We need to destroy these pillars to collapse the ceiling on the dragon."),
            "{:?}",
            next.texts
        );
        // His bag is by the pillars (4KO2h2xPtdM @284): the supplies without going back.
        let origin = player_origin(engine, &client);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_knights_bag"),
            origin.0 + 27,
            origin.1 + 29,
        );
        let bag = converse(engine, &mut client, &[], 60);
        assert!(
            bag.said("You search Sir Vant's bag and take a selection of supplies."),
            "{:?} stage {} locs {:?} at {:?} msgs {:?}",
            bag.texts,
            progress(engine, &client),
            loc_ids(engine, origin.0 + 27, origin.1 + 29),
            cellar_tile(engine, &client),
            HarnessClient::game_messages(&bag.packets)
        );
        assert_eq!(progress(engine, &client), 96, "the supplies");
        // He stays by the pillars (2011 @244-366): an npc a script moves walks back to where it
        // was added once its mode goes back to its default (in-client run ufrest15, Sir Vant back
        // in the doorway (32, 16) for the sabotage).
        run_ticks(engine, &mut client, 100);
        let (vx, vz) = npc_tile(engine, "tutorial3_knight")
            .map(|t| local(engine, t))
            .expect("Sir Vant");
        assert!(
            (i32::from(vx) - 25).abs() <= 5 && (i32::from(vz) - 30).abs() <= 5,
            "Sir Vant by the pillars, not ({vx}, {vz})"
        );
    });
}

/// Build plan stage 8: the supplies, the rags and fuses on both pillars, the tinderbox, and the
/// collapse to Roddeck (4KO2h2xPtdM @289-427).
#[test]
fn the_pillars_burn_and_the_roof_comes_down() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_pillars", 93);
        let origin = player_origin(engine, &client);
        let at = |x: u16, z: u16| (origin.0 + x, origin.1 + z);

        engine.harness_telejump(client.pid, origin.0 + 27, 0, origin.1 + 31);
        run_ticks(engine, &mut client, 3);
        talk_to(&mut client, npc_nid(engine, "tutorial3_knight"));
        let talk = converse(engine, &mut client, &[], 120);
        assert!(
            talk.said("We need to destroy these pillars to collapse the ceiling on the dragon.")
        );
        assert_eq!(progress(engine, &client), 95);

        // The bag by the pillars on (27, 29) (tutorial3_2's Bag of supplies); in stage 2's start room
        // a plain barrel stands where it was (35, 13).
        let bag_id = loc_id(engine, "tutorial3_knights_bag");
        let (sx, sz) = at(35, 13);
        assert!(
            !loc_ids(engine, sx, sz).contains(&bag_id),
            "no bag in the start room"
        );
        assert!(loc_ids(engine, sx, sz).contains(&loc_id(engine, "tutorial3_barrel")));
        engine.harness_telejump(client.pid, origin.0 + 27, 0, origin.1 + 31);
        run_ticks(engine, &mut client, 3);
        let (bx, bz) = at(27, 29);
        oploc1(&mut client, bag_id, bx, bz);
        let bag = converse(engine, &mut client, &[], 60);
        assert!(bag.said("You search Sir Vant's bag and take a selection of supplies."));
        assert_eq!(progress(engine, &client), 96);
        let names = [
            "tinderbox",
            "tutorial3_bigcloth",
            "tutorial3_fuse_1",
            "tutorial3_fuse_2",
            "tutorial3_oilcan",
        ];
        for name in names {
            assert!(
                slot_of(engine, &client, obj_id(engine, name).g2()).is_some(),
                "{name}"
            );
        }

        // Rip, soak both rags.
        let cloth = obj_id(engine, "tutorial3_bigcloth");
        let c = slot_of(engine, &client, cloth.g2()).unwrap();
        held1(&mut client, cloth.g2(), c);
        assert!(
            converse(engine, &mut client, &[], 30)
                .said("You rip the cloth and end up with two rags.")
        );
        let rag = obj_id(engine, "tutorial3_rag");
        let oil = obj_id(engine, "tutorial3_oilcan");
        for _ in 0..2 {
            let r = slot_of(engine, &client, rag.g2()).expect("a rag");
            let o = slot_of(engine, &client, oil.g2()).unwrap();
            use_on_item(&mut client, (oil.g2(), o), (rag.g2(), r));
            assert!(converse(engine, &mut client, &[], 30).said("You soak the rag in oil."));
        }
        assert_eq!(progress(engine, &client), 100);

        // Both pillars: the oily rag, then a fuse.
        engine.harness_telejump(client.pid, origin.0 + 25, 0, origin.1 + 35);
        run_ticks(engine, &mut client, 3);
        let oily = obj_id(engine, "tutorial3_rag_oily");
        let fuses = [
            obj_id(engine, "tutorial3_fuse_1"),
            obj_id(engine, "tutorial3_fuse_2"),
        ];
        for (i, (px, pz)) in [(24u16, 31u16), (24, 39)].iter().enumerate() {
            let (wx, wz) = at(*px, *pz);
            let pillar = if i == 0 {
                "tutorial3_pillar_wooden_left"
            } else {
                "tutorial3_pillar_wooden_right"
            };
            let r = slot_of(engine, &client, oily.g2()).unwrap();
            use_on_loc(&mut client, oily.g2(), r, loc_id(engine, pillar), wx, wz);
            assert!(
                converse(engine, &mut client, &[], 60)
                    .said("You wrap the oily rag around the pillar.")
            );
            let f = slot_of(engine, &client, fuses[i].g2()).unwrap();
            use_on_loc(
                &mut client,
                fuses[i].g2(),
                f,
                loc_id(engine, pillar),
                wx,
                wz,
            );
            assert!(
                converse(engine, &mut client, &[], 60).said("You attach the fuse to the pillar.")
            );
        }
        assert_eq!(varpbit_named(engine, &client, "tutorial3_leftpillar"), 2);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_rightpillar"), 2);
        assert_eq!(progress(engine, &client), 110);

        // The tinderbox to Sir Vant, then the far pillar.
        let tinderbox = obj_id(engine, "tinderbox");
        let t = slot_of(engine, &client, tinderbox.g2()).unwrap();
        use_on_npc(
            &mut client,
            tinderbox.g2(),
            t,
            npc_nid(engine, "tutorial3_knight"),
        );
        let given = converse(engine, &mut client, &[], 60);
        assert!(given.said("You offer Sir Vant a tinderbox."));
        assert_eq!(progress(engine, &client), 115);
        let t = slot_of(engine, &client, tinderbox.g2()).unwrap();
        let (wx, wz) = at(24, 39);
        use_on_loc(
            &mut client,
            tinderbox.g2(),
            t,
            loc_id(engine, "tutorial3_pillar_wooden_right"),
            wx,
            wz,
        );
        // s037, then the cutscene a tick at a time up to s038 (4KO2h2xPtdM 2011-04-30, frame by
        // frame): the black 6 ticks (@405.97-409.64), shot 203 9 ticks (@409.64-415.05) with
        // "Wow!" 5 ticks in (@412.4-412.6), the cupboard door a tick into shot 204 (@415.4-415.6),
        // Roddeck two ticks in (@416.3-416.5), s038 seven ticks in (@419.0-419.2).
        let lit = converse(engine, &mut client, &[], 30);
        assert!(lit.said("It's burning! Run!"), "{:?}", lit.texts);
        assert!(
            matches!(shot(engine, &client), 0 | 201),
            "s037 ends before the black"
        );
        let mut texts = lit.texts;
        let mut packets = lit.packets;
        let door_open = loc_id(engine, "tutorial3_wardrobe_door_open");
        let (dx, dz) = at(37, 30);
        // Each tick: the shot, whether "Wow!" went out, the door open, Roddeck there, s038.
        let mut ticks: Vec<CollapseTick> = Vec::new();
        let mut vant = vec![npc_trace(engine, "tutorial3_knight_waitingforbattle")];
        for _ in 0..80 {
            let sent = run_ticks(engine, &mut client, 1);
            let lines: Vec<String> = rs_test::talk::settexts(&sent)
                .into_iter()
                .map(|(_, t)| t)
                .collect();
            let s038 = said(&lines, "Ah, here you are, Roddeck.");
            let now = shot(engine, &client);
            ticks.push((
                now,
                sent_text(&sent, "Wow!"),
                loc_ids(engine, dx, dz).contains(&door_open),
                roddeck_tile(engine).is_some(),
                s038,
            ));
            vant.push(npc_trace(engine, "tutorial3_knight_waitingforbattle"));
            if now == 203 {
                assert_eq!(
                    cellar_tile(engine, &client),
                    Some((25, 34)),
                    "the player before the rubble"
                );
                assert_eq!(
                    npc_tile(engine, "tutorial3_knight_waitingforbattle").map(|t| local(engine, t)),
                    Some((27, 38)),
                    "Sir Vant north-east of the player: {vant:?}"
                );
                assert_eq!(varpbit_named(engine, &client, "tutorial3_leftpillar"), 5);
                assert_eq!(varpbit_named(engine, &client, "tutorial3_rightpillar"), 5);
            }
            texts.extend(lines);
            packets.extend(sent);
            if s038 {
                break;
            }
        }
        // The rock fall (4KO2h2xPtdM @404.87-405.97): seven MAP_ANIMs (zone prot 6: the tile in
        // its zone, the spotanim, a height, the wait in client cycles, a zero) in one tick's
        // UPDATE_ZONE_PARTIAL_ENCLOSEDs, 14 ticks into shot 201 and 2 before the black.
        let mut rocks: Vec<(usize, u8, u16, u16)> = Vec::new();
        for (i, (op, body)) in packets.iter().enumerate() {
            if *op != ServerProt::UpdateZonePartialEnclosed as u16 {
                continue;
            }
            // 742 widens the height to a short and adds a trailing short.
            #[cfg(before_742)]
            let (wait_at, zero_at) = (5, 7);
            #[cfg(since_742)]
            let (wait_at, zero_at) = (6, 8);
            for j in 0..body.len().saturating_sub(zero_at) {
                let anim = u16::from_be_bytes([body[j + 2], body[j + 3]]);
                if body[j] == ZoneProt::MapAnim as u8
                    && (anim == 2149 || anim == 2150)
                    && body[j + 4] == 0
                    && body[j + zero_at] == 0
                {
                    let wait = u16::from_be_bytes([body[j + wait_at], body[j + wait_at + 1]]);
                    rocks.push((tick_of(&packets, i, true), body[j + 1], anim, wait));
                }
            }
        }
        let mut fall: Vec<(u8, u16, u16)> = rocks.iter().map(|r| (r.1, r.2, r.3)).collect();
        fall.sort_by_key(|r| r.2);
        assert_eq!(
            fall,
            vec![
                (0x17, 2149, 0),
                (0x05, 2150, 2),
                (0x04, 2149, 10),
                (0x71, 2149, 14),
                (0x50, 2150, 22),
                (0x22, 2150, 33),
                (0x56, 2150, 44),
            ],
            "the rock fall: {rocks:?}"
        );
        let fell = rocks[0].0;
        assert!(rocks.iter().all(|r| r.0 == fell), "one tick: {rocks:?}");
        // 201 and 202 do not fit VARC_SMALL's signed byte: VARC_LARGE, `p4_alt1 value, p2_alt3 varc`.
        let shot_at = |n: i32| {
            let i = packets
                .iter()
                .position(|p| server::varcs(std::slice::from_ref(p)).contains(&(SHOT, n)))
                .unwrap_or_else(|| panic!("no shot {n}"));
            tick_of(&packets, i, false)
        };
        assert_eq!(shot_at(202) - shot_at(201), 16, "shot 201: {ticks:?}");
        assert_eq!(shot_at(202) - fell, 2, "the rocks before the black");
        let first = |what: &str, f: &dyn Fn(&CollapseTick) -> bool| {
            ticks
                .iter()
                .position(f)
                .unwrap_or_else(|| panic!("no {what}: {ticks:?}"))
        };
        let count = |n: i32| ticks.iter().filter(|t| t.0 == n).count();
        let s203 = first("shot 203", &|t| t.0 == 203);
        let s204 = first("shot 204", &|t| t.0 == 204);
        assert_eq!(count(202), 6, "the black: {ticks:?}");
        assert_eq!(count(203), 9, "shot 203: {ticks:?}");
        assert_eq!(first("Wow!", &|t| t.1) - s203, 5, "Wow!: {ticks:?}");
        assert_eq!(first("door", &|t| t.2) - s204, 1, "the door: {ticks:?}");
        assert_eq!(first("Roddeck", &|t| t.3) - s204, 2, "Roddeck: {ticks:?}");
        assert_eq!(first("s038", &|t| t.4) - s204, 7, "s038: {ticks:?}");
        let (more, rest) = play_out(engine, &mut client, &[], 300);
        texts.extend(more);
        packets.extend(rest);
        assert!(said(&texts, "Ah, here you are, Roddeck."), "{texts:?}");
        assert!(said(&texts, "Next time, get a puppy!"), "{texts:?}");
        // The release (4KO2h2xPtdM @427.16-429.06): the minimap and the kit-ask box on the tick
        // the camera is released, the Task panel a tick on, the banner only once the kit-ask
        // box has been continued.
        let zero = shot_zero_at(&packets).expect("varc 1007 back at 0");
        let at = |what: &str, i: Option<usize>| {
            i.unwrap_or_else(|| {
                panic!(
                    "no {what}: {texts:?} {}",
                    around(&packets, zero, packets.len())
                )
            })
        };
        let minimap = at(
            "minimap",
            packets
                .iter()
                .rposition(|(op, b)| *op == ServerProt::MinimapToggle as u16 && b[0] == 0),
        );
        let kit = at(
            "kit-ask",
            packets.iter().position(|(_, b)| {
                let t = b"could I have my squire's kit";
                b.windows(t.len()).any(|w| w == t)
            }),
        );
        let tab = at(
            "Task panel",
            packets
                .iter()
                .rposition(|p| switched_to_task(std::slice::from_ref(p))),
        );
        let banner = at("banner", popup_at(&packets, 3512));
        let released = tick_of(&packets, zero, false);
        let ctx = format!(
            "zero {zero} minimap {minimap} kit {kit} tab {tab} banner {banner}: {}",
            around(&packets, zero, tab.max(banner))
        );
        assert_eq!(
            tick_of(&packets, minimap, true),
            released,
            "the minimap: {ctx}"
        );
        assert_eq!(
            tick_of(&packets, kit, true),
            released,
            "the kit-ask box: {ctx}"
        );
        assert_eq!(
            tick_of(&packets, tab, true),
            released + 1,
            "the Task panel: {ctx}"
        );
        assert!(
            tick_of(&packets, banner, false) > released + 1,
            "the banner after the kit-ask box: {ctx}"
        );
        assert!(
            said(&texts, "could I have my squire's kit back, please?"),
            "{texts:?}"
        );
        assert_eq!(progress(engine, &client), 125, "Return the Squire's Gear");
        assert_eq!(
            npc_tile(engine, "tutorial3_dragon_sleeping"),
            None,
            "the dragon is under the rubble"
        );
        // Roddeck walks from his cupboard to the player's side (the minimap @428.5 and @431: his
        // dot a tile south and a tile east of the player's).
        assert_eq!(
            roddeck_tile(engine).map(|t| local(engine, t)),
            Some((26, 33)),
            "Roddeck beside the player"
        );
        assert_eq!(cellar_tile(engine, &client), Some((25, 34)));
        // And stays: a walked npc heads back to the tile it was added on once its mode is its
        // default again, here the cupboard.
        run_ticks(engine, &mut client, 100);
        assert_eq!(
            roddeck_tile(engine).map(|t| local(engine, t)),
            Some((26, 33)),
            "Roddeck stays beside the player"
        );
    });
}

/// Build plan stages 9-11: the kit back, Roddeck's choice, practice to Mining 2, the rocks, the
/// hole, the ladder, the quest's end and Explorer Jack (4KO2h2xPtdM @427-655).
// 742's way out (Roddeck's pickaxe, Explorer Jack's door) is not 2011's.
#[cfg(before_742)]
#[test]
fn the_way_out_to_lumbridge() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_exit", 120);
        let origin = player_origin(engine, &client);
        let at = |x: u16, z: u16| (origin.0 + x, origin.1 + z);

        engine.harness_telejump(client.pid, origin.0 + 29, 0, origin.1 + 31);
        run_ticks(engine, &mut client, 3);
        // Running in the cellar does not do On the Run (4KO2h2xPtdM runs @186-198, the Task @680).
        run_orb(&mut client);
        run_ticks(engine, &mut client, 1);
        walk_near(engine, &mut client);
        run_ticks(engine, &mut client, 3);
        assert_eq!(
            varpbit_named(engine, &client, "varplayerbit_8522"),
            0,
            "not in the tutorial"
        );
        run_orb(&mut client); // off again
        engine.harness_telejump(client.pid, origin.0 + 29, 0, origin.1 + 31);
        run_ticks(engine, &mut client, 3);
        // The kit, the tinderbox and the oil can in the pack, as the collapse leaves a player:
        // talking gets s042 only; each piece used on him is taken, the last with s043 (in-client
        // run 18 talked to him holding it and got no further).
        let names = [
            "bronze_platebody",
            "bronze_sq_shield",
            "bronze_sword",
            "tinderbox",
            "tutorial3_oilcan",
        ];
        for (slot, name) in names.iter().enumerate() {
            give(engine, &client, slot as u16, obj_id(engine, name).g2(), 1);
        }
        run_ticks(engine, &mut client, 1);
        let vant = npc_nid(engine, "tutorial3_knight_waitingforbattle");
        talk_to(&mut client, vant);
        let held = converse(engine, &mut client, &[], 60);
        assert!(held.said("Please hand over my squire's kit."));
        assert_eq!(progress(engine, &client), 120);
        let mut last = None;
        for (slot, name) in names.iter().enumerate() {
            use_on_npc(&mut client, obj_id(engine, name).g2(), slot as u16, vant);
            last = Some(converse(
                engine,
                &mut client,
                &["Okay, I'll get on with it."],
                160,
            ));
        }
        let kit = last.unwrap();
        assert!(
            kit.said("Right, I think that's everything."),
            "{:?}",
            kit.texts
        );
        assert_eq!(progress(engine, &client), 128, "Discover an Exit");

        talk_to(&mut client, npc_nid(engine, "roddeck_8867"));
        let choice = converse(engine, &mut client, &["I'll mine through the rocks."], 160);
        assert!(choice.said("Roddeck gives you a pickaxe."));
        assert_eq!(progress(engine, &client), 135);
        // The Task panel's overview: Discover an Exit, Breaking Through, four empty
        // (4KO2h2xPtdM @532).
        assert_eq!(varpbit(engine, &client, PINNED_TASK), 4091, "the overview");
        assert_eq!(varpbit(engine, &client, 8587), 3514);
        assert_eq!(varpbit(engine, &client, 8588), 3516);
        assert_eq!(varpbit(engine, &client, 8589), 4091);

        // The blockage at level 1.
        engine.harness_telejump(client.pid, origin.0 + 15, 0, origin.1 + 35);
        run_ticks(engine, &mut client, 3);
        let (rx, rz) = at(14, 35);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_mine_wall_start"),
            rx,
            rz,
        );
        assert!(
            converse(engine, &mut client, &[], 60)
                .said("You'll need a Mining level of 2 to clear the rocks.")
        );
        // Its continue: the practice rocks live (varpbit 6495 = 1) and the stats stone with its
        // arrow, with no word from Roddeck (4KO2h2xPtdM @549.0).
        assert_eq!(progress(engine, &client), 140);
        assert_eq!(varpbit(engine, &client, 6495), 1, "the practice rocks");
        assert_eq!(varpbit(engine, &client, FLASH_SIDE), 3, "the stats stone");
        assert_eq!(varpbit(engine, &client, 8589), 3518, "Skill in Mining");
        engine.harness_telejump(client.pid, origin.0 + 31, 0, origin.1 + 32);
        run_ticks(engine, &mut client, 3);
        talk_to(&mut client, npc_nid(engine, "roddeck_8867"));
        let spot = converse(engine, &mut client, &[], 200);
        assert!(spot.said("You can practice mining on the rocks that fell into my cellar"));
        assert_eq!(progress(engine, &client), 145);

        // Two practice rocks to level 2: the practice rock on (17, 38) (the map's (17, 14), the block
        // moved north by the collapse), live at varpbit 6495 = 1.
        engine.harness_telejump(client.pid, origin.0 + 17, 0, origin.1 + 37);
        run_ticks(engine, &mut client, 3);
        let (px, pz) = at(17, 38);
        let mut practice = Vec::new();
        for _ in 0..2 {
            oploc1(
                &mut client,
                loc_id(engine, "tutorial3_training_rock_1_multi"),
                px,
                pz,
            );
            practice.extend(converse(engine, &mut client, &[], 120).packets);
            practice.extend(run_ticks(engine, &mut client, 4));
        }
        assert_eq!(progress(engine, &client), 150, "Mining level 2");
        // The level's box, then Roddeck, the panel on Breaking Through's summary
        // (4KO2h2xPtdM @568-571.2).
        let boxes: Vec<String> = rs_test::talk::settexts(&practice)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        let level = boxes
            .iter()
            .position(|t| t.contains("You have reached level 2 Mining."));
        let roddeck = boxes
            .iter()
            .position(|t| t.contains("Congratulations, you've reached level 2."));
        assert!(level.is_some() && level < roddeck, "{boxes:?}");
        // 2011's forced breaks: the next sentence starts the box's next line.
        for line in [
            "Once more should suffice.",
            "Congratulations, you've reached level 2.",
        ] {
            assert!(boxes.iter().any(|t| t == line), "{line}: {boxes:?}");
        }
        // The swing's line is a box, and the first break-off's too.
        assert!(
            boxes
                .iter()
                .any(|t| t == "You swing your pick at the rock."),
            "{boxes:?}"
        );
        assert_eq!(varpbit(engine, &client, PINNED_TASK), 3516);
        // The Task System's How To Train and Level (425) once the boxes are closed, its line alone
        // (a first Task), and no Skill in Mining (3518) popup (4KO2h2xPtdM @569-577).
        let lines: Vec<String> = HarnessClient::game_messages(&practice)
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        assert!(
            lines.contains(&"You have completed the Task 'How To Train and Level'!".to_string()),
            "{lines:?}"
        );
        assert!(!lines.iter().any(|m| m.contains("in total")), "{lines:?}");
        assert_eq!(varpbit_named(engine, &client, "task_tut4_how_to_2"), 1);
        assert_eq!(
            engine
                .harness_player(client.pid)
                .unwrap()
                .varcs
                .get(POPUP_TASK)
                .as_int(),
            425,
            "TASK COMPLETE! How To Train and Level"
        );

        engine.harness_telejump(client.pid, origin.0 + 15, 0, origin.1 + 35);
        run_ticks(engine, &mut client, 3);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_mine_wall_start"),
            rx,
            rz,
        );
        let cleared = converse(engine, &mut client, &[], 120);
        assert!(cleared.said("You succeed in clearing the rocks from the hole."));
        assert_eq!(progress(engine, &client), 160);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_mine_wall_end"),
            rx,
            rz,
        );
        // The click: TASK COMPLETE! Breaking Through; through the hole Roddeck takes his
        // pickaxe back; TASK COMPLETE! Discover an Exit once that box is closed
        // (4KO2h2xPtdM @582.9-589.7).
        let pickaxe = obj_id(engine, "bronze_pickaxe");
        assert!(slot_of(engine, &client, pickaxe.g2()).is_some());
        let hole = run_ticks(engine, &mut client, 8);
        assert_eq!(progress(engine, &client), 170, "To Freedom!");
        assert!(slot_of(engine, &client, pickaxe.g2()).is_none());
        assert_eq!(varpbit(engine, &client, PINNED_TASK), 3519);
        assert!(
            rs_test::talk::settexts(&hole)
                .iter()
                .any(|(_, t)| t.contains("Roddeck retrieves his pickaxe from you."))
        );
        let popup = engine
            .harness_player(client.pid)
            .unwrap()
            .varcs
            .get(POPUP_TASK)
            .as_int();
        assert_eq!(popup, 3516, "TASK COMPLETE! Breaking Through");
        converse(engine, &mut client, &[], 20);
        run_ticks(engine, &mut client, 2);
        let popup = engine
            .harness_player(client.pid)
            .unwrap()
            .varcs
            .get(POPUP_TASK)
            .as_int();
        assert_eq!(popup, 3514, "TASK COMPLETE! Discover an Exit");

        // The hole both ways: out on the kitchen's side, back on the cellar's, out again, and
        // Roddeck's box only the first time.
        let side = |engine: &Engine, client: &HarnessClient| {
            let here = engine.harness_player(client.pid).unwrap().pathing.coord;
            (here.x(), here.z())
        };
        // The first time the move goes on into Explorer Jack's cellar (@588.5 the player stands
        // on (9, 36)).
        assert_eq!(side(engine, &client), at(9, 36));
        for x in [15, 13] {
            oploc1(
                &mut client,
                loc_id(engine, "tutorial3_mine_wall_end"),
                rx,
                rz,
            );
            let again = run_ticks(engine, &mut client, 12);
            assert_eq!(side(engine, &client), at(x, 35));
            assert!(
                !rs_test::talk::settexts(&again)
                    .iter()
                    .any(|(_, t)| t.contains("Roddeck retrieves"))
            );
        }

        // Sir Vant and Roddeck come through the hole after the player: Sir Vant to (10, 45) by
        // the ladder, Roddeck to (12, 40), as themselves again (4KO2h2xPtdM @585-597).
        let mut trail = Vec::new();
        for _ in 0..50 {
            run_ticks(engine, &mut client, 1);
            let vant = npc_tile(engine, "tutorial3_knight_waitingforbattle")
                .or_else(|| npc_tile(engine, "tutorial3_knight_walkoverrocks"));
            let roddeck = roddeck_tile(engine)
                .or_else(|| npc_tile(engine, "tutorial3_advisor_walkoverrocks"));
            trail.push((
                vant.map(|t| local(engine, t)),
                roddeck.map(|t| local(engine, t)),
            ));
        }
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            Some(at(10, 45)),
            "{trail:?}"
        );
        assert_eq!(roddeck_tile(engine), Some(at(12, 40)), "{trail:?}");
        // And there they stay: the talks before the hole left both in wander mode, which walks an
        // npc back to the tile it was added on.
        run_ticks(engine, &mut client, 40);
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            Some(at(10, 45))
        );
        assert_eq!(roddeck_tile(engine), Some(at(12, 40)));

        // The ladder up: s078 from Sir Vant, then Explorer Jack's house, the quest's end
        // (@597-603).
        engine.harness_telejump(client.pid, origin.0 + 6, 0, origin.1 + 44);
        run_ticks(engine, &mut client, 3);
        let (lx, lz) = at(6, 45);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_cellar_ladder_exit"),
            lx,
            lz,
        );
        let thanks = until_box(engine, &mut client, "Thank you again for your help", 10);
        assert!(speech(&thanks).contains(&704), "s078's clip");
        assert_eq!(progress(engine, &client), 170, "not up before the line");
        converse(engine, &mut client, &[], 1);
        let up = run_ticks(engine, &mut client, 8);
        assert_eq!(progress(engine, &client), 1000, "the quest complete");
        // The house is a large copy of Lumbridge: 2011's minimap shows the town all round it,
        // castle and streets, with no edge (4KO2h2xPtdM @606-655). Forty tiles out from the
        // player's (3207, 3240) is still copied Lumbridge.
        let here = engine.harness_player(client.pid).unwrap().pathing.coord;
        let far = CoordGrid::new(here.x() - 40, 0, here.z() + 40);
        assert_eq!(
            engine.regions.source(far).map(|c| (c.x(), c.z())),
            Some((3167, 3280)),
            "Lumbridge round the house"
        );
        let messages: Vec<String> = HarnessClient::game_messages(&up)
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        // Once, then Harmony's unlock (4KO2h2xPtdM @608.5; in-client run 19 printed it twice).
        let complete: Vec<usize> = (0..messages.len())
            .filter(|&i| messages[i] == "Congratulations! Quest complete!")
            .collect();
        assert_eq!(complete.len(), 1, "{messages:?}");
        let harmony = messages.iter().position(|m| m.contains("Harmony"));
        assert!(harmony.is_some_and(|h| h > complete[0]), "{messages:?}");
        // This quest's scroll reads "You gain:" over its rewards (@608.5), 277:9's own text being
        // "You are awarded:".
        assert!(
            rs_test::talk::settexts(&up)
                .iter()
                .any(|(_, t)| t == "You gain:"),
            "the scroll's You gain:"
        );
        let player = engine.harness_player(client.pid).unwrap();
        assert_eq!(player.stats.base_levels[14], 4, "Mining 4");

        // The scroll closed, the level-up queued behind it runs: 2011's one line for the two
        // levels and no level-up box (4KO2h2xPtdM @610-636, VwpdbjfigD4 @788-796). TASK COMPLETE!
        // To Freedom! (3519) pops only then, not over the scroll (@611).
        let pid = client.pid;
        let popup = |engine: &Engine| {
            engine
                .harness_player(pid)
                .unwrap()
                .varcs
                .get(POPUP_TASK)
                .as_int()
        };
        assert_ne!(popup(engine), 3519, "no To Freedom! over the scroll");
        engine.harness_close_modal(client.pid);
        let after = run_ticks(engine, &mut client, 3);
        let lines: Vec<String> = HarnessClient::game_messages(&after)
            .into_iter()
            .map(|(_, m)| m)
            .collect();
        assert!(
            lines
                .iter()
                .any(|m| m == "You've just advanced 2 Mining levels! You have reached level 4."),
            "{lines:?}"
        );
        assert!(!is_open(engine, &client, 740), "no level-up box");
        assert_eq!(popup(engine), 3519, "TASK COMPLETE! To Freedom!");
        // Pinned till Jack is talked to: Introducing...Explorer Jack (@607-640), then the Task
        // after it.
        assert_eq!(
            varpbit(engine, &client, PINNED_TASK),
            3520,
            "Introducing...Explorer Jack"
        );
        talk_to(&mut client, npc_nid(engine, "tutorial3_explorer_jack"));
        let jack = converse(engine, &mut client, &[], 60);
        assert!(
            jack.said("Good grief! Where did you three come from?"),
            "{:?}",
            jack.texts
        );
        assert!(jack.said("Look at the Rewards tab for a Task to learn more."));
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 3);
        // On the Run (363) on the first walk with run on after the tutorial (Qh_-AMJpVd0
        // 2011-05-10 @432.5, in this house).
        run_orb(&mut client);
        run_ticks(engine, &mut client, 1);
        walk_near(engine, &mut client);
        // The step, the soft timer seeing it, the queue completing the Task.
        let ran = run_ticks(engine, &mut client, 3);
        assert!(
            HarnessClient::game_messages(&ran)
                .iter()
                .any(|(_, m)| m == "You have completed the Task 'On the Run'!"),
            "{:?}",
            HarnessClient::game_messages(&ran)
        );
        assert_eq!(varpbit_named(engine, &client, "varplayerbit_8522"), 1);
        assert_eq!(
            varpbit(engine, &client, PINNED_TASK),
            3521,
            "The Journey Begins"
        );
    });
}

/// A player who left the game in Explorer Jack's house copy, back in one: the world tile of the
/// copy's (0, 0) less the real house's, as (dx, dz).
fn house_login(engine: &mut Engine, name: &str) -> (HarnessClient, (i32, i32)) {
    engine.harness_reset();
    let mut client = engine
        .harness_login_returning_at(name, 3207, 3240)
        .expect("login");
    run_ticks(engine, &mut client, 3);
    let here = engine.harness_player(client.pid).unwrap().pathing.coord;
    let source = engine.regions.source(here).expect("in a house copy");
    assert_eq!((source.x(), source.z()), (3207, 3240), "by the trapdoor");
    let offset = (
        i32::from(here.x()) - i32::from(source.x()),
        i32::from(here.z()) - i32::from(source.z()),
    );
    (client, offset)
}

/// Whether an npc of a type stands within `distance` tiles of the player.
#[cfg(before_742)]
fn npc_near(engine: &Engine, client: &HarnessClient, name: &str, distance: i32) -> bool {
    let id = engine.cache.npcs.get_by_debugname(name).unwrap().id;
    let me = engine.harness_player(client.pid).unwrap().pathing.coord;
    engine.npc_list.npcs.iter().flatten().any(|n| {
        let at = n.npc.pathing.coord;
        n.npc.uid.id() == id
            && (i32::from(at.x()) - i32::from(me.x())).abs() <= distance
            && (i32::from(at.z()) - i32::from(me.z())).abs() <= distance
    })
}

/// A click on the floor at world (x, z).
fn walk_to(client: &mut HarnessClient, x: u16, z: u16) {
    client.move_gameclick(x, z);
}

/// Explorer Jack's house after the quest (4KO2h2xPtdM 2011-04-30 @636-678, Qh_-AMJpVd0
/// 2011-05-10 @428-467): Sir Vant in the doorway until the talk, which any of the three starts;
/// he leaves and the door shuts; Open on it walks the player out of the copy under "As you
/// leave, Roddeck wanders off home.", into Lumbridge with The Journey Begins done.
// 742's way out (Roddeck's pickaxe, Explorer Jack's door) is not 2011's.
#[cfg(before_742)]
#[test]
fn explorer_jacks_house_and_the_door_out() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, (dx, dz)) = house_login(engine, "uf_house");
        let at = |x: u16, z: u16| ((i32::from(x) + dx) as u16, (i32::from(z) + dz) as u16);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 0);
        assert_eq!(varpbit(engine, &client, PINNED_TASK), 3520);
        assert!(
            is_open(engine, &client, 182),
            "the logout panel in its slot"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            Some(at(3204, 3244)),
            "Sir Vant in the doorway"
        );
        let door = loc_id(engine, "door_45476");
        let (door_x, door_z) = at(3204, 3245);
        assert!(
            !loc_ids(engine, door_x, door_z).contains(&door),
            "the door open"
        );

        // Roddeck before the talk: his one line of it.
        talk_to(&mut client, npc_nid(engine, "roddeck_8867"));
        let roddeck = converse(engine, &mut client, &[], 20);
        assert!(roddeck.said("At last, we're out!"), "{:?}", roddeck.texts);
        assert!(!roddeck.said("my mission is accomplished"));
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 0);

        // Sir Vant: the talk from his own line on.
        talk_to(
            &mut client,
            npc_nid(engine, "tutorial3_knight_waitingforbattle"),
        );
        let vant = converse(engine, &mut client, &[], 60);
        assert!(!vant.said("Good grief!"), "{:?}", vant.texts);
        assert!(!vant.said("At last, we're out!"), "{:?}", vant.texts);
        assert!(vant.said("Well, my mission is accomplished now"));
        assert!(vant.said("I'd better head back to Falador."));
        assert!(vant.said("Look at the Rewards tab for a Task to learn more."));
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 3);
        assert_eq!(varpbit(engine, &client, PINNED_TASK), 3521);
        run_ticks(engine, &mut client, 8);
        assert!(
            !npc_near(engine, &client, "tutorial3_knight_waitingforbattle", 30),
            "Sir Vant gone"
        );
        assert!(
            loc_ids(engine, door_x, door_z).contains(&door),
            "the door shut behind him: {:?}",
            loc_ids(engine, door_x, door_z)
        );
        // Jack has no more to say in here.
        talk_to(&mut client, npc_nid(engine, "tutorial3_explorer_jack"));
        let jack = converse(engine, &mut client, &[], 10);
        assert!(jack.texts.is_empty(), "{:?}", jack.texts);

        // Open: the box with no continue, the walk out, Lumbridge.
        oploc1(&mut client, door, door_x, door_z);
        let out = run_ticks(engine, &mut client, 14);
        assert!(
            rs_test::talk::settexts(&out)
                .iter()
                .any(|(_, t)| t.replace("<br>", " ") == "As you leave, Roddeck wanders off home."),
            "{:?}",
            rs_test::talk::settexts(&out)
        );
        let moved = out
            .iter()
            .position(|(op, _)| *op == ServerProt::CamMoveTo as u16)
            .expect("the camera outside the door");
        let reset = out
            .iter()
            .rposition(|(op, _)| *op == ServerProt::CamReset as u16)
            .expect("the camera given back");
        assert!(moved < reset);
        let here = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((here.x(), here.z()), (3204, 3247), "outside the real door");
        assert!(engine.regions.source(here).is_none(), "out of the copy");
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 5);
        assert!(popup_at(&out, 3521).is_some(), "The Journey Begins");
        assert_eq!(
            varpbit(engine, &client, PINNED_TASK),
            4091,
            "nothing pinned"
        );
        assert!(!is_open(engine, &client, 214) && !is_open(engine, &client, 215));
    });
}

/// Leaving before the talk: Explorer Jack calls the player back in (his line 3178; what 2011
/// did at the door then, no recording shows).
#[test]
fn explorer_jack_wants_a_word_first() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let (mut client, (dx, dz)) = house_login(engine, "uf_house_early");
        let at = |x: u16, z: u16| ((i32::from(x) + dx) as u16, (i32::from(z) + dz) as u16);
        let (x, z) = at(3204, 3246);
        walk_to(&mut client, x, z);
        let word = converse(engine, &mut client, &[], 30);
        assert_eq!(
            word.texts
                .iter()
                .filter(|t| t.as_str() == "before you go.")
                .count(),
            1,
            "{:?}",
            word.texts
        );
        run_ticks(engine, &mut client, 4);
        let here = engine.harness_player(client.pid).unwrap().pathing.coord;
        let source = engine.regions.source(here).expect("still in the copy");
        assert!(
            (3202..=3207).contains(&source.x()) && (3239..=3244).contains(&source.z()),
            "back inside: {source:?}"
        );
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 0);
    });
}

/// A finished player logging in anywhere else is past the house (varpbit 6494 was not saved
/// before), and the mid-tutorial state on varp 1261 is saved now: the tool the way out is
/// worked with (6495), the pillars (6496, 6497), the house's step (6494).
#[test]
fn the_tutorials_state_outlives_a_logout() {
    use rs_pack::cache::varp::VarPlayerScope;
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        engine.harness_reset();
        let mut client = engine
            .harness_login_returning("uf_long_done")
            .expect("login");
        run_ticks(engine, &mut client, 3);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_postquest"), 5);
        let here = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert!(engine.regions.source(here).is_none());
        assert!(
            is_open(engine, &client, 182),
            "the logout panel in its slot"
        );
        for name in [
            "tutorial3_postquest",
            "tutorial3_tool",
            "tutorial3_leftpillar",
            "tutorial3_rightpillar",
        ] {
            let bit = engine.cache.varpbits.get_by_debugname(name).unwrap().id;
            let base = engine.cache.varpbits.get_by_id(bit).unwrap().basevar;
            assert_eq!(
                engine
                    .cache
                    .varps
                    .get_by_id(TypeId::new(base))
                    .map(|v| v.scope),
                Some(VarPlayerScope::Perm),
                "{name} saved"
            );
        }
    });
}

/// Roddeck's cellar's bookcase and crate, and the tutorial's eat and drop boxes (4KO2h2xPtdM
/// @479.9-516, @574-576).
#[test]
fn the_books_the_cabbage_and_the_drop_hint() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_shelf", 135);
        let origin = player_origin(engine, &client);
        let diary = obj_id(engine, "tutorial3_diary");
        let manual = obj_id(engine, "tutorial3_book");
        let cabbage = obj_id(engine, "cabbage");

        engine.harness_telejump(client.pid, origin.0 + 48, 0, origin.1 + 36);
        run_ticks(engine, &mut client, 3);
        let shelf = loc_ids(engine, origin.0 + 49, origin.1 + 36);
        let bookcase = loc_id(engine, "bookcase_49101");
        assert!(
            shelf.contains(&bookcase),
            "the bookcase in the copy: {shelf:?}"
        );
        oploc1(&mut client, bookcase, origin.0 + 49, origin.1 + 36);
        let books = converse(engine, &mut client, &[], 60);
        assert!(
            books.said("You find a couple of books and take them."),
            "{:?} {:?} at {:?}",
            books.texts,
            HarnessClient::game_messages(&books.packets),
            engine.harness_player(client.pid).unwrap().pathing.coord
        );
        assert!(speech(&books.packets).contains(&1345));
        assert!(slot_of(engine, &client, diary.g2()).is_some(), "the diary");
        assert!(
            slot_of(engine, &client, manual.g2()).is_some(),
            "the manual"
        );

        // Read: spread one as 4KO2h2xPtdM @483-491 shows it, the narrator reading it (clip 691).
        let at_slot = slot_of(engine, &client, diary.g2()).unwrap();
        held1(&mut client, diary.g2(), at_slot);
        let read = run_ticks(engine, &mut client, 3);
        let shown: Vec<String> = rs_test::talk::settexts(&read)
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        for line in [
            "Roddeck's Diary",
            "Yet again it's raining.",
            "Saradomin rest his soul.",
        ] {
            assert!(shown.iter().any(|t| t == line), "{line} in {shown:?}");
        }
        assert!(speech(&read).contains(&691));
        engine.harness_close_modal(client.pid);
        run_ticks(engine, &mut client, 2);

        engine.harness_telejump(client.pid, origin.0 + 42, 0, origin.1 + 36);
        run_ticks(engine, &mut client, 3);
        let crate_loc = loc_id(engine, "tutorial3_cellar_crate_cabbage");
        oploc1(&mut client, crate_loc, origin.0 + 42, origin.1 + 35);
        let take = converse(engine, &mut client, &[], 60);
        assert!(
            take.said("It's full of cabbages. You take one."),
            "{:?}",
            take.texts
        );
        let slot = slot_of(engine, &client, cabbage.g2()).expect("a cabbage");
        oploc1(&mut client, crate_loc, origin.0 + 42, origin.1 + 35);
        let again = converse(engine, &mut client, &[], 60);
        assert!(again.said("It's full of cabbages. You've already got one."));

        held1(&mut client, cabbage.g2(), slot);
        let eat = converse(engine, &mut client, &[], 60);
        assert!(eat.said("You eat the cabbage."), "{:?}", eat.texts);
        assert!(slot_of(engine, &client, cabbage.g2()).is_none(), "eaten");

        // Drop (op 8 on the backpack): the hint, with the dropped book in the box.
        let slot = slot_of(engine, &client, manual.g2()).expect("the manual");
        client.if_button(8, i32::from(INVENTORY) << 16, slot, manual);
        let drop = converse(engine, &mut client, &[], 60);
        assert!(
            drop.said("When you drop items on the ground, they will eventually vanish."),
            "{:?}",
            drop.texts
        );
        assert!(speech(&drop.packets).contains(&1669));

        // The diary dropped and taken back: "You won't be needing that again." (the 2011 wiki's
        // Roddeck's diary), N9 (clip 1558); it stays where it lies.
        let slot = slot_of(engine, &client, diary.g2()).expect("the diary");
        client.if_button(8, i32::from(INVENTORY) << 16, slot, diary);
        converse(engine, &mut client, &[], 60);
        assert!(slot_of(engine, &client, diary.g2()).is_none(), "dropped");
        let here = engine.harness_player(client.pid).unwrap().pathing.coord;
        self::take(&mut client, diary.g2(), here.x(), here.z());
        let back = run_ticks(engine, &mut client, 3);
        assert!(
            HarnessClient::game_messages(&back)
                .iter()
                .any(|(_, m)| m == "You won't be needing that again."),
            "{:?}",
            HarnessClient::game_messages(&back)
        );
        assert!(speech(&back).contains(&1558));
        assert!(slot_of(engine, &client, diary.g2()).is_none(), "not taken");
    });
}

/// The tiles a player can walk to from `start` inside the cellar copy (64 x 64 from `origin`).
fn walkable_from(origin: (u16, u16), start: (u16, u16)) -> std::collections::HashSet<(u16, u16)> {
    use rsmod::rsmod::collision::collision_strategy::CollisionType;
    let mut seen = std::collections::HashSet::new();
    let mut todo = vec![(origin.0 + start.0, origin.1 + start.1)];
    while let Some((x, z)) = todo.pop() {
        if !seen.insert((x - origin.0, z - origin.1)) {
            continue;
        }
        for (dx, dz) in [(1i8, 0i8), (-1, 0), (0, 1), (0, -1)] {
            let (nx, nz) = (
                x.wrapping_add_signed(dx as i16),
                z.wrapping_add_signed(dz as i16),
            );
            if nx < origin.0 || nz < origin.1 || nx >= origin.0 + 64 || nz >= origin.1 + 64 {
                continue;
            }
            if rsmod::can_travel(0, x, z, dx, dz, 1, 0, CollisionType::Normal)
                && !seen.contains(&(nx - origin.0, nz - origin.1))
            {
                todo.push((nx, nz));
            }
        }
    }
    seen
}

/// After the collapse the way out is on foot: 4KO2h2xPtdM (2011-04-30) @526-542, from Roddeck to
/// the rocks in the damaged wall in ~8 s with no climb; then through the hole and up the ladder.
#[test]
fn the_way_out_is_walkable_from_roddeck() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let client = at_stage(engine, "uf_route", 120);
        let origin = player_origin(engine, &client);
        let seen = walkable_from(origin, (31, 32));
        let near = |x: u16, z: u16| {
            [(1i16, 0i16), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|&(dx, dz)| seen.contains(&((x as i16 + dx) as u16, (z as i16 + dz) as u16)))
        };
        let mut map = String::new();
        for z in (0..48u16).rev() {
            for x in 0..64u16 {
                map.push(if seen.contains(&(x, z)) { '.' } else { '#' });
            }
            map.push_str(&format!(" {z}\n"));
        }
        assert!(
            near(14, 35) || near(14, 38),
            "the rocks or roots from Roddeck:\n{map}"
        );
        // Where the collapse leaves the three of them (4KO2h2xPtdM @428.5-431).
        for tile in [(25, 34), (26, 33), (27, 38)] {
            assert!(seen.contains(&tile), "{tile:?} is floor:\n{map}");
        }
    });
}

fn set_varpbit(engine: &mut Engine, client: &HarnessClient, name: &str, value: u32) {
    let id = engine.cache.varpbits.get_by_debugname(name).unwrap().id;
    let bit = engine.cache.varpbits.get_by_id(id).unwrap();
    let (basevar, start) = (bit.basevar, u32::from(bit.start_bit));
    let width = u32::from(bit.end_bit - bit.start_bit) + 1;
    let mask = (((1u64 << width) - 1) as u32) << start;
    let player = engine.harness_player_mut(client.pid).unwrap();
    let old = player.vars.get(basevar).as_int() as u32;
    player.vars.set(
        basevar,
        VarValue::Int(((old & !mask) | (value << start)) as i32),
    );
}

/// Plays on, continuing every other chat box, until the one that says `needle` is open, and
/// leaves that one unanswered.
fn until_box(
    engine: &mut Engine,
    client: &mut HarnessClient,
    needle: &str,
    max: usize,
) -> Vec<(u16, Vec<u8>)> {
    let mut packets = Vec::new();
    for _ in 0..max {
        let talk = converse_until(engine, client, needle, 1);
        let found = talk.said(needle);
        packets.extend(talk.packets);
        if found {
            return packets;
        }
    }
    panic!("no chat box said {needle:?} in {max} ticks");
}

/// A login once through the hole finds Sir Vant and Roddeck where they followed to.
#[test]
fn through_the_hole_sir_vant_and_roddeck_wait_in_the_kitchen() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let client = at_stage(engine, "uf_follow_in", 170);
        let origin = player_origin(engine, &client);
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            Some((origin.0 + 10, origin.1 + 45))
        );
        assert_eq!(roddeck_tile(engine), Some((origin.0 + 12, origin.1 + 40)));
    });
}

/// The roots' way out, the hole on (14, 38): the player's move goes on to (9, 39), Roddeck has his
/// hatchet back, and Sir Vant and Roddeck come through that hole to the tiles the rocks' way
/// brings them to.
#[test]
fn the_roots_way_out_brings_them_through_too() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_roots", 150);
        set_varpbit(engine, &client, "tutorial3_tool", 2);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .staff_mod_level = StaffModLevel::Maintainer;
        cheat(&mut client, "~ufstage 160");
        run_ticks(engine, &mut client, 5);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .staff_mod_level = StaffModLevel::Normal;
        assert_eq!(progress(engine, &client), 160);
        #[cfg(since_742)]
        {
            assert_eq!(
                varpbit(engine, &client, PINNED_TASK),
                3515,
                "Cutting a Path"
            );
            assert_eq!(varpbit(engine, &client, 8594), 3515, "hint task");
        }
        let origin = player_origin(engine, &client);
        let at = |x: u16, z: u16| (origin.0 + x, origin.1 + z);
        let axe = obj_id(engine, "bronze_axe");
        give(engine, &client, 0, axe.g2(), 1);
        let (hx, hz) = at(14, 38);
        assert!(
            loc_ids(engine, hx, hz).contains(&loc_id(engine, "tutorial3_vine_wall_end")),
            "the roots' hole is open"
        );
        engine.harness_telejump(client.pid, origin.0 + 15, 0, origin.1 + 38);
        run_ticks(engine, &mut client, 3);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_vine_wall_end"),
            hx,
            hz,
        );
        // Where the two stand each tick from the click on, as world tiles.
        let mut hole = Vec::new();
        let mut trail = Vec::new();
        for _ in 0..80 {
            hole.extend(run_ticks(engine, &mut client, 1));
            let vant = npc_tile(engine, "tutorial3_knight_waitingforbattle")
                .or_else(|| npc_tile(engine, "tutorial3_knight_walkoverrocks"));
            let roddeck = roddeck_tile(engine)
                .or_else(|| npc_tile(engine, "tutorial3_advisor_walkoverrocks"));
            trail.push((vant, roddeck));
        }
        assert_eq!(progress(engine, &client), 170, "To Freedom!");
        assert!(slot_of(engine, &client, axe.g2()).is_none());
        assert!(
            rs_test::talk::settexts(&hole)
                .iter()
                .any(|(_, t)| t.contains("Roddeck retrieves his hatchet from you."))
        );
        let here = engine.harness_player(client.pid).unwrap().pathing.coord;
        assert_eq!((here.x(), here.z()), at(9, 39));
        assert!(
            !rsmod::is_flagged(here.x(), here.z(), 0, 0x100 | 0x200000),
            "the tile the move ends on is floor"
        );
        let through = [Some(at(14, 38)), Some(at(13, 38))];
        assert!(
            trail.iter().any(|(vant, _)| through.contains(vant)),
            "Sir Vant through the roots' hole: {trail:?}"
        );
        assert!(
            trail.iter().any(|(_, roddeck)| through.contains(roddeck)),
            "Roddeck through the roots' hole: {trail:?}"
        );
        let rocks = [Some(at(14, 35)), Some(at(13, 35))];
        assert!(
            !trail
                .iter()
                .any(|(vant, roddeck)| rocks.contains(vant) || rocks.contains(roddeck)),
            "neither by the rocks' way: {trail:?}"
        );
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            Some(at(10, 45)),
            "{trail:?}"
        );
        assert_eq!(roddeck_tile(engine), Some(at(12, 40)), "{trail:?}");
        run_ticks(engine, &mut client, 40);
        assert_eq!(
            npc_tile(engine, "tutorial3_knight_waitingforbattle"),
            Some(at(10, 45))
        );
        assert_eq!(roddeck_tile(engine), Some(at(12, 40)));
    });
}

/// A click on the floor shuts a chat box and drops the script waiting on it. What a line leads
/// to still happens: the plan's last line opens the quest list, and eating the drugged meat has
/// Sir Vant's s018 (first E4MP65bl3sI 2011-01-15 @312), with the meat kept.
#[test]
fn walking_off_the_plans_last_line_still_opens_the_quest_list() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_walk_plan", 45);
        talk_to(
            &mut client,
            npc_nid(engine, "tutorial3_knight_waitingforbattle"),
        );
        let plan = converse_until(
            engine,
            &mut client,
            "Once you've got the drugged meat you'll need to climb over the wall next to me.",
            300,
        );
        assert!(
            plan.said("Once you've got the drugged meat"),
            "{:?}",
            plan.texts
        );
        assert_eq!(progress(engine, &client), 50);
        assert_eq!(popup_at(&plan.packets, 3505), None, "not under the line");
        walk_near(engine, &mut client);
        let after = run_ticks(engine, &mut client, 4);
        assert!(
            popup_at(&after, 3505).is_some(),
            "TASK COMPLETE! once the box is gone"
        );
        // 742 opens the quest list from its Noticeboard's Quests page, not a tab.
        #[cfg(before_742)]
        {
            assert!(is_open(engine, &client, 190), "the quest list tab");
            assert_eq!(varpbit(engine, &client, FLASH_SIDE), 4);
        }

        let meat = obj_id(engine, "tutorial3_meat");
        give(engine, &client, 5, meat.g2(), 1);
        held1(&mut client, meat.g2(), 5);
        let eat = converse(engine, &mut client, &[], 30);
        assert!(
            eat.said("Are you mad? Don't eat that! It's raw, and it's covered in sleeping potion!"),
            "{:?}",
            eat.texts
        );
        assert_eq!(speech(&eat.packets), vec![930]);
        assert_eq!(
            slot_of(engine, &client, meat.g2()),
            Some(5),
            "the meat is kept"
        );
    });
}

/// The Task System panel's advice ("This bar shows you six Tasks you can do nearby...",
/// task_side:advice_layer 1056:171) closes. The client shows it (cs2 3973, each time varc 1428
/// arrives, while varc 1421 is 0), and it sat over the panel at "Check your Quest Journal" (step
/// 50) with its Close doing nothing (majula-bot on world1). Cache 786's Close (1056:174) has no
/// client script, only a transmitted op 1, so the server hides it; "Do not show this again"
/// (1056:173) is the client's (cs2 4011 flips varc 1421) and changes nothing on the server. With
/// the advice gone the quest tab still opens the journal. 742's panel has no such advice.
#[cfg(before_742)]
#[test]
fn the_task_panels_advice_closes() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        // Step 50 as play reaches it: Sir Vant's plan, its last line walked off.
        let mut client = at_stage(engine, "uf_advice", 45);
        talk_to(
            &mut client,
            npc_nid(engine, "tutorial3_knight_waitingforbattle"),
        );
        converse_until(
            engine,
            &mut client,
            "Once you've got the drugged meat you'll need to climb over the wall next to me.",
            300,
        );
        walk_near(engine, &mut client);
        run_ticks(engine, &mut client, 4);
        assert_eq!(progress(engine, &client), 50, "Check your Quest Journal");
        assert_eq!(
            varpbit(engine, &client, FLASH_SIDE),
            4,
            "the quest tab's arrow"
        );
        assert!(is_open(engine, &client, TASK_SIDE), "the Task System panel");
        let _ = engine.script_errors.take();
        let advice = com("task_side:advice_layer");
        let button = |client: &mut HarnessClient, name: &str, slot: i32| {
            client.if_button(1, com(name), slot as u16, TypeId::NULL);
        };

        button(&mut client, "task_side:advice_toggle", NONE);
        let toggled = run_ticks(engine, &mut client, 2);
        assert_eq!(
            server::hides(&toggled)
                .into_iter()
                .find(|(c, _)| *c == advice),
            None,
            "the tick alone leaves the advice up"
        );

        button(&mut client, "task_side:advice_close", NONE);
        let closed = run_ticks(engine, &mut client, 2);
        assert!(
            !sent_text(&closed, "No trigger"),
            "Close has a server trigger"
        );
        assert_eq!(
            server::hides(&closed)
                .into_iter()
                .rfind(|(c, _)| *c == advice),
            Some((advice, true)),
            "Close hides the advice"
        );
        let errors: Vec<String> = engine
            .script_errors
            .take()
            .into_iter()
            .map(|e| format!("{e:?}"))
            .collect();
        assert!(errors.is_empty(), "{errors:?}");

        // The tutorial's step: the quest tab at its arrow, then Unstable Foundations' row.
        button(&mut client, "toplevel:stone3", NONE);
        run_ticks(engine, &mut client, 2);
        assert_eq!(progress(engine, &client), 55, "the quest list opened");
        button(&mut client, "questlist_v4:quests", 147);
        run_ticks(engine, &mut client, 3);
        assert_eq!(progress(engine, &client), 60, "the journal opened");
    });
}

/// The level's box (s068) comes once: a click on the floor at it still brings Roddeck's word and
/// the Task tab on Breaking Through. And a wielded pickaxe goes back to Roddeck as one in the pack
/// does.
#[test]
fn walking_off_the_level_box_still_reaches_roddecks_word() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_walk_level", 135);
        #[cfg(since_742)]
        {
            assert_eq!(
                varpbit(engine, &client, PINNED_TASK),
                3514,
                "Discover an Exit"
            );
            assert_eq!(varpbit(engine, &client, 8594), 3514, "hint task");
        }
        let origin = player_origin(engine, &client);
        let pickaxe = obj_id(engine, "bronze_pickaxe");
        give(engine, &client, 0, pickaxe.g2(), 1);
        engine.harness_telejump(client.pid, origin.0 + 15, 0, origin.1 + 35);
        run_ticks(engine, &mut client, 3);
        let (rx, rz) = (origin.0 + 14, origin.1 + 35);
        let wall = loc_id(engine, "tutorial3_mine_wall_start");
        oploc1(&mut client, wall, rx, rz);
        assert!(
            converse(engine, &mut client, &[], 60)
                .said("You'll need a Mining level of 2 to clear the rocks.")
        );
        assert_eq!(progress(engine, &client), 140);

        engine.harness_telejump(client.pid, origin.0 + 17, 0, origin.1 + 37);
        run_ticks(engine, &mut client, 3);
        let rock = loc_id(engine, "tutorial3_training_rock_1_multi");
        let (px, pz) = (origin.0 + 17, origin.1 + 38);
        oploc1(&mut client, rock, px, pz);
        converse(engine, &mut client, &[], 120);
        run_ticks(engine, &mut client, 4);
        oploc1(&mut client, rock, px, pz);
        // Within a few ticks of the swing: its box, which has no continue, must not hold the level's up.
        until_box(engine, &mut client, "You have reached level 2 Mining.", 12);
        assert_eq!(progress(engine, &client), 140, "under the level's box");
        walk_near(engine, &mut client);
        let after = run_ticks(engine, &mut client, 4);
        assert_eq!(progress(engine, &client), 150, "the box gone by a walk");
        assert_eq!(varpbit(engine, &client, PINNED_TASK), 3516);
        #[cfg(since_742)]
        {
            assert_eq!(varpbit(engine, &client, 8594), 3516, "hint task");
            for bit in 8587..=8592 {
                assert_eq!(varpbit(engine, &client, bit), 0, "cosmetic unlock {bit}");
            }
        }
        assert!(
            rs_test::talk::settexts(&after)
                .iter()
                .any(|(_, t)| t.contains("Congratulations, you've reached level 2.")),
            "Roddeck's word"
        );
        converse(engine, &mut client, &[], 30);

        // The pickaxe in the hand.
        wear(&mut client, pickaxe.g2(), 0);
        run_ticks(engine, &mut client, 2);
        let worn_inv = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let pid = client.pid;
        let wielded = move |engine: &Engine| {
            let player = engine.harness_player(pid).unwrap();
            player
                .invs
                .get(&worn_inv)
                .is_some_and(|inv| (0..14u16).any(|s| inv.get(s).map(|o| o.obj) == Some(pickaxe)))
        };
        assert!(
            slot_of(engine, &client, pickaxe.g2()).is_none() && wielded(engine),
            "wielded"
        );
        engine.harness_telejump(client.pid, origin.0 + 15, 0, origin.1 + 35);
        run_ticks(engine, &mut client, 3);
        oploc1(&mut client, wall, rx, rz);
        assert!(
            converse(engine, &mut client, &[], 120)
                .said("You succeed in clearing the rocks from the hole.")
        );
        assert_eq!(progress(engine, &client), 160);
        oploc1(
            &mut client,
            loc_id(engine, "tutorial3_mine_wall_end"),
            rx,
            rz,
        );
        run_ticks(engine, &mut client, 8);
        assert_eq!(progress(engine, &client), 170);
        assert!(!wielded(engine), "Roddeck has his pickaxe");
        assert!(slot_of(engine, &client, pickaxe.g2()).is_none());
    });
}

/// The same for the cutscenes, whose chat boxes do not stop a click on the floor (interface 899
/// is a plain layer): each one's ending still runs. The dragon's s003 and the sleep's s020.
#[test]
fn walking_off_a_cutscenes_line_still_ends_the_cutscene() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_walk_dragon", 7);
        talk_to(
            &mut client,
            npc_nid(engine, "tutorial3_knight_waitingforbattle"),
        );
        until_box(engine, &mut client, "I need some help over here!", 300);
        assert_eq!(shot(engine, &client), 10);
        walk_near(engine, &mut client);
        let after = run_ticks(engine, &mut client, 4);
        assert_eq!(shot(engine, &client), 0, "the camera released");
        assert!(!is_open(engine, &client, CUTSCENES));
        assert_eq!(progress(engine, &client), 10);
        assert!(popup_at(&after, 3500).is_some());

        let mut client = at_stage(engine, "uf_walk_sleep", 80);
        let origin = player_origin(engine, &client);
        let meat = obj_id(engine, "tutorial3_meat");
        give(engine, &client, 0, meat.g2(), 1);
        engine.harness_telejump(client.pid, origin.0 + 17, 0, origin.1 + 37);
        run_ticks(engine, &mut client, 3);
        use_on_loc(
            &mut client,
            meat.g2(),
            0,
            loc_id(engine, "tutorial3_foodbowl_west"),
            origin.0 + 17,
            origin.1 + 35,
        );
        until_box(engine, &mut client, "Well done. Come out of hiding", 400);
        assert_eq!(progress(engine, &client), 93);
        assert_ne!(shot(engine, &client), 0);
        walk_near(engine, &mut client);
        let after = run_ticks(engine, &mut client, 4);
        assert_eq!(shot(engine, &client), 0, "the camera released");
        assert!(!is_open(engine, &client, CUTSCENES));
        assert!(popup_at(&after, 3510).is_some());
    });
}

/// Lit fuses and no collapse (a build where a click on the floor under "It's burning! Run!" lost
/// the rest): the cellar is built with the fuses unlit again. Then the fire with every line
/// walked away from: the roof still comes down, the cutscene still ends on Sir Vant's request
/// for the kit, and Sabotage! still completes.
#[test]
fn walking_off_its_burning_still_brings_the_roof_down() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let mut client = at_stage(engine, "uf_walk_fire", 115);
        set_varpbit(engine, &client, "tutorial3_leftpillar", 3);
        set_varpbit(engine, &client, "tutorial3_rightpillar", 3);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .staff_mod_level = StaffModLevel::Maintainer;
        cheat(&mut client, "~ufstage 115");
        run_ticks(engine, &mut client, 5);
        engine
            .harness_player_mut(client.pid)
            .unwrap()
            .staff_mod_level = StaffModLevel::Normal;
        assert_eq!(varpbit_named(engine, &client, "tutorial3_leftpillar"), 2);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_rightpillar"), 2);

        let origin = player_origin(engine, &client);
        let tinderbox = obj_id(engine, "tinderbox");
        give(engine, &client, 0, tinderbox.g2(), 1);
        engine.harness_telejump(client.pid, origin.0 + 25, 0, origin.1 + 35);
        run_ticks(engine, &mut client, 3);
        use_on_loc(
            &mut client,
            tinderbox.g2(),
            0,
            loc_id(engine, "tutorial3_pillar_wooden_right"),
            origin.0 + 24,
            origin.1 + 39,
        );
        until_box(engine, &mut client, "It's burning! Run!", 30);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_rightpillar"), 3);
        walk_near(engine, &mut client);
        until_box(engine, &mut client, "Ah, here you are, Roddeck.", 120);
        assert_eq!(progress(engine, &client), 125);
        assert_eq!(shot(engine, &client), 204);
        assert_eq!(varpbit_named(engine, &client, "tutorial3_rightpillar"), 5);
        walk_near(engine, &mut client);
        let mut ask = until_box(engine, &mut client, "squire's kit back", 8);
        assert_eq!(shot(engine, &client), 0, "the camera released");
        // The release's own tick is a delay, when a click on the floor does nothing.
        ask.extend(run_ticks(engine, &mut client, 2));
        assert_eq!(popup_at(&ask, 3512), None, "not under Sir Vant's request");
        walk_near(engine, &mut client);
        let after = run_ticks(engine, &mut client, 4);
        assert!(!is_open(engine, &client, CUTSCENES));
        assert!(popup_at(&after, 3512).is_some(), "TASK COMPLETE! Sabotage!");
    });
}

/// A logout and login mid-tutorial, through the save a logout sends: the player is back in a
/// cellar built for their step, on the tile they left from, with what they carried and wore. No
/// 2011 source says where 2011 put such a player; 289's tutorial resumes them where they stood
/// (its island is static map), so this does too. A fresh cellar on the start tile left a player
/// who logged out over the low wall (80) on its far side, where the wall no longer takes them
/// over (uf_low_wall) and the food bowl is out of reach.
///
/// 647 only: the resume tile is kept by content/647's `[logout]` (uf_logout_tile); content/742
/// has no such varp.
#[cfg(before_742)]
#[test]
fn a_relog_mid_tutorial_resumes_on_the_tile_with_the_kit() {
    runner::on_loaded_world(crate::MEMBERS, |engine| {
        let inv_id = engine.cache.invs.get_by_debugname("inv").unwrap().id;
        let worn_id = engine.cache.invs.get_by_debugname("worn").unwrap().id;
        let platebody = obj_id(engine, "bronze_platebody");
        let meat = obj_id(engine, "tutorial3_meat");
        let sword = obj_id(engine, "bronze_sword");
        let mut wrong = Vec::new();
        // (step, a tile the step has the player on, what they carry)
        for (stage, tile, held) in [
            (7, (32, 13), sword),
            (35, (31, 13), sword),
            (80, (17, 37), meat),
            (98, (27, 31), sword),
            (135, (48, 36), sword),
        ] {
            let name = format!("uf_relog_{stage}");
            let client = at_stage(engine, &name, stage);
            let origin = player_origin(engine, &client);
            give(engine, &client, 0, held.g2(), 1);
            engine
                .harness_player_mut(client.pid)
                .unwrap()
                .invs
                .get_mut(&worn_id)
                .unwrap()
                .set(4, platebody, 1);
            engine.harness_telejump(client.pid, origin.0 + tile.0, 0, origin.1 + tile.1);
            let mut client = client;
            run_ticks(engine, &mut client, 3);
            assert_eq!(
                cellar_tile(engine, &client),
                Some(tile),
                "step {stage}: moved"
            );

            let mut client = engine.harness_relog(client.pid, &name).expect("relog");
            run_ticks(engine, &mut client, 5);
            let player = engine.harness_player(client.pid).unwrap();
            let carried = player
                .invs
                .get(&inv_id)
                .and_then(|i| i.get(0))
                .map(|o| o.obj);
            let worn = player
                .invs
                .get(&worn_id)
                .and_then(|i| i.get(4))
                .map(|o| o.obj);
            // The step, the tile left from, the backpack and the worn kit.
            let back = (
                progress(engine, &client),
                cellar_tile(engine, &client),
                carried,
                worn,
            );
            if back != (stage, Some(tile), Some(held), Some(platebody)) {
                wrong.push(format!("step {stage}: back as {back:?}"));
            }
            // Logged out again at once: the tile is the one the login put them on.
            let mut client = engine.harness_relog(client.pid, &name).expect("relog");
            run_ticks(engine, &mut client, 5);
            let again = cellar_tile(engine, &client);
            if again != Some(tile) {
                wrong.push(format!("step {stage}: again on {again:?}"));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    });
}
