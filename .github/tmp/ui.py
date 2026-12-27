"""Drives one LiteTray like a person would, takes pictures and measures it from outside."""
import atexit, ctypes as C, ctypes.wintypes as W, os, subprocess, sys, time, re, urllib.request, json, shutil
from PIL import ImageGrab
sys.stdout.reconfigure(encoding="utf-8",errors="replace")
u=C.WinDLL("user32",use_last_error=True); k=C.WinDLL("kernel32")
u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
u.FindWindowW.restype=W.HWND; u.PostMessageW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]; u.GetWindowThreadProcessId.argtypes=[W.HWND,C.c_void_p]
u.GetWindowRect.argtypes=[W.HWND,C.c_void_p]; u.IsWindowVisible.argtypes=[W.HWND]; u.FindWindowExW.restype=W.HWND; u.FindWindowExW.argtypes=[W.HWND,W.HWND,W.LPCWSTR,W.LPCWSTR]
u.GetClassNameW.argtypes=[W.HWND,W.LPWSTR,C.c_int]; u.GetWindowTextW.argtypes=[W.HWND,W.LPWSTR,C.c_int]; u.GetWindowLongW.argtypes=[W.HWND,C.c_int]
FLY,STRIP=0x8002,0x8003
class PE(C.Structure): _fields_=[("s",W.DWORD),("u",W.DWORD),("pid",W.DWORD),("h",C.c_void_p),("m",W.DWORD),("t",W.DWORD),("ppid",W.DWORD),("pri",W.LONG),("f",W.DWORD),("exe",W.WCHAR*260)]
def procs():
    k.CreateToolhelp32Snapshot.restype=W.HANDLE; h=k.CreateToolhelp32Snapshot(2,0); e=PE(); e.s=C.sizeof(PE); out=[]
    ok=k.Process32FirstW(W.HANDLE(h),C.byref(e))
    while ok: out.append((e.pid,e.ppid,e.exe)); ok=k.Process32NextW(W.HANDLE(h),C.byref(e))
    k.CloseHandle(W.HANDLE(h)); return out
