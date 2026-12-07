//! Clan Settings, rank changes and invitations at 647 (the clans update of 12
//! April 2011, as the May 2011 client has it).
//!
//! The clan chat tab's "Clan Settings" button opens the `clansettings`
//! interface (1096). Its Clanmates tab lists the clan's members (the client
//! builds the list from the clan settings table, [`crate::clan`]); an admin
//! picks a clanmate with "Show details", sets their rank, job, recruiter and
//! Rated Clan Wars leader boxes, and presses Save, or Kick. Its Clan Settings
//! tab holds who can talk, kick and enter, the time zone, the home world and
//! the recruiting and clan time boxes. Every drop-down entry and button is an
//! IF_BUTTON1 the server takes natively: the clan commands have no RuneScript
//! form (`rs-runec` has none).
//!
//! A change goes to the database as a [`DbRequest::ClanEdit`], which applies
//! the rules; what comes back is the clan as it is, and every member of it on
//! this world is sent its settings table whole again (version 3, never a
//! delta: [`crate::clan`]).

use crate::active_player::{ActivePlayer, EnginePlayer};
use crate::clients::client_db::DbRequest;
use crate::core::{engine, engine_mut};
use crate::social::set_clan_settings;
use rs_db::{
    ASSIGNABLE_RANKS, ClanEdit, ClanEdited, ClanMember, ClanRecord, ClanSetting, ClanVar,
    MAX_CLAN_MEMBERS, RANK_ADMIN, may_edit_clanmate, may_recruit,
};
use rs_pack::ParamValue;
use rs_protocol::network::game::server::clansettings_full::ClansettingsFull;
use rs_ver::TypeId;
use rs_vm::engine::{ScriptEngine, ScriptPlayer};

/// The interface ids (cache `interface.pack`).
const CLAN_CHAT: u16 = 1110;
const CLAN_JOIN_INVITE: u16 = 1095;
pub const CLANSETTINGS: u16 = 1096;

/// `clan_chat`: the "Clan Settings" button (`clan_settings_button_active_
/// layer`), "Leave Clan" (`leave_clan_button_active_layer`) and "Invite"
/// (`clan_invite_button`, a targeting button).
const CHAT_SETTINGS_BUTTON: u16 = 80;
const CHAT_LEAVE_BUTTON: u16 = 115;
const CHAT_INVITE_BUTTON: u16 = 90;

/// `clan_join_invite`: its pause button "Accept" (`com_36`) and its "Decline"
/// (`com_46`).
const INVITE_ACCEPT: u16 = 36;
const INVITE_DECLINE: u16 = 46;

/// `clansettings`: the Clanmates tab. Each "Show details" button the client
/// builds is a child of `list_button_layer`, numbered by the clanmate's slot
/// in the table.
const LIST_BUTTONS: u16 = 6;
const RECRUITER_TOGGLE: u16 = 21;
const RCW_LEADER_TOGGLE: u16 = 25;
const SAVE: u16 = 328;
const KICK: u16 = 315;
/// The drop-downs of the clanmate's details: each entry is a child of the
/// list, numbered by the enum key it shows (job: enum 3720; rank: enum 3714).
const JOB_LIST: u16 = 258;
const RANK_LIST: u16 = 272;

/// `clansettings`: the Clan Settings tab, drop-down lists numbered by enum
/// key (talk: enum 3725; kick: enum 3716; enter: enum 3718; time zone: enum
/// 3711; world: enum 3700) and the three boxes.
const TALK_LIST: u16 = 139;
const KICK_LIST: u16 = 153;
const ENTER_LIST: u16 = 167;
const TIME_ZONE_LIST: u16 = 232;
const WORLD_LIST: u16 = 286;
const RECRUITING_TOGGLE: u16 = 51;
const GAME_TIME_TOGGLE: u16 = 52;
const CLAN_TIME_TOGGLE: u16 = 53;

/// The most clanmates the list takes: "up to 500 players" (Clan Camp, 2011
/// wiki rev 525622), as `clansettings_list_build` builds 500.
const LIST_SLOTS: u16 = MAX_CLAN_MEMBERS as u16 - 1;

/// What each list holds, to its highest key (`aif_dropdownbox_setup`'s count
/// in the interface's `onload` and in `clansettings_initial_setup`).
const EVENT_LISTS: [(u16, u16); 8] = [
    (LIST_BUTTONS, LIST_SLOTS),
    (TALK_LIST, 127),
    (KICK_LIST, 126),
    (ENTER_LIST, 1),
    (TIME_ZONE_LIST, 144),
    (WORLD_LIST, 200),
    (RANK_LIST, 125),
    (JOB_LIST, 226),
];

