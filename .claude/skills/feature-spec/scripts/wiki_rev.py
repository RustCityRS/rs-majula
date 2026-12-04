#!/usr/bin/env python3
"""Print the 2011 wiki mirror's revision of a page: newest revision before the cutoff.
usage: wiki_rev.py "<Title>" [--before 2011-05-23] [--meta]   (--meta: only revid/timestamp/length)"""
import json, sys, urllib.parse, urllib.request
API = "https://wiki.runescape.tylertelis.com/api.php"
args = sys.argv[1:]
before = "2011-05-23"
if "--before" in args:
    i = args.index("--before"); before = args[i + 1]; del args[i:i + 2]
meta = "--meta" in args
title = [a for a in args if a != "--meta"][0]
q = {"action": "query", "prop": "revisions", "titles": title, "rvlimit": 1, "rvdir": "older",
     "rvstart": before + "T00:00:00Z", "rvprop": "ids|timestamp|content", "rvslots": "main",
     "format": "json", "formatversion": 2, "redirects": 1}
d = json.load(urllib.request.urlopen(API + "?" + urllib.parse.urlencode(q), timeout=30))
p = d["query"]["pages"][0]
if "revisions" not in p:
    print(f"NO REVISION before {before}: {title}"); sys.exit(1)
r = p["revisions"][0]; text = r["slots"]["main"]["content"]
print(f"# {p['title']} revid={r['revid']} ts={r['timestamp']} len={len(text)}")
if not meta: print(text)