class App:
    def __init__(s,exe,name,conf,out,log=False,before=None):
        s.name=name; s.out=out; s.dir=os.path.join(os.environ["RUNNER_TEMP"],"app-"+name); shutil.rmtree(s.dir,ignore_errors=True); os.makedirs(s.dir+"/LiteTray"); s.ini=s.dir+"/LiteTray/settings.ini"
        open(s.ini,"w",encoding="utf-8").write(conf)
        if before: before(s.dir)
        env=dict(os.environ,APPDATA=s.dir);
        if log: env["LITETRAY_LOG"]="1"
        s.exe,s.env=exe,env; s.t0=time.perf_counter(); s.p=subprocess.Popen([exe],env=env); s.pid=s.p.pid; atexit.register(lambda: [subprocess.run(["taskkill","/F","/PID",str(p)],capture_output=True) for p in s.kids()+[s.pid]])
        while not s.hwnd() and time.perf_counter()-s.t0<20: time.sleep(.002)
        s.say(f"message window after {1000*(time.perf_counter()-s.t0):.0f} ms")
    def say(s,t): print(f"[{s.name}] {t}",flush=True)
    def hwnd(s): return u.FindWindowW("LiteTrayMsg",None)
    def kids(s): return [p for p,pp,n in procs() if pp==s.pid and n.lower().endswith(".exe") and "conhost" not in n.lower()]
    def fp(s,secs,label,*a):
        for i,pid in enumerate([s.pid]+s.kids()):
            r=subprocess.run(["bin/footprint.exe",str(pid),str(secs),*a],capture_output=True,text=True).stdout
            lines=r.splitlines(); print(f"[{s.name}] {label} {'resident' if i==0 else 'windows'}: "+"\n".join(lines[:1] if not a else lines),flush=True)
    def windows(s):
        pids=[s.pid]+s.kids(); out=[]
        @C.WINFUNCTYPE(C.c_bool,W.HWND,W.LPARAM)
        def f(h,_):
            p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p))
            if p.value in pids and u.IsWindowVisible(h):
                r=W.RECT(); u.GetWindowRect(h,C.byref(r)); t=C.create_unicode_buffer(200); u.GetWindowTextW(h,t,200); c=C.create_unicode_buffer(200); u.GetClassNameW(h,c,200)
                if r.right-r.left>30 and r.right>0 and r.left<8000: out.append((h,c.value,t.value,(r.left,r.top,r.right,r.bottom),hex(u.GetWindowLongW(h,-20)&0xffffffff)))
            return True
        u.EnumWindows(f,0); return out
    def strips(s):
        t=u.FindWindowW("Shell_TrayWnd",None); return u.FindWindowExW(t,None,"LiteTrayStrip",None)
    def post(s,m,w=0,l=0): u.PostMessageW(s.hwnd(),m,w,l)
    def until(s,label,want,limit=10):
        t=time.perf_counter(); n=0
        while time.perf_counter()-t<limit:
            w=s.windows()
            if bool(w)==want: s.say(f"{label}: {1000*(time.perf_counter()-t):.0f} ms {w}"); return w
            time.sleep(.004)
        s.say(f"{label}: NOT after {limit} s; {s.windows()}"); return []
    def shot(s,n):
        import base64,io
        im=ImageGrab.grab(include_layered_windows=True,all_screens=True); im.save(f"{s.out}/{s.name}-{n}.png"); b=io.BytesIO(); im.save(b,"WEBP",quality=80)
        t=base64.b64encode(b.getvalue()).decode()
        for i in range(0,len(t),4000): print(f"@IMG {s.name}-{n} {t[i:i+4000]}")
        sys.stdout.flush()
    def move(s,x,y): u.SetCursorPos(int(x),int(y)); u.mouse_event(1,0,0,0,0)
    def click(s,x,y,right=False,hold=0):
        s.move(x,y); time.sleep(.15); u.mouse_event(8 if right else 2,0,0,0,0); time.sleep(.05+hold); u.mouse_event(16 if right else 4,0,0,0,0)
    def key(s,*v):
        for x in v: u.keybd_event(x,0,0,0)
        for x in reversed(v): u.keybd_event(x,0,2,0)
    def ended(s):
        c=s.p.poll()
        if c is not None: s.say(f"EXITED {c}")
        f=s.dir+"/LiteTray/crash.txt"
        if os.path.exists(f): s.say("CRASH "+open(f,encoding="utf-8",errors="replace").read()[-3000:])
        f=s.dir+"/LiteTray/log.txt"
        if os.path.exists(f): shutil.copy(f,f"{s.out}/{s.name}-log.txt")
        shutil.copy(s.ini,f"{s.out}/{s.name}-settings.ini")
    def stop(s):
        s.ended()
        for p in s.kids()+[s.pid]: subprocess.run(["taskkill","/F","/PID",str(p)],capture_output=True)
        time.sleep(1)
OWNER="""[general]
first_run_done = true
layout_fix = true
keep_translucenttb = true
keep_wallpaper = true
sonar = true
voicemeeter = true
obs_sync = true
language = ar
prayer = true
prayer_city = Riyadh
prayer_lang = ar
check_updates = false
sonar_keep = true
sonar_outputs = Headphones (2- Arctis Nova 7) | VG27AQ3A (NVIDIA High Definition Audio) | Speakers (Steam Streaming Speakers)
sonar_outputs_excluded = Headphones (GAMING DONGLE) | Realtek Digital Output (2- Realtek(R) Audio) | Speakers (VB-Audio Voicemeeter VAIO)
sonar_mics = Microphone (HyperX Quadcast)
pomodoro = true
mouse_on_card = true
notice_style = glass
"""
def web(p): return urllib.request.urlopen("http://127.0.0.1:53744"+p,timeout=5).read().decode()
def idle(exe,name,out):
    a=App(exe,name,OWNER,out); time.sleep(5-(time.perf_counter()-a.t0)); a.fp(.2,"5 s after start")
    time.sleep(70); c0=json.loads(web("/count")); a.fp(60,"idle","--map"); c1=json.loads(web("/count"))
    a.say("asked Sonar in that minute: "+str({q:c1[q]-c0.get(q,0) for q in c1 if c1[q]-c0.get(q,0) and q!='/count'}))
    a.stop()
