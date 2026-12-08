#!/usr/bin/env python3
"""Generate 647 specs for spells, prayers and combat systems.

  python3 .claude/skills/feature-spec/scripts/gen_spells.py [spells|prayers|combat|all]

Writes (never over a hand-written spec):
  docs/spec/647/spells/{modern,ancient,lunar,staff}.toml   one element per spell (spellbook if3 components)
  docs/spec/647/prayers/prayers.toml                       normal prayers + curses (enum_2279, enum_863)
  docs/spec/647/combat/<topic>.toml                        attack styles, special attacks, autocast, poison, formulae
  docs/spec/647/REVIEW/spells.md                           every value not from May 2011, one line each

Sources: the 647 cache (interface components, enums, structs, params), the scripts' own handlers
(impl pointers), and the wiki revision on or before 2011-05-23 (single-source facts). Anything the
recordings would settle (animations, graphics, sounds) is `unknown` with needs.
"""
import importlib.util
import pathlib
import re
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib  # noqa: E402
from speclib import ROOT, C647, SCRIPTS, SPEC, SpecWriter, cache, handlers  # noqa: E402

_s = importlib.util.spec_from_file_location("gen_spec", HERE / "gen_spec.py")
gen_spec = importlib.util.module_from_spec(_s)
_argv, sys.argv = sys.argv, ["gen_spec"]
_s.loader.exec_module(gen_spec)
sys.argv = _argv
wiki_page, template = gen_spec.wiki_page, gen_spec.template

GEN = "gen_spells.py"
WIKI = "https://wiki.runescape.tylertelis.com/index.php?oldid="
RECORD_NEEDS = "dated recording of the cast"
REVIEW = []  # (element, value, source, why)


def rel(p):
    return str(pathlib.Path(p).resolve().relative_to(ROOT))


def slug(s):
    return re.sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")


# ----------------------------------------------------------------------------- rs2 reading
class Rs2:
    """Index of rs2 definitions, handler bodies and the mes() branches under a handler."""
    HDR = re.compile(r"^\[([a-z_0-9]+),([^\]]+)\]")
    CALL = re.compile(r"[@~]([a-z_0-9]+)")
    SKIP = {"check_spell_requirements", "get_spell_data", "staff_runes", "delete_spell_runes", "give_spell_xp",
            "givexp", "string_removeright", "if_close"}

    def __init__(self):
        self.files = {}
        self.defs = {}
        for p in sorted(SCRIPTS.rglob("*.rs2")):
            if "/_unpack/" in str(p):
                continue
            lines = p.read_text(errors="replace").splitlines()
            self.files[rel(p)] = lines
            for n, line in enumerate(lines, 1):
                m = self.HDR.match(line)
                if m and m.group(1) in ("label", "proc"):
                    self.defs.setdefault(m.group(2), (rel(p), n))

    def body(self, path, line):
        lines = self.files[path]
        end = line
        while end < len(lines) and not lines[end].startswith("["):
            end += 1
        return lines[line - 1:end]

    def comment_above(self, path, line, limit=8):
        lines, out, i = self.files[path], [], line - 2
        while i >= 0 and lines[i].startswith("//") and len(out) < limit:
            out.append(lines[i][2:].strip())
            i -= 1
        return " ".join(reversed(out))

    @staticmethod
    def cond_of(lines, i):
        ind = len(lines[i]) - len(lines[i].lstrip())
        conds = []
        for j in range(i - 1, -1, -1):
            l = lines[j]
            if not l.strip():
                continue
            lj = len(l) - len(l.lstrip())
            if lj < ind:
                t = l.strip()
                if re.match(r"(\} else )?if\b|while\b|case\b|switch", t) or t.startswith("}") and "if" in t:
                    conds.append(t.rstrip("{ ").strip())
                ind = lj
                if len(conds) >= 2 or lj == 0:
                    break
        return " <- ".join(conds)

    def branches(self, path, line, depth=3, seen=None, called=None):
        """[(text, path, line, cond)] of every mes()/mesbox under the handler, following calls."""
        seen = seen if seen is not None else set()
        called = called if called is not None else set()
        out = []
        if (path, line) in seen:
            return out
        seen.add((path, line))
        lines = self.files[path]
        body = self.body(path, line)
        for k, l in enumerate(body):
            code = l.split("//")[0]
            for m in self.CALL.finditer(code):
                called.add(m.group(1))
            m = re.search(r"(?:~?mesbox|\bmes)\(\s*\"((?:[^\"\\]|\\.)*)\"", code)
            if m:
                out.append((m.group(1), path, line + k, self.cond_of(lines, line + k - 1)))
        if depth:
            for k, l in enumerate(body):
                for m in self.CALL.finditer(l.split("//")[0]):
                    name = m.group(1)
                    if name in self.SKIP or name not in self.defs:
                        continue
                    p2, l2 = self.defs[name]
                    out += self.branches(p2, l2, depth - 1, seen, called)
        return out


_RS2 = None


def rs2():
    global _RS2
    if _RS2 is None:
        _RS2 = Rs2()
    return _RS2


# ----------------------------------------------------------------------------- interfaces
def parse_if3(path):
    comps, cur = [], None
    for ln in pathlib.Path(path).read_text(errors="replace").splitlines():
        m = re.match(r"^\[([^\]]+)\]$", ln)
        if m:
            cur = {"name": m.group(1), "f": {}}
            comps.append(cur)
        elif cur is not None and "=" in ln and not ln.startswith("//"):
            k, _, v = ln.partition("=")
            cur["f"][k] = v
    return comps


def split_args(s):
    out, cur, q = [], "", False
    for ch in s:
        if ch == '"':
            q = not q
        if ch == "," and not q:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    out.append(cur.strip())
    return out


def magic_comps(iface):
    """Spell components of an interface: magic_init(event, tooltip, on, off, level, name, desc, 4 x (rune, n))."""
    res = []
    for c in parse_if3(C647 / "interfaces" / f"{iface}.if3"):
        o = c["f"].get("onload", "")
        m = re.match(r"magic_init\((.*)\)\s*$", o)
        if not m:
            continue
        a = split_args(m.group(1))
        if len(a) < 15:
            continue
        runes = [(a[7 + 2 * i], int(a[8 + 2 * i])) for i in range(4) if a[7 + 2 * i] != "null"]
        res.append(dict(comp=c["name"], iface=iface, level=int(a[4]), name=a[5].strip('"'), desc=a[6].strip('"'),
                        runes=runes, targetmask=c["f"].get("targetmask", ""), op1=c["f"].get("op1", ""),
                        verb=c["f"].get("targetverb", ""), icon=a[2].strip('"')))
    return res


# ----------------------------------------------------------------------------- spell dbrows
def spell_dbrows():
    """spellcom ('magic:sb0') -> {field: [values]}, path:line."""
    out = {}
    for p in sorted(SCRIPTS.rglob("*.dbrow")):
        if "/_unpack/" in str(p):
            continue
        cur, start = None, 0
        for n, ln in enumerate(p.read_text(errors="replace").splitlines() + ["[end]"], 1):
            if ln.startswith("["):
                if cur and cur.get("table") == ["magic_spell_table"] and "spellcom" in cur:
                    out[cur["spellcom"][0].split(",")[0]] = dict(cur, _at=f"{rel(p)}:{start}", _row=cur["_row"])
                cur, start = {"_row": ln.strip("[]")}, n
            elif cur is not None and "=" in ln:
                k, _, v = ln.partition("=")
                if k == "data":
                    k, _, v = v.partition(",")
                cur.setdefault(k, []).append(v)
    return out


# ----------------------------------------------------------------------------- wiki
RUNE_WORD = {"air": "airrune", "water": "waterrune", "earth": "earthrune", "fire": "firerune", "mind": "mindrune",
             "body": "bodyrune", "cosmic": "cosmicrune", "chaos": "chaosrune", "nature": "naturerune",
             "law": "lawrune", "death": "deathrune", "blood": "bloodrune", "soul": "soulrune",
             "astral": "astralrune"}


