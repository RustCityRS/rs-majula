use super::{LobbySession, LobbyVm};
use crate::player::LobbyPlayer;
use rs_crypto::huffman::Huffman;
use rs_crypto::isaac::{Isaac, IsaacPair};
use rs_engine::{ClientHandle, ClientIO, EtherOutbound, create_io};
use rs_pack::cache::r#if::IfTypeProvider;
use rs_pack::cache::provider::{CacheType, TypeProvider};
use rs_pack::cache::script::ScriptProvider;
use rs_pack::cache::varc::VarClientTypeProvider;
use rs_pack::cache::varp::VarPlayerTypeRaw;
use rs_pack::cache::varpbit::VarpBitType;
use rs_pack::cache::wordenc::WordEncProvider;
use rs_pack::pack::pack_registry::PackFile;
use rs_pack::pack::packed_data::PackedData;
use rs_pack::startup::LobbyAssets;
use rs_pack::types::{IfEvents, ScriptVarType};
use rs_protocol::network::game::client_prot::ClientProt;
use rs_protocol::network::game::client_prot_frame::ClientProtFrame;
use rs_protocol::network::game::server::if_setcolour::IfSetColour;
use rs_protocol::network::game::server::url_open::UrlOpen;
use rs_ver::{ComId, TypeId};
use rs_vm::ScriptError;
use rs_vm::engine::ScriptVars;
use rs_vm::trigger::ServerTriggerType;
use runec::opcodes::{
    BRANCH_NOT_CONSTANT, CONSOLE, ERROR, IF_OPENOVERLAY, IF_SETCOLOUR, IF_SETEVENTS,
    IF_SETRESUMEBUTTONS, IF_SETTAB, P_LOGOUT, PUSH_CONSTANT_INT_PAIR, PUSH_VARC_INT, SET_INT_LOCAL,
};
use runec::project::{Options, Project, Target};
use runec::sources::{Scope, Visibility};
use runec::symbol::SymbolRegistry;
use runec::types::Type;
use runec::writer::encode_bundle;
use std::net::Ipv4Addr;
use std::sync::Arc;
use std::time::Instant;
use tokio::sync::mpsc::{Sender, unbounded_channel};

pub(crate) fn assets(source: &str) -> LobbyAssets {
    let mut symbols = SymbolRegistry::new();
    for (name, opcode, arity) in [
        ("if_openoverlay", IF_OPENOVERLAY, 1),
        ("if_setcolour", IF_SETCOLOUR, 2),
        ("if_setevents", IF_SETEVENTS, 8),
        ("if_setresumebuttons", IF_SETRESUMEBUTTONS, 5),
        ("if_settab", IF_SETTAB, 2),
    ] {
        symbols.register_command(
            name.into(),
            i32::from(opcode),
            vec![Type::Int; arity],
            vec![],
        );
    }
    let mut visibility = Visibility::default();
    for (name, ty, id, category) in [
        ("base", Type::Int, 0, "varp"),
        ("bits", Type::Int, 0, "varpbit"),
        ("snapshot", Type::Int, 0, "varc"),
        ("message", Type::String, 0, "varcstr"),
        ("copy", Type::String, 1, "varcstr"),
    ] {
        symbols.register_game_var(name.into(), ty, id, category.into());
        visibility.declare(category, name, Scope::Lobby);
    }
    symbols.set_visibility(visibility);
    let mut project = Project::new(Target::Lobby, symbols, Options::default());
    project.open("test.ls2", Scope::Lobby, 1, source.to_owned());
    let result = project.compile();
    assert!(
        !result.analysis.diagnostics.has_errors(),
        "{:?}",
        result.analysis.diagnostics
    );
    let mut files = Vec::new();
    for script in result.artifacts {
        let id = script.id as usize;
        if id >= files.len() {
            files.resize_with(id + 1, Vec::new);
        }
        files[id] = script.bytes;
    }
    let (dat, idx) = encode_bundle(&files);
    let mut bit = VarpBitType::new(TypeId::new(0));
    bit.start_bit = 1;
    bit.end_bit = 2;
    let mut varcs = PackedData::new(2);
    for var_type in [ScriptVarType::Int, ScriptVarType::Obj] {
        varcs.start_entry();
        varcs.p1(1);
        varcs.p1(var_type as u8);
        varcs.finish_entry();
    }
    LobbyAssets {
        archive_crcs: Default::default(),
        commands: PackFile::parse(include_str!(concat!(
            "../../../../content/",
            env!("REV"),
            "/pack/ls2_command.pack"
        ))),
        seq_count: 0,
        scripts: ScriptProvider::from_bytes(&dat, &idx),
        varps: TypeProvider::from_types(vec![VarPlayerTypeRaw::new(TypeId::new(0))], ()),
        varpbits: TypeProvider::from_types(vec![bit], ()),
        varcs: VarClientTypeProvider::from_indexed_bytes(&varcs, &PackedData::new(0)).unwrap(),
        interfaces: IfTypeProvider {
            names: Default::default(),
            types: Default::default(),
        },
        layout: Default::default(),
        toplevel: 0,
        huffman: huffman(),
        wordenc: WordEncProvider::empty(),
    }
}

