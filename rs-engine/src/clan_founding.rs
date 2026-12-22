//! Founding a clan at the Clan Camp at 647 (the clans update of 12 April 2011).
//!
//! The Scribe gives a clan charter (`clan_camp_scribe`). The holder uses it on
//! four other players one at a time ("If used on another player, it will invite
//! them to help found a clan with you, so long as they don't belong to one
//! already", Clan charter, 2011 wiki rev 525647). Each is asked with the cache's
//! `clan_start_invite` interface (1093) and signs by accepting. With four
//! signatures the holder talks to the Scribe, whose script offers to register
//! the clan, takes the name in `clan_create_input` (1094) and asks the holder
//! to confirm it; the database then founds the clan with the holder as owner
//! and the four as Recruits ([`rs_db::Db::found_clan_with`]).
//!
//! `rs-runec` has no clan commands, so the parts a script cannot do are native
//! here and the dialogue stays in RuneScript:
//!
//! * item-on-player with the charter (the Yes/No box and the invitation);
//! * the answer to the invitation;
//! * the name typed in `clan_create_input`: it resumes the Scribe's
//!   `p_stringdialog`, but only after the database has said whether another
//!   clan has the name (the script reads `last_int`, 1 if so);
//! * the "confirm" choice: pressing it asks the database to found the clan.
//!
//! The script reads two server-only varps this module keeps: how many founders
//! have signed (`clan_charter_signatures_varp`) and whether the player is in a
//! clan (`clan_member_varp`, set from [`crate::social::set_clan_settings`]).
//!
//! The signatures live here, on the player holding the charter, and are not
//! saved: "If a founder logs out they will be removed from the charter" (the
//! message box the Scribe's charter comes with, dated 2011 video NClemKJS390
//! about 2:25), and so they are, and so is everyone's charter at logout.

use crate::active_player::{ActivePlayer, EnginePlayer};
use crate::clan_settings;
use crate::clients::client_db::DbRequest;
use crate::core::{engine, engine_mut};
use rs_db::{ClanEdited, ClanFounded, ClanRecord};
use rs_ver::{ComId, TypeId};
use rs_vm::engine::{ScriptEngine, ScriptPlayer};
use rs_vm::state::ExecutionState;
use rs_vm::subject::ScriptSubject;

/// The founders a charter needs besides its holder: "the clan charter requires
/// the names of a leader and four other founders" (the Scribe, NClemKJS390).
pub const CO_FOUNDERS: usize = 4;

/// The longest clan name: the `clan_create_input` counter reads "N/20" and
/// `clan_create_text_input` stops typing at 20.
const NAME_LENGTH: usize = 20;

/// The interface ids (cache `interface.pack`): the invitation, the name entry
/// and the two-option box.
const CLAN_START_INVITE: u16 = 1093;
const CLAN_CREATE_INPUT: u16 = 1094;
const MULTI2: u16 = 228;

/// `clan_start_invite`: its pause button "Accept" (`com_18`) and its "Decline"
/// (`com_28`).
const INVITE_ACCEPT: u16 = 18;
const INVITE_DECLINE: u16 = 28;

/// `multi2`: the title, the two options, and the two sets of swords the
/// scripts' `p_choice2_header` hides and shows.
const MULTI2_TITLE: u16 = 1;
const MULTI2_A: u16 = 2;
const MULTI2_B: u16 = 3;
const MULTI2_THIN_SWORDS: u16 = 6;
const MULTI2_WIDE_SWORDS: u16 = 9;

/// Where the scripts read what the engine keeps (cache varps that no
/// clientscript reads, renamed in `varp.pack`).
const VARP_SIGNATURES: &str = "clan_charter_signatures_varp";
const VARP_MEMBER: &str = "clan_member_varp";

/// Where the player is in registering a clan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Idle,
    /// The database says whether the name the player typed is taken.
    Checking(String),
    /// The player's script asks them to confirm the name, `script` being the
    /// script that asks.
    Confirming { name: String, script: i32 },
}

