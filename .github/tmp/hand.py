import os,sys; here=os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0,here); sys.argv=["hand"]+sys.argv[1:]
import low, faulthandler
faulthandler.dump_traceback_later(420,exit=True)
from lab import *
import ctypes as C
what=sys.argv[1]; bad=[]; T=os.environ["RUNNER_TEMP"]
subprocess.run(["icacls",T,"/grant",os.environ["USERNAME"]+":(OI)(CI)F","/Q"],capture_output=True)
u.GetForegroundWindow.restype=H; k.GlobalLock.restype=C.c_void_p; k.GlobalLock.argtypes=[C.c_void_p]; k.GlobalUnlock.argtypes=[C.c_void_p]; k.GlobalSize.restype=C.c_size_t; k.GlobalSize.argtypes=[C.c_void_p]; k.GlobalAlloc.restype=C.c_void_p; k.GlobalAlloc.argtypes=[W.UINT,C.c_size_t]
u.GetClipboardData.restype=C.c_void_p; u.SetClipboardData.argtypes=[W.UINT,C.c_void_p]; u.SetClipboardData.restype=C.c_void_p; u.OpenClipboard.argtypes=[H]; u.keybd_event.argtypes=[C.c_ubyte,C.c_ubyte,W.DWORD,C.c_size_t]
u.CreateWindowExW.restype=H; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,H,W.HMENU,W.HINSTANCE,C.c_void_p]
OWNER=u.CreateWindowExW(0,"STATIC","owner",0,0,0,0,0,H(-3),None,None,None)
def ev(v,up): u.keybd_event(v,u.MapVirtualKeyW(v,0),2 if up else 0,low.MARK)
def key(*v,hold=.05):
    for x in v: ev(x,0); time.sleep(.02)
    time.sleep(hold)
    for x in reversed(v): ev(x,1)
def front(h):
    for _ in range(20):
        if u.GetForegroundWindow()==h: time.sleep(.3); return
        ev(0x87,0); ev(0x87,1); u.SetForegroundWindow(h); time.sleep(.12)
    print("!! not in front",h,u.GetForegroundWindow(),flush=True)
def opened(o=None):
    for _ in range(40):
        if u.OpenClipboard(o): return True
        time.sleep(.02)
def clip(d=None,owner=None,put=False):
    """Reads {format: bytes}, or puts it."""
    opened(owner); o={}
    if put:
        u.EmptyClipboard()
        for f,b in d.items(): h=k.GlobalAlloc(2,len(b)); C.memmove(k.GlobalLock(h),b,len(b)); k.GlobalUnlock(h); u.SetClipboardData(f,h)
    else:
        f=u.EnumClipboardFormats(0)
        while f:
            if f not in (2,3,9,14):
                h=u.GetClipboardData(f)
                if h: p=k.GlobalLock(h); o[f]=C.string_at(p,k.GlobalSize(h)); k.GlobalUnlock(h)
            f=u.EnumClipboardFormats(f)
    u.CloseClipboard(); return o
def text(t=None,owner=None):
    if t is not None: return clip({13:(t+"\0").encode("utf-16-le")},owner,True)
    b=clip().get(13); return b.decode("utf-16-le").split("\0")[0] if b else None
class Game:
    n_=0
    def __init__(s,mode,elevated=True):
        Game.n_+=1; s.sp=os.path.join(T,f"game-{Game.n_}.json"); s.n=0; f="sdlgame.py" if mode.startswith("sdl") else "game.py"
        s.p=(subprocess.Popen if elevated else low.popen)([sys.executable,os.path.join(here,f),mode,s.sp],stdin=subprocess.PIPE,text=True); time.sleep(2.5); s.h=next(r for r in (s.ask() for _ in range(15)) if r)["hwnd"]
        print(f"== game {mode}: elevated, integrity {low.what(s.p.pid)}",flush=True); atexit.register(s.p.kill)
    def ask(s,**o):
        s.n+=1; s.p.stdin.write(json.dumps(dict(o,n=s.n))+"\n"); s.p.stdin.flush()
        for _ in range(200):
            try:
                r=json.load(open(s.sp,encoding="utf-8"))
                if r["n"]==s.n: return r
            except (OSError,ValueError): pass
            time.sleep(.02)
    def put(s,t,sel=True): s.ask(text=t,a=0 if sel else len(t),c=len(t)); time.sleep(.05)
