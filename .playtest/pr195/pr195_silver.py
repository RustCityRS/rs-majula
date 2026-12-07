"""#195: Al Kharid silver rock. PT_PORT=9343 OUT=dir python3 flows/pr195_silver.py (start logged in at 3292,3298 with Mining 20 + pickaxe)"""
import sys, os, time, json
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ.setdefault('PT_PORT', '9343')
from actions import *
from actions.interact import tile_xy, right_click_at, pick_menu, inv_open, canvas_rect
from actions.inv import inventory
from actions.proj import messages
OUT = os.environ['OUT']; os.makedirs(OUT, exist_ok=True); r = {}
def mine(tag):
    xy = tile_xy(3292, 3299, 0); r[tag + '_xy'] = xy
    for dy in (0, -30, -55, -80, 25, -15, -45, -65):
        right_click_at(xy[0], xy[1] + dy); ents = [(e['op'], e['target']) for e in (menu() or [])]
        if any(o == 'Mine' for o, t in ents): break
        key('Escape'); time.sleep(0.4)
    r[tag + '_menu'] = ents; shot_file(f'{OUT}/{tag}-1-menu.png')
    e = pick_menu('Mine'); r[tag + '_clicked'] = bool(e); time.sleep(10)
    shot_file(f'{OUT}/{tag}-2-after.png')
    (inv_open() if canvas_rect()[0] > 200 else click(798, 749)); time.sleep(1.5)
    r[tag + '_inv'] = inventory(); r[tag + '_msgs'] = [m['text'] for m in messages(6)]; r[tag + '_stats'] = stats()
    shot_file(f'{OUT}/{tag}-3-inv.png')
r['start'] = (pos(), stats()); mine('first'); time.sleep(3); mine('second')
json.dump(r, open(OUT + '/res.json', 'w'), default=str, indent=1); print(json.dumps(r, default=str)[:3000])
