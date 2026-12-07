#!/usr/bin/env python3
"""Skeleton match for rs-majula 647 NPC anims.

Model skeleton of an NPC = framebase (skeleton/base id stored in each frame file) of the frame
groups used by its bas ready/walk/run seqs (those display correctly). A seq is on base B if all its
animframe groups' frames carry base B. Flags NPC attack/defend/death (etc.) params whose seq base
is not the model base.

Usage:
  skelmatch.py npc <npc id|name>         model skeleton + every seq on that skeleton
  skelmatch.py seq <seq id|name> ...     frame groups + base of seqs
  skelmatch.py base <base id>            every seq on that base
  skelmatch.py scan out.csv              flag all NPC param mismatches
Env MAJULA (default ~/src/rs-majula) picks the checkout.

scan also flags a fighting npc (hitpoints set, or an Attack op) that has no attack/defend/death param:
the scripts then play the param default (human_unarmedpunch / human_unarmed_def / human_death), which
is wrong on any non-human skeleton. Those rows have param "<name> (default)".
Spec rule 2 (docs/spec/647/PLAN.md section 3); gen_npcs.py writes the rows as IMPL BUG notes.
"""
import os, re, struct, sys, csv, collections, pathlib
R = os.path.expanduser(os.environ.get("MAJULA", "~/src/rs-majula")) + "/content/647"
ANIMP = ("attack_anim", "defend_anim", "death_anim", "magicattack_anim", "rangeattack_anim", "spawn_anim")

def pack(name):
    d = {}
    for l in open(f"{R}/pack/{name}.pack"):
        if "=" in l:
            k, v = l.rstrip("\n").split("=", 1); d[int(k)] = v
    return d

def blocks(path):
    cur = None; out = collections.OrderedDict()
    for l in open(path, encoding="utf-8", errors="replace"):
        l = l.rstrip("\n")
        m = re.match(r"^\[(.+)\]$", l)
        if m: cur = m.group(1); out[cur] = []; continue
        if cur and "=" in l and not l.startswith("//"): out[cur].append(l.split("=", 1))
    return out

def split(d):
    chunks = d[-1]
    for n in range(1, 4000):
        tl = chunks * n * 4 + 1
        if tl > len(d): return None
        tab = d[len(d) - tl:-1]; pos = 0; sizes = []; tot = 0; ok = True
        for c in range(chunks):
            acc = 0; row = []
            for f in range(n):
                acc += struct.unpack(">i", tab[pos:pos + 4])[0]; pos += 4
                if acc < 0: ok = False
                row.append(acc); tot += acc
            sizes.append(row)
        if ok and tot == len(d) - tl:
            files = [b""] * n; p = 0
            for c in range(chunks):
                for f in range(n):
                    files[f] += d[p:p + sizes[c][f]]; p += sizes[c][f]
            return files
    return None

_gb = {}
def group_base(g):
    """framebase id of animframe group g: u16 at bytes 1-2 of a frame file (byte 0 is a format flag).
    The group's first frame file starts at offset 0, so the fast path reads bytes 1-2 of the group.
    SKEL_FULL=1 splits every frame file and returns a tuple if a group mixes bases."""
    if g in _gb: return _gb[g]
    p = f"{R}/animations/anim_{g}.anim"; b = None
    if os.path.exists(p):
        d = open(p, "rb").read()
        if os.environ.get("SKEL_FULL"):
            fs = split(d) if d else None
            if fs:
                st = {struct.unpack(">H", f[1:3])[0] for f in fs if len(f) >= 3}
                b = min(st) if len(st) == 1 else (tuple(sorted(st)) if st else None)
        elif len(d) >= 3:
            b = struct.unpack(">H", d[1:3])[0]
    _gb[g] = b; return b