class Lite(App):
    """LiteTray as a usual person runs it: not elevated."""
    def __init__(s,name,more,exe="new",wait=3.5):
        s.name=name; s.dir=os.path.join(T,"app-"+name); shutil.rmtree(s.dir,ignore_errors=True); os.makedirs(s.dir+"/LiteTray"); s.ini=s.dir+"/LiteTray/settings.ini"; os.makedirs(s.dir+"/demo")
        open(s.ini,"w",encoding="utf-8").write("[general]\nfirst_run_done = true\nlayout_fix = true\ncheck_updates = false\n"+more)
        s.p=low.popen([os.path.abspath(f"bin/{exe}.exe")],env=dict(os.environ,APPDATA=s.dir,LITETRAY_LOG="1",LITETRAY_DEMO=s.dir+"/demo")); s.pid=s.p.pid; atexit.register(s.kill); time.sleep(wait); s.say("elevated, integrity",low.what(s.pid)); s.at_=0
    def log(s):
        try: l=[x.strip() for x in open(s.dir+"/LiteTray/log.txt",encoding="utf-8",errors="replace") if "layout fix" in x]
        except OSError: return []
        n=l[s.at_:]; s.at_=len(l); return [x[x.index("layout fix"):] for x in n]
def check(a,label,got,want):
    ok=got==want; a.say(("ok   " if ok else "WRONG ")+label+f": {got!r}"+("" if ok else f", want {want!r}"))
    if not ok: bad.append((a.name,label))
AR="السلام"; K=(0x11,0x4B); CC=(0x11,0x43); CV=(0x11,0x56); UNDO=(0x11,0x10,0x5A); TOAR=(0x11,0x12,0x41); TOEN=(0x11,0x12,0x45)
other=subprocess.Popen([sys.executable,"-c","import tkinter as t;r=t.Tk();r.title('other app');r.geometry('300x120+20+20');r.mainloop()"]); atexit.register(other.kill); time.sleep(1.5)
def away(): front(u.FindWindowW("TkTopLevel","other app"))
GAMES="fix_in_games = true\n"
NOTICES=[]
def act(*keys,wait=.45):
    key(*keys); t=time.time()
    while time.time()-t<wait:
        if LIVE and LIVE[0].notice(): NOTICES.append(keys); break
        time.sleep(.03)
    time.sleep(max(0,wait-(time.time()-t)))
