from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 d', 'ptc647a', 2)
right_click_choose(630,446,'Open','Large door'); time.sleep(4); capture('den door opened', r)
print(walk_to(2570,9605,leg=4,tries=14),pos(),flush=True)
capture('at blanket table', r)