def told(exe,name,out):
    """Idle once Sonar has shown that it says when it moves."""
    a=App(exe,name,OWNER,out,before=lambda d: open(d+"/LiteTray/sonar_watch.txt","w").write("announced 4\n")); time.sleep(75); a.fp(60,"idle, trusted","--map"); asked(a,60); a.stop()
def longtold(exe,name,out):
    a=App(exe,name,OWNER,out,before=lambda d: open(d+"/LiteTray/sonar_watch.txt","w").write("announced 4\n")); time.sleep(300); a.fp(300,"idle, trusted, 5 minutes after start","--map"); a.stop()
def long(exe,name,out):
    a=App(exe,name,OWNER,out); time.sleep(420); a.fp(300,"idle, 7 minutes after start","--map"); a.stop()
def plain(exe,name,out):
    a=App(exe,name,"[general]\nfirst_run_done = true\ncheck_updates = false\n",out); time.sleep(70); a.fp(60,"plain settings, idle"); a.stop()
def pomo(exe,name,out):
    a=App(exe,name,OWNER,out); time.sleep(20); a.post(STRIP,a.strips() or 0,2); time.sleep(12); a.shot("pomodoro-strip"); a.fp(30,"pomodoro running","--map"); a.stop()
def looks(exe,name,out):
    a=App(exe,name,OWNER,out,True); time.sleep(9); a.shot("idle"); st=a.strips() or 0; a.say(f"strip {st}")
    for n,m,l in [("menu",FLY,0),("batteries",STRIP,0),("prayer",STRIP,1),("pomodoro",STRIP,2|0x200|(100<<16))]:
        for turn in ["cold","warm"]:
            if turn=="cold": time.sleep(18 if name.startswith("new") else 1); a.say(f"{n}: processes before {len(a.kids())+1}")
            a.post(m,st,l); w=a.until(f"{n} open {turn}",True); time.sleep(2.5); a.shot(f"{n}-{turn}")
            if turn=="cold": a.fp(1,f"{n} open")
            a.post(m,st,l); a.until(f"{n} shut {turn}",False); time.sleep(1)
    time.sleep(25); a.fp(5,"25 s after the last one shut"); a.stop()
def log(a,n=40,skip=("on_batteries","mouse Gone")):
    try: t=open(a.dir+"/LiteTray/log.txt",encoding="utf-8",errors="replace").read().splitlines()
    except OSError: return
    k=getattr(a,"seen",0); a.seen=len(t); print("\n".join("    log "+x[:300] for x in [y for y in t[k:] if not y.startswith(skip)][-n:]),flush=True)
def ini(a,*keys):
    t=open(a.ini,encoding="utf-8").read().splitlines(); a.say("settings: "+" | ".join(x for x in t if any(x.startswith(y) for y in keys)))
def notice(a,label,limit=40):
    """Waits for a notice (a window of the resident process that isn't the strip)."""
    return a.until(label,True,limit)
def asked(a,secs=30):
    c0=json.loads(web("/count")); time.sleep(secs); c1=json.loads(web("/count")); a.say(f"asked Sonar in {secs} s: "+str({q:c1[q]-c0.get(q,0) for q in c1 if c1[q]-c0.get(q,0) and q not in ("/count","/ears")}))
def trust(a):
    try: a.say("sonar_watch.txt: "+open(a.dir+"/LiteTray/sonar_watch.txt").read().strip())
    except OSError: a.say("sonar_watch.txt: none")
def switch(a,i,how,limit=15):
    web(f"/move/{i}"+how); notice(a,f"switch to {i}, {how or 'said by nobody'}",limit); a.until("gone",False,12); time.sleep(1.5)
