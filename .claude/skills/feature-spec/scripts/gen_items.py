#!/usr/bin/env python3
"""Generate the 647 item specs (docs/spec/647/items/<group>.toml) with no model tokens.

usage: gen_items.py [--out DIR] [--only GROUP_PREFIX] [--fetch] [--limit N]

Universe: every named obj in content/647/scripts/_unpack/all.obj except cert (certtemplate), lent
(lenttemplate) and stack-count graphic copies (dummyitem=2); those are noted on the base item.
dummyitem=1 / graphic_only objs go in the `dummy` group with an identity fact.

Per item (all from the cache unless noted):
- facts: identity (name, examine, members, cost, stackable ...), the op list, wear requirements
  (param_749..760) checked against the levelrequire tier handlers, bonuses compared with the 2011
  wiki "Infobox Bonuses" (a difference is a conflict), attack styles (param_686 + the client's
  combat_side_setup), attack/block animations, wiki members/examine, cert/lent/stack variants.
- spec_rules.py rule 1: a weapon with no attack animation is an IMPL GAP fact (it punches).
- interactions: every held op (iop1-5), every ground op and the implicit Take, held and ground
  Examine, worn Remove/Examine, Use (opheldu/opobju/opnpcu/oplocu pairs from the scripts, plus
  the default "Nothing interesting happens."), and one entry per condition branch of each handler
  (a `mes(...)` under an `if`), found by reading the handler and the procs/labels it calls.
2011 outcomes come from the wiki only; where it is silent the outcome is `unknown` with `needs`.
Wiki pages are read from ~/.cache/majula-spec (gen_spec.wiki_page fills it with --fetch).
Void animation candidates and anything not from May 2011 go to docs/spec/647/REVIEW/items.md.
"""
import collections
import json
import pathlib
import re
import sys
import time

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib  # noqa: E402
import spec_rules  # noqa: E402
import gen_spec as g  # noqa: E402
from speclib import ROOT, SCRIPTS, SPEC, SpecWriter, cache, handlers  # noqa: E402

GEN = "gen_items.py"
MAX_BYTES = 850_000
NEED = "a 2011 source for this outcome"
# Generic 2011 sources for what the default handlers do. Every quote was read from the page on 2026-12-07.
KB_INV = ("kb-controls-inventory", "wayback", dict(
    ref="RuneScape Knowledge Base: Controls - Inventory", date="2010-01-24",
    url="https://web.archive.org/web/20100124163844/http://www.runescape.com:80/kbase/guid/controls_inventory"))
GEN_SRC = {
    "use": [("wiki-use-559834", "wiki", dict(ref="Use, revid 559834", date="2011-05-11",
             url="http://138.197.104.72:8090/index.php?oldid=559834&action=raw"))],
    "take": [KB_INV],
    "take-stack": [("wiki-inventory-538053", "wiki", dict(ref="Inventory, revid 538053", date="2011-04-30",
                    url="http://138.197.104.72:8090/index.php?oldid=538053&action=raw"))],
    "wear": [KB_INV, ("wiki-worn-equipment-562130", "wiki", dict(ref="Worn Equipment, revid 562130", date="2011-05-21",
             url="http://138.197.104.72:8090/index.php?oldid=562130&action=raw"))],
    "remove": [KB_INV],
    "drop": [KB_INV, ("wiki-drop-529528", "wiki", dict(ref="Drop, revid 529528", date="2011-02-16",
             url="http://138.197.104.72:8090/index.php?oldid=529528&action=raw"))],
    "destroy": [("wiki-drop-529528", "wiki", dict(ref="Drop, revid 529528", date="2011-02-16",
                url="http://138.197.104.72:8090/index.php?oldid=529528&action=raw")),
                # the warning itself is a 647 cache interface: title + Yes./No. components
                ("cache-if3-confirm_destroy", "cache", dict(ref="interface:confirm_destroy"))],
}
# Parts of the generic outcomes that no 2011 source states (research 2026-12-07); listed on REVIEW/items.md.
GEN_UNSOURCED = [
    ("take", "exact full-inventory message", "You don't have enough inventory space to hold that item.",
     "only our cache scripts; 2011 wiki pages paraphrase it (Coins 2011-05-21, Draynor Bank Robbery 2011-05-09)"),
    ("wear/wield", "level-requirement message", "You are not a high enough level to use this item.",
     "no 2011 source; only a glitch note on Black spear (oldid 522107, 2011-05-21)"),
    ("wear/wield", "occupied single slot: old item goes back to the inventory", "swap",
     "no 2011 page states it; only the two-handed case is stated (wiki Worn Equipment oldid 562130)"),
    ("remove", "full-inventory message when taking equipment off", "unknown", "no 2011 source; probably the take text"),
    ("destroy", "Yes/No dialogue and the generic fallback text", "Are you sure you want to destroy this object? Yes / No",
     "2011 infoboxes show only the message; Yes removes, No keeps is inferred"),
    ("drop", "despawn timing", "visible to others after 1 minute (KB); gone after 3 minutes (wiki Drop oldid 529528 only)",
     "the 3 minute figure has no KB source"),
    ("examine", "stacks over 100k show '<n> x <name>'", "<n> x <name>", "wiki Examine oldid 531285 only, no primary source"),
]

