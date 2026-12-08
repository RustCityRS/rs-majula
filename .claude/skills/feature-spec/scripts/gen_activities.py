#!/usr/bin/env python3
"""Generate the 647 specs for the "activities" category (docs/spec/647/PLAN.md).

  python3 gen_activities.py [--no-net]

Writes docs/spec/647/activities/<name>.toml (never over a hand-written file) and
docs/spec/647/REVIEW/activities.md. One file per:
  minigame/activity   every row of the 2011 wiki "Activities" page (rev 517517, 2011-05-22)
  random_event        every event of the wiki "Random events" page, plus the overview
  holiday             every holiday event of the wiki "Holiday events" page, with run dates
  area                one file per area family (wilderness, multiway, PvP worlds, free-world
                      squares, music mapzones, the bare cache areas)
  task                one file per Task set (cache structs, task_done / task_requirements)
Facts come from the cache (settled, pointed at by ref), the wiki mirror (single) and the Wayback
RuneScape Knowledge Base (single). Every op a cache npc/loc/obj offers, and every player-facing
handler in the activity's scripts, is an [[interactions]] entry with impl (path:line) or impl_gap;
each handler branch with a mes()/dialogue line is its own entry.

All wiki and Wayback pages are cached in ~/.cache/majula-spec/ and fetched one at a time.
"""
import collections
import html
import importlib.util
import json
import pathlib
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

ROOT, SCRIPTS, OUT = S.ROOT, S.SCRIPTS, S.SPEC / "activities"
GEN = "gen_activities.py"
CACHE_DIR = G.CACHE_DIR
NO_NET = "--no-net" in sys.argv
STATS = collections.Counter()   # impl_gap kinds
REVIEW = []                     # (element, value, source, why)
ROADBLOCKS = []


def slug(s):
    return re.sub(r"[^a-z0-9]+", "_", s.lower()).strip("_")


# ---------------------------------------------------------------- rs2 index
PLAYER = re.compile(r"^(?:(?:op|ap)(?:npc|loc|obj|held|player)\w*|if_button\w*|inv_button\w*|mapzone|mapzoneexit|area|areaexit|if_close)$")


class H:
    __slots__ = ("trig", "subj", "rel", "line", "end", "lines")

    def __init__(self, trig, subj, rel, line, end, lines):
        self.trig, self.subj, self.rel, self.line, self.end, self.lines = trig, subj, rel, line, end, lines

    @property
    def impl(self):
        return f"{self.rel}:{self.line}"


def build_index():
    out = []
    for p in sorted(SCRIPTS.rglob("*.rs2")):
        if "/_unpack/" in str(p):
            continue
        rel = str(p.relative_to(ROOT))
        lines = p.read_text(errors="replace").splitlines()
        heads = [(n, S.HEADER.match(l)) for n, l in enumerate(lines, 1) if l.startswith("[")]
        heads = [(n, m) for n, m in heads if m]
        allh = [n for n, l in enumerate(lines, 1) if l.startswith("[")]
        for n, m in heads:
            if not PLAYER.match(m.group(1)):
                continue
            nxt = next((x for x in allh if x > n), len(lines) + 1)
            out.append(H(m.group(1), m.group(2), rel, n, nxt - 1, lines))
    return out


HIDX = build_index()
BY_KEY = {(h.trig, h.subj): h for h in HIDX}
ALL_RS2_HEADS = S.handlers()  # every trigger, used for the "other code" tally
KNOWN_DEFAULT = {"opnpc2", "opheld5", "opheld2", "opobj3"}   # the only [trigger,_] handlers that exist

MSG = re.compile(r'(?:\bmes\(|~[a-z_0-9]*(?:box|chat\w*)\()\s*(?:[a-z_0-9]+\s*,\s*)*"([^"]*)"')
EFFECT = re.compile(r"\b(p_telejump|p_teleport|inv_add|inv_del|~give\w*|stat_add|if_openmain\w*|if_openmodal\w*|if_opensidemodal\w*|queue|settimer|softtimer|~[a-z_0-9]*(?:enter|exit|start|join|leave|reward|buy)[a-z_0-9]*)\b")


def indent(l):
    return len(l) - len(l.lstrip())


def branches(h, cap=25):
    """[(line, cond, kind, text)] for the message/dialogue/effect lines of the handler body."""
    out, seen = [], set()
    for n in range(h.line + 1, h.end + 1):
        l = h.lines[n - 1]
        s = l.strip()
        if not s or s.startswith("//"):
            continue
        m = MSG.search(s)
        kind, text = ("msg", m.group(1)) if m else (None, None)
        if not m:
            e = EFFECT.search(s)
            if not e:
                continue
            kind, text = "effect", s[:100]
        conds, ind = [], indent(l)
        for k in range(n - 1, h.line, -1):
            pl = h.lines[k - 1]
            ps = pl.strip()
            if ps and indent(pl) < ind and ps.endswith("{"):
                conds.append(re.sub(r"^\}\s*", "", ps).rstrip("{").strip())
                ind = indent(pl)
                if ind == 0:
                    break
        cond = " && ".join(reversed(conds[:2])) or "(always)"
        key = (cond, text)
        if key in seen:
            continue
        seen.add(key)
        out.append((n, cond, kind, text))
    msgs = [b for b in out if b[2] == "msg"]
    effs = [b for b in out if b[2] != "msg"]
    return (msgs + effs)[:cap]


# ---------------------------------------------------------------- cache helpers
def ent_match(key, prefixes):
    ex = [p[1:] for p in prefixes if p.startswith("!")]
    if any(key == p or key.startswith(p + "_") for p in ex):
        return False
    return any(key == p or key.startswith(p + "_") for p in prefixes if not p.startswith("!"))


def find_impl(trig, key, cat):
    """(impl, via) the handler our scripts run for [trig,key]; via says if it is a fallback."""
    h = BY_KEY.get((trig, key))
    if h:
        return h.impl, None, h
    if cat and (trig, f"_{cat}") in BY_KEY:
        h = BY_KEY[(trig, f"_{cat}")]
        return h.impl, f"category default [{trig},_{cat}]", h
    if trig in KNOWN_DEFAULT:
        got = S.handlers().exact(trig, "_")
        if got:
            return got, f"default [{trig},_]", None
    return None, None, None


TRIG = {"npc": "opnpc", "loc": "oploc", "obj": "opheld"}


# ---------------------------------------------------------------- sources
def cite_cache(w, kind, key):
    return w.source(f"cache-{kind}-{key}", "cache", ref=f"{kind}:{key}")


def wiki_src(w, sid, page):
    t, rev, date, _ = page
    return w.source(sid, "wiki", ref=f"{t}, revid {rev}", date=date,
                    url=f"{G.WIKI_URL}{rev}")


# ---------------------------------------------------------------- Wayback kbase
CDX = []
_cdx = CACHE_DIR / "kbase-cdx-2011.json"
if _cdx.exists():
    CDX = json.loads(_cdx.read_text())[1:]


def kbase(slug_):
    """(timestamp, url, text) of the newest 200 capture <= cutoff of /kbase/guid/<slug>, or None."""
    caps = [c for c in CDX if c[1].rstrip("/").endswith(f"/kbase/guid/{slug_}") and c[2] == "200" and c[0][:8] <= "20110523"]
    if not caps:
        return None
    ts, orig, _ = max(caps)
    f = CACHE_DIR / f"kbase-guid-{slug_}.json"
    if f.exists():
        return tuple(json.loads(f.read_text()))
    if NO_NET:
        return None
    url = f"https://web.archive.org/web/{ts}id_/{orig}"
    raw = None
    for attempt in range(3):
        try:
            raw = urllib.request.urlopen(urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=60).read().decode("utf8", "replace")
            break
        except Exception as e:  # noqa: BLE001
            time.sleep(3 * (attempt + 1))
            err = e
    time.sleep(1.0)
    if raw is None:
        ROADBLOCKS.append(f"kbase {slug_}: {err}")
        return None
    t = re.sub(r"<script.*?</script>|<style.*?</style>", "", raw, flags=re.S)
    t = html.unescape(re.sub(r"\s+", " ", re.sub(r"<[^>]+>", " ", t)))
    i = t.find("Location: Home >")
    t = t[i:] if i >= 0 else t
    for stop in ("Development Team", "Back to top", "Terms and Conditions", "Legal"):
        j = t.rfind(stop)
        if j > 400:
            t = t[:j]
            break
    f.write_text(json.dumps([ts, orig, t]))
    return ts, orig, t


