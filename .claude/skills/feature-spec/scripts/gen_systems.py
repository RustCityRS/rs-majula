#!/usr/bin/env python3
"""Generate docs/spec/647/systems/<system>.toml (the 'systems' category of the 647 feature specs).

One file per system (bank, trade, friends, death, login, ...). For each system it derives, with no
model tokens:
  facts         cache sizes and var scopes (settled), rule sentences from the dated wiki pages and the
                2011 Wayback Game Guide (kbase) pages, merged across sources (settled / single / conflict),
                engine-saved state (unknown until a 2011 source is found)
  interactions  every rs2 handler header, every mes() branch, every (component, op) of the system's
                interfaces, every cache loc/npc op the system owns, and the engine packet handlers

Usage: python3 gen_systems.py [system ...]      (no argument: every system)
Network: the wiki mirror and web.archive.org, one request at a time, cached in ~/.cache/majula-spec/.
"""
import importlib.util
import json
import pathlib
import hashlib
import re
import sys
import time
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib as S  # noqa: E402

_s = importlib.util.spec_from_file_location("gen_spec", HERE / "gen_spec.py")
G = importlib.util.module_from_spec(_s)
_s.loader.exec_module(G)

ROOT, SCRIPTS, C647 = S.ROOT, S.SCRIPTS, S.C647
CD = pathlib.Path.home() / ".cache/majula-spec"
OUT = S.SPEC / "systems"
GEN = "gen_systems.py"
WIKI_URL = "https://wiki.runescape.tylertelis.com/index.php?oldid="

