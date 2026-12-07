#!/usr/bin/env python3
"""Run verify_brief briefs through headless `claude -p` and append the checks.

usage: check_specs.py --model haiku|sonnet [--jobs N] [--max-briefs N] [--work DIR] [--add-dir DIR ...] spec.toml ...

Run from the repo root. Uses the Claude subscription (`claude -p`), not an API key. Each checker
gets no MCP servers, no user settings or hooks, and only Read/Grep/Glob over the wiki dump and the
void checkout. Entries already checked with a matching claim hash are skipped, so a rerun resumes.
Blocks that do not parse go to <work>/rejects.toml. Log lines go to stdout as TSV:
spec  brief#  entries  appended  cost_usd  status
"""
import hashlib, os, shutil, tempfile, time, argparse, concurrent.futures as cf, json, re, subprocess, sys, tomllib, threading
from pathlib import Path

VB = ".claude/skills/feature-spec/scripts/verify_brief.py"
SUFFIX = """

IMPORTANT, overriding the line above about appending: do NOT write or edit any file.
Print the [[checks]] entries as TOML in your final answer, one per fact, each with these keys:
fact, claim_hash, result, detail, checked = "{today}", by = "{by}".
Wiki pages: read the "full text" file named under the source (the url cannot be fetched).
Void sources: the code is in {void}; search it with Grep/Glob.
Numbers: before you give result "ok", list every number in the claim (amounts, levels, xp,
prices, ids, revids, coordinates) and find each one in the source. If any number in the claim
differs from the source, the result is "wrong", even when the rest matches; say both numbers.
Print nothing else after them."""
VOID = os.environ.get("VOID_DIR", str(Path.home() / "src/void"))
DUMP = REJECTS = None  # set from --work
BY = {"haiku": "haiku-5.5", "sonnet": "sonnet-5.5"}
lock = threading.Lock()


def fix_quotes(blk):
    """Checkers often quote the source inside detail = "..." without escaping the quotes."""
    def esc(m):
        return m.group(1) + '"' + m.group(2).replace('\\"', '"').replace('"', '\\"') + '"'
    return re.sub(r'^(detail = )"(.*)"$', esc, blk, flags=re.M)


def brief(spec, model):
    p = subprocess.run(["python3", VB, spec, "--model", model, "--dump", DUMP], capture_output=True, text=True)
    m = re.match(r"(\d+) entries", p.stderr.strip() or p.stdout.strip())
    if p.returncode or not m:  # a crashed brief is an error, never "0 entries"
        raise RuntimeError(f"verify_brief failed on {spec} (exit {p.returncode}): {(p.stderr or p.stdout)[-300:]!r}")
    n = int(m.group(1))
    return n, p.stdout


def spec_hashes(spec):
    """fact id -> claim_hash for every entry in the spec, so made-up facts are rejected"""
    ids = {}
    def walk(o):
        if isinstance(o, dict):
            if "id" in o and ("claim" in o or "outcome" in o or "text" in o):
                ids[o["id"]] = hashlib.sha1((o.get("claim") or o.get("outcome") or o.get("text")).encode()).hexdigest()[:10]
            for v in o.values():
                walk(v)
        elif isinstance(o, list):
            for v in o:
                walk(v)
    walk(tomllib.load(open(spec, "rb")))
    return ids


def prune_stale(spec, known):
    """Drop checks whose entry is gone, whose claim changed since (hash differs), or whose outcome is
    now 'unknown': a regenerated spec must not keep verdicts on text it no longer says."""
    side = Path(Path(spec).with_suffix("").as_posix() + ".checks.toml")
    if not side.exists():
        return 0
    head, *blocks = re.split(r"(?m)^(?=\[\[checks\]\])", side.read_text())
    keep = []
    for b in blocks:
        try:
            c = tomllib.loads(b)["checks"][0]
        except (tomllib.TOMLDecodeError, KeyError, IndexError):
            keep.append(b); continue
        if known.get(c.get("fact")) == c.get("claim_hash") and c.get("claim_hash") != UNKNOWN_HASH:
            keep.append(b)
    if len(keep) < len(blocks):
        side.write_text(head + "".join(keep))
    return len(blocks) - len(keep)


