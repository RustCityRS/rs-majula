#!/usr/bin/env python3
"""Generate the 647 world specs with no model tokens (docs/spec/647/PLAN.md, category world).

usage: gen_world.py [--out DIR] [--only world|locs|music] [--square X_Z ...] [--no-wiki]

Writes (all start with `# GENERATED`; a hand-written spec is never overwritten):
  world/m<x>_<z>.toml   one per mapsquare with anything in it: loc placements by loc group (counts),
                        npc spawns by npc (647 live n* vs 289 n* vs Void), ground items (647 o*
                        vs 289 o* vs Void, with the wiki revisions the o* header cites), multiway
                        tiles, wilderness levels, the music region's track.
  locs/<bucket>.toml    one spec per loc bucket (doors, gates, ladders, banks, trees, ...): each loc
                        group (cache category, else name) once: identity, placement totals,
                        multiloc/varbit states, and one interaction per op, per use-item handler and
                        per message branch of the handler (condition chain + mes text).
  music/music.toml      every track of the music table vs the 2011 wiki "Music tracks" revision
                        (before 2011-05-23), the musicregion squares that play it, and whether a
                        script references it.
  REVIEW/world.md       every value that came from Void or 289 (not May 2011): one line per square.

Sources: the 647 cache and maps are `settled` (cache ref = the loc/npc/area/dbrow key, impl = the
map file line). 289 and Void are `gap`. Wiki revisions (page cache in ~/.cache/majula-spec) are
`single`. Anything with no source is `unknown` with `needs`.
"""
import collections
import datetime
import importlib.util
import json
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib as S  # noqa: E402

ROOT, C647, SPEC = S.ROOT, S.C647, S.SPEC
MAPS = C647 / "maps"
MAPS289 = ROOT / "content/289/maps"
VOID = pathlib.Path.home() / "src/void"
CACHE_DIR = pathlib.Path.home() / ".cache/majula-spec"
GEN = "gen_world.py"
CUTOFF = S.CUTOFF
API = "https://wiki.runescape.tylertelis.com/api.php"

_gs = importlib.util.spec_from_file_location("gen_spec", HERE / "gen_spec.py")
gen_spec = importlib.util.module_from_spec(_gs)
_gs.loader.exec_module(gen_spec)
strip_wiki = gen_spec.strip_wiki
wiki_page = gen_spec.wiki_page

ENGINE_NPC = "rs-engine/src/map.rs:1084"
ENGINE_OBJ = "rs-engine/src/map.rs:1146"
ENGINE_NOTHING = "rs-engine/src/phases/player.rs:1205"
ENGINE_OPLOC = "rs-engine/src/handlers/oploc.rs:145"
ENGINE_MULTILOC = "rs-engine/src/handlers/oploc.rs:178"
MAX_FILE = 900_000

# Generic 2011 sources for what the category/default handlers do. Every quote was read from the page on 2026-12-07.
_W = "http://138.197.104.72:8090/index.php?oldid={}&action=raw"


def _wiki(title, rid, date):
    return (f"wiki-{title.lower().replace(' ', '-')}-{rid}", "wiki", dict(ref=f"{title}, revid {rid}", date=date, url=_W.format(rid)))


def _kb(page, title, ts):
    return (f"kb-{page.replace('_', '-')}", "wayback", dict(ref=f"RuneScape Knowledge Base: {title}", date=f"{ts[:4]}-{ts[4:6]}-{ts[6:8]}",
            url=f"https://web.archive.org/web/{ts}/http://www.runescape.com/kbase/guid/{page}"))


GEN_SRC = {
    # Door: "A closed door acts as a physical boundary. If it is unlocked, players can open it simply by left-clicking on it."
    # (the page covers gates too: "A Door or a Gate is an entrance (or exit) in a wall or fence")
    "open": [_wiki("Door", 528779, "2011-03-27")],
    # Door: "Players can close an open door by left-clicking on it (notice that the door itself must be clicked on, not the doorway)."
    "close": [_wiki("Door", 528779, "2011-03-27")],
    # Ladder: "Ladders are used to go up and down to the next or previous level of the RuneScape game."
    "ladder": [_wiki("Ladder", 540164, "2011-05-20")],
    # Staircase: "If a player chooses the climb-up or climb-down option their character will do just that, either progressing
    # to the next floor or digressing to the floor below."
    "stairs": [_wiki("Staircase", 555149, "2011-03-28")],
    # Staircase: "If a player selects the 'Climb' option, or merely left-clicks the staircase, a message will appear. The message
    # will ask the player to choose whether they wish to climb up or down the staircase."
    "stairs-climb": [_wiki("Staircase", 555149, "2011-03-28")],
    # KB Banks: "By selecting Use Bank booth , you will start a conversation with a banker."
    # Banker: "Players can speak to a banker either by clicking the banker or by clicking on the bank booth."
    "booth-use": [_kb("controls_banks", "Controls - Banks", "20110103213842"), _wiki("Banker", 520697, "2011-05-22")],
    # KB Banks: "To bypass the conversation screens and access your account immediately, select the Use-quickly Bank booth option."
    # Game controls: "players can avoid the usual dialogue with the banker by using the secondary click option "Use-quickly bank booth""
    "booth-quick": [_kb("controls_banks", "Controls - Banks", "20110103213842"), _wiki("Game controls", 533770, "2011-04-29")],
    # Altar: "To pray at an altar, players must left-click on the altar, or right-click and select the pray option. Their
    # character will then kneel by the altar, and it will recharge prayer points." Prayer: "players usually pray at an altar"
    "pray": [_wiki("Altar", 518598, "2011-04-16"), _wiki("Prayer", 547940, "2011-05-18")],
    # KB Inventory: "Whenever you pick up or purchase an item, it will be added to your inventory, into the backpack."
    # Game controls: "*On an item on the ground: Take the most expensive (in shop value) item from the pile."
    "take": [_kb("controls_inventory", "Controls - Inventory", "20100124163844"), _wiki("Game controls", 533770, "2011-04-29")],
    # Use: ""Nothing interesting happens." is the message received when an incompatible item is used on another item or on a
    # piece of incompatible scenery."
    "use": [_wiki("Use", 559834, "2011-05-11")],
    # Examine: "Almost anything in RuneScape can be examined, whether items, non-player characters, interactive scenery, and
    # even non-interactive scenery." / "A short description of the object will appear on the chat interface."
    "examine": [_wiki("Examine", 531285, "2011-04-17")],
}
GEN_OUT = {
    "open": "The closed door or gate opens (wiki \"Door\": \"If it is unlocked, players can open it simply by left-clicking on it\").",
    "close": "The open door or gate closes (wiki \"Door\": \"Players can close an open door by left-clicking on it\").",
    "ladder": "The player climbs the ladder to the next level up or down (wiki \"Ladder\": ladders \"are used to go up and down to the next or previous level\").",
    "stairs": "The player climbs the staircase to the next floor up or down (wiki \"Staircase\").",
    "stairs-climb": "A message asks whether to climb up or down the staircase (wiki \"Staircase\").",
    "booth-use": "Starts a conversation with a banker (KB Controls - Banks: \"By selecting Use Bank booth, you will start a conversation with a banker\"; wiki \"Banker\").",
    "booth-quick": "Opens the bank account directly, without the banker conversation (KB Controls - Banks; wiki \"Game controls\").",
    "pray": "The player kneels at the altar and it recharges their prayer points (wiki \"Altar\"; wiki \"Prayer\"). Message text: no 2011 source yet.",
    "take": "The item goes into the backpack (KB Controls - Inventory; wiki \"Game controls\"). Respawn time and full-inventory message: no 2011 source yet.",
    "use": "Shows \"Nothing interesting happens.\" (wiki \"Use\": the message for an item used on \"a piece of incompatible scenery\").",
    "examine": "A short description of the loc appears in the chat box (wiki \"Examine\").",
}
# Parts of generic loc actions that no 2011 source states (research 2026-12-07); listed on REVIEW/world.md.
GEN_UNSOURCED = [
    ("oploc1-5 with no handler", "what an op with no script said", "\"Nothing interesting happens.\"",
     "only for single locs: wiki Ladder oldid 540164 (Tutorial Island bank ladders), wiki Door oldid 528779 (Ranging Guild trapdoor)"),
    ("Open/Close door", "auto-close timer, 5-close limit and its message", "300 seconds; \"The door seems to be stuck.\"",
     "wiki Door oldid 528779 only; no second source and not in our scripts"),
    ("Climb on a ladder", "left-click Climb on a ladder that goes both ways", "a choice like the staircase",
     "the 2011 Staircase page covers staircases only"),
    ("Climb-up/Climb-down", "exact destination tile and the climb message", "unknown",
     "only our loc_tele_2011 table; no 2011 page gives tiles or message text"),
    ("Pray", "message text and what happens at full prayer", "unknown", "wiki Altar oldid 518598 gives no message"),
    ("Use item on a prayer altar", "message", "\"You fear the wrath of the gods!\"",
     "wiki Altar oldid 518598 only; not applied, needs a second source and a check of our [oplocu] handlers"),
    ("Take (spawned item)", "respawn time of world spawns", "unknown", "no 2011 source"),
    ("Examine", "engine path for loc examine", "client-side desc", "no 2011 source for client vs server examine"),
]