def sonar(exe,name,out):
    for q in ["wireless/0","sock/1"]: web("/set/"+q)
    web("/move/0"); a=App(exe,name,OWNER,out,True); time.sleep(12); a.say("ears "+web("/ears"))
    a.say("== nobody says so, from the first one on")
    for i in [1,2,0]: switch(a,i,"")
    trust(a); asked(a); log(a); a.stop()
    web("/move/0"); a=App(exe,name+"-told",OWNER,out,True); time.sleep(12)
    a.say("== Sonar says so")
    for i in [1,0,1,0,2]: switch(a,i,"/told")
    trust(a); time.sleep(8); asked(a); switch(a,0,"/told"); time.sleep(8); switch(a,1,"/told"); trust(a); log(a,60)
    if name.startswith("new"):
        a.say("== trusted: GG's window in front, moved by hand there")
        py=os.path.join(os.path.dirname(sys.executable),"steelseriesggclient.exe"); shutil.copy(sys.executable,py)
        g=subprocess.Popen([py,"-c","import tkinter as t;r=t.Tk();r.geometry('500x300+100+100');r.attributes('-topmost',True);r.after(200,r.focus_force);r.mainloop()"]); time.sleep(3); a.click(300,250); time.sleep(4)
        def front():
            h=u.GetForegroundWindow(); p=W.DWORD(); u.GetWindowThreadProcessId(W.HWND(h),C.byref(p)); return [n for q,_,n in procs() if q==p.value]
        a.say(f"in front: {front()}")
        for i in [2,0]:
            web(f"/move/{i}"); notice(a,f"by hand to {i}",15); a.until("gone",False,12); time.sleep(2)
        g.kill(); time.sleep(5); trust(a); time.sleep(6); asked(a,20)
        a.say("== trusted: Sonar starts anew"); web("/restart"); time.sleep(1); switch(a,1,""); time.sleep(3); a.say("ears "+web("/ears")); time.sleep(32); a.say("ears "+web("/ears")); switch(a,0,"/told"); trust(a); time.sleep(8)
        a.say("== trusted: said by nobody, once"); switch(a,1,"",45); time.sleep(4); trust(a); switch(a,0,""); switch(a,2,""); trust(a); log(a,60)
    a.fp(5,"after notices"); a.stop()
def hand(exe,name,out):
    """GG's window in front and Sonar moved by hand there, twelve times."""
    for q in ["wireless/0","sock/1"]: web("/set/"+q)
    web("/move/0"); a=App(exe,name,OWNER,out,True,before=lambda d: open(d+"/LiteTray/sonar_watch.txt","w").write("announced 4\\n")); time.sleep(14)
    py=os.path.join(os.path.dirname(sys.executable),"steelseriesggclient.exe"); shutil.copy(sys.executable,py)
    g=subprocess.Popen([py,"-c","import tkinter as t;r=t.Tk();r.geometry('500x300+100+100');r.attributes('-topmost',True);r.after(200,r.focus_force);r.mainloop()"]); time.sleep(3); a.click(300,250); time.sleep(4)
    for i in [1,2,0]*4:
        web(f"/move/{i}"); notice(a,f"by hand to {i}",15); a.until("gone",False,12); time.sleep(1.13)
    g.kill(); trust(a); a.stop(); time.sleep(1)
def headset(exe,name,out):
    web("/set/wireless/1"); web("/set/on/1"); web("/set/sock/1"); web("/move/0"); a=App(exe,name,OWNER,out,True); time.sleep(12)
    for how in ["/told",""]:
        for n in range(4):
            web("/wireless/off"+how); time.sleep(6+.9*n); web("/wireless/on"+how); time.sleep(7.3); a.say(f"headset back {how or 'said by nobody'}: Sonar was told to move after ms {web('/puts')}")
    trust(a); log(a,30); web("/set/wireless/0"); a.stop()
