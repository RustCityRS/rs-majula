#!/usr/bin/env python3
"""Write canon.tsv (id, kind, speaker, text) from a spec's [[dialogue]] for matrix.sh (no tokens).

usage: spec_canon.py <spec.toml> > canon.tsv
Speakers: player -> chatplayer PLAYER, choice -> menu, mesbox/objbox as is, anything else chatnpc <npc>.
"""
import sys
import tomllib

if len(sys.argv) != 2:
    sys.exit(__doc__)
d = tomllib.load(open(sys.argv[1], "rb"))
for e in d.get("dialogue", []):
    sp = e["speaker"]
    kind, who = {"player": ("chatplayer", "PLAYER"), "choice": ("menu", "choice"),
                 "mesbox": ("mesbox", "mesbox"), "objbox": ("objbox", "objbox")}.get(sp, ("chatnpc", sp))
    print("\t".join([e["id"], kind, who, e["text"].replace("\t", " ")]))
