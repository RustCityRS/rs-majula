#!/usr/bin/env python3
"""Generate a quest spec with no model tokens: cache + 2011 wiki + existing code + Void.

usage: gen_spec.py <quest debugname|--all|--f2p> [--out DIR] [--force] [--summary]

What it does, all mechanically:
- cache: the quest block (name, quest points, members, master varp), the quest's varps
  (master varp and <master>_*), its quest objs (obj quest=<debugname>), and the npcs/locs
  the quest's scripts trigger on. Each becomes a `settled` pointer fact.
- wiki: the newest revision before 2011-05-23 of the quest page. Infobox and Quest details
  give members, requirements, items and kills. Each walkthrough section is a step fact.
  Each Rewards and Required-for bullet is a fact. Each quoted game message is a message fact.
  Wiki-only facts are `single`.
- cross-checks: wiki members vs cache, quest points vs cache, XP/coins in the rewards vs the
  code's stat_advance/inv_add, quoted messages vs the code. A mismatch is written as an
  IMPL MISMATCH / IMPL GAP note, or as a conflict when two sources disagree.
- dialogue: every line in the quest's scripts, matched to its Void file by text. A matched
  line is `gap` (source Void). An unmatched one is `unknown`. A comment citing a recording
  adds that recording.
Statuses come from spec_check.expected_status, so the output always passes the checker.
Tokens are only needed afterwards, to verify the generated facts and settle conflicts.
"""
import importlib.util
import json
import pathlib
import re
import sys
import time
import urllib.parse
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
C647 = ROOT / "content/647"
UNPACK = C647 / "scripts/_unpack"
VOID = pathlib.Path.home() / "src/void"
CACHE_DIR = pathlib.Path.home() / ".cache/majula-spec"
API = "https://wiki.runescape.tylertelis.com/api.php"
WIKI_URL = "https://wiki.runescape.tylertelis.com/index.php?oldid="
CUTOFF = "2011-05-23"

_spec = importlib.util.spec_from_file_location("spec_check", HERE / "spec_check.py")
spec_check = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(spec_check)


# ---------- cache ----------
def load_blocks(kind):
    blocks, cur = {}, None
    for line in (UNPACK / f"all.{kind}").read_text(errors="replace").splitlines():
        m = re.match(r"^\[([^\]]+)\]\s*$", line)
        if m:
            cur = blocks.setdefault(m.group(1), {})
        elif cur is not None and "=" in line and not line.startswith("//"):
            k, v = line.split("=", 1)
            cur.setdefault(k, []).append(v)
    return blocks


# ---------- wiki ----------
def wiki_page(title):
    """Newest revision before the cutoff: (title, revid, date, text) or None. Cached on disk."""
    CACHE_DIR.mkdir(parents=True, exist_ok=True)
    f = CACHE_DIR / ("wiki-" + re.sub(r"[^A-Za-z0-9]+", "_", title) + ".json")
    if f.exists():
        d = json.loads(f.read_text())
    else:
        q = {"action": "query", "prop": "revisions", "titles": title, "rvlimit": 1, "rvdir": "older",
             "rvstart": CUTOFF + "T00:00:00Z", "rvprop": "ids|timestamp|content", "rvslots": "main",
             "format": "json", "formatversion": 2, "redirects": 1}
        d = json.load(urllib.request.urlopen(API + "?" + urllib.parse.urlencode(q), timeout=30))
        f.write_text(json.dumps(d))
        time.sleep(0.2)
    p = d["query"]["pages"][0]
    if "revisions" not in p:
        return None
    r = p["revisions"][0]
    # a skill icon written over several lines ({{Skill clickpic\n|Skill = Strength\n}}) breaks line parsing
    text = re.sub(r"\{\{\s*Skill clickpic\s*\|\s*(?:Skill\s*=\s*)?([^{}|]+?)\s*\}\}", r"{{Skill clickpic|\1}}", r["slots"]["main"]["content"])
    return p["title"], r["revid"], r["timestamp"][:10], text


QUEST_CONSTANTS = (C647 / "scripts/general/configs/quest.constant").read_text(errors="replace") \
    if (C647 / "scripts/general/configs/quest.constant").exists() else ""


def quest_page(name):
    """The quest's own page: follows '(quest)' pages and 'For the quest, see [[X]]' notes on city pages."""
    page = wiki_page(name)
    if page and re.search(r"\{\{\s*Infobox quest", page[3], re.I):
        return page
    tries = [name + " (quest)", "The " + name]
    if page:
        tries = re.findall(r"[Ff]or the quest,? see \[\[([^\]|]+)", page[3]) \
            + re.findall(r"\{\{otheruses\|[^|}]*\|the quest\|([^}|]+)\}\}", page[3]) + tries
    for t in tries:
        alt = wiki_page(t)
        if alt and re.search(r"\{\{\s*Infobox quest", alt[3], re.I):
            return alt
    return page if page and re.search(r"\{\{\s*Quest details", page[3], re.I) else None


def ordinal(n):
    """Template:Ordinal, revid 592475 (2011-05-03): number + st/nd/rd/th, 11-13 take th."""
    return f"{n}{'th' if n % 100 in (11, 12, 13) else {1: 'st', 2: 'nd', 3: 'rd'}.get(n % 10, 'th')}"


def floor_number(m):
    """Template:FloorNumber, revid 592062 (2010-05-30), as shown by default (the UK span; the US
    span is display:none): 1 -> ground floor ("Ground" with caps), N -> ordinal(N-1) floor. The
    superscript "help" link it adds is left out."""
    args = [a.strip() for a in (m.group(1) or "").split("|")]
    n = int(args[0]) if args and args[0].isdigit() else 1
    if n == 1:
        return ("G" if len(args) > 1 and args[1] == "caps" else "g") + "round floor"
    return ordinal(n - 1) + " floor"