LIVE=[]
def hand(mode):
    g=Game(mode); windowed="win" in mode
    if mode=="msg":
        # Does Windows drop keys from below? A small program presses K ten times with the game in front.
        front(g.h); g.put(""); n0=len(low.seen); low.popen([sys.executable,"-c","import ctypes,time\nu=ctypes.windll.user32\nfor _ in range(10): u.keybd_event(0x4B,0,0,0); u.keybd_event(0x4B,0,2,0); time.sleep(.01)"]).wait(); time.sleep(.3)
        print(f"a normal program pressed K 10 times: the elevated game got {g.ask()['seen']}, the watch saw {len(low.seen)-n0}",flush=True)
        a=Lite("v250",GAMES,"main"); away(); front(g.h); g.put("hgsghl"); act(*CC); act(*K); a.say("v2.5.0:",a.log(),"clipboard",text(),"notice",len(a.notice())); shot("v250-notice"); a.stop()
    a=Lite("new-"+mode,("" if windowed else GAMES)+"language = ar\nnotice_style = ring\n"); n0=len(low.seen); LIVE[:]=[a]
    away(); text("kept"); front(g.h); g.ask()
    # Old text, copied elsewhere before the game came to the front.
    g.put("hgsghl"); act(*K); check(a,"old text copied elsewhere",(text(),a.log()),("kept",["layout fix: skipped (nothing copied)"])); shot(f"{mode}-copy-first")
    b={13:"hgsghl elsewhere\0".encode("utf-16-le")}; clip(b,OWNER,True); act(*K); check(a,"another program copies while the game is in front",(text(),a.log()),("hgsghl elsewhere",["layout fix: skipped (nothing copied)"]))
    FIXED="layout fix: fixed on the clipboard (app run as administrator)"; BACK="layout fix: put back on the clipboard (app run as administrator)"
    def copy(t): g.put(t); act(*CC,wait=.2); text()==t or a.say("!! the game did not copy",t,text())
    # Ctrl held all the way, C then K quickly: as people do it.
    g.put("hgsghl"); ev(0x11,0); time.sleep(.03); ev(0x43,0); time.sleep(.05); ev(0x43,1); time.sleep(.05); t=time.perf_counter(); ev(0x4B,0)
    while text()!=AR and time.perf_counter()-t<2: time.sleep(.004)
    ms=(time.perf_counter()-t)*1000; ev(0x4B,1); ev(0x11,1); time.sleep(.45); check(a,"English keys to Arabic",(text(),a.log()),(AR,[FIXED])); a.say(f"on the clipboard {ms:.0f} ms after K, Ctrl still held"); shot(f"{mode}-fixed")
    act(*K); check(a,"pressed again",(text(),a.log()),("hgsghl",[BACK])); shot(f"{mode}-back")
    act(*K); check(a,"and again",(text(),a.log()),(AR,[FIXED]))
    act(*CV); r=g.ask(); check(a,"pasted in the game",r["text"],AR)
    act(*UNDO); check(a,"undo",(text(),a.log()),("hgsghl",[BACK])); act(*UNDO); check(a,"undo again",(text(),a.log()),("hgsghl",["layout fix: skipped (nothing to undo)"]))
    copy("اثممخ"); act(*K); check(a,"Arabic keys to English",text(),"hello"); act(*TOAR); check(a,"to Arabic after it",text(),"اثممخ"); act(*TOAR); check(a,"to Arabic once more",(text(),a.log()[-1]),("اثممخ","layout fix: skipped (nothing to fix)"))
    copy("hgsghl ugd;l\nhgsghl"); act(*TOAR); check(a,"two lines, forced",text().replace("\r",""),"السلام عليكم\nالسلام"); copy(AR); act(*TOEN); check(a,"forced to English (lam-alef is the B key)",text(),"hgsbl"); a.log()
    copy("12345"); act(*K); check(a,"no letters",(text(),a.log()),("12345",["layout fix: skipped (nothing to fix)"])); shot(f"{mode}-nothing")
    dib=bytes([40,0,0,0,2,0,0,0,2,0,0,0,1,0,32,0])+bytes(24)+bytes(range(16))
    for who in (None,OWNER,g.h if False else None): clip({8:dib},who,True); c=clip(); act(*K); check(a,"a picture",(clip()==c,a.log()),(True,["layout fix: skipped (nothing copied)"]))
    opened(); u.EmptyClipboard(); u.CloseClipboard(); act(*K); check(a,"nothing on the clipboard",(clip(),a.log()),({},["layout fix: skipped (nothing copied)"]))
    copy("hgsghl"); act(*K); a.log(); time.sleep(22); act(*K); check(a,"pressed again after the worker has gone",(text(),a.log()),("hgsghl",[BACK]))
    copy("hgsghl"); act(*K); a.log(); act(*CC); away(); text("copied in between"); front(g.h); act(*K); check(a,"something else copied in between",(text(),a.log()),("copied in between",["layout fix: skipped (nothing copied)"])); act(*UNDO); check(a,"undo then",(text(),a.log()),("copied in between",["layout fix: skipped (nothing to undo)"]))
    check(a,"notices shown",len(NOTICES),0); r=g.ask(); check(a,"keys pressed by any program but the tester",len(low.seen)-n0,0); check(a,"language changes asked of the game",r.get("lang",0),0)
    a.stop(); g.p.kill(); time.sleep(.5)
