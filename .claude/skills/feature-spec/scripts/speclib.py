#!/usr/bin/env python3
"""Shared helpers for the 647 spec generators (docs/spec/647/PLAN.md).

  cache(kind)            -> {key: Block}   parsed content/647/scripts/_unpack/all.<kind>
  handlers()             -> Handlers       every RuneScript trigger in content/647/scripts
  Handlers.find(trigger, subject, category=None) -> "path:line" or None
                            the script that runs for [trigger,subject], falling back to
                            [trigger,_category] and then the default [trigger,_]
  engine_refs(word)      -> ["path:line", ...]  Rust lines in rs-engine that mention word
  toml_str(s)            -> a TOML basic string
  SpecWriter             -> builds one spec file (feature, sources, facts, interactions)

Run it directly for a self-test: python3 speclib.py
"""
import collections
import pathlib
import re
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[3]
C647 = ROOT / "content/647"
SCRIPTS = C647 / "scripts"
UNPACK = SCRIPTS / "_unpack"
SPEC = ROOT / "docs/spec/647"
CUTOFF = "2011-05-23"


class Block:
    """One [key] block of an all.<kind> file. Repeated fields (param=, op=) keep every value."""
    __slots__ = ("key", "fields", "line")

    def __init__(self, key, line):
        self.key, self.line, self.fields = key, line, collections.defaultdict(list)

    def get(self, name, default=None):
        v = self.fields.get(name)
        return v[0] if v else default

    def all(self, name):
        return self.fields.get(name, [])

    def params(self):
        out = {}
        for p in self.all("param"):
            k, _, v = p.partition(",")
            out[k] = v
        return out

    def ops(self, prefix="op"):
        """{1: 'Talk-to', ...} from op1=..op5= (or iop1=.. for held objs)."""
        out = {}
        for n in range(1, 11):
            v = self.get(f"{prefix}{n}")
            if v and v.lower() != "hidden":
                out[n] = v
        return out


_CACHE = {}


def cache(kind):
    if kind not in _CACHE:
        blocks, cur = {}, None
        path = UNPACK / f"all.{kind}"
        for n, line in enumerate(path.read_text(errors="replace").splitlines(), 1):
            if line.startswith("[") and line.rstrip().endswith("]"):
                cur = Block(line.strip()[1:-1], n)
                blocks[cur.key] = cur
            elif cur is not None and "=" in line:
                k, _, v = line.partition("=")
                cur.fields[k.strip()].append(v.strip())
        _CACHE[kind] = blocks
    return _CACHE[kind]


def cache_ref(kind, key):
    """'path:line' of a cache block, for impl-style pointers."""
    b = cache(kind).get(key)
    return f"content/647/scripts/_unpack/all.{kind}:{b.line}" if b else None


HEADER = re.compile(r"^\[([a-z_0-9]+),([^\]]+)\]")


class Handlers:
    def __init__(self):
        self.idx = {}
        for p in sorted(SCRIPTS.rglob("*.rs2")):
            if "/_unpack/" in str(p):
                continue
            rel = p.relative_to(ROOT)
            for n, line in enumerate(p.read_text(errors="replace").splitlines(), 1):
                m = HEADER.match(line)
                if m:
                    self.idx.setdefault((m.group(1), m.group(2)), f"{rel}:{n}")

    def find(self, trigger, subject, category=None):
        for s in (subject, f"_{category}" if category else None, "_"):
            if s and (trigger, s) in self.idx:
                return self.idx[(trigger, s)]
        return None

    def exact(self, trigger, subject):
        return self.idx.get((trigger, subject))

    def by_trigger(self, trigger):
        return {s: v for (t, s), v in self.idx.items() if t == trigger}


_H = None


def handlers():
    global _H
    if _H is None:
        _H = Handlers()
    return _H


def engine_refs(word, limit=5):
    try:
        out = subprocess.run(["grep", "-rn", "--include=*.rs", "-w", word, str(ROOT / "rs-engine/src")],
                             capture_output=True, text=True, timeout=60).stdout
    except subprocess.TimeoutExpired:
        return []
    refs = []
    for line in out.splitlines()[:limit]:
        path, n, _ = line.split(":", 2)
        refs.append(f"{pathlib.Path(path).relative_to(ROOT)}:{n}")
    return refs


def toml_str(s):
    s = str(s).replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n").replace("\t", "\\t")
    return f'"{s}"'