def kbase_facts(w, slug_, key, members_hint=None):
    kb = kbase(slug_) if slug_ else None
    if not kb:
        return None
    ts, orig, text = kb
    sid = w.source(f"wayback-{key}", "wayback", ref=f"{orig}, capture {ts}", date=f"{ts[:4]}-{ts[4:6]}-{ts[6:8]}",
                   url=f"https://web.archive.org/web/{ts}/{orig}")
    crumb = re.match(r"Location: Home > Game Guide > ([^>]*) > (.*?) (?=[A-Z])", text)
    body = text
    m = re.search(r"(only accessible to RuneScape Members|free to play|Free to play)", body)
    mm = re.search(r"[^.]*only accessible to RuneScape Members[^.]*\.?", body)
    if mm and re.search(r"\bsome\b[^.]*rewards?|rewards?[^.]*\bsome\b", mm.group(0), re.I):
        w.fact("kbase-members", "requirements", "Available to all players; some rewards are members-only (Knowledge Base guide: '" + re.sub(r"^.*(?:Development Team|\|[^|]*?[a-z] )\s*", "", mm.group(0)).strip().replace(" .", ".") + "')", [sid], "single",
               needs="A second dated source (wiki mirror 'Activities' table, recording on a free world).")
    elif mm:
        w.fact("kbase-members", "requirements", "Members only (the Knowledge Base guide says the activity is only accessible to RuneScape Members).", [sid], "single",
               needs="A second dated source (wiki mirror 'Activities' table, recording on a free world).")
    sm = re.search(r"this is a '([A-Za-z ]+)' activity\. ([^.]*\.)", body)
    if sm:
        w.fact("kbase-safety", "rules" if False else "other", f"Knowledge Base classes it '{sm.group(1)}': {sm.group(2)}", [sid], "single",
               needs="A second dated source.")
    # headings from the guide's own index line "A | B | C"
    im = re.search(r"((?:[A-Z][\w'’,&\- ]{2,40} \| )+[A-Z][\w'’,&\- ]{2,40}) ", body)
    heads = [x.strip() for x in im.group(1).split("|")] if im else []
    pos = im.end() if im else 0
    spans = []
    for hd in heads:
        k = body.find(" " + hd + " ", pos)
        if k < 0:
            continue
        spans.append((hd, k + len(hd) + 2))
        pos = k + len(hd)
    for n, (hd, st) in enumerate(spans):
        end = spans[n + 1][1] - len(spans[n + 1][0]) - 2 if n + 1 < len(spans) else len(body)
        txt = body[st:end].strip()
        if len(txt) < 20:
            continue
        sec = {"requirements": "requirements", "rewards": "rewards", "location": "areas", "reward": "rewards"}.get(hd.lower().split()[0], "other")
        inner = re.split(r"\s(?=(?:Recommended [Ii]tems|Recommended [Ss]kills|Items [Nn]eeded|Useful [Ii]tems)\b)", txt)
        subs = [re.match(r"(Recommended [Ii]tems|Recommended [Ss]kills|Items [Nn]eeded|Useful [Ii]tems)", p).group(1) for p in inner[1:]]
        # The index line lists only top-level headings; the text up to the next one can hold
        # sub-headings the index leaves out, so say where the quoted text starts and stops.
        after = f"the heading '{spans[n + 1][0]}'" if n + 1 < len(spans) else "the end of the guide"
        stops = [f"the heading '{s}'" for s in subs] + [after]
        w.fact(f"kbase-{slug(hd)[:40]}", sec, f"Knowledge Base guide, text from the heading '{hd}' up to {stops[0]}: {inner[0].strip()}", [sid], "single",
               needs="A second dated source (wiki mirror page, RuneHQ, recording).")
        for i, (sub, part) in enumerate(zip(subs, inner[1:])):
            w.fact(f"kbase-{slug(hd)[:24]}-{slug(sub)[:16]}", sec, f"Knowledge Base guide, text from the heading '{sub}' (under '{hd}') up to {stops[i + 1]}: {part[len(sub):].strip()}", [sid], "single",
                   needs="A second dated source (wiki mirror page, RuneHQ, recording).")
    if not spans:
        w.fact("kbase-text", "other", f"Knowledge Base guide text: {body[:1300]}", [sid], "single", needs="A second dated source.")
    return sid


# ---------------------------------------------------------------- wiki facts
SEC_MAP = [("requirement", "requirements"), ("reward", "rewards"), ("location", "areas"), ("where", "areas"),
           ("getting there", "areas"), ("entering", "areas"), ("history", "other"), ("participation", "other"),
           ("restriction", "other"), ("winning", "rewards"), ("world", "world"), ("rules", "other"),
           ("gameplay", "other"), ("how to play", "other"), ("strateg", "other"), ("scoring", "other"),
           ("points", "rewards"), ("experience", "xp"), ("experience", "xp"), ("shop", "stock"), ("store", "stock"),
           ("spawn", "spawns"), ("notes", "edge_cases"), ("trivia", "other"), ("dialogue", "dialogue")]


def clip(s, n=1200):
    return s if len(s) <= n else s[:n].rsplit(" ", 1)[0] + " ..."


def wiki_facts(w, titles, key, take_sections=True):
    """Adds wiki facts for the first title with a page; returns the page or None."""
    page = None
    for t in ([titles] if isinstance(titles, str) else titles):
        try:
            page = G.wiki_page(t)
        except Exception as e:  # noqa: BLE001
            ROADBLOCKS.append(f"wiki {t}: {e}")
            page = None
        if page:
            break
    if not page:
        w.fact("wiki-missing", "other", f"No 2011 wiki page found for {titles if isinstance(titles, str) else titles[0]} on or before {S.CUTOFF}.", [], "unknown",
               needs="A 2011 source (Wayback Knowledge Base guide, RuneHQ, a dated recording).")
        return None
    sid = wiki_src(w, f"wiki-{key}", page)
    text = page[3]
    body = re.split(r"^==", text, maxsplit=1, flags=re.M)[0]
    body = G.drop_files(body)
    for name in sorted(set(re.findall(r"\{\{\s*((?:Infobox|Cite)[^|}\n]*)", body, re.I)), key=len, reverse=True):
        body = G.drop_template(body, name.strip())  # "Infobox Event", "Infobox kingdom", ...
    body = re.sub(r"(?ms)^\{\|.*?^\|\}", "", body)  # wiki tables (danger banners)
    body = re.sub(r"(?m)^\s*\|\s*[\w ]+=.*$", "", body)  # stray infobox rows
    body = re.sub(r"(?m)^:.*$", "", body)  # hatnotes (":For the music track, see ...")
    intro = G.strip_wiki(re.sub(r"^\s*\{\{[^\n]*\}\}\s*$", "", body, flags=re.M))
    if intro:
        w.fact("wiki-intro", "identity", clip(intro, 6000), [sid], "single", needs="A second dated source (Knowledge Base guide on Wayback, RuneHQ, or a recording).")
    for lv, title, sbody in G.sections(text):
        low = title.lower()
        sec = next((s for k, s in SEC_MAP if k in low), None)
        if not sec or not take_sections:
            continue
        def flat(b):
            items = G.bullets(b)
            return "; ".join(items) if len(items) >= 2 else G.strip_wiki(b)
        opt = ""
        if sec == "requirements":
            # "Not needed, but ..." is often a plain line between bullet lists; split the raw text so it is not lost
            parts = re.split(r"(?m)^(?=(?:Not needed|Optional|Recommended)\b)", sbody, maxsplit=1)
            if len(parts) == 2:
                head = parts[1].split("\n", 1)
                opt = (G.strip_wiki(head[0]).strip(" :") + ": " + flat(head[1] if len(head) > 1 else "")).strip(" :;")
                sbody = parts[0]
        txt = flat(sbody)
        if sec == "requirements" and not opt:
            parts = re.split(r"(?:^|;\s*|\n)(?=(?:Not needed|Optional|Recommended)\b)", txt, maxsplit=1)
            if len(parts) == 2:
                txt, opt = parts[0].strip(" ;"), parts[1].strip(" ;")
        if len(txt) < 15 or low in ("references", "see also", "external links", "gallery"):
            continue
        items = G.bullets(sbody)
        if len(items) > 8 and ("trivia" in low or "notes" in low):
            # long trivia/notes lists: one fact per bullet, so each is checked on its own
            for i, it in enumerate(items, 1):
                w.fact(f"wiki-{slug(title)[:30]}-{i:02d}", sec, f"Wiki section '{title}', bullet {i}: {clip(it, 3000)}", [sid], "single",
                       needs="A second dated source (Knowledge Base guide on Wayback, RuneHQ, or a recording).")
        else:
            w.fact(f"wiki-{slug(title)[:36]}", sec, f"Wiki section '{title}': {clip(txt, 6000)}", [sid], "single",
                   needs="A second dated source (Knowledge Base guide on Wayback, RuneHQ, or a recording).")
        if opt:
            w.fact(f"wiki-{slug(title)[:27]}-optional", sec, f"Wiki section '{title}', not required: {clip(opt, 6000)}", [sid], "single",
                   needs="A second dated source (Knowledge Base guide on Wayback, RuneHQ, or a recording).")
    return page


# ---------------------------------------------------------------- per-entity output
def add_entities(w, kinds, prefixes, tally, cat_for_found=None, extra_keys=()):
    """Cache facts + one interaction per op for every npc/loc/obj matching the prefixes."""
    emitted = set()
    names = []
    for kind in kinds:
        for key, b in S.cache(kind).items():
            if not (ent_match(key, prefixes) or key in extra_keys):
                continue
            src = cite_cache(w, kind, key)
            nm = b.get("name") or b.get("desc") or key
            ops = b.ops("iop") if kind == "obj" else b.ops()
            gops = b.ops("op") if kind == "obj" else {}
            optxt = "; ".join(f"op{n} {t}" for n, t in sorted(ops.items()))
            if gops:
                optxt += ("; " if optxt else "") + "; ".join(f"ground op{n} {t}" for n, t in sorted(gops.items()))
            w.fact(f"{kind}-{key}", "npcs" if kind == "npc" else "locs" if kind == "loc" else "items",
                   f"{kind}:{key} is '{nm}'" + (f"; ops: {optxt}." if optxt else "; no ops in the cache."), [src], "settled")
            tally[kind] += 1
            cat = b.get("category")
            for held, table, base in ((False, ops, TRIG[kind]),) + (((True, gops, "opobj"),) if kind == "obj" else ()):
                for n, txt in sorted(table.items()):
                    trig = f"{base}{n}"
                    impl, via, h = find_impl(trig, key, cat)
                    kw = {}
                    if impl:
                        kw["impl"] = impl
                        if via:
                            kw["note"] = f"Falls back to the {via}."
                        if h and (h.rel, h.line) not in emitted:
                            emitted.add((h.rel, h.line))
                            bl = branches(h)
                            add_branches(w, h, key, kind, txt, bl, emitted)
                    else:
                        kw["impl_gap"] = f"no [{trig},{key}] handler, no [{trig},_{cat}] category default" + (f" and no [{trig},_] default" if trig not in KNOWN_DEFAULT else "")
                        STATS[f"no [{base}N,{kind}] handler for a cache op"] += 1
                    w.interaction(f"{kind}-{key}-{trig}", f"{kind}:{key}", f"{trig} {txt}" + (" (ground)" if held else ""),
                                  "unknown", [], "unknown", needs=f"What 2011 did on {txt} of '{nm}' (wiki page, Knowledge Base, recording).", **kw)
            names.append(key)
    return names