def wiki_spell(name):
    for t in (name, name + " (spell)"):
        try:
            p = wiki_page(t)
        except Exception as e:  # network trouble: leave it unknown, never guess
            print("wiki fetch failed", t, e, file=sys.stderr)
            return None
        if p:
            d = template(p[3], "Infobox spell")
            if d:
                return dict(title=p[0], rev=p[1], date=p[2], info=d, text=p[3])
    return None


def wiki_cost(cost):
    out = {}
    for n, r in re.findall(r"(\d+)\s*(?:x\s*)?\[\[([A-Za-z]+) rune", cost, re.I):
        out[RUNE_WORD.get(r.lower(), r.lower() + "rune")] = int(n)
    return out


def first_num(s):
    m = re.search(r"\d+(?:\.\d+)?", str(s).replace(",", ""))
    return float(m.group(0)) if m else None


def add_wiki_source(w, wp):
    sid = f"wiki-{slug(wp['title'])}-{wp['rev']}"
    return w.source(sid, "wiki", ref=f"{wp['title']}, revid {wp['rev']}", date=wp["date"], url=WIKI + str(wp["rev"]))


# ----------------------------------------------------------------------------- spells
BOOKS = {  # file -> (name, [interfaces])
    "modern": ("Modern spellbook", ["magic"]),
    "ancient": ("Ancient Magicks spellbook", ["magic_zaros"]),
    "lunar": ("Lunar spellbook", ["magic_lunar"]),
    "staff": ("Autocast spell pickers (staff interfaces)", ["staff_spells", "zaros_staff_spells", "slayer_staff_spells"]),
}
TARGET_TRIGGERS = {"npc": ("apnpct", "opnpct"), "player": ("applayert", "opplayert"), "obj": ("apobjt", "opobjt"),
                   "loc": ("aploct", "oploct"), "com": ("opheldt",)}
MAGIC_RS2 = "content/647/scripts/skill_magic/scripts/magic.rs2"


def req_lines():
    """Line numbers of the shared requirement refusals in magic.rs2."""
    lines = rs2().files[MAGIC_RS2]
    find = lambda s: next((n for n, l in enumerate(lines, 1) if s in l), None)
    return dict(members=find("You need to be on a members"), level=find("Magic level is not high enough"),
                rune1=find("inv_total(inv, $rune1)") and find("inv_total(inv, $rune1)") + 1,
                rune2=find("inv_total(inv, $rune2)") and find("inv_total(inv, $rune2)") + 1,
                rune3=find("inv_total(inv, $rune3)") and find("inv_total(inv, $rune3)") + 1,
                worn=find("worn_reqmessage"))


