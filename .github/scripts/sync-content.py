"""Prepare one LostCity sync PR in a clean checkout. Each revision advances as a unit."""

import json
import re
import subprocess
import tempfile
from pathlib import Path

UPSTREAM = "https://github.com/LostCityRS/Content"
REGISTRIES = {"flo", "idk", "interface", "inv", "loc", "model", "npc", "obj", "seq",
              "spotanim", "varbit", "varp"}
MAP_FILES = {"free2play.csv", "ignore.csv", "labels.txt", "multiway.csv"}
SCRIPTS = {".constant", ".dbrow", ".dbtable", ".enum", ".flo", ".hunt", ".idk", ".if",
           ".inv", ".loc", ".mesanim", ".npc", ".obj", ".param", ".rs2", ".seq",
           ".spotanim", ".struct", ".varbit", ".varn", ".varp", ".vars"}


class Review(Exception):
    """A revision needs a manual decision before its pin can advance."""


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args])


def resolve_base(repo, pin, head):
    # Walk only this branch. The original commit may be absent from a fresh clone.
    log = git(repo, "log", "--format=%H %T", head, "--")
    history = dict(line.split() for line in log.decode().splitlines())
    old = pin["commit"]
    if old in history:
        if history[old] != pin["tree"]:
            raise Review("pinned commit and tree disagree")
        return old
    for commit, tree in history.items():
        if tree == pin["tree"]:
            return commit
    raise Review(f"no commit on this branch matches pinned tree {pin['tree']}")


def changes(repo, old, new):
    raw = git(repo, "diff", "--no-renames", "--raw", "--no-abbrev", "-z", old, new)
    parts = iter(raw.split(b"\0")[:-1])
    files = {}
    for header in parts:
        before, after, a, b, _ = header[1:].decode().split()
        path = next(parts).decode()
        if path.startswith((".github/", ".githooks/", ".vscode/")) or path in {
            ".gitignore", ".gitattributes", ".editorconfig", "README.md", "LICENSE"
        }:
            continue
        if {before, after} - {"100644", "000000"} or not re.fullmatch(r"[\w /+().'-]+", path):
            raise Review(f"unexpected mode or path {path!r}")
        if any(not p or p.startswith(".") for p in path.split("/")):
            raise Review(f"unexpected path {path!r}")
        files[Path(path)] = (a if before != "000000" else None, b if after != "000000" else None)
    return files


def merge(path, base, ours, theirs):
    if ours == base or ours == theirs:
        return theirs
    if None in (base, ours, theirs):
        raise Review(f"local add/delete conflict in {path}")
    # Some imports stripped trailing whitespace from upstream comments.
    if [s.rstrip() for s in ours.splitlines()] == [s.rstrip() for s in base.splitlines()]:
        return theirs
    with tempfile.TemporaryDirectory() as tmp:
        inputs = [Path(tmp) / name for name in ("local", "base", "upstream")]
        for dest, data in zip(inputs, (ours, base, theirs)):
            dest.write_bytes(data)
        result = subprocess.run(["git", "merge-file", "-p", *inputs], stdout=subprocess.PIPE)
        if result.returncode:
            raise Review(f"three-way merge conflict in {path}")
        return result.stdout


def registry(data, path):
    entries = {}
    for line in data.decode().splitlines():
        key, _, name = line.partition("=")
        if not key.isdecimal() or not name or int(key) in entries:
            raise Review(f"unexpected registry entry in {path}")
        entries[int(key)] = name
    return entries


def renamed_ids(path, base, theirs, ours):
    old, new = registry(base, path), registry(theirs, path)
    if old.keys() != new.keys():
        raise Review(f"IDs added or removed in {path}")
    renames = {old[i]: new[i] for i in old if old[i] != new[i]}
    if renames and (len(set(old.values())) != len(old) or len(set(new.values())) != len(new)
                    or set(renames.values()) & set(old.values())):
        raise Review(f"ambiguous rename or ID reassignment in {path}")
    local = registry(ours, path)
    by_name = {name: i for i, name in local.items()}
    if len(by_name) != len(local) or any(
        local.get(i) not in (old[i], new[i]) or by_name.get(new[i], i) != i
        for i in old if old[i] != new[i]
    ):
        raise Review(f"rename conflicts with local names in {path}")
    return renames


