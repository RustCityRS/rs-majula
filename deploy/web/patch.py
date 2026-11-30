#!/usr/bin/env python3
"""Patches a release for deploying: a fresh login RSA key, a login uid per
browser in the web client, and the web client's mouse in a stretched
fullscreen.

Run on the server from the extracted release directory (the one holding
.keys/ and public/), before starting the world:

    python3 patch.py

It generates a new key with openssl for each login key the clients use, writes
it over the old one (.keys/classic/ before 647, .keys/js5/ from 647), and swaps
the old key's modulus and exponent for the new ones in every
public/<rev>/client.js, so the web client encrypts logins to the new key (and,
from 647, checks the JS5 master index against it). The server reads both at
startup, so restart the world afterwards.

It also patches the web client's login uid. Out of the build every browser
sends 1337, which the world ignores; patched, each browser sends its own
random id, kept in its localStorage, which the world logs with each login so
accounts played from the same browser link up in the staff console. Running
it again on a patched client leaves the uid as it is.

The uid, fullscreen and countdown patches apply to the pre-530 clients.
The 530 and 647 ports get only the fresh login key and keep their own client
behaviour.

And it patches where the web client's mouse lands in fullscreen. Out of the
build it assumes anything fullscreen is a letterboxed canvas, so with Stretch
to Fit (object-fit: fill), or the GPU scaling's fullscreen box, clicks land off
target; patched, those map the mouse like a windowed canvas.

And it patches the web client's system update countdown. Out of the build it
counts down one client cycle per game update, so a minimized or background tab,
which the browser slows down, falls behind and shows too much time left when it
comes back; patched, it counts down to the time the update was announced for.

The Java client (client.jar) keeps the old key and can't log in after this.
"""

import base64
import glob
import os
import re
import subprocess
import sys


class Key:
    """A login key pair, and how the clients that use it embed it: its modulus
    and public exponent as BigInt literals, each `uses` times."""

    def __init__(self, private, public, bits, hex_modulus, uses):
        self.private = private
        self.public = public
        self.bits = bits
        self.hex_modulus = hex_modulus
        self.uses = uses

    def literals(self, n, e):
        """The client's literals for modulus `n` and exponent `e`."""
        modulus = f'BigInt("0x{n:x}")' if self.hex_modulus else f'BigInt("{n}")'
        return modulus, f'BigInt("{e}")'


# Before 647: the clients embed this key once, in decimal. They send the
# encrypted block, and the login packet holding it, with one-byte lengths: the
# packet (block + ~41 bytes) must stay within 255 bytes, which caps the modulus
# near 1700 bits. 2048 doesn't fit.
CLASSIC = Key(".keys/classic/private.pem", ".keys/classic/public.pem", 1024,
              hex_modulus=False, uses=1)
# From 647: the server decrypts logins and signs the JS5 master index with one
# 2048-bit key (a 512-bit one can't sign the index), and the client embeds it
# twice, for the login and for checking the index, with the modulus in hex.
JS5 = Key(".keys/js5/private.pem", ".keys/js5/public.pem", 2048,
          hex_modulus=True, uses=2)


def key_for(path):
    """The key the client at public/<rev>/client.js logs in with."""
    return JS5 if float(os.path.basename(os.path.dirname(path))) >= 647 else CLASSIC


def before_530(path):
    """Whether the client at public/<rev>/client.js gets the uid, fullscreen
    and countdown patches too."""
    return float(os.path.basename(os.path.dirname(path))) < 530


def times(n):
    return {1: "once", 2: "twice"}.get(n, f"{n} times")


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

# The system update countdown, in 20 ms client cycles: where the packet sets it
# (server ticks * 30), where each game update takes one off, holding at 1, and
# where it is drawn. Patched, the packet also notes when the countdown ends, and
# each update sets the cycles left to that moment instead. All three must name
# the same variable, so a lookalike line elsewhere can't be patched by mistake.
REBOOT_SET = re.compile(r"this\.([\w$]+)=(?:30\*this\.in\.[\w$]+\(\)|this\.in\.[\w$]+\(\)\*30)")
REBOOT_TICK = re.compile(r"(this\.([\w$]+)>1&&)this\.\2--|(if\(this\.([\w$]+)>1\))this\.\4--")
REBOOT_DRAW = re.compile(r"if\((?:0!==this\.([\w$]+)|this\.([\w$]+)!==0)\)\{let [\w$]+=this\.([\w$]+)/50\|0"
                         r"[^\"]{0,120}\"System update in: \"")
