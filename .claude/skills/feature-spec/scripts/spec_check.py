#!/usr/bin/env python3
"""Check a 647 feature spec (docs/spec/647/**/*.toml) against the feature-spec rules.

usage: spec_check.py [spec.toml ...]     check the named specs (default: every spec)
       spec_check.py --hook              PostToolUse hook: reads the hook JSON on stdin and
                                         checks the edited file if it is a spec
Exit 0 = pass, 2 = rule broken (the hook shows stderr to the agent), 1 = bad usage.
"""
import hashlib
import re
import json
import pathlib
import sys
import tomllib

ROOT = pathlib.Path(__file__).resolve().parents[4]
SPEC_DIR = ROOT / "docs/spec/647"
UNPACK = ROOT / "content/647/scripts/_unpack"
CUTOFF = "2011-05-23"

KINDS = {"cache", "recording", "wiki", "wayback", "runehq", "devblog", "forum", "void", "289"}
DATED = {"recording", "wiki", "wayback", "runehq", "devblog", "forum"}  # must be on/before the cutoff
UNDATED = {"cache", "void", "289"}
STATUSES = {"settled", "single", "gap", "conflict", "unknown"}
SECTIONS = {"requirements", "steps", "dialogue", "varps", "items", "npcs", "locs", "spawns",
            "messages", "interfaces", "rewards", "journal", "other",
            # added for the all-features programme (docs/spec/647/PLAN.md)
            "identity", "stats", "bonuses", "combat", "animations", "graphics", "sounds", "timing",
            "drops", "stock", "spells", "runes", "xp", "levels", "areas", "music", "edge_cases",
            "persistence", "links", "options", "chat", "world"}
CACHE_FILES = {"obj", "npc", "loc", "varp", "varbit", "varpbit", "quest", "enum", "struct", "param",
               "inv", "seq", "spotanim", "dbrow", "dbtable", "area", "bas", "hunt", "mel", "idk",
               "varc", "vars", "varclan", "varclansetting", "controller", "cursor", "hitmark",
               "if3", "mesanim", "quickchatphrase", "quickchatcat", "flo", "flu", "msi", "wma", "cs2"}
# Categories a spec may have ([feature] category). See docs/spec/647/PLAN.md.
CATEGORIES = {"quest", "item", "npc", "loc", "spell", "skill", "interface", "shop", "system",
              "minigame", "area", "world", "music", "emote", "prayer", "combat", "transport", "random_event",
              "activity", "task", "holiday"}
_CACHE_TEXT = {}


def source_weight(src):
    """What one source can do on its own: 'top', 'dated', 'gap' or 'none'."""
    kind = src["kind"]
    if kind == "cache":
        return "top"
    if kind == "recording":
        return "top" if src.get("ref", "unknown") != "unknown" else "dated"
    if kind in DATED:
        return "dated"
    return "gap"


def expected_status(srcs):
    """The status the consensus rule allows for a list of sources."""
    if not srcs:
        return "unknown"
    weights = [source_weight(s) for s in srcs]
    if "top" in weights:
        return "settled"
    dated_kinds = {s["kind"] for s in srcs if source_weight(s) == "dated"}
    if len(dated_kinds) >= 2:
        return "settled"
    if dated_kinds:
        return "single"
    return "gap"


def check_cache_ref(ref):
    """ref is '<file>:<key>', e.g. 'obj:cook_egg'. The key must exist in _unpack/all.<file>."""
    if ":" not in ref:
        return f"cache ref '{ref}' is not '<file>:<key>'"
    f, key = ref.split(":", 1)
    if f == "interface":  # content/647/interfaces/<name>.if3
        return None if (ROOT / "content/647/interfaces" / f"{key}.if3").exists() else f"cache ref '{ref}': no content/647/interfaces/{key}.if3"
    if f not in CACHE_FILES:
        return f"cache ref '{ref}': unknown cache file '{f}'"
    if f == "if3":  # if3:<interface>:<component>, checked against content/647/interfaces/<interface>.if3
        iface, _, comp = key.partition(":")
        ip = ROOT / "content/647/interfaces" / f"{iface}.if3"
        if not ip.exists():
            return f"cache ref '{ref}': {ip.relative_to(ROOT)} missing"
        if comp and f"[{comp}]" not in _CACHE_TEXT.setdefault(ip, ip.read_text(errors="replace")):
            return f"cache ref '{ref}': [{comp}] not in {ip.relative_to(ROOT)}"
        return None
    path = UNPACK / f"all.{f}"
    if not path.exists():
        return None  # the file isn't unpacked in this tree; nothing to check against
    if f not in _CACHE_TEXT:
        _CACHE_TEXT[f] = set(re.findall(r"^\[([^\]]+)\]", path.read_text(errors="replace"), re.M))
    if key not in _CACHE_TEXT[f]:
        return f"cache ref '{ref}': [{key}] not in {path.relative_to(ROOT)}"
    return None


