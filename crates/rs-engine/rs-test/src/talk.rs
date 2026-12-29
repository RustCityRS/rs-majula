//! Drives an npc conversation as the 2011 client does, for quest and town npc
//! tests.
//!
//! [`talk_to`] sends Talk-to (OPNPC1). [`converse`] then advances the engine:
//! on each chat box it clicks "Click here to continue", and on each
//! multi-choice box the option whose text starts with the next of the given
//! choices. Each click is a RESUME_PAUSEBUTTON on a
//! pause button of an open interface, as the handler checks
//! (`handlers/resume_pause_button.rs`): a chat box's is its "Click here to
//! continue", found by the cache's active properties.
//!
//! The dialogue interfaces are content's (`interface_chat/scripts/chat.rs2`):
//! - player chat 64-67 (chat1-4);
//! - npc chat 241-244 (npcchat1-4);
//! - message boxes 210-214;
//! - objbox 519 and doubleobjbox 131;
//! - multi-choice multi2-5 (228, 230, 232, 234), whose options are
//!   components 2 onwards.

use rs_engine::Engine;
use rs_engine::harness::HarnessClient;
use rs_protocol::network::game::server_prot::ServerProt;
use rs_util::Nid;
use std::collections::HashMap;

const CHAT_BOXES: &[u16] = &[
    64, 65, 66, 67, 131, 210, 211, 212, 213, 214, 241, 242, 243, 244, 519,
];
/// Boxes with no "Click here to continue" (cache 786's chat_np1-4, message_np1-5 and
/// npcchat_np1-4): the script goes on under them, so a conversation waits for them to close.
const TIMED_BOXES: &[u16] = &[68, 69, 70, 71, 215, 216, 217, 218, 219, 245, 246, 247, 248];
/// (interface, option count).
const MULTI: &[(u16, u16)] = &[(228, 2), (230, 3), (232, 4), (234, 5)];
const NO_SLOT: u16 = 0xFFFF;

/// What a conversation showed.
#[derive(Debug, Default)]
pub struct Conversation {
    pub texts: Vec<String>,
    pub messages: Vec<String>,
    pub unanswered: Option<Vec<String>>,
    pub packets: Vec<(u16, Vec<u8>)>,
    /// Each timed box (see [`TIMED_BOXES`]) that opened, and for how many ticks it stayed open.
    pub timed: Vec<(u16, usize)>,
}

impl Conversation {
    /// Whether the texts set during it contain `needle`. A chat box sets each
    /// wrapped line as its own text, so the lines are joined with spaces first;
    /// an item box sets one text with its lines joined by `<br>`, which also
    /// reads as a space. A line the 647 font broke after a hyphen
    /// ("'keep-your-life-" / "pleasant'") joins the next with no space.
    pub fn said(&self, needle: &str) -> bool {
        let joined = self.texts.join(" ");
        if joined.contains(needle) || joined.replace("<br>", " ").contains(needle) {
            return true;
        }
        let mut hyphens = String::new();
        for (i, text) in self.texts.iter().enumerate() {
            if i > 0 && !self.texts[i - 1].ends_with('-') {
                hyphens.push(' ');
            }
            hyphens.push_str(text);
        }
        hyphens.contains(needle)
            || hyphens
                .replace("-<br>", "-")
                .replace("<br>", " ")
                .contains(needle)
    }
}

/// Whether `message` is a Task's completion line (content's `task_done.rs2`), which follows
/// whatever the player did: tests of that other thing leave it out.
pub fn is_task_line(message: &str) -> bool {
    message.starts_with("You have completed the Task")
        || message.starts_with("You have now completed")
        || message.starts_with("You have made progress towards completing the Task")
        || task_done(message).is_some()
}

/// The Task `message` says is completed.
pub fn task_done(message: &str) -> Option<&str> {
    match message {
        "You have completed ten Tasks in the Task System, which is a Task in itself!" => {
            Some("On Your Way")
        }
        "Gaining a total of 10 levels has also completed a Task!" => Some("On the Level"),
        _ => {
            let rest = message.strip_prefix("You have completed the Task '")?;
            // A Task of an area's set goes on to name the set.
            rest.strip_suffix("'!").or_else(|| {
                let (task, set) = rest.rsplit_once("' in the ")?;
                set.ends_with(" set!").then_some(task)
            })
        }
    }
}

/// Whether `messages` say `task` is completed.
pub fn completed(messages: &[String], task: &str) -> bool {
    messages.iter().any(|m| task_done(m) == Some(task))
}

