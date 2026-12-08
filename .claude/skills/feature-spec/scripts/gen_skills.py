#!/usr/bin/env python3
"""Generate docs/spec/647/skills/<skill>.toml: one 647 spec per skill (all 25 of May 2011).

usage: gen_skills.py [skill ...]     (default: every skill)

Everything a script can derive is derived here, no model tokens:
  * identity: stat id / name / members from content/647/scripts/player/configs/stat.enum
  * level unlocks: the 647 cache's skill guide client scripts
    (content/647/scripts/skill/client/[proc,skill_advance_guide_entry_<skill>].cs2), settled
  * training methods: dbrows/structs in skill_<name>/configs that have a level and an xp field
  * xp call sites: every stat_advance(<stat>, ..) / ~givexp(<stat>, ..) in the scripts
  * interactions: every op block in skill_<name>/ and one entry per condition branch that has a mes(..)
  * cache sweep: locs/npcs/objs whose op is one the skill uses (Chop down, Mine, Net, ...)
  * wiki (revision on or before 2011-05-23): the skill page and its training pages, one `single` fact
    per table row; level/xp disagreements with the cache guide become `conflict`s, with our config
    become IMPL MISMATCH notes; rows our scripts do not have become IMPL GAP interactions.
Statuses come from spec_check.expected_status, so the output passes the checker.
Wiki fetches are serial and cached in ~/.cache/majula-spec/.
"""
import importlib.util
import pathlib
import re
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib  # noqa: E402
from speclib import ROOT, SCRIPTS, SPEC, cache, handlers, SpecWriter  # noqa: E402


def _load(name):
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


gen_spec = _load("gen_spec")
spec_check = gen_spec.spec_check
wiki_page, strip_wiki = gen_spec.wiki_page, gen_spec.strip_wiki

OUT = SPEC / "skills"
GEN = "gen_skills.py"
MAX_BYTES = 900_000
REL = lambda p: str(pathlib.Path(p).relative_to(ROOT))  # noqa: E731

# (stat key in stat.enum, display name, wiki page, guide key, folder under content/647/scripts or None)
SKILLS = [
    ("attack", "Attack", "Attack", "attack", None),
    ("defence", "Defence", "Defence", "defence", None),
    ("strength", "Strength", "Strength", "strength", None),
    ("hitpoints", "Constitution", "Constitution", "hitpoints", None),
    ("ranged", "Ranged", "Ranged", "ranged", None),
    ("prayer", "Prayer", "Prayer", "prayer", "skill_prayer"),
    ("magic", "Magic", "Magic", "magic", None),
    ("cooking", "Cooking", "Cooking", "cooking", "skill_cooking"),
    ("woodcutting", "Woodcutting", "Woodcutting", "woodcutting", "skill_woodcutting"),
    ("fletching", "Fletching", "Fletching", "fletching", "skill_fletching"),
    ("fishing", "Fishing", "Fishing", "fishing", "skill_fishing"),
    ("firemaking", "Firemaking", "Firemaking", "firemaking", "skill_firemaking"),
    ("crafting", "Crafting", "Crafting", "crafting", "skill_crafting"),
    ("smithing", "Smithing", "Smithing", "smithing", "skill_smithing"),
    ("mining", "Mining", "Mining", "mining", "skill_mining"),
    ("herblore", "Herblore", "Herblore", "herblore", "skill_herblore"),
    ("agility", "Agility", "Agility", "agility", "skill_agility"),
    ("thieving", "Thieving", "Thieving", "thieving", "skill_thieving"),
    ("slayer", "Slayer", "Slayer", "slayer", None),
    ("farming", "Farming", "Farming", "farming", None),
    ("runecraft", "Runecrafting", "Runecrafting", "runecraft", "skill_runecraft"),
    ("hunter", "Hunter", "Hunter", "hunter", None),
    ("construction", "Construction", "Construction", "construction", None),
    ("animallore", "Summoning", "Summoning", "summoning", "skill_animallore"),
    ("rand", "Dungeoneering", "Dungeoneering", "dungeoneering", None),
]
# combat skills and spells are owned by the spells generator: link, don't repeat
LINKED = {"attack", "defence", "strength", "hitpoints", "ranged", "magic", "prayer"}
LINK_TEXT = "docs/spec/647/spells (spells, prayers, combat formulas), docs/spec/647/items (item stats), docs/spec/647/npcs (npc stats)"
FOLDERS = {"prayer": "skill_prayer", "animallore": "skill_animallore"}

# ops that train each skill: (loc|npc|obj, regex)
VERBS = {
    "woodcutting": [("loc", r"Chop down|Chop-down|Chop|Cut-down|Cut down")],
    "mining": [("loc", r"Mine|Prospect")],
    "fishing": [("npc", r"Net|Bait|Lure|Harpoon|Cage|Fish|Small Net|Big Net")],
    "thieving": [("npc", r"Pickpocket|Pick-pocket"), ("loc", r"Steal-from|Steal|Pick-lock|Pick lock")],
    "firemaking": [("loc", r"Light|Light fire"), ("obj", r"Light")],
    "cooking": [("loc", r"Cook-fish|Cook|Cook-food")],
    "smithing": [("loc", r"Smith|Smelt")],
    "crafting": [("loc", r"Spin|Weave|Fill|Pour")],
    "runecraft": [("loc", r"Craft-rune|Craft rune|Enter|Teleport")],
    "farming": [("loc", r"Rake|Harvest|Cure-plant|Prune|Check-health|Clear|Dig")],
    "hunter": [("loc", r"Set-trap|Catch|Dismantle|Lay"), ("npc", r"Catch")],
    "construction": [("loc", r"Build")],
    "animallore": [("loc", r"Infuse-pouch|Renew-points|Infuse"), ("npc", r"Renew-points|Dismiss|Interact|Store|Withdraw")],
    "slayer": [("npc", r"Get-task|Assignment|Trade|Rewards")],
    "prayer": [("obj", r"Bury|Scatter|Offer|Crush"), ("loc", r"Pray-at|Pray at|Offer")],
    "herblore": [("obj", r"Clean|Grind|Crush")],
    "agility": [("loc", r"Climb-over|Squeeze-through|Walk-across|Cross|Jump|Swing|Balance|Climb|Climb-up|Climb-down|Walk-on|Jump-over|Jump-across|Squeeze|Swing-on|Climb-across")],
    "fletching": [("obj", r"Cut|Fletch|Carve")],
}
SKIP_ROW_COLS = re.compile(r"msg|message|name|fail|text|string|desc", re.I)
LEVEL_COL = re.compile(r"level", re.I)
XP_COL = re.compile(r"exp|xp", re.I)
TOOL_COL = re.compile(r"tool|hatchet|axe|pick|needle|rod|net|knife|hammer|chisel", re.I)
PRODUCT_COL = re.compile(r"product|output|ore|log|item|bar|reward|result|obj|^cooked$", re.I)
# columns that name an input or hold message text: never the product of a method
NOT_PRODUCT_COL = re.compile(r"message|fail|text|uncooked|raw|input|ingredient|required|req$", re.I)
LOC_COL = re.compile(r"^(loc|npc|tree|rock|spot|stall|trap|plant|patch|obj|tree_loc|rocks?)$", re.I)