def drop_files(s):
    """Remove [[File:...]] and [[Image:...]] links whole, captions with nested links included."""
    out, k = [], 0
    for m in re.finditer(r"\[\[\s*(?:File|Image):", s, re.I):
        if m.start() < k:
            continue
        out.append(s[k:m.start()])
        depth, j = 0, m.start()
        while j < len(s):
            if s.startswith("[[", j):
                depth += 1; j += 2
            elif s.startswith("]]", j):
                depth -= 1; j += 2
                if depth == 0:
                    break
            else:
                j += 1
        k = j
    return "".join(out) + s[k:]


def drop_template(s, name, repl=""):
    """Replace every {{name ...}} call whole (nested templates included) with repl."""
    out, k = [], 0
    for m in re.finditer(r"\{\{\s*" + re.escape(name) + r"\s*[|}:]", s, re.I):
        if m.start() < k:
            continue
        out.append(s[k:m.start()] + repl)
        depth, j = 0, m.start()
        while j < len(s):
            if s.startswith("{{", j):
                depth += 1; j += 2
            elif s.startswith("}}", j):
                depth -= 1; j += 2
                if depth == 0:
                    break
            else:
                j += 1
        k = j
    return "".join(out) + s[k:]


def strip_wiki(s):
    s = drop_files(s)
    # live Grand Exchange prices and sums of them: today's numbers, not 2011's
    for t in ("formatnum", "#expr", "GEPrice"):
        s = drop_template(s, t, "[GE price]")
    s = re.sub(r"\{\{Skill clickpic\|([^}|]+)[^}]*\}\}", r"\1", s)
    # Template:Skillreq, revid 594342 (2010-12-10): "{{{2}}} {{Skill clickpic|{{{1}}}}} [[{{{1}}}]]"
    s = re.sub(r"\{\{\s*Skillreq\s*\|\s*([^|}]+?)\s*\|\s*([^|}]+?)\s*(?:\|[^{}]*)?\}\}", r"\2 \1", s, flags=re.I)
    s = re.sub(r"\{\{\s*FloorNumber\s*(?:\|([^{}]*))?\}\}", floor_number, s, flags=re.I)
    s = re.sub(r"\{\{[^{}]*\}\}", "", s)
    s = re.sub(r"\[\[(?:[^|\]]*\|)?([^\]]*)\]\]", r"\1", s)
    s = re.sub(r"\[https?://\S+ ([^\]]*)\]", r"\1", s)
    s = re.sub(r"(?i)<br\s*/?>", " ", s)  # a wiki line break sits between two sentences
    s = re.sub(r"(?i)<br\s*/?>", " ", s)  # a wiki line break sits between two sentences
    s = re.sub(r"'''?|<[^>]+>", "", s)
    return re.sub(r"\s+", " ", s).strip()


def template(text, name):
    m = re.search(r"\{\{\s*" + name + r"\s*\|", text, re.I)
    if not m:
        return {}
    depth, k, start = 0, m.start(), m.end()
    while k < len(text):
        if text.startswith("{{", k) or text.startswith("[[", k):
            depth += 1; k += 2; continue
        if text.startswith("}}", k) or text.startswith("]]", k):
            depth -= 1; k += 2
            if depth == 0:
                break
            continue
        k += 1
    body = text[start:k - 2]
    parts, cur, d = [], "", 0
    for ch_i, ch in enumerate(body):
        two = body[ch_i:ch_i + 2]
        if two in ("{{", "[["):
            d += 1
        elif two in ("}}", "]]"):
            d -= 1
        if ch == "|" and d == 0:
            parts.append(cur); cur = ""
        else:
            cur += ch
    parts.append(cur)
    out = {}
    for part in parts:
        if "=" in part:
            key, v = part.split("=", 1)
            out[key.strip().lower()] = v.strip()
    return out


def sections(text):
    """[(level, title, body)] for == headings."""
    parts = re.split(r"^(=+)\s*(.*?)\s*=+\s*$", text, flags=re.M)
    out = []
    for i in range(1, len(parts), 3):
        out.append((len(parts[i]), parts[i + 1], parts[i + 2]))
    return out


def questreq(name):
    """Template:Questreq (newest revision before the cutoff): the quest list its #switch shows for
    `name`, flattened in page order, or None when the template has no entry for it."""
    page = wiki_page("Template:Questreq")
    if not page:
        return None, None, ""
    m = re.search(r"^\|" + re.escape(name) + r"\s*=(.*?)(?=^\|[^-*:\n][^=\n]*=|^\}\})", page[3], re.M | re.S)
    if not m:
        return None, page, ""
    # ":*" bullets, and the odd bare "*" one (Fairy Tale I's Lost City), which still renders as a bullet
    items = [(len(d), strip_wiki(x)) for d, x in re.findall(r"^:?(\*+)\s*(.+)$", m.group(1), re.M)]
    items = [(d, n) for d, n in items if n]
    return [n for _, n in items], page, render_tree(items)


def render_tree(items):
    """The template's nesting in words: a sub-bullet is a requirement of the bullet above it.
    [(1, A), (2, B), (3, C), (1, D)] -> "A (which needs B (which needs C)), D"."""
    def walk(i, depth):
        out = []
        while i < len(items) and items[i][0] >= depth:
            d, n = items[i]
            i += 1
            if i < len(items) and items[i][0] > d:
                sub, i = walk(i, items[i][0])
                n += f" (which needs {'; '.join(sub)})"
            out.append(n)
        return out, i
    return ", ".join(walk(0, items[0][0])[0]) if items else ""