def check_impl(impl):
    """impl is 'path' or 'path:line', relative to the repo root."""
    path, _, line = impl.partition(":")
    p = ROOT / path
    if not p.exists():
        return f"impl '{impl}': file missing"
    if line:
        if not line.isdigit():
            return f"impl '{impl}': line is not a number"
        if int(line) > sum(1 for _ in p.open(errors="replace")):
            return f"impl '{impl}': past end of file"
    return None


def check(path):
    errs, warns = [], []
    try:
        spec = tomllib.loads(path.read_text())
    except tomllib.TOMLDecodeError as e:
        return [f"TOML: {e}"], [], {}
    feat = spec.get("feature", {})
    for k in ("id", "name", "category", "members", "build_date", "status"):
        if k not in feat:
            errs.append(f"[feature] missing '{k}'")
    cutoff = feat.get("build_date", CUTOFF)
    if feat.get("category") and feat["category"] not in CATEGORIES:
        errs.append(f"[feature] category '{feat['category']}' not one of {sorted(CATEGORIES)}")

    sources = {}
    for s in spec.get("sources", []):
        sid = s.get("id")
        if not sid:
            errs.append("a [[sources]] entry has no id")
            continue
        if sid in sources:
            errs.append(f"source '{sid}' defined twice")
        sources[sid] = s
        kind = s.get("kind")
        if kind not in KINDS:
            errs.append(f"source '{sid}': kind '{kind}' not one of {sorted(KINDS)}")
            continue
        if not s.get("ref"):
            errs.append(f"source '{sid}': no ref")
        if kind in DATED:
            d = s.get("date", "")
            if not d:
                errs.append(f"source '{sid}': {kind} needs a date")
            elif str(d)[:10] > cutoff and not s.get("date_ok"):
                errs.append(f"source '{sid}': dated {d}, after {cutoff} (set date_ok = \"<why>\" if it still shows {cutoff})")
        if kind == "cache":
            e = check_cache_ref(s.get("ref", ""))
            if e:
                errs.append(f"source '{sid}': {e}")
        if kind == "recording" and s.get("ref", "unknown") == "unknown":
            warns.append(f"source '{sid}': recording with unknown video id; it can't settle anything")
        if kind in ("void", "289") and not s.get("ref"):
            errs.append(f"source '{sid}': give the file path in ref")

    counts = {k: 0 for k in STATUSES}
    used = set()
    ids = set()

    def check_entry(where, e):
        eid = e.get("id")
        if not eid:
            errs.append(f"{where}: entry without id")
            return
        if eid in ids:
            errs.append(f"{where} '{eid}': id used twice")
        ids.add(eid)
        status = e.get("status")
        if status not in STATUSES:
            errs.append(f"{where} '{eid}': status '{status}' not one of {sorted(STATUSES)}")
            return
        counts[status] += 1
        srcs = []
        for sid in e.get("sources", []):
            used.add(sid)
            if sid not in sources:
                errs.append(f"{where} '{eid}': source '{sid}' not in [[sources]]")
            else:
                srcs.append(sources[sid])
        if e.get("impl") and not str(e["impl"]).startswith("IMPL"):
            err = check_impl(e["impl"])
            if err:
                errs.append(f"{where} '{eid}': {err}")
        if status == "conflict":
            alts = e.get("alternatives", [])
            if len(alts) < 2:
                errs.append(f"{where} '{eid}': a conflict needs 2+ [[...alternatives]] (claim + sources)")
            for a in alts:
                if not a.get("claim") or not a.get("sources"):
                    errs.append(f"{where} '{eid}': an alternative needs claim and sources")
                for sid in a.get("sources", []):
                    used.add(sid)
                    if sid not in sources:
                        errs.append(f"{where} '{eid}': alternative source '{sid}' not in [[sources]]")
            return
        if status == "unknown":
            if srcs:
                errs.append(f"{where} '{eid}': 'unknown' but has sources (use the status they give)")
            if not e.get("needs"):
                errs.append(f"{where} '{eid}': 'unknown' must say what would settle it in needs")
            return
        want = expected_status(srcs)
        if want != status:
            errs.append(f"{where} '{eid}': status '{status}' but its sources give '{want}'")
        if where == "fact" and status in ("single", "gap") and not e.get("needs"):
            warns.append(f"{where} '{eid}': {status}; say in needs what would settle it")

    for f in spec.get("facts", []):
        if f.get("section") not in SECTIONS:
            errs.append(f"fact '{f.get('id')}': section '{f.get('section')}' not one of {sorted(SECTIONS)}")
        if not f.get("claim"):
            errs.append(f"fact '{f.get('id')}': no claim")
        check_entry("fact", f)
    for d in spec.get("dialogue", []):
        for k in ("speaker", "text", "branch"):
            if k not in d:
                errs.append(f"dialogue '{d.get('id')}': missing '{k}'")
        check_entry("dialogue", d)

    # [[interactions]]: one entry per thing a player can do (a click, an op, a use-on pair, a
    # command, a chat option) and per condition branch: what 2011 did, and where our code does it.
    for i in spec.get("interactions", []):
        for k in ("element", "action", "outcome"):
            if not i.get(k):
                errs.append(f"interaction '{i.get('id')}': missing '{k}'")
        if not i.get("impl") and not i.get("impl_gap"):
            errs.append(f"interaction '{i.get('id')}': give impl (path:line of the handler) or impl_gap (why none)")
        check_entry("interaction", i)
    counts["interactions"] = len(spec.get("interactions", []))
    counts["impl_gap"] = sum(1 for i in spec.get("interactions", []) if i.get("impl_gap")) + \
        sum(1 for f in spec.get("facts", []) if "IMPL GAP" in str(f.get("note", "")) + str(f.get("impl", "")))
    counts["impl_bug"] = sum(1 for e in spec.get("facts", []) + spec.get("interactions", []) if "IMPL BUG" in str(e.get("note", "")))

    for sid in sources:
        if sid not in used:
            warns.append(f"source '{sid}' is not used by any entry")

    # verification sidecar: <name>.checks.toml, written by verifier agents (verify_brief.py)
    cp = path.with_name(path.stem + ".checks.toml")
    if cp.exists():
        entries = {e["id"]: e for e in spec.get("facts", []) + spec.get("dialogue", []) + spec.get("interactions", []) if e.get("id")}
        try:
            checks = tomllib.loads(cp.read_text()).get("checks", [])
        except tomllib.TOMLDecodeError as e:
            errs.append(f"{cp.name}: TOML: {e}")
            checks = []
        res = {"ok": 0, "bad": 0, "stale": 0}
        for c in checks:
            e = entries.get(c.get("fact"))
            if e is None:
                errs.append(f"{cp.name}: check for unknown fact '{c.get('fact')}'")
                continue
            for k in ("claim_hash", "result", "checked", "by"):
                if not c.get(k):
                    errs.append(f"{cp.name}: check '{c.get('fact')}' missing '{k}'")
            text = e.get("claim") or e.get("text") or e.get("outcome", "")
            if c.get("claim_hash") != hashlib.sha1(text.encode()).hexdigest()[:10]:
                res["stale"] += 1
            elif c.get("result") == "ok" or str(c.get("result", "")).startswith("alt-"):
                res["ok"] += 1
            else:
                res["bad"] += 1
                warns.append(f"check '{c.get('fact')}': {c.get('result')}: {c.get('detail', '')}")
        counts["checked"] = f"{res['ok']} ok/{res['bad']} bad/{res['stale']} stale"
    return errs, warns, counts


