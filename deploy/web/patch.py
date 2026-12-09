#!/usr/bin/env python3
"""Patches a release for deploying: fresh login RSA keys.

Run on the server from the extracted release directory (the one holding
.keys/ and public/), before starting the world:

    python3 patch.py

It generates new keys with openssl, writes them over the old ones
(private.pem, and public.pem beside it), and swaps the old keys' numbers for
the new ones in every public/<rev>/client.js, so the web clients encrypt
logins to the new keys. Clients before 647 use .keys/classic/; 647 and later
use .keys/js5/. Only the keys a release's clients use are replaced. The server
reads its key at startup, so restart the world afterwards.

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
        staged.append(write_atomic(path, sources[path]))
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

    print("New login keys: " + ", ".join(f"{d} ({KEY_BITS[d]}-bit)" for d in keys) + f"; patched {', '.join(clients)}.")
    print("Restart the world to load it.")


if __name__ == "__main__":
    main()
