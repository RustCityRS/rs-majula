from pr151_common import *
from actions.proj import npc_screen
def hit_omad(tries=12):
    for i in range(tries):
        ns=[n for n in npcs() if n[3]=='Brother Omad']
        if not ns: time.sleep(.5); continue
        n=ns[0]
        for h in (60,100,30,None):
            p=npc_screen(n[0],h=h)
            if not p: continue
            hover(p[0],p[1])
            if any(e['op']=='Talk-to' and 'Omad' in e['target'] for e in menu()):
                right_click_choose(p[0],p[1],'Talk-to','Brother Omad'); return True
    return False