/// What a player holds of a clan being founded.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Founding {
    /// The founders who signed the player's charter, as base-37 login names,
    /// in the order they signed.
    pub signed: Vec<u64>,
    /// The player the Yes/No box asks about, if it is open.
    asking: Option<u64>,
    /// The holder of a charter who asked this player to found a clan with
    /// them, while the invitation is open.
    invited_by: Option<u64>,
    step: Step,
}

const fn parts(com: i32) -> (u16, u16) {
    ((com as u32 >> 16) as u16, com as u16)
}

fn component(iface: u16, child: u16) -> ComId {
    ComId::new((i32::from(iface) << 16) | i32::from(child))
}

fn charter_type() -> Option<i32> {
    engine()
        .objs()
        .get_by_debugname("clan_charter")
        .map(|obj| obj.id.int())
}

fn holds_charter(active: &mut ActivePlayer) -> bool {
    let (Some(inv), Some(charter)) = (
        engine().invs().get_by_debugname("inv").map(|inv| inv.id),
        charter_type(),
    ) else {
        return false;
    };
    active
        .player
        .invs
        .get(&inv)
        .is_some_and(|inv| inv.total(TypeId::new(charter as u16)) > 0)
}

/// Tells the Scribe's script how many founders have signed.
fn sync_signatures(active: &mut ActivePlayer) {
    let signed = active.social.founding.signed.len() as i32;
    active.set_varp_by_name(VARP_SIGNATURES, signed);
}

/// Tells the Scribe's and the Captain's scripts whether the player is in a
/// clan.
pub fn clan_changed(active: &mut ActivePlayer, in_clan: bool) {
    active.set_varp_by_name(VARP_MEMBER, i32::from(in_clan));
}

/// The charter used on a player: `true` if the item is the charter (so it has
/// no other use). The holder is asked "Confirm asking X to help found your
/// clan?"; nothing happens, and nothing is said, if the player cannot be asked
/// (no source gives a message): the holder is in a clan or has all four
/// signatures, the player is the holder, is in a clan, has signed, or is
/// already being asked.
pub fn use_charter(active: &mut ActivePlayer, target: u16, obj: u16) -> bool {
    if charter_type() != Some(i32::from(obj)) {
        return false;
    }
    let holder = active.uid().username37();
    if active.social.clan.is_some() || active.social.founding.signed.len() >= CO_FOUNDERS {
        return true;
    }
    let Some(other) = engine_mut().get_player_mut(target) else {
        return true;
    };
    let user37 = other.uid().username37();
    if user37 == holder
        || other.social.clan.is_some()
        || active.social.founding.signed.contains(&user37)
        || other.invited()
    {
        return true;
    }
    let name = other.player.shown_name();
    active.social.founding.asking = Some(user37);
    ask(
        active,
        &format!("Confirm asking {name} to help found your clan?"),
    );
    true
}

/// The Yes/No box, as the scripts' `p_choice2_header` builds it.
fn ask(active: &mut ActivePlayer, title: &str) {
    active.if_settext(component(MULTI2, MULTI2_TITLE), title);
    active.if_settext(component(MULTI2, MULTI2_A), "Yes.");
    active.if_settext(component(MULTI2, MULTI2_B), "No.");
    active.if_sethide(component(MULTI2, MULTI2_THIN_SWORDS), true);
    active.if_sethide(component(MULTI2, MULTI2_WIDE_SWORDS), false);
    active.open_chat_modal(MULTI2);
    active.player.resume_buttons = Some(vec![
        component(MULTI2, MULTI2_A),
        component(MULTI2, MULTI2_B),
    ]);
}

impl ActivePlayer {
    /// Whether an invitation to found a clan is open for the player.
    fn invited(&self) -> bool {
        self.social.founding.invited_by.is_some()
            && self.player.is_interface_open(CLAN_START_INVITE)
    }
}