/// The content's huffman table, from its `code_lengths` line.
fn huffman() -> Huffman {
    let text = include_str!(concat!(
        "../../../../content/",
        env!("REV"),
        "/binary/huffman.huffman"
    ));
    let lengths: Vec<u8> = text
        .lines()
        .find_map(|line| line.strip_prefix("code_lengths="))
        .unwrap()
        .split(',')
        .map(|n| n.trim().parse().unwrap())
        .collect();
    Huffman::new(&lengths)
}

pub(crate) fn connection() -> ClientIO {
    create_io(IsaacPair::new(&[0; 4], &[0; 4]))
}

fn lobby_player(handle: ClientHandle, user37: u64) -> LobbyPlayer {
    LobbyPlayer::new(
        handle,
        user37,
        Ipv4Addr::LOCALHOST.into(),
        1,
        TypeId::new(0),
    )
}

#[test]
fn null_interface_ids_close_overlays_and_clear_tabs() {
    let mut assets = assets(
        r#"[login,_]
        if_openoverlay(-1);
        if_settab(42, 0);
        if_settab(-1, 1);
        if_settab(65535, 2);
    "#,
    );
    assets.layout.overlay.insert(0, 7);
    let mut player = lobby_player(connection().handle, 1);
    player.subs.opened(7, 42, 1);
    let vm = LobbyVm::new(&assets);
    assert!(
        player
            .run_trigger(&assets, &vm, ServerTriggerType::Login, None)
            .unwrap()
    );
    assert!(!player.subs.open.contains_key(&7));
    assert_eq!(player.tabs[&0], TypeId::new(42));
    assert_eq!(player.tabs[&1], TypeId::NULL);
    assert_eq!(player.tabs[&2], TypeId::NULL);
}

#[test]
fn lobby_variables_and_signed_event_slots_survive_shared_dispatch() {
    let assets = assets(
        r#"[login,_]
        %base = 16;
        %bits = 3;
        %snapshot = %base;
        %bits = 8;
        %message = "ready";
        %copy = %message;
        if_setevents(17, -1, 0, 3, 4, 2, 1, 0);
    "#,
    );
    let mut player = lobby_player(connection().handle, 1);
    assert!(
        player
            .run_trigger(
                &assets,
                &LobbyVm::new(&assets),
                ServerTriggerType::Login,
                None
            )
            .unwrap()
    );
    assert_eq!(player.varcs[&TypeId::new(0)], 22);
    assert_eq!(player.varps[&TypeId::new(0)].as_int(), 16);
    assert_eq!(player.strings[&TypeId::new(1)], "ready");
    let settings = IfEvents::new(3, 4, 2, true, false);
    assert_eq!(player.subs.events[&(17, u16::MAX)], settings.0);
    assert_eq!(player.subs.events[&(17, 0)], settings.0);
    assert_eq!(player.subs.events.len(), 2);
}

#[test]
fn unset_varcs_read_their_types_default() {
    let assets = assets("[login,_]");
    let mut player = lobby_player(connection().handle, 1);
    let session = LobbySession {
        player: &mut player,
        assets: &assets,
    };
    assert_eq!(session.varc(TypeId::new(0)), 0);
    assert_eq!(session.varc(TypeId::new(1)), -1);
    assert_eq!(session.varc(TypeId::new(2)), 0);
}

#[test]
fn compiled_login_calls_lobby_proc_and_sends_rgb15() {
    let assets = assets(
        "[login,_]\n~paint(65553);\n\
         [proc,paint](int $com)\n\
         def_int $colour = 16711680;\n\
         if ($com = 65553) { if_setcolour($com, $colour); }\n\
         if_setresumebuttons(65553, 2, 3, 4, 5);",
    );
    let paint = assets.scripts.get_by_name("[proc,paint]").unwrap();
    for opcode in [SET_INT_LOCAL, BRANCH_NOT_CONSTANT, PUSH_CONSTANT_INT_PAIR] {
        assert!(paint.opcodes.contains(&opcode), "{opcode}");
    }
    let vm = LobbyVm::new(&assets);
    let mut conn = connection();
    let mut player = lobby_player(conn.handle, 1);
    assert!(
        player
            .run_trigger(&assets, &vm, ServerTriggerType::Login, None)
            .unwrap()
    );
    assert_eq!(player.resume_buttons, [65553, 2, 3, 4, 5].map(ComId::new));
    player.handle.flush();

    let mut expected = connection();
    expected.handle.write(IfSetColour {
        com: ComId::new(65553),
        colour: 0x7c00,
    });
    expected.handle.flush();
    assert_eq!(
        conn.bytes_rx.try_recv().unwrap(),
        expected.bytes_rx.try_recv().unwrap()
    );
    assert!(
        !player
            .run_trigger(&assets, &vm, ServerTriggerType::Logout, None)
            .unwrap()
    );
}