/// Talk-to on npc `nid` (OPNPC1).
pub fn talk_to(client: &mut HarnessClient, nid: Nid) {
    client.op_npc(1, nid);
}

/// Each IF_SETTEXT in `packets`: (component hash, text).
pub fn settexts(packets: &[(u16, Vec<u8>)]) -> Vec<(u32, String)> {
    let opcode = ServerProt::IfSetText as u16;
    let min_len = if cfg!(rev = "592") { 7 } else { 4 };
    packets
        .iter()
        .filter(|(op, p)| *op == opcode && p.len() >= min_len)
        .map(|(_, p)| {
            #[cfg(rev = "592")]
            let (id, text) = (&p[p.len() - 4..], &p[..p.len() - 6]);
            #[cfg(any(rev = "530", since_647))]
            let (id, text) = (&p[..4], &p[4..]);
            #[cfg(before_647)]
            let com = u32::from_be_bytes([id[1], id[0], id[3], id[2]]);
            #[cfg(since_647)]
            let com = u32::from_be_bytes([id[0], id[1], id[2], id[3]]);
            let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
            (com, cp1252(&text[..end]))
        })
        .collect()
}

/// CP-1252 bytes, as the server writes text (rs-io `pjstr`), back to a string.
pub fn cp1252(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '\u{20AC}', '\u{81}', '\u{201A}', '\u{192}', '\u{201E}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{2C6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{8D}', '\u{17D}',
        '\u{8F}', '\u{90}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}',
        '\u{2014}', '\u{2DC}', '\u{2122}', '\u{161}', '\u{203A}', '\u{153}', '\u{9D}', '\u{17E}',
        '\u{178}',
    ];
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

/// The first pause button of `iface`: a chat box's "Click here to continue".
fn continue_button(engine: &Engine, iface: u16) -> u16 {
    (0..64u16)
        .find(|&com| {
            engine
                .cache
                .interfaces
                .get_by_id((iface as i32) << 16 | com as i32)
                .is_some_and(|c| c.active_properties & 1 != 0)
        })
        .unwrap_or_else(|| panic!("interface {iface} has no pause button"))
}

fn resume(client: &mut HarnessClient, iface: u16, com: u16) {
    client.resume_pausebutton(((iface as i32) << 16) | com as i32, NO_SLOT);
}

/// Advances up to `max` ticks, answering every dialogue box: continue on a chat
/// box, and on a multi-choice box the option starting with the next of
/// `choices`. Once a dialogue has opened, it stops when none has been open for
/// 4 ticks (walking to the npc comes first). If a choice
/// box offers none of the wanted text, it stops and records the options in
/// `unanswered`.
pub fn converse(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    max: usize,
) -> Conversation {
    converse_to(engine, client, choices, None, max)
}

/// As [`converse`], but it stops with the chat box that says `needle` still
/// open and unanswered: where a player may click the floor instead.
pub fn converse_until(
    engine: &mut Engine,
    client: &mut HarnessClient,
    needle: &str,
    max: usize,
) -> Conversation {
    converse_to(engine, client, &[], Some(needle), max)
}

/// Both: answers `choices` and stops with the chat box that says `stop_at` open.
pub fn converse_to(
    engine: &mut Engine,
    client: &mut HarnessClient,
    choices: &[&str],
    stop_at: Option<&str>,
    max: usize,
) -> Conversation {
    let mut out = Conversation::default();
    let mut latest: HashMap<u32, String> = HashMap::new();
    let mut next = 0;
    let mut idle = 0;
    let mut seen = false;
    let mut timed: Option<(u16, usize)> = None;
    for _ in 0..max {
        engine.tick();
        let packets = client.packets();
        for (com, text) in settexts(&packets) {
            out.texts.push(text.clone());
            latest.insert(com, text);
        }
        out.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        out.packets.extend(packets);
        let Some(player) = engine.harness_player(client.pid) else {
            break;
        };
        let open = TIMED_BOXES
            .iter()
            .copied()
            .find(|i| player.is_interface_open(*i));
        match (timed, open) {
            (Some((was, n)), Some(now)) if was == now => timed = Some((was, n + 1)),
            (was, now) => {
                out.timed.extend(was);
                timed = now.map(|i| (i, 1));
            }
        }
        if let Some(&(iface, n)) = MULTI.iter().find(|(i, _)| player.is_interface_open(*i)) {
            idle = 0;
            seen = true;
            let options: Vec<(u16, String)> = (2..2 + n)
                .map(|c| {
                    let hash = (iface as u32) << 16 | c as u32;
                    (c, latest.get(&hash).cloned().unwrap_or_default())
                })
                .collect();
            let wanted = choices.get(next);
            match wanted.and_then(|w| options.iter().find(|(_, t)| t.trim().starts_with(w))) {
                Some(&(com, _)) => {
                    resume(client, iface, com);
                    next += 1;
                }
                None => {
                    out.unanswered = Some(options.into_iter().map(|(_, t)| t).collect());
                    break;
                }
            }
        } else if let Some(&iface) = CHAT_BOXES.iter().find(|i| player.is_interface_open(**i)) {
            idle = 0;
            seen = true;
            if stop_at.is_some_and(|needle| out.said(needle)) {
                break;
            }
            resume(client, iface, continue_button(engine, iface));
        } else if TIMED_BOXES.iter().any(|i| player.is_interface_open(*i)) {
            idle = 0;
            seen = true;
        } else if seen {
            idle += 1;
            if idle > 4 {
                break;
            }
        } else if out
            .messages
            .iter()
            .any(|m| m.contains("I can't reach that"))
        {
            // No box will ever open: stop rather than idle the player to a logout.
            break;
        }
    }
    out.timed.extend(timed);
    out
}