def gen_book(key):
    title, ifaces = BOOKS[key]
    h = handlers()
    dbs = spell_dbrows()
    rl = req_lines()
    R = rs2()
    comps = []
    for i in ifaces:
        comps += magic_comps(i)
    members_any = True
    w = SpecWriter(f"spells-{key}", title, "spell", members=members_any, generator=GEN)
    seen_names = {}
    n_wiki = 0
    for c in comps:
        iface, comp = c["iface"], c["comp"]
        cref = f"if3:{iface}:{comp}"
        base = f"{slug(iface) if key == 'staff' else ''}{'-' if key == 'staff' else ''}{slug(c['name'])}"
        if base in seen_names:
            base += "-" + slug(comp)
        seen_names[base] = 1
        cs = w.source(f"cache-if3-{iface}-{slug(comp)}", "cache", ref=cref)
        subject = f"{iface}:{comp}"
        db = dbs.get(subject) if iface == "magic" else None
        wp = wiki_spell(c["name"])
        n_wiki += 1
        info = wp["info"] if wp else {}
        ws = add_wiki_source(w, wp) if wp else None
        gap_note = None
        el = f"spell:{base}"

        # --- cache facts (the interface component) --------------------------------------------
        w.fact(f"{base}-name", "identity", f'Spell name "{c["name"]}", tooltip "{c["desc"]}".', [cs], "settled")
        w.fact(f"{base}-book", "spells", f"Sits in the {title} (interface {iface}, component {comp}); icon {c['icon']}.",
               [cs], "settled")
        lvl_srcs, lvl_note = [cs], None
        if ws and first_num(info.get("level", "")) is not None and int(first_num(info["level"])) != c["level"]:
            w.fact(f"{base}-level", "levels", f"Magic level {c['level']} to cast.", [cs], "conflict",
                   alternatives=[dict(claim=f"Level {c['level']} (the interface's magic_init)", sources=[cs]),
                                 dict(claim=f"Level {info['level']} (wiki infobox)", sources=[ws])],
                   needs="a dated recording of the level requirement message")
        else:
            # the wiki level field can carry more than the Magic level ("50 Magic and 55 slayer",
            # "65 + Relevant Cooking level"): the claim quotes it so nothing in the source is dropped
            raw = re.sub(r"\[\[(?:[^]|]*\|)?([^]]*)\]\]", r"\1", info.get("level", "")).strip() if ws else ""
            extra = f' The wiki infobox level field reads "{raw}".' if raw and raw != str(c["level"]) else ""
            w.fact(f"{base}-level", "levels", f"Magic level {c['level']} to cast.{extra}", [cs] + ([ws] if ws and info.get("level") else []),
                   "settled", impl=(db or {}).get("_at"))
        # magic_init's list also holds items that are not runes (Iban Blast's ibanstaff): those are a
        # requirement, never a rune, so they are named apart
        rtxt = ", ".join(f"{n} x {r}" for r, n in c["runes"] if r.endswith("rune")) or "no runes"
        other = [f"{n} x {r}" for r, n in c["runes"] if not r.endswith("rune")]
        if other:
            rtxt += "; the interface also lists " + ", ".join(other) + ", which is not a rune"
        cmp_runes = {r: n for r, n in c["runes"] if r.endswith("rune")}
        wc = wiki_cost(info.get("cost", "")) if ws else None
        if wc and cmp_runes != wc and "rune" in info.get("cost", "").lower() and not re.search(r"staff|elemental|combination", info["cost"], re.I):
            w.fact(f"{base}-runes", "runes", f"Runes: {rtxt}.", [cs], "conflict",
                   alternatives=[dict(claim=f"Runes {rtxt} (the interface's magic_init)", sources=[cs]),
                                 dict(claim="Runes " + ", ".join(f"{n} x {r}" for r, n in wc.items()) + " (wiki infobox)", sources=[ws])],
                   needs="a dated recording of the rune requirement")
        else:
            w.fact(f"{base}-runes", "runes", f"Runes: {rtxt}.", [cs] + ([ws] if wc else []), "settled", impl=(db or {}).get("_at"))
        mask = c["targetmask"]
        w.fact(f"{base}-targets", "spells", f"Cast target: {mask or 'none (cast from the book)'}; verb \"{c['verb'] or 'Cast'}\""
               + (f"; extra op \"{c['op1']}\"." if c["op1"] else "."), [cs], "settled")
        # --- wiki facts -------------------------------------------------------------------------
        if ws:
            mem = info.get("members", "").strip().lower()
            if mem in ("yes", "no"):
                dbm = (db or {}).get("members", [None])[0]
                note = None
                if dbm and dbm != ("true" if mem == "yes" else "false"):
                    note = f"IMPL BUG: our dbrow says members={dbm} ({db['_at']})."
                w.fact(f"{base}-members", "requirements", f"{'Members only' if mem == 'yes' else 'Free to play'}.", [ws], "single",
                       needs="a second dated source (recording of the F2P refusal or a cache flag)", note=note, impl=(db or {}).get("_at"))
            xp = first_num(info.get("exp", ""))
            if xp is not None:
                dbx = (db or {}).get("experience", [None])[0]
                note = None
                if dbx is not None and abs(int(dbx) / 10 - xp) > 1e-6 and re.fullmatch(r"[\d.,]+", info.get("exp", "").strip()):
                    note = f"IMPL BUG: our dbrow pays {int(dbx) / 10:g} xp ({db['_at']}), the wiki says {xp:g}."
                w.fact(f"{base}-xp", "xp", (f"Casting pays xp; the spell's wiki infobox exp field reads: {info['exp'].strip()}." if info['exp'].strip() not in ("0", "0.0") else "Casting pays no xp; the spell's wiki infobox exp field reads: 0."), [ws], "single",
                       needs="a dated recording of the xp drop", note=note, impl=(db or {}).get("_at"))
            if info.get("spellbook"):
                w.fact(f"{base}-wikibook", "spells", f"Wiki spellbook field: {info['spellbook'].strip()}.", [ws], "single",
                       needs="the cache already places the spell in a book; this is only the wiki's wording")
        else:
            w.fact(f"{base}-wiki", "other", f"No Infobox spell page for {c['name']} before 2011-05-23 on the wiki mirror.", [], "unknown",
                   needs="a wiki revision on or before 2011-05-23, Wayback or RuneHQ page for this spell")
        # --- recording facts (our values in the note) --------------------------------------------
        ours = ""
        if db:
            ours = "; ".join(f"{k}={','.join(db[k])}" for k in ("anim", "staffanim", "spotanim_origin", "spotanim_proj", "spotanim_target",
                                                                  "sound_success", "sound_fail") if k in db)
        w.fact(f"{base}-cast-visuals", "animations", f"Cast animation, projectile and impact graphics of {c['name']}.", [], "unknown",
               needs=RECORD_NEEDS, note=("ours: " + ours) if ours else "IMPL GAP: no spell dbrow, so no animation or graphic is defined.",
               impl=(db or {}).get("_at"))
        w.fact(f"{base}-cast-sounds", "sounds", f"Sound of a successful cast, and of a fail/splash, of {c['name']}.", [], "unknown",
               needs=RECORD_NEEDS)
        w.fact(f"{base}-delay", "timing", f"Ticks between casts and the delay before the effect lands.", [], "unknown", needs=RECORD_NEEDS)
        if db and "maxhit" in db:
            w.fact(f"{base}-maxhit", "combat", f"Maximum hit of {c['name']}.", [], "unknown", needs=RECORD_NEEDS + " (a max-hit screenshot) or a wiki line",
                   note=f"ours: maxhit={int(db['maxhit'][0]) / 10:g}", impl=db["_at"])
        if db:
            for k, what in (("freeze_time", "freeze ticks"), ("tele_coord", "teleport destination"), ("convertobj", "item conversions"),
                            ("stat_change", "stat change on the target")):
                if k in db:
                    w.fact(f"{base}-{k}", "spells", f"Effect: {what}.", [], "unknown", needs=RECORD_NEEDS,
                           note=f"ours: {k}={' | '.join(db[k])[:300]}", impl=db["_at"])

        # --- interactions -----------------------------------------------------------------------
        triggers = []  # (label, [trigger names])
        toks = [t for t in mask.split(",") if t]
        if not toks:
            triggers.append(("click the spell in the book", ["if_button"]))
        for t in toks:
            if t in TARGET_TRIGGERS:
                triggers.append((f"cast on a {'held item' if t == 'com' else t}", list(TARGET_TRIGGERS[t])))
        first_impl = None
        for label, trs in triggers:
            found = [(t, h.exact(t, subject)) for t in trs if h.exact(t, subject)]
            kind = label.replace(" ", "-").replace("click-the-spell-in-the-book", "click")
            if found:
                impl = found[0][1]
                path, _, ln = impl.rpartition(":")
                cm = R.comment_above(path, int(ln))
                first_impl = first_impl or (path, int(ln))
                w.interaction(f"{base}-{kind}", el, label, "unknown", [], "unknown",
                              needs=RECORD_NEEDS + " (or a wiki line describing what happens)", impl=impl,
                              note=f"ours: {', '.join(t for t, _ in found)} handler" + (f"; handler comment: {cm}" if cm else ""))
            else:
                w.interaction(f"{base}-{kind}", el, label, "unknown", [], "unknown", needs=RECORD_NEEDS,
                              impl_gap=f"no [{trs[0]},{subject}] handler" + (f" or [{trs[1]},{subject}]" if len(trs) > 1 else "")
                              + (f"; the {title} has no cast scripts" if key != "modern" else ""),
                              note="IMPL GAP")
        if c["op1"]:
            w.interaction(f"{base}-autocast-op", el, f"op1 {c['op1']} (set as autocast spell)", "unknown", [], "unknown", needs=RECORD_NEEDS,
                          impl_gap="no [if_button1,...] handler sets the autocast spell from the spellbook op (auto_cast.rs2 notes it 'comes with the spellbook's port')",
                          note="IMPL GAP")
        # --- branches: shared requirement checks, then what the handler's own code refuses --------
        has_req = False
        walked = []
        if first_impl:
            called = set()
            walked = R.branches(first_impl[0], first_impl[1], called=called)
            has_req = "check_spell_requirements" in called
            if db and not has_req:  # one level further for combat spells (pvm/pvp checks call it)
                has_req = any("check_spell_requirements" in "".join(R.body(*R.defs[n])) for n in called if n in R.defs)
        def refusal(tag, what, text, line_key):
            if has_req and rl.get(line_key):
                w.interaction(f"{base}-refuse-{tag}", el, f"cast but {what}", "unknown", [], "unknown", needs=RECORD_NEEDS,
                              impl=f"{MAGIC_RS2}:{rl[line_key]}", note=f'ours: mes("{text}")')
            else:
                w.interaction(f"{base}-refuse-{tag}", el, f"cast but {what}", "unknown", [], "unknown", needs=RECORD_NEEDS,
                              impl_gap="no cast handler checks this" if not first_impl else "handler does not call check_spell_requirements",
                              note="IMPL GAP")
        mem_yes = (info.get("members", "").strip().lower() == "yes") if ws else (db or {}).get("members", [""])[0] == "true"
        if mem_yes:
            refusal("members", "on a free-to-play world", "You need to be on a members' server to use this spell.", "members")
        refusal("level", f"Magic is below {c['level']}", "Your Magic level is not high enough for this spell.", "level")
        for i, (r, n) in enumerate(c["runes"][:3], 1):
            refusal(f"rune-{r}", f"fewer than {n} {r} (and no staff for it)", f"You do not have enough {r[:-4].capitalize()} Runes to cast this spell.", f"rune{i}")
        if db and "wornrequired" in db:
            refusal("worn", f"{db['wornrequired'][0]} not worn", db.get("worn_reqmessage", ["?"])[0], "worn")
        shared_lines = {rl.get(k) for k in rl}
        n = 0
        for text, path, ln, cond in walked:
            if path == MAGIC_RS2 and ln in shared_lines:
                continue
            n += 1
            w.interaction(f"{base}-branch-{n}", el, "cast" + (f" when {cond}" if cond else " (branch)"), "unknown", [], "unknown",
                          needs=RECORD_NEEDS, impl=f"{path}:{ln}", note=f'ours: mes("{text}")')
    out = SPEC / "spells" / f"{key}.toml"
    w.write(out)
    return w, out, n_wiki


# ----------------------------------------------------------------------------- prayers
PRAYER_DIR = "content/647/scripts/skill_prayer"
PRAYER_RS2 = PRAYER_DIR + "/scripts/prayer.rs2"


def wiki_prayer(name):
    for t in (name, name + " (prayer)"):
        try:
            p = wiki_page(t)
        except Exception as e:
            print("wiki fetch failed", t, e, file=sys.stderr)
            return None
        if p:
            d = template(p[3], "Infobox prayer")
            if d:
                return dict(title=p[0], rev=p[1], date=p[2], info=d, text=p[3])
    return None


def prayer_dbrows():
    """lowercased prayer name -> {field: [values]} with _at, from prayers.dbrow."""
    out = {}
    p = SCRIPTS / "skill_prayer/configs/prayers.dbrow"
    cur, start = None, 0
    for n, ln in enumerate(p.read_text().splitlines() + ["[end]"], 1):
        if ln.startswith("["):
            if cur and "name" in cur:
                out[cur["name"][0].lower()] = dict(cur, _at=f"{rel(p)}:{start}")
            cur, start = {}, n
        elif cur is not None and "=" in ln:
            k, _, v = ln.partition("=")
            if k == "data":
                k, _, v = v.partition(",")
            cur.setdefault(k, []).append(v)
    return out


def enum_vals(key):
    return [v.split(",", 1)[1] for v in cache("enum")[key].all("val")]