def gen_entry(w, kind):
    """(outcome, status, source ids) for a generic handler; settled needs two kinds of dated source (spec_check)."""
    rows = GEN_SRC[kind]
    ids = [w.source(sid, k, **kw) for sid, k, kw in rows]
    return GEN_OUT[kind], "settled" if len({k for _, k, _ in rows}) > 1 else "single", ids


GEN_NEED = "a dated 2011 Knowledge Base page or recording of this action"
DOOR_RE = re.compile(r"^_(reverse_)?(double_)?door_|^_gate_(main|outer)_")


def generic_kind(sub, label, name):
    """Which GEN_SRC outcome a category handler gets, or None. Only category handlers, never per-loc ones."""
    lab, nm = (label or "").lower(), (name or "").lower()
    if sub and DOOR_RE.match(sub) and lab in ("open", "close"):
        return lab
    if sub == "_loc_tele_2011":
        if lab in ("climb-up", "climb-down"):
            return "stairs" if "stair" in nm else ("ladder" if "ladder" in nm else None)
        if lab == "climb" and "stair" in nm:
            return "stairs-climb"
    if sub == "_bank_booth":
        return {"use": "booth-use", "use-quickly": "booth-quick"}.get(lab)
    if sub == "_prayer_altar" and lab in ("pray", "pray-at"):
        return "pray"
    return None


_DBROW = {}


def dbrow_ref(name):
    """The cache key of a dbrow: all.dbrow names rows dbrow_<id>; pack/dbrow.pack maps name=id."""
    if not _DBROW:
        for line in (C647 / "pack/dbrow.pack").read_text().splitlines():
            i, _, n = line.partition("=")
            if n:
                _DBROW[n.strip()] = i.strip()
    return f"dbrow:dbrow_{_DBROW[name]}" if name in _DBROW else f"dbrow:{name}"


def rel(p):
    return str(pathlib.Path(p).relative_to(ROOT))


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", str(s).lower()).strip("-") or "x"


# ---------------------------------------------------------------- void
def void_git():
    import subprocess
    try:
        return subprocess.run(["git", "-C", str(VOID), "rev-parse", "--short", "HEAD"], capture_output=True, text=True).stdout.strip()
    except Exception:
        return "unknown"


SPAWN_RE = re.compile(r"\{\s*id\s*=\s*\"([^\"]+)\"(.*?)\}")


def load_void(kind):
    """{(mx, mz): [dict(id,x,z,level,delay,amount,members,file)]} from Void's *.{kind}-spawns.toml."""
    out = collections.defaultdict(list)
    for f in sorted((VOID / "data").rglob(f"*.{kind}-spawns.toml")):
        for ln, line in enumerate(f.read_text(errors="replace").splitlines(), 1):
            if line.lstrip().startswith("#"):
                continue
            # a line can hold more than one { ... } row (Void line 55 of stronghold_of_security)
            for m in SPAWN_RE.finditer(line):
                load_void_row(out, f, m, ln)
    return out


def load_void_row(out, f, m, ln=0):
    """Add one Void { id = ... } row to out."""
    rest = m.group(2)

    def num(k):
        mm = re.search(rf"\b{k}\s*=\s*(-?\d+)", rest)
        return int(mm.group(1)) if mm else None
    x, y = num("x"), num("y")
    if x is None or y is None:
        return
    out[(x >> 6, y >> 6)].append(dict(
        id=m.group(1), x=x & 63, z=y & 63, level=num("level") or 0, lg=num("level") is not None, delay=num("delay"),
        amount=num("amount"), members="members = true" in rest, file=f.relative_to(VOID).as_posix(), line=ln))


# ---------------------------------------------------------------- maps
LOC_RE = re.compile(r"^(\d+) (\d+) (\d+): (\S+) (\d+) (\d+)")


def read_spawn_file(path):
    """[(level, lx, lz, name, count)] from an n*/o* jm2; header comments are returned too."""
    rows, head = [], []
    if not path.exists():
        return rows, head
    for line in path.read_text(errors="replace").splitlines():
        if line.startswith("#"):
            head.append(line[1:].strip())
            continue
        m = re.match(r"^(\d+) (\d+) (\d+): (\S+)(?: (\d+))?", line)
        if m:
            rows.append((int(m.group(1)), int(m.group(2)), int(m.group(3)), m.group(4), int(m.group(5) or 1)))
    return rows, head


def square_of(path):
    m = re.search(r"[a-z]+(\d+)_(\d+)\.jm2$", path.name)
    return int(m.group(1)), int(m.group(2))


def scan_dir(d, prefix):
    return {square_of(p): p for p in sorted(d.glob(f"{prefix}*.jm2"))}


def read_locs(path):
    """{loc name: [count, levels(set), [sample (l,x,z)], shapes(set)]} for one l file."""
    out = {}
    for line in path.read_text(errors="replace").splitlines():
        if not line or line[0] == "#":
            continue
        sp = line.split()
        name = sp[3]
        e = out.get(name)
        if e is None:
            e = out[name] = [0, set(), [], set()]
        e[0] += 1
        lvl = int(sp[0])
        e[1].add(lvl)
        e[3].add(int(sp[4]))
        if len(e[2]) < 4:
            e[2].append((lvl, int(sp[1]), int(sp[2][:-1])))
    return out


