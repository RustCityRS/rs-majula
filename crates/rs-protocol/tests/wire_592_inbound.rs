#![cfg(rev = "592")]

use rs_io::Packet;
use rs_protocol::network::game::client::{ClientProtEncode, ClientProtMessage};
use rs_protocol::network::game::client_prot::{ClientProt, IfButtonD, MessagePublic, OpLoc3};
use rs_protocol::network::game::client_prot_frame::ClientProtFrame;
use rs_ver::TypeId;

const FRAMES: [i8; 82] = [
    -1, 2, -1, -1, -1, 5, 8, 7, 8, -1, 7, 7, 4, 3, 7, -1, 15, 0, 6, 2, 8, -1, 4, 3, -1, 4, 7, -1,
    8, 7, 3, 3, -1, 11, 11, 3, 3, 15, 8, 7, 3, 3, -1, 2, -1, 3, 8, 3, 1, 6, -1, 4, -1, -1, 12, 16,
    -1, 4, 6, 18, 3, 2, 8, -1, 8, 3, 8, 7, 3, 0, 8, 2, -1, 2, 0, 16, 3, 7, -1, -1, 7, 4,
];

#[test]
fn client_prot_frames_match_the_592_writers() {
    assert_eq!(ClientProt::ALL.len(), FRAMES.len());
    for (op, size) in FRAMES.into_iter().enumerate() {
        let prot = ClientProt::try_from(op as u8).unwrap();
        match prot.info().frame {
            ClientProtFrame::Fixed(len) => assert_eq!(len as i8, size, "{prot:?}"),
            ClientProtFrame::VarByte { .. } => assert_eq!(size, -1, "{prot:?}"),
            ClientProtFrame::VarShort { .. } => panic!("{prot:?}"),
        }
    }
}

#[test]
fn oploc3_writes_ctrl_between_x_and_z() {
    let mut buf = Packet::new(7);
    OpLoc3 {
        x: 0x0C96,
        z: 0x0C92,
        loc: TypeId::new(0x1A2B),
        ctrl: true,
    }
    .encode(&mut buf);
    assert_eq!(
        &buf.data[..buf.pos],
        &[0x96, 0x0C, 1, 0x0C, 0x92, 0xAB, 0x1A]
    );
}

/// Lazarus class_99.method_1653 sends the target obj before the source obj.
#[test]
fn if_buttond_keeps_the_drag_endpoints_together() {
    let bytes = [
        1, 2, 3, 4, 0x8B, 0, 7, 8, 5, 6, 0x9C, 0, 0x95, 9, 0x1E, 0x0F,
    ];
    let m = IfButtonD::decode(&mut Packet::from(bytes.to_vec()), bytes.len());
    assert_eq!(
        (m.com, m.slot, m.obj),
        (0x01020304, 11, TypeId::new(0x0F1E))
    );
    assert_eq!(
        (m.com2, m.slot2, m.obj2),
        (0x05060708, 28, TypeId::new(0x0995))
    );
}

#[test]
fn message_public_has_a_channel_before_the_effects() {
    let bytes = [1, 4, 3, 0x81, 0x2C, 0x5A];
    assert!(!MessagePublic::validate(&bytes[..4]));
    assert!(MessagePublic::validate(&bytes));
    let m = MessagePublic::decode(&mut Packet::from(bytes.to_vec()), bytes.len());
    assert_eq!((m.mode, m.colour, m.effect, m.chars), (1, 4, 3, 300));
    assert_eq!(m.bytes, [0x5A]);
}
