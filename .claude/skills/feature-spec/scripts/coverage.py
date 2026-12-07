#!/usr/bin/env python3
"""Coverage counts for the 647 spec programme (docs/spec/647/PLAN.md section 7).

Prints one line per category folder under docs/spec/647: spec files, facts by status,
interactions, impl / impl_gap / impl_bug, open unknowns and conflicts, and how many
non-cache facts have a check in <name>.checks.toml. A category is green when it has
no conflict, every unknown says what would settle it, and every non-cache fact is checked.

  python3 coverage.py            # table
  python3 coverage.py --gaps     # also list the impl_gap kinds per category (top 10)
"""
import collections
import pathlib
import re
import sys
import tomllib

SPEC = pathlib.Path(__file__).resolve().parents[4] / "docs/spec/647"
STATUSES = ("settled", "single", "gap", "conflict", "unknown")


def gap_kind(s):
    s = re.sub(r"\[[^\]]*\]", "[..]", s)
    s = re.sub(r"\b\d+\b", "N", s)
    return s[:70]


def main():
    want_gaps = "--gaps" in sys.argv
    rows, total = [], collections.Counter()
    for cat in sorted(p for p in SPEC.iterdir() if p.is_dir()):
        c, gaps = collections.Counter(), collections.Counter()
        for f in sorted(cat.rglob("*.toml")):
            if f.name.endswith(".checks.toml"):
                continue
            try:
                d = tomllib.loads(f.read_text())
            except tomllib.TOMLDecodeError as e:
                c["bad_toml"] += 1
                print(f"bad toml {f}: {e}", file=sys.stderr)
                continue
            c["files"] += 1
            checked = set()
            ck = f.with_name(f.stem + ".checks.toml")
            if ck.exists():
                try:
                    cd = tomllib.loads(ck.read_text())
                    for v in cd.values():
                        if isinstance(v, list):
                            checked.update(x.get("id") or x.get("fact") for x in v if isinstance(x, dict))
                except tomllib.TOMLDecodeError:
                    c["bad_toml"] += 1
            cache_src = {s["id"] for s in d.get("sources", []) if s.get("kind") == "cache"}
            for e in d.get("facts", []) + d.get("interactions", []):
                st = e.get("status", "unknown")
                c[st] += 1
                if st == "unknown" and not e.get("needs"):
                    c["unknown_no_needs"] += 1
                srcs = set(e.get("sources", []))
                if st != "unknown" and not (srcs and srcs <= cache_src):
                    c["noncache"] += 1
                    if e.get("id") in checked:
                        c["checked"] += 1
            for i in d.get("interactions", []):
                c["interactions"] += 1
                if i.get("impl_gap"):
                    c["impl_gap"] += 1
                    gaps[gap_kind(i["impl_gap"])] += 1
                elif i.get("impl"):
                    c["impl"] += 1
                if i.get("impl_bug"):
                    c["impl_bug"] += 1
        if not c["files"]:
            continue
        green = (not c["conflict"] and not c["unknown_no_needs"] and not c["bad_toml"]
                 and c["checked"] == c["noncache"])
        rows.append((cat.name, c, green, gaps))
        total.update(c)
    cols = ["files", *STATUSES, "interactions", "impl", "impl_gap", "impl_bug", "checked", "noncache"]
    print(f"{'category':14}" + "".join(f"{k[:9]:>10}" for k in cols) + "  green")
    for name, c, green, _ in rows:
        print(f"{name:14}" + "".join(f"{c[k]:>10}" for k in cols) + ("  yes" if green else "  no"))
    print(f"{'TOTAL':14}" + "".join(f"{total[k]:>10}" for k in cols)
          + ("  yes" if rows and all(g for *_, g, _ in rows) else "  no"))
    if want_gaps:
        for name, _, _, gaps in rows:
            if gaps:
                print(f"\n{name}: top impl_gap kinds")
                for k, n in gaps.most_common(10):
                    print(f"  {n:6}  {k}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