stats_enum = {}  # filled in load_stats


def norm(s):
    return re.sub(r"[^a-z0-9]+", " ", strip_wiki(str(s)).lower()).strip()


def clean_cs2(s):
    s = re.sub(r"</?col[^>]*>", "", s)
    s = s.replace("<br>", " ")
    return re.sub(r"\s+", " ", s).strip()


# --------------------------------------------------------------------------- stat.enum
def load_stats():
    path = SCRIPTS / "player/configs/stat.enum"
    sec = None
    for n, line in enumerate(path.read_text().splitlines(), 1):
        m = re.match(r"\[(\w+)\]", line)
        if m:
            sec = m.group(1)
        m = re.match(r"val=(\w+),(.*)", line)
        if m and sec:
            stats_enum.setdefault(sec, {})[m.group(1)] = (m.group(2).strip(), n)


def stat_info(key):
    for k, (v, line) in stats_enum["stats"].items():
        if v == key:
            sid, sline = int(k), line
    name = stats_enum["stat_names"][key][0]
    members = stats_enum["stat_members"][key][0].lstrip("^").lower() == "true"
    return sid, sline, name, members


# --------------------------------------------------------------------------- cs2 guide
def parse_guide(gkey):
    """[(section, entry, level, obj, title, text)] from skill_advance_guide_entry_<gkey>."""
    d = SCRIPTS / "skill/client"
    p = d / f"[proc,skill_advance_guide_entry_{gkey}].cs2"
    if not p.exists():
        return [], None, {}
    lines = p.read_text(errors="replace").splitlines()
    titles = {}
    tp = d / f"[proc,skill_advance_guide_subsection_title_{gkey}].cs2"
    if tp.exists():
        for m in re.finditer(r'case (\d+) :\s*return\("([^"]*)"', tp.read_text(errors="replace")):
            titles[int(m.group(1))] = clean_cs2(m.group(2))
    out, sec, ent = [], None, None
    ret = re.compile(r'return\((-?\d+), (\w+), "((?:[^"\\]|\\.)*)", "((?:[^"\\]|\\.)*)"\)')
    for n, line in enumerate(lines, 1):
        m = re.match(r"^    case (\d+) :", line)
        if m:
            sec = int(m.group(1))
            continue
        m = re.match(r"^            case (\d+) :", line)
        if m:
            ent = int(m.group(1))
            continue
        m = ret.search(line)
        if m and sec is not None:
            out.append(dict(sec=sec, ent=ent, level=int(m.group(1)), obj=m.group(2),
                            title=clean_cs2(m.group(3)), text=clean_cs2(m.group(4)), line=n))
    return out, REL(p), titles


# --------------------------------------------------------------------------- rs2 parser
HDR = re.compile(r"^\[([a-z_0-9]+),([^\]]+)\](.*)$")
MES = re.compile(r'(?:\bmes\(|~mesbox\(|~chatnpc\(|~chatplayer\(|~objbox\(|~doubleobjbox\()\s*"((?:[^"\\]|\\.)*)"')
CALL = re.compile(r"[@~]([a-z_0-9]+)")


def parse_rs2(files):
    """blocks: [{trigger, subject, path, line, calls, mes: [(line, cond, text)], xp: [(line, stat)]}]"""
    blocks = []
    for p in files:
        cur, stack = None, []
        for n, line in enumerate(p.read_text(errors="replace").splitlines(), 1):
            m = HDR.match(line)
            if m:
                cur = dict(trigger=m.group(1), subject=m.group(2), path=REL(p), line=n, calls=set(), mes=[], xp=[])
                blocks.append(cur)
                stack = []
                rest = m.group(3).strip()
                if rest.startswith("@") or rest.startswith("~"):
                    cur["calls"].update(CALL.findall(rest))
                continue
            if cur is None:
                continue
            code = line.split("//")[0]
            s = code.strip()
            if not s:
                continue
            cur["calls"].update(CALL.findall(s))
            if s.startswith("}"):
                if stack:
                    stack.pop()
                rest = s.lstrip("} ").strip()
                if rest.startswith("else if"):
                    stack.append("else, " + rest[len("else "):].rstrip("{ ").strip())
                elif rest.startswith("else"):
                    stack.append("else")
                elif rest.startswith("case"):
                    stack.append(rest.rstrip("{ ").strip())
            elif re.match(r"(if|case|switch_\w+|while)\b", s) and s.endswith("{"):
                stack.append(s.rstrip("{ ").strip())
            for mm in MES.finditer(s):
                inline = ""
                im = re.match(r"(if|else if)\s*(\(.*?\))\s*(?:~|@|mes|return|\w)", s)
                if im and not s.endswith("{"):
                    inline = im.group(0)[:0] + im.group(1) + " " + im.group(2)
                cond = " > ".join(stack + ([inline] if inline else []))
                cur["mes"].append((n, cond, mm.group(1)))
            for mm in re.finditer(r"(?:stat_advance|~givexp)\((\w+),", s):
                cur["xp"].append((n, mm.group(1)))
    return blocks


def rs2_files(folder):
    d = SCRIPTS / folder
    return sorted(d.rglob("*.rs2")) if d.exists() else []


def all_xp_sites():
    """{stat: [(path, line, header)]} over every non-_unpack, non-_test script."""
    out = {}
    for p in sorted(SCRIPTS.rglob("*.rs2")):
        sp = str(p)
        if "/_unpack/" in sp or "/_test/" in sp:
            continue
        hdr = None
        for n, line in enumerate(p.read_text(errors="replace").splitlines(), 1):
            m = HDR.match(line)
            if m:
                hdr = f"[{m.group(1)},{m.group(2)}]"
            code = line.split("//")[0]
            for mm in re.finditer(r"(?:stat_advance|~givexp)\((\w+),", code):
                out.setdefault(mm.group(1), []).append((REL(p), n, hdr or "?", code.strip()))
    return out


OP_TRIG = re.compile(r"^(op|ai_op|if_button|inv_button|walktrigger)")