REBOOT_AT = "this.rebootAt=Date.now()+20*this.{}"
REBOOT_LEFT = "this.{}=Math.max(1,Math.ceil((this.rebootAt-Date.now())/20))"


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


def patch_reboot_timer(js):
    """Points the countdown at the time it ends, or leaves an already patched
    client as it is. None unless its set, its tick and its draw are there
    exactly once, on the same variable."""
    sets = list(REBOOT_SET.finditer(js))
    draws = list(REBOOT_DRAW.finditer(js))
    if len(sets) != 1 or len(draws) != 1:
        return None
    name = sets[0].group(1)
    draw = draws[0]
    if (draw.group(1) or draw.group(2)) != name or draw.group(3) != name:
        return None
    patched = REBOOT_AT.format(name)
    if js.count(patched) == 1 and js.count(REBOOT_LEFT.format(name)) == 1:
        return js
    ticks = list(REBOOT_TICK.finditer(js))
    if "this.rebootAt" in js or len(ticks) != 1:
        return None
    tick = ticks[0]
    if (tick.group(2) or tick.group(4)) != name:
        return None
    js = js[:tick.start()] + (tick.group(1) or tick.group(3)) + "(" + REBOOT_LEFT.format(name) + ")" + js[tick.end():]
    end = REBOOT_SET.search(js).end()
    return js[:end] + "," + patched + js[end:]


def openssl(*args):
    result = subprocess.run(["openssl", *args], capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"openssl {' '.join(args)} failed:\n{result.stderr}")


def write_atomic(path, data):
    tmp = path + ".new"
    with open(tmp, "w", encoding="utf-8", newline="") as f:
        f.write(data)
    return tmp


def main():
    clients = sorted(glob.glob("public/*/client.js"))
    keys = []
    for key in map(key_for, clients):
        if key not in keys:
            keys.append(key)
    if not clients or not all(os.path.exists(key.private) for key in keys):
        sys.exit("run from the release directory: need public/<rev>/client.js and its "
                 f"login key ({' or '.join(key.private for key in (CLASSIC, JS5))})")

    # A fresh key for each key the clients use: {key: (old (n, e), new (n, e))}.
    old = {key: rsa_numbers(key.private) for key in keys}
    staged = []
    numbers = {}
    for key in keys:
        new_key = key.private + ".new"
        staged.append(new_key)
        openssl("genpkey", "-algorithm", "RSA", "-pkeyopt", f"rsa_keygen_bits:{key.bits}", "-out", new_key)
        numbers[key] = (old[key], rsa_numbers(new_key))

    # Patch every client in memory first: nothing is replaced unless all match.
    for path in clients:
        with open(path, encoding="utf-8") as f:
            js = f.read()
        key = key_for(path)
        old, new = numbers[key]
        for old_literal, new_literal in zip(key.literals(*old), key.literals(*new)):
            count = js.count(old_literal)
            if count != key.uses:
                for tmp in staged:
                    os.remove(tmp)
                sys.exit(f"{path}: expected the current key {times(key.uses)}, found it {count} times "
                         f"(does {key.private} match this client?)")
            js = js.replace(old_literal, new_literal)
        if not before_530(path):
            staged.append(write_atomic(path, js))
            continue
        for what, shapes in (("login uid", ((UNPATCHED_UID, PATCHED_UID),)),
                             ("fullscreen check", FULLSCREEN_CHECKS)):
            patched = patch_once(js, shapes)
            if patched is None:
                for tmp in staged:
                    os.remove(tmp)
                sys.exit(f"{path}: expected its {what} once")
            js = patched
        patched = patch_reboot_timer(js)
        if patched is None:
            for tmp in staged:
                os.remove(tmp)
            sys.exit(f"{path}: expected its system update countdown once")
        js = patched
        staged.append(write_atomic(path, js))

    for tmp in staged:
        os.replace(tmp, tmp[: -len(".new")])
    for key in keys:
        openssl("pkey", "-in", key.private, "-pubout", "-out", key.public)
        os.chmod(key.private, 0o600)

    made = ", ".join(f"{key.bits}-bit {key.private}" for key in keys)
    print(f"New login keys: {made}; patched {', '.join(clients)} (key, and before 530 uid, fullscreen and update countdown).")
    print("Restart the world to load them.")


if __name__ == "__main__":
    main()
