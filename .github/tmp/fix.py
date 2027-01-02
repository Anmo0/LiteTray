import os,sys; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from ui import *
import urllib.parse
HERE=os.path.dirname(os.path.abspath(__file__)); what,out=sys.argv[1:3]; os.makedirs(out,exist_ok=True)
CONF="[general]\nfirst_run_done = true\nlayout_fix = true\ncheck_updates = false\n"
AR="السلام"
u.GetForegroundWindow.restype=W.HWND; u.SetForegroundWindow.argtypes=[W.HWND]; u.SetWindowLongW.argtypes=[W.HWND,C.c_int,C.c_long]; u.SetWindowPos.argtypes=[W.HWND,W.HWND,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; u.IsZoomed.argtypes=[W.HWND]
k.GlobalLock.restype=C.c_void_p; k.GlobalLock.argtypes=[C.c_void_p]; k.GlobalUnlock.argtypes=[C.c_void_p]; u.GetClipboardData.restype=C.c_void_p
def key(*v,hold=.06):
    for x in v: u.keybd_event(x,u.MapVirtualKeyW(x,0),0,0); time.sleep(.02)
    time.sleep(hold)
    for x in reversed(v): u.keybd_event(x,u.MapVirtualKeyW(x,0),2,0)
def front(h):
    for _ in range(20):
        if u.GetForegroundWindow()==h: time.sleep(.5); return
        u.keybd_event(0x87,0,0,0); u.keybd_event(0x87,0,2,0); u.SetForegroundWindow(h); time.sleep(.15)
    print("!! not in front",h,u.GetForegroundWindow(),flush=True)
class ABD(C.Structure): _fields_=[("s",W.DWORD),("h",W.HWND),("m",W.UINT),("e",W.UINT),("r",W.RECT),("l",W.LPARAM)]
def autohide(on):
    a=ABD(); a.s=C.sizeof(a); a.h=u.FindWindowW("Shell_TrayWnd",None); a.l=1 if on else 0; C.WinDLL("shell32").SHAppBarMessage(10,C.byref(a)); time.sleep(2)
    r=W.RECT(); u.SystemParametersInfoW(0x30,0,C.byref(r),0); print(f"== taskbar hides itself: {on}; work area {(r.left,r.top,r.right,r.bottom)}, screen {(u.GetSystemMetrics(0),u.GetSystemMetrics(1))}",flush=True)
def how(h):
    r=W.RECT(); u.GetWindowRect(h,C.byref(r)); return f"style {u.GetWindowLongW(h,-16)&0xffffffff:#010x} zoomed {bool(u.IsZoomed(h))} rect {(r.left,r.top,r.right,r.bottom)}"
def clip(t=None):
    for _ in range(40):
        if u.OpenClipboard(None): break
        time.sleep(.02)
    if t is None:
        h=u.GetClipboardData(13); t=C.wstring_at(k.GlobalLock(h)) if h else None
        if h: k.GlobalUnlock(h)
    else:
        b=(t+"\0").encode("utf-16-le"); k.GlobalAlloc.restype=C.c_void_p; h=k.GlobalAlloc(2,len(b)); C.memmove(k.GlobalLock(h),b,len(b)); k.GlobalUnlock(h); u.EmptyClipboard(); u.SetClipboardData.argtypes=[W.UINT,C.c_void_p]; u.SetClipboardData(13,h)
    u.CloseClipboard(); return t
other=subprocess.Popen([sys.executable,"-c","import tkinter as t;r=t.Tk();r.title('other app');r.geometry('300x120+20+20');r.mainloop()"]); time.sleep(2)
def away(): front(u.FindWindowW("TkTopLevel","other app"))
def chatgpt():
    exe=os.path.join(HERE,"app/node_modules/electron/dist/electron.exe")
    def get(p,c=""): return json.loads(urllib.request.urlopen("http://127.0.0.1:8899"+p+"?c="+urllib.parse.quote(c),timeout=10).read())
    def start(**o):
        p=subprocess.Popen([exe,os.path.join(HERE,"app"),json.dumps(o)],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        for _ in range(100):
            try: h=get("/hwnd"); break
            except OSError: time.sleep(.2)
        time.sleep(2); return p,h
    WCO=dict(titleBarStyle="hidden",titleBarOverlay=True)
    autohide(True)
    print("== what Chromium windows look like to Windows",flush=True)
    for n,o in [("own title bar",WCO),("no frame",dict(frame=False)),("no frame, no sizing border",dict(frame=False,thickFrame=False)),("see-through",dict(frame=False,transparent=True))]:
        p,h=start(**o); a=how(h); get("/win","w.maximize()"); time.sleep(1); b=how(h); get("/win","w.unmaximize();w.setFullScreen(true)"); time.sleep(1); c=how(h); print(f"{n}: {a}\n   maximised: {b}\n   full screen: {c}",flush=True); p.kill(); time.sleep(1)
    for exe2,name,conf in [("bin/base.exe","v2.4.0",CONF),("bin/new.exe","new",CONF),("bin/new.exe","new, in games on",CONF+"fix_in_games = true\n")]:
        for hide in [True,False]:
            if not hide and name!="new": continue
            autohide(hide); a=App(exe2,name.replace(", ","-").replace(" ","-")+("" if hide else "-bar"),conf,out,True); p,h=start(**WCO); time.sleep(3)
            def press(label,text="hgsghl",sel=True,keys=(0x11,0x4B),wait=1.6):
                before=get("/js",f"put({json.dumps(text)},{str(sel).lower()})"); k0=get("/k"); clip("kept"); time.sleep(.3); key(*keys); time.sleep(wait)
                after=get("/js","text()"); a.say(f"{label}: {before!r} -> {after!r}, reached the app {get('/k')-k0}x, clipboard {clip()!r}"); return after
            def back(): away(); front(h)
            back(); press("window"); key(0x11,0x10,0x5A); time.sleep(1.5); a.say(f"   undone: {get('/js','text()')!r}")
            press("window, nothing selected",sel=False); press("window, Arabic to English","اثممخ"); press("window, two lines","hgsghl\nugd;l"); time.sleep(4)
            get("/win","w.maximize()"); time.sleep(1); back(); a.say("maximised "+how(h)); press("maximised, title bar kept")
            r=W.RECT(); u.SystemParametersInfoW(0x30,0,C.byref(r),0)
            u.SetWindowLongW(h,-16,C.c_long((u.GetWindowLongW(h,-16)&0xffffffff)&~0xC00000).value); u.SetWindowPos(h,None,r.left,r.top,r.right-r.left,r.bottom-r.top,0x34); time.sleep(.5); back()
            a.say("maximised as ChatGPT "+how(h)); press("maximised as ChatGPT"); a.shot("as-chatgpt")
            press("   Ctrl+Alt+A",keys=(0x11,0x12,0x41)); press("   Ctrl+Alt+E","اثممخ",keys=(0x11,0x12,0x45))
            u.SetWindowLongW(h,-16,C.c_long((u.GetWindowLongW(h,-16)&0xffffffff)|0xC00000).value); get("/win","w.unmaximize()"); time.sleep(.5); get("/win","w.setFullScreen(true)"); time.sleep(1.5); back()
            a.say("full screen "+how(h)); press("full screen (F11)")
            log(a,60); p.kill(); a.stop()
    autohide(False)
class Game:
    def __init__(s,mode):
        s.sp=os.path.join(os.environ["RUNNER_TEMP"],f"game-{mode}.json"); s.n=0
        s.p=subprocess.Popen([sys.executable,os.path.join(HERE,"sdlgame.py" if mode.startswith("sdl") else "game.py"),mode,s.sp],stdin=subprocess.PIPE,text=True); time.sleep(2.5); s.h=next(r for r in (s.ask() for _ in range(15)) if r)["hwnd"]
    def ask(s,**o):
        s.n+=1; s.p.stdin.write(json.dumps(dict(o,n=s.n))+"\n"); s.p.stdin.flush()
        for _ in range(200):
            try:
                r=json.load(open(s.sp,encoding="utf-8"))
                if r["n"]==s.n: return r
            except (OSError,ValueError): pass
            time.sleep(.02)
def games():
    INPUTS=[]
    for mode in ["sdl","poll"]:
        g=Game(mode); front(g.h); print(f"== game: {mode}, {how(g.h)}",flush=True)
        clip("kept"); g.ask(text="hgsghl",sel=True); time.sleep(.2)
        for v,f in [(0x11,0),(0x43,0),(0x43,2),(0x11,2)]: u.keybd_event(v,u.MapVirtualKeyW(v,0),f,0)
        time.sleep(.5); print(f"   Ctrl+C without a pause between the keys: clipboard {clip()!r}",flush=True)
        for exe,name,conf in [("bin/base.exe","v2.4.0",CONF),("bin/new.exe","new",CONF),("bin/new.exe","new-on",CONF+"fix_in_games = true\n")]:
            a=App(exe,name+"-"+mode,conf,out,True); time.sleep(4); away(); front(g.h)
            def press(label,text="hgsghl",sel=True,keys=(0x11,0x4B)):
                g.ask(text=text,sel=sel); clip("kept"); time.sleep(.2); t=time.perf_counter(); key(*keys); 
                for _ in range(60):
                    r=g.ask()
                    if r["text"]!=text: break
                    time.sleep(.03)
                t=time.perf_counter()-t; time.sleep(1); r=g.ask(); a.say(f"{label}: {text!r} -> {r['text']!r} after {t*1000:.0f} ms, the game got Ctrl+K {r['ctrlk']}x, saw {r['seen']}, clipboard {clip()!r}")
            press("selected"); 
            if name=="new-on":
                a.shot("converted"); key(0x11,0x10,0x5A); time.sleep(2.2); a.say(f"   undone: {g.ask()['text']!r}"); g.ask(text="hgsghl"); key(0x11,0x4B); time.sleep(1.3); a.shot("notice"); time.sleep(3); press("nothing selected",sel=False); press("Ctrl+Alt+E","اثممخ",keys=(0x11,0x12,0x45)); press("again")
            away(); time.sleep(.3); log(a,40); a.stop(); 
        g.p.kill(); time.sleep(1)
def settings():
    for lang,style in [("en","sidebar"),("ar","sidebar"),("en","board"),("ar","board")]:
        for theme in (["dark","light"] if style=="sidebar" else ["dark"]):
            subprocess.run(["reg","add",r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize","/v","AppsUseLightTheme","/t","REG_DWORD","/d","1" if theme=="light" else "0","/f"],capture_output=True)
            a=App("bin/new.exe",f"{lang}-{style}-{theme}",CONF+f"language = {lang}\nsettings_style = {style}\n",out,True); time.sleep(6)
            a.move(600,300); a.post(0x8001,0,0x7B); time.sleep(1); a.key(0x28); a.key(0x0D); time.sleep(.6)
            w=[x for x in a.until("settings",True) if x[1]!="#32768"]; 
            if not w: a.shot("no-settings"); a.stop(); continue
            h=w[0][0]; time.sleep(1); u.SetWindowPos(h,None,0,0,1000,715,4); time.sleep(1.5); a.shot("first")
            x=880 if lang=="ar" else 120
            if style=="sidebar": a.click(x,443)
            else: a.click(430 if lang=="ar" else 560,570)
            time.sleep(1.5); a.shot("keyboard")
            T=78 if lang=="ar" else 922
            if style=="sidebar" and theme=="dark":
                g=Game("msg"); away(); front(g.h); g.ask(text="hgsghl",sel=True); key(0x11,0x4B); time.sleep(2); r=g.ask(); a.say(f"before: {r['text']!r}, the game got Ctrl+K {r['ctrlk']}x")
                front(h); ctl(a,"turn it on",T,545); front(g.h); g.ask(text="hgsghl",sel=True); key(0x11,0x4B); time.sleep(2); r=g.ask(); a.say(f"on: {r['text']!r}, the game got Ctrl+K {r['ctrlk']}x")
                front(h); ctl(a,"off again",T,545); front(g.h); g.ask(text="hgsghl",sel=True); key(0x11,0x4B); time.sleep(2); r=g.ask(); a.say(f"off: {r['text']!r}, the game got Ctrl+K {r['ctrlk']}x"); g.p.kill(); time.sleep(.5)
            elif style=="sidebar": ctl(a,"turn it on",T,545)
            a.stop()
OWN=what.startswith("undokey")
def undo(*modes):
    EN="hgsghl ugd;l "; on=CONF+"fix_in_games = true\n"+("fix_undo = Ctrl+Alt+Y\nfix_smart = Ctrl+J\n" if OWN else ""); bad=[]; UNDO=(0x11,0x12,0x59) if OWN else (0x11,0x10,0x5A); FIX=(0x11,0x4A) if OWN else (0x11,0x4B)
    def words(n): return (EN*(n//len(EN)+1))[:n].strip()
    for mode in modes:
        g=Game(mode); front(g.h); print(f"== game: {mode}",flush=True)
        for exe,name in [("bin/base.exe","main"),("bin/new.exe","new")]:
            a=App(exe,name+"-"+mode,on,out,True); time.sleep(3); away(); front(g.h)
            def go(label,conv,before="",after="",typed="",twice=False,keys=None,keep=True):
                full=before+conv+after; g.ask(text=full,a=len(before),c=len(before)+len(conv)); clip("kept"); time.sleep(.15)
                def act(*ks):
                    for x in ks: u.keybd_event(x,u.MapVirtualKeyW(x,0),0,0); time.sleep(.02)
                    time.sleep(.05)
                    for x in reversed(ks): u.keybd_event(x,u.MapVirtualKeyW(x,0),2,0)
                    return time.perf_counter()
                def until(old,t,limit):
                    while time.perf_counter()-t<limit:
                        r=g.ask()
                        if r["text"]!=old: return r
                        time.sleep(.02)
                    return g.ask()
                t=act(*(keys or FIX)); r=until(full,t,3); conv_ms=(r["t"]-t)*1000; mid=r["text"]; time.sleep(.5)
                if mid==full: a.say(f"{label}: NOT CONVERTED"); bad.append((mode,name,label)); return
                if typed: g.ask(type=typed)
                mid2=g.ask()["text"]; t=act(*UNDO); r=until(mid2,t,3+len(conv)*.075); ms=(r["t"]-t)*1000; time.sleep(.6); end=g.ask(); held=[hex(v) for v in (0x10,0x11,0x12) if u.GetAsyncKeyState(v)&0x8000]
                want=full+typed if not (typed and "noall" in mode) else mid2; ok=end["text"]==want and not held and clip()=="kept"
                a.say(f"{label}: converted {conv_ms:.0f} ms, undone {ms if end['text']!=mid2 else 0:.0f} ms, {'ok' if ok else 'WRONG'}"+("" if ok else f" text {end['text'][:80]!r} want {want[:80]!r} held {held} clip {clip()!r}"))
                if not ok: bad.append((mode,name,label))
            go("6 letters","hgsghl"); go("100 letters",words(100))
            if name=="new" or "msg"==mode: go("400 letters",words(400))
            if name=="new":
                go("text before it","hgsghl",before="gg wp "); go("text after it","hgsghl",after=" gg"); go("both sides, 100",words(100),before="gg wp ",after=" ok")
                go("to English","اثممخ صخقمي",keys=(0x11,0x12,0x45)); go("the same word before it","hgsghl",before="السلام ")
                go("typed on after it","hgsghl",before="gg ",typed=" wp"); go("6 letters again","hgsghl")
                g.ask(text="hgsghl",a=0,c=6); key(*FIX); time.sleep(1.2); g.ask(text="ok",a=2,c=2); key(*UNDO); time.sleep(2.2); a.shot("gone"); r=g.ask(); a.say(f"the text is gone: box {r['text']!r} {'ok' if r['text']=='ok' else 'WRONG'}"); r['text']=='ok' or bad.append((mode,name,"gone"))
            log(a,6); a.stop()
        g.p.kill(); time.sleep(.5)
    print("BAD:",bad,flush=True)
if what.startswith("undo"): undo(*what.split(":")[1].split(",")); other.kill(); os._exit(0)
globals()[what]()