def acts(exe,name,out):
    """Everything goes up and down between the two: clicks, settings, language, a second start, ends."""
    a=App(exe,name,OWNER,out,True); time.sleep(8); st=a.strips() or 0; r=W.RECT(); u.GetWindowRect(st,C.byref(r)); a.say(f"strip at {(r.left,r.top,r.right,r.bottom)}")
    y=(r.top+r.bottom)//2
    a.move(r.left+30,y); time.sleep(.5); a.say(f"processes while the mouse rests: {len(a.kids())+1}"); time.sleep(1.2)
    a.click(r.left+30,y); a.until("click on the strip opens",True); time.sleep(1); a.shot("strip-click"); a.click(700,200); a.until("click elsewhere shuts",False); log(a)
    a.click(r.right-30,y); time.sleep(1.5); a.shot("pomodoro-started"); log(a)
    a.click(r.right-30,y,hold=.8); a.until("long press opens",True); time.sleep(1); a.shot("pomodoro-panel"); a.click(700,200); a.until("shut",False); log(a)
    a.click(r.right-30,y,right=True); time.sleep(1); a.shot("pomodoro-stopped"); log(a)
    b=subprocess.Popen([exe],env=a.env); a.until("a second start opens the menu",True); b.wait(10); a.say(f"second start ended {b.returncode}"); time.sleep(1.5); a.shot("menu"); log(a)
    ks=a.kids()
    if ks:
        subprocess.run(["taskkill","/F","/PID",str(ks[0])],capture_output=True); time.sleep(1); a.say(f"windows process killed; resident {'alive' if a.p.poll() is None else 'GONE'}, kids {a.kids()}")
        a.post(FLY); a.until("menu again after that",True); time.sleep(1)
    a.key(0x1B); a.until("Esc shuts",False,3); log(a)
    a.click(r.right-30,y,right=True); time.sleep(.3)  # the last click was ours, as a real right-click's would be
    a.move(600,300); a.post(0x8001,0,0x7B); time.sleep(1); a.shot("context"); a.key(0x28); a.key(0x0D); time.sleep(.2); w=a.until("Settings from the right-click menu",True); time.sleep(3); a.shot("settings"); a.fp(1,"settings open"); log(a)
    a.stop()
def ctl(a,label,*xy,wait=1.5,right=False):
    old=open(a.ini,encoding="utf-8").read().splitlines(); a.click(*xy,right=right); time.sleep(wait); new=open(a.ini,encoding="utf-8").read().splitlines()
    a.say(f"{label}: file "+str([x for x in old if x not in new])+" -> "+str([x for x in new if x not in old])); a.shot(label.replace(" ","-")); log(a)
def settings(exe,name,out):
    a=App(exe,name,OWNER,out,True); time.sleep(8); st=a.strips() or 0; r=W.RECT(); u.GetWindowRect(st,C.byref(r)); y=(r.top+r.bottom)//2; log(a)
    a.click(762,744); time.sleep(1.5); a.shot("overflow"); a.key(0x1B)
    a.click(r.right-30,y,right=True); time.sleep(.3); a.move(600,300); a.post(0x8001,0,0x7B); time.sleep(1); a.key(0x28); a.key(0x0D); time.sleep(.5)
    w=[x for x in a.until("settings",True) if x[1]!="#32768"]
    time.sleep(1); u.SetWindowPos.argtypes=[W.HWND,W.HWND,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]
    if w: u.SetWindowPos(w[0][0],None,0,0,1000,715,4)
    time.sleep(1.5); a.shot("page-sound")
    for step in PLAN: ctl(a,*step)
    a.fp(1,"settings open"); a.stop()
