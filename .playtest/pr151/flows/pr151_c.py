from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 c', 'ptc647a', 2)
capture('ladder appears', r)
right_click_choose(517,400,'Climb-down','Ladder'); time.sleep(6)
print(pos(), flush=True); capture('in thieves den', r)
