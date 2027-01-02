"""One chat line: text, a caret and a selection, and what it knows of the keyboard."""
import time
class Chat:
    def __init__(s,home=True,all_=True): s.home,s.all=home,all_; s.put("",0,0)
    def put(s,text,a,c): s.text,s.a,s.c,s.t,s.seen,s.ctrlk,s.pressed=text,a,c,0,0,0,0
    def sel(s): return s.text[min(s.a,s.c):max(s.a,s.c)]
    def insert(s,t): lo,hi=min(s.a,s.c),max(s.a,s.c); s.text=s.text[:lo]+t+s.text[hi:]; s.a=s.c=lo+len(t); s.t=time.perf_counter()
    def move(s,to,shift): s.c=max(0,min(len(s.text),to)); s.a=s.a if shift else s.c
    def key(s,name,ctrl,shift,copy,paste):
        s.seen+=1
        if ctrl:
            if name=="a" and s.all: s.a,s.c=0,len(s.text)
            elif name=="c" and s.sel(): copy(s.sel())
            elif name=="x" and s.sel(): t=s.sel(); s.insert(""); copy(t)
            elif name=="v": s.insert(paste())
            elif name=="k": s.ctrlk+=1
        elif name=="left": s.move((min(s.a,s.c) if s.a!=s.c and not shift else s.c-1),shift)
        elif name=="right": s.move((max(s.a,s.c) if s.a!=s.c and not shift else s.c+1),shift)
        elif name=="home": s.home and s.move(0,shift)
        elif name in "acvkx": s.insert(name)     # a letter without its Ctrl is typed, over what is selected
    def state(s): return dict(text=s.text,sel=s.sel(),t=s.t,ctrlk=s.ctrlk)