def gen_prayers():
    R = rs2()
    h = handlers()
    dbs = prayer_dbrows()
    # slot -> prayer label, from the switch in prayer.rs2
    slot_label = {int(a): b for a, b in re.findall(r"case (\d+) : @prayer_button_([a-z_]+);", "\n".join(R.files[PRAYER_RS2]))}
    lines = R.files[PRAYER_RS2]
    find = lambda s: next((n for n, l in enumerate(lines, 1) if s in l), None)
    l_points, l_members, l_duel = find("You need to recharge your Prayer"), find("^mes_members_prayer"), find("duel_arena_prayer_check")
    l_conflict = find("[proc,prayer_deactivate_conflicting]")
    l_activate, l_deact = find("[proc,prayer_activate]"), find("[proc,prayer_deactivate]")
    l_timer = find("[timer,prayer_drain]")
    alt = R.files[PRAYER_DIR + "/scripts/altar.rs2"]
    w = SpecWriter("prayers", "Prayers and curses", "prayer", members=True, generator=GEN)
    universe = [("prayer", i, v) for i, v in enumerate(enum_vals("enum_2279"))] + [("curse", i, v) for i, v in enumerate(enum_vals("enum_863"))]
    # dbrow name -> prayer constant names for conflicts
    const = {int(n): k for k, n in re.findall(r"\^prayer_([a-z]+) = (\d+)", (SCRIPTS / "skill_prayer/configs/prayers.constant").read_text())}
    drain = dict(re.findall(r"val=\^prayer_([a-z]+),(\d+)", (SCRIPTS / "skill_prayer/configs/prayers.enum").read_text()))
    head = dict(re.findall(r"val=\^prayer_([a-z]+),(\d+)", (SCRIPTS / "skill_prayer/configs/prayers.enum").read_text().split("[prayer_headicons]")[1]))
    names_seen = {}
    for book, slot, sref in universe:
        st = cache("struct")[sref]
        p = st.params()
        desc = p.get("param_734", "")
        parts = desc.split("<br>")
        name = parts[1] if len(parts) > 2 else sref
        effect = parts[2] if len(parts) > 2 else ""
        level = int(p.get("param_737", "0"))
        members = p.get("param_739") == "true"
        base = f"{book}-{slug(name)}"
        if base in names_seen:
            base += f"-{slot}"
        names_seen[base] = 1
        el = f"prayer:{base}"
        cs = w.source(f"cache-struct-{sref}", "cache", ref=f"struct:{sref}")
        enum_key = "enum_2279" if book == "prayer" else "enum_863"
        es = w.source(f"cache-enum-{enum_key}", "cache", ref=f"enum:{enum_key}")
        wp = wiki_prayer(name)
        info = wp["info"] if wp else {}
        ws = add_wiki_source(w, wp) if wp else None
        w.fact(f"{base}-name", "identity", f'{"Prayer" if book == "prayer" else "Curse"} "{name}": "{effect}" (book slot {slot}).', [cs, es], "settled")
        w.fact(f"{base}-icons", "interfaces", f'Icon when on "{p.get("param_735", "")}", when off or locked "{p.get("param_736", "")}".', [cs], "settled")
        nums = [int(x) for x in re.findall(r"\d+", info.get("level", ""))] if ws else []
        if ws and nums and level not in nums:
            w.fact(f"{base}-level", "levels", f"Prayer level {level} to use.", [cs], "conflict",
                   alternatives=[dict(claim=f"Level {level} (struct param 737)", sources=[cs]),
                                 dict(claim=f"Level {info['level']} (wiki infobox)", sources=[ws])],
                   needs="a dated recording of the level requirement message")
        else:
            w.fact(f"{base}-level", "levels", f"Prayer level {level} to use.", [cs] + ([ws] if nums else []), "settled")
        w.fact(f"{base}-failmsg", "messages", f'Refusal text for too low a level: "{p.get("param_738", "")}".', [cs], "settled")
        mem = info.get("members", "").strip().lower() if ws else ""
        if mem in ("yes", "no"):
            agree = (mem == "yes") == members
            if agree:
                w.fact(f"{base}-members", "requirements", "Members only." if members else "Free to play.", [cs, ws], "settled")
            else:
                w.fact(f"{base}-members", "requirements", "Members only." if members else "Free to play.", [cs], "conflict",
                       alternatives=[dict(claim="Members only" if members else "Free to play (struct param 739)", sources=[cs]),
                                     dict(claim=f"Members: {info['members']} (wiki infobox)", sources=[ws])],
                       needs="a dated recording of the F2P refusal")
        else:
            w.fact(f"{base}-members", "requirements", "Members only." if members else "Free to play.", [cs], "settled")
        if ws and info.get("drain"):
            w.fact(f"{base}-drain", "stats", f"Drain rate per the wiki: {info['drain'].strip()} (second figure {info.get('drain2', '').strip() or 'none'}); units as the wiki states them.", [ws], "single",
                   needs="a second dated source (recording timing the point loss) and the unit of the wiki's figures")
        else:
            w.fact(f"{base}-drain", "stats", f"Drain rate of {name}.", [], "unknown", needs="a wiki revision before 2011-05-23 or a timed recording of the point loss")
        if ws and info.get("effect"):
            w.fact(f"{base}-wikieffect", "bonuses", f"Wiki effect text: {re.sub(r'<br ?/?>|\\[\\[|\\]\\]|\\n', ' ', info['effect']).strip()}.", [ws], "single",
                   needs="the cache description already gives the effect; this is only the wiki's wording")
        db = dbs.get(name.lower()) if book == "prayer" else None
        const_name = None
        label = slot_label.get(slot) if book == "prayer" else None
        ours = []
        if db:
            ours.append(f"sound={db.get('sound', ['?'])[0]}")
            ours.append(f"prayer_deactivate={','.join(db.get('prayer_deactivate', [])) or 'none'}")
            pid = db["prayer"][0].lstrip("^").replace("prayer_", "")
            ours.append(f"drain_effect={drain.get(pid, '?')}")
            if pid in head:
                ours.append(f"headicon={head[pid]}")
        w.fact(f"{base}-sound", "sounds", f"Sound of switching {name} on and off.", [], "unknown", needs="dated recording of the prayer being toggled",
               note=("ours: " + "; ".join(ours)) if ours else "IMPL GAP: no prayers.dbrow row.", impl=(db or {}).get("_at"))
        w.fact(f"{base}-conflicts", "bonuses", f"Prayers {name} switches off when activated, and which switch it off.", [], "unknown",
               needs="a wiki line or recording showing the prayer interface after activating overlapping prayers",
               note=("ours: " + ours[1]) if db else "IMPL GAP: no prayers.dbrow row, so no conflicts are defined.", impl=(db or {}).get("_at"))
        if db and "headicon=" in " ".join(ours):
            w.fact(f"{base}-headicon", "graphics", f"Overhead icon shown while {name} is on.", [], "unknown", needs="dated recording of the overhead icon",
                   note="ours: " + [o for o in ours if o.startswith("headicon")][0], impl=f"{PRAYER_DIR}/configs/prayers.enum")
        w.fact(f"{base}-drain-ours", "stats", f"Our drain effect value for {name}.", [], "unknown", needs="a timed recording of the point loss with only this prayer on",
               note=(f"ours: drain_effect={drain.get(db['prayer'][0].lstrip('^').replace('prayer_', ''), '?')} (prayer_drain_effects)" if db else "IMPL GAP: no drain value."),
               impl=f"{PRAYER_DIR}/configs/prayers.enum")
        # ---- interactions -----------------------------------------------------------------------
        gap = None if label else (f"no [if_button1,prayer:prayer_buttons] case for slot {slot} in prayer.rs2" if book == "prayer"
                                  else "no script for the curses book (enum 863 has no button handler)")
        path = f"{PRAYER_DIR}/scripts/prayers/{label}.rs2" if label else None
        body, b0 = [], 0
        if label:
            hit = R.defs.get(f"activate_prayer_{label}")
            if hit:
                path, b0 = hit
                body = R.body(path, b0)
        def at(sub):
            for k, l in enumerate(body):
                if sub in l:
                    return f"{path}:{b0 + k}"
            return None
        click_impl = None
        if label and R.defs.get(f"prayer_button_{label}"):
            click_impl = "%s:%d" % R.defs[f"prayer_button_{label}"]
        def ia(kind, action, impl, note="", needs="dated recording of the prayer interface"):
            if impl and not gap:
                w.interaction(f"{base}-{kind}", el, action, "unknown", [], "unknown", needs=needs, impl=impl, note=note)
            else:
                w.interaction(f"{base}-{kind}", el, action, "unknown", [], "unknown", needs=needs, impl_gap=gap or "handler has no such branch",
                              note=("IMPL GAP" + (": " + note if note else "")))
        ia("activate", f"click {name} in the prayer book (op1) while it is off", click_impl or (f"{path}:{b0}" if b0 else None),
           note=f"ours: activate_prayer_{label} then prayer_activate ({PRAYER_RS2}:{l_activate})" if label else "")
        ia("deactivate", f"click {name} in the prayer book while it is on", at("prayer_deactivate("), note=f"ours: toggles off, plays cancel_prayer ({PRAYER_RS2}:{l_deact})" if label else "")
        ia("refuse-points", "click with 0 Prayer points", at("prayer_checks") and f"{PRAYER_RS2}:{l_points}",
           note='ours: mes("You need to recharge your Prayer at an altar.") (only when the base level is at least the prayer level)')
        ia("refuse-level", f"click with Prayer below {level}", at("mesbox("), note=f'ours: mesbox("You need a Prayer level of at least {level} to use {name}.")')
        if members:
            ia("refuse-members", "click on a free-to-play world", at("prayer_checks") and f"{PRAYER_RS2}:{l_members}", note="ours: mes(^mes_members_prayer)")
        ia("refuse-duel", "click inside the Duel Arena with the no-prayer rule", at("prayer_checks") and f"{PRAYER_RS2}:{l_duel}", note="ours: duel_arena_prayer_check")
        if db:
            for c in db.get("prayer_deactivate", []):
                cn = c.lstrip("^").replace("prayer_", "")
                ia(f"switches-off-{cn}", f"click {name} while {cn} is on", f"{PRAYER_RS2}:{l_conflict}", note=f"ours: prayer_deactivate_conflicting turns {cn} off")
        else:
            w.interaction(f"{base}-switches-off", el, f"click {name} while an overlapping prayer is on", "unknown", [], "unknown",
                          needs="a wiki line or recording of the overlap", impl_gap=gap or "no prayers.dbrow row", note="IMPL GAP")
    # ---- system: drain, run out, altar, bury -------------------------------------------------------
    sysel = "prayer:system"
    sd = w.source("cache-enum-enum_2279", "cache", ref="enum:enum_2279")
    for kid, action, impl, note in (
        ("drain", "Prayer points drain while a prayer is on", f"{PRAYER_RS2}:{l_timer}", "ours: [timer,prayer_drain], drain_effect*5 added to a counter against max(resistance, 60)"),
        ("runout", "Prayer points reach 0 with prayers on", f"{PRAYER_RS2}:{find('You run out of Prayer points') or l_timer}", "ours: all prayers switched off with a message"),
        ("altar-recharge", "operate a prayer altar below full points", f"{PRAYER_DIR}/scripts/altar.rs2:1", 'ours: "You recharge your Prayer points." / "You boost your Prayer points." / "You already have full Prayer points."'),
        ("bury-bones", "bury bones for Prayer xp", f"{PRAYER_DIR}/scripts/bury_bone.rs2:1", "ours: bury_bone.rs2"),
        ("death-reset", "die with prayers on", f"{PRAYER_RS2}:{find('[proc,prayer_deactivate_all]')}", "ours: prayer_deactivate_all"),
    ):
        w.interaction(f"system-{kid}", sysel, action, "unknown", [], "unknown", needs="dated recording or wiki line", impl=impl, note=note)
    w.fact("system-drain-formula", "stats", "Prayer drain formula (points lost per tick for a prayer combination, effect of equipment bonus).", [], "unknown",
           needs="the 2011 wiki Prayer page drain section or a timed recording", note="ours: counter += drain_effect*5 each 5 ticks; a point is lost at counter >= max(resistance, 60)",
           impl=f"{PRAYER_RS2}:{l_timer}")
    REVIEW.append(("prayer:system drain formula", "OSRS-style counter (effect*5 against 60 + 2*bonus), 5 tick timer",
                   f"{PRAYER_RS2} comments citing JagexAsh and OSRS videos", "2011 formula not sourced; OSRS mechanic used"))
    REVIEW.append(("prayer drain_effects", "per-prayer values 3,3,3,6,6,6,1,2,2,12,... in prayers.enum", f"{PRAYER_DIR}/configs/prayers.enum", "derived from OSRS/289 drain rates, no 2011 source"))
    # ---- interface: the prayer tab's other clicks ----------------------------------------------------
    ifel = "interface:prayer"
    pi = w.source("cache-if3-prayer-com_12", "cache", ref="if3:prayer:com_12")
    for kid, action in (("stats-button", "click Show stat adjustments (com_12 op1)"), ("customise-select", "customise the prayer buttons: Select/Deselect on a prayer"),
                        ("customise-confirm", "click Confirm Selection after customising")):
        w.interaction(f"interface-{kid}", ifel, action, "unknown", [], "unknown", needs="dated recording of the prayer tab",
                      impl_gap="client-only: the prayer interface's clientscripts handle it; no server handler", note="IMPL GAP")
    out = SPEC / "prayers" / "prayers.toml"
    w.write(out)
    return w, out


