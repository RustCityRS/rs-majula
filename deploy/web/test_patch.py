#!/usr/bin/env python3
"""Runs patch.py on a scratch copy of the repo's web clients and keys, as a
deploy would, and checks what comes out:

- every client gets its fresh login key, and before 530 each patch, exactly
  once, and still parses (node --check);
- running it again leaves the patches as they are and only swaps the key;
- a client it can't patch stops the run with nothing changed.

Run from the repo root: python3 deploy/web/test_patch.py
Needs python3, openssl and node on the path.
"""

import glob
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, HERE)
import patch  # noqa: E402

PATCH = os.path.join(HERE, "patch.py")
MARKERS = (
    ("login uid", patch.PATCHED_UID),
    ("fullscreen check", patch.LETTERBOXED),
    ("update countdown end", "this.rebootAt=Date.now()+20*this."),
    ("update countdown tick", "(this.rebootAt-Date.now())/20"),
)


def fail(msg):
    sys.exit(f"FAIL: {msg}")


def stage(root):
    """A release-shaped copy of the keys and every client.js under `root`."""
    shutil.copytree(".keys", os.path.join(root, ".keys"))
    for path in sorted(glob.glob("public/*/client.js")):
        dest = os.path.join(root, path)
        os.makedirs(os.path.dirname(dest))
        shutil.copyfile(path, dest)


def snapshot(root):
    files = {}
    for path in glob.glob(os.path.join(root, "**", "*"), recursive=True):
        if os.path.isfile(path):
            with open(path, "rb") as f:
                files[os.path.relpath(path, root)] = f.read()
    return files


def run_patch(root):
    return subprocess.run([sys.executable, PATCH], cwd=root, capture_output=True, text=True)


def read(path):
    with open(path, encoding="utf-8") as f:
        return f.read()


def key_numbers(root):
    """{key: (modulus, exponent)} of each login key staged under `root`."""
    return {key: patch.rsa_numbers(os.path.join(root, key.private)) for key in (patch.CLASSIC, patch.JS5)}


def check_clients(root, old_keys):
    keys = key_numbers(root)
    clients = sorted(glob.glob(os.path.join(root, "public", "*", "client.js")))
    if not clients:
        fail("no clients staged")
    for path in clients:
        js = read(path)
        key = patch.key_for(path)
        old_modulus, _ = key.literals(*old_keys[key])
        if old_modulus in js:
            fail(f"{path}: still has the old key")
        for literal in key.literals(*keys[key]):
            if js.count(literal) != key.uses:
                fail(f"{path}: missing or duplicate current login key")
        if patch.before_530(path):
            for what, marker in MARKERS:
                if js.count(marker) != 1:
                    fail(f"{path}: expected its {what} once, found it {js.count(marker)} times")
        node = subprocess.run(["node", "--check", path], capture_output=True, text=True)
        if node.returncode != 0:
            fail(f"{path}: patched client doesn't parse:\n{node.stderr}")
    return clients


def main():
    if not os.path.isdir(".keys") or not glob.glob("public/*/client.js"):
        fail("run from the repo root: need .keys/ and public/<rev>/client.js")

    with tempfile.TemporaryDirectory() as root:
        stage(root)
        before = key_numbers(root)
        result = run_patch(root)
        if result.returncode != 0:
            fail(f"first run failed:\n{result.stdout}{result.stderr}")
        clients = check_clients(root, before)
        first = {path: read(path) for path in clients}

        again = key_numbers(root)
        result = run_patch(root)
        if result.returncode != 0:
            fail(f"second run failed:\n{result.stdout}{result.stderr}")
        check_clients(root, again)
        after = key_numbers(root)
        for path in clients:
            # Only the key may differ between the two runs.
            key = patch.key_for(path)
            js = read(path)
            for second, first_run in zip(key.literals(*after[key]), key.literals(*again[key])):
                js = js.replace(second, first_run)
            if js != first[path]:
                fail(f"{path}: a second run changed more than the key")

    for client in sorted(glob.glob("public/*/client.js")):
        with tempfile.TemporaryDirectory() as root:
            stage(root)
            broken = os.path.join(root, client)
            js = read(broken)
            if not patch.before_530(client):
                key = patch.key_for(client)
                modulus, _ = key.literals(*patch.rsa_numbers(os.path.join(root, key.private)))
                js = js.replace(modulus, 'BigInt("1")')
                expected_error = f"expected the current key {patch.times(key.uses)}"
            else:
                js = js.replace('"System update in: "', '"System update at: "')
                expected_error = "system update countdown"
            with open(broken, "w", encoding="utf-8", newline="") as f:
                f.write(js)
            untouched = snapshot(root)
            result = run_patch(root)
            if result.returncode == 0:
                fail(f"{client}: a broken client still patched")
            if expected_error not in result.stderr:
                fail(f"{client}: stopped for another reason:\n{result.stderr}")
            if snapshot(root) != untouched:
                fail(f"{client}: a stopped run changed files")

    print(f"OK: patched {len(clients)} clients twice; a client it can't patch stops the run unchanged.")


if __name__ == "__main__":
    main()
