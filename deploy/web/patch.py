#!/usr/bin/env python3
"""Patches a release for deploying: fresh login RSA keys, a login uid per
browser in the older web clients, and their mouse in a stretched fullscreen.

Run on the server from the extracted release directory (the one holding
.keys/ and public/), before starting the world:

    python3 patch.py

It generates new keys with openssl, writes them over the old ones
(private.pem, and public.pem beside it), and swaps the old keys' numbers for
the new ones in every public/<rev>/client.js, so the web clients encrypt
logins to the new keys. Clients before 647 use .keys/classic/; 647 and later
use .keys/js5/. Only the keys a release's clients use are replaced. The server
reads its key at startup, so restart the world afterwards.

It also patches the older web clients' login uid. Out of the build every
browser sends 1337, which the world ignores; patched, each browser sends its
own random id, kept in its localStorage, which the world logs with each login
so accounts played from the same browser link up in the staff console.
Running it again on a patched client leaves the uid as it is.

And it patches where the older web clients' mouse lands in fullscreen. Out of
the build they assume anything fullscreen is a letterboxed canvas, so with
Stretch to Fit (object-fit: fill), or the GPU scaling's fullscreen box, clicks
land off target; patched, those map the mouse like a windowed canvas.

The uid and fullscreen patches apply to the pre-530 clients that rs-lazarus
didn't build. A client built by rs-lazarus keeps its uid in uid.dat, as the
Java client does, so each browser has its own already, and maps the mouse from
where its canvas is shown. 530 and later get only the new key.

The Java clients (client.jar) keep the old keys and can't log in after this.
"""

import base64
import glob
import os
import re
import subprocess
import sys

CLASSIC = ".keys/classic"
JS5 = ".keys/js5"
# 647 and later use the js5 key, earlier clients the classic one.
FIRST_JS5 = 647
# Before 647 the client sends the encrypted block, and the login packet
# holding it, with one-byte lengths: the packet (block + ~41 bytes) must stay
# within 255 bytes, which caps the modulus near 1700 bits, so 2048 doesn't
# fit. 647 also signs its JS5 master index with its key; it gets the size of
# the repo's own js5 pair.
KEY_BITS = {CLASSIC: 1024, JS5: 2048}

# rs-lazarus's runtime keeps a client's files under this name; no other build has it.
LAZARUS_BUILD = "lazarus-fs-"

# What the built web client sends as its uid, and what replaces it: this
# browser's id, made once and kept. 0 (storage blocked) and 1337 mean none to
# the world.
UNPATCHED_UID = "p4(1337)"
PATCHED_UID = ("p4((()=>{try{let v=localStorage.getItem(\"rs-uid\")|0;"
               "if(!v||v===1337){v=crypto.getRandomValues(new Int32Array(1))[0]||1;"
               "localStorage.setItem(\"rs-uid\",String(v))}return v}catch{return 0}})())")

# The client's fullscreen check for mapping the mouse, in each build's shape
# (244 and 245.2 keep the method's name), and the same check only true when
# the canvas itself is fullscreen and letterboxed. The browser gives whatever
# goes fullscreen object-fit: contain, so the GPU scaling's fullscreen box has
# it too, with the canvas already sized inside it.
LETTERBOXED = ("&&document.fullscreenElement instanceof HTMLCanvasElement"
               "&&\"contain\"===getComputedStyle(document.fullscreenElement).objectFit")
FULLSCREEN_CHECKS = (
    ("isFullScreen(){return document.fullscreenElement!==null}",
     "isFullScreen(){return document.fullscreenElement!==null" + LETTERBOXED + "}"),
    ("(){return null!==document.fullscreenElement}",
     "(){return null!==document.fullscreenElement" + LETTERBOXED + "}"),
)


def revision(path):
    """The revision of public/<rev>/client.js."""
    name = os.path.basename(os.path.dirname(path))
    try:
        return float(name)
    except ValueError:
        sys.exit(f"{path}: {name} isn't a revision")


def key_dir(path):
    """The key directory a client's logins are encrypted to."""
    return JS5 if revision(path) >= FIRST_JS5 else CLASSIC


def gets_browser_patches(path, js):
    """Whether a client gets the uid and fullscreen patches."""
    return revision(path) < 530 and LAZARUS_BUILD not in js


def der_read(data, i):
    """Reads one DER TLV at `i`: (tag, value start, value end)."""
    tag = data[i]
    length = data[i + 1]
    i += 2
    if length & 0x80:
        n = length & 0x7F
        length = int.from_bytes(data[i:i + n], "big")
        i += n
    return tag, i, i + length