# ----------------------------------------------------------------------------- combat
COMBAT_DIR = "content/647/scripts/skill_combat"
STYLE_NAMES = {0: "melee accurate", 1: "melee aggressive", 2: "melee defensive", 3: "melee controlled", 4: "ranged accurate",
               5: "ranged rapid", 6: "ranged longrange", 7: "magic normal", 8: "magic defensive"}
TYPE_NAMES = {0: "stab", 1: "slash", 2: "crush", 3: "ranged", 4: "magic", 5: "melee"}
EVENT_TRIGGERS = ("opnpc", "apnpc", "opplayer", "applayer", "opheldu", "if_button", "timer", "softtimer", "queue", "walktrigger", "area")
HDR_ANY = re.compile(r"^\[([a-z_0-9]+),([^\]]+)\](.*)$")


def combat_files(*globs):
    out = []
    for g in globs:
        out += sorted(p for p in (SCRIPTS / "skill_combat").glob(g) if p.is_file())
    return out


def file_headers(path):
    lines = path.read_text(errors="replace").splitlines()
    return [(n, m.group(1), m.group(2), m.group(3)) for n, l in enumerate(lines, 1) for m in [HDR_ANY.match(l)] if m]


def text_ops(txt):
    """Animations, graphics and sounds a script body names."""
    out = []
    for kind, pat in (("anim", r"\banim\(([a-z_0-9]+)"), ("npc_anim", r"npc_anim\(([a-z_0-9]+)"), ("spotanim", r"spotanim_(?:pl|npc|map)\(([a-z_0-9]+)"),
                      ("projectile", r"(?:proj_anim|p_anim|projanim_[a-z]+)\(([a-z_0-9]+)"), ("sound", r"sound_synth\(([a-z_0-9]+)")):
        v = sorted(set(re.findall(pat, txt)))
        if v:
            out.append(f"{kind}={','.join(v)}")
    return "; ".join(out)


def system_elements(w, el, paths, sysid, needs):
    """Generic: every handler/proc/label in the files becomes an interaction or a fact with its impl line and mes branches."""
    R = rs2()
    for p in paths:
        rp = rel(p)
        for n, trig, subj, rest in file_headers(p):
            body = R.body(rp, n)
            cm = R.comment_above(rp, n)
            tag = f"{slug(p.stem)}-{trig}-{slug(subj)}"
            ops = text_ops("\n".join(body))
            note = "ours: " + (cm + "; " if cm else "") + (ops or "no animation, graphic or sound named")
            if trig in EVENT_TRIGGERS:
                w.interaction(tag, el, f"[{trig},{subj}] fires", "unknown", [], "unknown", needs=needs, impl=f"{rp}:{n}", note=note)
            else:
                w.fact(tag, "combat", f"Mechanic [{trig},{subj}]{rest.strip()[:60]}.", [], "unknown", needs=needs, impl=f"{rp}:{n}", note=note)
            for text, bp, ln, cond in R.branches(rp, n, depth=0):
                w.interaction(f"{tag}-mes-{ln}", el, "message" + (f" when {cond}" if cond else ""), "unknown", [], "unknown", needs=needs,
                              impl=f"{bp}:{ln}", note=f'ours: mes("{text}")')