def value_lines(v):
    """An infobox value one line per entry: bullets and plain lines alike, wiki markup stripped."""
    return [x for x in (strip_wiki(re.sub(r"^[*:#]+\s*", "", ln)) for ln in v.splitlines()) if x]


def bullets(body):
    return [strip_wiki(b) for b in re.findall(r"^\*+\s*(.+)$", body, re.M) if strip_wiki(b)]


# ---------- code ----------
ALL_MASTERS = set()  # every quest's master varp / varpbit basevar, filled in main()


def is_hub(text):
    """A shared file (quest list, journal router) that reads many quests' varps is no single quest's code."""
    return len(ALL_MASTERS & set(re.findall(r"%([a-z0-9_]+)", text))) > 3


def quest_files(*names):
    """Scripts that belong to the quest: its folder (found through %master) plus files using its objs."""
    files = set()
    for p in (C647 / "scripts").rglob("*.rs2"):
        if "_unpack" in p.parts:
            continue
        t = p.read_text(errors="replace")
        if any(n and re.search(r"%" + re.escape(n) + r"\b", t) for n in names) and not is_hub(t):
            files.add(p)
    # the rest of each quest folder (journal, npc files that only read sub-varps)
    for p in list(files):
        rel = p.relative_to(C647 / "scripts").parts
        if rel[0] == "quests" and len(rel) > 2:
            files.update((C647 / "scripts" / rel[0] / rel[1]).rglob("*.rs2"))
    return sorted(files)


VOID_INDEX = None


def norm(s):
    s = re.sub(r"<[^>]+>", "", s)
    return re.sub(r"[^a-z0-9]+", "", s.lower())


def void_index():
    global VOID_INDEX
    if VOID_INDEX is None:
        VOID_INDEX = {}
        for p in (VOID / "game/src/main/kotlin").rglob("*.kt"):
            for line in p.read_text(errors="replace").splitlines():
                if line.lstrip().startswith("//"):
                    continue
                for s in re.findall(r'"((?:[^"\\]|\\.)*)"', line):
                    if len(norm(s)) >= 6:
                        files = VOID_INDEX.setdefault(norm(s), [])
                        if str(p.relative_to(VOID)) not in files:
                            files.append(str(p.relative_to(VOID)))
    return VOID_INDEX


def void_find(text, speaker=""):
    """The Void file holding this line; when several do, the one named after the speaker or quest."""
    idx, n = void_index(), norm(text)
    hits = idx.get(n)
    if not hits and len(n) > 30:  # Void may split a line over two npc() calls; match on a long prefix
        hits = [f for k, v in idx.items() if len(k) > 20 and (n.startswith(k) or k.startswith(n)) for f in v]
    if not hits:
        return None
    want = [w for w in re.split(r"[^a-z0-9]+", (speaker + " " + VOID_HINT).lower()) if len(w) > 2]
    def score(f):
        stem = norm(pathlib.Path(f).stem)
        return sum(1 for w in want if w in stem or w in f.lower())
    best = max(hits, key=score)
    if len(n) < 25 and score(best) == 0:
        return None  # a stock line ("Thank you.") in some unrelated Void file proves nothing
    return best


VOID_HINT = ""  # set per quest: its name and debugname, to prefer the quest's own Void files


CALL = re.compile(r"(?:~(chatnpc(?:noturn)?|chatplayer|p_choice\d(?:_header)?|mesbox(?:_np)?|objbox)|@(multi\d(?:_header)?))\((.*)\);\s*$")
# @multiN / @multiN_header (chat.rs2 labels: string, label pairs, then the title) are the same menus as
# ~p_choiceN(_header); before 2026-12-05 they were missing (Pirate's Treasure customs officer). A call
# may run over several lines (the tutorial guides' @multiN_header); its lines are joined.
# split_init("<p,expr>line", ...) then ~chatnpc_page("<name>", <npc>, 0) (or the _cutscene form) a few
# lines on: a chatnpc line laid out by hand (Unstable Foundations' Sir Vant). The npc is the speaker.
SPLIT = re.compile(r'^split_init\(("<p,.*"),\s*\d+,\s*\d+,\s*\w+\);\s*$')
SPLIT_PAGE = re.compile(r'~chatnpc(?:_cutscene)?_page\("[^"]*",\s*([a-z0-9_]+),')
MULTI_OPEN = re.compile(r"^(?:~p_choice\d|@multi\d)\w*\((?!.*\);\s*$)")
# mesbox_np (no "Click here to continue", chat.rs2) shows the same text as mesbox; it is filed as mesbox.
# ~chatnpc_specific(<name>, <npc>, "<line>"): the npc argument is the speaker. A proc whose body is
# only ~chatnpc_specific(..., <npc>, $line) (Goblin Diplomacy's ~gobdip_wartface) is a wrapper: its
# callers' string is that npc's line.
SPECIFIC = re.compile(r"~chatnpc_specific\((?:\"[^\"]*\"|[a-z_]+\([a-z0-9_]+\)),\s*([a-z0-9_]+),\s*(.*)\);\s*$")
WRAPPER = re.compile(r"^\[proc,([a-z0-9_]+)\]\(string \$([a-z0-9_]+)\)\s*$")
def chat_wrappers(code):
    """proc name -> npc for one-line ~chatnpc_specific wrappers in the quest's scripts."""
    out = {}
    for lines in code.values():
        for i, l in enumerate(lines[:-1]):
            w = WRAPPER.match(l.strip())
            m = w and SPECIFIC.search(lines[i + 1].strip())
            if m and m.group(2).strip() == "$" + w.group(2):
                out[w.group(1)] = m.group(1)
    return out