/// The player pressed a pause button. `true` if it was one of ours and no
/// script is to see it. The confirmation of a clan's name is a script's
/// choice: the clan is asked for here and the script goes on.
pub fn pause_button(active: &mut ActivePlayer, com: i32) -> bool {
    match parts(com) {
        (CLAN_START_INVITE, INVITE_ACCEPT) if active.invited() => {
            accept(active);
            true
        }
        (MULTI2, child @ (MULTI2_A | MULTI2_B)) if active.player.is_interface_open(MULTI2) => {
            let yes = child == MULTI2_A;
            if let Some(target) = active.social.founding.asking.take() {
                let _ = ActivePlayer::close_modal(active, false);
                active.player.resume_buttons = None;
                if yes {
                    request(active, target);
                }
                return true;
            }
            if let Step::Confirming { name, script } =
                std::mem::take(&mut active.social.founding.step)
                && active
                    .player
                    .state
                    .active_script
                    .as_ref()
                    .is_some_and(|state| {
                        state.execution == ExecutionState::PauseButton
                            && state.root_script_id == script
                    })
                && yes
            {
                register(active, name);
            }
            false
        }
        _ => false,
    }
}

/// "Yes" to "Confirm asking X to help found your clan?": the player is shown
/// the invitation.
fn request(active: &mut ActivePlayer, target: u64) {
    let holder = active.uid().username37();
    if active.social.clan.is_some() || active.social.founding.signed.len() >= CO_FOUNDERS {
        return;
    }
    let Some(other) = engine_mut()
        .find_pid_by_user37(target)
        .and_then(|pid| engine_mut().get_player_mut(pid))
    else {
        return;
    };
    if other.social.clan.is_some() || other.invited() {
        return;
    }
    let name = other.player.shown_name();
    other.social.founding.invited_by = Some(holder);
    other.open_main_modal(CLAN_START_INVITE);
    active.message_game(&format!(
        "Sending request to {name} to help found your clan."
    ));
}

/// "Accept" on the invitation: the player signs the charter of the player who
/// asked, if they still can.
fn accept(active: &mut ActivePlayer) {
    let Some(holder) = active.social.founding.invited_by.take() else {
        return;
    };
    let _ = ActivePlayer::close_modal(active, false);
    let user37 = active.uid().username37();
    let name = active.player.shown_name();
    if active.social.clan.is_some() {
        return;
    }
    let Some(owner) = engine_mut()
        .find_pid_by_user37(holder)
        .and_then(|pid| engine_mut().get_player_mut(pid))
    else {
        return;
    };
    if owner.social.clan.is_some()
        || owner.social.founding.signed.len() >= CO_FOUNDERS
        || owner.social.founding.signed.contains(&user37)
        || !holds_charter(owner)
    {
        return;
    }
    owner.social.founding.signed.push(user37);
    sync_signatures(owner);
    owner.message_game(&format!(
        "{name} has accepted the invitation to found a clan with you!"
    ));
}

/// An IF_BUTTON1 of the invitation: "Decline".
pub fn button(active: &mut ActivePlayer, op: u8, com: i32) -> bool {
    if op != 1 || parts(com) != (CLAN_START_INVITE, INVITE_DECLINE) || !active.invited() {
        return false;
    }
    active.social.founding.invited_by = None;
    true
}

