#!/usr/bin/env python3
"""Runs patch.py on a scratch copy of the repo's web clients and keys, as a
deploy would, and checks what comes out:

- every client holds its new login key, not the old one, and still parses
  (node --check);
- the clients that get the uid and fullscreen patches get each exactly once,
  and the others are left without them;
- running it again leaves the patches as they are and only swaps the keys;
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


def keys(root):
    """The (modulus, exponent) of each key, by its directory."""
    return {d: patch.rsa_numbers(os.path.join(root, d, "private.pem")) for d in (patch.CLASSIC, patch.JS5)}


def check_clients(root, old_keys):
    current = keys(root)
    clients = sorted(glob.glob(os.path.join(root, "public", "*", "client.js")))
    if not clients:
        fail("no clients staged")
    for path in clients:
        js = read(path)
        directory = patch.key_dir(path)
        if patch.number_pattern(old_keys[directory][0]).search(js):
            fail(f"{path}: still has the old key")
        for number in current[directory]:
            if not patch.number_pattern(number).search(js):
                fail(f"{path}: missing the current login key from {directory}")
        expected = 1 if patch.gets_browser_patches(path, js) else 0
        for what, marker in MARKERS:
            if js.count(marker) != expected:
                fail(f"{path}: expected its {what} {expected} times, found it {js.count(marker)} times")
        node = subprocess.run(["node", "--check", path], capture_output=True, text=True)
        if node.returncode != 0:
            fail(f"{path}: patched client doesn't parse:\n{node.stderr}")
    return clients


def main():
    if not os.path.isdir(".keys") or not glob.glob("public/*/client.js"):
        fail("run from the repo root: need .keys/ and public/<rev>/client.js")

    with tempfile.TemporaryDirectory() as root:
        stage(root)

        before = keys(root)
        result = run_patch(root)
        if result.returncode != 0:
            fail(f"first run failed:\n{result.stdout}{result.stderr}")
        clients = check_clients(root, before)
        first = {path: read(path) for path in clients}

        again = keys(root)
        result = run_patch(root)
        if result.returncode != 0:
            fail(f"second run failed:\n{result.stdout}{result.stderr}")
        check_clients(root, again)
        after = keys(root)
        for path in clients:
            # Only the keys may differ between the two runs.
            js = read(path)
            for directory in after:
                js, _ = patch.swap_number(js, after[directory][0], again[directory][0])
            if js != first[path]:
                fail(f"{path}: a second run changed more than the key")

    for client in sorted(glob.glob("public/*/client.js")):
        with tempfile.TemporaryDirectory() as root:
            stage(root)
            broken = os.path.join(root, client)
            js = read(broken)
            if patch.gets_browser_patches(client, js):
                js = js.replace(patch.UNPATCHED_UID, "p4(1338)")
                expected_error = "expected its login uid once"
            else:
                modulus, _ = keys(root)[patch.key_dir(client)]
                js, _ = patch.swap_number(js, modulus, 1)
                expected_error = "expected the current key"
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