def rsa_numbers(pem_path):
    """The (modulus, public exponent) of a PKCS#8 RSA private key."""
    with open(pem_path, encoding="ascii") as f:
        lines = f.read().splitlines()
    if not lines or lines[0].strip() != "-----BEGIN PRIVATE KEY-----":
        sys.exit(f"{pem_path}: expected a PKCS#8 'BEGIN PRIVATE KEY' file")
    der = base64.b64decode("".join(line.strip() for line in lines if not line.startswith("-----")))
    _, i, _ = der_read(der, 0)            # PrivateKeyInfo SEQUENCE
    _, _, i = der_read(der, i)            # version
    _, _, i = der_read(der, i)            # algorithm
    tag, i, _ = der_read(der, i)          # privateKey OCTET STRING
    if tag != 0x04:
        sys.exit(f"{pem_path}: not a PKCS#8 private key")
    _, i, _ = der_read(der, i)            # RSAPrivateKey SEQUENCE
    _, _, i = der_read(der, i)            # version
    _, start, end = der_read(der, i)      # modulus
    n = int.from_bytes(der[start:end], "big")
    _, start, end = der_read(der, end)    # publicExponent
    e = int.from_bytes(der[start:end], "big")
    return n, e


def number_pattern(n):
    """A string literal holding `n` as a client writes it: decimal, or hex
    (BigInteger(s, 16), BigInt("0x...")) in either case."""
    return re.compile('"(?:(%d)|(0x)?(%x))"' % (n, n), re.IGNORECASE)


def swap_number(js, old, new):
    """`js` with every string literal holding `old` holding `new` instead, in
    the same base and case, and how many there were."""
    def replace(m):
        if m.group(1):
            return f'"{new}"'
        digits = format(new, "x")
        return '"' + (m.group(2) or "") + (digits.upper() if m.group(3).isupper() else digits) + '"'
    return number_pattern(old).subn(replace, js)


def patch_once(js, shapes):
    """Swaps the one unpatched shape in `js` for its patched form, or leaves an
    already patched client as it is. None if neither is there exactly once."""
    unpatched = [(old, new) for old, new in shapes if old in js]
    if len(unpatched) == 1 and js.count(unpatched[0][0]) == 1:
        old, new = unpatched[0]
        return js.replace(old, new)
    if not unpatched and sum(js.count(new) for _, new in shapes) == 1:
        return js
    return None


def openssl(*args):
    result = subprocess.run(["openssl", *args], capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"openssl {' '.join(args)} failed:\n{result.stderr}")


def write_atomic(path, data):
    tmp = path + ".new"
    with open(tmp, "w", encoding="utf-8", newline="") as f:
        f.write(data)
    return tmp


def stage(clients, staged):
    """Writes every new key and patched client beside its old one (as .new)
    and returns the key directories replaced; exits if any client doesn't
    match, leaving `staged` to be removed."""
    sources = {}
    for path in clients:
        with open(path, encoding="utf-8") as f:
            sources[path] = f.read()

    keys = []
    for directory in (CLASSIC, JS5):
        users = [path for path in clients if key_dir(path) == directory]
        if not users:
            continue
        private = os.path.join(directory, "private.pem")
        if not os.path.exists(private):
            sys.exit(f"run from the release directory: need {private} for {', '.join(users)}")
        old_n, old_e = rsa_numbers(private)
        new_key = private + ".new"
        staged.append(new_key)
        openssl("genpkey", "-algorithm", "RSA", "-pkeyopt", f"rsa_keygen_bits:{KEY_BITS[directory]}", "-out", new_key)
        new_n, new_e = rsa_numbers(new_key)
        for path in users:
            js, count = swap_number(sources[path], old_n, new_n)
            if count == 0:
                sys.exit(f"{path}: expected the current key, found none (does {private} match this client?)")
            if new_e != old_e:
                js, count = swap_number(js, old_e, new_e)
                if count == 0:
                    sys.exit(f"{path}: expected the current key's exponent, found none")
            sources[path] = js
        keys.append(directory)

    for path in clients:
        js = sources[path]
        if gets_browser_patches(path, js):
            for what, shapes in (("login uid", ((UNPATCHED_UID, PATCHED_UID),)),
                                 ("fullscreen check", FULLSCREEN_CHECKS)):
                patched = patch_once(js, shapes)
                if patched is None:
                    sys.exit(f"{path}: expected its {what} once")
                js = patched
        staged.append(write_atomic(path, js))
    return keys


def main():
    clients = sorted(glob.glob("public/*/client.js"))
    if not clients:
        sys.exit("run from the release directory: need .keys/ and public/<rev>/client.js")

    # Patch every client in memory first: nothing is replaced unless all match.
    staged = []
    try:
        keys = stage(clients, staged)
    except SystemExit:
        for tmp in staged:
            if os.path.exists(tmp):
                os.remove(tmp)
        raise

    for tmp in staged:
        os.replace(tmp, tmp[: -len(".new")])
    for directory in keys:
        private = os.path.join(directory, "private.pem")
        openssl("pkey", "-in", private, "-pubout", "-out", os.path.join(directory, "public.pem"))
        os.chmod(private, 0o600)

    browser = [path for path in clients if gets_browser_patches(path, open(path, encoding="utf-8").read())]
    print("New login keys: " + ", ".join(f"{d} ({KEY_BITS[d]}-bit)" for d in keys) + f"; patched {', '.join(clients)}.")
    if browser:
        print(f"Login uid and fullscreen patched in {', '.join(browser)}.")
    print("Restart the world to load it.")


if __name__ == "__main__":
    main()
