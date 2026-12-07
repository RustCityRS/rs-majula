"""PR #101 heal: get hit by a Lumbridge goblin, read orb (A), eat cooked crayfish slot 12, read orb (B)."""
import time, hashlib
from actions import *
from actions.core import shot_file, region
import actions.inv as inv
D='/tmp/claude-1000/s/605296668132/scratchpad/'
def h(): return hashlib.md5(repr(region(934,50,30,16)).encode()).hexdigest()
from actions.core import click
click(799,749); time.sleep(1)
base=h(); print('POS',pos(),flush=True)
t0=time.time(); hit=False
while time.time()-t0<110:
    e=click_npc('Goblin','Attack',tries=1); print('atk',e and e['target'],flush=True)
    for _ in range(8):
        time.sleep(1)
        if h()!=base: hit=True; break
    if hit: break
print('HIT',hit,flush=True)
if hit:
    shot_file(D+'A.png'); inv.inv_op(12,'Eat'); time.sleep(0.6); shot_file(D+'B.png'); print('EATEN',flush=True)