def same():
    """Where keys do get through, nothing changes: v2.5.0 and the new build side by side."""
    res={}
    for exe in ("main","new"):
        for mode,conf in [("msg",GAMES),("poll",GAMES),("msg-win",""),("msg","")]:
            g=Game(mode,False); a=Lite(f"{exe}-{mode}-{'on' if conf else 'off'}",conf,exe); away(); front(g.h); text("kept"); n0=len(low.seen); g.put("hgsghl"); act(*K,wait=1.5); x=g.ask(); c1=text(); shot(f"same-{exe}-{mode}-{'on' if conf else 'off'}"); act(*UNDO,wait=1.8); y=g.ask()
            g.put("hgsghl",False); act(*K,wait=1.6); z=g.ask(); r=(x["text"],c1,y["text"],z["text"],text(),x["ctrlk"]>0,a.log()); res.setdefault((mode,conf),[]).append(r); a.say(mode,"games on" if conf else "games off",r,"keys from LiteTray seen by the watch:",len(low.seen)-n0); a.stop(); g.p.kill(); time.sleep(.4)
    for m,v in res.items(): print("SAME" if v[0]==v[1] else "DIFFERS",m); v[0]==v[1] or bad.append(m)
    # The elevated game with "Work in games too" off still gets its own Ctrl+K.
    g=Game("msg"); a=Lite("new-off",""); away(); front(g.h); text("kept"); g.put("hgsghl"); act(*K); check(a,"games off, elevated game",(text(),g.ask()["ctrlk"]),("kept",1)); a.stop()
def looks(lang):
    mode_=mode(1920,1080); g=Game("msg")
    for st in STYLES:
        a=Lite(f"{lang}-{st}",GAMES+f"language = {lang}\nnotice_style = {st}\n"); away(); front(g.h)
        box=(SW//2-420,SH-330,SW//2+420,SH-10)
        for n,do in [("copy",None),("fixed","hgsghl"),("back",1),("nothing","123")]:
            if do and do!=1: g.put(do); act(*CC,wait=.2)
            if n=="copy": away(); text("old"); front(g.h)
            act(*K,wait=.9); shot(f"{lang}-{st}-{n}",box); n=="fixed" and st=="ring" and shot(f"{lang}-whole")
        a.stop()
STYLES=["classic","clear","fill","ring","capsule"]
def settings():
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light)
        for on in ("true","false"):
            a=App(f"set-{lang}-{on}",conf(lang,more=f"layout_fix = true\nfix_in_games = {on}\n"),"demo"); a.settings(940,900,page=6)
            a.go(6); a.move(*a.at(330,500) if lang=="ar" else a.at(600,500)); time.sleep(.3)
            for _ in range(30): u.mouse_event(0x800,0,0,C.c_ulong(-120&0xffffffff),0); time.sleep(.03)
            a.stay=1; time.sleep(1); a.pic(f"settings-{lang}-{on}-end"); a.stay=0
            a.stop()
def idle():
    for exe in ("main","new","main","new"):
        a=Lite(f"idle-{exe}-{time.time():.0f}",GAMES,exe); time.sleep(45)
        r=subprocess.run(["bin/footprint.exe",str(a.pid),"60"],capture_output=True,text=True).stdout.splitlines(); a.say("IDLE",r[:1]); a.stop()
