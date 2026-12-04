#!/usr/bin/env python3
"""Print a verify brief for one spec: the facts a fresh agent should check against their sources.

usage: verify_brief.py <spec.toml> [--n 10] [--model haiku|sonnet]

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
import json
import pathlib
import re
import sys
import tomllib

WIKI_CACHE = pathlib.Path.home() / ".cache/majula-spec"
STOP = set("the a an and or of to in on for with is are was be it its this that by from at as you your".split())
_wiki = {}


def wiki_text(revid):
    """Wikitext of a cached revision, or None."""
    if not _wiki:
        for f in WIKI_CACHE.glob("wiki-*.json"):
            try:
                for pg in json.loads(f.read_text())["query"]["pages"]:
                    for r in pg.get("revisions", []):
                        _wiki[str(r["revid"])] = r["slots"]["main"]["content"]
            except (KeyError, ValueError):
                continue
    return _wiki.get(str(revid))


def source_text(s):
    ref = s.get("ref", "")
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
    text = e.get("claim") or e.get("text", "")
    return hashlib.sha1(text.encode()).hexdigest()[:10]


def checks_path(spec):
    return spec.with_name(spec.stem + ".checks.toml")


def load_checks(spec):
    p = checks_path(spec)
    return tomllib.loads(p.read_text()).get("checks", []) if p.exists() else []


def main():
    args = sys.argv[1:]
    if not args or args[0].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 1
    spec = pathlib.Path(args[0])
    n = int(args[args.index("--n") + 1]) if "--n" in args else 10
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

    pool = sorted((f for f in d.get("facts", []) if f["status"] in order and wanted(f)), key=lambda f: order[f["status"]])
    if model == "sonnet":
        pool += [x for x in d.get("dialogue", []) if wanted(x)]
    pick = [e for e in pool if (e["id"], claim_hash(e)) not in done][:n]
    out = []
    def print(line=""):  # collect, so the size can be reported
        out.append(line)

    print(f"# Verify {spec}  ({d['feature']['name']}, build date {d['feature']['build_date']})\n")
    print("For each entry: open every cited source (wiki revision url, cache block in "
          "content/647/scripts/_unpack/all.<file>, video at the noted time). Decide:\n"
          "- ok: the sources say exactly the claim\n"
          "- wrong: a source says something else (write what it says)\n"
          "- unsupported: the cited sources don't contain it\n"
          "- source-late: the source is dated after the build date\n"
          "For a conflict: alt-N only when a source settles it beyond the ones that disagree; otherwise 'unresolved'. Never pick a side because of its source kind.\n"
          "Do not guess and do not use memory of the game: only what the sources show.\n"
          "Each source lists its best-matching lines ('> line: text'). Decide from them when they settle it;"
          " open the full source only when they don't.\n")
    for e in pick:
        print(f"## {e['id']}  [{e['status']}]  hash {claim_hash(e)}")
        print(e.get("claim") or f"{e.get('speaker')}: {e.get('text')}")
        for a in e.get("alternatives", []):
            print(f"  - alternative: {a['claim']}  ({', '.join(a['sources'])})")
        for sid in e.get("sources", []) + [s for a in e.get("alternatives", []) for s in a["sources"]]:
            s = srcs.get(sid, {})
            print(f"  source {sid}: {s.get('kind')} {s.get('ref', '')} {s.get('date', '')} {s.get('url', '')}".rstrip())
            text = source_text(s)
            if text:
                key = e["id"].split("-", 1)[-1]  # wiki-items, req-members -> infobox |items= / |members=
                box = [(i + 1, l.strip()[:300]) for i, l in enumerate(text.splitlines()) if l.startswith(f"|{key}=")]
                for ln, line in (box + excerpt(text, e.get("claim") or e.get("text", "")))[:3]:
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
    left = len([e for e in pool if (e["id"], claim_hash(e)) not in done])
    sys.stderr.write(f"{len(pick)} entries for {model}, {left - len(pick)} more after these; "
                     f"brief ~{len(brief) // 4} tokens\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