# ---------------------------------------------------------------- scripts: bodies and message branches
class Scripts:
    def __init__(self):
        self.files = {}
        self.bodies = {}   # (trigger, subject) -> (relpath, start line, end line)
        self.by_loc = {}
        for p in sorted(S.SCRIPTS.rglob("*.rs2")):
            if "/_unpack/" in str(p):
                continue
            r = rel(p)
            lines = p.read_text(errors="replace").splitlines()
            self.files[r] = lines
            heads = [(i + 1, S.HEADER.match(l)) for i, l in enumerate(lines) if l.startswith("[")]
            heads = [(n, m) for n, m in heads if m]
            for k, (n, m) in enumerate(heads):
                end = heads[k + 1][0] - 1 if k + 1 < len(heads) else len(lines)
                self.bodies.setdefault((m.group(1), m.group(2)), (r, n, end))
        self.at = {(r, n): (r, n, e) for (r, n, e) in self.bodies.values()}
        self._branch = {}

    def branches(self, ref, depth=3):
        """[(condition, message, 'path:line')] of every message a handler (and what it calls) can say."""
        if ref in self._branch:
            return self._branch[ref]
        path, _, line = ref.rpartition(":")
        info = self.at.get((path, int(line)))
        res = []
        if info:
            self._walk(info, [], res, depth, set())
        seen, out = set(), []
        for c, t, r in res:
            if (c, t) not in seen:
                seen.add((c, t))
                out.append((c, t, r))
        self._branch[ref] = out[:14]
        return self._branch[ref]

    MSG = re.compile(r'(?:~mesbox|~objbox\([^,]+,|~chatplayer|(?<![\w.])mes)\(\s*"((?:[^"\\]|\\.)*)"|~displaymessage\(\^(\w+)')
    NOCALL = {"mesbox", "objbox", "chatplayer", "chatnpc", "displaymessage", "random_delay", "dialogue"}

    def _walk(self, info, stack, out, depth, seen):
        path, start, end = info
        if (path, start) in seen:
            return
        seen = seen | {(path, start)}
        stack = list(stack)
        base = len(stack)
        lines = self.files[path]
        for ln in range(start + 1, end + 1):
            raw = lines[ln - 1]
            line = raw.split("//")[0] if "//" in raw and raw.count('"', 0, raw.index("//")) % 2 == 0 else raw
            s = line.strip()
            if not s:
                continue
            m = re.match(r"^\}?\s*else\s+if\s*\((.*)\)\s*\{$", s)
            if m:
                if len(stack) > base:
                    stack[-1] = ("if", "else if " + m.group(1))
                continue
            if re.match(r"^\}\s*else\s*\{$", s):
                if len(stack) > base:
                    stack[-1] = ("if", "else")
                continue
            m = re.match(r"^if\s*\((.*)\)\s*\{(.*)$", s)
            if m:
                stack.append(("if", m.group(1)))
                rest = m.group(2)
                if rest.strip().endswith("}"):
                    self._msgs(rest, stack, out, path, ln)
                    stack.pop()
                continue
            m = re.match(r"^(switch_\w+|while|for)\s*\((.*)\)\s*\{$", s)
            if m:
                stack.append(("sw", f"{m.group(1)}({m.group(2)})"))
                continue
            m = re.match(r"^case\s+(.*?)\s*:", s)
            if m and len(stack) > base:
                if stack[-1][0] == "case":
                    stack.pop()
                stack.append(("case", "case " + m.group(1)))
                s = s[m.end():].strip()
                if not s:
                    continue
            if s.startswith("}"):
                if len(stack) > base:
                    if stack[-1][0] == "case":
                        stack.pop()
                    if len(stack) > base:
                        stack.pop()
                s = s.lstrip("} ").strip()
                if not s:
                    continue
            self._msgs(s, stack, out, path, ln)
            if depth > 0:
                for sig, name in re.findall(r"(@|~)([a-z_0-9]+)", s):
                    if name in self.NOCALL:
                        continue
                    tgt = self.bodies.get(("label" if sig == "@" else "proc", name))
                    if tgt:
                        self._walk(tgt, stack, out, depth - 1, seen)

    def _msgs(self, s, stack, out, path, ln):
        for m in self.MSG.finditer(s):
            text = m.group(1) if m.group(1) is not None else "^" + m.group(2)
            cond = " and ".join(t for k, t in stack if k != "sw") or "always"
            out.append((cond[:200], text[:200], f"{path}:{ln}"))


# ---------------------------------------------------------------- loc groups
BUCKETS = [
    ("doors", r"\bdoor|door$|^large door|portcullis|^curtain|jail"),
    ("gates", r"gate|turnstile|stile"),
    ("ladders", r"ladder|rope|climb"),
    ("stairs", r"stair|steps"),
    ("trapdoors", r"trapdoor|trap door|manhole|hatch"),
    ("banks", r"bank|deposit|booth"),
    ("altars", r"altar|prayer"),
    ("cooking", r"range|stove|oven|fireplace|cooking|barbecue|pizza|clay oven|hearth"),
    ("smithing", r"furnace|anvil|forge|smelt|kiln|bellows"),
    ("trees", r"\btree|stump|^yew|^oak|^willow|^maple|^magic|^evergreen|^dead|^achey|^hollow|log"),
    ("mining", r"rock|ore|vein|mining|rubble|boulder|stone"),
    ("fishing", r"fishing|spot|net$|lobster|harpoon"),
    ("farming", r"patch|compost|allotment|herb|flower|bush|hops|seedling|sapling|farm"),
    ("agility", r"obstacle|balance|monkey|pipe|wall|swing|pillar|plank|ledge|crossing|gap|beam|slope|tight|squeeze|cobweb|web|vine|hurdle"),
    ("containers", r"chest|crate|cupboard|drawer|wardrobe|bookcase|shelf|shelves|barrel|sack|box|closet|table|coffin|casket|urn|case"),
    ("transport", r"portal|tunnel|cave|passage|entrance|hole|cavern|boat|ship|gangplank|teleport|tele|lift|obelisk|mist|rift|crevice|exit|well"),
    ("crafting", r"loom|wheel|spinning|pottery|tanning|sink|fountain|water|pump|windmill|hopper|mill|churn|dairy|vat|still|tub|bin|stall"),
    ("mechanisms", r"lever|switch|button|pull|crank|wheel|statue|grooves|device|puzzle|machine|mechanism"),
]
BUCKET_RE = [(n, re.compile(r, re.I)) for n, r in BUCKETS]


def bucket_of(key, name):
    s = key.split(":", 1)[1] if ":" in key else key
    s = f"{s} {name}".lower().replace("_", " ")
    for n, rx in BUCKET_RE:
        if rx.search(s):
            return n
    c = (name or s).strip()[:1].lower()
    return "misc_" + (c if c.isalpha() else "other")


def op_trigger_universe(h):
    hl = set()
    for t in ("oploc1", "oploc2", "oploc3", "oploc4", "oploc5", "oplocu", "aploc1"):
        hl |= set(h.by_trigger(t))
    return hl


def build_groups(L, h):
    hl = op_trigger_universe(h)
    groups = collections.OrderedDict()
    for k, b in L.items():
        cat = b.get("category")
        ops = b.ops()
        if not (ops or k in hl or (cat and "_" + cat in hl) or b.get("multiloc")):
            continue
        key = ("cat:" + cat) if cat else "name:" + (b.get("name") or "").lower()
        groups.setdefault(key, []).append(k)
    return groups


def short(items, n=8, sep=", "):
    items = list(items)
    s = sep.join(str(i) for i in items[:n])
    return s + (f" (+{len(items) - n} more)" if len(items) > n else "")