HEADER = re.compile(r"^\[([a-z0-9_]+),([a-z0-9_]+)\]")
def script_strings(body):
    """The string literals in a call's arguments. A <tag> inside a string may hold its own quoted
    strings (<text_gender("lad", "lass")>), so a quote only ends the string outside a tag."""
    out, i = [], 0
    while (i := body.find('"', i)) >= 0:
        j, depth = i + 1, 0
        while j < len(body):
            c = body[j]
            if c == "\\":
                j += 2
                continue
            if c == "<" and body[j + 1:j + 2].isalpha():
                depth += 1
            elif c == ">" and depth:
                depth -= 1
            elif c == '"' and depth:
                k = body.find('"', j + 1)  # a quoted argument inside the tag
                j = len(body) if k < 0 else k
            elif c == '"':
                break
            j += 1
        out.append(body[i + 1:j])
        i = j + 1
    return out
EXPR = re.compile(r"^<p,([a-z_]+)>")
VIDEO = re.compile(r"(\d{4}-\d{2}-\d{2})\s+([A-Za-z0-9_-]{11})\b")
def split_comment(s):
    """Split a line into code and a trailing // comment (outside strings)."""
    q = False
    for i, c in enumerate(s):
        if c == '"' and (i == 0 or s[i - 1] != "\\"):
            q = not q
        elif not q and s.startswith("//", i):
            return s[:i].rstrip(), s[i + 2:].strip()
    return s, ""


RECDATE = re.compile(r"(\d{4}-\d{2}-\d{2}) recording")


# ---------- output ----------
def q(s):
    return json.dumps(s, ensure_ascii=False)


class Spec:
    def __init__(self):
        self.sources, self.facts, self.dialogue, self.ids = {}, [], [], set()

    def src(self, sid, **kw):
        self.sources.setdefault(sid, {"id": sid, **kw})
        return sid

    def _id(self, base):
        i, sid = 1, base
        while sid in self.ids:
            i += 1
            sid = f"{base}-{i}"
        self.ids.add(sid)
        return sid

    def fact(self, fid, section, claim, sources, **kw):
        srcs = [self.sources[s] for s in sources]
        status = spec_check.expected_status(srcs)
        e = {"id": self._id(fid), "section": section, "claim": claim, "sources": sources, "status": status, **kw}
        if status == "unknown":
            e["sources"] = []
        if status in ("single", "gap", "unknown") and "needs" not in e:
            e["needs"] = "A dated recording, or a second dated source of a different kind."
        self.facts.append(e)

    def conflict(self, fid, section, claim, alts, **kw):
        self.facts.append({"id": self._id(fid), "section": section, "claim": claim, "sources": [],
                           "status": "conflict", "alternatives": alts, **kw})

    def dia(self, e):
        srcs = [self.sources[s] for s in e["sources"]]
        e["status"] = spec_check.expected_status(srcs)
        if e.get("alternatives"):  # recordings disagree with the code's text
            e["sources"], e["status"] = [], "conflict"
        if e["status"] == "unknown":
            e["needs"] = "Line not found in Void or a recording: find its origin or a recording."
        e["id"] = self._id(e["id"])
        self.dialogue.append(e)

    def dump(self, feature):
        out = ["# GENERATED by .claude/skills/feature-spec/scripts/gen_spec.py; no fact here is checked yet.",
               "# Verify facts against their sources; record results in <name>.checks.toml, not here.", "",
               "[feature]"]
        out += [f"{k} = {q(v)}" for k, v in feature.items()]
        def block(kind, e):
            out.append("")
            out.append(f"[[{kind}]]")
            for k, v in e.items():
                if k == "alternatives":
                    continue
                out.append(f"{k} = {q(v)}")
            for a in e.get("alternatives", []):
                out.append(f"[[{kind}.alternatives]]")
                out.append(f"claim = {q(a['claim'])}")
                out.append(f"sources = {q(a['sources'])}")
        for s in self.sources.values():
            block("sources", s)
        for f in self.facts:
            block("facts", f)
        for d in self.dialogue:
            block("dialogue", d)
        return "\n".join(out) + "\n"


# ---------- the generator ----------
def bare(t):
    """Text without punctuation, for telling punctuation-only differences apart. A comma between
    digits is part of the number, not punctuation: "2,500" and "2500" differ in wording (BKF d081)."""
    return re.sub(r"(?!(?<=\d),(?=\d))[^\w\s']", "", t).strip()


def canon_who(speaker):
    """The speaker column spec_canon.py writes for a spec speaker (the matches TSV's first column)."""
    return {"player": "PLAYER"}.get(speaker, speaker)


def load_matches(stem, by_speaker=False):
    """recordings-matrix output: text -> [(video id, upload date, seconds, OCR score, seen text, read)].
    by_speaker keys it (canon_who(speaker), text) instead: two npcs with the same line (Osman's and
    Leela's "You have got the skirt, good.") must not share each other's sightings. A row whose
    speaker is "-" (a hand-written canon row) counts for any speaker."""
    p = ROOT / "docs/spec/647/recordings/matches" / f"{stem}.tsv"
    m = {}
    if p.exists():
        for line in p.read_text(encoding="utf-8").splitlines()[1:]:
            f = line.split("\t")
            who, text, vid, date, sec, score = f[:6]
            seen, read = (f[6], f[7]) if len(f) >= 8 else (text, "ocr")
            m.setdefault((who, text) if by_speaker else text, []).append((vid, date, sec, score, seen, read))
    return m