UNKNOWN_HASH = hashlib.sha1(b"unknown").hexdigest()[:10]


ORDER = {"conflict", "settled", "single", "gap"}


def wanted_entries(d, model):
    """The entries verify_brief would send to this model, with the spec's sources by id."""
    srcs = {x["id"]: x for x in d.get("sources", [])}
    out = []
    pool = d.get("facts", []) + [i for i in d.get("interactions", []) if i.get("outcome") not in (None, "unknown")]
    if model == "sonnet":
        pool += d.get("dialogue", [])
    for e in pool:
        ids = e.get("sources", []) + [x for a in e.get("alternatives", []) for x in a.get("sources", [])]
        k = {srcs.get(x, {}).get("kind") for x in ids}
        if not k or k == {"cache"} or ("recording" in k) != (model == "sonnet"):
            continue
        if e in d.get("dialogue", []) or e.get("status") in ORDER:
            out.append((e, srcs))
    return out


def entry_key(e, srcs):
    """Same claim, same alternatives and the same sources (by content, not id): the same check."""
    ids = e.get("sources", []) + [x for a in e.get("alternatives", []) for x in a.get("sources", [])]
    return json.dumps([e.get("claim") or e.get("outcome") or e.get("text"), e.get("alternatives", []),
                       sorted(json.dumps(srcs.get(x), sort_keys=True) for x in ids)], sort_keys=True)


def dedupe(specs, model, skip_file):
    """Many facts repeat the same claim from the same sources (Casket (medium) on every medium clue).
    Check one of each: copy a finished check to every unchecked twin (with same_as naming the one
    actually checked), and write the other twins to skip_file so verify_brief leaves them out of
    this run. Returns the number of checks copied."""
    done, todo = {}, []
    for s in specs:
        d = tomllib.load(open(s, "rb"))
        side = sidecar(s)
        blocks = {}
        if side.exists():
            for b in re.split(r"(?m)^(?=\[\[checks\]\])", side.read_text())[1:]:
                try:
                    c = tomllib.loads(b)["checks"][0]
                except (tomllib.TOMLDecodeError, KeyError, IndexError):
                    continue
                blocks[(c.get("fact"), c.get("claim_hash"))] = (b.rstrip(), c)
        for e, srcs in wanted_entries(d, model):
            h = hashlib.sha1((e.get("claim") or e.get("outcome") or e.get("text")).encode()).hexdigest()[:10]
            key = entry_key(e, srcs)
            got = blocks.get((e["id"], h))
            if got:
                done.setdefault(key, (s, e["id"], got[0], got[1]))
            else:
                todo.append((s, e["id"], key))
    copies, skip, owner = {}, [], set()
    for s, fid, key in todo:
        if key in done:
            src_spec, src_fid, b, c = done[key]
            nb = re.sub(r'(?m)^fact = ".*"$', f'fact = "{fid}"', b, count=1)
            nb = re.sub(r'(?m)^same_as = ".*"\n?', "", nb)
            nb += f'\nsame_as = "{c.get("same_as") or Path(src_spec).stem + ":" + src_fid}"'
            copies.setdefault(s, []).append(nb)
        elif key in owner:
            skip.append([str(s), fid])
        else:
            owner.add(key)
    n = 0
    for s, bs in copies.items():
        side = sidecar(s)
        with lock, open(side, "a") as f:
            if side.exists() and side.stat().st_size:
                f.write("\n")
            f.write("\n\n".join(bs) + "\n")
        n += len(bs)
    Path(skip_file).write_text(json.dumps(skip))
    return n


def sidecar(spec):
    return Path(Path(spec).with_suffix("").as_posix() + ".checks.toml")