# ---------------------------------------------------------------- the systems
# files: rs2 globs under content/647/scripts. ifaces: if3 names. varp_re: cache var names that belong.
# invs: cache inv names. kb: Wayback kbase slugs. wiki: wiki titles. kw: sentence relevance regex.
# engine: (label, file under rs-engine/src, regex that must match a line there).
# locs/npcs: regexes on op text; a cache loc/npc with a matching op is one of the system's entry points.
SYSTEMS = {
    "bank": dict(
        name="Bank (booths, bankers, tabs, bank PIN, deposit box)", members=False,
        files=["interface_bank/scripts/*.rs2", "_test/scripts/cheats/cheat_bank.rs2"],
        ifaces=["bank_v2_main", "bank_v2_side", "bank_v2_help", "bankpin_main", "bankpin_numbers",
                "bankpin_settings", "bank_deposit_box", "bank_deposit_imp"],
        varp_re=r"^(bank|last_bank|bankpin|bank_tab|bankinsert)", invs=["bank"],
        kb=["controls_banks"], wiki=["Bank", "Bank PIN", "Deposit Box"],
        kw=r"bank|deposit|withdraw|tab|PIN|slot|note",
        engine=[("bank drag and drop swap/insert", "handlers/if_buttond.rs", r"impl ClientGameHandler for")],
        locs=r"^(Use-quickly|Bank|Deposit|Collect)$", npcs=r"^(Bank|Collect)$"),
    "grand_exchange": dict(
        name="Grand Exchange", members=False,
        files=[], ifaces=["exchange_history", "exchange_interface_experts", "exchange_itemsets",
                          "exchange_sand_timer", "exchange_sets_side"],
        varp_re=r"^(ge_|exchange|grandexchange|sm_)", invs=[],
        kb=["controls_the_grand_exchange"], wiki=["Grand Exchange"],
        kw=r"exchange|offer|buy|sell|slot|price|collect",
        engine=[], locs=r"^(Exchange|History|Sets|Collect)$", npcs=r"^(Exchange|History|Sets|Collect)$"),
    "trade": dict(
        name="Player trading (trade, confirm screen, price checker)", members=False,
        files=["interface_trade/scripts/*.rs2"],
        ifaces=["trademain", "tradeside", "tradeconfirm"],
        varp_re=r"^(trade|price)", invs=["tradeoffer"],
        kb=["controls_trading"], wiki=["Trading"],
        kw=r"trade|offer|accept|decline|wealth|coins|slot|inventory",
        engine=[("player right-click ops", "handlers/opplayer.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "duel_arena": dict(
        name="Duel Arena (stake and friendly duels)", members=False,
        files=["minigames/game_duelarena/scripts/*.rs2"],
        ifaces=["duel2_challengeoverlay", "duel2_scoreboard", "duel2_select_type", "duel2_side",
                "duel2_spectator", "duel2_tourn_challengeoverlay"],
        varp_re=r"^(duel|dueloptions)", invs=["dueloffer", "duelwinnings"],
        kb=["combat_duelling"], wiki=["Duel Arena"],
        kw=r"duel|stake|rule|arena|forfeit|obstacle|prayer|magic|ranged|melee|food|drink|weapon|winnings",
        engine=[], locs=r"^(Challenge|Forfeit)$", npcs=None),
    "clan_chat": dict(
        name="Friends Chat and Clan Chat", members=False,
        files=["clan/scripts/*.rs2", "clanchat/scripts/*.rs2", "clansettings/scripts/*.rs2"],
        ifaces=["friendschat", "friendschatsetup", "clan_chat", "clan_info", "clan_setup",
                "clansettings", "clan_join_invite", "clan_noticeboard"],
        varp_re=r"^(clan|friendschat|fc_|cc_)", invs=[],
        kb=["controls_clan_chat", "clan_intro", "clan_setup", "clan_info", "clan_events"],
        wiki=["Friends Chat", "Clan Chat"],
        kw=r"clan|chat|rank|kick|join|channel|owner|enter|lootshare|ban",
        engine=[("join/leave chat packet", "handlers/social.rs", r"ClanJoinchatLeavechat"),
                ("kick from chat packet", "handlers/social.rs", r"ClanKickUser"),
                ("kick from channel packet", "handlers/social.rs", r"ClanchannelKickUser"),
                ("channel ban packet", "handlers/social.rs", r"AffinedClansettingsAddBannedFromChannel"),
                ("friend rank packet", "handlers/social.rs", r"FriendSetRank")],
        locs=None, npcs=None),
    "clans": dict(
        name="Clans (2011 clan system: setup, camp, wars, events)", members=True,
        files=[], ifaces=["clan_start_invite", "clan_keywords", "clan_motif_chooser", "clan_colour",
                          "clan_flag_selection", "clan_voting", "clan_voting_setup", "clanwars_setup",
                          "clancup", "clan_camp_invite_chooser", "clan_camp_tent_invitation"],
        varp_re=r"^clan", invs=[],
        kb=["clans", "clan_credits", "clan_camp", "clan_wars", "clan_recruitment"], wiki=["Clan Chat"],
        kw=r"clan|credit|camp|war|event|rank|member",
        engine=[], locs=None, npcs=None),
    "friends": dict(
        name="Friends list", members=False,
        files=["friend/scripts/*.rs2", "friends/scripts/*.rs2"],
        ifaces=["friends2", "lobbyscreen_pane_friendslist"],
        varp_re=r"^(friend)", invs=[],
        kb=["controls_friends"], wiki=["Friends List"],
        kw=r"friend|list|online|world|add|remove|member|player",
        engine=[("add friend packet", "handlers/social.rs", r"impl ClientGameHandler for FriendListAdd"),
                ("remove friend packet", "handlers/social.rs", r"impl ClientGameHandler for FriendListDel")],
        locs=None, npcs=None),
    "ignore": dict(
        name="Ignore list", members=False,
        files=["ignore/scripts/*.rs2"], ifaces=[], varp_re=r"^ignore", invs=[],
        kb=["controls_friends"], wiki=["Ignore List"],
        kw=r"ignore|list|message|chat|player|add|remove",
        engine=[("add ignore packet", "handlers/social.rs", r"impl ClientGameHandler for IgnoreListAdd"),
                ("remove ignore packet", "handlers/social.rs", r"impl ClientGameHandler for IgnoreListDel")],
        locs=None, npcs=None),
    "private_chat": dict(
        name="Private chat (private messages)", members=False,
        files=[], ifaces=["pmchat", "pmsetup"], varp_re=r"^(option_pm|pm_|privatechat)", invs=[],
        kb=["controls_friends", "controls_chat"], wiki=["Friends List", "Chat"],
        kw=r"private|message|pm|friend|online|offline|chat|status",
        engine=[("private message packet", "handlers/message_private.rs", r"impl ClientGameHandler for MessagePrivate")],
        locs=None, npcs=None),
    "public_chat": dict(
        name="Public chat, chat modes and chat effects", members=False,
        files=["interface_chat/scripts/chat.rs2", "chatalerts/scripts/*.rs2", "_test/scripts/cheats/cheat_chat.rs2"],
        ifaces=["chat1", "chat2", "chat3", "chat4", "chatdefault", "chattop"],
        varp_re=r"^(option_(chat|public|trade|filter|assist)|chat|publicchat|tradechat)", invs=[],
        kb=["controls_chat", "controls_options"], wiki=["Chat"],
        kw=r"chat|public|colour|effect|flash|scroll|wave|shake|slide|filter|swear|mode|hide|friends|off|on",
        engine=[("public message packet", "handlers/message_public.rs", r"impl ClientGameHandler for MessagePublic"),
                ("chat mode packet", "handlers/chat_setmode.rs", r"impl ClientGameHandler for"),
                ("quick chat packet", "handlers/message_quickchat.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "report_abuse": dict(
        name="Report abuse", members=False,
        files=[], ifaces=["lobbyscreen_report_abuse_stage1", "lobbyscreen_report_abuse_stage1_namelist",
                          "lobbyscreen_report_abuse_stage2", "lobbyscreen_report_abuse_ignore"],
        varp_re=r"^(report|abuse)", invs=[],
        kb=["how_do_i_report_abuse", "Bans_and_mutes"], wiki=["Report Abuse"],
        kw=r"report|abuse|mute|ban|rule|offence|offense|jmod|moderator|evidence",
        engine=[("snapshot packet", "handlers/send_snapshot.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "death": dict(
        name="Death (items kept, grave, respawn, skulls)", members=False,
        files=["player/scripts/death.rs2", "player/scripts/drop.rs2", "skill_combat/scripts/pvp/pk_skull.rs2",
               "deathkeep/scripts/*.rs2", "gravestone/scripts/*.rs2"],
        ifaces=["deathkeep_info", "deathkeep_select", "deathkeep_tutorial", "gravestone_plaque", "gravestone_shop"],
        varp_re=r"^(death|gravestone|pk_skull|grave|respawn|deathkeep)", invs=["deathkeep"],
        kb=["death_in_runescape"], wiki=["Death", "Items Kept on Death", "Gravestone", "Skull"],
        kw=r"death|die|dead|kept|keep|lose|protect|skull|respawn|grave|reclaim|item|spawn",
        engine=[], locs=r"^Pay-respects$", npcs=r"^Reclaim$"),
    "login": dict(
        name="Login", members=False,
        files=["login_logout/scripts/login.rs2", "login_logout/scripts/character_creation.rs2",
               "login_logout/scripts/switch_window_mode.rs2"],
        ifaces=[], varp_re=r"^(login|lastlogin|welcome)", invs=[],
        kb=["health_amp_safety"], wiki=["Combat"],
        kw=r"login|log in|welcome|world|message|account|lobby|reconnect",
        engine=[("login packet / player spawn", "phases/login.rs", r"fn ")],
        locs=None, npcs=None),
    "logout": dict(
        name="Logout (including the combat logout timer)", members=False,
        files=["login_logout/scripts/logout.rs2", "login_logout/combat_preventlogout.rs2",
               "login_logout/scripts/combat_preventlogout.rs2"],
        ifaces=[], varp_re=r"^(logout|lastcombat)", invs=[],
        kb=["health_amp_safety", "death_in_runescape"], wiki=["Combat"],
        kw=r"log out|logout|combat|ten seconds|seconds|idle|disconnect|lobby|wait",
        engine=[("logout", "active_player.rs", r"pub fn logout"),
                ("logout phase", "phases/logout.rs", r"pub\(crate\) fn logouts"),
                ("idle timer", "handlers/idle_timer.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "lobby": dict(
        name="Lobby", members=False,
        files=[], ifaces=["lobbyscreen", "lobbyscreen_pane_clanchat", "lobbyscreen_pane_friendschat",
                          "lobbyscreen_pane_friendslist", "lobbyscreen_pane_options",
                          "lobbyscreen_pane_playerinfo",
                          "lobby_message_of_the_week"],
        varp_re=r"^lobby", invs=[], kb=[], wiki=["RuneScape Lobby"],
        kw=r"lobby|world|play|message|option|select|log in|membership",
        engine=[("world list fetch", "handlers/worldlist_fetch.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "options": dict(
        name="Options (display, audio, chat, controls)", members=False,
        files=["interface_options/scripts/*.rs2"],
        ifaces=["options", "options_firstrun", "graphics_options", "graphics_options_client",
                "graphics_options_advanced_client", "graphics_confirm", "sound_options"],
        varp_re=r"^(option_|opt_|graphics|sound|brightness|mouse|aid|chatfilter)", invs=[],
        kb=["controls_options", "controls_display_options"], wiki=["Options"],
        kw=r"option|setting|brightness|volume|mouse|chat|screen|display|detail|toggle|on|off|accept aid|buttons",
        engine=[], locs=None, npcs=None),
    "music_player": dict(
        name="Music player", members=False,
        files=["music/scripts/*.rs2"], ifaces=["music_v3"],
        varp_re=r"^(music|playlist)", invs=[],
        kb=[], wiki=["Music Player"],
        kw=r"music|track|unlock|play|loop|volume|area|list|auto|manual|shuffle",
        engine=[], locs=None, npcs=None),
    "emotes": dict(
        name="Emotes", members=False,
        files=["interface_controls/scripts/player_controls.rs2"], ifaces=["emotes"],
        varp_re=r"^(emote|lost_tribe|sos_emote|hw07|swept2|easter|hw10|xmas)", invs=[],
        kb=[], wiki=["Emotes"],
        kw=r"emote|unlock|requirement|quest|level|skill cape|complete|available|members",
        engine=[], locs=None, npcs=None),
    "run_energy": dict(
        name="Run energy (running, resting, weight)", members=False,
        files=["player/scripts/run.rs2"], ifaces=["topstat_run"],
        varp_re=r"^(option_run|runenergy|run_)", invs=[],
        kb=["controls_movement"], wiki=["Energy"],
        kw=r"energy|run|rest|weight|agility|drain|restore|percent|%|stamina|tick|second|minute",
        engine=[("run energy update", "active_player.rs", r"pub fn update_runenergy")],
        locs=None, npcs=None),
    "equipment": dict(
        name="Equipment (worn items, equipment screen, price checker)", members=False,
        files=["player/scripts/equip.rs2"], ifaces=["equip_screen2", "wornitems", "inventory_wear2"],
        varp_re=r"^(equip|worn|pricechecker)", invs=["worn"],
        kb=["controls_inventory"], wiki=["Equipment"],
        kw=r"equip|wear|wield|worn|remove|slot|requirement|level|bonus|weight|two-handed|shield",
        engine=[], locs=None, npcs=None),
    "inventory": dict(
        name="Inventory (use, drop, examine, move)", members=False,
        files=["player/scripts/inventory.rs2"], ifaces=["inventory"],
        varp_re=r"^(inventory|inv_)", invs=["inv"],
        kb=["controls_inventory"], wiki=["Inventory"],
        kw=r"inventory|item|drop|use|examine|slot|stack|28|full|carry|move|swap|destroy",
        engine=[("drag and drop in inventory", "handlers/if_buttond.rs", r"impl ClientGameHandler for"),
                ("use item on item", "handlers/opheldu.rs", r"impl ClientGameHandler for"),
                ("held item op", "handlers/opheld.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "notes": dict(
        name="Notes", members=False,
        files=[], ifaces=["notes"], varp_re=r"^note", invs=[],
        kb=["controls_notes_and_objectives"], wiki=[],
        kw=r"note|text|write|colour|delete|sticky",
        engine=[], locs=None, npcs=None),
    "assist": dict(
        name="Assist system (request assist, accept aid, 3-hour xp cap)", members=False,
        files=["assist/scripts/*.rs2"], ifaces=["assister_interface"],
        varp_re=r"assist|^option_.*aid|^aid", invs=[],
        kb=["controls_assist"], wiki=["Assist System", "Assist"],
        kw=r"assist|aid|xp|experience|three hours|3 hours|cap|request|accept|skill|trade",
        engine=[], locs=None, npcs=None),
    "world_switcher": dict(
        name="World switcher (world list, themed and PvP worlds, world map view)", members=False,
        files=[], ifaces=["logout", "lobbyscreen_pane_worldselect"], varp_re=r"^(world|logout)", invs=[],
        kb=["themed_worlds", "pvp_worlds", "controls_world_map_view"], wiki=["World", "Worlds"],
        kw=r"world|switch|themed|pvp|members|free|population|activity|language|flag|map|log out",
        engine=[("world list fetch", "handlers/worldlist_fetch.rs", r"impl ClientGameHandler for")],
        locs=None, npcs=None),
    "xp_counter": dict(
        name="XP counter (minimap xp orb, stats tab ops and targets)", members=False,
        files=["player/scripts/xp.rs2"], ifaces=["stats", "toplevel", "toplevel_fullscreen"],
        varp_re=r"^(xp_counter|xpx2|xp_|stats_|target)", invs=[],
        kb=["controls_statistics"], wiki=["XP Counter", "Experience", "Statistics"],
        kw=r"xp|experience|counter|orb|total|target|level|reset|toggle|skill|stat",
        engine=[], locs=None, npcs=None),
    "minimap_orbs": dict(
        name="Minimap orbs (hitpoints, prayer, run, summoning)", members=False,
        files=["skill_prayer/scripts/prayer.rs2"],
        ifaces=["topstat_hitpoints", "topstat_prayer", "summoning_side", "topstat_lore"],
        varp_re=r"^(quickprayer|prayer_quick|option_run|lore_|summoning_|familiar_leftclick|topstat)", invs=[],
        kb=["controls_minimap", "controls_prayer", "controls_summoning"], wiki=["Quick-prayers", "Quick Prayers", "Summoning", "Minimap"],
        kw=r"orb|quick|prayer|cure|poison|run|rest|summon|familiar|call|dismiss|left-click|hitpoints",
        engine=[], locs=None, npcs=None),
    "wilderness_pvp": dict(
        name="Wilderness and PvP (skulls, items kept, PvP worlds)", members=False,
        files=["player/scripts/death.rs2", "player/scripts/drop.rs2", "skill_combat/scripts/pvp/pk_skull.rs2"],
        ifaces=[], varp_re=r"^(pk_skull|skull|wilderness|pvp)", invs=[],
        kb=["pvp_wilderness", "wilderness", "wilderness_getting_started", "pvp_worlds"],
        wiki=["Skull", "Items Kept on Death", "Wilderness"],
        kw=r"skull|wilderness|pvp|protect item|kept|keep|lose|drop|killer|attack|level|combat|three|1 item|items",
        perms=[("skulled-no-protect", "Items kept on death when skulled without Protect Item"),
               ("skulled-protect", "Items kept on death when skulled with Protect Item"),
               ("unskulled-no-protect", "Items kept on death when not skulled and without Protect Item"),
               ("unskulled-protect", "Items kept on death when not skulled and with Protect Item")],
        engine=[], locs=None, npcs=None),
    "quest_journal": dict(
        name="Quest journal (quest list, filters, hide completed)", members=False,
        files=["general/scripts/quest_list.rs2", "general/scripts/quests.rs2", "player/scripts/quest_journal.rs2"],
        ifaces=["questlist_v4"], varp_re=r"^(quest_list|questlist|quest_filter|quest_hide|qp)", invs=[],
        kb=["quests0", "the_questhelp_system", "controls_quests"], wiki=["Quest", "Quests", "Quest Journal"],
        kw=r"quest|journal|filter|hide|completed|started|not started|points|colour|red|yellow|green",
        engine=[], locs=None, npcs=None),
    "poh_options": dict(
        name="Player-owned house options", members=True,
        files=[], ifaces=["poh_house_options"], varp_re=r"^(poh|house)", invs=[],
        kb=["controls_house_options"], wiki=["Player-owned house", "House Options"],
        kw=r"house|poh|option|portal|build|mode|door|teleport|expel|renderer|viewer",
        engine=[], locs=None, npcs=None),
    "price_checker": dict(
        name="Price checker", members=False,
        files=[], ifaces=["trade_pricechecker", "trade_pricechecker_side"], varp_re=r"^price", invs=[],
        kb=[], wiki=["Price checker", "Price Checker", "Trading"],
        kw=r"price|check|total|value|item|add|remove|coins|worth",
        engine=[], locs=r"^Price-check$", npcs=None),
    "skill_guide": dict(
        name="Skill guide (stats tab skill guides)", members=False,
        files=["player/scripts/skill_guide.rs2"], ifaces=["skill_guide_v2"], varp_re=r"^skill_guide", invs=[],
        kb=["controls_statistics"], wiki=["Skills", "Skill Guide"],
        kw=r"guide|skill|level|unlock|menu|tab|subsection|members",
        engine=[], locs=None, npcs=None),
}

# ---------------------------------------------------------------- sources: wiki and Wayback kbase
_wiki_mem, _kb_mem = {}, {}


def wiki(title):
    if title not in _wiki_mem:
        try:
            _wiki_mem[title] = G.wiki_page(title)
        except Exception as e:  # mirror down or title unknown: the system just has fewer sources
            print(f"  wiki {title}: {e}", file=sys.stderr)
            _wiki_mem[title] = None
    return _wiki_mem[title]


def kbase(slug):
    """The 2011 Game Guide page (Wayback). Cached; one request per page, serial."""
    if slug in _kb_mem:
        return _kb_mem[slug]
    f = CD / f"kbase-{slug}.json"
    d = None
    if f.exists():
        d = json.loads(f.read_text())
    else:
        cdx = CD / "kbase-cdx-2011.json"
        idx = {u.split("/guid/")[1]: ts for ts, u, st in json.loads(cdx.read_text())[1:]
               if st == "200" and "?" not in u and "/guid/" in u}
        if slug in idx:
            ts = idx[slug]
            u = f"http://web.archive.org/web/{ts}id_/http://www.runescape.com/kbase/guid/{slug}"
            try:
                t = urllib.request.urlopen(u, timeout=60).read().decode("utf8", "replace")
                t = re.sub(r"(?s)<(script|style).*?</\1>", " ", t)
                t = re.sub(r"<[^>]+>", " ", t)
                t = re.sub(r"&amp;", "&", t)
                t = re.sub(r"&#?\w+;", " ", t)
                t = re.sub(r"\s+", " ", t)
                i = t.find("Location:")
                d = dict(slug=slug, ts=ts, text=t[i:] if i >= 0 else t,
                         url=f"https://web.archive.org/web/{ts}/http://www.runescape.com/kbase/guid/{slug}")
                f.write_text(json.dumps(d))
                time.sleep(1)
            except Exception as e:
                print(f"  kbase {slug}: {e}", file=sys.stderr)
    _kb_mem[slug] = d
    return d


RULE = re.compile(r"\d|cannot|can't|can not|only|maximum|minimum|limit|must|never|unable|always|"
                  r"at most|at least|no more|not allowed|requires?|will not|won't|unlock|free|members", re.I)


# a sentence that leans on the one before it ("This means ...", "However ...") keeps that one with it,
# or it loses its subject or condition (the KB's 34 quest point trade cap is for free worlds only)
ANAPHOR = re.compile(r"^(This|That|These|Those|It|Its|They|Their|Them|Such|However|But|Also|Otherwise|Instead)\b")
MARKUP = re.compile(r"\{\{|\}\}|style=|class=|\w+=\"|<span|<div|\{\|")


def sentences(text, paragraphs=True):
    """paragraphs=False: the text was cut into one sentence per line, so a line break is no paragraph."""
    out, prev = [], None
    for raw in re.split(r"[\n\r]+", text):
        if paragraphs:
            prev = None  # a new paragraph never leans on the last one
        if raw.lstrip().startswith(("|", "!", "{|")):  # table cells: a row fragment has no subject
            continue
        line = raw.strip(" *#:|!-")
        for s in re.split(r"(?<=[.!?])\s+(?=[A-Z\"'(])", line):
            s = s.strip()
            if MARKUP.search(s):
                prev = None
                continue
            full = f"{prev} {s}" if prev and ANAPHOR.match(s) else s
            if 25 <= len(s) and len(full) <= 480 and not s.startswith(("[[Category", "==")):
                out.append(full)
            # a chain ("X. However A. However B.") keeps X, not just A
            prev = full if prev and ANAPHOR.match(s) else s
    return out


def tokens(s):
    return set(re.findall(r"[a-z0-9]+", s.lower())) - {"the", "a", "an", "of", "to", "and", "is", "in", "you", "your", "it", "that", "can", "be", "will"}


def numbers(s):
    return set(re.findall(r"\d+", s))


def corpus(cfg):
    """[(source_id, source_dict, sentence)] from the system's wiki and kbase pages."""
    srcs, sents = {}, []
    for t in cfg["wiki"]:
        p = wiki(t)
        if not p:
            continue
        title, revid, date, text = p
        sid = "wiki-" + re.sub(r"[^a-z0-9]+", "-", title.lower()).strip("-")
        srcs[sid] = dict(kind="wiki", ref=f"{title}, revid {revid}", date=date, url=WIKI_URL + str(revid))
        for s in sentences(_current_sections(_strip_keep_lines(text))):
            sents.append((sid, s))
    for slug in cfg["kb"]:
        d = kbase(slug)
        if not d:
            continue
        sid = "kb-" + slug.lower().replace("_", "-")
        ts = d["ts"]
        srcs[sid] = dict(kind="wayback", ref=f"RuneScape Game Guide: {slug}", date=f"{ts[:4]}-{ts[4:6]}-{ts[6:8]}", url=d["url"])
        for s in sentences(re.sub(r" \* ", "\n* ", re.sub(r"\s+", " ", d["text"])).replace(". ", ".\n"), paragraphs=False):
            if not KB_CHROME.search(s):  # site menus, search form and footer, not game text
                sents.append((sid, s))
    return srcs, sents


KB_CHROME = re.compile(r"Search for:|copyright|Jagex Ltd|Search Tips|Player Submissions Game Guide", re.I)


# Wiki sections that describe the past, bugs or other games, not how the game works in May 2011.
OLD_SECTION = re.compile(r"\b(trivia|bugs?|glitch(es)?|updates?|history|origins?|overhauls?|classic|removed|see also|"
                         r"references?|external links|gallery|changes|old|previous|known issues)\b", re.I)


def _current_sections(text):
    """Drop lines under OLD_SECTION headings and lists introduced by 'have been fixed'."""
    out, skip, depth, fixed = [], False, 0, False
    for line in text.split("\n"):
        m = re.match(r"^(=+)\s*(.*?)\s*=+\s*$", line)
        if m:
            d = len(m.group(1))
            if skip and d > depth:
                continue
            skip, depth, fixed = bool(OLD_SECTION.search(m.group(2))), d, False
            out.append(line)
            continue
        if re.search(r"(have|has) been fixed|were fixed|following (have|has) been", line, re.I):
            fixed = True
        if skip or fixed:
            continue
        out.append(line)
    return "\n".join(out)


def _strip_keep_lines(text):
    """strip_wiki collapses newlines; keep them so bullets and table rows stay separate sentences."""
    text = re.sub(r"(?s)<!--.*?-->", "", text)
    text = re.sub(r"(?s)<ref[^>/]*>.*?</ref>|<ref[^>]*/>", "", text)  # footnotes glue onto the sentence before them
    return "\n".join(G.strip_wiki(l) for l in text.split("\n"))


def rule_facts(cfg, sents, limit=40):
    """Rule sentences, merged across sources: [(claim, [(sid, sentence)...])]."""
    kw = re.compile(cfg["kw"], re.I)
    cand = [(sid, s) for sid, s in sents if RULE.search(s) and kw.search(s)]
    groups = []
    for sid, s in cand:
        t = tokens(s)
        for g in groups:
            gt = g["t"]
            if len(t & gt) / max(1, len(t | gt)) >= 0.5:
                g["items"].append((sid, s))
                break
        else:
            groups.append(dict(t=t, items=[(sid, s)]))
    groups.sort(key=lambda g: (-len({i[0] for i in g["items"]}), -len(g["items"][0][1] and numbers(g["items"][0][1]))))
    return [g["items"] for g in groups[:limit]]


# ---------------------------------------------------------------- rs2 parsing
HDR = re.compile(r"^\[([a-z_0-9]+),([^\]]+)\]")
COND = re.compile(r"^\s*(?:\}\s*)?(?:else\s+)?if\s*\((.*)\)\s*\{?\s*(?://.*)?$")
MES = re.compile(r'\b(mes|~mesbox|~objbox|~chatnpc|~chatplayer|~mesbox)\s*\(\s*("(?:[^"\\]|\\.)*")')
SKIP_TRIG = {"proc", "label", "clientscript"}


def rs2_files(cfg):
    out = []
    for g in cfg["files"]:
        out += sorted(SCRIPTS.glob(g))
    return [p for p in out if p.is_file()]


def parse_rs2(p):
    """Yield dicts: kind 'header' or 'mes' with file line numbers."""
    rel = p.relative_to(ROOT)
    cur, cond = None, ""
    items = []
    for n, line in enumerate(p.read_text(errors="replace").splitlines(), 1):
        m = HDR.match(line)
        if m:
            cur, cond = (m.group(1), m.group(2)), ""
            if m.group(1) not in SKIP_TRIG:
                items.append(dict(kind="header", trig=m.group(1), subj=m.group(2), at=f"{rel}:{n}", line=n))
        c = COND.match(line)
        if c:
            cond = c.group(1).strip()
        mm = re.search(r'\bmes\s*\(\s*("(?:[^"\\]|\\.)*")', line)
        if mm and cur:
            try:
                text = json.loads(mm.group(1))
            except Exception:
                text = mm.group(1).strip('"')
            items.append(dict(kind="mes", trig=cur[0], subj=cur[1], at=f"{rel}:{n}", line=n, text=text, cond=cond))
    return items


# ---------------------------------------------------------------- if3 parsing
def parse_if3(name):
    p = C647 / "interfaces" / f"{name}.if3"
    if not p.exists():
        return []
    comps, cur, last_id = [], None, ""
    for n, line in enumerate(p.read_text(errors="replace").splitlines(), 1):
        if line.startswith("// ") and re.match(r"// \d+:\d+", line):
            last_id = line[3:].strip()
        elif line.startswith("[") and line.rstrip().endswith("]"):
            cur = dict(name=line.strip()[1:-1], id=last_id, ops={}, line=n, tip="")
            comps.append(cur)
        elif cur is not None:
            m = re.match(r"op(\d+)=(.*)", line)
            if m and m.group(2).strip():
                cur["ops"][int(m.group(1))] = m.group(2).strip()
            m = re.search(r'addtooltip\([^"]*"([^"]+)"', line)
            if m:
                cur["tip"] = m.group(1)
    return comps


# ---------------------------------------------------------------- matching ops to 2011 text
STOP = {"the", "a", "an", "of", "to", "and", "is", "in", "on", "your", "all", "this", "that", "for", "with", "it"}


# A component whose name says which list or chat it belongs to only takes a sentence that says the same
# (in the sentence or the source page title). Without this, "Report abuse" on the clan chat pane took the
# Friends section's sentence, and the ignore list's Delete took the friends list's.
CTX = [(r"friendschat|friends_chat", r"friends? chat"), (r"clanchat|clan_|^clan", r"clan"),
       (r"ignore", r"ignore"), (r"friendslist|friends_list", r"friends? list|friend"),
       (r"opt_talk|_talk", r"talk"), (r"opt_enter|_enter", r"enter|join"), (r"opt_kick|_kick", r"kick"),
       (r"^tradeconfirm", r"confirm|second (trade )?(screen|window)|final")]


def ctx_ok(name, sid, s):
    hay = (sid.replace("-", " ") + " " + s).lower()
    for pat, need in CTX:
        if re.search(pat, name) and not re.search(need, hay):
            return False
    return True


def find_outcome(op, sents, ctx=None):
    """A sentence naming this op: the op text quoted, or (multi-word) all its content words."""
    low = op.lower()
    words = [w for w in re.findall(r"[a-z0-9]+", low) if w not in STOP]
    if not words or len(op) < 3:
        return None
    best = None
    for sid, s in sents:
        if ctx and not ctx_ok(ctx, sid, s):
            continue
        sl = s.lower()
        if re.search(r"(?<![a-z])" + re.escape(low) + r"(?![a-z])", sl) and (len(words) > 1 or f'"{low}' in sl or f"'{low}" in sl or f"{low}'" in sl or f"{low}\"" in sl):
            return sid, s
        if len(words) >= 2 and all(re.search(r"\b" + re.escape(w) + r"\b", sl) for w in words) and not best:
            best = (sid, s)
    return best


# ---------------------------------------------------------------- writer with alternatives
class W(S.SpecWriter):
    def __init__(self, *a, **k):
        super().__init__(*a, **k)
        self.alts = {}

    def conflict(self, eid, section, claim, alts, **kw):
        sids = sorted({s for _, ss in alts for s in ss})
        eid = self.fact(eid, section, claim, sids, "conflict", **kw)
        self.alts[eid] = alts
        return eid

    def text(self):
        t = super().text()
        if not self.alts:
            return t
        # alternatives are sub-tables of the fact that precedes them
        out, cur = [], None
        for blk in re.split(r"(?m)^(?=\[\[)", t):
            out.append(blk)
            m = re.match(r'\[\[facts\]\]\nid = "([^"]+)"', blk)
            if m and m.group(1) in self.alts:
                for claim, ss in self.alts[m.group(1)]:
                    out.append(f"[[facts.alternatives]]\nclaim = {S.toml_str(claim)}\nsources = {S._val(ss)}\n\n")
        return "".join(out)


def esc_id(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")[:60]


def gen(sysid, cfg, review):
    fid = f"system-{sysid.replace('_', '-')}"
    w = W(fid, cfg["name"], "system", cfg["members"], GEN)
    srcs, sents = corpus(cfg)
    for sid, d in srcs.items():
        w.source(sid, d.pop("kind"), **d)
    used_src = set()

    def srcpair(sid):
        used_src.add(sid)
        return sid

    # ---- facts: cache sizes and scopes
    for inv in cfg["invs"]:
        b = S.cache("inv").get(inv)
        if not b:
            continue
        size, scope = b.get("size", "?"), b.get("scope", "temp")
        sid = w.source(f"cache-inv-{inv}", "cache", ref=f"inv:{inv}")
        w.fact(f"inv-{inv}-size", "stats", f"Inventory '{inv}' holds {size} slots{', stacks all items' if b.get('stackall') == 'yes' else ''}.",
               [sid], "settled", impl=S.cache_ref("inv", inv))
        w.fact(f"inv-{inv}-scope", "persistence",
               f"Inventory '{inv}' is saved over logout." if scope == "perm" else f"Inventory '{inv}' is not saved over logout (scope {scope}).",
               [sid], "settled", impl=S.cache_ref("inv", inv))
    # a dated page giving a different slot count for a cache inv is a conflict (cache vs page)
    for inv in cfg["invs"]:
        b = S.cache("inv").get(inv)
        if not b or not b.get("size"):
            continue
        for sid, s in sents:
            if re.search(r"\b" + re.escape(inv) + r"\b|\bbank\b" if inv == "bank" else re.escape(inv), s, re.I) and re.search(r"slots|spaces", s, re.I):
                nums = {x.replace(",", "") for x in re.findall(r"\d[\d,]*", s)}
                if nums and b.get("size") not in nums and any(int(x) >= 9 for x in nums if x.isdigit()):
                    w.conflict(f"inv-{inv}-size-vs-{sid}", "stats", f"Slot count of '{inv}': cache says {b.get('size')}, {sid} says: {s}",
                               [(f"Inventory '{inv}' holds {b.get('size')} slots (cache size={b.get('size')}).", [f"cache-inv-{inv}"]), (s, [sid])],
                               needs="which count 2011 used; the cache is the client's own data, a dated recording would settle it")
                    break
    vre = re.compile(cfg["varp_re"]) if cfg["varp_re"] else None
    nvar = 0
    if vre:
        for kind in ("varp", "varpbit", "varc"):
            for k, b in S.cache(kind).items():
                if not vre.search(k):
                    continue
                if kind == "varpbit":
                    base = b.get("basevar", "")
                    pb = S.cache("varp").get(base)
                    perm = bool(pb and pb.get("scope") == "perm")
                    where = f"bits {b.get('startbit')}-{b.get('endbit')} of {base}"
                else:
                    perm = b.get("scope") == "perm"
                    where = kind
                if kind == "varc":
                    perm = False
                sid = w.source(f"cache-{kind}-{k}", "cache", ref=f"{kind}:{k}")
                w.fact(f"var-{kind}-{k}", "persistence",
                       f"{kind} '{k}' ({where}) is {'saved over logout (scope=perm)' if perm else 'not saved over logout (no scope=perm; resets on login)'}.",
                       [sid], "settled", impl=S.cache_ref(kind, k))
                nvar += 1
                if nvar >= 120:
                    break

    # ---- facts: rule sentences from 2011 pages
    for items in rule_facts(cfg, sents):
        bysrc = {}
        for sid, s in items:
            bysrc.setdefault(sid, s)
        ids = list(bysrc)
        first = bysrc[ids[0]]
        # id from the sentence text, not its position, so dropping one rule does not orphan the checks of the rest
        rid = "rule-" + hashlib.sha1(first.encode()).hexdigest()[:8]
        kinds = {w_k["kind"] for w_k in w.sources if w_k["id"] in ids}
        if len(ids) >= 2 and len({tuple(sorted(numbers(s))) for s in bysrc.values()}) > 1 and any(numbers(s) for s in bysrc.values()):
            alts = [(f"{s}", [sid]) for sid, s in bysrc.items()]
            w.conflict(rid, "other", f"Sources disagree on: {first}", alts,
                       needs="a dated recording or the cache to say which number 2011 used")
        elif len(kinds) >= 2:
            w.fact(rid, "other", first, ids, "settled",
                   note="; ".join(f"{sid}: {s}" for sid, s in list(bysrc.items())[1:]))
        else:
            w.fact(rid, "other", first, ids[:1], "single",
                   needs="a second dated source (recording, RuneHQ, or the cache) to settle it")

    for pid, ptxt in cfg.get("perms", []):
        w.fact(f"perm-{pid}", "other", ptxt + ".", [], "unknown",
               needs="a dated 2011 page or recording stating this case; the pages found give the rule only in general terms")

    # ---- interactions: rs2 handlers and mes branches
    h = S.handlers()
    covered = set()
    ops_done = {}
    ifc_ops = []
    for iface in cfg["ifaces"]:
        for c in parse_if3(iface):
            for opn, opt in sorted(c["ops"].items()):
                if not opt.strip() or opt.strip().isdigit():
                    continue  # blank, or a numbered placeholder op that a cs2 fills in (chatdefault lines)
                ifc_ops.append((iface, c, opn, opt))
    for iface, c, opn, opt in ifc_ops:
        subj = f"{iface}:{c['name']}"
        impl = None
        for trig in (f"if_button{opn}", "if_button", f"inv_button{opn}", "inv_button", f"if_buttond", f"inv_buttond"):
            impl = h.exact(trig, subj)
            if impl:
                covered.add((trig, subj))
                break
        out = find_outcome(opt, sents, ctx=f"{iface}:{c['name']}".lower())
        eid = f"if-{iface}-{c['name']}-op{opn}"
        elem = f"interface:{iface}:{c['name']}"
        action = f'click "{opt}" (op{opn}) on {iface}:{c["name"]}' + (f' [{c["id"]}]' if c["id"] else "")
        note = f"interfaces/{iface}.toml owns the component; tooltip: {c['tip']}" if c["tip"] else f"interfaces/{iface}.toml owns the component"
        kw = dict(impl=impl) if impl else dict(impl_gap=f"no [if_button{opn},{subj}] or [if_button,{subj}] handler; the client shows the op and the server does nothing")
        if out:
            sid = out[0]
            w.interaction(eid, elem, action, out[1], [sid], "single", note=note,
                          needs="a second dated source (recording or the cache) to settle the outcome", **kw)
        else:
            w.interaction(eid, elem, action, "unknown", [], "unknown", note=note,
                          needs="a 2011 recording or page showing what this click did", **kw)

    seen_mes, zones = set(), {}
    for p in rs2_files(cfg):
        for it in parse_rs2(p):
            key = (it["trig"], it["subj"])
            if it["kind"] == "header":
                if key in covered:
                    continue
                if it["trig"] in ("mapzone", "mapzoneexit", "mapzone_enter", "mapzone_exit"):
                    zones.setdefault(it["trig"], []).append(it)
                    continue
                eid = f"h-{it['trig']}-{esc_id(it['subj'])}"
                w.interaction(eid, f"handler:{it['subj']}", f"[{it['trig']},{it['subj']}]",
                              "unknown", [], "unknown", impl=it["at"],
                              note="our handler; the 2011 behaviour is not yet sourced",
                              needs="a 2011 source or recording showing this action")
            else:
                if it["at"] in seen_mes:
                    continue
                seen_mes.add(it["at"])
                out = find_outcome(it["text"], sents) if len(it["text"]) > 12 else None
                low = it["text"].lower().strip(" .")
                hit = None
                for sid, s in sents:
                    if low and low in s.lower():
                        hit = (sid, s)
                        break
                eid = f"mes-{p.stem}-{it['line']}"
                act = f"branch in [{it['trig']},{it['subj']}]" + (f" when {it['cond']}" if it["cond"] else "")
                note = f'our message: "{it["text"]}"'
                if hit:
                    w.interaction(eid, f"handler:{it['subj']}", act, hit[1], [hit[0]], "single", impl=it["at"], note=note,
                                  needs="a second dated source to settle the wording")
                else:
                    w.interaction(eid, f"handler:{it['subj']}", act, "unknown", [], "unknown", impl=it["at"], note=note,
                                  needs="a 2011 source for this message or branch")

    for trig, its in zones.items():
        w.interaction(f"zones-{trig}", f"handler:{trig}", f"walking into or out of one of {len(its)} map zones runs [{trig},<zone>]",
                      "unknown", [], "unknown", impl=its[0]["at"],
                      note=f"{len(its)} zone handlers, first {its[0]['subj']} to last {its[-1]['subj']}; each sets the area's track",
                      needs="the 2011 track for each zone (a dated recording or the music page)")

    # ---- interactions: cache locs and npcs the system owns
    for kind, rx, trigfmt in (("loc", cfg["locs"], "oploc"), ("npc", cfg["npcs"], "opnpc")):
        if not rx:
            continue
        r = re.compile(rx)
        n = 0
        for k, b in S.cache(kind).items():
            for opn, opt in b.ops("op").items():
                if r.search(opt):
                    n += 1
                    if n > 200:
                        break
                    impl = h.find(f"{trigfmt}{opn}", k, b.get("category"))
                    sid = w.source(f"cache-{kind}-{k}", "cache", ref=f"{kind}:{k}")
                    w.interaction(f"{kind}-{k}-op{opn}", f"{kind}:{k}", f'{opn}: "{opt}"',
                                  "The op is present in the 2011 cache.", [sid], "settled",
                                  note=f"cache confirms the op exists; what 2011 did on it needs a source",
                                  **(dict(impl=impl) if impl else dict(impl_gap=f"no [{trigfmt}{opn},{k}] handler or category/default handler")))

    # ---- interactions: engine packet handlers
    for label, fn, rx in cfg["engine"]:
        path = ROOT / "rs-engine/src" / fn
        if not path.exists():
            continue
        for n, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
            if re.search(rx, line):
                w.interaction(f"engine-{esc_id(label)}", f"engine:{label}", label,
                              "unknown", [], "unknown", impl=f"rs-engine/src/{fn}:{n}",
                              note="Rust engine handler; the 2011 behaviour is not yet sourced",
                              needs="a 2011 source or recording of this behaviour")
                break
    return w


def lodestones():
    w = W("system-lodestones", "Lodestone network (not in May 2011)", "system", False, GEN)
    w.source("cache-loc-lodestone", "cache", ref="loc:lodestone_puzzle_red") if "lodestone_puzzle_red" in S.cache("loc") else None
    locs = [k for k, b in S.cache("loc").items() if "lodestone" in (b.get("name") or "").lower()]
    srcs = []
    if locs:
        srcs = [w.source(f"cache-loc-{locs[0]}", "cache", ref=f"loc:{locs[0]}")]
    w.fact("not-in-2011", "other",
           "The lodestone network (home teleport to lodestones, the Lodestone Network teleport) did not exist in May 2011. "
           "It arrived in a later update; the wiki mirror has no 'Lodestone Network' or 'Home Teleport' page on or before 2011-05-23, "
           "and the cache holds only the coloured puzzle lodestone locs.",
           srcs, "settled" if srcs else "unknown",
           note="cache locs matching 'lodestone': " + ", ".join(locs[:12]) if locs else "no lodestone loc in the cache",
           needs=None if srcs else "a dated source on the lodestone network")
    return w


def main():
    names = sys.argv[1:] or list(SYSTEMS) + ["lodestones"]
    OUT.mkdir(parents=True, exist_ok=True)
    review = []
    for n in names:
        w = lodestones() if n == "lodestones" else gen(n, SYSTEMS[n], review)
        p = OUT / f"{n}.toml"
        wrote = w.write(p)
        print(f"{n}: {len(w.facts)} facts, {len(w.interactions)} interactions {'' if wrote else '(hand-written, skipped)'}")


if __name__ == "__main__":
    main()