def element_of(h):
    t = h.trig
    if "npc" in t:
        return "npc:" + h.subj
    if "loc" in t:
        return "loc:" + h.subj
    if "obj" in t or "held" in t:
        return "obj:" + h.subj
    if t.startswith(("if_", "inv_")):
        return "if:" + h.subj
    if "player" in t:
        return "player:" + h.subj
    return "area:" + h.subj


def add_branches(w, h, key, kind, optext, bl, emitted):
    for n, cond, k, text in bl:
        if k == "msg":
            note = f"mes/dialogue: {text}"
        else:
            note = f"effect: {text}"
        w.interaction(f"{h.trig}-{slug(h.subj)[:30]}-{n}", element_of(h), f"{h.trig} {h.subj} when {cond}"[:230],
                      "unknown", [], "unknown", impl=f"{h.rel}:{n}", note=note[:400],
                      needs="What 2011 did in this branch (wiki page, Knowledge Base, recording).")


def add_handlers(w, prefixes, dirs, emitted, extra_subj=(), files_re=None):
    """Handlers whose subject is an activity entity or that sit in the activity's folders."""
    n = 0
    for h in HIDX:
        if (h.rel, h.line) in emitted:
            continue
        subj0 = h.subj.split(":")[0]
        hit = ent_match(subj0, prefixes) or h.subj in extra_subj or any(f"/{d}/" in h.rel for d in dirs) or (files_re and re.search(files_re, h.rel))
        if not hit:
            continue
        emitted.add((h.rel, h.line))
        n += 1
        bl = branches(h)
        w.interaction(f"{h.trig}-{slug(h.subj)[:30]}", element_of(h), f"{h.trig} {h.subj}",
                      "unknown", [], "unknown", impl=h.impl,
                      note=f"Handler body is {h.end - h.line} lines; {len(bl)} branch entries follow." if bl else f"Handler body is {h.end - h.line} lines.",
                      needs="What 2011 did here (wiki page, Knowledge Base, recording).")
        add_branches(w, h, h.subj, "", "", bl, emitted)
    return n


def code_tally(w, prefixes, dirs, src_ids=()):
    """One fact: the non-player-facing scripts (procs, labels, queues, timers) in the folders."""
    c = collections.Counter()
    files = set()
    for d in dirs:
        base = SCRIPTS / d
        if not base.exists():
            continue
        for p in sorted(base.rglob("*.rs2")):
            files.add(str(p.relative_to(ROOT)))
            for l in p.read_text(errors="replace").splitlines():
                m = S.HEADER.match(l)
                if m:
                    c[m.group(1)] += 1
        cs = len(list(base.rglob("*.cs2")))
        if cs:
            c["clientscript files (.cs2)"] += cs
    if not c:
        w.fact("code-none", "other", f"IMPL GAP: no rs2 scripts for this activity under {', '.join(dirs) or 'any folder'}; every entry above with impl_gap is a build task.", [], "unknown",
               needs="Nothing to find: build the scripts from the 2011 spec.", impl="IMPL GAP")
        STATS["activity has no rs2 scripts at all"] += 1
        return
    w.fact("code-tally", "other", "Scripts in " + ", ".join(dirs) + ": " + ", ".join(f"{v} {k}" for k, v in sorted(c.items())) + f" across {len(files)} rs2 files.", [], "unknown",
           needs="Not a 2011 claim: a count of our scripts, kept for the build waves.", impl=sorted(files)[0] if files else "")


def cache_misc(w, prefixes, kinds=("varp", "varbit", "varpbit", "inv", "enum", "struct", "dbtable", "seq", "spotanim")):
    """One fact per cache file listing matching keys (cache, settled, capped sources)."""
    for kind in kinds:
        try:
            ks = [k for k in S.cache(kind) if ent_match(k, prefixes)]
        except FileNotFoundError:
            continue
        if not ks:
            continue
        srcs = [cite_cache(w, kind, k) for k in ks[:6]]
        more = f" (+{len(ks) - 6} more, listed in all.{kind})" if len(ks) > 6 else ""
        w.fact(f"cache-{kind}", "varps" if kind.startswith("var") else "other",
               f"{len(ks)} {kind} entries match: {', '.join(ks[:6])}{more}.", srcs, "settled")


# ---------------------------------------------------------------- the activities page
def parse_activities():
    pg = G.wiki_page("Activities")
    text = pg[3]
    rows, section, next_section = [], "", None
    for chunk in re.split(r"^\|-\s*$|^(?===[^=])", text, flags=re.M):
        if next_section:  # the note follows the last row of the table above it, in the same chunk
            section, next_section = next_section, None
        m = re.match(r"==\s*([^=]+?)\s*==", chunk)
        if m:
            section = m.group(1)
        if "not recognised as official" in chunk:
            next_section = "Unofficial (not recognised as official activities by Jagex)"
        cells = [c.strip() for c in re.split(r"\n\|", "\n" + chunk) if c.strip()]
        cells = [c for c in cells if not c.startswith(("!", "{|", "|}", "==", ":{|"))]
        cells = [c for c in cells if not re.match(r"^\[\[(File|Image):[^\]]*\]\]$", c)]
        cells = [c for c in cells if not c.startswith("}")]
        if len(cells) < 3 or "wikitable" in chunk[:40]:
            continue
        name_cell = cells[0]
        if "[[" not in name_cell:
            continue
        links = re.findall(r"\[\[([^\]|]+)(?:\|([^\]]*))?\]\]", name_cell)
        target, disp = links[0]
        display = G.strip_wiki(name_cell)
        display = re.sub(r"\s*\(m\).*$", "", display).strip()
        members = "(m)" in name_cell
        cls = G.strip_wiki(cells[1])
        desc = G.strip_wiki(cells[-1])
        skills = G.strip_wiki(cells[2]) if len(cells) == 4 and section in ("Skill", "Combat skilling") else ""
        rows.append(dict(target=target, display=display, members=members, cls=cls, desc=desc, skills=skills, section=section))
    return pg, rows


# slug : (kbase guide, cache prefixes, script folders, files regex)
ACT = {
    "Barbarian Assault": ("barbarian_assault", ["barbassault"], ["barbassault"]),
    "Barrows": ("barrows", ["barrows"], ["barrows"]),
    "Burgh de Rott Ramble": ("temple_trekking_burgh_de_rott_ramble", ["ramble"], []),
    "Temple Trekking": ("temple_trekking_burgh_de_rott_ramble", ["ttrek", "ttrek2", "templetrek"], []),
    "Castle Wars": ("castle_wars", ["castlewars", "cws"], ["castlewars", "cws"]),
    "Clan Wars": ("clan_wars", ["clanwars"], ["clanwars"]),
    "Conquest": ("conquest", ["conq"], ["conq"]),
    "Duel Arena": (None, ["duel", "duel2"], ["duel", "duel2", "minigames/game_duelarena"]),
    "Fist of Guthix": ("fist_of_guthix", ["fistofguthix", "fog"], []),
    "Mage Arena": (None, ["magearena"], ["areas/area_mage_arena"]),
    "Mobilising Armies": ("mobilising_armies", ["mob"], ["mob"]),
    "Pest Control": ("pest_control", ["pest"], ["pest"]),
    "Soul Wars": ("soul_wars", ["soul", "snp_leave_soulwars_portal"], []),
    "TzHaar Fight Cave": ("tzhaar_fight_cave", ["tzhaar_fightcave"], []),
    "TzHaar Fight Pit": ("tzhaar_fight_pit", ["tzhaar_fightpit"], []),
    "All Fired Up": (None, ["firedup"], []),
    "Blast Furnace": ("blast_furnace", ["blast"], ["blast"]),
    "Brimhaven Agility Arena": ("brimhaven_agility_arena", ["agilityarena"], ["agilityarena"]),
    "Fishing Trawler": ("the_fishing_trawler", ["trawler"], ["minigames/game_trawler"]),
    "Gnome Ball": (None, ["gnomeballer"], ["minigames/game_gnomeball"]),
    "Gnome Restaurant": ("gnome_restaurant", ["aluft_gnome_restaurant"], []),
    "Great Orb Project": ("the_great_orb_project", ["pog"], []),
    "Impetuous Impulses": ("impetuous_impulses", ["ii"], []),
    "Mage Training Arena": ("mage_training_arena", ["magictraining", "mta"], []),
    "Pyramid Plunder": ("pyramid_plunder", ["pyramidplunder"], []),
    "Ranging activity": (None, ["ranging"], []),
    "Rogues' Den": ("rogues_den", ["roguesden"], []),
    "Sorceress's Garden": (None, ["garden"], []),
    "Trouble Brewing": ("trouble_brewing", ["brew"], []),
    "Vinesweeper": ("vinesweeper", ["vinesweeper"], []),
    "Shades of Mort'ton": ("shades_of_mort_ton", ["mort"], ["minigames/game_mortton"]),
    "Stealing Creation": ("stealing_creation", ["sc"], []),
    "Tai Bwo Wannai Cleanup": ("tai_bwo_wannai_cleanup", ["tbwcu"], []),
    "Burthorpe Games Room": ("games_room", ["boardgames"], ["boardgames", "minigames/game_gamesroom"]),
    "Rat Pits": (None, ["pitrat", "ratpits"], []),
    "Rogue Trader": (None, ["roguetrader"], []),
    "Lava Flow Mine": (None, ["lfm"], []),
    "Livid Farm": (None, ["lunarfm"], []),
}


