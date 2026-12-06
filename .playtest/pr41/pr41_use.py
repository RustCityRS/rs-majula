"""PR #41: Use Broken shield (763) on the curator; left-click npc with the item selected (menu entry 'Use Broken shield -> Curator')."""
import sys, time
from actions import *
from actions.core import shot_file
from actions.interact import chat_groups, advance
from actions.proj import npc_screen, face
from actions.flowkit import _closer
import actions.inv as inv
from actions.screen import right_click_choose
D='/tmp/claude-1000/s/605296668132/scratchpad/p41u_'
def cur(): return [n for n in npcs() if n[3].startswith('Curator')][0]
def cnt(i): return sum(1 for s,o in inv.inventory() if o==i)
CERT=int(sys.argv[1])

for rnd in range(4):
    before=(cnt(763),cnt(CERT)); c=cur(); _closer(c[1],c[2],near=2); c=cur()
    slot=[s for s,o in inv.inventory() if o==763][0]
    click(927,545); time.sleep(0.6)
    ux,uy=868+(slot%4)*42, 285+(slot//4)*36
    print('use entry',right_click_choose(ux,uy,'Use','Broken'),flush=True); time.sleep(0.5)
    done=None
    for att in range(6):
        c=cur(); face(c[1],c[2])
        for f in (0.5,0.3,0.7,0.15):
            p=npc_screen(c[0],f=f,margin=6)
            if not p: continue
            hover(*p); time.sleep(0.3)
            if any(e['op']=='Use' and 'Curator' in e['target'] for e in menu()):
                done=right_click_choose(p[0],p[1],'Use','Curator'); break
        if done: break
        _closer(c[1],c[2],near=2)
    print(rnd,'me',pos(),'cur',cur()[1:3],'use-on-curator',done,flush=True)
    time.sleep(4); shot_file(D+str(rnd)+'.png')
    for _ in range(14):
        if not chat_groups(): break
        advance(1)
    time.sleep(1)
    print(rnd,'before',before,'after',(cnt(763),cnt(CERT)),[m['text'] if isinstance(m,dict) else m for m in proj.messages(2)],flush=True)