def gen_quest(debugname, C):
    rec_matches = load_matches(debugname, by_speaker=True)
    qb = C["quest"].get(debugname)
    if qb is None:
        raise SystemExit(f"no [{debugname}] in all.quest")
    name = qb.get("name", [debugname])[0]
    mkey = "masterquestvarp" if "masterquestvarp" in qb else "masterquestvarpbit"
    master = qb.get(mkey, [""])[0].split(",")[0]
    mfile = "varp" if mkey == "masterquestvarp" else "varpbit"
    # the 647 cache flags members on only a few quests: a missing flag says nothing
    members_cache = True if qb.get("members", [""])[0] in ("yes", "true", "1") else None
    S = Spec()
    global VOID_HINT
    VOID_HINT = f"{debugname} {name}"
    cq = S.src("cache-quest", kind="cache", ref=f"quest:{debugname}")
    files = quest_files(master, C["varpbit"].get(master, {}).get("basevar", [""])[0] if mfile == "varpbit" else "")
    rel = lambda p: str(p.relative_to(ROOT))
    code = {p: p.read_text(errors="replace").splitlines() for p in files}
    alltext = "\n".join("\n".join(v) for v in code.values())

    def grep_impl(pattern):
        for p, lines in code.items():
            for i, l in enumerate(lines, 1):
                if not l.strip().startswith("//") and re.search(pattern, l):
                    return f"{rel(p)}:{i}"
        return None

    # cache facts
    qp = qb.get("questpoints", [None])[0]  # missing is not 0
    if master:
        vsrc = []
        for v in [master] + sorted(k for k in C[mfile] if k.startswith(master + "_")):
            vsrc.append(S.src(f"cache-{mfile}-{v}", kind="cache", ref=f"{mfile}:{v}"))
        mv = qb[mkey][0].split(",")
        S.fact("varp-progress", "varps",
               f"Progress {mfile} {mv[0]}: 0 not started, {mv[1]} started, {mv[2]} complete; quest {mfile}s: "
               + ", ".join(s.removeprefix(f'cache-{mfile}-') for s in vsrc) + ".",
               [cq] + vsrc, impl=grep_impl(r"%" + master + r"\s*=") or "")
    objs = sorted(k for k, b in C["obj"].items() if b.get("quest", [""])[0] == debugname)
    if objs:
        S.fact("items-quest-objs", "items", "Quest items (names, examines, destroy text from the cache): " + ", ".join(objs) + ".",
               [S.src(f"cache-obj-{o}", kind="cache", ref=f"obj:{o}") for o in objs])
    for kind in ("npc", "loc"):
        found = sorted(set(re.findall(r"^\[op" + kind + r"[u0-9],([a-z0-9_]+)\]", alltext, re.M)) & set(C[kind]))
        for k in found:
            ops = [f"{o}={v[0]}" for o, v in C[kind][k].items() if re.match(r"^(members)?op\d$", o)]
            S.fact(f"{kind}-{k}", kind + "s", f"{kind} {k}: " + (", ".join(ops) or "no ops") + ".",
                   [S.src(f"cache-{kind}-{k}", kind="cache", ref=f"{kind}:{k}")],
                   impl=grep_impl(r"^\[op" + kind + r"[u0-9]," + k + r"\]") or "")

    # wiki
    page = quest_page(name)
    feature = {"id": "quest-" + re.sub(r"[^a-z0-9]+", "-", name.lower().replace("'", "")).strip("-"), "name": name,
               "category": "quest", "members": bool(members_cache), "build_date": CUTOFF, "status": "generated",
               "debugname": debugname, "code": sorted({rel(p.parent) for p in files})}
    if not files:
        feature["impl"] = "IMPL GAP: no scripts for this quest (no file reads its master varp)."
    if page is None:
        S.fact("wiki-missing", "other", f"The wiki mirror has no revision of '{name}' before {CUTOFF}.", [],
               needs="Another dated source: Wayback (RuneHQ, Jagex KB), recordings.")
    else:
        title, revid, date, text = page
        w = S.src("wiki-quest", kind="wiki", ref=f"{title}, revid {revid}", date=date, url=f"{WIKI_URL}{revid}")
        info = {**template(text, "Infobox quest"), **template(text, "Quest details")}
        wm = info.get("members", "").strip().lower()
        # a quest retired to a miniquest (Witch's Potion, Sheep Shearer: 24 June 2010) says so on its page
        mini = re.search(r"\[\[\s*Category\s*:\s*Miniquests\s*[\]|]", text, re.I)
        if mini:
            said = re.search(r"[^.\n]*\b(?:bec[oa]me|discontinued)\b[^.\n]*(?:mini)?quests?\b[^.\n]*\.", text, re.I)
            S.fact("status-miniquest", "other", "A miniquest, not a quest: the page is in Category:Miniquests"
                   + (f'; it says "{strip_wiki(said.group(0)).lstrip("*#: ")}"' if said else "."), [w])
        if wm in ("yes", "no"):
            feature["members"] = wm == "yes"
            if members_cache and wm == "no":
                S.conflict("req-members", "requirements", "Members or free-to-play.",
                           [{"claim": "Members quest (members=true in the cache quest).", "sources": [cq]},
                            {"claim": "Free-to-play quest.", "sources": [w]}])
            elif members_cache:
                S.fact("req-members", "requirements", "Members quest.", [cq, w])
            else:
                kind = "miniquest" if mini else "quest"
                S.fact("req-members", "requirements", f"Members {kind}." if wm == "yes" else f"Free-to-play {kind}.", [w],
                       needs="A second dated source (RuneHQ or Jagex KB on Wayback, or a recording on a free world); the cache quest has no members flag.")
        for key, sec in (("requirements", "requirements"), ("items", "requirements"), ("kills", "requirements"), ("start", "steps")):
            v = info.get(key, "").strip()
            if not v:
                continue
            srcs = [w]
            if key == "items":
                # a "Recommended:" line starts a second list in the same value
                v, *rest = re.split(r"^\W*recommended(?: items)?\W*$", v, maxsplit=1, flags=re.I | re.M)
                rec = rest[0] if rest else ""
                if value_lines(rec):
                    S.fact("wiki-recommended", sec, "Recommended: " + "; ".join(value_lines(rec)), [w])
            kw = {}
            if key == "requirements":
                for qm in re.finditer(r"\{\{\s*Questreq\s*\|\s*([^|}]+?)\s*(?:\|[^{}]*)?\}\}", v, re.I):
                    qs, tpage, tree = questreq(qm.group(1))
                    ext = [x for x in value_lines(info.get("extendedreq", "")) if not re.match(r"\d", x)]
                    if ext:
                        # the page's own flattened list (Quest details |extendedReq=), next to the template's
                        S.fact("wiki-extendedreq", sec, "Quests (the page's extendedReq list): " + ", ".join(ext), [w])
                        qnorm = lambda x: re.sub(r"[^a-z0-9]", "", x.lower())
                        tq = {qnorm(x) for x in qs or []}
                        only_page = [x for x in ext if qnorm(x) not in tq]
                        only_tpl = [x for x in qs or [] if qnorm(x) not in {qnorm(y) for y in ext} and not re.match(r"\d", x)]
                        if only_page or only_tpl:
                            kw["note"] = ("The page's extendedReq list differs from Template:Questreq."
                                          + (f" Only on the page: {', '.join(only_page)}." if only_page else "")
                                          + (f" Only in the template: {', '.join(only_tpl)}." if only_tpl else ""))
                    if qs:
                        srcs.append(S.src("wiki-questreq", kind="wiki", ref=f"{tpage[0]}, revid {tpage[1]}",
                                          date=tpage[2], url=f"{WIKI_URL}{tpage[1]}"))
                    shown = "Quests: " + tree if qs else f"Quests: the Questreq list for {qm.group(1)} (no entry found)"
                    v = v.replace(qm.group(0), shown)
            parts = value_lines(v)
            if parts:
                S.fact(f"wiki-{key}", sec, f"{key.capitalize()}: " + "; ".join(parts), srcs, **kw)
        secs = sections(text)
        in_walk, walk_text = False, []
        for lvl, head, body in secs:
            h = head.lower()
            if lvl == 2:
                in_walk = h in ("walkthrough", "quick guide")
            if in_walk:
                walk_text.append(body)
                # the Quest details box has its own wiki-* facts; keep it out of the step text
                body = drop_template(body, "Quest details")
            if h in ("rewards", "reward"):
                for b in bullets(body):
                    m_qp = re.match(r"^(\d+) Quest Points?", b, re.I)
                    impl, note = "", ""
                    if m_qp:
                        # what the code awards: ^<x>_questpoints in the quest's scripts, valued in quest.constant
                        code_qp = ""
                        cm = re.search(r"\^(\w+_questpoints)\b", alltext)
                        if cm:
                            vm = re.search(r"^\^" + cm.group(1) + r"\s*=\s*(\d+)", QUEST_CONSTANTS, re.M)
                            if vm:
                                code_qp = f"The code awards {vm.group(1)} (^{cm.group(1)})."
                        kw = {"note": code_qp} if code_qp else {}
                        if qp is None:
                            S.fact("reward-qp", "rewards", b, [w], needs="A second dated source; the cache quest has no questpoints field.", **kw)
                        elif m_qp.group(1) != qp:
                            S.conflict("reward-qp", "rewards", "Quest points.",
                                       [{"claim": f"{qp} quest points (questpoints={qp} in the cache quest).", "sources": [cq]},
                                        {"claim": f"{m_qp.group(1)} quest points.", "sources": [w]}], **kw)
                        else:
                            S.fact("reward-qp", "rewards", b, [cq, w], **kw)
                        continue
                    m_xp = re.search(r"([\d,]+) (\w+) (?:experience|xp)", b, re.I)
                    if m_xp:
                        n, skill = int(m_xp.group(1).replace(",", "")), m_xp.group(2).lower()
                        impl = grep_impl(rf"stat_advance\({skill},\s*{n * 10}\)")
                        if not impl:
                            other = grep_impl(rf"stat_advance\({skill},")
                            note = "" if not files else f"IMPL MISMATCH: code has a different {skill} amount at {other}" if other else f"IMPL GAP: no stat_advance({skill}, {n * 10})"
                    m_obj = re.match(r"^([\d,]+) (?:noted )?(\w[\w ']*?)s?\b", b)
                    if not m_xp and m_obj:
                        n = m_obj.group(1).replace(",", "")
                        impl = grep_impl(rf"inv_add\(inv,\s*\w+,\s*{n}\)")
                        if not impl and files:
                            note = f"IMPL GAP?: no inv_add(inv, *, {n}) in the quest's scripts"
                    kw = {"impl": impl} if impl else {}
                    if note:
                        kw["note"] = note
                    S.fact("reward", "rewards", b, [w], **kw)
            elif h.startswith("required for"):
                for b in bullets(body):
                    S.fact("required-for", "other", f"Required for: {b}", [w])
            elif in_walk and lvl >= 3:
                claim = strip_wiki(body)
                # headings can hold links, files and templates too: ====[[Sir Leye]]====
                shead = strip_wiki(head) or head
                if claim:
                    S.fact("step-" + re.sub(r"[^a-z0-9]+", "-", shead.lower()).strip("-")[:40], "steps", f"{shead}: {claim}", [w])
            elif in_walk and lvl == 2 and strip_wiki(body):
                S.fact("step-walkthrough", "steps", strip_wiki(body), [w])
        # quoted game messages in the walkthrough (trivia and history quotes are not game text)
        quoted = set()
        for ln in "\n".join(walk_text).splitlines():
            if re.match(r"\s*(\{\||\||!)", ln) or "style=" in ln:  # table markup, not game text
                continue
            for qm in re.finditer(r'"([^"\n]{15,240})"', ln):
                if re.search(r"(latin|translat\w*|means?)\W*(for|as)?\W*$", ln[:qm.start()], re.I):
                    continue  # an English rendering of the line, not the line itself
                quoted.add(qm.group(1))
        for msg in sorted(quoted):
            m = strip_wiki(msg)
            impl = next((f"{rel(p)}:{i}" for p, ls in code.items() for i, l in enumerate(ls, 1) if norm(m) in norm(l)), "")
            kw = {"impl": impl} if impl else ({"note": "IMPL GAP?: not found in the quest's scripts"} if files else {})
            S.fact("message", "messages", f"Message or line quoted by the wiki: \"{m}\"", [w], **kw)

    # dialogue
    n = 0
    wrappers = chat_wrappers(code)
    WRAPCALL = re.compile(r"~(" + "|".join(map(re.escape, wrappers)) + r")\((.*)\);\s*$") if wrappers else None
    for p, lines in code.items():
        branch, comment, npc = "?", "", "-"
        skip = set()  # continuation lines of a call joined onto its first line
        for i, line in enumerate(lines, 1):
            if i in skip:
                continue
            s = line.strip()
            h = HEADER.match(s)
            if h:
                branch, comment = f"{h.group(1)},{h.group(2)}", ""
                if h.group(1).startswith("opnpc"):
                    npc = h.group(2)
                elif h.group(1) != "label":
                    npc = "-"
                continue
            if s.startswith("//"):
                comment = (comment + " " + s.lstrip("/ ")).strip()
                continue
            s, tail = split_comment(s)
            if tail:
                comment = (comment + " " + tail).strip()
            if MULTI_OPEN.match(s):
                j = i
                while j < len(lines) and not re.search(r"\);\s*$", s):
                    s += " " + split_comment(lines[j].strip())[0]
                    j += 1
                    skip.add(j)
            m = CALL.search(s)
            line_npc = npc
            if not m:
                sm = SPECIFIC.search(s)
                wm = WRAPCALL.search(s) if WRAPCALL and not sm else None
                xm = SPLIT.match(s) if not sm else None
                pm = next((SPLIT_PAGE.search(x) for x in lines[i:i + 6] if SPLIT_PAGE.search(x)), None) if xm else None
                if sm:
                    kind, line_npc, body = "chatnpc", sm.group(1), sm.group(2)
                elif pm:
                    kind, line_npc, body = "chatnpc", pm.group(1), xm.group(1)
                elif wm:
                    kind, line_npc, body = "chatnpc", wrappers[wm.group(1)], wm.group(2)
                else:
                    comment = ""
                    continue
            else:
                kind, multi, body = m.groups()
                kind = {"mesbox_np": "mesbox", "chatnpcnoturn": "chatnpc"}.get(kind, kind) or "p_choice" + multi[len("multi"):]
            strings = script_strings(body)
            if not strings:
                continue
            n += 1
            if kind.startswith("p_choice"):
                if kind.endswith("_header"):  # the last string is the menu title, not an option
                    comment = (comment + f" menu title {strings[-1]!r}").strip()
                    strings = strings[:-1]
                speaker, expr, text = "choice", "", " | ".join(strings)
                vf = all(void_find(x, npc) for x in strings) and void_find(strings[0], npc)
            else:
                text = strings[0]
                em = EXPR.match(text)
                expr = em.group(1) if em else ""
                text = EXPR.sub("", text)
                speaker = {"chatnpc": line_npc, "chatplayer": "player"}.get(kind, kind)
                vf = void_find(text, line_npc)
            srcs = []
            if vf:
                srcs.append(S.src("void-" + pathlib.Path(vf).stem, kind="void", ref=f"~/src/void {vf}"))
            for d, vid in VIDEO.findall(comment):
                srcs.append(S.src(f"rec-{vid}", kind="recording", ref=vid, date=d, url=f"https://www.youtube.com/watch?v={vid}"))
            if not VIDEO.search(comment):
                for d in RECDATE.findall(comment):
                    srcs.append(S.src(f"rec-unknown-{d}", kind="recording", ref="unknown", date=d,
                                      note="Cited in code comments without a video id."))
            other = {}  # text a video shows instead -> its sources
            for vid, date, sec, score, seen, read in rec_matches.get((canon_who(speaker), text), []) + (rec_matches.get(("-", text), []) if canon_who(speaker) != "-" else []):
                sid = S.src(f"rec-{vid}", kind="recording", ref=vid, date=date,
                            url=f"https://www.youtube.com/watch?v={vid}",
                            note="date is the upload date; footage not dated on screen yet")
                comment = (comment + ("; " if comment else "") + f"rec-{vid} {sec}s (OCR {score}, {read} read)"
                           + ("" if seen == text else f" shows {seen!r}")).strip()
                if seen == text:
                    srcs.append(sid)
                else:
                    other.setdefault(seen, []).append(sid)
            e = {"id": f"d{n:03d}", "speaker": speaker}
            if expr:
                e["expression"] = expr
            code_text = text
            latest = lambda sids: max((S.sources[s].get("date", "") for s in sids
                                       if S.sources[s].get("kind") == "recording"), default="")
            if other and all(bare(t) == bare(text) for t in other):
                # Tyler, 2026-12-04: where recordings differ only in punctuation, Jagex probably
                # added it later; take the version with the fullest punctuation.
                seen_as = {text: srcs, **other}
                # count punctuation marks only: a space after "..." is not punctuation
                # Tyler, 2026-12-05: on a tie, prefer the later video ("Why would jagex remove
                # punctuation?"); void and code are undated, so any video beats them on a tie
                marks = lambda t: (len(re.findall(r"[^\w\s']", t)), latest(seen_as[t]))
                ranked = sorted(seen_as, key=marks, reverse=True)
                if len(ranked) == 1 or marks(ranked[0]) > marks(ranked[1]):
                    # the other wordings have the same words, so their videos back this line too;
                    # the note above keeps what each video showed
                    text, srcs, other = ranked[0], seen_as[ranked[0]] + [
                        s for t in ranked[1:] for s in seen_as[t] if s not in seen_as[ranked[0]]], {}
                    comment += ("; " if comment else "") + "fullest punctuation taken (Tyler's rule, 2026-12-04)"
                    if len(ranked) > 1 and marks(ranked[0])[0] == marks(ranked[1])[0]:
                        comment += "; same number of marks, so the later video's wording (Tyler, 2026-12-05)"
                    if text != code_text:
                        comment += f"; IMPL BUG: code has {code_text!r}"
            if other and not srcs:
                # Nothing backs the code's wording (no void, no video shows it), so it is not an
                # alternative: the videos decide among themselves (princeali d266, 2026-12-05).
                marks = lambda t: (len(re.findall(r"[^\w\s']", t)), latest(other[t]))
                ranked = sorted(other, key=marks, reverse=True)
                if len(ranked) == 1 or (all(bare(t) == bare(ranked[0]) for t in ranked)
                                        and marks(ranked[0]) > marks(ranked[1])):
                    text, srcs = ranked[0], other[ranked[0]] + [
                        s for t in ranked[1:] for s in other[t] if s not in other[ranked[0]]]
                    if len(ranked) > 1:
                        comment += "; fullest punctuation taken (Tyler's rule, 2026-12-04)"
                        if marks(ranked[0])[0] == marks(ranked[1])[0]:
                            comment += "; same number of marks, so the later video's wording (Tyler, 2026-12-05)"
                    other = {}
                comment += f"; IMPL BUG: code has {code_text!r}, which no source shows"
            e.update({"text": text, "branch": branch, "impl": f"{rel(p)}:{i}", "sources": srcs})
            if comment:
                e["note"] = comment
            if other:
                e["alternatives"] = ([{"claim": text, "sources": srcs}] if srcs else []) + [
                    {"claim": t, "sources": v} for t, v in other.items()]
            S.dia(e)
            comment = ""
    return feature, S


