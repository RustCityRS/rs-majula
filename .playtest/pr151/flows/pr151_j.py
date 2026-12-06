from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 j', 'ptc647a', 2)
capture('cedric', r)
talk('Brother Cedric', picks=('water','Yes, I','happy'), maxn=60)
capture('cedric talk1', r)
print([o for s,o in inv.inventory()], flush=True)
