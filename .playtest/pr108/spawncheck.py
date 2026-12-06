"""Ground-spawn PR check. PT_PORT=9343 OUT=dir PR=95 python3 flows/spawncheck.py "x z l name" ...
Each sample: logout, move service to the spawn tile (pr<PR>), login, right-click the tile, expect Take <name>, take it, expect it in inventory. Writes OUT/res.json"""
import sys, os, time, json
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ.setdefault('PT_PORT', '9343')
from actions import *
from actions.login import login, logout
from actions.interact import tile_xy, right_click_at, pick_menu, inv_open
from actions.inv import inventory
from actions.proj import messages
R = os.path.expanduser('~/src/majula-playtest/run/p9343/')
PR = os.environ['PR']; OUT = os.environ['OUT']; os.makedirs(OUT, exist_ok=True)
def move(x, z, l):
    for a in range(8):
        try: os.remove(R + 'move.done')
        except OSError: pass
        open(R + 'move.req', 'w').write(f'{x} {z} {l} pr{PR}')
        for _ in range(60):
            time.sleep(2)
            if os.path.exists(R + 'move.done') and open(R + 'move.done').read()[:2] in ('OK', 'FA', 'BA'): break
        d = open(R + 'move.done').read().strip(); print(d)
        if d.startswith('OK'): return d
        if d.startswith('BAD'): continue
        logout(); time.sleep(10)
    return None
res = {}
for s in sys.argv[1:]:
    x, z, l, name = s.split(None, 3); x, z, l = int(x), int(z), int(l); key_ = f'{x}_{z}_{l}'
    try: logout()
    except Exception as e: print('logout', e)
    time.sleep(8)
    d = move(x, z, l)
    if not d: res[key_] = 'move failed'; continue
    login(2, 'ptc647x'); time.sleep(4); p = pos(); r = {'name': name, 'move': d, 'pos': p}
    xy = tile_xy(x, z, 0); r['xy'] = xy
    shot_file(f'{OUT}/{key_}-1-at-spawn.png')
    if xy:
        for dy in (0, -30, -55, -75, -95, 25, -115, -15, -45, -65, -85):
            m = right_click_at(xy[0], xy[1] + dy); ents = [(e.get('op'), e.get('target')) for e in (menu() or [])]; r['menu'] = ents; r['dy'] = dy
            if any(o == 'Take' and name.split()[-1].lower() in (t or '').lower() for o, t in ents): break
            key('Escape'); time.sleep(0.5)
        shot_file(f'{OUT}/{key_}-2-menu.png')
        e = pick_menu('Take', name.split()[-1]); r['took'] = bool(e); time.sleep(3)
        if not e: key('Escape')
    from actions.interact import canvas_rect
    (inv_open() if canvas_rect()[0] > 200 else click(798, 749)); time.sleep(1.5); r['inv'] = [i for i in (inventory() or [])]; r['msgs'] = [m['text'] for m in messages(3)]
    shot_file(f'{OUT}/{key_}-3-inventory.png'); print(key_, r); res[key_] = r
json.dump(res, open(OUT + '/res.json', 'w'), default=str, indent=1)