def op_ancestors(blocks):
    """For each block key (trigger,subject) -> sorted op-trigger blocks that reach it through @label / ~proc calls."""
    by_name = {}
    for b in blocks:
        by_name.setdefault(b["subject"], []).append(b)
    callers = {}
    for b in blocks:
        for c in b["calls"]:
            for t in by_name.get(c, []):
                callers.setdefault(id(t), []).append(b)
    res = {}
    for b in blocks:
        seen, todo, ops = {id(b)}, [b], []
        while todo:
            x = todo.pop()
            if OP_TRIG.match(x["trigger"]) and x is not b:
                ops.append(f"[{x['trigger']},{x['subject']}]")
            for y in callers.get(id(x), []):
                if id(y) not in seen:
                    seen.add(id(y))
                    todo.append(y)
        res[id(b)] = sorted(set(ops))
    return res


# --------------------------------------------------------------------------- configs
def parse_configs(folder):
    """[(name, path, line, {col: [values]})] for dbrow/struct blocks under skill_<x>/configs."""
    d = SCRIPTS / folder
    rows = []
    if not d.exists():
        return rows
    for p in sorted(d.rglob("*")):
        if p.suffix not in (".dbrow", ".struct"):
            continue
        cur = None
        for n, line in enumerate(p.read_text(errors="replace").splitlines(), 1):
            m = re.match(r"^\[([^\]]+)\]", line)
            if m:
                cur = (m.group(1), REL(p), n, {})
                rows.append(cur)
                continue
            if cur is None or "=" not in line or line.startswith("//"):
                continue
            k, _, v = line.partition("=")
            if k == "data":
                col, _, val = v.partition(",")
                cur[3].setdefault(col.strip(), []).append(val.strip())
            elif k == "param":
                col, _, val = v.partition(",")
                cur[3].setdefault(col.strip(), []).append(val.strip())
    return rows


def first_int(vals):
    for v in vals:
        m = re.match(r"-?\d+", v.strip())
        if m:
            return int(m.group(0))
    return None


def methods_from(rows):
    out = []
    for name, path, line, cols in rows:
        lv = next((c for c in cols if LEVEL_COL.search(c) and not SKIP_ROW_COLS.search(c)), None)
        xc = next((c for c in cols if XP_COL.search(c) and not SKIP_ROW_COLS.search(c)), None)
        if not lv and not xc:
            continue
        level = first_int(cols[lv]) if lv else None
        xp = first_int(cols[xc]) if xc else None
        out.append(dict(name=name, path=path, line=line, cols=cols, level=level, xp=xp))
    return out


# --------------------------------------------------------------------------- wiki
def parse_tables(text):
    """[(header [str], rows [[str]])] for every {| wikitable."""
    out = []
    for tm in re.finditer(r"\{\|(.*?)\n\|\}", text, re.S):
        body = tm.group(1)
        chunks = re.split(r"\n\|-[^\n]*", body)
        header, rows = None, []
        for ch in chunks:
            ch = re.sub(r"<br\s*/?>", " / ", ch)
            lines = [l for l in ch.split("\n") if l.strip()]
            cl = [l for l in lines if (l.startswith("!") or l.startswith("|")) and not l.startswith("|+") and not l.startswith("|}")]
            hs = [l for l in cl if l.startswith("!")]
            ds = [l for l in cl if l.startswith("|")]
            if hs and not ds and header is None:
                cells = []
                for l in hs:
                    cells += re.split(r"!!", l[1:])
                header = [strip_wiki(re.sub(r"^[^|]*\|(?!\|)", "", c)) if "|" in c and "[[" not in c.split("|")[0] else strip_wiki(c) for c in cells]
            elif cl and header is not None:
                # row-header cells (! lines inside a row) are cells too, in line order
                cells = []
                for l in cl:
                    cells += re.split(r"!!" if l.startswith("!") else r"\|\|", l[1:])
                row = []
                for c in cells:
                    if "|" in c and "[[" not in c.split("|")[0] and "{{" not in c.split("|")[0]:
                        c = c.split("|", 1)[1]
                    row.append(strip_wiki(c))
                rows.append(row)
        if not (header and rows):
            continue
        # two-row header: "Gemstone | Cutting | Ring ..." over "Level | exp. | Level | exp. ...".
        # Split into one (Item, Level, Exp) table per group, item named "<row name> <group>".
        sub = [c.lower().strip(" .") for c in rows[0]]
        groups = header[1:]
        if groups and len(sub) == 2 * len(groups) and all(c in ("level", "lvl", "exp", "xp", "experience") for c in sub):
            for gi, g in enumerate(groups):
                trows = []
                for r in rows[1:]:
                    if len(r) != 1 + 2 * len(groups):
                        continue
                    base = r[0].strip()
                    if gi == 0 and g.lower() == "cutting":
                        name = base
                    else:
                        name = f"{'Gold' if base.lower() == 'none' else base} {g.lower()}"
                    trows.append([name, r[1 + 2 * gi], r[2 + 2 * gi]])
                if trows:
                    out.append((["Item", "Level", "Exp"], trows))
            continue
        # image cells the header has no column for ("[[File:..]]" -> ""): drop empty cells, leftmost first,
        # only when that makes the row exactly as wide as the header
        fixed = []
        for r in rows:
            extra = len(r) - len(header)
            if extra > 0 and sum(1 for c in r if not c.strip()) >= extra:
                r = list(r)
                for _ in range(extra):
                    r.pop(next(i for i, c in enumerate(r) if not c.strip()))
            fixed.append(r)
        out.append((header, fixed))
    return out


SKILL_WORDS = ("attack", "defence", "strength", "constitution", "hitpoints", "ranged", "prayer", "magic", "cooking",
               "woodcutting", "fletching", "fishing", "firemaking", "crafting", "smithing", "mining", "herblore",
               "agility", "thieving", "slayer", "farming", "runecrafting", "runecraft", "hunter", "construction",
               "summoning", "dungeoneering", "combat")


def drop_outdated(text):
    """Remove wiki sections the page itself flags as out of date (e.g. Crafting 'Crafting experience table')."""
    parts = re.split(r"(?m)^(?===[^=])", text)
    keep = []
    for part in parts:
        head = "\n".join(part.split("\n")[:4]).lower()
        if re.search(r"out of date|\{\{\s*(outdated|update)", head):
            continue
        keep.append(part)
    return "".join(keep)


def only_outdated(text):
    """The sections drop_outdated() removes: quoted in claims so a checker reading the whole page sees why they differ."""
    kept = drop_outdated(text)
    parts = re.split(r"(?m)^(?===[^=])", text)
    return "".join(p for p in parts if p not in kept)