def rehome(specs):
    """A regen can move a fact to another split file (npcs-01 -> npcs-02). Move its checks along
    when the fact id and claim hash match exactly one other spec in this run, instead of letting
    prune_stale drop them and paying for the same check again. Returns the number moved."""
    known = {s: spec_hashes(s) for s in specs}
    where = {}
    for s, ids in known.items():
        for fid, h in ids.items():
            where.setdefault((fid, h), []).append(s)
    moves = {}
    for s in specs:
        side = sidecar(s)
        if not side.exists():
            continue
        head, *blocks = re.split(r"(?m)^(?=\[\[checks\]\])", side.read_text())
        keep = []
        for b in blocks:
            try:
                c = tomllib.loads(b)["checks"][0]
            except (tomllib.TOMLDecodeError, KeyError, IndexError):
                keep.append(b); continue
            key = (c.get("fact"), c.get("claim_hash"))
            dest = where.get(key, [])
            if known[s].get(key[0]) != key[1] and len(dest) == 1 and dest[0] != s:
                moves.setdefault(dest[0], []).append((key, b))
            else:
                keep.append(b)
        if len(keep) < len(blocks):
            side.write_text(head + "".join(keep))
    n = 0
    for dest, items in moves.items():
        side = sidecar(dest)
        have = set()
        if side.exists():
            for b in re.split(r"(?m)^(?=\[\[checks\]\])", side.read_text())[1:]:
                try:
                    c = tomllib.loads(b)["checks"][0]
                    have.add((c.get("fact"), c.get("claim_hash")))
                except (tomllib.TOMLDecodeError, KeyError, IndexError):
                    pass
        add = [b if b.endswith("\n") else b + "\n" for key, b in items if key not in have]
        if add:
            with open(side, "a") as f:
                if side.stat().st_size and not side.read_text().endswith("\n"):
                    f.write("\n")
                f.write("".join(add))
            n += len(add)
    return n


def run_one(spec, model, today, max_briefs):
    out, k = [], 0
    known = spec_hashes(spec)
    gone = prune_stale(spec, known)
    if gone:
        out.append(f"{spec}\t-\t0\t0\t0\tpruned {gone} stale checks")
    while k < max_briefs:
        try:
            n, text = brief(spec, model)
        except RuntimeError as err:
            out.append(f"{spec}\t-\t0\t0\t0\tbrief-error: {err}")
            break
        if n == 0:
            out.append(f"{spec}\t-\t0\t0\t0\tdone")
            break
        k += 1
        prompt = text + SUFFIX.format(today=today, by=BY[model], void=VOID)
        for wait in (0, 30, 60, 120, 240):  # the CLI vanishes for a moment while it self-updates
            time.sleep(wait)
            exe = shutil.which("claude")
            if exe:
                break
        if not exe:
            out.append(f"{spec}\t{k}\t{n}\t0\t0\tcli-missing")
            break
        p = subprocess.run(
            [exe, "-p", "--model", model, "--output-format", "json", "--no-session-persistence",
             # no MCP servers, no user hooks or settings, and only the three read tools
             "--strict-mcp-config", "--setting-sources", "", "--tools", "Read,Grep,Glob",
             "--add-dir", DUMP, VOID, *EXTRA, "--allowedTools", "Read", "Grep", "Glob"],
            input=prompt, capture_output=True, text=True, timeout=1800)
        try:
            j = json.loads(p.stdout)
        except json.JSONDecodeError:
            out.append(f"{spec}\t{k}\t{n}\t0\t0\tcli-error: {(p.stderr or p.stdout)[:200]!r}")
            break
        cost = j.get("total_cost_usd", 0)
        res = j.get("result", "") or ""
        i = res.find("[[checks]]")
        body = res[i:] if i >= 0 else ""
        body = re.sub(r"```\w*", "", body).strip()
        good, bad = [], []
        for blk in ("[[checks]]" + x for x in body.split("[[checks]]") if x.strip()):
            blk = fix_quotes(blk)
            try:
                c = tomllib.loads(blk)["checks"][0]
            except (tomllib.TOMLDecodeError, KeyError, IndexError):
                bad.append(blk); continue
            for key, val in (("checked", today), ("by", BY[model])):  # the model often leaves these two out
                if not c.get(key):
                    c[key] = val
                    blk = blk.rstrip() + f'\n{key} = "{val}"'
            if c.get("fact") not in known:  # the model sometimes writes the table name ("interaction") for the id, or adds words to it
                same = [f for f, h in known.items() if h == c.get("claim_hash")]
                if len(same) > 1:  # a shared claim (the generic Attack text): only this brief's facts
                    same = [f for f in same if re.search(rf"(?<![\w-]){re.escape(f)}(?![\w-])", text)]
                if len(same) > 1:  # "<id> (cache: Attack option)": the id the model started from
                    same = [f for f in same if str(c.get("fact", "")).startswith(f)]
                if len(same) == 1:
                    blk = re.sub(r'(?m)^fact = ".*"$', f'fact = "{same[0]}"', blk, count=1)
                    c["fact"] = same[0]
            ok = all(c.get(x) for x in ("fact", "claim_hash", "result", "checked", "by"))
            ok = ok and known.get(c["fact"]) == c["claim_hash"]  # a real fact, its current claim
            blk = blk.replace(DUMP + "/", "").replace(str(Path.home()), "~")  # no machine paths in the repo
            (good if ok else bad).append(blk.rstrip())
        if bad:
            with lock, open(REJECTS, "a") as f:
                f.write(f"# {spec}\n" + "\n".join(bad) + "\n\n")
        if not good:
            out.append(f"{spec}\t{k}\t{n}\t0\t{cost:.4f}\tno-checks ({len(bad)} rejected): {res[:150]!r}")
            break
        side = Path(spec).with_suffix("").as_posix() + ".checks.toml"
        with lock, open(side, "a") as f:
            if Path(side).stat().st_size:
                f.write("\n")
            f.write("\n\n".join(good) + "\n")
        out.append(f"{spec}\t{k}\t{n}\t{len(good)}\t{cost:.4f}\tok")
        if len(good) < n:
            out.append(f"{spec}\t{k}\t{n}\t{len(good)}\t0\tshort: stopping this spec")
            break
    return out


