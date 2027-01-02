"""The same with SDL (pygame), the library many games use for their window and keyboard, full screen."""
import pygame as p, sys, json, threading, os
sp=sys.argv[2]; p.init(); s=p.display.set_mode((0,0),p.FULLSCREEN); f=p.font.SysFont("segoeui",44); c=p.time.Clock()
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from chat import Chat
X=Chat(); N={p.KSCAN_A:"a",p.KSCAN_C:"c",p.KSCAN_V:"v",p.KSCAN_K:"k",p.KSCAN_X:"x",p.KSCAN_LEFT:"left",p.KSCAN_RIGHT:"right",p.KSCAN_HOME:"home"}
def rep():
    import os,time
    for _ in range(100):
        try: return os.replace(sp+'.t',sp)
        except OSError: time.sleep(.005)
def orders():
    for line in sys.stdin:
        o=json.loads(line)
        if "text" in o: X.put(o["text"],o["a"],o["c"])
        if "type" in o: X.insert(o["type"])
        open(sp+".t","w",encoding="utf-8").write(json.dumps(dict(X.state(),hwnd=p.display.get_wm_info()["window"],n=o["n"]))); rep()
threading.Thread(target=orders,daemon=True).start()
while True:
    for e in p.event.get():
        if e.type==p.QUIT: sys.exit()
        if e.type==p.KEYDOWN:
            if e.scancode in N: X.key(N[e.scancode],bool(e.mod&p.KMOD_CTRL),bool(e.mod&p.KMOD_SHIFT),p.scrap.put_text,p.scrap.get_text)
    s.fill((20,30,60)); s.blit(f.render("Stand-in game (SDL)   Chat: "+X.text[:40],True,(255,255,255)),(80,300)); p.display.flip(); c.tick(60)