def new_writer(fid, name, cat, members):
    return S.SpecWriter(fid, name, cat, members, GEN)


def write(w, name):
    ok = w.write(OUT / f"{name}.toml")
    if not ok:
        print(f"  kept hand-written {name}.toml", file=sys.stderr)


def gen_activity(row, apage):
    name = row["display"]
    key = slug(name)
    kbslug, prefixes, dirs = ACT.get(name, (None, [], []))
    w = new_writer(f"activity-{key}", name, "minigame" if row["section"] != "Miscellaneous" and row["section"] != "Skill" else "activity", row["members"])
    w.feature["wiki_title"] = row["target"]
    asid = wiki_src(w, "wiki-activities-list", apage)
    w.fact("list-members", "requirements", "Members only." if row["members"] else "Free-to-play: marked without '(m)' on the Activities list.", [asid], "single",
           needs="A second dated source (Knowledge Base guide, wiki page of the activity, recording on a free world).")
    w.fact("list-class", "identity", f"In the '{row['section']}' section, activity classification '{row['cls']}'.", [asid], "single", needs="A second dated source.")
    w.fact("list-desc", "identity", row["desc"], [asid], "single", needs="A second dated source.")
    if row["skills"]:
        w.fact("list-skills", "xp", f"Skills used (Activities list): {row['skills']}", [asid], "single", needs="A second dated source.")
    wiki_facts(w, [row["target"], name], key)
    kbase_facts(w, kbslug, key)
    if name == "Clan Wars":
        loc = next((f for f in w.facts if f["id"] == "kbase-location"), None)
        wl = next((f for f in w.facts if f["id"].startswith("wiki-location")), None)
        if loc and wl:
            w.facts.remove(loc)
            w.fact("location-2011", "areas", "Where Clan Wars was on 2011-05-23.", [], "conflict",
                   alternatives=[dict(claim="In the eastern Wilderness, north-east of the Chaos Temple (Knowledge Base guide, Wayback capture before the move).", sources=loc["sources"]),
                                 dict(claim="In the Gamer's Grotto, north of Falador, since the 1 February 2011 update (wiki Clan Wars).", sources=wl["sources"])],
                   note="The Knowledge Base capture predates 1 February 2011; the wiki revision is from May 2011.")
    tally = collections.Counter()
    emitted = set()
    add_entities(w, ("npc", "loc", "obj"), prefixes, tally, extra_keys=())
    # entities' handlers were emitted inside add_entities; the rest of the folder follows
    n = add_handlers(w, prefixes, dirs, emitted)
    if prefixes:
        cache_misc(w, prefixes)
    if not any(tally.values()) and not n:
        w.fact("cache-none", "other", f"No cache npc, loc or obj key matched the prefixes {prefixes or '[]'}; the activity's entities are not identifiable by name in the 647 cache.", [], "unknown",
               needs="Find the activity's keys in the cache (all.npc/all.loc names) or confirm it is not in 647.")
        w.interaction("enter", "activity:" + key, "enter the activity", "unknown", [], "unknown", impl_gap="no cache entities or scripts found for this activity",
                      needs="How 2011 players entered it (wiki page, Knowledge Base, recording).")
        STATS["activity with no cache entities or scripts"] += 1
    if prefixes or dirs:
        code_tally(w, prefixes, dirs or [])
    else:
        w.fact("code-none", "other", "IMPL GAP: no scripts or cache keys are known for this activity.", [], "unknown",
               needs="Nothing to find: build from the 2011 spec.", impl="IMPL GAP")
    write(w, key)
    return key


# ---------------------------------------------------------------- random events
EVENTS = [
    ("Certer", ["Certer"], r"certer|macro_miles|macro_giles|macro_niles|^(miles|giles|niles)\b"),
    ("Jekyll and Hyde", ["Jekyll and Hyde"], r"macro_jekyll|macro_hyde"), ("Drill Demon", ["Drill Demon"], r"drilldemon"),
    ("Freaky Forester", ["Freaky Forester"], r"freaky|macro_forester"), ("Kiss the Frog", ["Kiss the Frog"], r"^frog_|macro_frog|macro_prince"),
    ("Maze", ["Maze"], r"macro_maze"), ("Mime", ["Mime", "Mime (random event)"], r"macro_mime|macro_theatre|macro_spotlight"),
    ("Cap'n Arnav's Chest", ["Cap'n Arnav's Chest"], r"macro_combilock|combilock"), ("Quiz Master", ["Quiz Master"], r"macro_quiz|macro_magneson"),
    ("Sandwich Lady", ["Sandwich Lady"], r"macro_sandwich|ame_update_sandwich"), ("Evil Bob", ["Evil Bob"], r"macro_evil|evil_bob|evilbob"),
    ("Surprise Exam", ["Surprise Exam"], r"surprise|mordaut"), ("Bee keeper", ["Bee keeper", "Beekeeper"], r"macro_bee"),
    ("Evil Twin", ["Evil Twin"], r"evil_twin|grab_evil"), ("Pinball", ["Pinball"], r"pinball"),
    ("Gravedigger", ["Gravedigger"], r"macro_digger"), ("Pillory", ["Pillory"], r"pillory"), ("Prison Pete", ["Prison Pete"], r"prison_pete|ame_update_prison"),
    ("Lost and Found", ["Lost and Found"], r"lost_and_found|macro_lostandfound"),
    ("Dr. Ford", ["Dr. Ford", "Dr Ford"], r"macro_ford"), ("Tangle Vine", ["Tangle Vine"], r"tanglevine"), ("Candlelight", ["Candlelight"], r"candlelight"),
    ("Axe Handle and Axe Head", ["Axe Handle and Axe Head", "Axe handle and axe head"], r"hatchethandle|macro_broken"),
    ("Exploding Rock", ["Exploding Rock"], r"exploding"), ("Poison Gas", ["Poison Gas"], r"poisongas"), ("Ent", ["Ent"], r"macro_ent\b"),
    ("Mysterious Old Man and Strange Box", ["Mysterious Old Man", "Strange Box"], r"macro_mage|macro_maze_follower|macro_cube"),
    ("Big fish", ["Big fish"], r"bigfish"), ("Watchman", ["Watchman"], r"watchman"), ("Zombie", ["Zombie (random event)", "Zombie"], r"macro_zombie"),
    ("Whirlpool", ["Whirlpool"], r"whirlpool"),
    ("Evil Chicken", ["Evil Chicken"], r"evil_chicken|macro_chicken"), ("Shade", ["Shade (random event)", "Shade"], r"macro_shadeguardian"),
    ("Rock Golem", ["Rock Golem"], r"macro_golemguardian"), ("River Troll", ["River Troll"], r"macro_rivertroll"),
    ("Tree spirit", ["Tree spirit"], r"macro_treespirit|macro_forestertree"), ("Drunken Dwarf", ["Drunken Dwarf"], r"macro_dwarf"),
    ("Swarm", ["Swarm"], r"macro_swarm"), ("Strange Plant", ["Strange Plant"], r"macro_triffid"), ("Rick Turpentine", ["Rick Turpentine"], r"turpentine"),
    ("Security Guard", ["Security Guard"], r"securityguard"), ("Genie", ["Genie"], r"macro_geni"), ("Lost Pirate", ["Lost Pirate"], r"lostpirate"),
]