def main():
    args = sys.argv[1:]
    if args == ["--hook"]:
        try:
            data = json.load(sys.stdin)
        except json.JSONDecodeError:
            return 0
        fp = (data.get("tool_input") or {}).get("file_path", "")
        p = pathlib.Path(fp)
        try:
            p.resolve().relative_to(SPEC_DIR)
        except ValueError:
            return 0
        if p.suffix != ".toml":
            return 0
        if p.name.endswith(".checks.toml"):
            p = p.with_name(p.name.removesuffix(".checks.toml") + ".toml")
        paths = [p]
    elif args and args[0].startswith("-"):
        print(__doc__, file=sys.stderr)
        return 1
    else:
        paths = [pathlib.Path(a) for a in args] or sorted(x for x in SPEC_DIR.rglob("*.toml") if not x.name.endswith(".checks.toml"))

    failed = False
    for p in paths:
        errs, warns, counts = check(p)
        total = sum(counts.get(k, 0) for k in STATUSES)
        shown = p.resolve().relative_to(ROOT) if p.resolve().is_relative_to(ROOT) else p
        summary = " ".join(f"{k}={counts[k]}" for k in ("settled", "single", "gap", "conflict", "unknown", "interactions", "impl_gap", "impl_bug", "checked") if k in counts and counts[k] != 0)
        print(f"{shown}: {total} entries  {summary}  errors={len(errs)} warnings={len(warns)}",
              file=sys.stderr if errs else sys.stdout)
        for w in warns:
            print(f"  warn: {w}")
        for e in errs:
            print(f"  ERROR: {e}", file=sys.stderr)
        failed |= bool(errs)
    return 2 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