def main():
    args = sys.argv[1:]
    out = ROOT / "docs/spec/647/quests"
    force = "--force" in args
    summary = "--summary" in args
    if "--out" in args:
        i = args.index("--out"); out = pathlib.Path(args[i + 1]); del args[i:i + 2]
    args = [a for a in args if a not in ("--force", "--summary")]
    C = {k: load_blocks(k) for k in ("quest", "obj", "npc", "loc", "varp", "varpbit")}
    for qb in C["quest"].values():
        if "masterquestvarp" in qb:
            ALL_MASTERS.add(qb["masterquestvarp"][0].split(",")[0])
        elif "masterquestvarpbit" in qb:
            vb = qb["masterquestvarpbit"][0].split(",")[0]
            ALL_MASTERS.update({vb, C["varpbit"].get(vb, {}).get("basevar", [""])[0]} - {""})
    if args == ["--all"] or args == ["--f2p"]:
        pack = [l.split("=", 1)[1].strip() for l in (C647 / "pack/quest.pack").read_text().splitlines() if "=" in l]
        names = [x for x in pack if x in C["quest"]]
        f2p_only = args == ["--f2p"]
    else:
        names, f2p_only = args, False
    out.mkdir(parents=True, exist_ok=True)
    totals, written = {}, 0
    # features that already have a hand-written spec in the output folder are left alone
    hand = {}
    for f in out.glob("*.toml"):
        t = f.read_text(errors="replace")
        if not t.startswith("# GENERATED"):
            m = re.search(r'^id = "([^"]+)"', t, re.M)
            if m:
                hand[m.group(1)] = f.name
    for dn in names:
        try:
            feature, S = gen_quest(dn, C)
        except Exception as ex:  # keep going over the whole list
            print(f"{dn}: FAILED {ex!r}", file=sys.stderr)
            continue
        if f2p_only and (feature["members"] or not any(e["id"] == "req-members" for e in S.facts)):
            continue
        if feature["id"] in hand:  # never, even with --force
            print(f"{dn}: {feature['id']} has a hand-written spec ({hand[feature['id']]}); skipped", file=sys.stderr)
            continue
        f = out / f"{dn}.toml"
        if f.exists() and not f.read_text().startswith("# GENERATED"):
            print(f"{dn}: {f} is hand-written; not overwritten", file=sys.stderr)
            continue
        f.write_text(S.dump(feature))
        written += 1
        c = {}
        for e in S.facts + S.dialogue:
            c[e["status"]] = c.get(e["status"], 0) + 1
            totals[e["status"]] = totals.get(e["status"], 0) + 1
        gaps = sum(1 for e in S.facts if "IMPL" in e.get("note", ""))
        if not summary:
            print(f"{dn}: {len(S.facts)} facts {len(S.dialogue)} lines {c} impl-notes={gaps}")
    print("TOTAL", written, "quests", totals)


if __name__ == "__main__":
    main()
