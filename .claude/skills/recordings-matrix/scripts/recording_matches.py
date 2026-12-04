#!/usr/bin/env python3
"""Save which spec dialogue lines a matrix run saw, for gen_spec.py to cite (no tokens).

usage: recording_matches.py <work dir> <spec stem> [--min 0.80]
Reads <work dir>/canon.tsv and out/states.tsv (from matrix.sh), writes
docs/spec/647/recordings/matches/<spec stem>.tsv:

    speaker  text  video_id  upload_date  seconds  score

One row per line per video: the first time it shows with the best score. Keyed by text, not by
dialogue id, because ids move when lines are added. Video folders are named <upload_date>_<id>.
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parents[4]


def main():
    a = sys.argv[1:]
    if len(a) < 2:
        sys.exit(__doc__)
    work, stem = pathlib.Path(a[0]), a[1]
    minimum = float(a[a.index("--min") + 1]) if "--min" in a else 0.80
    canon = {}
    for line in open(work / "canon.tsv", encoding="utf-8"):
        cid, kind, who, text = line.rstrip("\n").split("\t", 3)
        canon[cid] = (who, text)
    best = {}
    for line in open(work / "out/states.tsv", encoding="utf-8"):
        label, t, cid, s, _ = line.rstrip("\n").split("\t", 4)
        if cid not in canon or float(s) < minimum:
            continue
        key = (cid, label)
        if key not in best or float(s) > best[key][1]:
            best[key] = (float(t), float(s))
    rows = ["speaker\ttext\tvideo_id\tupload_date\tseconds\tscore"]
    for (cid, label), (t, s) in sorted(best.items()):
        date, vid = label.split("_", 1)
        who, text = canon[cid]
        rows.append(f"{who}\t{text}\t{vid}\t{date[:4]}-{date[4:6]}-{date[6:]}\t{t:.0f}\t{s:.2f}")
    out = ROOT / "docs/spec/647/recordings/matches" / f"{stem}.tsv"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(rows) + "\n")
    print(f"{stem}: {len(rows) - 1} line sightings, {len({k[0] for k in best})} lines -> {out.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
