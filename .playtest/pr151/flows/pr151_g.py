from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 g', 'ptc647a', 2)
right_click_choose(542,334,'Climb-up','Ladder'); time.sleep(6)
print(pos(), flush=True); capture('back on surface', r)