def wiki_rows(text, skill="", outdated=False):
    """[(level:int, name:str, xp:str|None)] from the level/name/xp columns of every table.

    Strict on purpose (each rule removed facts the verify pass proved wrong):
    - the level column is "level"/"lvl"/"req" or "<this skill> level"; a header naming another skill,
      combat, a floor, a boost or members is not a level column;
    - a level cell must be one plain number ("53", "53+"); bands ("8-60", "68 - 80"), two requirements
      ("85 Combat; 35 Slayer") and notes ("53+ (27+ ...)") are skipped;
    - xp columns per hour/hr are not xp per action; an xp cell that is not one plain number gives no xp;
    - a name must hold letters and not be a yes/no flag.
    """
    skill = skill.lower()
    res = []
    for ti, (header, rows) in enumerate(parse_tables(only_outdated(text) if outdated else drop_outdated(text))):
        low = [h.lower().strip() for h in header]

        def is_level(h):
            if h in ("level", "lvl", "req", "requirement", "level required", "level req", "levels", f"{skill} level",
                     f"{skill} level required", f"level ({skill})"):
                return True
            if "level" not in h or re.search(r"boost|floor|member|combat|cost|price|bonus|time|hour|start|finish|end|target|goal", h):
                return False
            return not any(w in h for w in SKILL_WORDS if not (skill and (w in skill or skill in w)))
        li = next((i for i, h in enumerate(low) if is_level(h)), None)
        if li is None or any(re.search(r"destination|route", h) for h in low):
            continue  # travel tables (balloon "Destination | Log type | Firemaking level") are not training levels
        xi = next((i for i, h in enumerate(low) if re.search(r"\bxp\b|exp|experience", h)
                   and not re.search(r"hour|/h\b|\bhr\b|per h|total|time|bonus|needed", h)), None)
        ni = next((i for i, h in enumerate(low) if i != li and i != xi and not re.search(r"member|p2p|f2p|butler|cost|price", h)
                   and re.search(r"name|item|tree|rock|ore|fish|creature|method|activity|product|log|herb|bar|rune|spell|animal|monster|obstacle|course|potion|pouch|familiar|seed|plant|cape|armou?r|weapon|trap|trick|stall|npc|unlock|use|reward|^what\b", h)), None)
        for r in rows:
            if li >= len(r):
                continue
            m = re.fullmatch(rf"\s*(?:(?:level|{re.escape(skill)})\s*)?(\d{{1,3}})\s*\+?\s*(?:\([^()]*\))?\s*", r[li], re.I)
            if not m or not 0 < int(m.group(1)) <= 120:
                continue
            def ok_name(c):
                c = c.strip()
                return bool(re.search(r"[A-Za-z]{2}", c)) and c.lower() not in ("yes", "no", "n/a", "none", "members", "free")
            if ni is not None:
                name = r[ni] if ni < len(r) and ok_name(r[ni]) else ""
            else:
                name = next((c for i, c in enumerate(r) if i not in (li, xi) and ok_name(c)), "")
            name = name.strip(" /")
            name = re.sub(r"^([a-z]+)(?=[A-Z])", lambda mm: "" if name[len(mm.group(1)):].lower().startswith(mm.group(1)) else mm.group(1), name)
            if not name or " / " in name:
                continue
            xp = r[xi].strip() if xi is not None and xi < len(r) else None
            if xp is not None and not re.fullmatch(r"\d[\d,]*(\.\d+)?", xp):
                xp = None
            if re.search(r"\d\s*\+", r[li].split("(")[0]) and not outdated:
                PLUS.add((name.strip(), int(m.group(1))))  # "70+": the claim keeps the plus
            res.append((int(m.group(1)), name.strip(), xp, ti, " | ".join(h.strip() for h in header)))
    return res


PLUS = set()
OLD = {}  # wiki source id -> [(level, name, xp)] from the sections the page marks out of date


def okey(n):
    k = re.sub(r"\s+", " ", strip_wiki(str(n)).lower()).strip()
    return re.sub(r"^cut ", "", k)


def old_note(name, src, lvl, xp):
    """'; the page's section marked out of date gives ...' for rows of that section that differ."""
    alt = sorted({(o[0], o[2]) for o in OLD.get(src, []) if okey(o[1]) == okey(name)} - {(lvl, xp)}, key=str)
    if not alt:
        return ""
    return ("; the page's section marked out of date lists it at " +
            "; ".join(f"level {a[0]}" + (f", xp {a[1]}" if a[1] else "") for a in alt))


def plus_lvl(name, lvl):
    return f"{lvl}+" if (name, lvl) in PLUS else f"{lvl}"


def fetch(title):
    try:
        return wiki_page(title)
    except Exception as e:  # network/mirror down: the spec says so, never guesses
        print(f"  wiki fetch failed for {title}: {e}", file=sys.stderr)
        return None


# --------------------------------------------------------------------------- generation
class Ctx:
    pass


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")


def guide_by_obj(guide):
    d = {}
    for g in guide:
        d.setdefault(g["obj"], []).append(g)
    return d


def level_xp_len():
    s = (ROOT / "rs-engine/rs-stat/build.rs").read_text()
    m = re.search(r"LEVEL_XP: \[i32; (\d+)\]", s)
    return int(m.group(1)) if m else None