GEN_OUT = {
    "use": ('Using it on an item or scenery it has no use with shows "Nothing interesting happens." (wiki "Use": the message '
            '"is received when an incompatible item is used on another item or scenery").'),
    "take": ("The item is added to the backpack (KB Controls - Inventory: \"Whenever you pick up or purchase an item, it will be "
             "added to your inventory, into the backpack\"). Full-inventory message text: no 2011 source yet."),
    "take-stack": (" It is stackable, so a stack takes the space of one item (wiki \"Inventory\": stackable items \"only take up "
                   "the space of one item, no matter how many a player has\")."),
    "wear": ("The item moves from the backpack to its equipment slot (KB: \"If the item can be worn it will then move to your "
             "equipment screen\"); a two-handed item also removes the weapon and shield slot items (wiki \"Worn Equipment\")."),
    "remove": ("Selecting Remove takes the item off (KB: \"To remove an item, left click on it or right-click on the slot you "
               "wish to change, and select 'Remove'\"). Where it goes (ours: the backpack) and the full-inventory message: "
               "no 2011 source yet."),
    "drop": ("The item appears on the ground at the player's feet, seen only by the dropper for 1 minute, then by everyone "
             "if worth 3,000 coins or less (KB Controls - Inventory; wiki \"Drop\")."),
    "destroy": ("The cache gives this item a Destroy option. A warning is shown first (wiki \"Drop\": players \"will always get a "
                "warning message, with very few exceptions\"; the 647 cache warning is interface confirm_destroy: \"Are you sure you want "
                "to destroy this object?\" with \"Yes.\" and \"No.\"); destroying removes the item, which \"does not appear on the "
                "game screen and cannot be recovered\"."),
    "destroy-yes": ("The cache gives this item a Destroy option. The wiki says a warning is shown first, which \"asks if the "
                    "player is sure they want to destroy the item\" (wiki \"Items\"), and that destroying removes the item, which "
                    "\"does not appear on the game screen and cannot be recovered\" (wiki \"Drop\", Destroy section). The 647 cache "
                    "has a warning interface, confirm_destroy (\"Are you sure you want to destroy this object?\", \"Yes.\", "
                    "\"No.\"); no cited source links it to this item (ours: drop.rs2 opens it)."),
}
OBJ = cache("obj")
NPCS, LOCS = cache("npc"), cache("loc")
REFS = pathlib.Path.home() / "src/rs-majula-refs/weapon-anims"
FETCH = False

# ---------------------------------------------------------------- scripts index
FILES = {}
DEFS = {}
for p in sorted(SCRIPTS.rglob("*.rs2")):
    if "/_unpack/" in str(p):
        continue
    rel = str(p.relative_to(ROOT))
    FILES[rel] = p.read_text(errors="replace").splitlines()
    for n, line in enumerate(FILES[rel], 1):
        m = re.match(r"^\[([a-z_0-9]+),([^\]]+)\]", line)
        if m:
            DEFS.setdefault((m.group(1), m.group(2)), (rel, n))


def split_impl(impl):
    path, _, n = impl.rpartition(":")
    return path, int(n)


STR = re.compile(r'"((?:[^"\\]|\\.)*)"')
SKIP_CALL = re.compile(r"^(sound|anim|spotanim|update|buildappearance|uf_|set_tutorial|mesbox|chat|p_|objbox|"
                       r"doubleobjbox|if_|inv_|stat|npc_|loc_|obj_|random|add|sub|calc|compare|tostring|"
                       r"midi|queue|settimer|softtimer|cleartimer)")


def split_args(s):
    out, d, cur = [], 0, ""
    for ch in s:
        if ch in "([":
            d += 1
        elif ch in ")]":
            d -= 1
        if ch == "," and d == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


def walk(path, start, depth, prefix, env, seen, out):
    """Collect (cond, mes text, path, line) from the handler at path:start, following ~procs and
    @labels `depth` levels. Conditions come from the enclosing if/else/case blocks."""
    lines = FILES[path]
    stack, case = [], {}
    first = True
    for n in range(start, len(lines) + 1):
        raw = lines[n - 1]
        if n > start and raw.startswith("["):
            break
        s = raw.strip()
        if first:
            first = False
            s = s.partition("]")[2].strip()
            if s.startswith("("):
                s = ""
        if not s or s.startswith("//"):
            continue
        conds = list(prefix) + [c for c in stack if c]
        if s.startswith("case "):
            case[len(stack)] = s[5:].rstrip(" :;").strip()
            continue
        if s.startswith("}"):
            if stack:
                stack.pop()
            m = re.match(r"^\}\s*else\s+if\s*\((.*)\)\s*\{\s*$", s)
            if m:
                stack.append("else if " + m.group(1))
            elif re.match(r"^\}\s*else\s*\{\s*$", s):
                stack.append("else")
            continue
        inline = re.match(r"^(?:if|while)\s*\((.*)\)\s*\{(.*)\}\s*$", s)
        if inline:
            conds = conds + [inline.group(1)]
            s = inline.group(2).strip()
        elif s.endswith("{"):
            m = re.match(r"^(?:if|while)\s*\((.*)\)\s*\{$", s)
            stack.append(m.group(1) if m else s[:-1].strip())
            continue
        if len(stack) in case and not stack:
            conds = conds + [f"case {case[0]}"]
        code = STR.sub('""', s)
        m = re.search(r"(?:^|[\s;(])(?:mes|~mesbox)\(", code)
        if m:
            sm = STR.search(s)
            text = sm.group(1) if sm else "(computed text)"
            text = re.sub(r"<tostring\(\$(\w+)\)>", lambda x: env.get(x.group(1), "N"), text)
            text = re.sub(r"<\$(\w+)>", lambda x: env.get(x.group(1), "N"), text)
            if "oc_desc(" in s or "oc_name(" in s:
                continue
            out.append((" & ".join(conds)[:200], text[:160], path, n))
        if depth > 0:
            for kind, name, args in re.findall(r"([~@])([a-z_0-9]+)(?:\(([^)]*)\))?", code):
                k = ("proc" if kind == "~" else "label", name)
                if k in DEFS and k not in seen and not SKIP_CALL.match(name):
                    cpath, cline = DEFS[k]
                    argtxt = re.search(re.escape(kind + name) + r"\(([^;]*)\)", s)
                    vals = split_args(argtxt.group(1)) if argtxt else []
                    hdr = re.match(r"^\[[a-z_]+,[^\]]+\]\(([^)]*)\)", FILES[cpath][cline - 1])
                    names = re.findall(r"\$(\w+)", hdr.group(1)) if hdr else []
                    e2 = dict(env)
                    for nm, v in zip(names, vals):
                        e2[nm] = v if re.fullmatch(r"-?\d+", v) else env.get(v.lstrip("$"), "N")
                    walk(cpath, cline, depth - 1, conds, e2, seen | {k}, out)


