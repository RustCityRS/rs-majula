#!/usr/bin/env python3
"""Spec generator for every npc (docs/spec/647/PLAN.md, category npcs).

  python3 .claude/skills/feature-spec/scripts/gen_npcs.py [--only <slug>] [--no-wiki-fetch]

Writes docs/spec/647/npcs/<family>.toml (family = the npc's name, so "goblin", "man", "cow"; a
family past ~800 KB is split into <family>-2.toml, ...) and docs/spec/647/REVIEW/npcs.md.

Universe: every npc in content/647/scripts/_unpack/all.npc that has an op, is spawned in
content/647/maps/n*.jm2, or is named by a script. The rest is one count line per family.

Per npc: identity (L1), spawns (L5), combat (L10), animations (L14), drops (L9), every op
(opnpc1-5, apnpc*, opnpcu, opnpct) and each mes() branch of its handler. Cache facts are settled
and pointed at (ref = "npc:<key>"). The 2011 wiki "Infobox Monster" page (revision before the
cutoff, only pages already in ~/.cache/majula-spec/) is single, and a conflict where its level or
life points disagree with the cache. Void (634) is gap only and goes to REVIEW/npcs.md.
"""
import collections
import json
import os
import pathlib
import re
import sys
import time
import tomllib

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import speclib as S  # noqa: E402
import gen_spec as G  # noqa: E402

ROOT, C647, SCRIPTS = S.ROOT, S.C647, S.SCRIPTS
OUT = S.SPEC / "npcs"
REVIEW = S.SPEC / "REVIEW" / "npcs.md"
GEN = "gen_npcs.py"
MAX_BYTES = 800_000
CACHE_DIR = pathlib.Path.home() / ".cache/majula-spec"
ANIM_PARAMS = ("attack_anim", "defend_anim", "death_anim", "spawn_anim", "magicattack_anim", "rangeattack_anim")
SOUND_PARAMS = ("attack_sound", "defend_sound", "death_sound", "rangeattack_sound")
COMBAT_PARAMS = ("attackbonus", "strengthbonus", "stabdefence", "slashdefence", "crushdefence", "magicdefence",
                 "rangedefence", "rangebonus", "damagetype", "attackrate", "retreat", "undead",
                 "demonbane_vulnerable", "poison_severity", "huntmode", "huntrange")
ENGINE_OPNPC = "rs-engine/src/handlers/opnpc.rs:143"
ENGINE_OPNPCT = "rs-engine/src/handlers/opnpct.rs"
# Generic 2011 sources for what the default/category handlers do. Every quote was read from the page on 2026-12-07.
_W = "http://138.197.104.72:8090/index.php?oldid={}&action=raw"
GC = ("wiki-game-controls-533770", "wiki", dict(ref="Game controls, revid 533770", date="2011-04-29", url=_W.format(533770)))
BANKER = ("wiki-banker-520697", "wiki", dict(ref="Banker, revid 520697", date="2011-05-22", url=_W.format(520697)))
GEN_SRC = {
    # "*On a character that can be attacked, usually of a higher level: Attack."
    "attack": [GC],
    # KB: "right-click and choose the 'Trade' option to go straight to the shop screen." / Shop: "can also usually trade
    # with the merchant directly by right-clicking and selecting the appropriate option from the context menu"
    "trade": [("kb-controls-shops", "wayback", dict(
        ref="RuneScape Knowledge Base: Controls - Shops", date="2011-01-04",
        url="https://web.archive.org/web/20110104001321/http://www.runescape.com/kbase/guid/controls_shops")),
        ("wiki-shop-553252", "wiki", dict(ref="Shop, revid 553252", date="2011-04-18", url=_W.format(553252)))],
    # Banker: "Players can right-click the banker and select "Bank Banker" to access the bank interface directly."
    # Game controls: "... by using the secondary click option "Use-quickly bank booth" or (usually) "Bank banker"."
    "bank": [BANKER, GC],
    # Banker: "Players can speak to a banker either by clicking the banker or by clicking on the bank booth."
    "talk-banker": [BANKER],
}
GEN_OUT = {
    "attack": ("The cache gives this npc an Attack option. The wiki \"Game controls\" page lists Attack as the click on "
               "\"a character that can be attacked\"."),
    "trade": ("Opens the shop screen directly, without the shopkeeper's dialogue (KB Controls - Shops: \"right-click and choose "
              "the 'Trade' option to go straight to the shop screen\"; wiki \"Shop\")."),
    "bank": ("Opens the bank directly, without the banker's dialogue (wiki \"Banker\": \"select 'Bank Banker' to access the bank "
             "interface directly\"; wiki \"Game controls\")."),
    "talk-banker": ("Starts a conversation with the banker (wiki \"Banker\": \"Players can speak to a banker either by clicking the "
                    "banker or by clicking on the bank booth\"). Dialogue text: no 2011 source yet."),
}
# Parts of generic npc actions that no 2011 source states (research 2026-12-07); listed on REVIEW/npcs.md.
GEN_UNSOURCED = [
    ("Talk-to (no handler)", "what happens when an npc with no dialogue is clicked", "unknown",
     "wiki Game controls oldid 533770 only says the left-click on an NPC is Talk to; the result is npc-specific"),
    ("Attack", "messages: already under attack, single-way combat, out of reach", "\"I'm already under attack.\" (our player_combat scripts)",
     "only our scripts; no 2011 page quotes them"),
    ("Attack", "which combat style and weapon the first hit uses", "current attack style", "no 2011 source for the generic click"),
    ("Trade", "shop stock, prices and the out-of-stock/full-inventory messages", "unknown", "per shop; wiki Shop oldid 553252 has no message text"),
    ("Bank / Talk-to banker", "banker dialogue text", "\"Good day, how may I help you?\"", "only our banker.rs2; the 2011 Banker page has no quote"),
    ("Pickpocket", "success/failure messages, stun and damage", "unknown",
     "per npc; wiki Thieving oldid 557638 gives no generic message text"),
    ("Talk-to / Trade / Bank", "approach range (one square; bankers two)", "1 square, bankers 2",
     "bankers 2 is wiki Banker oldid 520697 only; the one-square default is the same single sentence"),
]


