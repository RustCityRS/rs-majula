#!/usr/bin/env python3
"""Turn the dialogue in RuneScript files into [[dialogue]] stubs for a spec.

usage: extract_dialogue.py --source <source-id> --status <gap|single|settled> --npc <npc> [--prefix <id-prefix>] file.rs2 ...

Each ~chatnpc/~chatplayer/~p_choiceN/~mesbox/~objbox call (commented-out lines skipped) becomes
one stub with its text, expression, branch (the enclosing [label,...] or trigger) and impl
path:line. The stubs only say what the code says now: a person or agent still has to check each
line against the sources and set its sources and status. Never paste stubs in unchecked.
"""
import argparse
import pathlib
import re

ROOT = pathlib.Path(__file__).resolve().parents[4]
CALL = re.compile(r"~(chatnpc|chatplayer|p_choice\d|mesbox|objbox)\((.*)\);\s*$")
HEADER = re.compile(r"^\[([a-z0-9_]+),([a-z0-9_]+)\]")
STRING = re.compile(r'"((?:[^"\\]|\\.)*)"')
EXPR = re.compile(r"^<p,([a-z_]+)>")


def toml_str(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--source", required=True)
    ap.add_argument("--status", required=True)
    ap.add_argument("--npc", required=True)
    ap.add_argument("--prefix", default="d")
    ap.add_argument("--recording", help="source id to add when the comment above a line cites a recording")
    ap.add_argument("files", nargs="+")
    a = ap.parse_args()
    n = 0
    for f in a.files:
        p = pathlib.Path(f).resolve()
        branch, npc, comment = "?", a.npc, ""
        for i, line in enumerate(p.read_text().splitlines(), 1):
            s = line.strip()
            h = HEADER.match(s)
            if h:
                branch = f"{h.group(1)},{h.group(2)}"
                if h.group(1).startswith("opnpc"):
                    npc = h.group(2)
                elif h.group(1) != "label":
                    npc = a.npc
                comment = ""
                continue
            if s.startswith("//"):
                comment = (comment + " " + s.lstrip("/ ")).strip()
                continue
            m = CALL.search(s)
            if not m:
                comment = ""
                continue
            kind, body = m.groups()
            strings = STRING.findall(body)
            if not strings:
                continue
            n += 1
            if kind.startswith("p_choice"):
                speaker, expr, text = "choice", "", " | ".join(strings)
            else:
                text = strings[0]
                em = EXPR.match(text)
                expr = em.group(1) if em else ""
                text = EXPR.sub("", text)
                speaker = {"chatnpc": npc, "chatplayer": "player"}.get(kind, kind)
            print("[[dialogue]]")
            print(f'id = "{a.prefix}{n:03d}"')
            print(f"speaker = {toml_str(speaker)}")
            if expr:
                print(f"expression = {toml_str(expr)}")
            print(f"text = {toml_str(text)}")
            print(f"branch = {toml_str(branch)}")
            print(f'impl = "{p.relative_to(ROOT)}:{i}"')
            srcs, status = [a.source], a.status
            if comment:
                print(f"note = {toml_str(comment)}")
                if a.recording and "recording" in comment:
                    srcs.append(a.recording)
                    status = "single" if status == "gap" else status
            print("sources = [" + ", ".join(f'"{x}"' for x in srcs) + "]")
            print(f'status = "{status}"')
            comment = ""
            print()


if __name__ == "__main__":
    main()