_BR = {}


def branches(trigger, subject, depth=2):
    k = (trigger, subject, depth)
    if k not in _BR:
        out = []
        d = DEFS.get((trigger, subject))
        if d:
            walk(d[0], d[1], depth, [], {}, set(), out)
        seen, res = set(), []
        for b in out:
            if b[1:] not in seen:
                seen.add(b[1:])
                res.append(b)
        _BR[k] = res[:14]
    return _BR[k]


# level requirement handlers: [opheld2,x] @levelrequire_<form>(N[, M], last_slot) -> (form, [levels], impl)
LR = {}
for rel, lines in FILES.items():
    for n, line in enumerate(lines, 1):
        m = re.match(r"^\[opheld2,([a-z0-9_]+)\]\s*@levelrequire_([a-z_0-9]+)\(([^)]*)\)", line)
        if m:
            lv = [int(x) for x in re.findall(r"(?<![\w$])\d+(?![\w])", m.group(3).replace("last_slot", ""))]
            LR.setdefault(m.group(1), []).append((m.group(2), lv, f"{rel}:{n}"))

# ---------------------------------------------------------------- combat styles (client script 1142)
STYLES = {}
_cs = (SCRIPTS / "skill_combat/client/[clientscript,combat_side_setup].cs2").read_text(errors="replace").splitlines()
_cur = []
for line in _cs:
    m = re.match(r"\s*case ([\d, ]+):", line)
    if m:
        _cur = [int(x) for x in m.group(1).split(",") if x.strip()]
    elif "case default" in line:
        _cur = []
    if "~combat_side_button(" in line and _cur:
        args = re.findall(r'"([^"]*)"|\bnull\b', line.split("(", 1)[1])
        trip = [(args[i], args[i + 2].replace("<br>", " / ")) for i in range(0, len(args) - 2, 3) if args[i]]
        for c in _cur:
            STYLES[c] = trip

# ---------------------------------------------------------------- wiki
def wiki_cached(title):
    f = g.CACHE_DIR / ("wiki-" + re.sub(r"[^A-Za-z0-9]+", "_", title) + ".json")
    if not f.exists():
        if not FETCH:
            return None
        return g.wiki_page(title)
    d = json.loads(f.read_text())
    p = d["query"]["pages"][0]
    if "revisions" not in p:
        return None
    r = p["revisions"][0]
    return p["title"], r["revid"], r["timestamp"][:10], r["slots"]["main"]["content"]


def wnum(v):
    if v is None:
        return None
    v = v.replace("−", "-").replace("%", "").replace("+", "").strip()
    return int(v) if re.fullmatch(r"-?\d+", v) else None


def norm(s):
    return re.sub(r"[^a-z0-9]+", "", g.strip_wiki(s or "").lower())


BONUS_MAP = [("astab", "stabattack"), ("aslash", "slashattack"), ("acrush", "crushattack"), ("amagic", "magicattack"),
             ("arange", "rangeattack"), ("dstab", "stabdefence"), ("dslash", "slashdefence"), ("dcrush", "crushdefence"),
             ("dmagic", "magicdefence"), ("drange", "rangedefence"), ("str", "strengthbonus"), ("rangestr", "rangebonus"),
             ("prayer", "prayerbonus"), ("absorbmelee", "absorbmelee"), ("absorbmagic", "absorbmagic"),
             ("absorbranged", "absorbranged")]
REQ_PAIRS = [(749, 750), (751, 752), (753, 754), (755, 756), (757, 758), (759, 760)]
WEARPOS = {"righthand": "rhand", "lefthand": "lhand"}
HOLIDAY = re.compile(r"christmas|easter|halloween|santa|pumpkin|party ?hat|partyhat|snow ?(ball|globe)|reindeer|cracker|"
                     r"scythe$|mask$|firework|bunny|egg$|jack-o|h'?ween|candy cane|snowman|present|wreath|elf|"
                     r"gingerbread|pudding|mistletoe|tinsel|yo-yo|rubber chicken|bauble|stocking|turkey|eggs?$", re.I)
TOOLS = re.compile(r"\b(axe|pickaxe|hammer|tinderbox|knife|chisel|needle|shears|spade|rake|trowel|fishing rod|"
                   r"fishing net|harpoon|lobster pot|pestle|saw|secateurs|watering can|bucket|jug|bowl|pot|"
                   r"vial|cooking|tongs|thread|crowbar|spanner|screwdriver|machete|sickle|dibber|plough|net|rod|"
                   r"cage|bellows|compass|map|sextant|telescope|lantern|candle|torch|lamp|rope|pliers)\b", re.I)
SKILLING = re.compile(r"(logs?|ore|bar|hide|leather|bones?|seeds?|herb|grimy|raw |uncut|essence|flax|wool|feather|"
                      r"shell|shard|ashes|sand|clay|nest|lump|dust|shards|plank|sapling|root|hops|vine|egg|"
                      r"cabbage|potato|onion|tomato|corn|weed|fish|shrimps?|anchov|trout|salmon|tuna|lobster|"
                      r"swordfish|shark|sinew|string|grapes|flour|dough|cheese|pie dish|gem)\b", re.I)