class NW(S.SpecWriter):
    """SpecWriter that also writes [[facts.alternatives]] for conflicts."""

    def text(self):
        base = super().text().split("\n")
        # rebuild facts with alternatives: cheaper to render the conflict entries ourselves
        alts = {f["id"]: f["alternatives"] for f in self.facts if f.get("alternatives")}
        if not alts:
            return "\n".join(base)
        out, cur, skip = [], None, False
        i = 0
        while i < len(base):
            line = base[i]
            if line.startswith("[["):
                cur = None
            if line.startswith("id = ") and out and out[-1] == "[[facts]]":
                cur = json.loads(line[5:]) if line[5:].startswith('"') else None
            if line.startswith("alternatives = "):
                i += 1
                continue
            out.append(line)
            nxt = base[i + 1] if i + 1 < len(base) else ""
            if cur in alts and (nxt == "" or nxt.startswith("[[")):
                for a in alts[cur]:
                    out += ["[[facts.alternatives]]", f"claim = {S.toml_str(a['claim'])}",
                            f"sources = {S._val(a['sources'])}"]
                cur = None
            i += 1
        return "\n".join(out)

    def size(self):
        return self._bytes


# ---------------------------------------------------------------- data

def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")[:70] or "unnamed"


def load_spawns():
    sp = collections.defaultdict(list)
    for p in sorted((C647 / "maps").glob("n*.jm2")):
        m = re.match(r"n(\d+)_(\d+)\.jm2", p.name)
        if not m:
            continue
        mx, mz = int(m[1]), int(m[2])
        for line in p.read_text(errors="replace").splitlines():
            r = re.match(r"^(\d+) (\d+) (\d+): (\S+)", line)
            if r:
                sp[r[4]].append((int(r[1]), mx * 64 + int(r[2]), mz * 64 + int(r[3])))
    return sp


def script_words():
    words = set()
    for p in SCRIPTS.rglob("*"):
        if p.suffix not in (".rs2", ".constant", ".dbrow", ".inv", ".dbtable") or "/_unpack/" in str(p) or "/_test/" in str(p):
            continue
        words.update(re.findall(r"[a-z][a-z0-9_]*", p.read_text(errors="replace")))
    return words


class Bodies:
    """Script bodies by header, with @label / gosub / ~proc following."""

    def __init__(self):
        self.files = {}
        self.labels = {}
        for p in sorted(SCRIPTS.rglob("*.rs2")):
            if "/_unpack/" in str(p):
                continue
            rel = str(p.relative_to(ROOT))
            lines = p.read_text(errors="replace").splitlines()
            self.files[rel] = lines
            for n, line in enumerate(lines, 1):
                m = re.match(r"^\[(label|proc),([a-z_0-9.]+)\]", line)
                if m:
                    self.labels.setdefault(m[2].lstrip("."), (rel, n))

    def body(self, loc):
        rel, _, n = loc.rpartition(":")
        lines, n = self.files[rel], int(n)
        out = [(n, lines[n - 1])]
        for k in range(n, len(lines)):
            if lines[k].startswith("["):
                break
            out.append((k + 1, lines[k]))
        return rel, out

    def follow(self, loc, depth=0, seen=None):
        """All (file, lineno, text) of the handler and of the labels/procs it calls."""
        seen = seen if seen is not None else set()
        if loc in seen or depth > 6:
            return []
        seen.add(loc)
        rel, body = self.body(loc)
        res = [(rel, n, t) for n, t in body]
        for _, t in body:
            for m in re.finditer(r"(?:@|gosub\(|~)([a-z_0-9]+)", t.split("//")[0]):
                tgt = self.labels.get(m[1])
                if tgt and m[1] not in ("npc_death", "npc_default_death") and not m[1].startswith("trail_") \
                        and not m[1].startswith("random") and not m[1].startswith("npc_default"):
                    res += self.follow(f"{tgt[0]}:{tgt[1]}", depth + 1, seen)
        return res


def find_sub(h, trig, key, cat):
    for s in (key, f"_{cat}" if cat else None, "_"):
        if s and (trig, s) in h.idx:
            return h.idx[(trig, s)], s
    return None, None


# ---------------------------------------------------------------- drops

def parse_cond(cond, state, n):
    """Describe one if/else-if condition; state['prev'] is the last threshold of the chain."""
    m = re.match(r"^\$(\w+)\s*<\s*(\d+)$", cond.strip())
    if m and n:
        k = int(m[2])
        txt = f"{k - state['prev']}/{n}"
        state["prev"] = k
        return txt
    if cond.strip() == "map_members = ^true":
        return "members only"
    if cond.strip() == "map_members = ^false":
        return "free worlds only"
    m = re.match(r"^\$(\w+)\s*=\s*(\d+)$", cond.strip())
    if m and n:
        return f"1/{n}"
    return "if " + re.sub(r"\s+", " ", cond.strip())[:60]