def rename_models(root, files, names, edits):
    # Upstream can rename a model, but the bytes always come from our own cache.
    model_files = {p: ids for p, ids in files.items() if p.parts[0] == "models"}
    local = {}
    for path in (root / "models").rglob("*.ob2"):
        if path.stem in local:
            raise Review(f"duplicate model {path.stem}")
        local[path.stem] = path
    for old, new in names.items():
        if not re.fullmatch(r"\w+", new) or (old in local) == (new in local):
            raise Review(f"cannot safely rename model {old} to {new}")
        if old in local:
            source = local[old]
            dest = source.with_name(new + ".ob2")
            if dest.exists() or source.is_symlink():
                raise Review(f"model path conflict for {new}")
            edits[source] = None
            edits[dest] = source.read_bytes()

        removed = [p for p in model_files if p.stem == old and p.suffix == ".ob2"]
        added = [p for p in model_files if p.stem == new and p.suffix == ".ob2"]
        if removed or added:
            if len(removed) != 1 or len(added) != 1:
                raise Review(f"ambiguous model files for {old}")
            a, b = model_files.pop(removed[0])
            c, d = model_files.pop(added[0])
            if b or c or a != d:
                raise Review(f"model data changed for {old}")
    if model_files:
        raise Review(f"model change needs review in {next(iter(model_files))}")


def rename_spawns(root, kind, renames, edits):
    prefix = {"npc": "n", "obj": "o"}[kind]
    for path in (root / "maps").glob(f"{prefix}[0-9]*.jm2"):
        original = path.read_bytes().decode()
        updated = re.sub(r"(?m)^(\d+ \d+ \d+: )(\S+)",
                         lambda m: m[1] + renames.get(m[2], m[2]), original)
        if updated != original:
            edits[path] = updated.encode()


def spawn_text(path, rows, names, kind):
    result = []
    for row in rows.splitlines():
        match = re.fullmatch(r"(\d+ \d+ \d+: )(\d+)( \d+)?", row)
        if not match or bool(match[3]) != (kind == "obj") or int(match[2]) not in names:
            raise Review(f"unresolved {kind} spawn in {path}")
        result.append(match[1] + names[int(match[2])] + (match[3] or "") + "\n")
    return "".join(result).encode()


def update_spawns(path, base, theirs, edits):
    # LostCity embeds numeric spawns in m*.jm2. Majula keeps named n/o layers.
    def split(data):
        if data is None:
            raise Review(f"map square added or removed at {path}")
        terrain, *parts = re.split(r"(?m)^==== (NPC|OBJ) ====\r?$", data.decode())
        layers = dict(zip(parts[::2], parts[1::2]))
        if len(layers) * 2 != len(parts):
            raise Review(f"duplicate map layer in {path}")
        return terrain.rstrip(), layers

    terrain, before = split(base)
    updated, after = split(theirs)
    if terrain != updated:
        raise Review(f"terrain or locations changed in {path}")
    for kind in ("npc", "obj"):
        a = before.get(kind.upper(), "").strip()
        b = after.get(kind.upper(), "").strip()
        if a == b:
            continue
        pack = path.parent.parent / "pack" / f"{kind}.pack"
        names = registry(edits.get(pack) or pack.read_bytes(), pack)
        layer = path.with_name(kind[0] + path.name[1:])
        current = edits.get(layer)
        if current is None:
            current = layer.read_bytes() if layer.exists() else b""
        target = spawn_text(path, b, names, kind)
        if current.splitlines() == target.splitlines():
            continue
        if current.splitlines() != spawn_text(path, a, names, kind).splitlines():
            raise Review(f"local spawns differ in {layer}")
        edits[layer] = target or None