def group_of(key, b):
    p = b.params()
    name = b.get("name", "")
    cat = b.get("category") or ""
    wp = b.get("wearpos")
    if b.get("dummyitem") == "1" or b.get("graphic_only"):
        return "dummy"
    if b.get("quest"):
        return "quest-items"
    if cat.startswith("trail_") or "clue scroll" in name.lower() or name.lower().startswith("casket"):
        return "clue-items"
    if HOLIDAY.search(name):
        return "holiday-items"
    if wp == "quiver" or cat in ("arrows", "bolts") or re.search(r"\barrows?\b", name.lower()):
        return "ammo"
    if wp == "righthand":
        if cat.startswith("weapon_"):
            return "weapons-" + cat[7:]
        if "param_686" in p or any(k in p for k in spec_rules.ANY_BONUS):
            st = STYLES.get(int(p["param_686"])) if p.get("param_686", "").isdigit() else None
            tag = "-".join(re.sub(r"[^a-z]+", "", n.lower()) for n, _ in st[:4]) if st else "none"
            return f"weapons-styles-{tag}"
        return "weapons-other"
    if wp:
        return "armour-" + wp
    ops = b.ops("iop")
    if ops.get(1) == "Eat":
        return "food"
    if cat == "potion" or re.search(r"potion|\(\d\)$", name, re.I) and ops.get(1) == "Drink":
        return "potions"
    if ops.get(1) == "Drink" or cat == "alcoholic_drinks":
        return "drinks"
    if re.search(r" rune$| talisman$| tiara$", name, re.I) or cat == "talismans":
        return "runes"
    if TOOLS.search(name):
        return "tools"
    if SKILLING.search(name) or cat in ("bones", "flowers"):
        return "skilling-resources"
    return "misc"


# ---------------------------------------------------------------- variants
CERT_OF, LENT_OF, STACKS = {}, {}, collections.defaultdict(list)
for k, b in OBJ.items():
    if b.get("certtemplate") and b.get("certlink"):
        CERT_OF[b.get("certlink")] = k
    if b.get("lenttemplate") and b.get("lentlink"):
        LENT_OF[b.get("lentlink")] = k
    if b.get("dummyitem") == "2":
        m = re.match(r"^(.*?)_\d+$", k)
        if m:
            STACKS[m.group(1)].append(k)
CERT_OF = {}
for k, b in OBJ.items():
    if b.get("certlink") and b.get("name") and not b.get("certtemplate"):
        CERT_OF[k] = b.get("certlink")
LENT_OF = {k: b.get("lentlink") for k, b in OBJ.items() if b.get("lentlink") and not b.get("lenttemplate")}


NAME_OWNER = {}


def is_element(b):
    return bool(b.get("name")) and not b.get("certtemplate") and not b.get("lenttemplate") and b.get("dummyitem") != "2"


# ---------------------------------------------------------------- use-on handler index
PAIR_TRIGGERS = {"opheldu": "held item used on another held item", "opobju": "item used on a ground item",
                 "opnpcu": "item used on an npc", "oplocu": "item used on a loc"}
PAIRS = collections.defaultdict(list)  # obj key -> [(trigger, impl, partners)]
BYCAT = collections.defaultdict(list)
for _k, _b in OBJ.items():
    if _b.get("category"):
        BYCAT["_" + _b.get("category")].append(_k)
for trig in PAIR_TRIGGERS:
    for subj, impl in handlers().by_trigger(trig).items():
        path, n = split_impl(impl)
        body = " ".join(FILES[path][n - 1:n + 60])
        body = body.split("\n[")[0]
        toks = set(re.findall(r"[a-z][a-z_0-9]+", re.sub(r'"[^"]*"', "", body)))
        if trig in ("opheldu", "opobju"):
            partners = sorted(t for t in toks if t in OBJ and t != subj and OBJ[t].get("name"))[:8]
        elif trig == "opnpcu":
            partners = sorted(t for t in toks if t in NPCS)[:8]
        else:
            partners = sorted(t for t in toks if t in LOCS)[:8]
        subjects = BYCAT.get(subj, []) if subj.startswith("_") else [subj]
        for s in subjects:
            if s in OBJ:
                PAIRS[s].append((trig, impl, partners, None))
        if trig in ("opheldu", "opobju"):
            for pt in partners:
                PAIRS[pt].append((trig, impl, [subj], subj))

ENGINE = {
    "held_examine": "content/647/scripts/player/scripts/inventory.rs2:18",
    "ground_examine": "rs-engine/src/handlers/opobj.rs:97",
    "use_default": "rs-engine/src/handlers/opheldu.rs:101",
    "opheld_none": "rs-engine/src/handlers/opheld.rs:228",
}
WORN = {}
for rel, lines in FILES.items():
    for n, line in enumerate(lines, 1):
        m = re.match(r"^\[if_button(1|10),wornitems:([a-z]+)\]", line)
        if m:
            WORN[(m.group(2), int(m.group(1)))] = f"{rel}:{n}"


# ---------------------------------------------------------------- weapon-anim evidence
EVID = {}
try:
    for it in json.load(open(REFS / "evidence.json"))["items"]:
        EVID[it["debugname"]] = it
except (OSError, KeyError, ValueError):
    pass
REVIEW = []


# ---------------------------------------------------------------- one item
class Group:
    def __init__(self, gid, name, out):
        self.gid, self.name, self.out = gid, name, out
        self.chunks, self.w, self.size, self.members = [], None, 0, False
        self.counts = collections.Counter()
        self.elements = 0

    def _open(self):
        self.w = SpecWriter(f"item-{self.gid}-{len(self.chunks) + 1:02d}", f"{self.name} ({len(self.chunks) + 1})", "item",
                            False, GEN, group=self.gid)
        self.size, self.members = 0, False

    def writer(self):
        if self.w is None or self.size > MAX_BYTES:
            self.flush()
            self._open()
        return self.w

    def add_size(self, w, f0, i0):
        for e in w.facts[f0:] + w.interactions[i0:]:
            self.size += 40 + sum(len(k) + len(str(v)) + 6 for k, v in e.items() if k != "alternatives")
            for a in e.get("alternatives", []):
                self.size += sum(len(k) + len(str(v)) + 6 for k, v in a.items())

    def flush(self):
        if self.w is not None and (self.w.facts or self.w.interactions):
            self.chunks.append(self.w)
        self.w = None

    def finish(self):
        self.flush()
        n = len(self.chunks)
        for i, w in enumerate(self.chunks, 1):
            suffix = "" if n == 1 else f"-{i:02d}"
            w.feature["id"] = f"item-{self.gid}{suffix}"
            w.feature["name"] = self.name + ("" if n == 1 else f" ({i} of {n})")
            w.write(self.out / f"{self.gid}{suffix}.toml")
        return n


