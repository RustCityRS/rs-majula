#!/usr/bin/env python3
"""Print a verify brief for one spec: the facts a fresh agent should check against their sources.

usage: verify_brief.py <spec.toml> [--n 10] [--model haiku|sonnet] [--dump DIR]

--dump DIR writes each cited wiki revision to DIR/wiki-<revid>.txt (raw wikitext, same line
numbers as the excerpts) and points the agent at it, for agents that cannot fetch the wiki.

--model haiku (default): text-only entries (wiki, Wayback, Void, 289 ...), no recordings.
--model sonnet: entries that cite a recording (they need video frames).
Entries whose only sources are the cache are never sent (the cache is the source).
Order: conflicts, settled, single, then dialogue. Entries already in <spec>.checks.toml with
the same claim hash are skipped. Under each source the brief prints the few lines of that source
that best match the claim (cached wiki revision, Void/289 file), so the agent rarely needs to
open a whole page; the brief's size goes to stderr and must stay well under 100k tokens
(Haiku 5.5 costs 5x above that). The agent opens every cited source, decides, and appends one [[checks]] entry per
fact to <spec>.checks.toml (format at the end of the brief). It never edits the spec itself.
"""
import hashlib
import os
import json
import pathlib
import re
import sys
import importlib.util
import tomllib
import urllib.parse
import urllib.request

_spec = importlib.util.spec_from_file_location("gen_spec", pathlib.Path(__file__).with_name("gen_spec.py"))
_gen = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_gen)

WIKI_CACHE = pathlib.Path.home() / ".cache/majula-spec"
STOP = set("the a an and or of to in on for with is are was be it its this that by from at as you your".split())
_wiki = {}


def wiki_text(revid):
    """Wikitext of a cached revision, or None."""
    if not _wiki:
        for f in WIKI_CACHE.glob("wiki-*.json"):
            try:
                pages = json.loads(f.read_text())["query"]["pages"]
                # formatversion 1 keys pages by id (a dict); formatversion 2 gives a list
                for pg in (pages.values() if isinstance(pages, dict) else pages):
                    for r in pg.get("revisions", []):
                        text = r.get("slots", {}).get("main", {}).get("content") or r.get("*")
                        if text is not None:
                            _wiki[str(r["revid"])] = text
            except (KeyError, ValueError, TypeError, AttributeError):
                continue
    if str(revid) not in _wiki:  # cited by hand, never fetched by gen_spec: fetch that exact revision
        q = urllib.parse.urlencode({"action": "query", "revids": revid, "prop": "revisions",
                                    "rvprop": "ids|timestamp|content", "rvslots": "main",
                                    "format": "json", "formatversion": 2})
        try:
            body = urllib.request.urlopen(f"{_gen_api()}?{q}", timeout=30).read().decode()
            pages = json.loads(body)["query"]["pages"]
            r = pages[0]["revisions"][0]
            _wiki[str(r["revid"])] = r["slots"]["main"]["content"]
            WIKI_CACHE.mkdir(parents=True, exist_ok=True)
            (WIKI_CACHE / f"wiki-rev-{revid}.json").write_text(body)
        except (OSError, KeyError, IndexError, ValueError):
            return None
    return _wiki.get(str(revid))


def _gen_api():
    """API url from wiki_rev.py (a script, so read it, don't import it)."""
    src = pathlib.Path(__file__).with_name("wiki_rev.py").read_text()
    return re.search(r'^API = "([^"]+)"', src, re.M).group(1)


def wayback_text(url):
    """Visible text of an archived page, fetched raw (the id_ form, no Wayback toolbar) and cached."""
    import hashlib, html, time
    f = WIKI_CACHE / f"wayback-{hashlib.sha1(url.encode()).hexdigest()[:16]}.txt"
    if f.is_file():
        return f.read_text()
    raw_url = re.sub(r"(web\.archive\.org/web/\d+)(?:[a-z]{2}_)?/", r"\1id_/", url)
    for wait in (0, 5, 20):
        time.sleep(wait)
        try:
            req = urllib.request.Request(raw_url, headers={"User-Agent": "majula-spec-check"})
            body = urllib.request.urlopen(req, timeout=60).read().decode("latin-1", "replace")
            break
        except OSError:
            body = None
    if body is None:
        return None
    body = re.sub(r"(?is)<(script|style)\b.*?</\1>", " ", body)
    body = re.sub(r"(?i)<br\s*/?>|</(p|div|li|tr|h\d|td|table|ul|ol)>", "\n", body)
    text = html.unescape(re.sub(r"<[^>]+>", " ", body))
    text = "\n".join(" ".join(l.split()) for l in text.splitlines() if l.strip())
    WIKI_CACHE.mkdir(parents=True, exist_ok=True)
    f.write_text(text)
    return text


