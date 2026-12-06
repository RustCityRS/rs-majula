from pr151_common import *
from actions.proj import tile_screen
def ct(x,z,wait=2.5):
    p=tile_screen(x,z,h=0)
    if not p: print('offscreen',x,z); return False
    click(p[0],p[1]); time.sleep(wait); print('->',x,z,pos(),flush=True); return True