/// An event mask that lets a component send IF_BUTTON1 (bit 1).
const OP1: i32 = 1 << 1;

/// The client variables the clanmate's details are read from
/// (`clansettings_clanmate_settings_*`: varc 1500 rank, 1501 job, 1502
/// recruiter, 1503 clanwars_leader; varcstr 347 name). The panel shows when
/// none is its cleared value (`script4309`), so the name comes last.
const VARC_RANK: u16 = 1500;
const VARC_JOB: u16 = 1501;
const VARC_RECRUITER: u16 = 1502;
const VARC_CLANWARS_LEADER: u16 = 1503;
const VARCSTR_NAME: u16 = 347;

/// `[clientscript,clansettings_clanmate_has_left]`: the panel says to select
/// a clanmate.
const CLANMATE_HAS_LEFT: i32 = 4320;

/// Cache enum 3720: the jobs a clanmate can have, by key.
const JOBS: u16 = 3720;

/// The details of the clanmate the player selected, as the client shows them,
/// until Save.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selected {
    pub target: u64,
    pub rank: i16,
    pub job: String,
    pub recruiter: bool,
    pub rcw_leader: bool,
}

/// The invitation to join a clan a player is looking at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Invitation {
    pub clan: i64,
    pub inviter: u64,
}

const fn parts(com: i32) -> (u16, u16) {
    ((com as u32 >> 16) as u16, com as u16)
}

/// Takes an IF_BUTTON1 of the clan interfaces: `true` if it was one of them.
pub fn button(active: &mut ActivePlayer, op: u8, com: i32, slot: u16) -> bool {
    if op != 1 {
        return false;
    }
    match parts(com) {
        (CLAN_CHAT, CHAT_SETTINGS_BUTTON) => open(active),
        (CLAN_CHAT, CHAT_LEAVE_BUTTON) => ask(active, ClanEdit::Leave),
        (CLANSETTINGS, LIST_BUTTONS) => show_details(active, slot),
        (CLANSETTINGS, RECRUITER_TOGGLE) => toggle_recruiter(active),
        (CLANSETTINGS, RCW_LEADER_TOGGLE) => toggle_rcw_leader(active),
        (CLANSETTINGS, RANK_LIST) => pick_rank(active, slot),
        (CLANSETTINGS, JOB_LIST) => pick_job(active, slot),
        (CLANSETTINGS, SAVE) => save(active),
        (CLANSETTINGS, KICK) => kick(active),
        (CLANSETTINGS, TALK_LIST) => setting(active, ClanSetting::RankTalk(slot as i16 - 1)),
        (CLANSETTINGS, KICK_LIST) => setting(active, ClanSetting::RankKick(slot as i16)),
        (CLANSETTINGS, ENTER_LIST) => setting(active, ClanSetting::AllowGuests(slot == 1)),
        // The key of each time is 72 for UTC and 3 for each half hour; the
        // clan's time offset is what `clansettings_interface_refresh` reads
        // back as `offset / 10 + 72`.
        (CLANSETTINGS, TIME_ZONE_LIST) => {
            setting(active, ClanSetting::TimeOffset((slot as i32 - 72) * 10))
        }
        (CLANSETTINGS, WORLD_LIST) => setting(active, ClanSetting::HomeWorld(slot.min(255) as u8)),
        (CLANSETTINGS, RECRUITING_TOGGLE) => {
            let on = general(active) & 1 == 0;
            setting(active, ClanSetting::Recruiting(on));
        }
        (CLANSETTINGS, GAME_TIME_TOGGLE) => setting(active, ClanSetting::ClanTime(false)),
        (CLANSETTINGS, CLAN_TIME_TOGGLE) => setting(active, ClanSetting::ClanTime(true)),
        (CLAN_JOIN_INVITE, INVITE_DECLINE) => decline(active),
        _ => return false,
    }
    true
}

/// The player used the Invite button on another player (IF_BUTTONT's
/// cousin, OPPLAYERT): `true` if the button is the clan chat's.
pub fn invite_button(active: &mut ActivePlayer, com: i32, target: u16) -> bool {
    if parts(com) != (CLAN_CHAT, CHAT_INVITE_BUTTON) {
        return false;
    }
    invite(active, target);
    true
}

/// The player pressed the pause button "Accept" of an invitation.
pub fn pause_button(active: &mut ActivePlayer, com: i32) -> bool {
    if parts(com) != (CLAN_JOIN_INVITE, INVITE_ACCEPT)
        || !active.player.is_interface_open(CLAN_JOIN_INVITE)
    {
        return false;
    }
    accept(active);
    true
}

