"""Drives one LiteTray like a person would, takes pictures and measures it from outside."""
import ctypes as C, ctypes.wintypes as W, os, subprocess, sys, time, re, urllib.request, json, shutil
from PIL import ImageGrab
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
    def __init__(s,exe,name,conf,out):
        s.name=name; s.out=out; s.dir=os.path.join(os.environ["RUNNER_TEMP"],"app-"+name); shutil.rmtree(s.dir,ignore_errors=True); os.makedirs(s.dir+"/LiteTray"); s.ini=s.dir+"/LiteTray/settings.ini"
        open(s.ini,"w",encoding="utf-8").write(conf)
        env=dict(os.environ,APPDATA=s.dir); s.t0=time.perf_counter(); s.p=subprocess.Popen([exe],env=env); s.pid=s.p.pid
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
        im=ImageGrab.grab(include_layered_windows=True,all_screens=True); im.save(f"{s.out}/{s.name}-{n}.png")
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
def pomo(exe,name,out):
    a=App(exe,name,OWNER,out); time.sleep(20); a.post(STRIP,a.strips() or 0,2); time.sleep(12); a.shot("pomodoro-strip"); a.fp(30,"pomodoro running","--map"); a.stop()
def looks(exe,name,out):
    a=App(exe,name,OWNER,out); time.sleep(9); a.shot("idle"); st=a.strips() or 0; a.say(f"strip {st}")
    for n,m,l in [("menu",FLY,0),("batteries",STRIP,0),("prayer",STRIP,1),("pomodoro",STRIP,2|0x200|(100<<16))]:
        for turn in ["cold","warm"]:
            if turn=="cold": time.sleep(18); a.say(f"{n}: processes before {len(a.kids())+1}")
            a.post(m,st,l); w=a.until(f"{n} open {turn}",True); time.sleep(2.5); a.shot(f"{n}-{turn}")
            if turn=="cold": a.fp(1,f"{n} open")
            a.post(m,st,l); a.until(f"{n} shut {turn}",False); time.sleep(1)
    time.sleep(25); a.fp(5,"25 s after the last one shut"); a.stop()
if __name__=="__main__":
    exe,name,what,out=sys.argv[1:5]; os.makedirs(out,exist_ok=True)
    for w in what.split(","): globals()[w](exe,f"{name}-{w}",out)