CX=(0x11,0x58)
def cut(mode):
    """Two presses: Ctrl+X, Ctrl+V, the Ctrl held all the way."""
    g=Game(mode)
    if mode=="msg":
        front(g.h); a=Lite("v250",GAMES,"main"); away(); front(g.h); g.put("hgsghl"); act(*K); a.say("v2.5.0: notice",len(a.notice())); a.stop()
    a=Lite("new-"+mode,GAMES+"language = ar\nnotice_style = ring\n"); n0=len(low.seen); LIVE[:]=[a]; away(); text("kept"); front(g.h); time.sleep(.5)
    FIXED="layout fix: fixed on the clipboard (app run as administrator)"; BACK="layout fix: put back on the clipboard (app run as administrator)"; UNCLEAR="layout fix: skipped (not clearly in the wrong layout)"
    def two(t,gap,x=0x58):
        """Cut and paste with `gap` between the X let go and the V; what the chat holds then."""
        g.put(t); text("before"); time.sleep(.03); g.ask(); s0=u.GetClipboardSequenceNumber(); ev(0x11,0); time.sleep(.03); ev(x,0); t0=time.perf_counter(); first=None; done=None; time.sleep(.03); ev(x,1); time.sleep(gap); ev(0x56,0); time.sleep(.03); ev(0x56,1); time.sleep(.03); ev(0x11,1); time.sleep(.25); return g.ask()["text"]
    def speed(t):
        g.put(t); s0=u.GetClipboardSequenceNumber(); ev(0x11,0); time.sleep(.03); ev(0x58,0); t0=time.perf_counter(); seq=[]; last=s0
        while time.perf_counter()-t0<.4:
            n=u.GetClipboardSequenceNumber()
            if n!=last: seq.append((time.perf_counter()-t0)*1000); last=n
        ev(0x58,1); ev(0x11,1); time.sleep(.1); return [round(x,1) for x in seq],text()
    # The first one after a rest has to start the worker.
    a.say("cold: the clipboard changed after ms",speed("hgsghl ugd;l")); a.say("warm:",speed("hgsghl ugd;l")); a.log()
    time.sleep(23); check(a,"first after a rest, V 60 ms after X",two("hgsghl ugd;l",.06),"السلام عليكم")
    for gap in (.2,.1,.06,.04,.02,.01,0): got=[two(x,gap) for x in ("hgsghl","اثممخ لعغس",",a hg,qu")]; a.say(f"V {gap*1000:.0f} ms after the X is let go: {sum(x==y for x,y in zip(got,('السلام','hello guys','وش الوضع')))}/3 {got if gap<.05 else ''}")
    a.log()
    for t,w in [("hgsghl ugd;l","السلام عليكم"),("afhf ]og,h","شباب دخلوا"),("ىثثي اثشم","need heal"),("قهلافس فاث لاثسف","rights the best"),("لل","gg"),("ggwp","ggwp"),("need heal","need heal"),("thor diff","thor diff"),("السلام عليكم","السلام عليكم"),("يلا شباب","يلا شباب"),("gg يا شباب","gg يا شباب"),("12345","12345"),("xqzvk","xqzvk"),("صح","صح")]: check(a,f"two presses: {t!r}",two(t,.08),w)
    a.log(); check(a,"Ctrl+C instead of X",two("hgsghl",.08,0x43),"السلام"); a.log()
    g.put("hgsghl"); act(*CX,wait=.3); check(a,"cut",(text(),g.ask()["text"],a.log()[:1]),(AR,"",[FIXED])); act(*K); check(a,"the shortcut brings it back",(text(),a.log()[-1]),("hgsghl",BACK)); act(*CV); check(a,"pasted as it was",g.ask()["text"],"hgsghl")
    g.put("hgsghl"); act(*CX,wait=.3); check(a,"cut again, it was meant to be so",text(),"hgsghl"); act(*K); check(a,"and the shortcut fixes it",text(),AR); a.log()
    g.put("xqzvk"); act(*CX,wait=.3); check(a,"unclear",(text(),a.log()[0]),("xqzvk",UNCLEAR)); act(*K); check(a,"forced with the shortcut",text()!="xqzvk",True); a.log()
    b={13:"hgsghl elsewhere\0".encode("utf-16-le")}; clip(b,OWNER,True); time.sleep(.4); check(a,"another program copies while the game is in front",text(),"hgsghl elsewhere")
    clip({13:("hgsghl ugd;l "*3000+"\0").encode("utf-16-le")},g.h if False else OWNER,True); dib=bytes([40,0,0,0,2,0,0,0,2,0,0,0,1,0,32,0])+bytes(24)+bytes(range(16)); clip({8:dib},None,True); c=clip(); time.sleep(.4); check(a,"a picture",clip()==c,True); a.log()
    away(); text("hgsghl ugd;l"); time.sleep(.4); check(a,"copied in a normal window",(text(),a.log()),("hgsghl ugd;l",[])); front(g.h); time.sleep(.3); check(a,"and after coming back to the game",text(),"hgsghl ugd;l")
    check(a,"notices shown",len(NOTICES),0); r=g.ask(); check(a,"keys pressed by any program but the tester",len(low.seen)-n0,0); check(a,"language changes asked of the game",r.get("lang",0),0); a.stop(); g.p.kill(); time.sleep(.4)
    if mode=="msg":
        for name,m,c in [("games-off","msg",""),("window","msg-win",GAMES)]:
            g=Game(m); a=Lite(name,c); away(); text("kept"); front(g.h); time.sleep(.3); g.put("hgsghl"); act(*CX); check(a,name+": a cut stays as it is",(text(),[x for x in a.log() if "hotkeys" not in x]),("hgsghl",[])); a.stop(); g.p.kill(); time.sleep(.3)