class Data:
    def __init__(self):
        self.seqid = {v: k for k, v in pack("seq").items()}; self.seqname = pack("seq")
        self.npcname = pack("npc"); self.npcid = {v: k for k, v in self.npcname.items()}
        self.seqs = blocks(f"{R}/scripts/_unpack/all.seq")
        self.bas = blocks(f"{R}/scripts/_unpack/all.bas")
        self.npcs = blocks(f"{R}/scripts/_unpack/all.npc"); self._sb = {}
    def seq_groups(self, s):
        gs = set()
        for k, v in self.seqs.get(s, []):
            m = re.match(r"animframe_(\d+)_\d+", v)
            if k.startswith("frame") and m: gs.add(int(m.group(1)))
        return gs
    def seq_base(self, s):
        if s in self._sb: return self._sb[s]
        self._sb[s] = r = self._seq_base(s); return r
    def _seq_base(self, s):
        bs = {group_base(g) for g in self.seq_groups(s)}
        bs.discard(None)
        return min(bs) if len(bs) == 1 else (tuple(sorted(bs, key=str)) if bs else None)
    def npc(self, n):
        kv = self.npcs.get(n, [])
        d = collections.defaultdict(list)
        for k, v in kv: d[k].append(v)
        return d
    def model_base(self, n):
        d = self.npc(n); bas = d.get("bas", [None])[0]
        if not bas: return None, None
        c = collections.Counter()
        for k, v in self.bas.get(bas, []):
            if "anim" in k or "turn" in k:
                for s in v.split(","):
                    b = self.seq_base(s.strip())
                    if b is not None: c[b] += 1
        return bas, (c.most_common(1)[0][0] if c else None)
    def seqs_on(self, base):
        return [s for s in self.seqs if self.seq_base(s) == base]

FIGHT_ANIMS = ("attack_anim", "defend_anim", "death_anim")


def param_defaults():
    """param -> default seq, from the .param configs in this checkout"""
    out = {}
    for p in pathlib.Path(f"{R}/scripts").rglob("*.param"):
        for k, kv in blocks(p).items():
            d = dict(kv)
            if k in ANIMP and "default" in d:
                out[k] = d["default"]
    return out


def fights(d):
    return bool(d.get("hitpoints")) or any(v.lower() == "attack" for k in d if re.fullmatch(r"op\d", k) for v in d[k])


def name_of(D, x, kind):
    if x.isdigit():
        return (D.npcname if kind == "npc" else D.seqname).get(int(x), x)
    return x

def main():
    D = Data(); a = sys.argv[1:]
    if not a: print(__doc__); return
    if a[0] == "npc":
        n = name_of(D, a[1], "npc"); d = D.npc(n); bas, mb = D.model_base(n)
        print(f"npc {D.npcid.get(n)} {n} name={d.get('name')} bas={bas} models={[v for k in sorted(d) if k.startswith(('model','head')) for v in d[k]]} model_base={mb}")
        for k, v in D.bas.get(bas, []): print(f"  bas {k}={v} -> {[D.seq_base(s) for s in v.split(',')]}")
        for p in d.get("param", []):
            pk, pv = p.split(",", 1)
            if pk in ANIMP: print(f"  param {pk}={pv} ({D.seqid.get(pv)}) base={D.seq_base(pv)}")
        print(f"  seqs on base {mb}:")
        for s in D.seqs_on(mb): print(f"    {D.seqid.get(s)}\t{s}")
    elif a[0] == "seq":
        for x in a[1:]:
            s = name_of(D, x, "seq"); print(D.seqid.get(s), s, "groups", sorted(D.seq_groups(s)), "base", D.seq_base(s))
    elif a[0] == "base":
        for s in D.seqs_on(int(a[1])): print(D.seqid.get(s), s, sorted(D.seq_groups(s)))
    elif a[0] == "scan":
        w = csv.writer(open(a[1], "w", newline="")); w.writerow(["npc_id", "npc", "name", "param", "seq", "seq_id", "seq_base", "model_base", "bas"])
        nflag = 0
        dflt = param_defaults()
        for n in D.npcs:
            d = D.npc(n); ps = [p.split(",", 1) for p in d.get("param", [])]
            ps = [(k, v) for k, v in ps if k in ANIMP]
            if fights(d):
                have = {k for k, _ in ps}
                ps += [(f"{k} (default)", dflt[k]) for k in FIGHT_ANIMS if k not in have and k in dflt]
            if not ps: continue
            bas, mb = D.model_base(n)
            if mb is None: continue
            for k, v in ps:
                sb = D.seq_base(v)
                if sb is not None and sb != mb:
                    w.writerow([D.npcid.get(n), n, (d.get("name") or [""])[0], k, v, D.seqid.get(v), sb, mb, bas]); nflag += 1
        print("rows", nflag)


if __name__ == "__main__":
    main()
