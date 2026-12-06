from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 f', 'ptc647a', 2)
click(5,5); time.sleep(.3)
before = [o for s,o in inv.inventory()]
right_click_choose(632,436,'Take',"Child's blanket"); time.sleep(4)
after = [o for s,o in inv.inventory()]
print('blanket 90 in pack:', 90 in after, 90 in before, flush=True); capture('took blanket', r)
print(proj.messages(3))