def alt_conflict(w, eid, section, claim, a1, s1, a2, s2, **kw):
    return w.fact(eid, section, claim, [], "conflict",
                  alternatives=[{"claim": a1, "sources": s1}, {"claim": a2, "sources": s2}], **kw)


def do_item(w, key, b, grp):
    p = b.params()
    name = b.get("name")
    cat = b.get("category")
    c = w.source(f"c.{key}", "cache", ref=f"obj:{key}")
    ops = b.ops("iop")
    gops = b.ops("op")
    wp = b.get("wearpos")
    eq = bool(wp)
    members = b.get("members") == "yes"
    if members:
        w.feature["members"] = True

    # ---- wiki
    wk = None
    page = wiki_cached(name) if key == NAME_OWNER.get(name) else None
    if page:
        t = g.template(page[3], "Infobox Item")
        if t and (not t.get("name") or norm(t["name"]) == norm(name) or norm(page[0]) == norm(name)):
            wk = w.source(f"w.{key}", "wiki", ref=f"{page[0]}, revid {page[1]}", date=page[2],
                          url=f"{g.WIKI_URL}{page[1]}")
            winfo = t
    # ---- identity
    bits = [f'name "{name}"']
    if b.get("desc"):
        bits.append(f'examine "{b.get("desc")}"')
    bits.append("members" if members else "free-to-play")
    for k in ("cost", "weight", "stackable", "tradeable", "stockmarket", "quest", "category", "team"):
        if b.get(k):
            bits.append(f"{k} {b.get(k)}")
    w.fact(f"{key}-id", "identity", "; ".join(bits) + ".", [c], "settled", ref=f"obj:{key}")
    if wk:
        wm = (winfo.get("members") or "").strip().lower()
        if wm in ("yes", "no"):
            if (wm == "yes") == members:
                w.fact(f"{key}-members", "identity", "Members item." if members else "Free-to-play item.", [c, wk], "settled")
            else:
                alt_conflict(w, f"{key}-members", "identity", "Members or free-to-play.",
                             "Members item (cache members=yes)." if members else "Free-to-play (cache has no members=yes).", [c],
                             "Members item." if wm == "yes" else "Free-to-play item.", [wk],
                             needs="a second dated source")
        ex = g.strip_wiki(winfo.get("examine", ""))
        if ex and b.get("desc"):
            if ex.strip() == b.get("desc").strip():
                w.fact(f"{key}-examine", "identity", f'Examine text "{b.get("desc")}".', [c, wk], "settled")
            elif norm(ex) == norm(b.get("desc")):  # same words, the wiki's case or punctuation differs
                # say exactly how they differ: the checker reads "same words" literally, and the wiki
                # often splits a word the cache joins ("catspeak" / "cat speak", "timepiece" / "time piece")
                wsplit = re.findall(r"[a-z0-9]+", ex.lower()) != re.findall(r"[a-z0-9]+", b.get("desc").lower())
                how = ("the same letters, but the wiki splits or joins some words and its case or punctuation differs"
                       if wsplit else "the same words with different case or punctuation")
                w.fact(f"{key}-examine", "identity", f'Examine text "{b.get("desc")}" (cache desc); the 2011 wiki writes '
                       f'"{ex}", {how}.', [c, wk], "settled")
            else:
                alt_conflict(w, f"{key}-examine", "identity", "Examine text.", f'"{b.get("desc")}" (cache desc)', [c],
                             f'"{ex}"', [wk], needs="a dated recording of the examine text")
    if grp.gid == "dummy":
        return
    # ---- ops
    opl = [f"iop{n} {v}" for n, v in ops.items()] + [f"op{n} {v}" for n, v in gops.items()]
    w.fact(f"{key}-ops", "options", "Held options: " + (", ".join(f"{n} {v}" for n, v in ops.items()) or "none") +
           "; ground options: " + (", ".join(f"{n} {v}" for n, v in gops.items()) or "none (Take is implicit)") + ".", [c], "settled")
    # ---- variants
    var = []
    if key in CERT_OF:
        var.append(f"noted as {CERT_OF[key]}")
    if key in LENT_OF:
        var.append(f"lent as {LENT_OF[key]}")
    if STACKS.get(key):
        var.append("stack-count graphics " + ", ".join(sorted(STACKS[key])[:8]) + (" ..." if len(STACKS[key]) > 8 else ""))
    if var:
        w.fact(f"{key}-variants", "items", "; ".join(var) + ".", [c], "settled")
    # ---- equipment
    if eq:
        w2 = [f"wearpos {wp}"] + [f"{k} {b.get(k)}" for k in ("wearpos2", "wearpos3") if b.get(k)]
        w.fact(f"{key}-wear", "items", "Worn in " + ", ".join(w2) + ".", [c], "settled")
        reqs = []
        for a, bb in REQ_PAIRS:
            s, lv = p.get(f"param_{a}"), p.get(f"param_{bb}")
            if s and lv and lv.isdigit():
                reqs.append((s, int(lv)))
        if reqs:
            claim = "Requires " + ", ".join(f"{lv} {s}" for s, lv in reqs) + " to wear."
            if p.get("param_823"):
                claim += f" Boost mask param_823={p['param_823']}."
            note = None
            lr = LR.get(key)
            if lr is None and not handlers().exact("opheld2", key):
                note = f"IMPL GAP: no levelrequire tier handler for [opheld2,{key}]; the requirement is not enforced when wearing."
            elif lr:
                have = sorted(x for f, lvs, _ in lr for x in (lvs * 2 if "_and_" in f and len(lvs) == 1 else lvs) if x > 1)
                want = sorted(lv for _, lv in reqs if lv > 1)
                if have != want:
                    note = (f"IMPL BUG: handler {lr[0][2]} (@levelrequire_{lr[0][0]}) enforces levels {have}, "
                            f"cache says {', '.join(f'{lv} {s}' for s, lv in reqs)}.")
            w.fact(f"{key}-req", "requirements", claim, [c], "settled", note=note)
        bon = {k: p.get(k) for k in spec_rules.ANY_BONUS + ("attackbonus", "absorbmelee", "absorbmagic", "absorbranged") if p.get(k)}
        wb = None
        if wk:
            wb = g.template(page[3], "Infobox Bonuses")
        if bon or wb:
            parts = [f"{k} {v}" for k, v in bon.items()]
            claim = "Bonuses: " + (", ".join(parts) if parts else "none") + "."
            diffs = []
            if wb and any(wnum(wb.get(wk_)) is not None for wk_, _ in BONUS_MAP):
                for wk_, ck in BONUS_MAP:
                    wv = wnum(wb.get(wk_))
                    if wv is None:
                        continue
                    cv = int(p.get(ck, 0) or 0)
                    if wv != cv:
                        diffs.append((ck, cv, wv))
                asp = wnum(wb.get("aspeed"))
                if asp is not None and "weapon" in (wb.get("slot") or "weapon").lower() or asp is not None and wp == "righthand":
                    rate = int(p.get("attackrate", 4) or 4)
                    if asp is not None and 10 - asp != rate:
                        diffs.append(("attackrate" if "attackrate" in p else "attackrate (default 4)", rate, 10 - asp))
                wsrc = w.source(f"wb.{key}", "wiki", ref=f"{page[0]}, revid {page[1]}, Infobox Bonuses", date=page[2],
                                url=f"{g.WIKI_URL}{page[1]}")
                if diffs:
                    alt_conflict(w, f"{key}-bonus", "bonuses", "Equipment bonuses.",
                                 claim + " (cache params; attackrate in ticks)", [c],
                                 "Wiki bonuses differ: " + "; ".join(f"{k} wiki {wv} (attack speed aspeed {10 - wv}) vs cache {cv}"
                                                                      if k.startswith("attackrate") else f"{k} wiki {wv} vs cache {cv}"
                                                                      for k, cv, wv in diffs), [wsrc],
                                 needs="a dated recording of the equipment screen, or the 2011 examine/stats on RuneHQ")
                else:
                    dsum = wnum(wb.get("dsummon"))
                    extra = (f" The wiki also lists summoning defence {dsum:+d}; no named 647 cache param holds summoning defence."
                             if dsum else "")
                    if not parts and asp:  # the box's attack speed is not a bonus, but the claim must not hide it
                        extra += f" The wiki box also gives attack speed aspeed {asp}, which is not a bonus."
                    w.fact(f"{key}-bonus", "bonuses", claim + " Matches the 2011 wiki Infobox Bonuses for these fields." + extra,
                           [c, wsrc], "settled")
            elif bon:
                w.fact(f"{key}-bonus", "bonuses", claim, [c], "settled")
        if wp == "righthand":
            sty = STYLES.get(int(p["param_686"])) if p.get("param_686", "").isdigit() else None
            bits = []
            if sty:
                bits.append("styles " + "; ".join(f"{n} ({d})" for n, d in sty))
            elif "param_686" not in p:
                bits.append("no style set (param_686): the client shows Punch/Kick/Block")
            if p.get("attackrate"):
                bits.append(f"attack rate {p['attackrate']} ticks")
            else:
                bits.append("attack rate: param default (4 ticks)")
            if p.get("attackrange"):
                bits.append(f"attack range {p['attackrange']}")
            if p.get("specwep"):
                bits.append(f"special attack {p['specwep']}")
            w.fact(f"{key}-weapon", "combat", "Weapon: " + "; ".join(bits) + ".", [c], "settled")
        anims = {k: p[k] for k in ("stabattack_anim", "slashattack_anim", "crushattack_anim", "rangeattack_anim",
                                   "magicattack_anim", "defend_anim", "render_emote", "stab_sound", "slash_sound",
                                   "crush_sound", "rangeattack_sound", "param_0") if p.get(k)}
        why = spec_rules.weapon_without_attack_anim(b)
        if anims:
            w.fact(f"{key}-anim", "animations", "; ".join(f"{k} {v}" for k, v in anims.items()) + ".", [c], "settled")
        if why:
            ev = EVID.get(key)
            lead = ""
            if ev:
                gifs = (ev.get("wiki") or {}).get("gifs") or []
                lead = f" Leads: 2011 wiki page {(ev.get('wiki') or {}).get('title')} GIFs {gifs[:3]}" if gifs else ""
                v6 = (ev.get("void634") or {}).get("slots")
                if v6:
                    REVIEW.append((f"obj:{key}", json.dumps(v6)[:200], "~/src/void (634)", "Void attack animation candidate, non-2011; weapon punches in 647 until a 2011 source picks the seq"))
            w.fact(f"{key}-anim-gap", "animations", f"Attack animation for {name} in 2011.", [], "unknown",
                   note=f"IMPL GAP: punches. This weapon {why}.{lead}",
                   needs="the 2011 attack/block animations: a dated recording of the weapon, or the 2011 wiki GIF (leads in ~/src/rs-majula-refs/weapon-anims/evidence.json)")
    if p.get("param_770"):
        w.fact(f"{key}-light", "requirements", f"Light source needing {p.get('param_771')} {p['param_770']}.", [c], "settled")

    # ---- interactions
    def gen(kind):  # (outcome, "settled", source ids) for a generic default handler
        ids = [w.source(sid, k, **kw) for sid, k, kw in GEN_SRC[kind.split("-")[0]]]
        out = GEN_OUT[kind if kind in GEN_OUT else kind.split("-")[0]]
        if kind == "take" and p.get("stackable") == "yes":
            ids += [w.source(sid, k, **kw) for sid, k, kw in GEN_SRC["take-stack"]]
            out += GEN_OUT["take-stack"]
        if kind.startswith("destroy"):
            ids.append(c)  # the Destroy option itself comes from the cache block
        if kind == "destroy-yes":
            ids.append(w.source("wiki-items-538431", "wiki", ref="Items, revid 538431", date="2011-04-17",
                                url="http://138.197.104.72:8090/index.php?oldid=538431&action=raw"))
        return out, "settled" if len(ids) > 1 else "single", ids

    def inter(suffix, action, outcome, status, impl=None, gap=None, srcs=None, note=None):
        kw = dict(note=note)
        if impl:
            kw["impl"] = impl
        else:
            kw["impl_gap"] = gap or "no handler"
        if status == "unknown":
            kw["needs"] = NEED
        w.interaction(f"{key}-{suffix}", f"obj:{key}", action, outcome, srcs if srcs is not None else ([c] if status != "unknown" else []),
                      status, **kw)

    def branch_entries(prefix, brs, label):
        for i, (cond, text, path, line) in enumerate(brs, 1):
            lit = [t for t in re.findall(r"[a-z][a-z_0-9]+", cond) if t in OBJ and t != key]
            if lit:
                continue
            inter(f"{prefix}-b{i}", f"{label} when {cond}" if cond else f"{label} (always)", "unknown", "unknown",
                  impl=f"{path}:{line}", note=f'ours: mes "{text}"')

    h = handlers()
    for n, label in ops.items():
        trig = f"opheld{n}"
        spec = h.exact(trig, key) or (h.exact(trig, "_" + cat) if cat else None)
        dflt = h.exact(trig, "_")
        impl = spec or (dflt if (n == 2 and eq) or n == 5 else None)
        action = f"{trig} {label}"
        if label in ("Drop", "Destroy"):
            action += " (held)"
        if impl:
            generic = impl == dflt and not spec
            kind = {"Wield": "wear", "Wear": "wear", "Drop": "drop", "Destroy": "destroy"}.get(label) if generic else None
            out, st, ss = gen(kind) if kind else ("unknown", "unknown", None)
            inter(trig, action, out, st, impl=impl, srcs=ss,
                  note="generic handler" if generic else None)
            subj = key if h.exact(trig, key) else ("_" + cat if spec else "_")
            if label in ("Wield", "Wear") and dflt:
                brs = []
                if LR.get(key):
                    for form, lvs, lrimpl in LR[key]:
                        inter(f"{trig}-lvl-{form}", f"{trig} {label} below the level check @levelrequire_{form}{tuple(lvs)}", "unknown", "unknown",
                              impl=lrimpl, note='ours: mes "You are not a high enough level to use this item." then "You need to have a ... level of N."')
                brs = branches("opheld2", "_")
                branch_entries(trig, brs, f"{trig} {label}")
            elif label == "Drop":
                branch_entries(trig, branches("opheld5", "_"), "opheld5 Drop")
            elif label == "Destroy":
                out, st, ss = gen("destroy-yes") if impl == dflt and not spec else ("unknown", "unknown", None)
                inter(f"{trig}-confirm", "opheld5 Destroy, confirm Yes", out, st, srcs=ss, impl="content/647/scripts/player/scripts/drop.rs2:" + str(
                    DEFS[("proc", "destroyslot")][1]), note="ours: confirm_destroy interface, Yes removes the item")
                inter(f"{trig}-cancel", "opheld5 Destroy, confirm No", "unknown", "unknown", impl="content/647/scripts/player/scripts/drop.rs2:" + str(
                    DEFS[("proc", "destroyslot")][1]), note="ours: interface closes, item kept")
            elif spec:
                subj = key if h.exact(trig, key) else "_" + cat
                branch_entries(trig, branches(trig, subj), f"{trig} {label}")
        else:
            inter(trig, action, "unknown", "unknown",
                  gap=f"no [{trig},{key}] or [{trig},_{cat or 'category'}] handler; the client shows '{label}' and the engine does nothing"
                      f" ({ENGINE['opheld_none']})")
    # examine
    inter("examine", "Examine (held, option 10)", f'Shows the examine text "{b.get("desc")}".' if b.get("desc") else "unknown",
          "settled" if b.get("desc") else "unknown", impl=ENGINE["held_examine"])
    # ground
    for n, label in gops.items():
        trig = f"opobj{n}"
        spec = h.exact(trig, key) or (h.exact(trig, "_" + cat) if cat else None)
        if spec:
            inter(trig, f"{trig} {label} (ground)", "unknown", "unknown", impl=spec)
            branch_entries(trig, branches(trig, key if h.exact(trig, key) else "_" + cat), f"{trig} {label}")
        elif n == 3:
            out, st, ss = gen("take")
            inter(trig, f"{trig} {label} (ground)", out, st, srcs=ss, impl=h.exact("opobj3", "_"), note="generic pickup")
            branch_entries(trig, branches("opobj3", "_"), f"{trig} {label}")
        else:
            inter(trig, f"{trig} {label} (ground)", "unknown", "unknown",
                  gap=f"no [{trig},{key}] handler; the client shows '{label}' on the ground item")
    if 3 not in gops:
        impl = h.exact("opobj3", key) or (h.exact("opobj3", "_" + cat) if cat else None) or h.exact("opobj3", "_")
        out, st, ss = gen("take") if impl == h.exact("opobj3", "_") else ("unknown", "unknown", None)
        inter("take", "opobj3 Take (ground, implicit)", out, st, srcs=ss, impl=impl)
        branch_entries("take", branches("opobj3", key if h.exact("opobj3", key) else "_"), "Take")
    inter("gexamine", "Examine (ground)", f'Shows the examine text "{b.get("desc")}".' if b.get("desc") else "unknown",
          "settled" if b.get("desc") else "unknown", impl=ENGINE["ground_examine"])
    # worn
    if eq:
        comp = WEARPOS.get(wp, wp)
        for opn, lab in ((1, "Remove"), (10, "Examine")):
            impl = WORN.get((comp, opn))
            action = f"worn {lab} (equipment tab, {wp})"
            if impl:
                if opn == 1:
                    out, st, ss = gen("remove")
                    inter(f"worn-{opn}", action, out, st, srcs=ss, impl=impl)
                    continue
                inter(f"worn-{opn}", action, f'Shows the examine text "{b.get("desc")}".' if opn == 10 and b.get("desc") else "unknown",
                      "settled" if opn == 10 and b.get("desc") else "unknown", impl=impl)
            else:
                inter(f"worn-{opn}", action, "unknown", "unknown", gap=f"no wornitems:{comp} button handler for {lab}")
    # use-on
    seen = set()
    for trig, impl, partners, via in PAIRS.get(key, []):
        if (trig, impl) in seen:
            continue
        seen.add((trig, impl))
        what = PAIR_TRIGGERS[trig]
        pt = (" with " + ", ".join(partners)) if partners else ""
        inter(f"{trig}-{len(seen)}", f"{trig}: {what}{pt}" if not via else f"{trig}: this item is the other item of [{trig},{via}]{pt}",
              "unknown", "unknown", impl=impl, note=f"handler {impl.rpartition('/')[2]}")
        brs = branches(trig, split_subject(impl, trig))
        branch_entries(f"{trig}-{len(seen)}", brs, f"{trig}")
    out, st, ss = gen("use")
    inter("use-default", "Use on any item/npc/loc with no handler", out, st, srcs=ss,
          impl=ENGINE["use_default"], note="ours: message_game nothing_interesting")
    # variants
    if key in CERT_OF:
        ck = CERT_OF[key]
        cb = OBJ.get(ck)
        if cb:
            for n, label in cb.ops("iop").items():
                impl = h.exact(f"opheld{n}", ck) or (h.exact(f"opheld{n}", "_") if n == 5 else None)
                inter(f"note-iop{n}", f"opheld{n} {label} (noted {ck})", "unknown", "unknown", impl=impl,
                      gap=None if impl else f"no [opheld{n},{ck}] handler; the client shows '{label}' on the note")


