from pr151_common import *
from actions.run import Run
from actions.proj import npc_screen
r = Run('Monks Friend blanket', 'pr151 l', 'ptc647a', 2)
right_click_choose(981,560,'Use','Jug of water'); time.sleep(.8)
idx=[n[0] for n in npcs() if n[3]=='Brother Cedric'][0]
p = npc_screen(idx); print(p, flush=True)
hover(p[0],p[1]); time.sleep(.5); print(menu(), flush=True)
click(p[0],p[1]); time.sleep(4)
for _ in range(60):
    note()
    o = options()
    if o:
        print('OPTS', o, flush=True)
        for pk in ("happy","Yes"):
            if any(pk in x for x in o): choose(pk, 2.5); break
        else: choose(o[0], 2.5)
        continue
    if not dialogue_open():
        time.sleep(1.5)
        if not dialogue_open(): break
    else: continue_dialogue(1.5)
capture('cedric after jug', r)
print([o for s,o in inv.inventory()], flush=True)