/// The text typed in `clan_create_input`. `true` if the founding takes it: the
/// Scribe's script is not resumed until the database says whether the name is
/// taken.
///
/// A name of more than 20 characters, one with a character other than A-Z, a-z,
/// 0-9 and a space ("Clan names may only contain A-Z, a-z, 0-9 and space. No
/// special characters e.g. å, ä", the box's own text), or none of the letters
/// and digits is not taken: the box stays open, as no source gives a message.
pub fn string_dialog(active: &mut ActivePlayer, text: &str) -> bool {
    let founding = &active.social.founding;
    if founding.step != Step::Idle
        || founding.signed.len() < CO_FOUNDERS
        || !active.player.is_interface_open(CLAN_CREATE_INPUT)
    {
        return false;
    }
    let valid = text.chars().count() <= NAME_LENGTH
        && text.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ')
        && text.chars().any(|c| c.is_ascii_alphanumeric());
    if valid {
        active.social.founding.step = Step::Checking(text.to_string());
        if let Some(tx) = &engine().db_tx {
            let _ = tx.send(DbRequest::ClanNameCheck {
                user37: active.uid().username37(),
                name: text.to_string(),
            });
        }
    }
    true
}

/// The database says whether another clan has `name`: the Scribe's script goes
/// on with the name in `last_string` and `last_int` 1 if it is taken.
pub fn name_checked(user37: u64, name: &str, taken: bool) {
    let Some(active) = engine_mut()
        .find_pid_by_user37(user37)
        .and_then(|pid| engine_mut().get_player_mut(pid))
    else {
        return;
    };
    if active.social.founding.step != Step::Checking(name.to_string()) {
        return;
    }
    active.social.founding.step = Step::Idle;
    let uid = active.player.uid;
    let Some(state) = &mut active.player.state.active_script else {
        return;
    };
    if state.execution != ExecutionState::StringDialog {
        return;
    }
    if !taken {
        active.social.founding.step = Step::Confirming {
            name: name.to_string(),
            script: state.root_script_id,
        };
    }
    state.last_string = Some(name.to_string());
    state.last_int = Some(i32::from(taken));
    let _ = engine_mut().run_script_by_state(
        (**state).clone(),
        Some(ScriptSubject::Player(uid)),
        Some(true),
        Some(true),
    );
}

/// The player confirmed the name: the database founds the clan with the
/// founders who are still signed and online.
fn register(active: &mut ActivePlayer, name: String) {
    if active.social.clan.is_some()
        || active.social.founding.signed.len() < CO_FOUNDERS
        || !holds_charter(active)
    {
        return;
    }
    if let Some(tx) = &engine().db_tx {
        let _ = tx.send(DbRequest::ClanFound {
            user37: active.uid().username37(),
            name,
            founders: active.social.founding.signed.clone(),
        });
    }
}

/// What the database made of founding a clan the player confirmed.
pub fn founded(user37: u64, founded: ClanFounded, clan: Option<ClanRecord>) {
    let world = engine_mut();
    let Some(owner) = world
        .find_pid_by_user37(user37)
        .and_then(|pid| world.get_player_mut(pid))
    else {
        return;
    };
    match (founded, clan) {
        (ClanFounded::Founded(_), Some(clan)) => {
            owner.social.founding = Founding::default();
            sync_signatures(owner);
            let joined: Vec<String> = clan
                .members
                .iter()
                .filter(|m| m.name_hash != user37)
                .map(|m| m.display_name.clone())
                .collect();
            clan_settings::apply_edited(
                user37,
                ClanEdited {
                    applied: true,
                    clan: Some(clan),
                    departed: Vec::new(),
                },
            );
            if let Some(owner) = world
                .find_pid_by_user37(user37)
                .and_then(|pid| world.get_player_mut(pid))
            {
                for name in joined {
                    owner.message_game(&format!("{name} has joined your clan"));
                }
            }
        }
        (ClanFounded::NameTaken, _) => {
            owner.message_game("That clan name already exists. Please choose a new one.");
        }
        _ => {}
    }
}

/// A player logged out: they are off every charter, and no invitation of theirs
/// stands. (Their own charter's signatures go with them.)
pub fn logged_out(players: &mut [Option<ActivePlayer>], user37: u64) {
    for active in players.iter_mut().flatten() {
        let founding = &mut active.social.founding;
        if let Some(index) = founding.signed.iter().position(|&hash| hash == user37) {
            founding.signed.remove(index);
            sync_signatures(active);
        }
    }
}