EXTRA = [
    # (key, name, category, wiki titles, kbase slug, prefixes, folders, files regex, extra loc/npc keys, members)
    ("evil_tree", "Evil Tree", "activity", ["Evil Tree"], None, ["eviltree"], [], None, [], True),
    ("shooting_star", "Shooting Star", "activity", ["Shooting Star"], None, ["shootingstar", "shooting_star", "star"], [], None, [], True),
    ("familiarisation", "Familiarisation", "activity", ["Familiarisation"], None, ["familiarisation"], [], None, [], True),
    ("penguin_hide_and_seek", "Penguin Hide and Seek", "activity", ["Penguin Hide and Seek"], None, ["penguin", "macaroni_penguin", "lore_penguin_keeper"], ["peng"], None, [], True),
    ("tears_of_guthix", "Tears of Guthix", "minigame", ["Tears of Guthix"], None, ["tog"], ["tog"], None, [], True),
    ("fishing_contest", "Fishing Contest", "activity", ["Fishing Contest"], None, ["fishcomp", "fishing_contest"], ["fishcomp"], None, [], True),
    ("puro_puro", "Puro-Puro", "minigame", ["Puro-Puro"], None, ["puro", "puropuro"], [], None, [], True),
    ("champions_challenge", "Champions' Challenge", "minigame", ["Champions' Challenge"], None, ["champions_challenge", "champions"], ["champions"], None, [], True),
    ("warriors_guild", "Warriors' Guild", "minigame", ["Warriors' Guild"], None, ["warguild", "cyclops"], ["warguild"], None, [], True),
    ("bounty_hunter", "Bounty Hunter", "minigame", ["Bounty Hunter (historical)", "Bounty hunter"], None, ["bounty", "bounty_crater"], [], None, [], True),
    ("treasure_trails", "Treasure Trails (scrolls, caskets, Uri, puzzles)", "activity", ["Treasure Trails", "Clue scroll"], None, ["trail", "uri", "casket", "!trail_clue"], ["minigames/game_trail", "trail"], None, [], True),
    ("treasure_trails_easy_clues", "Treasure Trails: easy clue scrolls", "activity", ["Treasure Trails"], None, ["trail_clue_easy"], [], None, [], True),
    ("treasure_trails_medium_clues", "Treasure Trails: medium clue scrolls", "activity", ["Treasure Trails"], None, ["trail_clue_medium"], [], None, [], True),
    ("treasure_trails_hard_clues", "Treasure Trails: hard clue scrolls", "activity", ["Treasure Trails"], None, ["trail_clue_hard"], [], None, [], True),
    ("treasure_trails_elite_clues", "Treasure Trails: elite clue scrolls", "activity", ["Treasure Trails"], None, ["trail_clue_elite"], [], None, [], True),
    ("gnome_agility_course", "Gnome Agility Course", "activity", ["Gnome Agility Course"], None, [], [], r"skill_agility/scripts/gnome_course", ["gnome_log_balance1", "obstical_net2", "climbing_branch_low", "balancing_rope", "climbing_tree", "climbing_tree2", "obstical_net3", "hla_pipe_right", "hla_pipe_left"], False),
    ("barbarian_agility_course", "Barbarian Outpost Agility Course", "activity", ["Barbarian Outpost Agility Course", "Barbarian Agility Course"], None, [], [], r"skill_agility/scripts/barbarian_course", ["agile_barb_ropeswing", "hla_log_balance4", "agility_obstical_net_barbarian", "balancing_ledge1", "castlecrumbly1", "agility_obstical_pipe_barbarian"], True),
    ("wilderness_agility_course", "Wilderness Agility Course", "activity", ["Wilderness Agility Course"], None, ["wilderness_stepping_stone", "wilderness_log_balance1", "wilderness_rocks"], [], r"skill_agility/scripts/wilderness_course", ["door_2309", "gate_2307", "gate_2308", "obstical_pipe2", "obstical_ropeswing2", "wilderness_stepping_stone", "wilderness_log_balance1", "wilderness_rocks"], True),
    ("ape_atoll_agility_course", "Ape Atoll Agility Course", "activity", ["Ape Atoll Agility Course"], None, ["ape_atoll_agility", "apeatoll_agility"], [], None, [], True),
    ("werewolf_agility_course", "Werewolf Agility Course", "activity", ["Werewolf Agility Course"], None, ["werewolf_slide_rope", "werewolf_agility"], [], None, ["werewolf_slide_rope"], True),
    ("agility_pyramid", "Agility Pyramid", "activity", ["Agility Pyramid"], None, ["agility_pyramid"], [], None, [], True),
    ("games_necklace_teleports", "Games necklace (minigame teleports)", "activity", ["Games necklace"], None, ["necklace_of_minigames"], [], r"necklace_of_minigames", [], True),
    ("distractions_and_diversions", "Distractions and Diversions (system)", "activity", ["Distractions and Diversions"], None, ["tog_minigame", "aluft_minigame", "artisan_chance_of_dnd"], [], None, [], True),
]


def gen_extra(cfg):
    key, name, cat, titles, kb, prefixes, dirs, files_re, extra, members = cfg
    w = new_writer(f"activity-{key}", name, cat, members)
    w.feature["wiki_title"] = titles[0]
    wiki_facts(w, titles, key)
    if key == "bounty_hunter":
        for t in ("Bounty worlds (historical)", "Bounty Hunter (historical)"):
            pg = G.wiki_page(t)
            if pg:
                sid = wiki_src(w, "wiki-" + slug(t), pg)
                w.fact("status-" + slug(t), "timing", f"Wiki page '{t}' (revid {pg[1]}, {pg[2]}) is marked as a historical article: " + clip(G.strip_wiki(G.drop_files(pg[3])), 500),
                       [sid], "single", needs="A second dated source for the state of Bounty Hunter on 2011-05-23 (Wayback news, recording).")
    kbase_facts(w, kb, key)
    tally = collections.Counter()
    emitted = set()
    add_entities(w, ("npc", "loc", "obj"), prefixes, tally, extra_keys=set(extra))
    n = add_handlers(w, prefixes, dirs, emitted, files_re=files_re)
    if prefixes:
        cache_misc(w, prefixes)
    if not any(tally.values()) and not n:
        w.fact("cache-none", "other", f"No cache npc, loc or obj key and no script matched {prefixes or '[]'}; the entities are not identifiable by name in the 647 cache.", [], "unknown",
               needs="Find the keys in the cache or confirm it is not in 647.")
        w.interaction("enter", "activity:" + key, "take part", "unknown", [], "unknown", impl_gap="no cache entities or scripts found for this activity",
                      needs="How 2011 players took part (wiki page, Knowledge Base, recording).")
        STATS["activity with no cache entities or scripts"] += 1
    if dirs or n:
        code_tally(w, prefixes, dirs or [])
    write(w, key)


def gen_random_events():
    # the list page: current vs discontinued sections
    lp = G.wiki_page("Random events")
    secs = {}
    for lv, t, b in G.sections(lp[3]):
        secs[t] = b
    keys = []
    nkeys, lkeys, okeys = (list(S.cache(k)) for k in ("npc", "loc", "obj"))
    allkeys = [("npc", k) for k in nkeys] + [("loc", k) for k in lkeys] + [("obj", k) for k in okeys]
    used = set()
    for name, titles, rx in EVENTS:
        key = slug(name)
        w = new_writer(f"random-event-{key}", name, "random_event", False)
        lsid = wiki_src(w, "wiki-random-events", lp)
        # where the event sits on the list page
        where = next((t for t, b in secs.items() if re.search(r"\[\[" + re.escape(titles[0]) + r"[\]|]", b, re.I)), None)
        if where:
            w.fact("list-section", "identity", f"Listed on the Random events page under '{where}'.", [lsid], "single", needs="A second dated source.")
        else:
            w.fact("list-section", "identity", f"Not linked by name on the Random events page (rev {lp[1]}); the page may list it under another name.", [], "unknown",
                   needs="The page's own name for this event.")
        w.feature["wiki_title"] = titles[0]
        wiki_facts(w, titles, key)
        rxc = re.compile(rx)
        prefix_hits = [(k, e) for k, e in allkeys if rxc.search(e)]
        emitted = set()
        for kind in ("npc", "loc", "obj"):
            exact = [e for k, e in prefix_hits if k == kind]
            if exact:
                add_entities(w, (kind,), [], collections.Counter(), extra_keys=set(exact))
                used.update((kind, e) for e in exact)
        # handlers whose subject matches, or whose file is the event's
        for h in HIDX:
            if (h.rel, h.line) in emitted:
                continue
            if rxc.search(h.subj) or ("macro events" in h.rel and rxc.search(h.rel.lower().replace(" ", "_"))):
                emitted.add((h.rel, h.line))
                bl = branches(h)
                w.interaction(f"{h.trig}-{slug(h.subj)[:30]}", element_of(h), f"{h.trig} {h.subj}", "unknown", [], "unknown", impl=h.impl,
                              note=f"Handler body is {h.end - h.line} lines.", needs="What 2011 did here (wiki page, recording).")
                add_branches(w, h, h.subj, "", "", bl, emitted)
        if not prefix_hits:
            w.fact("cache-none", "other", f"No 647 cache npc/loc/obj key matches this event (pattern /{rx}/).", [], "unknown",
                   needs="Find the event's keys in the cache or confirm it was not in 647.")
        if not any(i for i in w.interactions):
            w.interaction("event-trigger", "random_event:" + key, "the event appears for the player", "unknown", [], "unknown",
                          impl_gap="no cache entity or script found; random events are not triggered by any handler yet",
                          needs="When and how 2011 started the event (wiki page, recording).")
            STATS["random event with no entities or scripts"] += 1
        if key == "jekyll_and_hyde":
            pg = G.wiki_page("Jekyll and Hyde")
            w.fact("not-live", "timing", "Not live as a random event on 2011-05-23: it was retired by the 25 February 2009 random event rework. Afterwards Dr Jekyll will occasionally appear in Varrock square and run to the Apothecary.",
                   [wiki_src(w, "wiki-jekyll-status", pg)], "single", needs="A second dated source (Update: Random Event Update and More, Wayback).")
        write(w, f"random_event_{key}")
    # overview
    w = new_writer("random-events-overview", "Random events (system)", "random_event", False)
    lsid = wiki_src(w, "wiki-random-events", lp)
    for t, b in secs.items():
        txt = G.strip_wiki(b)
        if len(txt) > 30 and t.lower() not in ("references", "see also"):
            w.fact(f"wiki-{slug(t)[:36]}", "other", f"Random events page, section '{t}': {clip(txt, 1400)}", [lsid], "single", needs="A second dated source.")
    emitted = set()
    for h in HIDX:
        if "macro events" in h.rel and (h.rel, h.line) not in emitted:
            if re.search(r"macro_events\.rs2|random_event_gift", h.rel):
                emitted.add((h.rel, h.line))
                bl = branches(h)
                w.interaction(f"{h.trig}-{slug(h.subj)[:30]}", element_of(h), f"{h.trig} {h.subj}", "unknown", [], "unknown", impl=h.impl,
                              note=f"Handler body is {h.end - h.line} lines.", needs="What 2011 did here (wiki page, recording).")
                add_branches(w, h, h.subj, "", "", bl, emitted)
    # system code: the engine and scripts that start events
    refs = S.engine_refs("macro_event", 5)
    w.fact("engine", "other", "Engine and scripts that start random events: " + (", ".join(refs) or "none found") + ".", [], "unknown",
           needs="Not a 2011 claim: a pointer for the build waves.", impl=refs[0] if refs else "IMPL GAP: nothing in rs-engine starts random events.")
    # unassigned macro/ame entities
    left = [(k, e) for k, e in allkeys if re.match(r"(macro_|ame_|evq_x)", e) and (k, e) not in used and not e.startswith("ame_update_")]
    names = sorted({f"{k}:{e}" for k, e in left})
    refsrc = [cite_cache(w, k, e) for k, e in left[:8]]
    w.fact("unassigned", "other", f"{len(names)} macro_/ame_ cache keys are not assigned to a named event by the generator (pattern table EVENTS): " + ", ".join(names[:40]) + (" ..." if len(names) > 40 else ""),
           refsrc, "settled" if refsrc else "unknown", **({} if refsrc else {"needs": "Nothing left."}))
    REVIEW.append(("random-events-overview", "macro_miles/giles/niles, macro_jekyll and similar keys are unassigned", "generator EVENTS table",
                   "event names for these keys were not guessed; assign them from a wiki page or recording"))
    if not w.interactions:
        w.interaction("overview", "system:random_events", "a random event triggers", "unknown", [], "unknown", impl_gap="see the engine fact", needs="Trigger rules in 2011.")
    write(w, "random_events_overview")


