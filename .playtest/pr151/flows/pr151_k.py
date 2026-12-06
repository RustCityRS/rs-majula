from pr151_common import *
from actions.run import Run
from actions.proj import npc_screen
r = Run('Monks Friend blanket', 'pr151 k', 'ptc647a', 2)
click(799,749); time.sleep(1)
click(981,560,btn='right'); time.sleep(.6); m=[(e['op'],e['target']) for e in menu()]; print(m, flush=True); click(5,5)
if not any('Jug' in t for o,t in m): raise SystemExit('pack not open')
right_click_choose(981,560,'Use','Jug of water'); time.sleep(.8)
idx=[n[0] for n in npcs() if n[3]=='Brother Cedric'][0]
p = npc_screen(idx); print('npc', p, flush=True)
click(p[0],p[1],btn='right'); time.sleep(.6); print([(e['op'],e['target']) for e in menu()], flush=True)