def gen_skill(sk, xp_sites, review, tally):
    key, disp, wpage, gkey, folder = sk
    sid, sline, sname, members = stat_info(key)
    w = SpecWriter(f"skill-{slug(disp)}", disp, "skill", members, GEN)
    guide, gpath, titles = parse_guide(gkey)
    has_folder = bool(folder and (SCRIPTS / folder).exists())
    gap_why = f"no skill_{gkey} scripts" if not has_folder and key not in LINKED else None

    # ---- identity
    cs2 = None
    if guide:
        cs2 = w.source(f"cs2-guide-{gkey}", "cache", ref=f"cs2:[proc,skill_advance_guide_entry_{gkey}]")
    w.fact("identity-stat", "identity",
           f"{disp}: stat id {sid} ('{key}' in stat.enum), display name '{sname}', {'members' if members else 'free-to-play'} skill.",
           [cs2] if cs2 else [], "settled" if cs2 else "unknown",
           impl=f"content/647/scripts/player/configs/stat.enum:{sline}",
           note="id/name/members come from our stat.enum; the skill-guide client script of the 647 cache lists this skill by the same name" if cs2 else None,
           needs=None if cs2 else "a 2011 source for the stat's name and members flag")
    # ---- links
    if key in LINKED:
        w.fact("links-owner", "links",
               f"{disp} training in combat, spells and prayers is specced by other generators: {LINK_TEXT}.",
               [], "unknown", needs="see the linked specs; this file only holds the skill view (level unlocks, xp sites)")
    w.fact("links-others", "links", "Item stats, npc stats, loc placement, the skill guide interface and the level-up interface are specced in docs/spec/647/items, npcs, world and interfaces.",
           [], "unknown", needs="see the linked specs; they own those facts")

    # ---- xp table / cap
    n99 = level_xp_len()
    exp_pg = fetch("Experience")
    if exp_pg and "13,034,431" in exp_pg[3]:
        src = w.source("wiki-experience", "wiki", ref=f"Experience, revid {exp_pg[1]}", date=exp_pg[2], url=f"{gen_spec.WIKI_URL}{exp_pg[1]}")
        w.fact("xp-table", "xp", "Level 99 needs 13,034,431 xp (wiki Experience page, level table).",
               [src], "single", impl="rs-engine/rs-stat/src/lib.rs:177",
               note=f"get_level_by_exp is lib.rs:177, get_exp_by_level lib.rs:191; our LEVEL_XP table has {n99} levels (xp stored at 10x)",
               needs="a second 2011 source (recording of a level-99 xp bar)")
    else:
        w.fact("xp-table", "xp", "The xp needed per level.", [], "unknown", impl="rs-engine/rs-stat/src/lib.rs:177",
               needs="the 2011 wiki Experience page, or a recording")
    if key == "rand":
        dg = fetch("Dungeoneering")
        if dg and re.search(r"120", dg[3]):
            src = w.source("wiki-dungeoneering", "wiki", ref=f"Dungeoneering, revid {dg[1]}", date=dg[2], url=f"{gen_spec.WIKI_URL}{dg[1]}")
            w.fact("xp-cap-120", "levels", "Dungeoneering levels up to 120 (the wiki Dungeoneering page, before the cutoff, mentions level 120).",
                   [src], "single", impl="rs-engine/rs-stat/src/lib.rs:191",
                   note=f"IMPL GAP: our LEVEL_XP table stops at level {n99} (rs-stat/build.rs:29); get_exp_by_level clamps above it",
                   needs="a second 2011 source for the 120 cap and its xp thresholds")
        else:
            w.fact("xp-cap-120", "levels", "Dungeoneering's level cap.", [], "unknown",
                   impl="rs-engine/rs-stat/src/lib.rs:191", needs="the 2011 wiki Dungeoneering page (no revision before the cutoff was fetched)")

    # ---- guide unlocks (cache, settled)
    gfacts = {}
    for g in guide:
        if g["level"] < 0:
            continue
        sec = titles.get(g["sec"], f"section {g['sec']}")
        claim = f"Level {g['level']}: {g['title']} ({sec}). Guide text: {g['text']}"
        fid = w.fact(f"guide-{g['sec']}-{g['ent']}-{slug(g['title'])[:30]}", "levels", claim, [cs2], "settled",
                     impl=gpath + f":{g['line']}" if False else None,
                     note=f"{gpath}:{g['line']}")
        gfacts[fid] = g

    # ---- wiki rows
    wrows = []  # (level, name, xp, source id, page title, section)
    wtab = {}  # wrows index -> (table index, columns, revid)
    seen_rev = set()
    for suffix_title in (wpage, f"Free-to-play {wpage} training", f"Pay-to-play {wpage} training", f"{wpage} training"):
        pg = fetch(suffix_title)
        time.sleep(0)
        if not pg or pg[1] in seen_rev:
            continue
        seen_rev.add(pg[1])
        src = w.source(f"wiki-{slug(pg[0])}", "wiki", ref=f"{pg[0]}, revid {pg[1]}", date=pg[2], url=f"{gen_spec.WIKI_URL}{pg[1]}")
        for lvl, name, xp, ti, cols in wiki_rows(pg[3], disp):
            wrows.append((lvl, name, xp, src, pg[0], "xp" if "training" in pg[0].lower() else "levels"))
            wtab[len(wrows) - 1] = (cols, cols, pg[1])
        OLD[src] = [(lvl, name, xp) for lvl, name, xp, ti, cols in wiki_rows(pg[3], disp, outdated=True)]
    # dedupe identical rows from several pages
    # a page reached under two titles (redirects) is read once: see seen_rev above

    # ---- training methods from configs
    methods = []
    if has_folder and key not in LINKED:
        methods = methods_from(parse_configs(folder))
    gobj = guide_by_obj(guide)
    objs = cache("obj")
    used_wiki = set()
    for mt in methods:
        prod = None
        for col, vals in mt["cols"].items():
            if NOT_PRODUCT_COL.search(col):
                continue
            for v in vals:
                if v in objs and (PRODUCT_COL.search(col) or prod is None):
                    prod = v if prod is None or PRODUCT_COL.search(col) else prod
        mt["product"] = prod
        # wiki match by name
        nm = {norm(mt["name"]), norm(mt["name"].replace("_", " "))}
        if prod:
            nm.add(norm(prod))
            if prod in objs:
                nm.add(norm(objs[prod].get("name", "")))
        match = None
        for i, r in enumerate(wrows):
            if norm(r[1]) in nm and norm(r[1]):
                match = (i, r)
                break
        mt["wiki"] = match
        if match:
            used_wiki.add(match[0])
        pn = norm(objs[prod].get("name", "")) if prod in objs else ""
        gm = [g for g in gobj.get(prod, []) if g["level"] >= 0 and pn and pn == norm(re.sub(r"^Members:\s*", "", g["title"]))] if prod else []
        mt["guide"] = gm[0] if len(gm) == 1 else None
    shared = {}
    for mt in methods:
        if mt["wiki"]:
            shared.setdefault(mt["wiki"][0], []).append(mt["name"])
    for mt in methods:
        if mt["wiki"] and len(shared[mt["wiki"][0]]) > 1:
            mt["shared_note"] = (f"wiki row '{mt['wiki'][1][1]}' (level {mt['wiki'][1][0]}) fits {len(shared[mt['wiki'][0]])} config methods "
                                 f"({', '.join(shared[mt['wiki'][0]])}) and names none of them, so it is not used as a source for any")
            mt["wiki"] = None

    for mt in methods:
        notes = []
        srcs, status = [], "unknown"
        lvl = mt["level"]
        ours = f"level {lvl if lvl is not None else '?'}, xp {mt['xp'] / 10 if mt['xp'] is not None else '?'} per action (config xp is in tenths)"
        claim = f"Training method '{mt['name']}': our config says {ours}."
        g = mt["guide"]
        if g:
            srcs, status = [cs2], "settled"
            claim = f"Training method '{mt['name']}': level {g['level']} to use (647 skill guide '{g['title']}')."
            if lvl is not None and lvl != g["level"]:
                notes.append(f"IMPL BUG: config level {lvl} but the 647 skill guide level is {g['level']} ({gpath}:{g['line']})")
        if mt["wiki"]:
            i, r = mt["wiki"]
            wl = f"wiki '{r[1]}': level {plus_lvl(r[1], r[0])}" + (f", xp {r[2]}" if r[2] else "")
            # the same page can list the item again in another table with other numbers: quote them all
            alt = sorted({(o[0], o[2]) for o in wrows if o is not r and o[3] == r[3] and okey(o[1]) == okey(r[1])}
                         - {(r[0], r[2])}, key=str)
            if alt:
                wl += "; the same page also lists it at " + "; ".join(
                    f"level {plus_lvl(r[1], a[0])}" + (f", xp {a[1]}" if a[1] else "") for a in alt)
            wl += old_note(r[1], r[3], r[0], r[2])
            if not g:
                srcs, status = [r[3]], "single"
                claim = f"Training method '{mt['name']}': {wl}."
            else:
                claim += f" {wl}."
                srcs = srcs + [r[3]]
            if lvl is not None and lvl != r[0] and not g:
                notes.append(f"IMPL MISMATCH: config level {lvl}, wiki level {r[0]}")
            try:
                wxp = float(r[2].replace(",", "")) if r[2] else None
            except ValueError:
                wxp = None
            tol = 0.99 if wxp == int(wxp) and "." not in r[2] else 0.051
            # a wiki total that includes an earlier step (Cooking "Meat pizza" 169 = plain pizza bake 143 + topping 26):
            # another row of the same table, same last word, holds exactly the difference
            base_step = None
            if wxp is not None and mt["xp"] is not None and abs(mt["xp"] / 10 - wxp) > tol:
                last = norm(r[1]).split()[-1:] if norm(r[1]) else []
                for o in wrows:
                    if o is r or o[3] != r[3] or not o[2] or norm(o[1]).split()[-1:] != last:
                        continue
                    try:
                        ox = float(o[2].replace(",", ""))
                    except ValueError:
                        continue
                    if abs(mt["xp"] / 10 + ox - wxp) <= tol:
                        base_step = o
                        break
            if wxp is not None and mt["xp"] is not None and 0 < abs(mt["xp"] / 10 - wxp) <= tol:
                notes.append(f"config stores xp in tenths ({mt['xp']}); the wiki's {r[2]} rounds to {mt['xp'] / 10}")
            if base_step is not None:
                review.append(f"skill:{key}:{mt['name']} | config xp {mt['xp'] / 10} vs wiki xp {r[2]} | {mt['path']}:{mt['line']}; wiki {r[4]} "
                              f"(source {r[3]}) | config equals wiki {r[2]} minus '{base_step[1]}' {base_step[2]}; the wiki does not say {r[2]} is cumulative")
                notes.append(f"wiki xp {r[2]} for '{r[1]}' is the total with '{base_step[1]}' ({base_step[2]} xp); "
                             f"this step alone: {r[2]} - {base_step[2]} = config xp {mt['xp'] / 10}")
            elif wxp is not None and mt["xp"] is not None and abs(mt["xp"] / 10 - wxp) > tol:
                notes.append(f"XP CONFLICT: config xp {mt['xp'] / 10}, wiki xp {r[2]}")
                review.append(f"skill:{key}:{mt['name']} | config xp {mt['xp'] / 10} vs wiki xp {r[2]} | "
                              f"{mt['path']}:{mt['line']}; wiki {r[4]} (source {r[3]}) | config and dated 2011 wiki disagree; decide which is 2011")
        if mt.get("shared_note"):
            notes.append(mt["shared_note"])
        cols = "; ".join(f"{c}={','.join(v)[:60]}" for c, v in list(mt["cols"].items())[:14])
        if status != "unknown":
            notes.insert(0, f"ours: {ours}")
        notes.append(f"config row {mt['path']}:{mt['line']}: {cols}")
        if status == "unknown":
            w.fact(f"method-{slug(mt['name'])}", "xp", claim, [], "unknown", impl=f"{mt['path']}:{mt['line']}",
                   note=" | ".join(notes), needs="the 2011 wiki training page or guide entry for this method")
        else:
            w.fact(f"method-{slug(mt['name'])}", "xp", claim, srcs, status, impl=f"{mt['path']}:{mt['line']}",
                   note=" | ".join(notes), needs="a second 2011 source" if status == "single" else None)

    # ---- wiki facts (levels conflicts with the cache guide)
    gnames = {}
    for fid, g in gfacts.items():
        if "(" in g["title"] or g["sec"] != 0:
            continue  # other sections are sub-methods (barbarian firemaking) with their own levels
        gnames.setdefault(norm(re.sub(r"^Members:\s*", "", g["title"])), []).append((fid, g))
    conflicts = 0
    def rkey(n):  # row identity keeps "+" (Antipoison+ is not Antipoison)
        return re.sub(r"\s+", " ", strip_wiki(str(n)).lower()).strip()
    same, tabs = {}, {}
    for i, (lvl, name, xp, src, ptitle, sect) in enumerate(wrows):
        same.setdefault((rkey(name), src, wtab[i][0]), []).append(lvl)
        tabs.setdefault((rkey(name), src), set()).add(wtab[i][0])
    done_groups = set()
    for i, (lvl, name, xp, src, ptitle, sect) in enumerate(wrows):
        gm = gnames.get(norm(name))
        ti, cols = wtab[i][0], wtab[i][1]
        claim = f"{ptitle}: {name}: level {plus_lvl(name, lvl)}" + (f", xp {xp}" if xp else "") + old_note(name, src, lvl, xp) + "."
        lv = same[(rkey(name), src, ti)]
        if len(tabs[(rkey(name), src)]) > 1:
            gm = None
            others = [f"{wrows[j][0]}" + (f", xp {wrows[j][2]}" if wrows[j][2] else "") + f" in the table with columns '{wtab[j][1]}'" for j in range(len(wrows))
                      if wrows[j][3] == src and rkey(wrows[j][1]) == rkey(name) and wtab[j][0] != ti]
            claim = (f"{ptitle}, table with columns '{cols}': {name}: level {lvl}" + (f", xp {xp}" if xp else "")
                     + f". The page also lists '{name}' at level {'; '.join(others)}" + old_note(name, src, lvl, xp) + ".")
        if len(lv) > 1:
            gm = None
            if (rkey(name), src, ti) in done_groups:
                continue
            done_groups.add((rkey(name), src, ti))
            claim = (f"{ptitle}, table(s) with columns '{cols}': {len(lv)} rows are named '{name}', at levels "
                     f"{', '.join(str(x) for x in sorted(lv))}.")
            w.fact(f"wiki-{sect}-{slug(name)[:40]}-rows", sect, claim, [src], "single",
                   needs="a second 2011 source (recording or the 647 cache)")
            continue
        if gm and len(gm) == 1 and gm[0][1]["level"] != lvl and sect == "levels":
            fid, g = gm[0]
            # replace the settled guide fact by a conflict that keeps both sides
            for f in w.facts:
                if f["id"] == fid:
                    f.clear()
                    f.update(id=fid, section="levels", claim=f"Level to use '{name}': the 647 skill guide and the wiki disagree.",
                             sources=[], status="conflict", note=f"{gpath}:{g['line']}",
                             alternatives=[dict(claim=f"Level {g['level']} (cache skill guide '{g['title']}')", sources=[cs2]),
                                           dict(claim=f"Level {lvl} (wiki {ptitle}, row '{name}')", sources=[src])])
                    conflicts += 1
            continue
        w.fact(f"wiki-{sect}-{slug(name)[:40]}-{lvl}", sect, claim, [src], "single",
               needs="a second 2011 source (recording or the 647 cache)")
    tally["conflict"] += conflicts

    # ---- xp call sites
    sites = xp_sites.get(key, [])
    for path, ln, hdr, code in sites:
        w.fact(f"xpsite-{slug(pathlib.Path(path).stem)}-{ln}", "xp",
               f"Our scripts grant {disp} xp at {hdr}: `{code[:100]}`.", [], "unknown", impl=f"{path}:{ln}",
               needs="the 2011 xp amount for this action (wiki training page, guide or recording)")

    # ---- interactions: blocks in the skill folder
    nint = [0]
    hs = handlers()

    def add(eid, element, action, outcome, srcs, status, **kw):
        nint[0] += 1
        w.interaction(eid, element, action, outcome, srcs, status, **kw)

    blocks = []
    if has_folder and key not in LINKED or key == "prayer" and has_folder:
        blocks = parse_rs2(rs2_files(folder))
    anc = op_ancestors(blocks) if blocks else {}
    for b in blocks:
        trig = f"[{b['trigger']},{b['subject']}]"
        reached = anc.get(id(b), [])
        is_op = bool(OP_TRIG.match(b["trigger"]))
        if not (is_op or b["mes"] or b["xp"] or reached):
            continue
        via = f" (reached from {', '.join(reached[:6])}{' ...' if len(reached) > 6 else ''})" if reached and not is_op else ""
        base = f"{slug(b['trigger'])}-{slug(b['subject'])[:40]}-{b['line']}"
        if is_op or reached or b["xp"]:
            xpn = f"; grants xp at line(s) {', '.join(str(x[0]) for x in b['xp'])}" if b["xp"] else ""
            add(f"ix-{base}", f"{b['trigger']}:{b['subject']}", f"{b['trigger']} {b['subject']}{via}",
                "unknown", [], "unknown", impl=f"{b['path']}:{b['line']}",
                note=f"our handler {trig}{xpn}",
                needs="the 2011 outcome of this action (wiki, guide or recording)")
        for ln, cond, text in b["mes"]:
            add(f"ix-{base}-L{ln}", f"{b['trigger']}:{b['subject']}",
                f"{b['trigger']} {b['subject']}{via}" + (f" when {cond}" if cond else ""), "unknown", [], "unknown",
                impl=f"{b['path']}:{ln}", note=f"ours: message \"{text}\"" + (f" under {cond}" if cond else ""),
                needs="the 2011 message/outcome for this branch (wiki, guide or recording)")

    # ---- interactions: config methods -> visible ops on their loc/npc
    verbs = VERBS.get(key, [])
    locs, npcs, objs_c = cache("loc"), cache("npc"), cache("obj")
    kinds = {"loc": (locs, "oploc", "op"), "npc": (npcs, "opnpc", "op"), "obj": (objs_c, "opheld", "iop")}
    for mt in methods:
        subj = None
        for col, vals in mt["cols"].items():
            if LOC_COL.match(col):
                for v in vals:
                    for kind in ("loc", "npc"):
                        if v in kinds[kind][0]:
                            subj = (kind, v, vals)
                            break
                    if subj:
                        break
            if subj:
                break
        if not subj:
            continue
        kind, v, vals = subj
        tbl, trg, pre = kinds[kind]
        blk = tbl[v]
        cat = blk.get("category")
        for opn, opname in blk.ops(pre).items():
            if not any(re.fullmatch(rx, opname) for _k, rx in verbs):
                continue
            impl = hs.exact(f"{trg}{opn}", v) or (hs.exact(f"{trg}{opn}", f"_{cat}") if cat else None)
            kw = dict(impl=impl) if impl else dict(impl_gap=f"no [{trg}{opn},{v}] handler")
            wm = mt["wiki"][1] if mt["wiki"] else None
            others = f" other {kind}s in the row: {', '.join(vals[1:6])}" if len(vals) > 1 else ""
            add(f"ix-method-{slug(mt['name'])}-{trg}{opn}", f"{kind}:{v}", f"{trg}{opn} {opname} ({mt['name']})",
                f"Wiki: level {wm[0]}" + (f", xp {wm[2]}" if wm[2] else "") if wm else "unknown",
                [wm[3]] if False else ([mt["wiki"][1][3]] if wm else []), "single" if wm else "unknown",
                note=f"config row {mt['path']}:{mt['line']} (level {mt['level']}, xp {mt['xp'] / 10 if mt['xp'] is not None else '?'});{others}",
                needs=None if not wm else "a second 2011 source", **kw)

    # ---- interactions: wiki methods our scripts do not match
    for i, r in enumerate(wrows):
        if i in used_wiki or r[5] != "xp":
            continue
        gap = gap_why or f"no script found by name match for '{r[1]}' in skill_{gkey}"
        if key in LINKED:
            gap = f"{disp} training lives in combat/spell scripts (see links); no per-method handler matched '{r[1]}'"
        add(f"ix-wiki-{slug(r[1])[:40]}-{r[0]}", f"wiki:{key}:{slug(r[1])}", f"train {disp} with {r[1]}",
            f"Wiki '{r[4]}', row '{r[1]}': level {plus_lvl(r[1], r[0])}" + (f", xp {r[2]}" if r[2] else ""), [r[3]], "single",
            impl_gap=gap, needs="a second 2011 source (recording or the 647 cache)")

    # ---- cache sweep
    sweep = 0
    for kind, rx in verbs:
        tbl, trg, pre = kinds[kind]
        for k, b in tbl.items():
            for opn, opname in b.ops(pre).items():
                if not re.fullmatch(rx, opname):
                    continue
                cat = b.get("category")
                impl = hs.exact(f"{trg}{opn}", k) or (hs.exact(f"{trg}{opn}", f"_{cat}") if cat else None)
                kw = dict(impl=impl) if impl else dict(impl_gap=gap_why or f"no [{trg}{opn},{k}] handler")
                nm = b.get("name", k)
                add(f"ix-cache-{kind}-{slug(k)[:40]}-{opn}", f"{kind}:{k}", f"{trg}{opn} {opname} on {nm}",
                    "unknown", [], "unknown", note=f"cache {kind} '{k}' shows op {opn} '{opname}' (all.{kind}:{b.line})",
                    needs="the 2011 outcome (wiki, guide or recording); the cache only proves the option is shown", **kw)
                sweep += 1
    if key == "animallore":
        w.fact("summoning-media", "other",
               "Summoning outcomes (pouch infusing, familiar timers, special moves, Beast of Burden) need dated recordings frame by frame, not analogy.",
               [], "unknown", needs="dated 2010-11 recordings (see recordings-matrix and the summoning proof-by-media rule)")
    tally["sweep"] += sweep
    apply_known_conflicts(w, key)
    return w, nint[0], bool(wrows), bool(guide)


