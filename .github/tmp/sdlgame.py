"""The same with SDL (pygame), the library many games use for their window and keyboard, full screen."""
import pygame as p, sys, json, threading, os
sp=sys.argv[2]; p.init(); s=p.display.set_mode((0,0),p.FULLSCREEN); f=p.font.SysFont("segoeui",44); c=p.time.Clock()
S=dict(text="",sel=0,ctrlk=0,seen=[])
def rep():
    import os,time
    for _ in range(100):
        try: return os.replace(sp+'.t',sp)
        except OSError: time.sleep(.005)
def orders():
    for line in sys.stdin:
        o=json.loads(line)
        if "text" in o: S.update(text=o["text"],sel=len(o["text"]) if o.get("sel") else 0,ctrlk=0,seen=[])
        open(sp+".t","w",encoding="utf-8").write(json.dumps(dict(S,hwnd=p.display.get_wm_info()["window"],n=o["n"]))); rep()
threading.Thread(target=orders,daemon=True).start()
while True:
    for e in p.event.get():
        if e.type==p.QUIT: sys.exit()
        if e.type==p.KEYDOWN:
            ctrl,shift=e.mod&p.KMOD_CTRL,e.mod&p.KMOD_SHIFT; S["seen"]=(S["seen"]+[("Ctrl+" if ctrl else "")+p.key.name(e.key)])[-12:]
            sc=e.scancode
            if ctrl and sc==p.KSCAN_C and S["sel"]: p.scrap.put_text(S["text"][-S["sel"]:])
            elif ctrl and sc==p.KSCAN_V: S["text"]=(S["text"][:-S["sel"]] if S["sel"] else S["text"])+p.scrap.get_text(); S["sel"]=0
            elif ctrl and sc==p.KSCAN_A: S["sel"]=len(S["text"])
            elif ctrl and sc==p.KSCAN_K: S["ctrlk"]+=1
            elif shift and sc==p.KSCAN_LEFT: S["sel"]=min(len(S["text"]),S["sel"]+1)
    s.fill((20,30,60)); s.blit(f.render("Stand-in game (SDL)   Chat: "+S["text"],True,(255,255,255)),(80,300)); p.display.flip(); c.tick(60)
