#![cfg(rev = "592")]

use rs_io::Packet;
use rs_protocol::network::game::server::ServerProtMessage;
use rs_protocol::network::game::server::chat_filter_settings::ChatFilterSettings;
use rs_protocol::network::game::server::chat_filter_settings_privatechat::ChatFilterSettingsPrivatechat;
use rs_protocol::network::game::server::friendlist_loaded::FriendlistLoaded;
use rs_protocol::network::game::server::if_opensub::IfOpensub;
use rs_protocol::network::game::server::if_opentop::IfOpentop;
use rs_protocol::network::game::server::if_setevents::IfSetEvents;
use rs_protocol::network::game::server::if_setgraphic::IfSetGraphic;
use rs_protocol::network::game::server::if_settext::IfSetText;
use rs_protocol::network::game::server::loc_add_change::LocAddChange;
use rs_protocol::network::game::server::message_game::MessageGame;
use rs_protocol::network::game::server::message_private::MessagePrivate;
use rs_protocol::network::game::server::obj_add::ObjAdd;
use rs_protocol::network::game::server::rebuild_normal::RebuildNormal;
use rs_protocol::network::game::server::rebuild_region::RebuildRegion;
use rs_protocol::network::game::server::run_client_script::{RunClientScript, ScriptParam};
use rs_protocol::network::game::server::update_friendlist::{FriendEntry, UpdateFriendlist};
use rs_protocol::network::game::server::update_inv_full::{InvItem, UpdateInvFull};
use rs_protocol::network::game::server::update_inv_partial::UpdateInvPartial;
use rs_protocol::network::game::server::update_stat::UpdateStat;
use rs_protocol::network::game::server::update_zone_full_follows::UpdateZoneFullFollows;
use rs_protocol::network::game::server::update_zone_partial_enclosed::UpdateZonePartialEnclosed;
use rs_protocol::network::game::server::update_zone_partial_follows::UpdateZonePartialFollows;
use rs_protocol::network::game::server::varc_small::VarcSmall;
use rs_protocol::network::game::server::varp_large::VarpLarge;
use rs_protocol::network::game::server::varp_small::VarpSmall;
use rs_protocol::network::game::zone_prot::ZoneProt;
use rs_util::Pid;
use rs_ver::{ComId, TypeId};

const SIZES: [i8; 110] = [
    28, -2, -2, -1, -1, 8, 11, 0, -2, 6, 12, -2, 5, -2, 3, 8, -1, 0, 1, 6, 12, 6, 9, 8, 6, -1, -1,
    -2, 3, 1, 3, 18, -2, 0, 16, -2, 12, 8, 1, 8, 3, 7, -1, 3, 6, 2, -1, 20, 3, 4, 3, 14, 8, -1, -2,
    2, 4, 15, -1, -2, -1, 5, 8, 4, 10, 2, 0, 10, 5, -1, 4, 6, 6, 12, -1, 14, 7, -2, 2, 6, 7, -2,
    12, 3, 2, 6, 8, -1, -1, 8, 12, -1, 2, 8, 0, -2, 2, -2, -1, 7, 6, -1, 5, 6, 6, -2, 10, -1, 8, 0,
];

fn encode<M: ServerProtMessage>(opcode: u8, msg: M) -> Vec<u8> {
    assert_eq!(M::PROT.id(), opcode);
    let size = SIZES[opcode as usize];
    let mut buf = Packet::new(msg.sizeof() + 32);
    msg.encode(&mut buf);
    assert_eq!(buf.pos, msg.sizeof(), "{:?} size", M::PROT);
    if size < 0 {
        assert_eq!(M::FRAME as i8, -size, "{:?} frame", M::PROT);
    } else {
        assert_eq!(M::FRAME as i8, 0);
        assert_eq!(buf.pos, size as usize, "{:?} size", M::PROT);
    }
    buf.data.truncate(buf.pos);
    buf.data
}