def source_text(s):
    ref = s.get("ref", "")
    if s.get("kind") == "wayback" and "web.archive.org/web/" in s.get("url", ""):
        return wayback_text(s["url"])
    if s.get("kind") == "wiki":
        m = re.search(r"revid (\d+)", ref)
        return wiki_text(m.group(1)) if m else None
    if s.get("kind") in ("void", "289"):
        path = ref.split(" ", 1)[-1] if ref.startswith("~/src/void ") else ref
        p = pathlib.Path(path.replace("~", str(pathlib.Path.home()), 1))
        if ref.startswith("~/src/void "):
            p = pathlib.Path.home() / "src/void" / path
        return p.read_text(errors="replace") if p.is_file() else None
    return None


def rendered(text):
    """Wiki lines as the page showed them (gen_spec's strip_wiki: FloorNumber, links, skill icons)."""
    out = []
    for line in text.splitlines():
        r = _gen.strip_wiki(line) if line.strip() else ""
        out.append(r if r or not line.strip() else line.strip())
    return "\n".join(out)


def paragraph(text, claim, budget):
    """For a long claim: the best-matching line and the lines after it, until a heading or blank line."""
    best = excerpt(text, claim, k=1, width=10**6)
    if not best:
        return []
    lines, (start, _) = text.splitlines(), best[0]
    out, used = [], 0
    for i in range(start - 1, len(lines)):
        line = lines[i].strip()
        if (i > start - 1 and (not line or line.startswith("=="))) or used > budget:
            break
        out.append((i + 1, line))
        used += len(line)
    return out


def excerpt(text, claim, k=3, width=300):
    """The k lines of text sharing the most words (numbers count double) with the claim."""
    want = {w for w in re.findall(r"[a-z0-9']+", claim.lower()) if w not in STOP and len(w) > 1}
    if not want:
        return []
    scored = []
    for i, line in enumerate(text.splitlines()):
        words = set(re.findall(r"[a-z0-9']+", line.lower()))
        hit = sum(2 if w.isdigit() else 1 for w in want & words)
        if hit:
            scored.append((-hit, i, line.strip()[:width]))
    return [(i + 1, line) for _, i, line in sorted(scored)[:k]]


def claim_hash(e):
    text = e.get("claim") or e.get("outcome") or e.get("text", "")
    return hashlib.sha1(text.encode()).hexdigest()[:10]


def checks_path(spec):
    return spec.with_name(spec.stem + ".checks.toml")


def load_checks(spec):
    p = checks_path(spec)
    return tomllib.loads(p.read_text()).get("checks", []) if p.exists() else []