def wiki_prose(name, key):
    """First sentence of the page text before the cutoff that mentions `key` and a percentage."""
    try:
        p = wiki_page(name)
    except Exception:
        return None
    if not p:
        return None
    t = re.sub(r"\{\{[^{}]*\}\}", "", p[3])
    t = re.sub(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]", r"\1", t).replace("\'\'", "")
    for s in re.split(r"(?<=[.!?])\s+", t):
        if key in s.lower() and "%" in s and len(s) < 400:
            return dict(title=p[0], rev=p[1], date=p[2], sent=" ".join(s.split()))
    return dict(title=p[0], rev=p[1], date=p[2], sent=None)


def combat_writer(topic, title):
    return SpecWriter(f"combat-{topic}", title, "combat", members=True, generator=GEN)


def gen_attack_styles():
    R = rs2()
    w = combat_writer("attack-styles", "Attack styles per weapon type, auto retaliate and the combat tab")
    dbrow = (SCRIPTS / "skill_combat/configs/combat.dbrow").read_text()
    mapping = dict(re.findall(r"// val=([a-z_0-9]+),([a-z_0-9]+)", dbrow))
    tables, cur, start = {}, None, 0
    for n, ln in enumerate(dbrow.splitlines() + ["[end]"], 1):
        if ln.startswith("["):
            if cur is not None:
                tables[cur[0]] = (cur[1], start)
            cur, start = [ln.strip("[]"), {"damagestyle": [], "damagetype": []}], n
        elif cur is not None and ln.startswith("data="):
            k, _, v = ln[5:].partition(",")
            cur[1].setdefault(k, []).append(v)
    ps = f"{COMBAT_DIR}/scripts/player/player_attackstyles.rs2"
    btn = {}
    for n, l in enumerate(R.files[ps], 1):
        m = re.match(r"\[if_button,combat_side:(button\d)\] ~set_attackstyle\((\d)\)", l)
        if m:
            btn[int(m.group(2))] = n
    ar = next(n for n, l in enumerate(R.files[ps], 1) if "combat_side:auto_retaliate" in l)
    cats = {}
    for cat, tab in mapping.items():
        cats.setdefault(tab, []).append(cat)
    for tab, (data, start) in tables.items():
        if tab not in cats and tab != "weapon_unarmed_table" and tab != "weapon_staff_table" and tab != "weapon_claws_table":
            continue
        names = cats.get(tab) or [tab.replace("_table", "")]
        base = slug(tab.replace("_table", ""))
        el = f"combat:{base}"
        db_at = f"{COMBAT_DIR}/configs/combat.dbrow:{start}"
        w.fact(f"{base}-categories", "items", f"Weapon categories using this style table: {', '.join(names)}.", [], "unknown",
               needs="the weapons' category params in the cache (oc_category) tied to the 2011 combat tab layout",
               note=f"ours: {db_at}", impl=db_at)
        for i, (st, ty) in enumerate(zip(data["damagestyle"], data["damagetype"])):
            sv = int(st) if st.isdigit() else None
            stn = STYLE_NAMES.get(int({'^style_melee_accurate': 0, '^style_melee_aggressive': 1, '^style_melee_defensive': 2, '^style_melee_controlled': 3,
                                       '^style_ranged_accurate': 4, '^style_ranged_rapid': 5, '^style_ranged_longrange': 6, '^style_magic_normal': 7,
                                       '^style_magic_defensive': 8}[st]))
            tyn = ty.lstrip("^").replace("_style", "")
            w.fact(f"{base}-button{i + 1}", "combat", f"Style button {i + 1} for {', '.join(names)}: its label, xp skill, bonuses and damage type.", [], "unknown",
                   needs="dated recording or wiki combat-options table for this weapon type", note=f"ours: {stn}, damage type {tyn}", impl=db_at)
            w.interaction(f"{base}-click-button{i + 1}", el, f"click style button {i + 1} on the combat tab with a {names[0]} weapon", "unknown", [], "unknown",
                          needs="dated recording of the combat tab", impl=f"{ps}:{btn.get(i, btn.get(0))}",
                          note=f"ours: set_attackstyle({i}) sets com_mode and recomputes combat stats; {stn}, {tyn}"
                          + ("" if i in btn else "; IMPL GAP: no [if_button,combat_side:button%d] handler for this button" % (i + 1)))
    ifel = "interface:combat_side"
    cs = w.source("cache-if3-combat_side-auto_retaliate", "cache", ref="if3:combat_side:auto_retaliate")
    cb = w.source("cache-if3-combat_side-sp_attack_button", "cache", ref="if3:combat_side:sp_attack_button")
    w.fact("combat_side-auto-retaliate-op", "interfaces", 'The auto retaliate control has op1 "Auto Retaliate".', [cs], "settled")
    w.fact("combat_side-special-op", "interfaces", 'The special attack bar has op1 "Use".', [cb], "settled")
    w.interaction("combat_side-click-auto-retaliate", ifel, "click Auto Retaliate", "unknown", [], "unknown", needs="dated recording of the toggle", impl=f"{ps}:{ar}",
                  note="ours: toggles %option_nodef between on and off after if_close and p_stopaction")
    w.interaction("combat_side-click-special", ifel, "click the special attack bar (Use)", "unknown", [], "unknown", needs="dated recording of the toggle",
                  impl=f"{COMBAT_DIR}/scripts/player/specwep.rs2:{next(n for n, l in enumerate(R.files[COMBAT_DIR + '/scripts/player/specwep.rs2'], 1) if 'sp_attack_button' in l)}",
                  note="ours: toggles the special attack (instant specials for axes and hacksword)")
    w.interaction("combat_side-weapon-change", ifel, "wield or remove a weapon of another category", "unknown", [], "unknown", needs="dated recording of the combat tab refresh",
                  impl=f"{ps}:{next(n for n, l in enumerate(R.files[ps], 1) if '[proc,update_weapon_category]' in l)}",
                  note="ours: resets the autocast spell when the category changes; the tab itself is drawn by the cache's clientscripts")
    w.interaction("combat_side-auto-retaliate-hit", "combat:auto-retaliate", "be hit while idle with auto retaliate on", "unknown", [], "unknown", needs="dated recording",
                  impl=f"{COMBAT_DIR}/scripts/player/auto_retaliate.rs2:1", note="ours: [queue,playerhit_n_retaliate]")
    w.interaction("combat_side-auto-retaliate-pvp", "combat:auto-retaliate", "be hit by a player while idle with auto retaliate on", "unknown", [], "unknown",
                  needs="dated recording", impl=f"{COMBAT_DIR}/scripts/player/auto_retaliate.rs2:30", note="ours: [queue,pvp_retaliate]")
    system_elements(w, "combat:attack-style-system", combat_files("scripts/combat.rs2", "scripts/multiway.rs2"), "attack", "2011 source for this combat mechanic")
    REVIEW.append(("combat:auto-retaliate", "p_stopaction on toggle, resync", f"{ps} comment citing the OSRS Slayer Cave update", "OSRS behaviour"))
    out = SPEC / "combat" / "attack_styles.toml"
    w.write(out)
    return w, out