#[test]
fn login_rebuild_prepends_player_regions_and_skips_the_local_slot() {
    let mut player_regions = vec![0; 2048];
    player_regions[1] = 0x12345;
    player_regions[2] = 0x33333;
    let login = RebuildNormal {
        self_index: Pid::new(2),
        player_x: 3204,
        player_z: 3218,
        player_plane: 1,
        login: true,
        player_regions,
        xtea_keys: vec![[1, 2, 3, 4]],
    };
    let bytes = encode(13, login);
    assert_eq!(&bytes[..6], [0x4c, 0x84, 0x32, 0x49, 0x23, 0x45]);
    assert!(bytes[6..4608].iter().all(|&n| n == 0));
    assert_eq!(&bytes[4608..4614], [128, 1, 16, 18, 1, 129]);
    assert_eq!(
        &bytes[4614..],
        [0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0, 4]
    );
}

#[test]
fn region_rebuild_packs_templates_between_the_header_and_keys() {
    let mut templates = vec![None; 4 * 13 * 13];
    templates[0] = Some((1 << 24) | (400 << 14) | (402 << 3) | (1 << 1));
    let region = RebuildRegion {
        player_x: 3204,
        player_z: 3218,
        size: 0,
        map_type: 2,
        force: true,
        templates,
        xtea_keys: vec![[5, 6, 7, 8]],
    };
    let bytes = encode(59, region);
    assert_eq!(&bytes[..7], [2, 18, 1, 127, 1, 16, 128]);
    assert_eq!(&bytes[7..11], [0xac, 0x81, 0x92, 0x40]);
    assert!(bytes[11..95].iter().all(|&n| n == 0));
    assert_eq!(
        &bytes[95..],
        [0, 0, 0, 5, 0, 0, 0, 6, 0, 0, 0, 7, 0, 0, 0, 8]
    );
}

#[test]
fn interfaces_place_verify_ids_in_packet_order() {
    let verify = 0x0a0b;
    let com = 0x01020304;
    let interface = 0x1234;
    assert_eq!(
        encode(
            102,
            IfOpentop {
                interface,
                mode: 2,
                verify
            }
        ),
        [2, 11, 10, 52, 18]
    );
    assert_eq!(
        encode(
            22,
            IfOpensub {
                interface,
                com,
                walkable: 1,
                verify
            }
        ),
        [127, 10, 139, 1, 2, 3, 4, 52, 18]
    );
    assert_eq!(
        encode(
            75,
            IfSetEvents {
                com,
                slot1: 1,
                slot2: 27,
                settings: 0x05060708,
                verify
            }
        ),
        [129, 0, 6, 5, 8, 7, 10, 11, 1, 2, 3, 4, 27, 0]
    );
    let com = ComId::new(com);
    assert_eq!(
        encode(
            5,
            IfSetGraphic {
                com,
                graphic: TypeId::new(0x1234),
                verify
            }
        ),
        [10, 11, 2, 1, 4, 3, 18, 180]
    );
    assert_eq!(
        encode(
            1,
            IfSetText {
                com,
                text: "ok",
                verify
            }
        ),
        [b'o', b'k', 0, 10, 11, 2, 1, 4, 3]
    );
}

#[test]
fn client_scripts_reverse_parameters_after_the_type_string() {
    let script = RunClientScript {
        script_id: 0x01020304,
        params: vec![ScriptParam::Int(7), ScriptParam::Str("ok".into())],
        verify: 0x0a0b,
    };
    assert_eq!(
        encode(27, script),
        [10, 11, b'i', b's', 0, b'o', b'k', 0, 0, 0, 0, 7, 1, 2, 3, 4]
    );
}