def idlegame():
    g=Game("msg")
    for exe in ("main","new"):
        a=Lite(f"ingame-{exe}",GAMES,exe); away(); front(g.h); time.sleep(40); r=subprocess.run(["bin/footprint.exe",str(a.pid),"60"],capture_output=True,text=True).stdout.splitlines(); a.say("IDLE in the game",r[:1]); a.stop()
def probe():
    for el in (True,False):
        for m in ("msg","raw"):
            g=Game(m,el); o=os.path.join(T,f"p{m}{el}.txt"); p=low.popen([sys.executable,os.path.join(here,"probe.py"),o]); time.sleep(2); away(); front(g.h)
            for k_ in (0x58,0x43): g.put("hgsghl"); key(0x11,k_,hold=.08); time.sleep(.6)
            p.wait(); print("elevated" if el else "normal",m,"\n"+open(o).read(),flush=True); g.p.kill()
import urllib.request,urllib.parse
class ABD(C.Structure): _fields_=[("s",W.DWORD),("h",W.HWND),("m",W.UINT),("e",W.UINT),("r",W.RECT),("l",W.LPARAM)]
def autohide(on):
    a=ABD(); a.s=C.sizeof(a); a.h=u.FindWindowW("Shell_TrayWnd",None); a.l=1 if on else 0; C.WinDLL("shell32").SHAppBarMessage(10,C.byref(a)); time.sleep(2)
    r=W.RECT(); u.SystemParametersInfoW(0x30,0,C.byref(r),0); print(f"== taskbar hides itself: {on}; work area {(r.left,r.top,r.right,r.bottom)}, screen {(u.GetSystemMetrics(0),u.GetSystemMetrics(1))}",flush=True)
u.GetClipboardOwner.restype=H
def owner():
    p=W.DWORD(); h=u.GetClipboardOwner(); h and u.GetWindowThreadProcessId(h,C.byref(p)); return p.value