def main():
    global DUMP, REJECTS, EXTRA
    ap = argparse.ArgumentParser()
    ap.add_argument("--model", required=True, choices=BY)
    ap.add_argument("--jobs", type=int, default=3)
    ap.add_argument("--max-briefs", type=int, default=50)
    ap.add_argument("--today", default=time.strftime("%Y-%m-%d"))
    ap.add_argument("--work", help="folder for the wiki dump and rejects.toml (default: a new temp folder)")
    ap.add_argument("--add-dir", action="append", default=[], help="another folder the checker may read (recording frames)")
    ap.add_argument("--prune-only", action="store_true", help="only drop stale checks, ask no model")
    ap.add_argument("specs", nargs="+")
    a = ap.parse_args()
    moved = rehome(a.specs)
    if moved:
        print(f"# moved {moved} checks to the split file their fact now lives in", file=sys.stderr)
    if a.prune_only:
        for s in a.specs:
            print(f"{s}\t{prune_stale(s, spec_hashes(s))} pruned")
        return
    work = Path(a.work or tempfile.mkdtemp(prefix="check-specs-"))
    DUMP, REJECTS, EXTRA = str(work / "wiki-dump"), str(work / "rejects.toml"), a.add_dir
    Path(DUMP).mkdir(parents=True, exist_ok=True)
    print(f"# work folder {work}", file=sys.stderr)
    skip_file = work / "skip.json"
    os.environ["VERIFY_SKIP"] = str(skip_file)

    def copy_twins():
        copied = dedupe(a.specs, a.model, skip_file)
        print(f"# copied {copied} checks to facts with the same claim and sources; "
              f"{len(json.loads(skip_file.read_text()))} twins wait for theirs", file=sys.stderr)
    copy_twins()
    with cf.ThreadPoolExecutor(a.jobs) as ex:
        futs = [ex.submit(run_one, s, a.model, a.today, a.max_briefs) for s in a.specs]
        for fu in cf.as_completed(futs):
            try:
                res = fu.result()
            except Exception as e:  # one spec's failure must not stop the others
                res = [f"?\t-\t0\t0\t0\terror: {e!r}"]
            for line in res:
                print(line, flush=True)
    copy_twins()


if __name__ == "__main__":
    main()