#[test]
fn lobby_rejects_world_opcodes_and_secondary_player_variables() {
    let mut assets = assets("[login,_]");
    let id = assets
        .scripts
        .get_by_lookup(ServerTriggerType::Login as i32)
        .unwrap()
        .id as usize;
    let vm = LobbyVm::new(&assets);
    let mut player = lobby_player(connection().handle, 1);
    assert!(vm.ops.contains(CONSOLE));
    assert!(vm.ops.contains(IF_SETRESUMEBUTTONS));
    for (opcode, operand) in [(P_LOGOUT, 0), (ERROR, 0), (PUSH_VARC_INT, 1 << 16)] {
        let script = Arc::get_mut(assets.scripts.scripts[id].as_mut().unwrap()).unwrap();
        script.opcodes[0] = opcode;
        script.int_operands[0] = operand;
        let err = player
            .run_trigger(&assets, &vm, ServerTriggerType::Login, None)
            .unwrap_err();
        match opcode {
            P_LOGOUT | ERROR => {
                assert!(matches!(err, ScriptError::UnknownOpcode(id) if id == opcode))
            }
            _ => assert!(matches!(err, ScriptError::NoSubject)),
        }
    }
}

/// Frames as the client sends them: the opcode masked with ISAAC, then a
/// length byte or two for a variable frame.
fn send(inbox: &Sender<(Instant, Vec<u8>)>, isaac: &mut Isaac, prot: ClientProt, payload: &[u8]) {
    let mut frame = vec![(prot as u8).wrapping_add(isaac.take_next_value() as u8)];
    match prot.info().frame {
        ClientProtFrame::Fixed(_) => {}
        ClientProtFrame::VarByte { .. } => frame.push(payload.len() as u8),
        ClientProtFrame::VarShort { .. } => {
            frame.extend_from_slice(&(payload.len() as u16).to_be_bytes())
        }
    }
    frame.extend_from_slice(payload);
    inbox.try_send((Instant::now(), frame)).unwrap();
}

/// The lobby takes friend, ignore, filter and private message requests to
/// ether by the name as the client compares names, keeps the filters to save,
/// and has no public chat: typed chat outside a channel goes nowhere.
#[test]
fn lobby_social_requests_go_to_ether() {
    let assets = assets("[login,_]");
    let vm = LobbyVm::new(&assets);
    let ClientIO {
        handle,
        packet_tx: conn,
        bytes_rx: _sent,
        disconnect_tx: _open,
        ..
    } = connection();
    let mut isaac = Isaac::new(&[0; 4]);
    let mut player = lobby_player(handle, 42);
    player.display = "Bob".to_string();
    let named = |name: &str, extra: &[u8]| {
        let mut bytes = name.as_bytes().to_vec();
        bytes.push(0);
        bytes.extend_from_slice(extra);
        bytes
    };
    let mut text = vec![0u8; 16];
    let len = assets.huffman.encode(b"hello", &mut text);
    send(
        &conn,
        &mut isaac,
        ClientProt::FriendListAdd,
        &named(" Mod Ash", &[]),
    );
    send(
        &conn,
        &mut isaac,
        ClientProt::IgnoreListAdd,
        &named("Spam", &[1]),
    );
    send(
        &conn,
        &mut isaac,
        ClientProt::SetChatfiltersettings,
        &[1, 1, 2],
    );
    send(&conn, &mut isaac, ClientProt::ChatSetMode, &[0]);
    let mut chat = vec![0, 0, 5];
    chat.extend_from_slice(&text[..len]);
    send(&conn, &mut isaac, ClientProt::MessagePublic, &chat);
    let mut unnamed = named("__", &[5]);
    unnamed.extend_from_slice(&text[..len]);
    send(&conn, &mut isaac, ClientProt::MessagePrivate, &unnamed);
    let mut pm = named("Mod Ash", &[5]);
    pm.extend_from_slice(&text[..len]);
    send(&conn, &mut isaac, ClientProt::MessagePrivate, &pm);

    let (tx, mut rx) = unbounded_channel();
    let worlds = rs_engine::world_list(Vec::new());
    assert!(
        player
            .tick(Instant::now(), &assets, &vm, &worlds, &tx, None)
            .is_none()
    );
    let sent: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok()).collect();
    assert!(
        matches!(&sent[..], [
            EtherOutbound::FriendAddName { owner37: 42, name: friend },
            EtherOutbound::IgnoreAddName { owner37: 42, name: ignore, temporary: true },
            EtherOutbound::ChatModeUpdate { user37: 42, private_mode: 1 },
            EtherOutbound::PmSend { sender37: 42, kind: 0, name: target, .. },
        ] if friend == "mod_ash" && ignore == "spam" && target == "mod_ash"),
        "{sent:?}"
    );
    assert_eq!(player.chat_filters, [1, 1, 2]);
}