def gen_special_attacks():
    R = rs2()
    w = combat_writer("special-attacks", "Special attacks: energy, effects, animations and graphics")
    objs = cache("obj")
    keys = [k for k, b in objs.items() if any(p.startswith("sa_energy,") for p in b.all("param"))] + ["dragon_battleaxe", "excalibur"]
    sw = f"{COMBAT_DIR}/scripts/player/specwep.rs2"
    spa = f"{COMBAT_DIR}/scripts/player/player_special_attack.rs2"
    pva = f"{COMBAT_DIR}/scripts/pvp/pvp_special_attack.rs2"
    line = lambda path, s: next((n for n, l in enumerate(R.files[path], 1) if s in l), None)
    stems = {"dragon_dagger_p": "dragon_dagger", "dragon_spear_p": "dragon_spear", "tbwt_dragon_spear_kp": "dragon_spear"}
    for k in dict.fromkeys(keys):
        b = objs.get(k)
        if b is None:
            continue
        name = (b.get("name") or k).strip()
        en = next((int(p.split(",")[1]) for p in b.all("param") if p.startswith("sa_energy,")), None)
        os_ = w.source(f"cache-obj-{k}", "cache", ref=f"obj:{k}")
        el = f"special:{k}"
        stem = stems.get(k, k)
        if en is not None:
            w.fact(f"{k}-energy", "combat", f"Special attack uses {en / 10:g}% of the bar (param sa_energy {en}, bar is 1000).", [os_], "settled")
        else:
            w.fact(f"{k}-energy", "combat", f"Special attack energy of {name}.", [], "unknown", needs="a wiki revision before 2011-05-23 giving the percentage",
                   note="IMPL BUG: no sa_energy param on this obj in the cache, so oc_param falls back to the default 1000 (full bar)", impl=sw)
        wp = wiki_prose(name, "special attack")
        if wp and wp["sent"]:
            ws = add_wiki_source(w, wp)
            w.fact(f"{k}-wiki", "combat", f"Wiki text: {wp['sent']}", [ws], "single", needs="a second dated source (recording of the special attack) for effect and cost")
        else:
            w.fact(f"{k}-wiki", "combat", f"Wiki description of the {name} special attack.", [], "unknown", needs="a wiki revision before 2011-05-23 or a recording of the special attack")
        pvm = R.defs.get(f"pvm_{stem}_sa")
        pvp = R.defs.get(f"pvp_{stem}_sa")
        for what, d in (("pvm", pvm), ("pvp", pvp)):
            if d:
                txt = "\n".join(R.body(*d))
                w.fact(f"{k}-{what}-effect", "combat", f"{what.upper()} effect of the {name} special attack: accuracy and damage multipliers, hits, side effects.", [], "unknown",
                       needs="dated recording or wiki line for the special attack", note="ours: " + (text_ops(txt) or "see impl"), impl="%s:%d" % d)
        for kind, sub, needs in (("animation", "anim", "dated recording of the special attack"), ("graphic", "spotanim", "dated recording of the special attack"),
                                 ("sound", "sound", "dated recording of the special attack")):
            d = pvm or pvp
            ours = text_ops("\n".join(R.body(*d))) if d else ""
            w.fact(f"{k}-{kind}", "animations" if kind != "sound" else "sounds", f"{kind.capitalize()} played for the {name} special attack.", [], "unknown", needs=needs,
                   note=("ours: " + ours) if ours else "IMPL GAP: no special attack script for this weapon", impl="%s:%d" % d if d else None)
        # interactions
        w.interaction(f"{k}-toggle", el, "click the special attack bar to arm it", "unknown", [], "unknown", needs="dated recording of the special bar",
                      impl=f"{sw}:{line(sw, '[if_button,combat_side:sp_attack_button]')}",
                      note="ours: " + {"dragon_battleaxe": "instant: rampage (drains stats, boosts Strength)", "excalibur": "instant: sanctuary (+8 Defence)"}.get(k, "toggles the special attack on"))
        if pvm:
            w.interaction(f"{k}-use-npc", el, "attack an npc with the special attack armed", "unknown", [], "unknown", needs="dated recording of the special attack",
                          impl=f"{spa}:{line(spa, 'pvm_%s_sa' % stem)}", note=f"ours: {spa} then @pvm_{stem}_sa")
        elif k not in ("dragon_battleaxe", "excalibur"):
            w.interaction(f"{k}-use-npc", el, "attack an npc with the special attack armed", "unknown", [], "unknown", needs="dated recording",
                          impl_gap=f"no pvm_{stem}_sa script; the weapon has sa_energy but player_special_attack.rs2 has no case", note="IMPL GAP")
        if pvp:
            w.interaction(f"{k}-use-player", el, "attack a player with the special attack armed", "unknown", [], "unknown", needs="dated recording of the special attack",
                          impl=f"{pva}:{line(pva, 'pvp_%s_sa' % stem)}", note=f"ours: {pva} then @pvp_{stem}_sa")
        elif k not in ("dragon_battleaxe", "excalibur"):
            w.interaction(f"{k}-use-player", el, "attack a player with the special attack armed", "unknown", [], "unknown", needs="dated recording",
                          impl_gap=f"no pvp_{stem}_sa script", note="IMPL GAP")
        w.interaction(f"{k}-refuse-energy", el, "use the special attack with too little energy", "unknown", [], "unknown", needs="dated recording of the message",
                      impl=f"{sw}:{line(sw, 'You don' + chr(39) + 't have enough power left')}", note='ours: mes("You don\'t have enough power left.") and the special is switched off')
        w.interaction(f"{k}-refuse-f2p", el, "use the special attack on a free-to-play world", "unknown", [], "unknown", needs="dated recording",
                      impl=f"{sw}:{line(sw, '[proc,sa_enabled]')}", note="ours: sa_enabled needs map_members, so the special attack simply does not fire")
        w.interaction(f"{k}-refuse-duel", el, "use the special attack in a Duel Arena fight with specials banned", "unknown", [], "unknown", needs="dated recording",
                      impl=f"{spa}:{line(spa, 'sa_enough_energy')}" if False else f"{sw}:{line(sw, 'duel_arena_spec_check') or 1}", note="ours: ~duel_arena_spec_check")
    system_elements(w, "special:system", combat_files("scripts/player/specwep.rs2", "scripts/player/player_special_attack.rs2", "scripts/pvp/pvp_special_attack.rs2"), "spec", "2011 source for the special attack mechanic")
    w.fact("system-regen", "combat", "Special attack energy regeneration: 10% every 30 seconds (^sa_regen_amount 100, interval 50 ticks), bar of 1000.", [], "unknown",
           needs="2011 wiki Special attack bar page or a timed recording", note=f"ours: {COMBAT_DIR}/configs/combat.constant", impl=f"{sw}:{line(sw, '[timer,sa_regen]')}")
    REVIEW.append(("special attacks, regen over open interfaces", "regen continues while the bank is open", f"{sw} comment citing the OSRS Easter update", "OSRS behaviour"))
    REVIEW.append(("special attacks, order of checks", "checks ordered as in OSRS (npc attackable, energy, delay)", f"{spa} comment 'order of checks is from osrs'", "OSRS order"))
    REVIEW.append(("special attacks, axe and hacksword order", "'order is guessed (based off OSRS)'", f"{sw}", "guess"))
    REVIEW.append(("pvp special with too little energy", "a regular attack happens instead", f"{pva} comment citing the OSRS PvM QoL update", "OSRS behaviour"))
    out = SPEC / "combat" / "special_attacks.toml"
    w.write(out)
    return w, out


def gen_topic(topic, fname, title, globs, extra=None):
    w = combat_writer(topic, title)
    system_elements(w, f"combat:{topic}", combat_files(*globs), topic, f"2011 source for this {topic} mechanic (wiki revision before 2011-05-23 or a dated recording)")
    if extra:
        extra(w)
    out = SPEC / "combat" / fname
    w.write(out)
    return w, out


