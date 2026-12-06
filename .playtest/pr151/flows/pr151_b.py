from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 b', 'ptc647a', 2)
print(walk_to(2562, 3223), pos(), flush=True)
time.sleep(4); capture('at ring of stones')
print([m['text'] if isinstance(m,dict) else m for m in proj.messages(4)], flush=True)
print('DONE', flush=True)