# ---------------------------------------------------------------- holidays
HOLIDAYS = [
    ("Easter", ["Easter event", "Easter events"], ["easter", "easter06", "easter07", "easter08", "easter09", "easter10", "easter11"], ["easter08", "easter09", "easter10"], "easter"),
    ("2011 Easter event", ["2011 Easter event"], ["easter11"], [], None),
    ("Christmas", ["Christmas event", "Christmas events"], ["xmas07", "xmas08", "xmas09", "xmas10", "win05"], ["xmas10"], "christmas"),
    ("Hallowe'en", ["Hallowe'en event", "Halloween event", "Hallowe'en events", "Halloween"], ["hw06", "hw07", "hw09", "hw10"], [], "halloween"),
    ("Thanksgiving", ["Thanksgiving event", "Thanksgiving"], [], [], None),
    ("April Fools", ["April Fools event", "April Fools"], [], [], None),
    ("Start of May", ["Start of May event", "Start of May"], [], [], None),
    ("Oktoberfest", ["Oktoberfest event", "Oktoberfest"], [], [], None),
    ("Hati Wolf", ["Hati Wolf event", "Hati Wolf"], ["wolf"], [], None),
    ("RuneScape 10th Anniversary", ["RuneScape 10th Anniversary event", "RuneScape 10th Anniversary"], [], [], None),
    ("Royal wedding", ["Royal wedding event", "Royal wedding"], ["royal"], [], None),
    ("Valentine's Day", ["Valentine's Day event", "Valentine's Day", "Valentines Day"], ["love"], ["love"], None),
]


def gen_holidays():
    hp = G.wiki_page("Holiday events")
    for name, titles, prefixes, dirs, kb in HOLIDAYS:
        key = slug(name)
        w = new_writer(f"holiday-{key}", name, "holiday", False)
        hsid = wiki_src(w, "wiki-holiday-events", hp)
        mention = re.search(r"[^\n]*\[\[" + re.escape(titles[0].split(" event")[0]) + r"[^\n]*", hp[3])
        if mention:
            w.fact("list-entry", "identity", "Holiday events page entry: " + clip(G.strip_wiki(mention.group(0)), 400), [hsid], "single", needs="A second dated source.")
        page = wiki_facts(w, titles, key)
        if page:
            ib = G.template(page[3], r"Infobox Event")
            sid = f"wiki-{key}"
            for k in ("release", "removal", "removed", "date", "location", "type", "members"):
                if ib.get(k):
                    w.fact(f"ib-{k}", "timing" if k in ("release", "removal", "removed", "date") else "identity", f"Infobox Event {k}: {G.strip_wiki(ib[k])}", [sid], "single",
                           needs="A second dated source (dev blog, Wayback news post).")
            rem = ib.get("removal") or ib.get("removed") or ""
            rel = ib.get("release") or ib.get("date") or ""
            if rem:
                w.fact("not-live", "timing", f"Not live on {S.CUTOFF}: the infobox gives it removed on {G.strip_wiki(rem)}" + (f" (released {G.strip_wiki(rel)})." if rel else "."), [sid], "single",
                       needs="A second dated source for the removal date.")
        else:
            w.fact("not-live", "timing", f"No 2011 wiki page for this event on or before {S.CUTOFF}; whether it was live on {S.CUTOFF} is not established.", [], "unknown",
                   needs="Run dates from a dev blog, Wayback news archive or RuneHQ.")
        # yearly pages (Easter 2006..2011 etc.) from the Wayback guides
        if kb:
            years = {"easter": range(2006, 2012), "christmas": range(2006, 2011), "halloween": (2009, 2010)}[kb]
            for yr in years:
                kbase_facts_year(w, f"{kb}_{yr}", f"{kb}-{yr}")
        emitted = set()
        add_entities(w, ("npc", "loc", "obj"), prefixes, collections.Counter())
        add_handlers(w, prefixes, dirs, emitted)
        if prefixes:
            cache_misc(w, prefixes)
        if not w.interactions:
            w.interaction("event-leftover", "holiday:" + key, "any leftover item, emote or npc of this event",
                          "unknown", [], "unknown", impl_gap="no cache entities or scripts matched this holiday's prefixes",
                          needs="Which items/emotes remained after the event (wiki page, Knowledge Base, recording).")
            STATS["holiday with no entities or scripts"] += 1
        write(w, f"holiday_{key}")


def kbase_facts_year(w, slug_, key):
    kb = kbase(slug_)
    if not kb:
        return
    ts, orig, text = kb
    sid = w.source(f"wayback-{key}", "wayback", ref=f"{orig}, capture {ts}", date=f"{ts[:4]}-{ts[4:6]}-{ts[6:8]}", url=f"https://web.archive.org/web/{ts}/{orig}")
    w.fact(f"kbase-{key}", "timing", f"Knowledge Base holiday guide {slug_}: {clip(text, 1300)}", [sid], "single", needs="A second dated source.")


