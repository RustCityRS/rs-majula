import os, sys, time
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
from actions import *
from actions.flowkit import click_npc, capture
from actions.dialogue import continue_dialogue, options, choose, say, dialogue_open
seen = []
def note():
    t = say()
    if t and (not seen or seen[-1] != t): seen.append(t); print('SAY', t, flush=True)
def talk(npc, picks=(), maxn=70, op='Talk-to'):
    """talk to npc, play the dialogue; at an option box pick the first of `picks` present (else first option). Prints every box."""
    if not dialogue_open(): print('click', npc, click_npc(npc, op, tries=3), flush=True)
    time.sleep(3)
    for _ in range(maxn):
        note()
        o = options()
        if o:
            print('OPTS', o, flush=True)
            for p in picks:
                if any(p in x for x in o): choose(p, 2.5); break
            else: choose(o[0], 2.5)
            continue
        if not dialogue_open():
            time.sleep(1.5)
            if not dialogue_open(): break
        else: continue_dialogue(1.5)
    note()