def parse_drops(h, B, loc, objs, dd=None):
    """(list of 'item xqty: odds', list of other drop calls) for a drop handler."""
    lines = B.follow(loc)
    drops, calls = [], []
    nvar = {}
    stack = {}   # indent -> (condition text)
    chain = {}   # indent -> state
    for rel, n, t in lines:
        code = t.split("//")[0].rstrip()
        if not code.strip():
            continue
        ind = len(code) - len(code.lstrip())
        s = code.strip()
        m = re.match(r"def_int \$(\w+)\s*=\s*(random|randominc)\((\d+)\)", s)
        if m:
            nvar[m[1]] = int(m[3]) + (1 if m[2] == "randominc" else 0)
            continue
        m = re.match(r"^(\}\s*else\s+)?if\s*\((.*)\)\s*\{$", s)
        if m:
            if not m[1]:
                chain[ind] = {"prev": 0}
            st = chain.setdefault(ind, {"prev": 0})
            vm = re.match(r"\$(\w+)", m[2])
            nn = nvar.get(vm[1]) if vm else None
            stack[ind] = parse_cond(m[2], st, nn)
            for k in [k for k in stack if k > ind]:
                del stack[k]
            continue
        if re.match(r"^\}\s*else\s*\{$", s):
            st = chain.get(ind, {"prev": 0})
            nn = max(nvar.values()) if nvar else None
            stack[ind] = f"{nn - st['prev']}/{nn}" if nn else "else"
            for k in [k for k in stack if k > ind]:
                del stack[k]
            continue
        if s.startswith("}"):
            for k in [k for k in stack if k >= ind]:
                if k > ind:
                    del stack[k]
            continue
        m = re.match(r"obj_add\(npc_coord,\s*([^,]+),\s*([^,]+),", s)
        if m:
            item = m[1].strip()
            if item.startswith("npc_param(death_drop)") and dd:
                item = dd
            ctx = "; ".join(stack[k] for k in sorted(stack) if k < ind)
            name = objs[item].get("name") if item in objs else None
            drops.append((item, name or item.replace("_", " "), m[2].strip(), ctx or "always"))
            continue
        if "~" in s and re.search(r"drop|herb|jewel|trail|clue|roll|seed|rare", s):
            calls.append(re.sub(r"\s+", " ", s.rstrip(";")))
    return drops, calls


# ---------------------------------------------------------------- wiki

def wiki_pages():
    idx = {}
    f = CACHE_DIR / "wiki-embeddedin-monster.json"
    if not f.exists():
        return idx
    for t in json.loads(f.read_text()):
        key = re.sub(r"\s*\(monster\)$", "", t, flags=re.I).lower()
        path = CACHE_DIR / ("wiki-" + re.sub(r"[^A-Za-z0-9]+", "_", t) + ".json")
        if not path.exists():
            continue
        if key in idx and not t.lower().endswith("(monster)"):
            continue
        idx[key] = t
    return idx


def infobox(text):
    m = re.search(r"\{\{\s*Infobox Monster", text, re.I)
    if not m:
        return {}
    depth, k = 0, m.start()
    while k < len(text):
        if text.startswith("{{", k):
            depth += 1; k += 2; continue
        if text.startswith("}}", k):
            depth -= 1; k += 2
            if depth == 0:
                break
            continue
        k += 1
    out = collections.defaultdict(list)
    for line in text[m.end():k - 2].split("\n|"):
        if "=" in line:
            a, b = line.split("=", 1)
            out[a.strip().lower()].append(b.strip())
    return out


def nums(v):
    v = " ".join(v)
    if re.search(r"\d\s*[-–]\s*\d|approx|varies|\?", v):
        return None
    return [int(x) for x in re.findall(r"\d+", v)] or None


def section(text, name):
    m = re.search(r"^==\s*" + name + r"\s*==\s*$", text, re.M | re.I)
    if not m:
        return ""
    rest = text[m.end():]
    n = re.search(r"^==[^=]", rest, re.M)
    return rest[:n.start()] if n else rest


def templates(text, name):
    """Each {{name|...}} in text with its start offset, across lines and with nested {{...}} kept whole."""
    out = []
    for m in re.finditer(r"\{\{\s*(?:Template:)?" + name + r"\s*\|", text, re.I):
        depth, i = 0, m.start()
        while i < len(text) - 1:
            if text.startswith("{{", i):
                depth += 1; i += 2; continue
            if text.startswith("}}", i):
                depth -= 1; i += 2
                if depth == 0:
                    break
                continue
            i += 1
        out.append((m.start(), text[m.end():i - 2]))
    return out


def drops_text(text):
    """The Drops section, plus any level-2 sections right after it that hold DropsLine rows (some
    2011 pages, e.g. Black Guard, write ==Gems== where ===Gems=== was meant). Returns the text with
    those headings turned into ===...=== and the list of their names."""
    m = re.search(r"^==\s*Drops\s*==\s*$", text, re.M | re.I)
    if not m:
        return "", []
    rest, sec, extra = text[m.end():], "", []
    n = re.search(r"^==[^=]", rest, re.M)
    sec, rest = (rest[:n.start()], rest[n.start():]) if n else (rest, "")
    while rest:
        h = re.match(r"==\s*(.*?)\s*==\s*$", rest, re.M)
        if not h:
            break
        body = rest[h.end():]
        n = re.search(r"^==[^=]", body, re.M)
        body, nxt = (body[:n.start()], body[n.start():]) if n else (body, "")
        if not re.search(r"\{\{\s*DropsLine", body, re.I):
            break
        extra.append(G.strip_wiki(h[1]).strip())
        sec += f"==={h[1]}===" + body
        rest = nxt
    return sec, extra