def _val(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if isinstance(v, (int, float)):
        return str(v)
    if isinstance(v, dict):  # inline table
        return "{ " + ", ".join(f"{k} = {_val(x)}" for k, x in v.items()) + " }"
    if isinstance(v, (list, tuple)):
        return "[" + ", ".join(_val(x) for x in v) + "]"
    return toml_str(v)


class SpecWriter:
    """Collects one spec and writes it. Entry ids must be unique within the file.

    w = SpecWriter("item-weapons-whip", "Whips", "item", members=True, generator="gen_items.py")
    w.source("cache-obj-abyssal_whip", "cache", ref="obj:abyssal_whip")
    w.fact("whip-speed", "combat", "Attack speed 4 ticks.", ["cache-obj-abyssal_whip"], "settled")
    w.interaction("whip-wield", "obj:abyssal_whip", "iop2 Wield", "Equips the whip.", [...], "settled",
                  impl="content/...:12")             # or impl_gap="no [opheld2,abyssal_whip] handler"
    w.write(SPEC / "items/whips.toml")
    """

    def __init__(self, fid, name, category, members, generator, **extra):
        self.feature = dict(id=fid, name=name, category=category, members=members,
                            build_date=CUTOFF, status="generated", **extra)
        self.generator = generator
        self.sources, self.facts, self.interactions, self._ids, self._sids = [], [], [], set(), set()

    def source(self, sid, kind, **kw):
        if sid in self._sids:
            return sid
        self._sids.add(sid)
        self.sources.append(dict(id=sid, kind=kind, **kw))
        return sid

    def _entry(self, table, eid, **kw):
        base, n = eid, 2
        while eid in self._ids:
            eid, n = f"{base}-{n}", n + 1
        self._ids.add(eid)
        e = {"id": eid}
        e.update({k: v for k, v in kw.items() if v not in (None, "", [])})
        if not kw.get("sources"):
            e["sources"] = []
        table.append(e)
        return eid

    def fact(self, eid, section, claim, sources, status, **kw):
        if status == "unknown" and not kw.get("needs"):
            kw["needs"] = "a 2011 source (wiki revision before 2011-05-23, Wayback, RuneHQ or a dated recording)"
        return self._entry(self.facts, eid, section=section, claim=claim, sources=sources, status=status, **kw)

    def interaction(self, eid, element, action, outcome, sources, status, **kw):
        if status == "unknown" and not kw.get("needs"):
            kw["needs"] = "a 2011 source showing what this action did"
        return self._entry(self.interactions, eid, element=element, action=action, outcome=outcome,
                           sources=sources, status=status, **kw)

    def text(self):
        out = [f"# GENERATED by .claude/skills/feature-spec/scripts/{self.generator}; no fact here is checked yet.",
               "# Verify facts against their sources; record results in <name>.checks.toml, not here.", "",
               "[feature]"]
        out += [f"{k} = {_val(v)}" for k, v in self.feature.items()]
        used = set()
        for e in self.facts + self.interactions:
            used.update(e.get("sources", []))
            for a in e.get("alternatives", []):  # a conflict's sides keep their sources
                used.update(a.get("sources", []))
        for s in self.sources:
            if s["id"] not in used:
                continue
            out += ["", "[[sources]]"] + [f"{k} = {_val(v)}" for k, v in s.items()]
        for table, rows in (("facts", self.facts), ("interactions", self.interactions)):
            for e in rows:
                out += ["", f"[[{table}]]"] + [f"{k} = {_val(v)}" for k, v in e.items() if k != "alternatives"]
                for a in e.get("alternatives", []):  # a conflict's sides: claim, sources, ...
                    out += ["", f"[[{table}.alternatives]]"] + [f"{k} = {_val(v)}" for k, v in a.items()]
        return "\n".join(out) + "\n"

    def write(self, path, force=True):
        path = pathlib.Path(path)
        if path.exists() and not path.read_text().startswith("# GENERATED") and not force:
            return False
        if path.exists() and not path.read_text().startswith("# GENERATED"):
            return False  # hand-written spec: never overwrite
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(self.text())
        return True


if __name__ == "__main__":
    o = cache("obj")
    print("objs", len(o), "whip ops", o["abyssal_whip"].ops("iop"), o["abyssal_whip"].params().get("param_0"))
    h = handlers()
    print("handlers", len(h.idx), "opheld2 whip ->", h.find("opheld2", "abyssal_whip", o["abyssal_whip"].get("category")))
