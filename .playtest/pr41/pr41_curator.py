"""PR #41: Shield of Arrav curator talk + Use-shield from tiles about him (647). Needs blackarmgang=9, arravshield1 in backpack."""
import time
from actions import *
from actions.core import shot_file, click
from actions.interact import goto, chat_groups, advance
import actions.inv as inv
D='/tmp/claude-1000/s/605296668132/scratchpad/p41_'
def cur():
    n=[n for n in npcs() if n[3]=='Curator Haig Halen' or n[3].startswith('Curator')]
    return n[0] if n else None
def msgs(): return [m['text'] for m in proj.messages(6)]
click(799,749); time.sleep(1)
res={}
for side,(dx,dz) in (('N',(0,2)),('E',(2,0)),('S',(0,-2)),('W',(-2,0))):
    c=cur(); print(side,'curator',c,'me',pos(),flush=True)
    if not c: continue
    try: goto(c[1]+dx,c[2]+dz,near=0)
    except Exception as e: print('goto',e)
    e=click_npc('Curator','Talk-to',tries=2)
    time.sleep(3); g=chat_groups(); print(side,'tile',pos(),'talk',bool(e),'chat',g,flush=True)
    shot_file(D+'talk_'+side+'.png'); res[side]=(pos(),bool(e),bool(g))
    for _ in range(6):
        if not chat_groups(): break
        advance(1)
    time.sleep(1)
print('RES',res,flush=True)
# Use the shield on the curator
c=cur(); print('use at',pos(),c,flush=True)
inv.inv_op(inv.find_item('Broken shield') if inv.find_item('Broken shield') is not None else 0,'Use'); time.sleep(0.5)
e=click_npc('Curator','Use',tries=2); time.sleep(3)
print('USE',e and e['target'],chat_groups(),flush=True)
shot_file(D+'use.png')
for _ in range(14):
    if not chat_groups(): break
    advance(1)
print('MSG',msgs(),inv.inventory(),flush=True)
