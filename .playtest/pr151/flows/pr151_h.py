from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 h', 'ptc647a', 2)
right_click_choose(955,329,'Open','Door'); time.sleep(6); print(pos(), flush=True); capture('monastery door', r)
print(walk_to(2604,3210,leg=5,tries=14), pos(), flush=True)
print([n for n in npcs() if n[3]=='Brother Omad'])