def main():
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        sys.stderr.write(__doc__)
        return 1
    spec = pathlib.Path(args[0])
    n = int(args[args.index("--n") + 1]) if "--n" in args else 10
    dump = pathlib.Path(args[args.index("--dump") + 1]) if "--dump" in args else None
    model = args[args.index("--model") + 1] if "--model" in args else "haiku"
    d = tomllib.loads(spec.read_text())
    srcs = {s["id"]: s for s in d.get("sources", [])}
    done = {(c["fact"], c["claim_hash"]) for c in load_checks(spec)}
    order = {"conflict": 0, "settled": 1, "single": 2, "gap": 3}

    def kinds(e):
        ids = e.get("sources", []) + [s for a in e.get("alternatives", []) for s in a["sources"]]
        return {srcs.get(s, {}).get("kind") for s in ids}

    def wanted(e):
        k = kinds(e)
        if not k or k == {"cache"}:
            return False  # nothing to check, or the cache itself is the source
        return ("recording" in k) == (model == "sonnet")

    entries = d.get("facts", []) + [i for i in d.get("interactions", []) if i.get("outcome") not in (None, "unknown")]
    pool = sorted((f for f in entries if f.get("status") in order and wanted(f)), key=lambda f: order[f["status"]])
    if model == "sonnet":
        pool += [x for x in d.get("dialogue", []) if wanted(x)]
    skip = set()  # twins of a fact checked elsewhere in this run (check_specs.py dedupe)
    if os.environ.get("VERIFY_SKIP") and os.path.exists(os.environ["VERIFY_SKIP"]):
        skip = {f for s, f in json.loads(open(os.environ["VERIFY_SKIP"]).read()) if pathlib.Path(s) == spec}
    pick = [e for e in pool if (e["id"], claim_hash(e)) not in done and e["id"] not in skip][:n]
    out = []
    def print(line=""):  # collect, so the size can be reported
        out.append(line)

    print(f"# Verify {spec}  ({d['feature']['name']}, build date {d['feature']['build_date']})\n")
    print("For each entry: open every cited source (wiki revision url, cache block in "
          "content/647/scripts/_unpack/all.<file>, video at the noted time). Decide:\n"
          "- ok: the sources say exactly the claim\n"
          "- wrong: a source says something else (write what it says)\n"
          "- unsupported: the cited sources don't contain it\n"
          "- source-late: the source's date (revid date, video upload date) is after the build date. Judge by that date only, never by what the text says about later events\n"
          "- void / 289 sources are later code, cited on purpose to fill gaps: judge only whether the code says the claim, never mark them source-late\n"
          "For a conflict: alt-N only when a source settles it beyond the ones that disagree; otherwise 'unresolved'. Never pick a side because of its source kind.\n"
          "Do not guess and do not use memory of the game: only what the sources show.\n"
          "Wiki templates in raw text showed as: {{FloorNumber|1}} = 'ground floor', {{FloorNumber|2}} = '1st floor',"
          " {{FloorNumber|N}} = the (N-1)th floor (Template:FloorNumber revid 592062, UK floors);"
          " {{Skillreq|Agility|25}} = '25 Agility'; {{Questreq|X}} = Template:Questreq's list for X, where a deeper bullet"
          " is a requirement of the bullet above it (the claim says 'which needs');"
          " '[GE price]' in a claim stands for a live price template ({{GEPrice}}, {{GEP}}, {{#expr}}, formatnum),"
          " which is not a 2011 fact: it matches any such template, judge the rest of the claim.\n"
          "Each source lists its best-matching lines ('> line: text'). Decide from them when they settle it;"
          " open the full source only when they don't. If a source can't be opened and the lines shown don't settle it,"
          " answer 'unsupported' and say which part of the claim is not in the lines shown.\n")
    for e in pick:
        print(f"## {e['id']}  [{e['status']}]  hash {claim_hash(e)}")
        if "outcome" in e and "claim" not in e:
            print(f"interaction: {e.get('trigger', '')} {e.get('subject', '')}".rstrip() + f" -> {e['outcome']}")
        else:
            print(e.get("claim") or f"{e.get('speaker')}: {e.get('text')}")
        for a in e.get("alternatives", []):
            print(f"  - alternative: {a['claim']}  ({', '.join(a['sources'])})")
        for sid in e.get("sources", []) + [s for a in e.get("alternatives", []) for s in a["sources"]]:
            s = srcs.get(sid, {})
            print(f"  source {sid}: {s.get('kind')} {s.get('ref', '')} {s.get('date', '')} {s.get('url', '')}".rstrip())
            text = source_text(s)
            if dump and text and s.get("kind") == "wiki":
                rid = re.search(r"revid (\d+)", s.get("ref", "")).group(1)
                dump.mkdir(parents=True, exist_ok=True)
                (dump / f"wiki-{rid}.txt").write_text(text)
                print(f"    full text (raw wikitext): {dump / f'wiki-{rid}.txt'}")
            if dump and text and s.get("kind") == "wayback":
                stamp = re.search(r"/web/(\d+)", s["url"]).group(1)
                name = f"wayback-{stamp}-{re.sub(r'[^A-Za-z0-9]+', '_', s['url'].rsplit('/', 1)[-1])[:40]}.txt"
                dump.mkdir(parents=True, exist_ok=True)
                (dump / name).write_text(text)
                print(f"    full text (page text): {dump / name}")
            if text:
                key = e["id"].split("-", 1)[-1]  # wiki-items, req-members -> infobox |items= / |members=
                box = [(i + 1, l.strip()[:300]) for i, l in enumerate(text.splitlines()) if re.match(rf"\|\s*{re.escape(key)}\s*=", l)]
                claim = e.get("claim") or e.get("text", "")
                if s.get("kind") == "wiki":
                    text = rendered(text)
                titles = [re.sub(r", revid \d+$", "", x.get("ref", "")) for x in srcs.values() if x.get("kind") == "wiki"]
                if s.get("ref", "").startswith("Template:Questreq"):
                    # the quest's whole #switch entry: a flattened list can run to 70+ lines
                    raw = source_text(s).splitlines()
                    start = next((i for i, l in enumerate(raw) for t in titles if re.match(rf"\|{re.escape(t)}\s*=", l)), None)
                    if start is not None:
                        end = next((j for j in range(start + 1, len(raw)) if re.match(r"\|[^-*:][^=]*=|\}\}", raw[j])), len(raw))
                        print(f"    whole entry for this quest, lines {start + 1}-{end}:")
                        for j in range(start, end):
                            print(f"    > {j + 1}: {raw[j].strip()}")
                        continue
                if len(claim) > 300:  # step-* claims: the whole paragraph run, then other matches
                    para = paragraph(text, claim, 2 * len(claim))
                    lines = para + [x for x in excerpt(text, claim, width=600) if x[0] not in {p[0] for p in para}][:2]
                else:
                    lines = (box + excerpt(text, claim))[:3]
                for ln, line in lines:
                    print(f"    > {ln}: {line}")
        if e.get("note"):
            print(f"  note: {e['note']}")
        print()
    print(f"Append to {checks_path(spec)} (create it if missing), one entry per fact:\n")
    print('[[checks]]\nfact = "<id>"\nclaim_hash = "<hash above>"\nresult = "ok"   # ok, wrong, unsupported, source-late, or for a conflict: alt-1 / alt-2 / unresolved\n'
          'detail = "<what the source shows, with revid / timestamp / cache line>"\nchecked = "YYYY-MM-DD"\nby = "<model>"')
    if not pick:
        print("\n(nothing left to check)")
    brief = "\n".join(out)
    sys.stdout.write(brief + "\n")
    left = len([e for e in pool if (e["id"], claim_hash(e)) not in done and e["id"] not in skip])
    sys.stderr.write(f"{len(pick)} entries for {model}, {left - len(pick)} more after these; "
                     f"brief ~{len(brief) // 4} tokens\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
