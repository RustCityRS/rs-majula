from pr151_common import *
import sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from actions.run import Run
r = Run('Monks Friend omad start', 'pr151 a', 'ptc647a', 2)
print('START', pos(), flush=True)
capture('omad before')
talk('Brother Omad', ("Why can't you sleep?", "Why would they steal", "Can I help at all?"))
capture('omad end')
print('DONE', len(seen), flush=True)