def drops_extra_note(text):
    extra = drops_text(text)[1]
    if not extra:
        return ""
    return (". The page closes the Drops section early with the top-level heading(s) "
            + ", ".join(f"=={e}==" for e in extra)
            + ", whose rows are drop rows too, so they are listed under that name")


def wiki_drops(text):
    """Every DropsLine row of the Drops section, with the sub-heading it sits under (rows can span
    lines, and two rows can share a line)."""
    sec = drops_text(text)[0]
    heads, chain = [], {}
    for h in re.finditer(r"^(===+)\s*(.*?)\s*===+\s*$", sec, re.M):
        lv = len(h[1])
        chain = {k: v for k, v in chain.items() if k < lv}
        chain[lv] = G.strip_wiki(h[2]).strip()
        heads.append((h.start(), " > ".join(chain[k] for k in sorted(chain))))
    out = []
    for at, body in templates(sec, "DropsLine"):
        d = {}
        # keep the text of <ref> notes (e.g. "Only during Fur n' Seek"): they are conditions on the drop
        raw = re.sub(r"<ref[^>/]*>(.*?)</ref>", r"\1", body, flags=re.S)
        raw = re.sub(r"\{\{[^{}]*\}\}", lambda t: t[0].replace("|", " "), raw)
        for part in raw.split("|"):
            if "=" in part:
                a, b = part.split("=", 1)
                d[a.strip().lower()] = " ".join(G.strip_wiki(b).split())
        if d.get("name"):
            r = d.get("rarity", "") or "(no rarity given)"
            if d.get("raritynotes"):
                r += f" (wiki note: {d['raritynotes']})"
            head = [h for a, h in heads if a < at]
            nm = d["name"] + (f" {d['namenotes']}" if d.get("namenotes") else "")
            out.append((at, nm, d.get("quantity", ""), r + (f" [under '{head[-1]}']" if head else "")))
    # rows pasted as an expanded table ({{!}}align=left{{!}}[[Item|Name]] / {{!}}qty / ... </span> Rarity),
    # e.g. Zombie rat's Red key
    for m in re.finditer(r"^\{\{!\}\}align=left\{\{!\}\}(.+)\n\{\{!\}\}(.*)\n\{\{!\}\}style=.*?</span>\s*(.+)$", sec, re.M):
        head = [h for a, h in heads if a < m.start()]
        out.append((m.start(), " ".join(G.strip_wiki(m[1]).split()), m[2].strip(),
                     (m[3].strip() or "(no rarity given)") + (f" [under '{head[-1]}']" if head else "")))
    return [r[1:] for r in sorted(out)]


def norm_item(s):
    s = s.lower().strip()
    s = re.sub(r"\s*\(.*?\)", "", s)
    return re.sub(r"[^a-z0-9]", "", s).rstrip("s")


# ---------------------------------------------------------------- void / skeleton

def load_void():
    out = {}
    base = pathlib.Path.home() / "src/void/data"
    if not base.exists():
        return out
    for p in base.rglob("*.npcs.toml"):
        try:
            d = tomllib.loads(p.read_text())
        except Exception:
            continue
        for k, v in d.items():
            if isinstance(v, dict) and any(x in v for x in ("immune_poison", "max_hit_melee", "drop_table")):
                out.setdefault(k, (str(p.relative_to(base.parent)), v))
    return out


def load_skel():
    """skelmatch.py scan over this checkout: npc key -> rows of attack/defend/death seqs on the wrong skeleton."""
    import csv
    import subprocess
    import tempfile
    rows = collections.defaultdict(list)
    tool = pathlib.Path(__file__).with_name("skelmatch.py")
    if not tool.exists():
        return rows
    with tempfile.TemporaryDirectory() as d:
        out = pathlib.Path(d) / "skel.csv"
        subprocess.run([sys.executable, str(tool), "scan", str(out)], env=dict(os.environ, MAJULA=str(ROOT)),
                       capture_output=True, timeout=900)
        if out.exists():
            for r in csv.DictReader(out.open()):
                rows[r["npc"]].append(r)
    return rows


# ---------------------------------------------------------------- generator