def write_parts(w, path):
    """Write one spec, splitting its interactions over <skill>_N.toml files when it passes MAX_BYTES."""
    for old in path.parent.glob(f"{path.stem}_[0-9]*.toml"):  # stale parts of an earlier, bigger run
        if old.read_text().startswith("# GENERATED"):
            old.unlink()
    text = w.text()
    if len(text.encode()) <= MAX_BYTES:
        w.write(path)
        return [path]
    inter = w.interactions
    base_ints = []
    w.interactions = []
    head = w.text()
    budget = MAX_BYTES - len(head.encode()) - 20_000
    parts, cur, size = [], [], 0
    for e in inter:
        sz = len(str(e)) + 60
        if size + sz > MAX_BYTES - 120_000 and cur:
            parts.append(cur)
            cur, size = [], 0
        cur.append(e)
        size += sz
    parts.append(cur)
    written = []
    allsrc = {s["id"]: s for s in w.sources}
    for n, chunk in enumerate(parts, 1):
        fid = w.feature["id"] if n == 1 else f"{w.feature['id']}-part{n}"
        part = SpecWriter(fid, w.feature["name"] + ("" if n == 1 else f" (interactions, part {n})"), "skill",
                          w.feature["members"], GEN)
        part.sources = list(w.sources)
        part._sids = set(allsrc)
        if n == 1:
            part.facts = w.facts
        part.interactions = chunk
        p = path if n == 1 else path.with_name(f"{path.stem}_{n}.toml")
        part.write(p)
        written.append(p)
    return written