class Chat:
    """The stand-in for ChatGPT: Electron, a ProseMirror box, its own Ctrl+K, and ChatGPT's window styles."""
    def __init__(s,elevated=False):
        s.p=(subprocess.Popen if elevated else low.popen)([os.path.join(here,"app/node_modules/electron/dist/electron.exe"),"--no-sandbox",os.path.join(here,"app"),json.dumps(dict(titleBarStyle="hidden",titleBarOverlay=True))],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        t0=time.time()
        while time.time()-t0<40:
            try: s.h=s.get("/hwnd",t=2); break
            except OSError as e: why=e; time.sleep(.2)
        else: print("!! the chat app never answered",why,s.p.poll(),[x for x in procs() if "electron" in x[2]],flush=True)
        time.sleep(2); print("== chat app: elevated, integrity",low.what(s.p.pid),flush=True); atexit.register(s.end)
    def get(s,p,c="",t=10): return json.loads(urllib.request.urlopen("http://127.0.0.1:8899"+p+"?c="+urllib.parse.quote(c),timeout=t).read())
    def end(s): subprocess.run(["taskkill","/F","/T","/PID",str(s.p.pid)],capture_output=True)
    def put(s,t): s.get("/js",f"put({json.dumps(t)},true)"); time.sleep(.1)
    def text(s): return s.get("/js","text()")
    def like_chatgpt(s):
        s.get("/win","w.maximize()"); time.sleep(1); r=W.RECT(); u.SystemParametersInfoW(0x30,0,C.byref(r),0)
        u.SetWindowLongW(s.h,-16,C.c_long((u.GetWindowLongW(s.h,-16)&0xffffffff)&~0xC00000).value); u.SetWindowPos(s.h,None,r.left,r.top,r.right-r.left,r.bottom-r.top,0x34); time.sleep(.6)
        q=W.RECT(); u.GetWindowRect(s.h,C.byref(q)); print(f"   maximised as ChatGPT: style {u.GetWindowLongW(s.h,-16)&0xffffffff:#010x} {(q.left,q.top,q.right,q.bottom)}",flush=True)
class Box:
    """The same questions for a stand-in game or window."""
    def __init__(s,mode,elevated): s.g=Game(mode,elevated); s.h=s.g.h; s.p=s.g.p
    def put(s,t): s.g.put(t)
    def text(s): return s.g.ask()["text"]
    def end(s): s.p.kill(); time.sleep(.3)
def usual(a,name,b,reach=True,ctrlk="fix"):
    """Cut and copy are left alone; Ctrl+K fixes in place, or says why not, or is the game's."""
    away(); text("before"); front(b.h); a.log()
    for t in ("hgsghl ugd;l","اثممخ لعغس"):
        for n,x in (("cut",0x58),("copy",0x43)):
            b.put(t); act(0x11,x,wait=.5); o=owner(); check(a,f"{name}: {n}",(text(),o not in [a.pid]+a.kids(),a.log()),(t,True,[])); act(*CV); check(a,f"{name}: pasted after the {n}",b.text(),t)
    text("kept"); b.put("hgsghl"); before=len(a.notice()); act(*K,wait=1.3); n=len(a.notice()); got=(b.text(),text(),[x for x in a.log() if "hotkeys" not in x])
    want={"fix":(AR,"kept",["layout fix: converted ToArabic"]),"admin":("hgsghl","kept",["layout fix: skipped (admin window)"]),"game":("hgsghl","kept",[])}[ctrlk]; check(a,f"{name}: Ctrl+K",got,want); check(a,f"{name}: notices",n,1 if ctrlk=="admin" else 0)
    if ctrlk=="fix": act(*UNDO,wait=1.5); check(a,f"{name}: undo",(b.text(),text()),("hgsghl","kept")); a.log()
def scope():
    a=Lite("scope",GAMES); k_=Chat(); usual(a,"ChatGPT in a window",k_)
    for hide in (True,False):
        autohide(hide); k_.like_chatgpt(); usual(a,f"ChatGPT maximised, taskbar hides itself {hide}",k_)
    autohide(True); k_.like_chatgpt()
    # Straight from a game run as administrator to ChatGPT, and back.
    g=Game("msg"); front(g.h); time.sleep(.4); g.put("hgsghl"); act(*CX); check(a,"the game: cut",text(),AR); act(*CV); check(a,"the game: pasted",g.ask()["text"],AR); a.log()
    usual(a,"ChatGPT after the game",k_); front(g.h); time.sleep(.4); g.put("hgsghl"); act(*CX); check(a,"the game again",text(),AR); act(*CV); g.put("لل"); act(*CX); act(*CV); check(a,"the game: gg",g.ask()["text"],"gg")
    check(a,"the game: notices",len(a.notice()),0); g.p.kill(); k_.end(); time.sleep(1)
    k_=Chat(True); k_.like_chatgpt(); usual(a,"a maximised app run as administrator",k_,ctrlk="admin"); k_.end(); autohide(False); a.stop()
def scope3():
    autohide(True); k_=Chat(True); k_.like_chatgpt()
    for exe in ("main","new","main","new"):
        a=Lite("admin-chat-"+exe,GAMES,exe); away(); front(k_.h); text("kept"); k_.put("hgsghl"); act(*K,wait=1.3); a.say("chat app run as administrator:",k_.text(),text(),[x for x in a.log() if "hotkeys" not in x],"notices",len(a.notice())); shot("adminchat-"+exe)
        b=Box("msg-win",True); front(b.h); b.put("hgsghl"); act(*K,wait=4.5); a.say("another window run as administrator:",b.text(),a.log()); b.end(); a.stop()
def scope2():
    a=Lite("scope2",GAMES)
    for name,m,el,w in [("normal window","msg-win",False,"fix"),("normal game","msg",False,"fix"),("normal game, keys once a frame","poll",False,"fix"),("window run as administrator","msg-win",True,"admin")]: b=Box(m,el); usual(a,name,b,ctrlk=w); b.end()
    a.stop(); a=Lite("scope2-off","")
    for name,m,el,w in [("games off, normal window","msg-win",False,"fix"),("games off, normal game","msg",False,"game"),("games off, game run as administrator","msg",True,"game"),("games off, window run as administrator","msg-win",True,"admin")]: b=Box(m,el); usual(a,name,b,ctrlk=w); b.end()
    a.stop()
if what.startswith("cut-"): cut(what[4:])
elif what.startswith("hand-"): hand(what[5:])
elif what.startswith("looks-"): looks(what[6:])
else: globals()[what]()
print("BAD:",bad,flush=True); [p() for p in ()]; os._exit(1 if bad else 0)