def main():
    t0 = time.time()
    only = sys.argv[sys.argv.index("--only") + 1] if "--only" in sys.argv else None
    npcs, objs = S.cache("npc"), S.cache("obj")
    objd = {k: {"name": b.get("name")} for k, b in objs.items()}
    h = S.handlers()
    B = Bodies()
    spawns = load_spawns()
    words = script_words()
    pages = wiki_pages()
    void = load_void()
    skel = load_skel()

    # families
    fam = collections.defaultdict(list)
    for k, b in npcs.items():
        name = b.get("name")
        if not name or name.lower() == "null":
            name = re.sub(r"_\d+$", "", k).replace("_", " ")
        fam[slug(name)].append((k, b, name))

    review = []
    totals = collections.Counter()
    gaps = collections.Counter()
    seen_branch = {}
    ops_seen = 0
    files = 0

    if not only and OUT.is_dir():
        # a full run rewrites every family, so old part files (a family that now splits or merges) must go
        for f in OUT.glob("*.toml"):
            if not f.name.endswith(".checks.toml") and f"GENERATED by .claude/skills/feature-spec/scripts/{GEN}" in f.open().readline():
                f.unlink()
    for fs in sorted(fam):
        if only and fs != only:
            continue
        members = fam[fs]
        inuni, rest = [], []
        for k, b, name in members:
            if b.ops() or k in spawns or k in words:
                inuni.append((k, b, name))
            else:
                rest.append((k, b, name))
        famname = members[0][2]
        wtitle = pages.get(famname.lower())
        wpage = None
        if wtitle:
            wpage = G.wiki_page(wtitle)
        winfo = infobox(wpage[3]) if wpage else {}
        w_lv = nums(winfo.get("level", [])) if winfo else None
        w_lp = nums(winfo.get("lp", []) or winfo.get("hitpoints", [])) if winfo else None

        part = 1
        w = None
        est = 0

        def new_writer():
            nonlocal part, est
            sid = f"npc-{fs}" + (f"-{part}" if part > 1 else "")
            fn = fs + (f"-{part}" if part > 1 else "")
            wr = NW(sid, famname + (f" (part {part})" if part > 1 else ""), "npc",
                    True, GEN)
            wr._fn = fn
            est = 0
            return wr

        def flush(wr):
            nonlocal files
            if wr is None:
                return
            wr.write(OUT / f"{wr._fn}.toml")
            files += 1
            for e in wr.facts:
                totals[e["status"]] += 1
                if "IMPL GAP" in str(e.get("note", "")):
                    gaps[e.get("gapkind", "drop/wiki item missing")] += 1
                if "IMPL BUG" in str(e.get("note", "")):
                    totals["impl_bug"] += 1
            totals["facts"] += len(wr.facts)
            for i in wr.interactions:
                totals["interactions"] += 1
                totals[i["status"]] += 1
                if i.get("impl_gap"):
                    totals["impl_gap"] += 1
                    gaps[i.get("gapkind", "other")] += 1

        w = new_writer()

        def add(n):
            nonlocal est
            est += n

        # --- family-level facts (first file only)
        if wpage:
            wsrc = w.source(f"wiki-{fs}", "wiki", ref=f"{wpage[0]}, revid {wpage[1]}", date=wpage[2],
                            url=f"{G.WIKI_URL}{wpage[1]}")
            for fld, label in (("level", "level"), ("lp", "life points"), ("aggressive", "aggressive"),
                               ("poisonous", "poisonous"), ("immune to poison", "immune to poison"),
                               ("attack style", "attack style"), ("max hit", "max hit"), ("weakness", "weakness"),
                               ("attack speed", "attack speed"), ("examine", "examine"), ("slaylvl", "Slayer level"),
                               ("members", "members"), ("always drops", "always drops")):
                vals = winfo.get(fld)
                if not vals:
                    continue
                # drop template placeholders like "<!-- The monster's lifepoints. -->" and empty fields
                vals = [t for t in (G.strip_wiki(re.sub(r"<!--.*?-->", "", v, flags=re.S)).strip() for v in vals) if t]
                if not vals:
                    continue
                txt = "; ".join(vals)[:400]
                kw = {}
                note = None
                if fld == "immune to poison" and re.search(r"\byes\b", txt, re.I):
                    note = "IMPL GAP: npc cache has no poison-immunity param and the poison scripts do not check one"
                    kw["gapkind"] = "immune to poison not modelled"
                if fld == "max hit":
                    note = ("our max hit is computed in [proc,npc_melee_maxhit] from the npc stat strength and param "
                            "strengthbonus; not compared here (formula output not derived by this generator)")
                w.fact(f"wiki-{fld.replace(' ', '-')}", "combat" if fld != "examine" else "identity",
                       f"2011 wiki Infobox Monster '{label}' for {famname}: {txt}", [wsrc], "single",
                       needs="a second dated 2011 source (recording or cache) for this value", note=note, **kw)
                add(300)
            loc = G.strip_wiki(section(wpage[3], "Locations"))[:700]
            if loc:
                w.fact("wiki-locations", "spawns", f"2011 wiki Locations for {famname}: {loc}", [wsrc], "single",
                       needs="spawn coordinates for each place named (map recordings)")
                add(800)
        if rest:
            first = rest[0][0]
            cs = w.source(f"c-{first}", "cache", ref=f"npc:{first}")
            w.fact("not-in-universe", "other",
                   f"{len(rest)} {famname} npc(s) in the cache have no op, no spawn in maps/n*.jm2 and no script naming them: "
                   + ", ".join(k for k, _, _ in rest[:12]) + (" ..." if len(rest) > 12 else ""),
                   [cs], "settled")
        w.fact("edge-aggression", "edge_cases",
               f"Whether {famname} is aggressive, how long its tolerance lasts and when it stops chasing", [], "unknown",
               needs="a dated 2011 recording or wiki statement of aggression/tolerance for this npc")
        w.fact("edge-multicombat", "edge_cases",
               f"How {famname} behaves in multi-way combat, with several attackers and when its target logs out", [], "unknown",
               needs="a dated 2011 source")
        w.fact("edge-respawn", "edge_cases",
               f"Observed 2011 respawn time of {famname} after death", [], "unknown",
               needs="a dated 2011 recording timing a respawn (cache respawnrate is the configured value)")

        # --- drops: one fact per distinct handler, listing its npcs
        drop_groups = collections.defaultdict(list)
        parsed = {}
        for k, b, name in inuni:
            loc, sub = find_sub(h, "ai_queue3", k, b.get("category"))
            if loc is None or sub == "_":
                continue
            dd = b.params().get("death_drop", "bones")
            drops, calls = parse_drops(h, B, loc, objd, dd)
            if not drops and not calls:
                continue
            sig = (tuple(drops), tuple(calls))
            parsed[sig] = (loc, drops, calls)
            drop_groups[sig].append(k)
        w_items = wiki_drops(wpage[3]) if wpage else []
        # a Charms heading filled by a {{Charm:...}} template has no rows on the page itself: say so,
        # so the row list is not read as the whole section
        ctm = re.search(r"\{\{\s*Charm:([^}|]+)", section(wpage[3], "Drops")) if wpage else None
        charm_tail = (f". The Charms rows are the template {{{{Charm:{ctm[1].strip()}}}}}, not expanded on the page, so not listed"
                      if ctm else "")
        charm_tail += drops_extra_note(wpage[3]) if wpage else ""
        w_names = {norm_item(n): n for n, _, _ in w_items}
        for sig, keys in drop_groups.items():
            loc, drops, calls = parsed[sig]
            ours = {norm_item(d[1]) for d in drops}
            txt = "; ".join(f"{d[1]} x{d[2]} ({d[3]})" for d in drops[:60])
            if len(drops) > 60:
                txt += f"; ... {len(drops) - 60} more"
            if calls:
                txt += " | other: " + "; ".join(calls[:6])
            ks = ", ".join(keys[:8]) + (f" (+{len(keys) - 8})" if len(keys) > 8 else "")
            if wpage and w_items:
                missing = list(dict.fromkeys(n for n, _, _ in w_items if norm_item(n) not in ours and n.lower() != "nothing"))
                note = None
                extra = {}
                if missing:
                    note = "IMPL GAP: items the 2011 wiki lists that our table lacks: " + ", ".join(missing[:40])
                    extra["gapkind"] = "wiki drop item missing from our table"
                only_ours = [d[1] for d in drops if norm_item(d[1]) not in w_names]
                if only_ours:
                    review.append(f"- {famname} ({keys[0]}) | drops {', '.join(sorted(set(only_ours))[:15])} | our script {loc} | in our table, not in the 2011 wiki drop list; keep, remove or source")
                w.fact(f"drops-{keys[0]}", "drops",
                       f"The 2011 wiki Drops section for {famname} has these rows, in page order (notes elsewhere on the page may limit a row to some places, levels or quests): " + "; ".join(f"{n} x{q} {r}" for n, q, r in w_items) + charm_tail,
                       [wsrc], "single", impl=loc, note=((note + " | ") if note else "") + f"our table for {ks}: {txt}",
                       needs="a second dated 2011 source for the drop table", **extra)
            else:
                w.fact(f"drops-{keys[0]}", "drops",
                       f"2011 drop table of {famname} ({ks})", [], "unknown", impl=loc,
                       note=f"our table (not a 2011 source): {txt}",
                       needs="the 2011 drop table: wiki revision, RuneHQ or a dated recording of drops")
            add(600 + len(txt))
        # npcs with a wiki table but only the default drop (death_drop)
        if w_items and not drop_groups:
            missing = [n for n, _, _ in w_items if n.lower() != "nothing"]
            w.fact("drops-default", "drops", f"The 2011 wiki Drops section for {famname} has these rows, in page order (notes elsewhere on the page may limit a row to some places, levels or quests): " + "; ".join(f"{n} x{q} {r}" for n, q, r in w_items) + charm_tail,
                   [wsrc], "single", impl="content/647/scripts/skill_combat/scripts/npc/npc_combat.rs2:3",
                   note="IMPL GAP: no drop script for this npc; only the default [ai_queue3,_] death_drop runs. Wiki items: " + ", ".join(missing[:40]),
                   gapkind="no drop script (default death drop only)", needs="a second dated 2011 source for the drop table")
            add(800)

        # --- per npc
        for k, b, name in inuni:
            if est > MAX_BYTES:
                flush(w)
                part += 1
                w = new_writer()
                if wpage:
                    w.source(f"wiki-{fs}", "wiki", ref=f"{wpage[0]}, revid {wpage[1]}", date=wpage[2], url=f"{G.WIKI_URL}{wpage[1]}")
            cat = b.get("category")
            cs = w.source(f"c-{k}", "cache", ref=f"npc:{k}")
            ops = b.ops()
            pr = b.params()
            idt = [f"name '{name}'" if b.get("name") else f"unnamed (debugname {k})"]
            if b.get("desc"):
                idt.append(f"examine '{b.get('desc')}'")
            idt.append("ops: " + (", ".join(f"{n}={v}" for n, v in ops.items()) or "none"))
            idt.append(f"size {b.get('size', 1)}")
            if b.get("category"):
                idt.append(f"category {b.get('category')}")
            if b.get("wanderrange"):
                idt.append(f"wander {b.get('wanderrange')}")
            if b.get("maxrange"):
                idt.append(f"max range {b.get('maxrange')}")
            if b.get("respawnrate"):
                idt.append(f"respawn {b.get('respawnrate')} ticks")
            for fld in ("multinpc", "multivar", "defaultmode", "huntmode", "huntrange", "moverestrict"):
                if b.get(fld):
                    idt.append(f"{fld} {b.get(fld)}")
            others = {x: v for x, v in pr.items() if x not in ANIM_PARAMS + SOUND_PARAMS + COMBAT_PARAMS and x != "death_drop"}
            if others:
                idt.append("params " + ", ".join(f"{x}={v}" for x, v in others.items()))
            c = "; ".join(idt)
            w.fact(f"{k}-identity", "identity", c, [cs], "settled")
            add(300 + len(c))

            # combat
            cb = []
            if b.get("vislevel"):
                cb.append(f"level {b.get('vislevel')}")
            for fld in ("hitpoints", "attack", "defence", "strength", "magic", "ranged"):
                if b.get(fld):
                    cb.append(f"{fld} {b.get(fld)}")
            for pn in COMBAT_PARAMS:
                if pn in pr:
                    cb.append(f"{pn} {pr[pn]}")
            if b.get("hitpoints") or any(pn in pr for pn in COMBAT_PARAMS):
                c = "; ".join(cb)
                w.fact(f"{k}-combat", "combat", c, [cs], "settled")
                add(300 + len(c))
                vl = int(b.get("vislevel", 0) or 0)
                hp = int(b.get("hitpoints", 0) or 0)
                if wpage and w_lv and vl and vl not in w_lv:
                    w.fact(f"{k}-level-conflict", "combat", f"combat level of {k}", [], "conflict",
                           alternatives=[{"claim": f"cache vislevel {vl}", "sources": [cs]},
                                         {"claim": f"2011 wiki {wpage[0]} lists levels {', '.join(map(str, w_lv))}", "sources": [f"wiki-{fs}"]}],
                           needs="a dated 2011 recording showing this npc's level; the wiki page lists variants, so this may be a different npc")
                    add(500)
                if wpage and w_lp and hp and hp not in w_lp:
                    w.fact(f"{k}-lp-conflict", "combat", f"life points of {k}", [], "conflict",
                           alternatives=[{"claim": f"cache hitpoints {hp}", "sources": [cs]},
                                         {"claim": f"2011 wiki {wpage[0]} lists LP {', '.join(map(str, w_lp))}", "sources": [f"wiki-{fs}"]}],
                           needs="a dated 2011 recording or second source for this npc's life points")
                    add(500)
            v = void.get(k)
            if v:
                vs = w.source(f"void-{k}", "void", ref="~/src/void/" + v[0])
                vv = ", ".join(f"{a}={v[1][a]}" for a in ("immune_poison", "max_hit_melee", "drop_table") if a in v[1])
                w.fact(f"{k}-void", "combat", f"Void npc data for '{k}' (not a 2011 source): {vv}", [vs], "gap",
                       needs="a May 2011 source; Void is 634")
                review.append(f"- {famname} ({k}) | {vv} | {v[0]} (Void 634) | not May 2011; decide whether to use")
                add(300)

            # animations
            an = [f"{pn} {pr[pn]}" for pn in ANIM_PARAMS + SOUND_PARAMS if pn in pr]
            if b.get("bas"):
                an.insert(0, f"bas {b.get('bas')}")
            bugs = skel.get(k)
            if len(an) > 1 or (an and not an[0].startswith("bas ")) or bugs:
                note = None
                if bugs:
                    note = "IMPL BUG: " + "; ".join(
                        (f"no {r['param'].split()[0]} param, so the scripts play the default {r['seq']}, which is on skeleton base {r['seq_base']}"
                         if r["param"].endswith("(default)") else f"{r['param']} {r['seq']} is on skeleton base {r['seq_base']}")
                        + f"; the npc model is base {r['model_base']}" for r in bugs) + " (skelmatch.py, spec rule 2)"
                w.fact(f"{k}-anims", "animations", "; ".join(an) or "no animation params", [cs], "settled", note=note)
                add(300 + len("; ".join(an)))

            # spawns
            sp = spawns.get(k)
            if sp:
                cnt = collections.Counter(sp)
                txt = "; ".join(f"L{lv} {x},{z}" + (f" x{n}" if n > 1 else "") for (lv, x, z), n in sorted(cnt.items()))
                w.fact(f"{k}-spawns", "spawns", f"{len(sp)} spawn(s) in maps/n*.jm2 (level x,z): {txt}", [cs], "settled")
                add(200 + len(txt))
            else:
                w.fact(f"{k}-spawns", "spawns", f"no spawn of {k} in maps/n*.jm2 (placed by script or not at all)", [cs], "settled")
                add(200)

            # interactions
            is_monster = bool(wpage and winfo)
            for n, label in ops.items():
                loc, sub = find_sub(h, f"opnpc{n}", k, cat)
                aploc, apsub = find_sub(h, f"apnpc{n}", k, cat)
                act = f"op{n} {label}"
                note = f"cache op{n}={label}"
                kw = {}
                if loc:
                    kw["impl"] = loc
                    note += f"; our handler [opnpc{n},{sub}]"
                else:
                    kw["impl_gap"] = (f"no [opnpc{n},{k}], [opnpc{n},_{cat or ''}] or [opnpc{n},_] handler; the engine sets the "
                                      f"interaction up ({ENGINE_OPNPC}) and no script runs")
                    kw["gapkind"] = f"no [opnpc{n}] handler"
                if aploc:
                    note += f"; approach [apnpc{n},{apsub}] at {aploc}"
                kind = None
                lab = label.lower()
                if lab == "attack" and loc and sub == "_":
                    kind = "attack"
                elif lab == "trade" and loc and sub == "_shop_keeper":
                    kind = "trade"
                elif not loc and aploc and apsub == "_bank_teller":
                    kind = {"bank": "bank", "talk-to": "talk-banker"}.get(lab)
                if kind and not loc:  # the approach handler is the one that runs
                    kw = {"impl": aploc}
                if kind:
                    ids = [w.source(sid, sk, **skw) for sid, sk, skw in GEN_SRC[kind]]
                    if kind == "attack":
                        ids.append(cs)  # the cache op label is what the claim's first sentence states
                    # settled needs two independent kinds of dated source (spec_check); wiki pages alone are single
                    st = "settled" if len({sk for _, sk, _ in GEN_SRC[kind]} | ({"cache"} if kind == "attack" else set())) > 1 else "single"
                    w.interaction(f"{k}-op{n}", f"npc:{k}", act, GEN_OUT[kind], ids, st, note=note + "; generic handler" + ("; not claimed here (no 2011 source yet, on REVIEW/npcs.md): which combat styles can hit this npc, and the combat messages" if kind == "attack" else ""),
                                  needs=None if st == "settled" else "a dated 2011 Knowledge Base page or recording of this click", **kw)
                elif label.lower() == "attack" and is_monster:
                    w.interaction(f"{k}-op{n}", f"npc:{k}", act, "unknown", [], "unknown",
                                  note=note + f"; own handler; the 2011 wiki has a monster page (wiki-{fs}) but no text on this click", needs="a dated 2011 recording of the attack click", **kw)
                else:
                    w.interaction(f"{k}-op{n}", f"npc:{k}", act, "unknown", [], "unknown", note=note,
                                  needs=f"a 2011 source showing what '{label}' on this npc did", **kw)
                add(450)
                if loc and sub != "_":
                    bkey = loc
                    if bkey not in seen_branch:
                        seen_branch[bkey] = f"{fs}:{k}-op{n}"
                        add(branches(w, B, loc, k, n, f"op{n}"))
                    else:
                        pass
            for trig, lab in (("opnpcu", "use item on npc"), ("opnpct", "cast spell on npc")):
                loc, sub = find_sub(h, trig, k, cat)
                if loc and sub != "_":
                    body = " ".join(t for _, _, t in B.follow(loc)[:80])
                    items = sorted(set(re.findall(r"last_(?:useitem|item)\s*=\s*([a-z_0-9]+)", body)))[:12]
                    for it in (items or [None]):
                        a = f"{lab}" + (f": {it}" if it else "")
                        w.interaction(f"{k}-{trig}" + (f"-{it}" if it else ""), f"npc:{k}", a, "unknown", [], "unknown",
                                      note=f"our handler [{trig},{sub}]", impl=loc,
                                      needs="a 2011 source showing what this did")
                        add(350)
                    if loc not in seen_branch:
                        seen_branch[loc] = f"{fs}:{k}-{trig}"
                        add(branches(w, B, loc, k, trig, trig))
                elif not ops and trig == "opnpcu":
                    pass
        flush(w)
        for sfx in ():
            pass

    # review file
    REVIEW.parent.mkdir(parents=True, exist_ok=True)
    head = ["# REVIEW: npcs", "",
            "Values taken from Void (634), or kept only because our scripts have them, that are not backed by a",
            "May 2011 source. One line each: element | value | source | why. Tyler decides.", ""]
    if not only:
        tail = ["", "## Generic npc actions with no 2011 source", "",
                "These parts of the generic outcomes stay unknown; the rest of each outcome cites the sources in GEN_SRC (settled with a Knowledge Base page plus the wiki, single with the wiki alone).", ""]
        tail += [f"- `{a}`: {what} | candidate: {cand} | {basis}" for a, what, cand, basis in GEN_UNSOURCED]
        REVIEW.write_text("\n".join(head + sorted(set(review)) + tail) + "\n")
    dt = time.time() - t0
    print(f"families {len(fam)} files {files} runtime {dt:.1f}s")
    print(dict(totals))
    print("top impl_gap kinds:", gaps.most_common(8))