/// The Clan Settings interface went out to the client: its lists take the
/// clicks the cache gives them no events for (the client's own entries are
/// built at runtime).
pub fn opened(active: &mut ActivePlayer) {
    for (list, last) in EVENT_LISTS {
        let com = (i32::from(CLANSETTINGS) << 16) | i32::from(list);
        active.if_set_events(com, 0, last, OP1);
    }
}

fn me(active: &ActivePlayer) -> Option<(&ClanRecord, &ClanMember)> {
    let clan = active.social.clan.as_deref()?;
    let hash = active.uid().username37();
    let member = clan.members.iter().find(|m| m.name_hash == hash)?;
    Some((clan, member))
}

/// The clan's "general settings" variable (varclansetting 3), whose bits are
/// the recruiting and clan time boxes and the home world.
fn general(active: &ActivePlayer) -> i64 {
    active
        .social
        .clan
        .as_deref()
        .and_then(|clan| clan.vars.iter().find(|(key, _)| *key == 3))
        .map_or(0, |(_, value)| match value {
            ClanVar::Int(v) => i64::from(*v),
            _ => 0,
        })
}

fn ask(active: &mut ActivePlayer, edit: ClanEdit) {
    if let Some(tx) = &engine().db_tx {
        let _ = tx.send(DbRequest::ClanEdit {
            user37: active.uid().username37(),
            edit,
        });
    }
}

fn open(active: &mut ActivePlayer) {
    if active.social.clan.is_none() {
        return;
    }
    active.social.clan_selected = None;
    active.open_main_modal(CLANSETTINGS);
}

/// "Show details" on the clanmate in `slot` of the table: the client waits on
/// these five variables to show them.
fn show_details(active: &mut ActivePlayer, slot: u16) {
    let Some(member) = active
        .social
        .clan
        .as_deref()
        .and_then(|clan| clan.members.get(usize::from(slot)))
        .cloned()
    else {
        return;
    };
    let selected = Selected {
        target: member.name_hash,
        rank: member.rank,
        job: member.job.clone(),
        recruiter: member.recruiter,
        rcw_leader: member.rcw_leader,
    };
    active.varc_transmit(VARC_RANK, i32::from(selected.rank));
    active.varc_transmit(VARC_JOB, job_key(&selected.job));
    active.varc_transmit(VARC_RECRUITER, i32::from(selected.recruiter));
    active.varc_transmit(VARC_CLANWARS_LEADER, i32::from(selected.rcw_leader));
    active.varc_str_transmit(VARCSTR_NAME, &member.display_name);
    active.social.clan_selected = Some(selected);
}

/// The key of a job in enum 3720, 0 for none.
fn job_key(job: &str) -> i32 {
    if job.is_empty() {
        return 0;
    }
    engine()
        .enums()
        .get_by_id(TypeId::new(JOBS))
        .and_then(|jobs| {
            jobs.values.iter().find_map(|(key, value)| match value {
                ParamValue::String(name) => {
                    let name: &str = name;
                    (name == job).then_some(*key)
                }
                _ => None,
            })
        })
        .unwrap_or(0)
}

/// The job of a key in enum 3720, if it is one of the jobs.
fn job_name(key: i32) -> Option<String> {
    let jobs = engine().enums().get_by_id(TypeId::new(JOBS))?;
    match jobs.values.get(&key) {
        Some(ParamValue::String(name)) if !name.is_empty() => Some(name.to_string()),
        _ => None,
    }
}

/// The selected clanmate, if the player may change them: an admin or above who
/// outranks them, or the owner.
fn editable(active: &ActivePlayer) -> Option<Selected> {
    let (clan, me) = me(active)?;
    let selected = active.social.clan_selected.clone()?;
    let target = clan
        .members
        .iter()
        .find(|m| m.name_hash == selected.target)?;
    may_edit_clanmate(me.rank, target.rank).then_some(selected)
}

fn toggle_recruiter(active: &mut ActivePlayer) {
    let Some(mut selected) = editable(active) else {
        return;
    };
    if selected.rank >= RANK_ADMIN {
        // Admins and above always are ("by default").
        return;
    }
    selected.recruiter = !selected.recruiter;
    active.varc_transmit(VARC_RECRUITER, i32::from(selected.recruiter));
    active.social.clan_selected = Some(selected);
}

fn toggle_rcw_leader(active: &mut ActivePlayer) {
    let Some(mut selected) = editable(active) else {
        return;
    };
    if selected.rank >= RANK_ADMIN {
        return;
    }
    selected.rcw_leader = !selected.rcw_leader;
    active.varc_transmit(VARC_CLANWARS_LEADER, i32::from(selected.rcw_leader));
    active.social.clan_selected = Some(selected);
}

