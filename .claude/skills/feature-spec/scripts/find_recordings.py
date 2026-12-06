#!/usr/bin/env python3
"""List candidate YouTube recordings for generated specs (no tokens).

usage: find_recordings.py <spec.toml>... [--per-query 50] [--jobs 1] [--force] [--cookies FILE]

For each spec, searches YouTube for the feature name, drops titles that are clearly another
game version (OSRS, 2007scape, Classic), fetches each remaining video's upload date, and keeps
those uploaded on or before the build date. Writes docs/spec/647/recordings/<spec stem>.tsv:

    upload_date  id  duration_s  channel  window  title

window is "unknown" until someone dates the footage by what is on screen (skill sources-2011):
upload date is not recording date, and footage from before the feature's last change is a lead,
not a source. Video metadata is cached in ~/.cache/majula-spec/yt/.
"""
import concurrent.futures as cf
import json
import pathlib
import re
import subprocess
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[4]
OUT = ROOT / "docs/spec/647/recordings"
CACHE = pathlib.Path.home() / ".cache/majula-spec/yt"
YTDLP = pathlib.Path.home() / "src/rs-majula-refs/bin/yt-dlp"
NOT_2011 = re.compile(r"\b(osrs|old ?school|2007 ?scape|07 ?scape|rs ?classic|runescape classic|rsc|rs3|ironman|"
                      r"20(1[3-9]|2\d))\b", re.I)
COOKIES = []  # ["--cookies", path] when given; the file stays outside the repo
STOP = {"the", "of", "and", "a", "an", "in", "to", "quest", "runescape"}


class RateLimited(Exception):
    pass


def yt(*args):
    r = subprocess.run([str(YTDLP), "--sleep-requests", "2", *COOKIES, *args], capture_output=True, text=True, timeout=300)
    if "429" in r.stderr or "not a bot" in r.stderr:
        raise RateLimited(r.stderr.strip().splitlines()[-1])
    return r.stdout


def search(query, n):
    out = yt("--flat-playlist", "--print", "%(id)s\t%(title)s", f"ytsearch{n}:{query}")
    return [tuple(l.split("\t", 1)) for l in out.splitlines() if "\t" in l]


def meta(vid):
    p = CACHE / f"{vid}.json"
    if p.exists():
        return json.loads(p.read_text())
    out = yt("--skip-download", "--print", "%(upload_date)s\t%(duration)s\t%(channel)s\t%(title)s", "--", vid)
    parts = out.strip().split("\t")
    m = dict(zip(("upload_date", "duration", "channel", "title"), parts)) if len(parts) == 4 else {}
    m["id"] = vid
    if m.get("upload_date"):  # never cache a failed lookup
        CACHE.mkdir(parents=True, exist_ok=True)
        p.write_text(json.dumps(m))
    return m


def words(name):
    return [w for w in re.findall(r"[a-z0-9']+", name.lower()) if w not in STOP and len(w) > 2]


def run(spec, per_query, jobs):
    d = tomllib.loads(spec.read_text())
    name = d["feature"]["name"]
    cutoff = str(d["feature"]["build_date"]).replace("-", "")
    want = words(name) or [name.lower()]
    found = {}
    for q in (f"runescape {name}", f"runescape {name} quest", f"{name} runescape 2010", f"{name} runescape 2011"):
        for vid, title in search(q, per_query):
            t = title.lower()
            if NOT_2011.search(t) or not all(w in t for w in want[:2]):
                continue
            found[vid] = title
    with cf.ThreadPoolExecutor(jobs) as ex:
        metas = list(ex.map(meta, found))
    keep = sorted((m for m in metas if m.get("upload_date", "99999999") <= cutoff), key=lambda m: m["upload_date"])
    OUT.mkdir(parents=True, exist_ok=True)
    rows = ["upload_date\tid\tduration_s\tchannel\twindow\ttitle"]
    for m in keep:
        rows.append("\t".join([m["upload_date"], m["id"], m.get("duration", ""), m.get("channel", ""), "unknown",
                               m.get("title", "").replace("\t", " ")]))
    (OUT / f"{spec.stem}.tsv").write_text("\n".join(rows) + "\n")
    print(f"{spec.stem}: {len(found)} candidates, {len(keep)} uploaded by {cutoff}")
    return len(keep)


def main():
    args = sys.argv[1:]
    per_query = int(args[args.index("--per-query") + 1]) if "--per-query" in args else 50
    jobs = int(args[args.index("--jobs") + 1]) if "--jobs" in args else 1
    if "--cookies" in args:
        COOKIES[:] = ["--cookies", args[args.index("--cookies") + 1]]
    specs = [pathlib.Path(a) for a in args if a.endswith(".toml") and not a.endswith(".checks.toml")]
    if not specs:
        print(__doc__, file=sys.stderr)
        return 1
    total = 0
    for s in specs:
        if (OUT / f"{s.stem}.tsv").exists() and "--force" not in args:
            continue  # already listed; rerun with --force
        try:
            total += run(s, per_query, jobs)
        except RateLimited as e:
            print(f"stopped at {s.stem}: YouTube rate limit ({e}). Rerun later; finished specs are kept.")
            return 3
    print(f"TOTAL {total} recordings across {len(specs)} specs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