def branches(w, B, loc, key, trig, tag):
    """One unknown interaction per mes() line of a handler, with its enclosing condition."""
    n = 0
    lines = B.follow(loc)
    ctx = {}
    out = 0
    for rel, ln, t in lines:
        code = t.split("//")[0].rstrip()
        if not code.strip():
            continue
        ind = len(code) - len(code.lstrip())
        s = code.strip()
        m = re.match(r"^(\}\s*)?(else\s+)?if\s*\((.*)\)\s*\{$", s)
        if m:
            ctx[ind] = ("else if " if m[2] else "if ") + re.sub(r"\s+", " ", m[3])[:80]
            for k in [k for k in ctx if k > ind]:
                del ctx[k]
            continue
        if re.match(r"^\}\s*else\s*\{$", s):
            ctx[ind] = "else"
            for k in [k for k in ctx if k > ind]:
                del ctx[k]
            continue
        m = re.search(r'\bmes\(\s*"([^"]*)"', s)
        if m:
            conds = [ctx[x] for x in sorted(ctx) if x < ind]
            n += 1
            cond = " / ".join(conds[-2:]) or "unconditional"
            w.interaction(f"{key}-{tag}-b{n}", f"npc:{key}", f"{tag} branch: {cond}"[:200], "unknown", [], "unknown",
                          note=f'our outcome: mes("{m[1][:160]}")', impl=f"{rel}:{ln}",
                          needs="a 2011 source showing this branch's result")
            out += 350
            if n >= 40:
                break
    return out


if __name__ == "__main__":
    main()