def typing(exe,name,out):
    """The layout fix in Notepad, before and after its worker has gone, and undo; then an update check."""
    k.GlobalLock.restype=C.c_void_p; k.GlobalLock.argtypes=[C.c_void_p]; k.GlobalUnlock.argtypes=[C.c_void_p]; u.GetClipboardData.restype=C.c_void_p
    u.LoadKeyboardLayoutW("00000401",0x80); u.LoadKeyboardLayoutW("00000409",1)
    if name.startswith("new"):
        r=subprocess.run([exe,"--get","10000","application/vnd.github+json","https://api.github.com/repos/Anmo0/LiteTray/releases/latest"],capture_output=True); print("one request in its own process:",r.returncode,len(r.stdout),r.stderr[:200])
    a=App(exe,name,OWNER.replace("check_updates = false","check_updates = true"),out,True); time.sleep(6); log(a)
    n=subprocess.Popen(["notepad.exe"]); time.sleep(4); a.click(500,300); time.sleep(.5)
    def clip():
        for _ in range(20):
            if u.OpenClipboard(None): break
            time.sleep(.05)
        h=u.GetClipboardData(13); t=C.wstring_at(k.GlobalLock(h)) if h else None
        if h: k.GlobalUnlock(h)
        u.CloseClipboard(); return t
    def text():
        a.key(0x11,0x41); time.sleep(.2); a.key(0x11,0x43); time.sleep(.4); return clip()
    def fresh(t):
        a.key(0x11,0x41); a.key(0x2E); time.sleep(.2)
        for ch in t: a.key(ord(ch.upper()) if ch!=" " else 0x20); time.sleep(.02)
        time.sleep(.3)
    for turn in ["first","soon after","after 30 s"]:
        if turn=="after 30 s": time.sleep(30)
        fresh("hgsghl"); before=text(); a.key(0x11,0x12,0x41); time.sleep(1.5); after=text(); a.say(f"layout fix {turn}: {before!r} -> {after!r}")
        if turn=="after 30 s": a.shot("notepad")
    fresh("hgsghl"); before=text(); a.key(0x11,0x12,0x41); time.sleep(1.5)
    if name.startswith("new"): time.sleep(24)
    a.key(0x11,0x10,0x5A); time.sleep(1.5); a.say(f"undone{' after its worker went' if name.startswith('new') else ''}: {text()!r}")
    log(a); time.sleep(12); log(a); n.kill(); a.stop()
def ends(exe,name,out):
    """The language changed from a window, a drag on a slider, Exit from the menu, and the resident process killed."""
    a=App(exe,name,OWNER,out,True); time.sleep(8); st=a.strips() or 0; r=W.RECT(); u.GetWindowRect(st,C.byref(r)); y=(r.top+r.bottom)//2
    def ask(nth):
        a.click(r.right-30,y,right=True); time.sleep(.3); a.move(600,300); a.post(0x8001,0,0x7B); time.sleep(1)
        for _ in range(nth): a.key(0x28)
        a.key(0x0D); time.sleep(.6)
    ask(1); w=[x for x in a.until("settings",True) if x[1]!="#32768"]; time.sleep(1)
    u.SetWindowPos.argtypes=[W.HWND,W.HWND,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]; u.SetWindowPos(w[0][0],None,0,0,1000,715,4); time.sleep(1)
    ctl(a,"general",880,655); ctl(a,"language list",70,162); a.key(0x26); time.sleep(.3); a.key(0x0D); time.sleep(1.5); a.shot("english"); ini(a,"language","prayer_lang")
    u.PostMessageW(w[0][0],0x10,0,0); a.until("settings closed",False); time.sleep(1); a.shot("after-close"); log(a)
    a.post(FLY); a.until("menu",True); time.sleep(1.5); a.shot("menu-english"); a.key(0x1B); time.sleep(1)
    a.key(0x11,0x12,0x26); time.sleep(.5); a.shot("brightness-hotkey"); log(a); time.sleep(2)
    a.post(FLY); a.until("menu",True); ks=a.kids(); ask(5); time.sleep(3)
    live=[p for p,_,_ in procs() if p in ks+[a.pid]]; a.say(f"after Exit: resident {a.p.poll()}, still running {live}, strip {a.strips()}")
    a.stop()
    b=App(exe,name+"2",OWNER,out,True); time.sleep(6); b.post(FLY); b.until("menu",True); ks=b.kids(); subprocess.run(["taskkill","/F","/PID",str(b.pid)],capture_output=True); time.sleep(2)
    b.say(f"resident killed: windows process still running {[p for p,_,_ in procs() if p in ks]}"); b.stop()
PLAN=json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)),"steps.json")))
if __name__=="__main__":
    exe,name,what,out=sys.argv[1:5]; os.makedirs(out,exist_ok=True)
    for w in what.split(","): globals()[w](exe,f"{name}-{w}",out)