# Conflicts between two dated 2011 sources, found by the verify pass (docs/spec/647/skills/*.checks.toml).
# entries where 2011 sources disagree with each other: (skill key, entry id) -> alternatives [(claim, source id)]
# The generator turns these entries into conflicts that keep both sides; each one is also on SOURCE_CONFLICTS.
KNOWN_CONFLICTS = {
    ("cooking", "guide-0-9-members-karambwan"): [
        ("Level 1 (647 skill guide 'Members: Karambwan')", "cs2-guide-cooking"),
        ("Level 30 for Karambwan, level 1 for Poison karambwan (wiki Cooking)", "wiki-cooking")],
    ("crafting", "method-craft-snakeskin-chaps"): [
        ("Snakeskin chaps: level 51, 50 xp (wiki Crafting, Snakeskin table)", "wiki-crafting"),
        ("Snakeskin chaps: level 51, 47 xp (wiki Crafting, training table)", "wiki-crafting")],
    ("hunter", "ix-wiki-copper-longtail-9"): [
        ("Copper longtail: level 9, 61.5 xp (wiki Hunter training, catch table)", "wiki-hunter-training"),
        ("Copper longtail: levels 9-19 band, 61 xp (wiki Hunter training, training guide table)", "wiki-hunter-training")],
}