class LocWriter:
    """Writes the locs/<bucket>.toml specs."""

    def __init__(self, L, h, scripts, placed):
        self.L, self.h, self.sc, self.placed = L, h, scripts, placed
        self.groups = build_groups(L, h)
        self.by_bucket = collections.defaultdict(list)
        for key, members in self.groups.items():
            nm = L[members[0]].get("name") or ""
            self.by_bucket[bucket_of(key, nm)].append(key)
        self.loc2group = {}
        for key, members in self.groups.items():
            for m in members:
                self.loc2group[m] = key
        self.stats = collections.Counter()
        self.hdr = {(t, ref): sub for (t, sub), ref in h.idx.items()}

    def gid(self, key):
        return slug(key.replace(":", "-"))

    def write_all(self, out):
        total = 0
        for bucket, keys in sorted(self.by_bucket.items()):
            parts, cur, size = [], [], 0
            for key in keys:
                cur.append(key)
                size += 900 * len(self.groups[key]) ** 0.5 + 3000
                if size > MAX_FILE * 0.8:
                    parts.append(cur)
                    cur, size = [], 0
            if cur:
                parts.append(cur)
            for i, part in enumerate(parts):
                name = bucket if len(parts) == 1 else f"{bucket}_{i + 1}"
                w = SpecWriterShim(f"locs-{name}", f"Locs: {bucket}" + (f" ({i + 1}/{len(parts)})" if len(parts) > 1 else ""),
                                   "loc", members=False)
                for key in part:
                    self.group(w, key)
                if w.write(out / "locs" / f"{name}.toml"):
                    total += 1
        self.generic(out)
        return total + 1

    def group(self, w, key):
        L, h = self.L, self.h
        members = self.groups[key]
        b0 = L[members[0]]
        gid = self.gid(key)
        cat = b0.get("category")
        name = b0.get("name") or "(unnamed)"
        rep = members[0]
        src = w.source(f"c-loc-{rep}", "cache", ref=f"loc:{rep}")
        placed = {m: self.placed.get(m) for m in members if self.placed.get(m)}
        tot = sum(p[0] for p in placed.values())
        squares = collections.Counter()
        for m in placed:
            for sq, n in placed[m][1].items():
                squares[sq] += n
        is_members = any(L[m].get("members") == "yes" for m in members)
        w.fact(f"{gid}-identity", "identity",
               f"Loc group '{name}'" + (f" (category {cat})" if cat else "") + f": {len(members)} loc type(s): {short(members, 10)}. "
               + (f"Placed {tot} times in {len(squares)} mapsquare(s): {short([f'm{x}_{z} x{n}' for (x, z), n in squares.most_common(8)], 8)}."
                  if tot else "Not placed by any 647 map (swapped to by scripts or a multiloc only)."),
               [src], "settled", impl=cache_ref_for("loc", rep), see=f"world/m{{x}}_{{z}} (listed above)" if tot else None)
        ml = [m for m in members if L[m].get("multiloc")]
        if ml:
            bits = []
            for m in ml[:6]:
                var = L[m].get("multivar")
                states = "; ".join(v.replace(",", "=", 1) for v in L[m].all("multiloc")[:8])
                bits.append(f"{m}: varbit/varp {var}: {states}")
            w.fact(f"{gid}-multiloc", "locs",
                   f"{len(ml)} loc type(s) are multiloc: its shown form follows a varbit/varp. " + " | ".join(bits),
                   [src], "settled", impl=ENGINE_MULTILOC)
        flags = [(f, sum(1 for m in members if L[m].get(f))) for f in ("blockwalk", "blockrange", "breakroutefinding", "forceapproach", "active")]
        flags = [f"{f} set on {n}/{len(members)}" for f, n in flags if n]
        vals = collections.Counter(f"{f}={L[m].get(f)}" for m in members for f in ("blockwalk", "blockrange") if L[m].get(f))
        if vals:
            w.fact(f"{gid}-collision", "locs", "Collision flags in the cache: " + ", ".join(f"{k} x{n}" for k, n in vals.most_common(6)) + ".",
                   [src], "settled", impl=ENGINE_OPLOC)
        # ops: one interaction per distinct op tuple, op number, handler
        tuples = collections.defaultdict(list)
        for m in members:
            tuples[tuple(sorted(L[m].ops().items()))].append(m)
        for ti, (ops, ms) in enumerate(sorted(tuples.items(), key=lambda kv: -len(kv[1]))):
            opd = dict(ops)
            nums = sorted(set(opd) | {n for n in range(1, 6) if any(h.find(f"oploc{n}", m, L[m].get("category")) not in (None,) and h.find(f"oploc{n}", m, L[m].get("category")) for m in ms)})
            for n in nums:
                if n > 5:
                    continue
                label = opd.get(n, "(hidden op)")
                byh = collections.defaultdict(list)
                for m in ms:
                    byh[h.find(f"oploc{n}", m, L[m].get("category"))].append(m)
                for hk, hm in sorted(byh.items(), key=lambda kv: (kv[0] is None, -len(kv[1]))):
                    if hk is None and n not in opd:
                        continue
                    eid = f"{gid}-t{ti}-op{n}"
                    sub = f" ({len(hm)}/{len(ms)} types: {short(hm, 4)})" if len(ms) > 1 else ""
                    common = dict(sources=[src], status="unknown", needs=f"a 2011 source (recording or wiki revision) for what '{label}' did on {name}")
                    csub = self.hdr.get((f"oploc{n}", hk)) if hk else None
                    kind = generic_kind(csub, label, name) if csub and csub.startswith("_") else None
                    if kind:
                        out_, st, ids = gen_entry(w, kind)
                        w.interaction(eid, f"loc:{hm[0]}", f"op{n} {label}", out_, ids, st, impl=hk,
                                      note=f"cache op{n}='{label}' on {name}{sub}; generic handler [oploc{n},{csub}]",
                                      needs=None if st == "settled" else GEN_NEED)
                        self.stats["op_generic"] += 1
                    elif hk:
                        w.interaction(eid, f"loc:{hm[0]}", f"op{n} {label}", "unknown", [], "unknown",
                                      impl=hk, note=f"cache op{n}='{label}' on {name}{sub}", needs=common["needs"])
                        self.stats["op_impl"] += 1
                    if hk:  # every mes() branch of the handler stays its own unknown entry, generic or not
                        for ci, (cond, msg, ref) in enumerate(self.sc.branches(hk)):
                            w.interaction(f"{eid}-b{ci}", f"loc:{hm[0]}", f"op{n} {label} [{cond}]", "unknown", [], "unknown",
                                          impl=ref, note=f"ours says: {msg}", needs=f"a 2011 source for this branch of '{label}' on {name}")
                            self.stats["branch"] += 1
                    if not hk:
                        w.interaction(eid, f"loc:{hm[0]}", f"op{n} {label}", "unknown", [], "unknown",
                                      impl_gap=f"no [oploc{n},{hm[0]}]" + (f" or [oploc{n},_{cat}]" if cat else "") + f" handler{sub}; the engine answers 'Nothing interesting happens' ({ENGINE_NOTHING})",
                                      note=f"cache op{n}='{label}' on {name}", needs=common["needs"])
                        self.stats["op_gap"] += 1
        # use-item-on-loc handlers
        byu = collections.defaultdict(list)
        for m in members:
            hk = h.find("oplocu", m, L[m].get("category"))
            if hk and not hk.endswith(":0"):
                byu[hk].append(m)
        for ui, (hk, hm) in enumerate(sorted(byu.items())):
            w.interaction(f"{gid}-use{ui}", f"loc:{hm[0]}", f"oplocu use an item on {name}", "unknown", [], "unknown", impl=hk,
                          note=f"{len(hm)} of {len(members)} loc types: {short(hm, 4)}", needs=f"a 2011 source for which items work on {name} and what they do")
            self.stats["use_impl"] += 1
            for ci, (cond, msg, ref) in enumerate(self.sc.branches(hk)):
                w.interaction(f"{gid}-use{ui}-b{ci}", f"loc:{hm[0]}", f"oplocu on {name} [{cond}]", "unknown", [], "unknown", impl=ref,
                              note=f"ours says: {msg}", needs=f"a 2011 source for this branch of use-item on {name}")
                self.stats["branch"] += 1

    def generic(self, out):
        w = SpecWriterShim("locs-generic", "Locs: behaviour shared by every loc", "loc", members=False)
        w.interaction("loc-op-no-handler", "loc:*", "oploc1-5 on a loc whose script is missing", "unknown", [], "unknown",
                      impl=ENGINE_NOTHING, note="engine fallback: 'Nothing interesting happens.' when no [oploc<n>,loc] or [oploc<n>,_category] script exists",
                      needs="a 2011 source showing what an op with no special handling said")
        out_, st, ids = gen_entry(w, "use")
        w.interaction("loc-use-item-no-handler", "loc:*", "oplocu use an item on a loc with no script", out_, ids, st,
                      impl=ENGINE_NOTHING, note="engine fallback; 647 has [oplocu,x] handlers for 78 loc types/categories",
                      needs=GEN_NEED)
        out_, st, ids = gen_entry(w, "examine")
        w.interaction("loc-examine", "loc:*", "Examine (client menu entry)", out_, ids, st,
                      impl_gap="the examine text is the cache desc; no engine handler found under rs-engine/src/handlers for loc examine",
                      needs=GEN_NEED)
        h = self.h
        for sub, ref in sorted(h.by_trigger("oploct").items()):
            w.interaction(f"loc-spell-{slug(sub)}", f"spell:{sub}", f"oploct cast {sub} on a loc", "unknown", [], "unknown", impl=ref,
                          note="spell-on-loc handler", needs="a 2011 source for the spell's effect on this loc")
        for sub, ref in sorted(h.by_trigger("aploc1").items()):
            w.interaction(f"loc-approach-{slug(sub)}", f"loc:{sub}", "aploc1 approach", "unknown", [], "unknown", impl=ref,
                          note="approach handler", needs="a 2011 source")
        w.interaction("loc-spell-no-handler", "loc:*", "oploct cast a spell on a loc with no script", "unknown", [], "unknown",
                      impl=ENGINE_NOTHING, note="engine fallback", needs="a 2011 source")
        w.write(out / "locs" / "generic.toml")


