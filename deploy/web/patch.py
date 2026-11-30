#!/usr/bin/env python3
"""Patches a release for deploying: a fresh login RSA key, a login uid per
browser in the web client, and the web client's mouse in a stretched
fullscreen.

Run on the server from the extracted release directory (the one holding
.keys/ and public/), before starting the world:

    python3 patch.py

It generates a new key with openssl, writes it to .keys/classic/private.pem (and
.keys/classic/public.pem), and swaps the old key's modulus and exponent for the new
ones in every public/<rev>/client.js, so the web client encrypts logins to the
new key. The server reads both at startup, so restart the world afterwards.

It also patches the web client's login uid. Out of the build every browser
sends 1337, which the world ignores; patched, each browser sends its own
random id, kept in its localStorage, which the world logs with each login so
accounts played from the same browser link up in the staff console. Running
it again on a patched client leaves the uid as it is.

The uid, fullscreen and countdown patches apply to the pre-530 clients.
The 530 port gets the same login key and retains its own client behaviour.

And it patches where the web client's mouse lands in fullscreen. Out of the
build it assumes anything fullscreen is a letterboxed canvas, so with Stretch
to Fit (object-fit: fill), or the GPU scaling's fullscreen box, clicks land off
target; patched, those map the mouse like a windowed canvas.

And it patches the web client's system update countdown. Out of the build it
counts down one client cycle per game update, so a minimized or background tab,
which the browser slows down, falls behind and shows too much time left when it
comes back; patched, it counts down to the time the update was announced for.

And it patches the 647 web client's touch controls on a phone or tablet. A drag
on the game view turns the camera, as the arrow keys do, but only where the
client sees the game view under the finger. Out of the build, the tutorial's
camera controls box (Unstable Foundations, "Please rotate the camera to
begin.") hides the game view from that check, so every touch is a click on the
box, which only flashes its text yellow, and the tutorial can't go on; patched,
a drag over the box turns the camera.

The Java client (client.jar) keeps the old key and can't log in after this.
"""

import base64
import glob
import os
import re
import subprocess
import sys

# The client sends the encrypted block, and the login packet holding it, with
# one-byte lengths: the packet (block + ~41 bytes) must stay within 255 bytes,
# which caps the modulus near 1700 bits. 2048 doesn't fit.
KEY_BITS = 1024
PRIVATE = ".keys/classic/private.pem"
PUBLIC = ".keys/classic/public.pem"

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

# The 647 client's touch hit test (client-ts BrowserTouchControls.ts,
# isSceneClick): it lists the components under the finger, topmost last, finds
# the last scene component (client code 1337) and gives up if there is none. A
# layer with noclickthrough empties the list and goes in first, so the
# tutorial's camera controls box (interface 897 tutorial3_cameracontrols, and
# 1079 tutorial4_cameracontrols, a copy), whose 765x503 layer "universe" lies
# over the game view with noclickthrough, leaves no scene in the list. Patched,
# when the list starts with that box's layer it stands for the scene, and the
# check goes on as it does above the scene: whatever lies over it must have no
# menu option. The box waits for the arrow keys (its listener's opkeys), and a
# drag on the scene sends them.
TOUCH_REVS = ("647",)
CAMERA_CONTROLS = (897, 1079)
TOUCH_SCENE = re.compile(
    r"(?P<loop>for\(let (?P<i>[\w$]+)=(?P<hits>[\w$]+)\.length-1;(?P=i)>=0;(?P=i)--\)"
    r"if\((?:1337===(?P=hits)\[(?P=i)\]\.component\.[\w$]+|(?P=hits)\[(?P=i)\]\.component\.[\w$]+===1337)\)"
    r"\{(?P<scene>[\w$]+)=(?P=i);break\})"
    r"if\((?:(?P=scene)<0|0>(?P=scene))\)return!1;")
TOUCH_OVERLAY = "if({scene}<0){{if(!{hits}.length||{others})return!1;{scene}=0}}"
TOUCH_OVERLAY_OTHER = "{id}!=={hits}[0].component.id>>>16"
TOUCH_OVERLAY_DONE = re.compile(
    r"\{if\(!([\w$]+)\.length\|\|"
    + "&&".join(rf"{id}!==\1\[0\]\.component\.id>>>16" for id in CAMERA_CONTROLS)
    + r"\)return!1;[\w$]+=0\}")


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


def patch_touch_overlay(js):
    """Lets a touch on the tutorial's camera controls box count as on the game
    view, or leaves an already patched client as it is. None unless the hit
    test is there exactly once (if client-ts now does this itself, drop this
    patch)."""
    found = list(TOUCH_SCENE.finditer(js))
    done = len(TOUCH_OVERLAY_DONE.findall(js))
    if not found and done == 1:
        return js
    if len(found) != 1 or done:
        return None
    match = found[0]
    hits, scene = match.group("hits"), match.group("scene")
    others = "&&".join(TOUCH_OVERLAY_OTHER.format(id=id, hits=hits) for id in CAMERA_CONTROLS)
    patched = match.group("loop") + TOUCH_OVERLAY.format(scene=scene, hits=hits, others=others)
    return js[:match.start()] + patched + js[match.end():]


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
    if not os.path.exists(PRIVATE) or not clients:
        sys.exit(f"run from the release directory: need {PRIVATE} and public/<rev>/client.js")

    old_n, old_e = rsa_numbers(PRIVATE)

    new_key = PRIVATE + ".new"
    openssl("genpkey", "-algorithm", "RSA", "-pkeyopt", f"rsa_keygen_bits:{KEY_BITS}", "-out", new_key)
    new_n, new_e = rsa_numbers(new_key)

    # Patch every client in memory first: nothing is replaced unless all match.
    staged = [new_key]
    for path in clients:
        with open(path, encoding="utf-8") as f:
            js = f.read()
        if os.path.basename(os.path.dirname(path)) in TOUCH_REVS:
            patched = patch_touch_overlay(js)
            if patched is None:
                for tmp in staged:
                    os.remove(tmp)
                sys.exit(f"{path}: expected its touch hit test once")
            js = patched
        for old, new in ((old_n, new_n), (old_e, new_e)):
            literal = f'BigInt("{old}")'
            count = js.count(literal)
            if count != 1:
                for tmp in staged:
                    os.remove(tmp)
                sys.exit(f"{path}: expected the current key once, found it {count} times "
                         f"(does {PRIVATE} match this client?)")
            js = js.replace(literal, f'BigInt("{new}")')
        if os.path.basename(os.path.dirname(path)) == "530":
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
    openssl("pkey", "-in", PRIVATE, "-pubout", "-out", PUBLIC)
    os.chmod(PRIVATE, 0o600)

    print(f"New {KEY_BITS}-bit login key in {PRIVATE}; patched {', '.join(clients)} (key, uid, fullscreen and update countdown).")
    print("Restart the world to load it.")


if __name__ == "__main__":
    main()