/// One way through an npc's dialogue: the option taken at each choice box
/// (by index), each choice box met (its options), and what was said.
#[derive(Debug)]
pub struct Branch {
    pub path: Vec<usize>,
    pub menus: Vec<Vec<String>>,
    pub conversation: Conversation,
}

/// Like [`converse`], taking options by index: `path[i]` at the i-th choice
/// box, then the first option, except at a box this talk has already been
/// through, where it takes the last (the way out, as a rule) instead of going
/// round a loop again.
pub fn converse_path(
    engine: &mut Engine,
    client: &mut HarnessClient,
    path: &[usize],
    max: usize,
) -> (Conversation, Vec<Vec<String>>, Vec<usize>) {
    let mut out = Conversation::default();
    let mut menus: Vec<Vec<String>> = Vec::new();
    let mut picks: Vec<usize> = Vec::new();
    let mut latest: HashMap<u32, String> = HashMap::new();
    let mut idle = 0;
    let mut seen = false;
    for _ in 0..max {
        engine.tick();
        let packets = client.packets();
        for (com, text) in settexts(&packets) {
            out.texts.push(text.clone());
            latest.insert(com, text);
        }
        out.messages.extend(
            HarnessClient::game_messages(&packets)
                .into_iter()
                .map(|(_, t)| t),
        );
        let Some(player) = engine.harness_player(client.pid) else {
            break;
        };
        if let Some(&(iface, n)) = MULTI.iter().find(|(i, _)| player.is_interface_open(*i)) {
            idle = 0;
            seen = true;
            let options: Vec<String> = (2..2 + n)
                .map(|c| {
                    let hash = (iface as u32) << 16 | c as u32;
                    latest.get(&hash).cloned().unwrap_or_default()
                })
                .collect();
            let pick = match path.get(menus.len()) {
                Some(&p) => p.min(options.len() - 1),
                None if menus.contains(&options) => options.len() - 1,
                None => 0,
            };
            menus.push(options);
            picks.push(pick);
            resume(client, iface, 2 + pick as u16);
        } else if let Some(&iface) = CHAT_BOXES.iter().find(|i| player.is_interface_open(**i)) {
            idle = 0;
            seen = true;
            resume(client, iface, continue_button(engine, iface));
        } else if seen {
            idle += 1;
            if idle > 4 {
                break;
            }
        }
    }
    (out, menus, picks)
}

/// Every way through a dialogue, depth first, up to `max_paths`. `start` puts
/// the world back and opens the talk for each one, returning the client. A
/// branch's siblings are queued for each choice box past its given path, but
/// not for a box the talk had already been through.
pub fn explore(
    engine: &mut Engine,
    mut start: impl FnMut(&mut Engine) -> HarnessClient,
    max_paths: usize,
) -> Vec<Branch> {
    let mut todo: Vec<Vec<usize>> = vec![Vec::new()];
    let mut done = Vec::new();
    while let Some(path) = todo.pop() {
        if done.len() >= max_paths {
            break;
        }
        let mut client = start(engine);
        let (conversation, menus, picks) = converse_path(engine, &mut client, &path, 200);
        for depth in path.len()..menus.len() {
            if menus[..depth].contains(&menus[depth]) {
                continue;
            }
            for alt in (0..menus[depth].len()).rev() {
                if alt != picks[depth] {
                    let mut next = picks[..depth].to_vec();
                    next.push(alt);
                    todo.push(next);
                }
            }
        }
        done.push(Branch {
            path: picks,
            menus,
            conversation,
        });
    }
    done
}