def cache_ref_for(kind, key):
    r = S.cache_ref(kind, key)
    return r


class SpecWriterShim:
    """SpecWriter that keeps a dedup of source ids across calls and gets `see` extras."""

    def __init__(self, fid, name, category, members):
        self.w = S.SpecWriter(fid, name, category, members, GEN)

    def source(self, sid, kind, **kw):
        return self.w.source(sid, kind, **kw)

    def fact(self, *a, **kw):
        return self.w.fact(*a, **kw)

    def interaction(self, *a, **kw):
        return self.w.interaction(*a, **kw)

    def write(self, path):
        txt = self.w.text()
        path = pathlib.Path(path)
        if path.exists() and not path.read_text().startswith("# GENERATED"):
            return False
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(txt)
        return True


# ---------------------------------------------------------------- wiki helpers
def rev_dates(revids):
    """{revid: (title, date)} for wiki revisions, cached in ~/.cache/majula-spec/world-revs.json (serial requests)."""
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    f = CACHE_DIR / "world-revs.json"
    d = json.loads(f.read_text()) if f.exists() else {}
    need = [r for r in revids if str(r) not in d]
    for i in range(0, len(need), 20):
        chunk = need[i:i + 20]
        q = {"action": "query", "prop": "revisions", "revids": "|".join(map(str, chunk)), "rvprop": "ids|timestamp",
             "format": "json", "formatversion": 2}
        try:
            r = json.load(urllib.request.urlopen(API + "?" + urllib.parse.urlencode(q), timeout=30))
        except Exception as e:  # mirror down: leave unresolved
            print("wiki revs:", e, file=sys.stderr)
            break
        for p in r.get("query", {}).get("pages", []):
            for rv in p.get("revisions", []):
                d[str(rv["revid"])] = [p["title"], rv["timestamp"][:10]]
        for c in chunk:
            d.setdefault(str(c), None)
        time.sleep(0.3)
    f.write_text(json.dumps(d))
    return {int(k): v for k, v in d.items() if v}


REV_RE = re.compile(r"((?:[A-Z][\w'’.\-]*)(?: [\w'’.\-]+){0,3}), rev (\d+)")


# ---------------------------------------------------------------- wilderness and music
def wilderness_zones():
    rows = []
    p = C647 / "scripts/areas/area_wilderness/configs/wilderness_zones.dbrow"
    for m in re.finditer(r"data=coord_pair,(\d+)_(\d+)_(\d+)_(\d+)_(\d+),(\d+)_(\d+)_(\d+)_(\d+)_(\d+)", p.read_text()):
        a = [int(x) for x in m.groups()]
        rows.append((a[1] * 64 + a[3], a[2] * 64 + a[4], a[6] * 64 + a[8], a[7] * 64 + a[9], a[0], a[5]))
    return rows


def wild_levels(mx, mz, zones):
    levels = collections.Counter()
    for (x1, z1, x2, z2, l1, l2) in zones:
        if x2 < mx * 64 or x1 > mx * 64 + 63 or z2 < mz * 64 or z1 > mz * 64 + 63:
            continue
        for z in range(max(z1, mz * 64), min(z2, mz * 64 + 63) + 1):
            lv = (z - z1) // 8 + 1
            n = min(x2, mx * 64 + 63) - max(x1, mx * 64) + 1
            levels[lv] += n
    return levels


def load_music():
    rows = {}
    cur = None
    for line in (C647 / "scripts/music/configs/music.dbrow").read_text().splitlines():
        m = re.match(r"^\[(music_[^\]]+)\]", line)
        if m:
            cur = rows[m.group(1)] = {"line": 0}
        elif cur is not None and line.startswith("data="):
            k, _, v = line[5:].partition(",")
            cur[k] = v
    regions = collections.defaultdict(list)
    cur = None
    for line in (C647 / "scripts/music/configs/musicregion.dbrow").read_text().splitlines():
        m = re.match(r"^\[(musicregion_[^\]]+)\]", line)
        if m:
            cur = {"key": m.group(1)}
        elif line.startswith("data=mapsquare,"):
            p = line.split(",")[1].split("_")
            cur["sq"] = (int(p[1]), int(p[2]))
        elif line.startswith("data=musicdata,"):
            cur["track"] = line.split(",")[1]
            regions[cur["sq"]].append(cur)
    return rows, regions


def norm(s):
    s = re.sub(r"\(music track\)|\(m\)", "", s.lower())
    s = re.sub(r"[^a-z0-9]", "", s)
    return s[3:] if s.startswith("the") and len(s) > 6 else s


def write_music(out, rows, regions, scripts):
    page = wiki_page("Music tracks")
    wiki = {}
    if page:
        for line in page[3].splitlines():
            m = re.match(r"^#\s*\[\[([^\]]+)\]\](\s*\(m\))?\s*-?\s*(.*)$", line)
            if m:
                link = m.group(1)
                disp = link.split("|")[-1] if "|" in link else link
                wiki.setdefault(norm(disp), (disp, bool(m.group(2)), strip_wiki(m.group(3))))
    txt = "\n".join("\n".join(v) for v in scripts.files.values()) if False else None
    refs = collections.Counter()
    rx = re.compile(r"\bmusic_[A-Za-z0-9_]+")
    for r, lines in scripts.files.items():
        for l in lines:
            for m in rx.findall(l):
                refs[m] += 1
    track_regions = collections.defaultdict(list)
    for sq, rs in regions.items():
        for r in rs:
            track_regions[r["track"]].append(sq)
    w = SpecWriterShim("music-tracks", "Music tracks and where they unlock", "music", members=True)
    wsrc = None
    if page:
        wsrc = w.source("wiki-music-tracks", "wiki", ref=f"Music tracks, revid {page[1]}", date=page[2],
                        url=f"https://wiki.runescape.tylertelis.com/index.php?oldid={page[1]}")
    mh = scripts.bodies.get(("label", "music_playbybutton"))
    matched = set()
    for key, r in rows.items():
        name = r.get("name", key)
        nk = norm(name)
        srcs = [w.source("c-enum-1345", "cache", ref="enum:enum_1345"), w.source("c-enum-1351", "cache", ref="enum:enum_1351")]
        claim = f"Track '{name}' is music-player button {r.get('playbutton')}; unlock {r.get('unlock', 'none').replace(',', ' bit ')}; song {r.get('track')}."
        note = []
        hint = wiki.get(nk)
        if hint and wsrc:
            matched.add(nk)
            srcs.append(wsrc)
            claim += f" 2011 wiki unlock hint: {hint[2] or '(none)'}" + (" (members)." if hint[1] else ".")
        elif page:
            note.append("not in the 2011 wiki 'Music tracks' list")
        sq = sorted(track_regions.get(key, []))
        if sq:
            note.append(f"our musicregion table (a script, not cache) plays it in {len(sq)} square(s): {short([f'm{x}_{z}' for x, z in sq], 12)}")
        nref = refs.get(key, 0) - len(sq) * 0 - 1
        if not sq:
            note.append("no musicregion plays it" + (f"; {max(nref, 0)} other script reference(s)" if nref > 0 else "; no script references it"))
            if not (hint and re.search(r"quest|event|random|minigame|boss", hint[2], re.I)) and not r.get("unlock", "").startswith("none"):
                note.append("IMPL GAP: nothing in 647 unlocks it by place" if nref <= 0 and hint else "")
        w.fact(slug(key), "music", claim, srcs, "settled", impl=f"content/647/scripts/music/configs/music.dbrow", note="; ".join(x for x in note if x) or None,
               needs=None)
    if page:
        for nk, (disp, mem, hint) in wiki.items():
            if nk not in matched:
                w.fact("wiki-only-" + slug(disp), "music", f"2011 wiki lists track '{disp}'" + (" (members)" if mem else "") + f" ({hint}); 647's music table has no track of that name.",
                       [wsrc], "single", note="IMPL GAP: track missing from the music table (or named differently)",
                       needs="check the music table for the track under another name, or add it")
    w.interaction("music-click-track", "if:music:track", "click an unlocked track in the Music Player list", "unknown", [], "unknown",
                  impl=mh and f"{mh[0]}:{mh[1]}" or None, impl_gap=None if mh else "no music_playbybutton label",
                  note="plays the track (music.rs2 label music_playbybutton)", needs="a 2011 recording of playing a track from the list")
    w.interaction("music-click-locked-track", "if:music:track", "click a locked track", "unknown", [], "unknown",
                  impl=mh and f"{mh[0]}:{mh[1]}" or None, impl_gap=None if mh else "no handler",
                  note="locked tracks show greyed out and do not play", needs="a 2011 recording of clicking a locked track")
    pr = scripts.bodies.get(("label", "music_playbyregion"))
    w.interaction("music-enter-region", "area:musicregion", "walk into a mapsquare with a music region", "unknown", [], "unknown",
                  impl=pr and f"{pr[0]}:{pr[1]}", impl_gap=None if pr else "no handler",
                  note="unlocks the track (red text 'You have unlocked a new music track: ...') and plays it", needs="2011 recording of the unlock message")
    w.write(out / "music" / "music.toml")
    return len(rows)