# ---------------------------------------------------------------- tasks
def gen_tasks():
    enum = S.cache("enum")
    structs = S.cache("struct")
    idx = {}
    for v in enum["enum_3483"].all("val"):
        i, _, s = v.partition(",")
        if i.isdigit() and s in structs:
            idx[int(i)] = s
    areas = {}
    for v in enum["enum_3487"].all("val"):
        i, _, s = v.partition(",")
        areas[int(i)] = s
    # done / requirement code
    done = {}
    dl = (SCRIPTS / "tasks/scripts/task_done.rs2").read_text().splitlines()
    cur = None
    for n, l in enumerate(dl, 1):
        m = re.match(r"\s*case (\d+) :", l)
        if m:
            cur = int(m.group(1))
        m2 = re.match(r"\s*if \((.*)\) \{", l)
        if cur is not None and m2 and cur not in done:
            done[cur] = (n, m2.group(1))
    reqs = collections.defaultdict(list)
    rl = (SCRIPTS / "tasks/scripts/task_requirements.rs2").read_text().splitlines()
    cur = None
    rline = {}
    for n, l in enumerate(rl, 1):
        m = re.match(r"\s*case (\d+) :", l)
        if m:
            cur = int(m.group(1))
            rline[cur] = n
        m2 = re.match(r"\s*if \((.*)\) \{", l)
        if cur is not None and m2:
            reqs[cur].append((n, m2.group(1)))
    callers = collections.defaultdict(list)
    for p in SCRIPTS.rglob("*.rs2"):
        if "/_unpack/" in str(p):
            continue
        for n, l in enumerate(p.read_text(errors="replace").splitlines(), 1):
            for m in re.finditer(r"~task(?:_lumbridge)?_complete\((\d+)\)", l):
                callers[int(m.group(1))].append(f"{p.relative_to(ROOT)}:{n}")
    byarea = collections.defaultdict(list)
    for i, sk in sorted(idx.items()):
        pr = structs[sk].params()
        byarea[int(pr.get("param_1293", "63") or 63)].append((i, sk, pr))
    tp = G.wiki_page("Tasks")
    ansrc = {}
    count_total = sum(len(v) for v in byarea.values())
    set_names = {1: "Lumbridge and Draynor", 2: "Varrock", 3: "Falador", 4: "Seers' Village", 5: "Ardougne", 6: "Karamja", 7: "Fremennik",
                 8: "Morytania", 9: "Desert", 0: "D&Ds / Activities", 63: "No area set"}
    for a, items in sorted(byarea.items()):
        name = set_names.get(a) or areas.get(a) or f"area {a}"
        aname = areas.get(a, name)
        key = slug(name)
        w = new_writer(f"task-{key}", f"Tasks: {name}", "task", a not in (0, 1, 63) or True)
        tsid = wiki_src(w, "wiki-tasks", tp)
        w.fact("cache-set", "identity", f"Cache: area {a} ('{aname}' in enum_3487) holds {len(items)} tasks (enum_3483 indexes {items[0][0]}..{items[-1][0]}).",
               [cite_cache(w, "enum", "enum_3483"), cite_cache(w, "enum", "enum_3487")], "settled")
        wiki_page_t = None
        for t in (f"{name} Tasks", f"{name} tasks", f"{name} Task set", f"{name} Achievement Diary"):
            try:
                wiki_page_t = G.wiki_page(t)
            except Exception as e:  # noqa: BLE001
                ROADBLOCKS.append(f"wiki {t}: {e}")
            if wiki_page_t:
                wiki_facts(w, t, key)
                break
        if not wiki_page_t:
            w.fact("wiki-set-missing", "other", f"No 2011 wiki page '{name} Tasks' on or before {S.CUTOFF}.", [], "unknown", needs="A 2011 source for this task set.")
        for i, sk, pr in items:
            nm = pr.get("param_1266", "")
            ds = G.strip_wiki(pr.get("param_1273", "").replace("<br>", " "))
            diff = re.search(r"This (\w+) Task", pr.get("param_1292", ""))
            s_id = cite_cache(w, "struct", sk)
            w.fact(f"task-{i}", "journal", f"Task {i} '{nm}' ({diff.group(1) if diff else 'difficulty not in the cache text'}): {ds[:300]} Reward text: {G.strip_wiki(pr.get('param_1292', ''))[:200]}", [s_id], "settled")
            rq = reqs.get(i)
            if rq:
                w.fact(f"task-{i}-req", "requirements", f"Task {i} requirement code: " + "; ".join(c for _, c in rq)[:600], [s_id], "settled", impl=f"content/647/scripts/tasks/scripts/task_requirements.rs2:{rq[0][0]}")
            if i in done:
                dn, dc = done[i]
                w.fact(f"task-{i}-var", "varps", f"Task {i} is done when {dc}.", [s_id], "settled", impl=f"content/647/scripts/tasks/scripts/task_done.rs2:{dn}")
            kw = {}
            if callers.get(i):
                kw["impl"] = callers[i][0]
                if len(callers[i]) > 1:
                    kw["note"] = "also called at " + ", ".join(callers[i][1:4])
            else:
                kw["impl_gap"] = "nothing calls ~task_complete for this task index; the task cannot be completed yet"
                STATS["task with no script that completes it"] += 1
            w.interaction(f"complete-{i}", "task:" + str(i), f"complete task '{nm}'", "unknown", [], "unknown",
                          needs="What 2011 required to complete this task and when it fired (wiki set page, recording).", **kw)
        write(w, f"tasks_{key}")
    # the system
    w = new_writer("task-system", "Tasks (system)", "task", False)
    tsid = wiki_src(w, "wiki-tasks", tp)
    for lv, t, b in G.sections(tp[3]):
        txt = G.strip_wiki(b)
        if len(txt) > 30 and t.lower() not in ("references", "see also", "external links"):
            w.fact(f"wiki-{slug(t)[:36]}", "other", f"Tasks page, section '{t}': {clip(txt, 1400)}", [tsid], "single", needs="A second dated source (Knowledge Base achievement diary guide, recording).")
    kbase_facts(w, "the_achievement_diary", "achievement-diary")
    # wiki says 428 tasks as of 4 April 2011; cache count
    m = re.search(r"total of (\d+) tasks", tp[3])
    if m:
        wc = int(m.group(1))
        cs = [cite_cache(w, "enum", "enum_3483")]
        if wc != count_total:
            w.fact("task-count", "stats", "Total number of tasks in 2011.", [], "conflict",
                   alternatives=[dict(claim=f"{wc} tasks as of 4 April 2011 (Tasks page).", sources=[tsid]),
                                 dict(claim=f"{count_total} tasks in enum_3483 of the 647 cache (all areas, including no-area-set tasks).", sources=cs)])
        else:
            w.fact("task-count", "stats", f"{wc} tasks.", [tsid] + cs, "settled")
    w.fact("cache-areas", "areas", "Task areas named in the cache (enum_3487): " + ", ".join(f"{k}={v}" for k, v in sorted(areas.items())) + "; areas with tasks: " + ", ".join(str(a) for a in sorted(byarea)),
           [cite_cache(w, "enum", "enum_3487")], "settled")
    w.fact("completion-messages", "messages", "Completing a task prints \"You have completed the Task '<name>'!\" and, from the second task on, \"You have now completed <n> Tasks in total.\"",
           [w.source("rec-I7lbQxahe_w", "recording", ref="I7lbQxahe_w", date="2011-04-22"), w.source("rec-4KO2h2xPtdM", "recording", ref="4KO2h2xPtdM", date="2011-04-30")], "settled",
           impl="content/647/scripts/tasks/scripts/task_system.rs2:105", note="Per the comment above [proc,task_complete]; the video ids are the ones that comment cites.")
    emitted = set()
    add_handlers(w, [], ["tasks"], emitted)
    for kind, key_ in (("loc", "task_icon"),):
        add_entities(w, (kind,), [], collections.Counter(), extra_keys={key_})
    cache_misc(w, ["task", "atjun", "atvar", "atfal", "atseer", "atfrem", "atlum", "atar"], kinds=("varp",))
    code_tally(w, [], ["tasks"])
    write(w, "tasks_system")