def autocast_extra(w):
    R = rs2()
    ac = f"{COMBAT_DIR}/scripts/player/auto_cast.rs2"
    w.interaction("spellbook-autocast-op", "combat:autocast", "click Autocast on a combat spell in the spellbook", "unknown", [], "unknown", needs="dated recording of the autocast op",
                  impl_gap="no handler sets the autocast spell from the spellbook op; auto_cast.rs2 says it comes with the spellbook's port", note="IMPL GAP")
    w.interaction("staff-picker-select", "combat:autocast", "choose a spell in the staff's autocast picker (staff_spells interfaces)", "unknown", [], "unknown",
                  needs="dated recording", impl_gap="no [if_button,staff_spells:*] handlers", note="IMPL GAP")
    w.interaction("staff-picker-cancel", "combat:autocast", "cancel autocast from the picker or the combat tab", "unknown", [], "unknown", needs="dated recording",
                  impl_gap="no cancel handler for the 2011 interfaces (289's cancelspell goes with the port)", note="IMPL GAP")
    for f in combat_files("scripts/player/player_magic.rs2", "scripts/pvp/pvp_magic.rs2"):
        for n, l in enumerate(f.read_text().splitlines(), 1):
            if "player_autocast" in l and not l.startswith("["):
                w.interaction(f"use-{slug(f.stem)}-{n}", "combat:autocast", "attack with an autocast spell set", "unknown", [], "unknown", needs="dated recording of an autocast attack",
                              impl=f"{rel(f)}:{n}", note=f"ours: {l.strip()}")


def poison_extra(w):
    for f in combat_files("scripts/npc/npc_poison.rs2"):
        pass
    w.fact("system-poison-damage", "combat", "Poison damage per hit, interval and wearing off (severity to damage steps).", [], "unknown",
           needs="2011 wiki Poison page or a recording of a poisoned player", note=f"ours: damage (poison+4)/5 hitpoints every 30 ticks, severity falls by 1 per hit; {COMBAT_DIR}/scripts/poison.rs2",
           impl=f"{COMBAT_DIR}/scripts/poison.rs2:1")
    w.fact("system-poison-f2p", "requirements", "Nothing poisons on a free-to-play world.", [], "unknown", needs="a dated recording on a F2P world",
           note="ours: poison_player returns when map_members is false", impl=f"{COMBAT_DIR}/scripts/poison.rs2:7")
    # cache if3 rune/level values that a dated 2011 wiki revision contradicts; found by the check_specs pass
    for el, cache_v, wiki_v in [
        ("lunar cure_other runes", "1 astral, 10 earth (magic_lunar.if3:337)", "wiki Cure Other revid 527242: 1 Astral, 10 Earth, 1 Law"),
        ("lunar cure_group runes", "2 astral, 2 cosmic (magic_lunar.if3:367)", "wiki Cure Group revid 527240: 2 Astral, 2 Cosmic, 2 Law"),
        ("lunar home teleport level", "0 (magic_lunar.if3:563)", "wiki Lunar Home Teleport revid 541378: level 65, needs Lunar Diplomacy"),
        ("lunar heal_group runes", "4 astral, 2 blood, 3 law (magic_lunar.if3:767)", "wiki Heal Group revid 536769: 4 Astral, 3 Blood, 6 Law"),
        ("lunar tele_group_catherby runes", "3 astral, 3 law, 12 water (magic_lunar.if3:881)", "wiki Tele Group Catherby revid 556978: 15 Water"),
        ("lunar north_ardougne_teleport runes", "2 astral, 1 law, 5 water (magic_lunar.if3:971)", "wiki North Ardougne Teleport revid 545252: 2 Law"),
        ("shadow burst runes on the GE line", "1 air, 2 soul, 4 chaos, 2 death (zaros_staff_spells.if3)", "wiki Shadow Burst revid 553038: infobox agrees, the GE price line lists 2 Air and 1 Death"),
    ]:
        REVIEW.append((el, cache_v, wiki_v, "cache and a dated 2011 wiki revision disagree; the spec keeps the cache until Tyler decides"))
    REVIEW.append(("poison, damage per tick and interval", "(severity+4)/5 hp every 30 ticks", f"{COMBAT_DIR}/scripts/poison.rs2", "OSRS mechanic assumed; no 2011 source"))


def gen_combat():
    outs = [gen_attack_styles(), gen_special_attacks(),
            gen_topic("autocast", "autocast.toml", "Autocast", ["scripts/player/auto_cast.rs2", "scripts/player/spells/scripts/*.rs2", "scripts/pvp/spells/scripts/*.rs2"], autocast_extra),
            gen_topic("poison", "poison.toml", "Poison: players, npcs and weapon poisoning", ["scripts/poison.rs2", "scripts/weapon_poison.rs2", "scripts/npc/npc_poison.rs2"], poison_extra),
            gen_topic("formulae", "formulae.toml", "Combat formulae: stats, hit rolls, max hit, xp, hitmarks",
                      ["scripts/player/player_combat_stat.rs2", "scripts/player/player_combat.rs2", "scripts/player/player_melee.rs2", "scripts/player/player_ranged.rs2",
                       "scripts/player/player_magic.rs2", "scripts/hitmark.rs2", "scripts/projectile.rs2"]),
            gen_topic("flow", "flow.toml", "Combat flow: npc and player attacks, pvp, skull, death",
                      ["scripts/npc/*.rs2", "scripts/pvp/pvp_combat.rs2", "scripts/pvp/pvp_melee.rs2", "scripts/pvp/pvp_ranged.rs2", "scripts/pvp/pvp_magic.rs2", "scripts/pvp/pk_skull.rs2",
                       "scripts/player/auto_retaliate.rs2"])]
    return outs


# ----------------------------------------------------------------------------- review list
REVIEW_KEYS = [("osrs", "OSRS"), ("void", "Void-634"), ("289", "289 build"), ("unverified", "unverified"), ("stand-in", "stand-in"),
               ("guess", "guess"), ("emulator", "emulator"), ("no idea", "guess")]


def gen_review():
    """docs/spec/647/REVIEW/spells.md: every value in the spell, prayer and combat scripts that a comment ties to a non-May-2011 source."""
    rows = list(REVIEW)
    for d in ("skill_prayer", "skill_magic", "skill_combat"):
        for p in sorted((SCRIPTS / d).rglob("*")):
            if p.suffix not in (".rs2", ".dbrow", ".enum", ".constant") or "/_unpack/" in str(p):
                continue
            for n, l in enumerate(p.read_text(errors="replace").splitlines(), 1):
                if "//" not in l:
                    continue
                low = l.lower()
                hit = [lab for k, lab in REVIEW_KEYS if re.search(r"(?<![a-z0-9])" + re.escape(k) + r"(?![a-z])" if k != "289" else r"\b289", low.split("//", 1)[1])]
                if not hit:
                    continue
                code, _, cm = l.partition("//")
                value = (code.strip() + "  // " if code.strip() else "") + cm.strip()
                rows.append((f"{rel(p)}:{n}", value[:220].replace("|", "/"), ", ".join(dict.fromkeys(hit)),
                             "comment says the value or order is not from May 2011"))
    out = SPEC / "REVIEW" / "spells.md"
    out.parent.mkdir(parents=True, exist_ok=True)
    lines = ["<!-- GENERATED by .claude/skills/feature-spec/scripts/gen_spells.py; rerun it, do not edit by hand. -->",
             "# Review list: spells, prayers and combat", "",
             "Every line is a value in our scripts that a comment ties to OSRS, Void-634, the 289 build, a guess or a stand-in, not to May 2011.",
             "Format: element | value | source | why. Tyler decides each one.", ""]
    for e, v, s, y in rows:
        lines.append(f"- {e} | {v} | {s} | {y}")
    out.write_text("\n".join(lines) + "\n")
    return out, len(rows)


# ----------------------------------------------------------------------------- main
def main():
    which = sys.argv[1] if len(sys.argv) > 1 else "all"
    t0 = time.time()
    outs = []
    if which in ("spells", "all"):
        for k in BOOKS:
            w, out, n = gen_book(k)
            print(f"{rel(out)}: {len(w.facts)} facts, {len(w.interactions)} interactions")
            outs.append(out)
    if which in ("prayers", "all"):
        w, out = gen_prayers()
        print(f"{rel(out)}: {len(w.facts)} facts, {len(w.interactions)} interactions")
        outs.append(out)
    if which in ("combat", "all"):
        for w, out in gen_combat():
            print(f"{rel(out)}: {len(w.facts)} facts, {len(w.interactions)} interactions")
            outs.append(out)
    if which == "all":
        out, n = gen_review()
        print(f"{rel(out)}: {n} lines")
    print(f"done in {time.time() - t0:.1f}s")


if __name__ == "__main__":
    main()