# ---------------------------------------------------------------- squares
def fmt_void(rows, n=20):
    """Void tiles as local x,z with the Void file line of each row (and the file when rows come from
    more than one, as Void sometimes files a row under another area's file); the level only where
    the Void row has a level field."""
    rows = sorted(rows, key=lambda r: (r["level"], r["x"], r["z"]))
    many = len({r["file"] for r in rows}) > 1
    s = " ".join((f"{r['level']}:" if r["lg"] else "") + f"{r['x']},{r['z']}"
                 + (f" ({r['file'].rsplit('/', 1)[-1]}:{r['line']})" if many else f" (line {r['line']})") for r in rows[:n])
    return "Void local x,z (level: prefix only where the Void row has a level field) [" + s + (f" +{len(rows) - n} more" if len(rows) > n else "") + "]"


def bounds(sq):
    """World tile bounds of a mapsquare, so a reader counts only the rows inside it."""
    x0, z0 = sq[0] * 64, sq[1] * 64
    return f"world x {x0}-{x0 + 63}, z {z0}-{z0 + 63}; Void rows outside these bounds belong to other squares"


def fmt_tiles(tiles, n=6):
    s = " ".join(f"{l}:{x},{z}" for l, x, z in tiles[:n])
    return s + (f" +{len(tiles) - n}" if len(tiles) > n else "")


def main():
    args = sys.argv[1:]
    out = SPEC
    only = None
    want = set()
    wiki_on = True
    i = 0
    while i < len(args):
        if args[i] == "--out":
            out = pathlib.Path(args[i + 1]); i += 1
        elif args[i] == "--only":
            only = args[i + 1]; i += 1
        elif args[i] == "--square":
            want.add(args[i + 1]); i += 1
        elif args[i] == "--no-wiki":
            wiki_on = False
        i += 1
    t0 = time.time()
    L, N, O = S.cache("loc"), S.cache("npc"), S.cache("obj")
    h = S.handlers()
    scripts = Scripts()
    print(f"scripts indexed {time.time() - t0:.1f}s", file=sys.stderr)

    lfiles, nfiles, ofiles, afiles = (scan_dir(MAPS, p) for p in "lnoa")
    n289, o289 = scan_dir(MAPS289, "n"), scan_dir(MAPS289, "o")
    vnpc, vobj = load_void("npc"), load_void("item")
    vhash = void_git()
    music_rows, regions = load_music()
    zones = wilderness_zones()

    # loc placements per square, and totals per loc type
    squares_locs = {}
    placed = {}
    for sq, p in lfiles.items():
        d = read_locs(p)
        squares_locs[sq] = d
        for name, (n, lv, smp, sh) in d.items():
            e = placed.setdefault(name, [0, collections.Counter()])
            e[0] += n
            e[1][sq] += n
    print(f"maps read {time.time() - t0:.1f}s", file=sys.stderr)

    lw = LocWriter(L, h, scripts, placed)
    # a full run rewrites every file of a category, so old chunk files (a bucket that now splits or merges) must go
    stale = []
    if only in (None, "locs"):
        stale += list((out / "locs").glob("*.toml"))
    if only in (None, "world") and not want:
        stale += list((out / "world").glob("*.toml"))
    for f in stale:
        if not f.name.endswith(".checks.toml") and f"GENERATED by .claude/skills/feature-spec/scripts/{GEN}" in f.open().readline():
            f.unlink()
    nfiles_written = 0
    if only in (None, "locs"):
        nfiles_written += lw.write_all(out)
        print(f"locs written {time.time() - t0:.1f}s  {dict(lw.stats)}", file=sys.stderr)
    if only in (None, "music"):
        write_music(out, music_rows, regions, scripts)
    if only in (None, "world"):
        allsq = set(lfiles) | set(nfiles) | set(ofiles) | set(afiles) | set(n289) | set(o289) | set(vnpc) | set(vobj) | set(regions)
        # Void also has non-world instance regions (x >= 100 or z >= 200): record them in REVIEW only
        far = {sq for sq in allsq if sq not in lfiles and sq not in nfiles and sq not in ofiles and sq not in n289 and sq not in o289
               and sq not in regions and sq not in afiles and (sq[0] > 100 or sq[1] > 200)}
        review = []
        wiki_revs = {}
        if wiki_on:
            ids = set()
            for p in ofiles.values():
                _, head = read_spawn_file(p)
                ids |= {int(r) for _, r in REV_RE.findall(" ".join(head))}
            wiki_revs = rev_dates(sorted(ids))
        count = 0
        for sq in sorted(allsq - far):
            if want and f"{sq[0]}_{sq[1]}" not in want:
                continue
            if write_square(out, sq, lfiles, nfiles, ofiles, afiles, n289, o289, vnpc, vobj, vhash, squares_locs, lw, L, N, O, h,
                            regions, music_rows, zones, wiki_revs, review):
                count += 1
        nfiles_written += count
        rp = out / "REVIEW" / "world.md"
        rp.parent.mkdir(parents=True, exist_ok=True)
        rp.write_text("# REVIEW: world values that are not from May 2011\n\n"
                      "One line per mapsquare: element, value, source, why. Written by gen_world.py; Tyler decides each.\n"
                      "Void is 634 and 289 is an older tree: both are `gap` sources only. The 647 maps (l*, a*) are the cache.\n\n"
                      + "\n".join(review) + "\n"
                      + "\n## Generic loc actions with no 2011 source\n\n"
                      "These parts of the generic outcomes stay unknown; the rest cites the sources in GEN_SRC "
                      "(settled with a Knowledge Base page plus the wiki, single with the wiki alone).\n\n"
                      + "\n".join(f"- `{a}`: {what} | candidate: {cand} | {basis}" for a, what, cand, basis in GEN_UNSOURCED) + "\n"
                      + (f"\nVoid-only regions outside the 647 world (not specced, instance/custom spaces): {len(far)} regions, "
                         f"e.g. {short([f'm{x}_{z}' for x, z in sorted(far)], 12)}.\n" if far else ""))
        print(f"world squares {count}  {time.time() - t0:.1f}s", file=sys.stderr)
    print(f"files written {nfiles_written}  total {time.time() - t0:.1f}s", file=sys.stderr)