/// A rank picked in the drop-down. Nothing changes until Save.
fn pick_rank(active: &mut ActivePlayer, key: u16) {
    let Some(mut selected) = editable(active) else {
        return;
    };
    let rank = key as i16;
    if !ASSIGNABLE_RANKS.contains(&rank) {
        return;
    }
    selected.rank = rank;
    active.varc_transmit(VARC_RANK, i32::from(rank));
    active.social.clan_selected = Some(selected);
}

fn pick_job(active: &mut ActivePlayer, key: u16) {
    let Some(mut selected) = editable(active) else {
        return;
    };
    let Some(job) = job_name(i32::from(key)) else {
        return;
    };
    selected.job = job;
    active.varc_transmit(VARC_JOB, i32::from(key));
    active.social.clan_selected = Some(selected);
}

fn save(active: &mut ActivePlayer) {
    let Some(selected) = editable(active) else {
        return;
    };
    ask(
        active,
        ClanEdit::Member {
            target: selected.target,
            rank: selected.rank,
            job: selected.job,
            recruiter: selected.recruiter,
            rcw_leader: selected.rcw_leader,
        },
    );
}

fn kick(active: &mut ActivePlayer) {
    let Some(selected) = editable(active) else {
        return;
    };
    ask(
        active,
        ClanEdit::Remove {
            target: selected.target,
        },
    );
    active.social.clan_selected = None;
    active.run_client_script(CLANMATE_HAS_LEFT);
}

fn setting(active: &mut ActivePlayer, setting: ClanSetting) {
    if me(active).is_some_and(|(_, me)| me.rank >= RANK_ADMIN) {
        ask(active, ClanEdit::Setting(setting));
    }
}

/// The Invite button used on a player: a clanmate who may recruit asks a
/// player who is in no clan, who is shown the invitation and the clan.
fn invite(active: &mut ActivePlayer, target: u16) {
    let Some((clan, me)) = me(active) else {
        return;
    };
    if !may_recruit(me.rank, me.recruiter) || clan.members.len() >= MAX_CLAN_MEMBERS {
        return;
    }
    let (clan_id, data) = (clan.id, crate::clan::settings_data(clan));
    let inviter = active.uid().username37();
    let Some(invitee) = engine_mut().get_player_mut(target) else {
        return;
    };
    if invitee.uid().username37() == inviter
        || invitee.social.clan.is_some()
        || invitee.social.invitation.is_some()
    {
        return;
    }
    invitee.social.invitation = Some(Invitation {
        clan: clan_id,
        inviter,
    });
    // The invitation shows the clan from its settings: the client's "listened"
    // clan, as a guest's channel is.
    invitee.write(ClansettingsFull {
        affined: false,
        data,
    });
    invitee.open_main_modal(CLAN_JOIN_INVITE);
}

fn forget_invitation(active: &mut ActivePlayer) -> Option<Invitation> {
    let invitation = active.social.invitation.take()?;
    active.write(crate::clan::cleared(false));
    Some(invitation)
}

fn decline(active: &mut ActivePlayer) {
    forget_invitation(active);
}

/// Accept: the player joins the clan, as a Recruit if the database agrees.
fn accept(active: &mut ActivePlayer) {
    let Some(invitation) = forget_invitation(active) else {
        return;
    };
    if let Some(tx) = &engine().db_tx {
        let _ = tx.send(DbRequest::ClanJoin {
            user37: active.uid().username37(),
            clan: invitation.clan,
            inviter: invitation.inviter,
        });
    }
    let _ = ActivePlayer::close_modal(active, false);
}

/// What the database made of a change `user37` asked for or an invitation they
/// accepted: they and every other member of the clan on this world are told of
/// the clan as it is, and those who left that they are in none.
pub fn apply_edited(user37: u64, edited: ClanEdited) {
    let world = engine_mut();
    let record = edited.clan.as_ref();
    let mut tell = |hash: u64, clan: Option<&ClanRecord>| {
        if let Some(active) = world
            .find_pid_by_user37(hash)
            .and_then(|pid| world.get_player_mut(pid))
        {
            let member = clan.filter(|c| c.members.iter().any(|m| m.name_hash == hash));
            set_clan_settings(active, member);
        }
    };
    // Whoever asked is told, so that a drop-down they changed that did not
    // take goes back.
    tell(user37, record);
    if !edited.applied {
        return;
    }
    if let Some(clan) = record {
        for member in clan.members.iter().filter(|m| m.name_hash != user37) {
            tell(member.name_hash, record);
        }
    }
    for hash in edited.departed.into_iter().filter(|hash| *hash != user37) {
        tell(hash, None);
    }
}