def prepare(repo, root, old, new):
    files = changes(repo, old, new)
    for path in files:
        if path.parts[0] == "scripts" and path.suffix in SCRIPTS:
            continue
        if path.parent == Path("pack") and path.suffix == ".pack" and path.stem in REGISTRIES:
            continue
        if path.parent == Path("maps") and (path.name in MAP_FILES or re.fullmatch(r"m\d+_\d+\.jm2", path.name)):
            continue
        if path.parts[0] != "models":
            raise Review(f"review upstream change to {path}")

    # Ask Git to fetch all changed text blobs together from the partial clone.
    git(repo, "diff", "--no-renames", "--numstat", old, new, "--", "scripts", "pack", "maps")
    edits, renamed, squares = {}, {}, []
    for path, (a, b) in files.items():
        if path.parts[0] == "models":
            continue
        dest = root / path
        if path.suffix == ".varbit":
            dest = dest.with_suffix(".varpbit")
        if path == Path("pack/varbit.pack"):
            dest = root / "pack/varpbit.pack"
        base = git(repo, "cat-file", "blob", a) if a else None
        theirs = git(repo, "cat-file", "blob", b) if b else None
        if path.suffix == ".jm2":
            squares.append((dest, base, theirs))
            continue
        ours = dest.read_bytes() if dest.exists() else None
        if path.suffix == ".pack":
            if None in (base, ours, theirs):
                raise Review(f"registry added or removed at {path}")
            names = renamed_ids(path, base, theirs, ours)
            if names:
                renamed[path.stem] = names
        edits[dest] = merge(path, base, ours, theirs)

    for kind in ("npc", "obj"):
        if kind in renamed:
            rename_spawns(root, kind, renamed[kind], edits)
    for square in squares:
        update_spawns(*square, edits)
    if "model" in renamed or any(p.parts[0] == "models" for p in files):
        rename_models(root, files, renamed.get("model", {}), edits)
    for dest in edits:
        if dest.is_symlink() or not dest.resolve().is_relative_to(root.resolve()):
            raise Review(f"unsafe destination for {dest}")
    return edits, renamed


def sync(repo):
    lock = Path("content.lock")
    pins = json.loads(lock.read_bytes())
    refs = git(repo, "for-each-ref", "--format=%(refname:strip=2) %(objectname) %(tree)", "refs/heads")
    heads = {rev: {"commit": commit, "tree": tree}
             for rev, commit, tree in (line.split() for line in refs.decode().splitlines())}
    blocked = updated = False
    for rev, pin in pins.items():
        if (not re.fullmatch(r"\d+(?:\.\d+)?", rev) or not isinstance(pin, dict)
                or pin.keys() != {"commit", "tree"}
                or not all(isinstance(sha, str) and re.fullmatch(r"[0-9a-f]{40}", sha) for sha in pin.values())):
            raise ValueError(f"Invalid content.lock entry for {rev}")
        head = heads.get(rev)
        if pin == head:
            continue
        root = Path("content", rev)
        label = f"[{rev}]({UPSTREAM}/commits/{rev})" if head else rev
        try:
            if not head or not (root / "scripts").is_dir() or not (root / "pack").is_dir():
                raise Review("missing branch or local content")
            new = head["commit"]
            old = resolve_base(repo, pin, new)
            label = f"[{rev}]({UPSTREAM}/compare/{old}...{new})"
            if old != pin["commit"]:
                print(f"- {rev} matched the tree of {pin['commit'][:8]} at {old[:8]}")
            edits, renamed = prepare(repo, root, old, new)
        except (Review, UnicodeDecodeError) as error:
            print(f"- **Held {label}** ({error})")
            blocked = True
            continue

        for dest, data in edits.items():
            if data is None:
                dest.unlink(missing_ok=True)
            else:
                dest.parent.mkdir(parents=True, exist_ok=True)
                dest.write_bytes(data)
        pins[rev] = head
        updated = True
        print(f"- {label} from {old[:8]} to {new[:8]} ({len(edits)} files processed)")
        for kind, names in renamed.items():
            print(f"  - {kind}.pack ({len(names)} renamed)")

    if updated:
        lock.write_bytes((json.dumps(pins, indent=2) + "\n").encode())
    elif not blocked:
        print("All tracked revisions are current.")
    untracked = sorted(r for r in heads.keys() - pins.keys() if re.fullmatch(r"\d+(\.\d+)?(-wip)?", r))
    if untracked:
        print("\nUpstream branches outside this sync include " + ", ".join(untracked) + ".")
    return blocked


if __name__ == "__main__":
    if git(".", "status", "--porcelain", "--", "content", "content.lock"):
        raise SystemExit("Run in a clean checkout.")
    with tempfile.TemporaryDirectory() as tmp:
        git(".", "clone", "--bare", "--filter=blob:none", "--no-tags", "--quiet", UPSTREAM, tmp)
        raise SystemExit(2 if sync(tmp) else 0)
