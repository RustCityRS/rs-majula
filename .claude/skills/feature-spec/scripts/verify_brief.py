#!/usr/bin/env python3
"""Print a verify brief for one spec: the facts a fresh agent should check against their sources.

usage: verify_brief.py <spec.toml> [--n 10]

Picks unchecked entries in this order: conflicts, settled facts, single facts, then dialogue
lines with a recording. Facts already in <spec>.checks.toml with the same claim hash are
skipped. The agent opens every cited source, decides, and appends one [[checks]] entry per
fact to <spec>.checks.toml (format at the end of the brief). It never edits the spec itself.
"""
import hashlib
import pathlib
import sys
import tomllib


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
    d = tomllib.loads(spec.read_text())
    srcs = {s["id"]: s for s in d.get("sources", [])}
    done = {(c["fact"], c["claim_hash"]) for c in load_checks(spec)}
    order = {"conflict": 0, "settled": 1, "single": 2}
    pool = [f for f in d.get("facts", []) if f["status"] in order]
    pool.sort(key=lambda f: order[f["status"]])
    pool += [x for x in d.get("dialogue", []) if any(srcs.get(s, {}).get("kind") == "recording" for s in x.get("sources", []))]
    pick = [e for e in pool if (e["id"], claim_hash(e)) not in done][:n]

    print(f"# Verify {spec}  ({d['feature']['name']}, build date {d['feature']['build_date']})\n")
    print("For each entry: open every cited source (wiki revision url, cache block in "
          "content/647/scripts/_unpack/all.<file>, video at the noted time). Decide:\n"
          "- ok: the sources say exactly the claim\n"
          "- wrong: a source says something else (write what it says)\n"
          "- unsupported: the cited sources don't contain it\n"
          "- source-late: the source is dated after the build date\n"
          "For a conflict, say which alternative the sources support, or 'unresolved'.\n"
          "Do not guess and do not use memory of the game: only what the sources show.\n")
    for e in pick:
        print(f"## {e['id']}  [{e['status']}]  hash {claim_hash(e)}")
        print(e.get("claim") or f"{e.get('speaker')}: {e.get('text')}")
        for a in e.get("alternatives", []):
            print(f"  - alternative: {a['claim']}  ({', '.join(a['sources'])})")
        for sid in e.get("sources", []) + [s for a in e.get("alternatives", []) for s in a["sources"]]:
            s = srcs.get(sid, {})
            print(f"  source {sid}: {s.get('kind')} {s.get('ref', '')} {s.get('date', '')} {s.get('url', '')}".rstrip())
        if e.get("note"):
            print(f"  note: {e['note']}")
        print()
    print(f"Append to {checks_path(spec)} (create it if missing), one entry per fact:\n")
    print('[[checks]]\nfact = "<id>"\nclaim_hash = "<hash above>"\nresult = "ok"   # ok, wrong, unsupported, source-late, or for a conflict: alt-1 / alt-2 / unresolved\n'
          'detail = "<what the source shows, with revid / timestamp / cache line>"\nchecked = "YYYY-MM-DD"\nby = "<model>"')
    if not pick:
        print("\n(nothing left to check)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