/// A `UrlRequest` as the client's `openurl` sends it: module, page (and at
/// 742 an empty third string), then 1 for a signed-in page.
fn link(module: &str, page: &str, secure: bool) -> Vec<u8> {
    let mut bytes = Vec::new();
    for text in [module, page] {
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(rs_ver::STRING_TERMINATOR);
    }
    #[cfg(since_742)]
    bytes.push(rs_ver::STRING_TERMINATOR);
    bytes.push(secure.into());
    bytes
}

/// What the lobby sends back for `links` sent a tick apart, with links
/// opening on `origin`.
fn links_opened(origin: Option<&str>, links: &[Vec<Vec<u8>>]) -> Vec<u8> {
    let assets = assets("[login,_]");
    let vm = LobbyVm::new(&assets);
    let ClientIO {
        handle,
        packet_tx: conn,
        mut bytes_rx,
        disconnect_tx: _open,
        ..
    } = connection();
    let mut isaac = Isaac::new(&[0; 4]);
    let mut player = lobby_player(handle, 42);
    let (tx, _rx) = unbounded_channel();
    let worlds = rs_engine::world_list(Vec::new());
    for tick in links {
        for request in tick {
            send(&conn, &mut isaac, ClientProt::UrlRequest, request);
        }
        assert!(
            player
                .tick(Instant::now(), &assets, &vm, &worlds, &tx, origin)
                .is_none()
        );
    }
    std::iter::from_fn(|| bytes_rx.try_recv().ok())
        .flatten()
        .collect()
}

/// The URL_OPENs a world would send for `urls`, in order.
fn url_opens(urls: &[&str]) -> Vec<u8> {
    let mut expected = connection();
    for url in urls {
        expected.handle.write(UrlOpen { url });
        expected.handle.flush();
    }
    std::iter::from_fn(|| expected.bytes_rx.try_recv().ok())
        .flatten()
        .collect()
}

/// The 647 lobby's email links (proc clientscript_2999: set_address.ws for an
/// unregistered address, enter_code.ws while one waits for its code,
/// change_settings.ws once registered) open those pages on the website, one
/// link a tick as on a world. A link no lobby screen offers, a second link
/// in a tick, or any link without `--site-origin` opens nothing.
#[cfg(before_742)]
#[test]
fn lobby_email_links_open_the_email_register_pages() {
    let origin = "https://runescape.example";
    let pages = ["set_address.ws", "enter_code.ws", "change_settings.ws"];
    let ticks: Vec<_> = pages
        .iter()
        .map(|page| vec![link("email-register", page, true)])
        .collect();
    assert_eq!(
        links_opened(Some(origin), &ticks),
        url_opens(&[
            "https://runescape.example/m=email-register/set_address.ws",
            "https://runescape.example/m=email-register/enter_code.ws",
            "https://runescape.example/m=email-register/change_settings.ws",
        ])
    );

    let refused = [vec![
        link("email-register", "set_address.ws", false),
        link("forum", "forums.ws", false),
    ]];
    assert_eq!(links_opened(Some(origin), &refused), url_opens(&[]));
    let two = [vec![
        link("ticketing", "inbox.ws", true),
        link("email-register", "enter_code.ws", true),
    ]];
    assert_eq!(
        links_opened(Some(origin), &two),
        url_opens(&["https://runescape.example/m=ticketing/inbox.ws"])
    );
    assert_eq!(links_opened(None, &ticks), url_opens(&[]));
}

/// 742's lobby sends its email links to www's account settings
/// (proc clientscript_2999).
#[cfg(since_742)]
#[test]
fn lobby_email_links_open_the_account_settings() {
    let ticks = [
        vec![link("www", "account_settings.ws?mod=emailNew", true)],
        vec![link("www", "account_settings.ws?mod=email", true)],
    ];
    assert_eq!(
        links_opened(Some("https://runescape.example"), &ticks),
        url_opens(&[
            "https://runescape.example/account_settings.ws?mod=emailNew",
            "https://runescape.example/account_settings.ws?mod=email",
        ])
    );
}
