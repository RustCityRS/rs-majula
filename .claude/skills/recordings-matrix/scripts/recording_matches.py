#!/usr/bin/env python3
"""Save which spec dialogue lines a matrix run saw, for gen_spec.py to cite (no tokens).

usage: recording_matches.py <work dir> <spec stem> [--min 0.80]
Reads <work dir>/canon.tsv and out/states.tsv (from matrix.sh), writes
(a canon row vNNN is another wording of spec line dNNN, and v<id> of <id>; its sightings count for that line)
docs/spec/647/recordings/matches/<spec stem>.tsv:

    speaker  text  video_id  upload_date  seconds  score  seen  read

One row per line per video: the frame with the best OCR score. Keyed by text, not by dialogue id,
because ids move when lines are added. Video folders are named <upload_date>_<id>.
seen is the text the video shows, and read says how its exact form was settled:
  ocr   - only matched; seen is the spec text, its ending unchecked
  font  - out/endings.tsv (font_check.py) read the ending
  eye   - <work>/reads.tsv, written by a person looking at the crop: label<TAB>id<TAB>seen text
          (an eye read also keeps a sighting whose OCR score is under --min)
          seen text "-" drops the sighting: the frame OCR matched shows another line
gen_spec.py cites a video for a line only when seen equals the spec text, else makes a conflict.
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
    def base_of(cid):
        """vNNN is another wording of dNNN; v<id> (e.g. vcook-014) is another wording of <id>."""
        if not cid.startswith("v"):
            return None
        return next((b for b in ("d" + cid[1:], cid[1:]) if b in canon), None)

    best, low = {}, {}
    for line in open(work / "out/states.tsv", encoding="utf-8"):
        label, t, cid, s, _ = line.rstrip("\n").split("\t", 4)
        if cid not in canon:
            continue
        # vNNN rows in canon.tsv are another wording of spec line dNNN (seen in some video)
        variant = None
        if base_of(cid):
            cid, variant = base_of(cid), canon[cid][1]
        key = (cid, label)
        pick = best if float(s) >= minimum else low
        if key not in pick or float(s) > pick[key][1]:
            pick[key] = (float(t), float(s), variant)
    seen = {}
    if (work / "out/endings.tsv").exists():
        for line in open(work / "out/endings.tsv", encoding="utf-8"):
            label, t, cid, _, ending, _, text = line.rstrip("\n").split("\t")
            if base_of(cid):
                cid = base_of(cid)
            if ending != "?" and (cid, label) in best and abs(best[(cid, label)][0] - float(t)) < 0.01:
                seen[(cid, label)] = (text, "font")
    if (work / "reads.tsv").exists():
        for line in open(work / "reads.tsv", encoding="utf-8"):
            if line.strip() and not line.startswith("#"):
                label, cid, text = line.rstrip("\n").split("\t")
                if text == "-":
                    # a person looked: the frame OCR matched is not this line
                    best.pop((cid, label), None)
                    low.pop((cid, label), None)
                    continue
                seen[(cid, label)] = (text, "eye")
                # a person read this frame, so a low OCR score no longer hides the sighting
                if (cid, label) not in best and (cid, label) in low:
                    best[(cid, label)] = low[(cid, label)]
    rows = ["speaker\ttext\tvideo_id\tupload_date\tseconds\tscore\tseen\tread"]
    for (cid, label), (t, s, variant) in sorted(best.items()):
        date, vid = label.split("_", 1)
        who, text = canon[cid]
        st, how = seen.get((cid, label), (variant or text, "ocr"))
        rows.append(f"{who}\t{text}\t{vid}\t{date[:4]}-{date[4:6]}-{date[6:8]}\t{t:.0f}\t{s:.2f}\t{st}\t{how}")
    out = ROOT / "docs/spec/647/recordings/matches" / f"{stem}.tsv"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(rows) + "\n")
    print(f"{stem}: {len(rows) - 1} line sightings, {len({k[0] for k in best})} lines -> {out.relative_to(ROOT)}")
    for r in rows[1:]:
        f = r.split("\t")
        if f[6] != f[1]:
            print(f"  differs ({f[7]}): {f[2]} {f[4]}s shows {f[6]!r}")


if __name__ == "__main__":
    main()
