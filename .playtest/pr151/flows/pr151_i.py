from pr151_common import *
from actions.run import Run
r = Run('Monks Friend blanket', 'pr151 i', 'ptc647a', 2)
capture('before omad', r)
talk('Brother Omad', picks=("Who's Brother Cedric", 'Where should I look', 'Yes', 'something else'), maxn=90)
capture('omad done', r)
print(seen, flush=True)