def write_square(out, sq, lfiles, nfiles, ofiles, afiles, n289, o289, vnpc, vobj, vhash, squares_locs, lw, L, N, O, h,
                 regions, music_rows, zones, wiki_revs, review):
    mx, mz = sq
    sid = f"m{mx}_{mz}"
    w = SpecWriterShim(f"world-{sid}", f"Mapsquare ({mx},{mz}): world x {mx * 64}-{mx * 64 + 63}, z {mz * 64}-{mz * 64 + 63}", "world", members=False)
    lpath = lfiles.get(sq)
    # ---- areas, wilderness, music
    if sq in afiles:
        n = sum(1 for l in afiles[sq].read_text().splitlines() if l and l[0] != "#")
        s = w.source("c-area-multiway", "cache", ref="area:multiway")
        w.fact("area-multiway", "areas", f"{n} tile(s) of this mapsquare are in the multiway area (multi-combat).", [s], "settled",
               impl=f"{rel(afiles[sq])}:1")
    lv = wild_levels(mx, mz, zones)
    if lv:
        w.fact("area-wilderness", "areas",
               f"Wilderness: levels {min(lv)}-{max(lv)} on {sum(lv.values())} tile(s) of the ground floor strip (level = (z - zone start z)/8 + 1), per our wilderness_zones table.", [], "unknown",
               impl="content/647/scripts/areas/area_wilderness/configs/wilderness_zones.dbrow:1",
               needs="a May 2011 source (wiki Wilderness revision or recording) for where the wilderness level starts and ends on this square; the zone table is our script, not the cache")
    for r in regions.get(sq, []):
        t = music_rows.get(r["track"], {})
        w.fact(f"music-{slug(r['track'])}", "music", f"Music region: our musicregion table plays '{t.get('name', r['track'])}' ({r['track']}) on this mapsquare; the unlock and the 2011 wiki hint are in music/music.",
               [], "unknown", impl=f"content/647/scripts/music/configs/musicregion.dbrow",
               needs="a May 2011 source (cache region table, wiki track page revision, or recording) that this track plays here; the region table is our script")
    # ---- locs
    if lpath:
        d = squares_locs[sq]
        bucketed = collections.defaultdict(list)
        scenery = 0
        sceneryt = 0
        unknown = []
        for name, (n, lvls, smp, shapes) in d.items():
            if name not in L:
                unknown.append((name, n))
                continue
            key = lw.loc2group.get(name)
            if key is None:
                scenery += n
                sceneryt += 1
                continue
            bucketed[bucket_of(key, L[name].get("name") or "")].append((name, n, lvls, smp))
        for bucket, items in sorted(bucketed.items()):
            items.sort(key=lambda t: -t[1])
            srcs = [w.source(f"c-loc-{nm}", "cache", ref=f"loc:{nm}") for nm, *_ in items[:3]]
            total = sum(n for _, n, *_ in items)
            parts = []
            for nm, n, lvls, smp in items[:40]:
                ops = "/".join(L[nm].ops().values())
                parts.append(f"{nm} x{n}" + (f" [{ops}]" if ops else "") + (f" lvl{','.join(map(str, sorted(lvls)))}" if lvls != {0} else ""))
            more = f"; +{len(items) - 40} more type(s)" if len(items) > 40 else ""
            w.fact(f"locs-{bucket}", "locs", f"{total} placement(s) of {len(items)} interactive loc type(s) ({bucket}): " + "; ".join(parts) + more
                   + f". Ops and branches: locs/{bucket}.",
                   srcs, "settled", impl=f"{rel(lpath)}:1", see=f"locs/{bucket}")
        if scenery:
            w.fact("locs-scenery", "locs", f"{scenery} placement(s) of {sceneryt} loc type(s) with no op, script or multiloc (scenery; Examine only).",
                   [w.source("c-loc-scenery", "cache", ref=f"loc:{next(iter(d))}") if d else None] if False else
                   [w.source(f"c-loc-{next(n for n in d if n in L)}", "cache", ref=f"loc:{next(n for n in d if n in L)}")], "settled",
                   impl=f"{rel(lpath)}:1")
        if unknown:
            w.fact("locs-unresolved", "locs", f"{sum(n for _, n in unknown)} placement(s) name loc types missing from all.loc: {short([f'{a} x{b}' for a, b in unknown], 10)}.",
                   [], "unknown", impl=f"{rel(lpath)}:1", note="IMPL BUG: the map names a loc the cache does not define (map/pack mismatch)",
                   needs="the loc's cache id, or confirm it is dead data in the map")
    # ---- npc spawns
    npath = nfiles.get(sq)
    ours, _ = read_spawn_file(npath) if npath else ([], [])
    theirs289, _ = read_spawn_file(n289[sq]) if sq in n289 else ([], [])
    voidn = vnpc.get(sq, [])
    if ours or theirs289 or voidn:
        names = collections.OrderedDict()
        for src, rows in (("ours", ours), ("289", theirs289)):
            for lvl, x, z, nm, c in rows:
                names.setdefault(nm, {"ours": [], "289": [], "void": []})[src].append((lvl, x, z))
        tile_names = collections.defaultdict(set)
        for src, rows in (("ours", ours), ("289", theirs289)):
            for lvl, x, z, nm, c in rows:
                tile_names[(lvl, x, z)].add(nm)
        for v in voidn:
            tile = (v["level"], v["x"], v["z"])
            names.setdefault(v["id"], {"ours": [], "289": [], "void": []})["void"].append(tile)
        vfiles = sorted({v["file"] for v in voidn})
        rl = []
        for nm, d in sorted(names.items()):
            o, a, v = d["ours"], d["289"], d["void"]
            srcs = []
            parts = ([f"289 {len(a)}"] if a else []) + ([f"Void {len(v)}"] if v else [])
            claim = f"Spawns of {nm} inside this mapsquare ({bounds(sq)}): {', '.join(parts)}. Tiles: " if parts else ""
            note = [f"ours (647 spawn file, impl): {len(o)} at [{fmt_tiles(sorted(o))}]" if o else "ours (647 spawn file): none"]
            if sq in n289:
                srcs.append(w.source("s289-n", "289", ref=rel(n289[sq])))
            if v:
                nvf = sorted({x["file"] for x in voidn if x["id"] == nm})
                srcs.append(w.source(f"void-npc-{slug(nm)}", "void", ref=f"{nvf[0]}@{vhash}" + (f" (+{len(nvf) - 1} more: {', '.join(nvf[1:])})" if len(nvf) > 1 else "")))
            # name each tile: which other spawn the 289 file has there (only tiles where it has one)
            # a name found on one of these tiles is then listed with every row it has in the file,
            # so the list reads as complete (a reader counts the whole file)
            hit289 = {n for (lv, x, z, n, c) in theirs289 if (lv, x, z) in set(o) | set(v) and n != nm}
            by289 = collections.defaultdict(list)
            for (lv, x, z, n, c) in theirs289:
                if n in hit289:
                    by289[n].append((lv, x, z))
            hitv = {r["id"] for r in voidn if r["id"] != nm and (r["level"], r["x"], r["z"]) in set(o)}
            vby = collections.defaultdict(list)
            for r in voidn:
                if r["id"] in hitv:
                    vby[r["id"]].append(r)
            if vby and not v:
                avf = sorted({r["file"] for rs in vby.values() for r in rs})
                srcs.append(w.source(f"void-npc-{slug(nm)}", "void", ref=f"{avf[0]}@{vhash}" + (f" (+{len(avf) - 1} more: {', '.join(avf[1:])})" if len(avf) > 1 else "")))
            valias = ("; it has rows named " + "; rows named ".join(f"{n} (not {nm}) at {fmt_void(rs)}" for n, rs in sorted(vby.items()))
                      if vby else "")
            alias = ("; it has rows named " + "; rows named ".join(f"{n} (not {nm}) at level:x,z [{fmt_tiles(sorted(set(ts)), 40)}] ({len(ts)} rows in the file)" for n, ts in sorted(by289.items()))
                     if by289 and not a else "")
            if parts:
                claim += "; ".join(([f"289 level:x,z [{fmt_tiles(sorted(a))}]"] if a else []) + ([fmt_void([x for x in voidn if x["id"] == nm])] if v else []))
                if not a and sq in n289:
                    claim += f". The 289 map file for this square has no spawn named {nm}" + alias
            elif sq in n289:
                claim = f"The 289 map file for this square has no spawn named {nm}" + alias
                if vby:
                    claim += f". Void's spawn rows for this square have no row named {nm}" + valias
                else:
                    note.append(f"Void has no row named {nm} on this square")
            elif vby:
                # no 289 map file for this square: that absence is a note, the claim keeps what Void shows
                claim = f"Void's spawn rows for this square ({bounds(sq)}) have no row named {nm}" + valias
                note.append("content/289/maps has no n file for this square")
            else:
                claim = f"Spawns of {nm}: no 289 or Void source on this square"
            if a:
                miss = sorted(set(a) - set(o))
                extra = sorted(set(o) - set(a))
                if miss:
                    note.append(f"IMPL GAP: 289 spawns not in 647: {fmt_tiles(miss)}")
                if extra and a:
                    note.append(f"647 spawns not in 289: {fmt_tiles(extra)}")
            if v and not o:
                matched = [t for t in v if tile_names.get(t)]
                if len(matched) < len(v):
                    note.append(f"IMPL GAP: Void spawns with no 647 or 289 spawn on the tile: {fmt_tiles([t for t in v if not tile_names.get(t)])}")
            cache_n = N.get(nm)
            if cache_n:
                srcs.append(w.source(f"c-npc-{nm}", "cache", ref=f"npc:{nm}"))
                if cache_n.get("members") == "yes":
                    note.append("all.npc members=yes, so a free world skips it (cache, not Void or 289)")
            elif o or a:
                note.append("IMPL BUG: spawn names an npc missing from all.npc" if o else "npc name not in all.npc")
            gap_srcs = [s for s in srcs if not s.startswith("c-npc")]
            status = "settled" if False else ("gap" if gap_srcs else "unknown")
            sources = gap_srcs  # the cache npc key is the identity (see npcs/), not a source for the spawn
            f = dict(impl=f"{rel(npath)}:1" if o and npath else None, note="; ".join(note) or None)
            f["needs"] = "a May 2011 source for this spawn (wiki location/monster page revision before 2011-05-23, or a recording); 289/Void are not 2011"
            w.fact(f"npc-{slug(nm)}", "spawns", claim, sources, status, see=f"npcs/{nm}", **f)
            if (a or v) and not o:
                f2 = None
            if status != "unknown" or a or v:
                rl.append(nm)
        if theirs289 or voidn:
            review.append(f"- m{mx}_{mz} npc spawns: 289 {len(theirs289)} / Void {len(voidn)} vs 647 {len(ours)}; source " +
                          ", ".join(filter(None, [rel(n289[sq]) if sq in n289 else None] + [f"void {f}@{vhash}" for f in vfiles])) +
                          "; why: gap sources, 2011 value still unproven")
    # ---- ground items
    opath = ofiles.get(sq)
    oo, head = read_spawn_file(opath) if opath else ([], [])
    o289rows, _ = read_spawn_file(o289[sq]) if sq in o289 else ([], [])
    vitems = vobj.get(sq, [])
    if oo or o289rows or vitems:
        pk = h.exact("opobj3", "_") or None
        items = collections.OrderedDict()
        for src, rows in (("ours", oo), ("289", o289rows)):
            for lvl, x, z, nm, c in rows:
                items.setdefault(nm, {"ours": [], "289": [], "void": []})[src].append((lvl, x, z))
        for v in vitems:
            items.setdefault(v["id"], {"ours": [], "289": [], "void": []})["void"].append((v["level"], v["x"], v["z"]))
        wsrcs = []
        htxt = " ".join(head)
        revs = sorted({int(r) for _, r in REV_RE.findall(htxt) if int(r) in wiki_revs})
        for r in revs:
            title, date = wiki_revs[r]
            if date <= CUTOFF:
                wsrcs.append(w.source(f"wiki-{r}", "wiki", ref=f"{title}, revid {r}", date=date,
                                      url=f"https://wiki.runescape.tylertelis.com/index.php?oldid={r}"))
        quotes = [q.strip() for q in re.findall(r'"([^"]+)"', htxt)]
        if head and wsrcs and quotes:
            # Only the quoted wiki lines are 2011 claims; the rest of the header is our own
            # commentary (tile counts, cache notes), kept as a note for the reviewer.
            titles = "; ".join(f"{wiki_revs[r][0]} rev {r}" for r in revs if wiki_revs[r][1] <= CUTOFF)
            w.fact("ground-provenance", "spawns",
                   f"The 2011 wiki ({titles}) writes of these ground item spawns: " + " / ".join(f'"{q}"' for q in quotes)[:900],
                   wsrcs, "single", impl=f"{rel(opath)}:1",
                   note="the o-file header ties these wiki lines to this square (the wiki gives no mapsquare): " + htxt[:900],
                   needs="a second 2011 source naming these spawns")
        for nm, d in sorted(items.items()):
            o, a, v = d["ours"], d["289"], d["void"]
            srcs, note = [], []
            note.append(f"ours (647 o-file, impl): {len(o)} at [{fmt_tiles(sorted(o))}]" if o else "ours (647 o-file): none")
            parts = ([f"289 {len(a)}"] if a else []) + ([f"Void {len(v)}"] if v else [])
            claim = f"Ground spawns of {nm} inside this mapsquare ({bounds(sq)}): {', '.join(parts)}. Tiles: " if parts else (f"Ground spawn of {nm} on this square, named by the 2011 wiki line quoted in the o-file header" if (o and wsrcs) else f"Ground spawns of {nm}: none in 289 or Void on this square")
            if a:
                claim += f"289 level:x,z [{fmt_tiles(sorted(a))}]"
                srcs.append(w.source("s289-o", "289", ref=rel(o289[sq])))
            if v:
                vf = sorted({x["file"] for x in vitems if x["id"] == nm})
                srcs.append(w.source(f"void-item-{slug(nm)}", "void", ref=f"{vf[0]}@{vhash}" + (f" (+{len(vf) - 1} more)" if len(vf) > 1 else "")))
                dl = sorted({x["delay"] for x in vitems if x["id"] == nm and x["delay"]})
                claim += ("; " if a else "") + fmt_void([x for x in vitems if x["id"] == nm]) + (f"; Void rows give delay = {short(dl, 3)}" if dl else "")
            others = set(a) | set(v)
            if others - set(o):
                note.append(f"IMPL GAP: ground spawn(s) in {'289' if a else 'Void'} missing from 647: {fmt_tiles(sorted(others - set(o)))}")
            if o and not (a or v) and wsrcs:
                srcs += wsrcs
                note.append("647-only; see ground-provenance for the wiki line")
            status = "single" if any(s.startswith("wiki-") for s in srcs) else ("gap" if srcs else "unknown")
            if nm not in O:
                note.append("item name not in all.obj")
            f = dict(impl=f"{rel(opath)}:1" if o and opath else None, note="; ".join(note) or None)
            if status == "unknown":
                f["needs"] = "a 2011 source for this ground spawn"
            else:
                f["needs"] = "a May 2011 dated source naming this spawn (289/Void are not 2011)"
            fid = w.fact(f"item-{slug(nm)}", "spawns", claim, srcs, status, see=f"items/{nm}", **f)
            if o:
                tk = gen_entry(w, "take") if pk and not h.exact("opobj3", nm) else ("unknown", "unknown", [])
                w.interaction(f"take-{slug(nm)}", f"obj:{nm}", "opobj3 Take (spawned ground item)", tk[0], tk[2], tk[1],
                              impl=pk, impl_gap=None if pk else "no [opobj3,_] handler",
                              note=f"{len(o)} spawn(s) here respawn after taken (engine EntityLifeTime::Respawn, {ENGINE_OBJ})",
                              needs=None if tk[1] == "settled" else "a 2011 recording of taking this item (message, respawn time)")
        review.append(f"- m{mx}_{mz} ground items: 647 {len(oo)} / 289 {len(o289rows)} / Void {len(vitems)}; source " +
                      ", ".join(filter(None, [rel(o289[sq]) if sq in o289 else None] + [f"void {x}@{vhash}" for x in sorted({y['file'] for y in vitems})])) +
                      "; why: 289/Void spawn tiles and Void respawn delays are not May 2011")
    if not (w.w.facts or w.w.interactions):
        return False
    return w.write(out / "world" / f"{sid}.toml")


if __name__ == "__main__":
    main()