def split_subject(impl, trig):
    path, n = split_impl(impl)
    m = re.match(r"^\[[a-z]+,([^\]]+)\]", FILES[path][n - 1])
    return m.group(1) if m else "_"


def main():
    global FETCH
    out = SPEC / "items"
    only, limit = None, None
    a = sys.argv[1:]
    if "--fetch" in a:
        FETCH = True
    if "--out" in a:
        out = pathlib.Path(a[a.index("--out") + 1])
    if "--only" in a:
        only = a[a.index("--only") + 1]
    if "--limit" in a:
        limit = int(a[a.index("--limit") + 1])
    t0 = time.time()
    if not only and limit is None and out.is_dir():
        # a full run rewrites every group, so old chunk files (a group that now splits or merges) must go
        for f in out.glob("*.toml"):
            if not f.name.endswith(".checks.toml") and "GENERATED by .claude/skills/feature-spec/scripts/gen_items.py" in f.open().readline():
                f.unlink()
    groups = {}
    byg = collections.defaultdict(list)
    for key, b in OBJ.items():
        if not is_element(b):
            continue
        byg[group_of(key, b)].append(key)
    titles = {"dummy": "Dummy and interface items", "quest-items": "Quest items", "clue-items": "Clue scroll and treasure trail items",
              "holiday-items": "Holiday items", "ammo": "Ammunition", "food": "Food", "potions": "Potions", "drinks": "Drinks",
              "runes": "Runes and talismans", "tools": "Tools", "skilling-resources": "Skilling resources", "misc": "Miscellaneous items"}
    for key in sorted((k for ks in byg.values() for k in ks), key=lambda k: (len(k), k), reverse=True):
        NAME_OWNER[OBJ[key].get("name")] = key
    n_el = 0
    for gid in sorted(byg):
        if only and not gid.startswith(only):
            continue
        keys = byg[gid]
        if gid.startswith("armour-"):
            nm = f"Armour: {gid[7:]} slot"
        elif gid.startswith("weapons-"):
            nm = f"Weapons: {gid[8:].replace('-', ' ')}"
        else:
            nm = titles.get(gid, gid)
        grp = Group(gid, nm, out)
        for key in sorted(keys, key=lambda k: (OBJ[k].get("name", "").lower(), k))[:limit]:
            w = grp.writer()
            f0, i0 = len(w.facts), len(w.interactions)
            do_item(w, key, OBJ[key], grp)
            grp.add_size(w, f0, i0)
            n_el += 1
        n = grp.finish()
        groups[gid] = (len(keys), n)
        print(f"{gid}: {len(keys)} items, {n} file(s)", file=sys.stderr)
    rv = SPEC / "REVIEW"
    rv.mkdir(parents=True, exist_ok=True)
    if not only:
        lines = ["# REVIEW: items", "",
                 "Values taken from a source that is not May 2011. One line each: element, value, source, why. Tyler decides.", ""]
        lines += ["Rule 1 (spec_rules.py): a righthand item with a non-zero attack/defence/strength/prayer bonus, or a staff-style"
                  " param_686, and none of the four attack-anim params is an IMPL GAP (punches). That is 190 items: the 119"
                  " from the 2026-12-07 punching-weapons list plus 71 staff-style items with no bonus (ibanstaff, dramen staff,"
                  " wands). Void ids below are leads only; nothing is chosen until 2011 footage matches.", ""]
        lines += [f"- `{e}`: {v} (source: {s}); {why}" for e, v, s, why in REVIEW]
        lines += ["", "## Generic item actions with no 2011 source", "",
                  "These parts of the generic outcomes stay unknown; the rest of each outcome is settled from the sources in GEN_SRC.", ""]
        lines += [f"- `{a}`: {what} | candidate: {cand} | {basis}" for a, what, cand, basis in GEN_UNSOURCED]
        (rv / "items.md").write_text("\n".join(lines) + "\n")
    print(f"{n_el} elements, {time.time() - t0:.0f}s", file=sys.stderr)


if __name__ == "__main__":
    main()
