from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 e', 'ptc647a', 2)
click(632,436,btn='right'); time.sleep(.6); print([(e['op'],e['target']) for e in menu()], flush=True)