#[test]
fn variables_and_stats_follow_the_client_byte_transforms() {
    assert!(VarcSmall::fits(-128));
    assert!(!VarcSmall::fits(128));
    assert_eq!(
        encode(
            12,
            VarcSmall {
                id: 0x1234,
                val: 255,
                verify: 0x0a0b
            }
        ),
        [139, 10, 18, 52, 129]
    );
    assert_eq!(
        encode(
            40,
            VarpSmall {
                id: 0x1234,
                val: 255
            }
        ),
        [18, 52, 1]
    );
    assert_eq!(
        encode(
            79,
            VarpLarge {
                id: 0x1234,
                val: 0x01020304
            }
        ),
        [3, 4, 1, 2, 52, 18]
    );
    assert_eq!(
        encode(
            9,
            UpdateStat {
                stat: 3,
                exp: 0x01020304,
                lvl: 70
            }
        ),
        [4, 3, 2, 1, 131, 58]
    );
}

#[test]
fn inventories_send_the_other_flag_and_distinct_extended_counts() {
    let inv_id = TypeId::new(0x1234);
    let item = InvItem {
        id: TypeId::new(0x0506),
        count: 0x01020304,
    };
    let full = UpdateInvFull {
        inv_id,
        other: true,
        capacity: 2,
        slots: vec![None, Some(item)],
    };
    assert_eq!(
        encode(11, full),
        [18, 52, 1, 0, 2, 128, 0, 0, 129, 4, 3, 2, 1, 5, 7]
    );
    let partial = UpdateInvPartial {
        inv_id,
        other: false,
        objs: &[(1, None), (128, Some((item.id, item.count as i32)))],
    };
    assert_eq!(
        encode(32, partial),
        [18, 52, 0, 1, 0, 0, 128, 128, 5, 7, 255, 1, 2, 3, 4]
    );
}

#[test]
fn zone_headers_include_the_plane_and_enclosed_events_use_zone_ids() {
    let (x, z, y) = (7, 4, 2);
    assert_eq!(
        encode(83, UpdateZoneFullFollows { x, z, y }),
        [254, 121, 252]
    );
    assert_eq!(
        encode(28, UpdateZonePartialFollows { x, z, y }),
        [121, 4, 254]
    );
    let mut bytes = vec![ZoneProt::ObjAdd as u8];
    bytes.extend(encode(
        68,
        ObjAdd {
            coord: 0x21,
            id: TypeId::new(0x1234),
            count: 0x0102,
        },
    ));
    bytes.push(ZoneProt::LocAddChange as u8);
    bytes.extend(encode(
        70,
        LocAddChange {
            coord: 0x21,
            shape_angle: 5,
            id: TypeId::new(0x0506),
        },
    ));
    assert_eq!(
        encode(
            8,
            UpdateZonePartialEnclosed {
                x,
                z,
                y,
                bytes: &bytes
            }
        ),
        [121, 4, 254, 10, 2, 1, 18, 180, 33, 12, 123, 5, 134, 161]
    );
}

#[test]
fn chat_modes_and_display_names_match_the_social_packets() {
    assert_eq!(
        encode(
            65,
            ChatFilterSettings {
                public: 1,
                trade: 2
            }
        ),
        [129, 254]
    );
    assert_eq!(
        encode(29, ChatFilterSettingsPrivatechat { private: 2 }),
        [2]
    );
    assert!(encode(17, FriendlistLoaded).is_empty());
    let list = UpdateFriendlist {
        friends: vec![FriendEntry {
            renamed: false,
            name: "A".into(),
            previous_name: String::new(),
            world: 3,
            rank: 4,
            world_name: "W".into(),
            platform: 1,
        }],
    };
    assert_eq!(encode(2, list), [0, 65, 0, 0, 0, 3, 4, 87, 0, 1]);
    let message = MessagePrivate {
        sender: "A".into(),
        display_name: Some("B".into()),
        msg_uid_hi: 0x0102,
        msg_uid_lo: 0x030405,
        tier: 1,
        message_data: vec![7, 8],
    };
    assert_eq!(
        encode(46, message),
        [1, 65, 0, 66, 0, 1, 2, 3, 4, 5, 1, 7, 8]
    );
    assert_eq!(
        encode(
            26,
            MessageGame {
                kind: 128,
                text: "ok"
            }
        ),
        [128, 128, 0, 0, 0, 0, 0, b'o', b'k', 0]
    );
}