# ---------------------------------------------------------------- areas
def gen_areas():
    # wilderness
    w = new_writer("area-wilderness", "Wilderness (levels, skull, PvP rules)", "area", False)
    for key, titles in (("wilderness", ["Wilderness"]), ("skull", ["Skull"]), ("deadly", ["Deadly area", "Deadly areas"])):
        wiki_facts(w, titles, key) if key != "deadly" else None
    zones = (SCRIPTS / "areas/area_wilderness/configs/wilderness_zones.dbrow").read_text().splitlines()
    for n, l in enumerate(zones, 1):
        if l.startswith("data=coord_pair"):
            w.fact(f"zone-{n}", "areas", f"Wilderness zone in our config: {l.split(',', 1)[1]} (level = (z - zone start z)/8 + 1).", [], "unknown",
                   needs="2011 level boundaries from the wiki Wilderness page or a recording.", impl=f"content/647/scripts/areas/area_wilderness/configs/wilderness_zones.dbrow:{n}")
    emitted = set()
    add_entities(w, ("npc", "loc", "obj"), ["wilderness", "wild1", "wild2", "wild3", "wild4", "wild5", "wild6", "wildclan", "wildyghost", "pvpw"], collections.Counter())
    add_handlers(w, [], ["areas/area_wilderness", "skill_combat/scripts/pvp", "pvpw", "pvpwild"], emitted)
    for n, l in enumerate((SCRIPTS / "areas/area_wilderness/scripts/wilderness_level.rs2").read_text().splitlines(), 1):
        if l.startswith("[proc,wilderness_level]"):
            w.fact("level-proc", "areas", "Wilderness level = (z - zone start z)/8 + 1 inside a zone, else 0, as ~wilderness_level computes it.", [], "unknown",
                   needs="2011 level formula (wiki Wilderness page).", impl=f"content/647/scripts/areas/area_wilderness/scripts/wilderness_level.rs2:{n}")
    code_tally(w, [], ["areas/area_wilderness", "skill_combat/scripts/pvp", "pvpw", "pvpwild"])
    write(w, "area_wilderness")
    # multiway
    w = new_writer("area-multiway", "Multi-combat areas (multiway)", "area", False)
    wiki_facts(w, ["Multicombat area", "Multi-combat area"], "multicombat")
    b = S.cache("area").get("multiway")
    if b:
        w.fact("cache-multiway", "areas", f"all.area [multiway]: colour={b.get('colour')}, trigger={b.get('trigger')}; the only area entry with fields (the other 1243 are bare).",
               [cite_cache(w, "area", "multiway")], "settled")
    emitted = set()
    add_handlers(w, [], [], emitted, files_re=r"skill_combat/scripts/multiway\.rs2")
    refs = S.engine_refs("multiway", 5) or S.engine_refs("multi_way", 5)
    w.fact("engine-multiway", "areas", "Engine references to multiway: " + (", ".join(refs) or "none") + ".", [], "unknown",
           needs="Not a 2011 claim: pointer for the build waves.", impl=refs[0] if refs else "IMPL GAP: engine does not read multiway zones")
    w.interaction("multiway-flag", "area:multiway", "walk into a multi-combat zone", "unknown", [], "unknown",
                  impl_gap="our zones are not marked: the engine has no per-tile multiway data, only the [area,multiway] trigger" if not refs else None, impl=refs[0] if refs else None,
                  needs="Which map squares 2011 marked multi-combat (wiki Multicombat area page list, recording).")
    write(w, "area_multiway")
    # PvP worlds / safe zones
    w = new_writer("area-pvp-worlds", "PvP worlds, safe zones and deadly areas", "area", True)
    wiki_facts(w, ["PvP worlds (historical)", "PvP worlds", "Safe zone"], "pvp-worlds")
    kbase_facts(w, "pvp_worlds", "pvp-worlds")
    kbase_facts(w, "pvp_wilderness", "pvp-wilderness")
    emitted = set()
    add_entities(w, ("npc", "loc", "obj"), ["pvpw", "pvpwild"], collections.Counter())
    add_handlers(w, [], ["pvpw", "pvpwild"], emitted)
    w.interaction("pvp-world-login", "world:pvp", "log in to a PvP world", "unknown", [], "unknown",
                  impl_gap="no PvP world setting in the engine or scripts", needs="How 2011 worked on PvP worlds (wiki 'PvP worlds (historical)', Knowledge Base).")
    STATS["PvP world rules are not implemented"] += 1
    write(w, "area_pvp_worlds")
    # members areas on free worlds
    w = new_writer("area-free-world-squares", "Members areas on free-to-play worlds", "area", False)
    wiki_facts(w, ["Free-to-play", "Free-to-play areas"], "free-to-play")
    f2p = (ROOT / "content/647/maps/free2play.csv").read_text().splitlines()
    sq = [l for l in f2p if re.match(r"^\d+_\d+_\d+_", l)]
    w.fact("f2p-count", "world", f"content/647/maps/free2play.csv lists {len(sq)} free-to-play map squares (the world map's free area).", [], "unknown",
           needs="Not a 2011 claim: a count of the shipped map list; the 2011 free area is on the wiki Free-to-play page.", impl="content/647/maps/free2play.csv:1")
    srv = (ROOT / "content/647/maps/free2play_server.csv").read_text().splitlines()
    for n, l in enumerate(srv, 1):
        if re.match(r"^\d+_\d+", l.strip()):
            w.fact(f"server-extra-{n}", "world", f"Server-only free-world square {l.strip()} (loaded and walkable on a free world though it is off the world map).", [], "unknown",
                   needs="A 2011 source that free players stood there (recording on a free world).", impl=f"content/647/maps/free2play_server.csv:{n}")
    refs = S.engine_refs("map_f2p", 3)
    w.interaction("members-area-on-free-world", "area:members_area", "a free player walks into a members-only area", "unknown", [], "unknown",
                  impl=refs[0] if refs else None, impl_gap=None if refs else "no check", needs="What 2011 showed ('You need to be a member to use this' / blocked).")
    emitted = set()
    for h in HIDX:
        pass
    for mm in ("map_members", "map_f2p"):
        pass
    for p in sorted(SCRIPTS.rglob("*.rs2")):
        if "/_unpack/" in str(p):
            continue
        for n, l in enumerate(p.read_text(errors="replace").splitlines(), 1):
            if "map_members" in l and re.search(r"mes\(|if", l) and len(emitted) < 40:
                emitted.add((str(p.relative_to(ROOT)), n))
                m = MSG.search(l)
                w.interaction(f"members-check-{len(emitted)}", "area:members_area", f"{p.stem}: members check", "unknown", [], "unknown",
                              impl=f"{p.relative_to(ROOT)}:{n}", note=l.strip()[:200], needs="What 2011 did for a free player here.")
    write(w, "area_free_world_squares")
    # music mapzones
    w = new_writer("area-music-mapzones", "Mapzone triggers (music regions and others)", "area", False)
    mz = [h for h in S.handlers().by_trigger("mapzone").items()]
    w.fact("mapzone-count", "areas", f"{len(mz)} [mapzone,...] handlers exist in our scripts (music/scripts/move.rs2 holds the music regions).", [], "unknown",
           needs="Not a 2011 claim: the count of our handlers; the music regions come from the 289 table, see music specs.", impl=next(iter(sorted(v for _, v in mz)), ""))
    for subj, impl in sorted(mz):
        w.interaction(f"mapzone-{slug(subj)}", "area:" + subj, f"mapzone {subj}: enter the zone", "unknown", [], "unknown", impl=impl,
                      needs="What 2011 did when entering this zone (music track: see the music spec).")
    for subj, impl in sorted(S.handlers().by_trigger("mapzoneexit").items()):
        w.interaction(f"mapzoneexit-{slug(subj)}", "area:" + subj, f"mapzoneexit {subj}: leave the zone", "unknown", [], "unknown", impl=impl, needs="What 2011 did on leaving.")
    write(w, "area_mapzones")
    # bare cache areas
    w = new_writer("area-cache-bare", "Cache areas (all.area)", "area", False)
    ar = S.cache("area")
    bare = [k for k, b in ar.items() if not b.fields]
    srcs = [cite_cache(w, "area", k) for k in ("multiway", *bare[:3]) if k in ar]
    w.fact("area-count", "areas", f"all.area holds {len(ar)} entries; {len(bare)} are bare ({', '.join(bare[:3])} ...) with no fields; the rest: {', '.join(k for k in ar if k not in bare)}.", srcs, "settled")
    w.interaction("area-trigger", "area:cache", "enter a cache area", "unknown", [], "unknown",
                  impl_gap="the bare area_N entries carry no data; only [area,multiway] has a handler", needs="Which map regions the bare areas cover (client map-element data).")
    STATS["bare cache areas have no data"] += 1
    write(w, "area_cache_bare")


# ---------------------------------------------------------------- main
def main():
    t0 = time.time()
    OUT.mkdir(parents=True, exist_ok=True)
    pg, rows = parse_activities()
    print(f"Activities page rev {pg[1]}: {len(rows)} rows", file=sys.stderr)
    for r in rows:
        k = gen_activity(r, pg)
        print("  activity", k, file=sys.stderr)
    for cfg in EXTRA:
        gen_extra(cfg)
        print("  extra", cfg[0], file=sys.stderr)
    gen_random_events()
    gen_holidays()
    gen_tasks()
    gen_areas()
    rev = S.SPEC / "REVIEW"
    rev.mkdir(parents=True, exist_ok=True)
    lines = ["# REVIEW: activities", "",
             "Values taken from Void, OSRS or anything not from May 2011 (element, value, source, why). The activities generator takes none from Void/OSRS/289; the lines below are generator choices to confirm.", ""]
    for t in ("Dominion Tower", "Flash Powder Factory", "Fight Kiln", "Sinkholes"):
        REVIEW.append((t, "no spec file written", "wiki mirror has no page of this title on or before 2011-05-23", "not shown to exist by 2011-05-23; add a file if a 2011 source proves it did"))
    # 2011 sources that disagree with each other; found by the check_specs pass, Tyler picks
    REVIEW.extend([
        ("ape_atoll_agility_course", "can you fail at Agility 75+?", "wiki Ape Atoll Agility Course revid 519165 line 3 vs line 85",
         "line 3: at 75 failure no longer occurs; trivia line 85: possible to fail, extremely rare, over 75"),
        ("mage_arena", "is the arena safe from player killers?", "wiki Mage Arena revid 541573 line 14 vs line 30",
         "line 14: not safe, only the bank is; line 30: after the lever other players cannot attack you"),
        ("tasks_system", "number of tasks: 428 or 526", "wiki Tasks revid 556761 line 3 vs cache enum_3483",
         "wiki: 428 as of 4 April 2011; the 647 cache task enum has 526 entries"),
        ("clan_wars", "location: Wilderness or Gamers Grotto", "KB Wayback 2011-01-04 vs wiki Clan Wars revid 525640 lines 15, 18",
         "KB (January) says Wilderness; wiki says moved to Gamers Grotto on 1 February 2011; spec takes the wiki as the later source"),
        ("blast_furnace", "heat pump damage scales with Strength or Hitpoints", "wiki Blast Furnace revid 522193 line 7 vs line 119",
         "intro says Strength level; Heat Pump section says up to 160 life points by Hitpoints level"),
        ("champions_challenge", "Leon d'Cour's rule", "wiki Champions' Challenge revid 525049 line 173 vs lines 101, 151",
         "line 173 says same as Ghoul Champion (weapons only); the table says worn items only, no inventory"),
        ("random_event_swarm", "east or west of the banana trees", "wiki Swarm revid 556500 line 5 vs line 10",
         "the same revision says east (line 5) and west (line 10); no other source checked settles it"),
        ("tzhaar_fight_cave", "Tokkul for a full run: 16,064 or 16,000", "wiki TzHaar Fight Cave revid 559408 lines 351, 357, 361 vs KB Wayback 20110104002454 line 118",
         "wiki gives 16,064, the January 2011 KB guide 16,000"),
        ("warriors_guild", "points or tokens open the Cyclops room", "wiki Warriors' Guild revid 560813 line 10 vs lines 47, 60",
         "intro says Warrior Guild Points; the Cyclops section says 200 tokens of one type or 30 of all five"),
        ("tai_bwo_wannai_cleanup", "ways to get trading sticks", "wiki revid 556608 line 250 vs lines 77, 179-201, 220; KB Wayback 20110104010451 line 145",
         "trivia says cleanup, Jogres/Hobgoblins and GE only; the same page and the KB also give villagers and Gabooty"),
    ])
    lines += [f"- {e}: {v} ({s}) - {why}" for e, v, s, why in REVIEW] or ["- none"]
    (rev / "activities.md").write_text("\n".join(lines) + "\n")
    print("impl_gap kinds:", file=sys.stderr)
    for k, v in STATS.most_common():
        print(f"  {v:6d}  {k}", file=sys.stderr)
    for r in ROADBLOCKS:
        print("  roadblock:", r, file=sys.stderr)
    print(f"gen_activities.py: {time.time() - t0:.0f}s", file=sys.stderr)


if __name__ == "__main__":
    main()