# a wiki table cell that leaves out the condition its own section states
CLAIM_FIX = {
    ("hunter", "wiki-levels-box-trapping-27"):
        "Hunter: Box trapping needs level 53, or 27 after the Eagles' Peak quest or with 10+ Summoning "
        "(Box Trapping section: 'Level 53+ (27+ after completing Eagles' Peak quest or with 10+ Summoning)'. "
        "The Hunter items table lists the box trap at level 27 for Box trapping; the bait and Hunting Styles tables list Box Trapping at 53).",
}


def apply_known_conflicts(w, key):
    for e in w.facts:
        if (key, e["id"]) in CLAIM_FIX:
            e["claim"] = CLAIM_FIX[(key, e["id"])]
    for e in w.facts + w.interactions:
        alts = KNOWN_CONFLICTS.get((key, e["id"]))
        if not alts:
            continue
        have = {s["id"] for s in w.sources}
        sides = [dict(claim=c, sources=[sid] if sid in have else list(e.get("sources", []))) for c, sid in alts]
        e["status"] = "conflict"
        e["alternatives"] = sides
        e["note"] = ((e.get("note") + " | ") if e.get("note") else "") + "2011 sources disagree; on REVIEW/skills.md"
        e.pop("needs", None)


SOURCE_CONFLICTS = [
    "skill:cooking:karambwan | level 1 vs 30 | 647 skill guide 'Members: Karambwan' (cs2 skill_advance_guide_entry_cooking:25) gives 1; "
    "wiki Cooking revid 526447 (2011-05-18) gives Karambwan 30 and Poison karambwan 1 | the guide line may mean poison karambwan; decide which the guide entry is",
    "skill:crafting:snakeskin chaps | xp 50 vs 47 | wiki Crafting revid 526889 (2011-05-18): Snakeskin table 50, training table 47; "
    "config 50 | the page disagrees with itself",
    "skill:hunter:copper longtail | xp 61.5 vs 61 | wiki Hunter training revid 537485 (2011-05-10): catch table 61.5, "
    "training guide table 61 (9-19 band) | the page disagrees with itself; 61 looks rounded",
]


def main():
    t0 = time.time()
    load_stats()
    want = set(sys.argv[1:])
    OUT.mkdir(parents=True, exist_ok=True)
    xp_sites = all_xp_sites()
    review = []
    tally = dict(conflict=0, sweep=0)
    total_int = 0
    for sk in SKILLS:
        if want and sk[0] not in want and sk[3] not in want:
            continue
        print(f"{sk[1]} ...", flush=True)
        w, nint, has_wiki, has_guide = gen_skill(sk, xp_sites, review, tally)
        total_int += nint
        files = write_parts(w, OUT / f"{sk[3]}.toml")
        print(f"  {len(w.facts)} facts, {nint} interactions, wiki={has_wiki}, guide={has_guide}, files={len(files)}")
    rv = SPEC / "REVIEW"
    rv.mkdir(exist_ok=True)
    if not want:
        lines = [f"- {r}" for r in SOURCE_CONFLICTS + sorted(set(review))]
        (rv / "skills.md").write_text(
            "# REVIEW: skills\n\nNo value from Void, OSRS or any post-May-2011 source is used in docs/spec/647/skills. "
            "Every wiki fact comes from a revision on or before 2011-05-23; every guide fact from the 647 cache's skill guide client scripts.\n\n"
            "Below: places where two 2011 sources (or our config and a 2011 source) disagree. Each line is: element | value | source | why.\n\n"
            + ("\n".join(lines) if lines else "None.") + "\n")
    print(f"done in {time.time() - t0:.1f}s; conflicts={tally['conflict']} sweep={tally['sweep']} interactions={total_int}")


if __name__ == "__main__":
    main()
