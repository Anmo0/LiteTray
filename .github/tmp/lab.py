"""Uses LiteTray as a person would, with real clicks and drags, and takes pictures of the screen."""
import ctypes as C, ctypes.wintypes as W, os, subprocess, sys, time, shutil, winreg, atexit, json
from PIL import Image, ImageGrab, ImageDraw, ImageChops
sys.stdout.reconfigure(encoding="utf-8",errors="replace")
u=C.WinDLL("user32",use_last_error=True); k=C.WinDLL("kernel32"); u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
H=W.HWND
for f,r,a in [("FindWindowW",H,[W.LPCWSTR,W.LPCWSTR]),("FindWindowExW",H,[H,H,W.LPCWSTR,W.LPCWSTR]),("PostMessageW",W.BOOL,[H,W.UINT,W.WPARAM,W.LPARAM]),("GetWindowThreadProcessId",W.DWORD,[H,C.c_void_p]),("GetWindowRect",W.BOOL,[H,C.c_void_p]),("ClientToScreen",W.BOOL,[H,C.c_void_p]),("IsWindowVisible",W.BOOL,[H]),("GetClassNameW",C.c_int,[H,W.LPWSTR,C.c_int]),("GetWindowTextW",C.c_int,[H,W.LPWSTR,C.c_int]),("SetWindowPos",W.BOOL,[H,H,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]),("ShowWindow",W.BOOL,[H,C.c_int]),("IsIconic",W.BOOL,[H]),("SetForegroundWindow",W.BOOL,[H])]:
    getattr(u,f).restype=r; getattr(u,f).argtypes=a
FLY,STRIP,TRAY=0x8002,0x8003,0x8001
out=os.path.abspath("out"); os.makedirs(out,exist_ok=True); here=os.path.dirname(os.path.abspath(__file__))
SW,SH=1920,1080
class PE(C.Structure): _fields_=[("s",W.DWORD),("u",W.DWORD),("pid",W.DWORD),("h",C.c_void_p),("m",W.DWORD),("t",W.DWORD),("ppid",W.DWORD),("pri",W.LONG),("f",W.DWORD),("exe",W.WCHAR*260)]
def procs():
    k.CreateToolhelp32Snapshot.restype=W.HANDLE; h=k.CreateToolhelp32Snapshot(2,0); e=PE(); e.s=C.sizeof(PE); o=[]
    ok=k.Process32FirstW(W.HANDLE(h),C.byref(e))
    while ok: o.append((e.pid,e.ppid,e.exe)); ok=k.Process32NextW(W.HANDLE(h),C.byref(e))
    k.CloseHandle(W.HANDLE(h)); return o
class DM(C.Structure): _fields_=[("n",W.WCHAR*32),("sv",W.WORD),("dv",W.WORD),("sz",W.WORD),("dx",W.WORD),("f",W.DWORD),("x",W.LONG),("y",W.LONG),("o",W.DWORD),("fo",W.DWORD),("c",C.c_short*5),("fn",W.WCHAR*32),("lp",W.WORD),("bpp",W.DWORD),("w",W.DWORD),("h",W.DWORD),("rest",W.DWORD*10)]
def mode(w,h):
    global SW,SH
    m=DM(); m.sz=C.sizeof(DM); i=0; seen=set(); r=-99
    while u.EnumDisplaySettingsW(None,i,C.byref(m)):
        seen.add((m.w,m.h)); i+=1
        if (m.w,m.h)==(w,h): r=u.ChangeDisplaySettingsW(C.byref(m),0); break
    print("mode",w,h,"->",r,"" if r==0 else sorted(seen)); time.sleep(2); SW,SH=u.GetSystemMetrics(0),u.GetSystemMetrics(1); return r
def person(**kv):
    p=winreg.CreateKey(winreg.HKEY_CURRENT_USER,r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
    for n,v in kv.items(): winreg.SetValueEx(p,n,0,winreg.REG_DWORD,v)
    r=C.c_void_p(); u.SendMessageTimeoutW(H(0xffff),0x1A,0,C.c_wchar_p("ImmersiveColorSet"),2,2000,C.byref(r)); time.sleep(1.3)
def theme(light): person(AppsUseLightTheme=light,SystemUsesLightTheme=light)
back=None
def ground(n="dusk"):
    """A wallpaper of that name over the whole screen but the taskbar."""
    global back
    old=back; f=[here+"/walls/"+x for x in os.listdir(here+"/walls") if x.startswith(n+".")][0]
    g=here+f"/ground-{n}.png"; Image.open(f).convert("RGB").resize((SW,SH-48)).save(g)
    back=subprocess.Popen([sys.executable,"-c","import tkinter as t,ctypes;ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4));r=t.Tk();r.overrideredirect(1);r.geometry('%dx%d+0+0');i=t.PhotoImage(file=%r);t.Label(r,image=i,bd=0).pack();r.mainloop()"%(SW,SH-48,g)]); time.sleep(2)
    if old: old.kill(); time.sleep(.3)
atexit.register(lambda: back and back.kill())
def prepare(w=1920,h=1080):
    p=winreg.CreateKey(winreg.HKEY_LOCAL_MACHINE,r"SOFTWARE\Microsoft\Windows\DWM"); winreg.SetValueEx(p,"ForceEffectMode",0,winreg.REG_DWORD,2)
    subprocess.run(["taskkill","/F","/IM","dwm.exe"],capture_output=True); time.sleep(6)
    mode(w,h); person(EnableTransparency=1); ground()
def quiet():
    F=C.WINFUNCTYPE(W.BOOL,H,W.LPARAM)
    def f(h,_):
        c=C.create_unicode_buffer(80); u.GetClassNameW(h,c,80)
        if c.value in ("CASCADIA_HOSTING_WINDOW_CLASS","ConsoleWindowClass") and u.IsWindowVisible(h) and not u.IsIconic(h): u.ShowWindow(h,7)
        return True
    u.EnumWindows(F(f),0); time.sleep(.4)
BASE="""[general]
first_run_done = true
check_updates = false
prayer = %(prayer)s
prayer_city = Makkah
prayer_lang = %(lang)s
language = %(lang)s
pomodoro = true
sonar = true
sound_mute = true
mic_mute = true
brightness_link = true
%(more)s

[setup Headset]
default_id = a
default_name = Headset (Wireless)
comms_id = a
comms_name = Headset (Wireless)
pins = keep

[setup Speakers]
default_id = b
default_name = Speakers (USB Audio)
comms_id = b
comms_name = Speakers (USB Audio)
pins = keep
"""
def conf(lang="en",prayer="true",more=""): return BASE%dict(lang=lang,prayer=prayer,more=more)
class App:
    def __init__(s,name,text,exe="new",wait=5):
        s.name=name; s.dir=os.path.join(os.environ["RUNNER_TEMP"],"app-"+name); shutil.rmtree(s.dir,ignore_errors=True); os.makedirs(s.dir+"/LiteTray"); os.makedirs(s.dir+"/demo"); s.ini=s.dir+"/LiteTray/settings.ini"
        open(s.ini,"w",encoding="utf-8").write(text)
        s.env=dict(os.environ,APPDATA=s.dir,LITETRAY_DEMO=s.dir+"/demo",LITETRAY_LOG="1"); s.p=subprocess.Popen([os.path.abspath(f"bin/{exe}.exe")],env=s.env); s.pid=s.p.pid
        atexit.register(s.kill); time.sleep(wait); quiet(); s.move(SW-20,SH//2)
    def say(s,*t): print(f"[{s.name}]",*t,flush=True)
    def kids(s): return [p for p,pp,n in procs() if pp==s.pid and n.lower().endswith(".exe") and "conhost" not in n.lower()]
    def kill(s):
        for p in s.kids()+[s.pid]: subprocess.run(["taskkill","/F","/PID",str(p)],capture_output=True)
    def stop(s):
        if s.p.poll() is not None: s.say("EXITED",s.p.poll())
        f=s.dir+"/LiteTray/crash.txt"
        if os.path.exists(f): s.say("CRASH",open(f,encoding="utf-8",errors="replace").read()[-3000:])
        f=s.dir+"/LiteTray/log.txt"
        if os.path.exists(f):
            bad=[l for l in open(f,encoding="utf-8",errors="replace") if "panic" in l or "made in the resident" in l or "not shown" in l]
            if bad: s.say("LOG","".join(bad)[:2000])
        shutil.copy(s.ini,f"{out}/{s.name}.ini"); s.kill(); time.sleep(1)
    def hwnd(s): return u.FindWindowW("LiteTrayMsg",None)
    def post(s,m,w=0,l=0): u.PostMessageW(s.hwnd(),m,w,l)
    def cmd(s,who,t,wait=.5):
        f=f"{s.dir}/demo/{who}"; 
        if os.path.exists(f+".ok"): os.remove(f+".ok")
        open(f+".tmp","w").write(t); os.replace(f+".tmp",f+".txt"); t0=time.time()
        while not os.path.exists(f+".ok") and time.time()-t0<6: time.sleep(.03)
        if not os.path.exists(f+".ok"): s.say("command not taken:",who,t)
        time.sleep(wait)
    def windows(s):
        pids=[s.pid]+s.kids(); o=[]
        @C.WINFUNCTYPE(C.c_bool,H,W.LPARAM)
        def f(h,_):
            p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p))
            if p.value in pids and u.IsWindowVisible(h):
                r=W.RECT(); u.GetWindowRect(h,C.byref(r)); t=C.create_unicode_buffer(200); u.GetWindowTextW(h,t,200); c=C.create_unicode_buffer(200); u.GetClassNameW(h,c,200)
                if r.right-r.left>30 and r.right>0 and r.left<8000: o.append((h,c.value,t.value,(r.left,r.top,r.right,r.bottom)))
            return True
        u.EnumWindows(f,0); return o
    def win(s,title,limit=8):
        t=time.time()
        while time.time()-t<limit:
            for w in s.windows():
                if (w[1]=='Window Class' and w[3][2]-w[3][0]>700) if title=='Settings' else w[2]==title: return w
            time.sleep(.05)
        s.say("no window",title,s.windows()); return None
    def notice(s): return [w for w in s.windows() if w[1]=="LiteTrayNotice"]
    def strip(s): return u.FindWindowExW(u.FindWindowW("Shell_TrayWnd",None),None,"LiteTrayStrip",None)
    def move(s,x,y): u.SetCursorPos(int(x),int(y)); u.mouse_event(1,0,0,0,0)
    def click(s,x,y,right=False,hold=0):
        s.move(x,y); time.sleep(.15); u.mouse_event(8 if right else 2,0,0,0,0); time.sleep(.05+hold); u.mouse_event(16 if right else 4,0,0,0,0)
    def drag(s,x,y,y2):
        s.move(x,y); time.sleep(.2); u.mouse_event(2,0,0,0,0); time.sleep(.1); n=12
        for i in range(1,n+1): s.move(x,y+(y2-y)*i/n); time.sleep(.03)
        time.sleep(.3)
    def drop(s): u.mouse_event(4,0,0,0,0); time.sleep(.5)
    def key(s,*v):
        for x in v: u.keybd_event(x,0,0,0)
        for x in reversed(v): u.keybd_event(x,0,2,0)
    # Settings
    def settings(s,w=940,h=900,x=None,y=None,page=8,tab=0,big=False):
        s.cmd("r","settings=1",1.5); s.sw=s.win("Settings")
        if not s.sw: return
        h_=s.sw[0]
        if big: u.ShowWindow(h_,3)
        else: u.SetWindowPos(h_,None,(SW-w)//2 if x is None else x,20 if y is None else y,w+16,h+39,4)
        time.sleep(1.2); s.go(page,tab); u.SetForegroundWindow(h_); return h_
    def go(s,page,tab=None): s.cmd("w",f"page={page}"+("" if tab is None else f" tab={tab}"),.9)
    def at(s,x,y):
        p=W.POINT(0,0); u.ClientToScreen(s.sw[0],C.byref(p)); return p.x+x,p.y+y+20
    def read(s): return open(s.ini,encoding="utf-8").read().splitlines()
    def ctl(s,what,x,y,wait=.9):
        old=s.read(); s.click(*s.at(x,y)); time.sleep(wait); new=s.read(); s.say(what+":",[l for l in old if l not in new],"->",[l for l in new if l not in old])
    def pic(s,n): s.move(SW-20,SH//2) if not getattr(s,"stay",0) else None; time.sleep(.3); r=s.win("Settings")[3]; shot(n,(max(0,r[0]-10),max(0,r[1]-10),min(SW,r[2]+10),min(SH,r[3]+10)))
    def menu(s,n):
        s.post(FLY); w=s.win("LiteTray"); time.sleep(1.6)
        if w: r=s.win("LiteTray")[3]; s.say(n,"menu",r); shot(n,(r[0]-20,r[1]-20,min(SW,r[2]+20),SH))
        return w
    def shut(s): s.key(0x1B); time.sleep(1)
    def bar(s,n):
        h=s.strip()
        if not h or not u.IsWindowVisible(h): s.say(n,"no strip"); return shot(n,(0,SH-48,760,SH))
        r=W.RECT(); u.GetWindowRect(h,C.byref(r)); s.say(n,"strip",(r.left,r.top,r.right,r.bottom)); return shot(n,(0,r.top,max(760,r.right+20),r.bottom))
    def context(s,n):
        # A click of our own first, or the menu may not come to the front.
        s.move(600,300); s.post(TRAY,0,0x7B); time.sleep(1); shot(n,(560,0,1000,340)); s.post(0x1F); time.sleep(.5)
def shot(name,box=None):
    im=ImageGrab.grab(include_layered_windows=True,all_screens=True).convert("RGB"); im=im.crop([int(v) for v in box]) if box else im; im.save(f"{out}/{name}.png"); return im

def same():
    """Untouched, everything looks as in 2.4.0, pixel by pixel."""
    prepare(); got={}
    for light,lang in [(0,"en"),(1,"ar")]:
        theme(light)
        for exe in ("main","new"):
            a=App(f"same-{exe}-{lang}",conf(lang,"false"),exe); t=f"{lang}-{exe}"
            a.key(0x11,0x12,0x26); time.sleep(.9); n=a.notice(); a.say("notice",n); got[t,"notice"]=shot(t+"-notice",(660,800,1260,1020)); t0=time.time()
            while a.notice() and time.time()-t0<6: time.sleep(.01)
            a.say(f"notice gone {time.time()-t0+.9:.2f} s after the key"); time.sleep(.5)
            a.menu(t+"-menu"); got[t,"menu"]=Image.open(f"{out}/{t}-menu.png"); a.shut()
            got[t,"bar"]=a.bar(t+"-bar")
            a.post(STRIP,a.strip() or 0,0); time.sleep(2); w=a.win("LiteTray Batteries"); got[t,"card"]=shot(t+"-card",w[3]) if w else None; a.post(STRIP,a.strip() or 0,0); time.sleep(1)
            a.context(t+"-context"); got[t,"context"]=Image.open(f"{out}/{t}-context.png")
            if exe=="main": a.settings(page=1); a.pic(t+"-settings")
            a.stop()
        for w in ("notice","menu","bar","card","context"):
            x,y=got[f"{lang}-main",w],got[f"{lang}-new",w]
            if not x or not y: print(lang,w,"MISSING"); continue
            if x.size!=y.size: print(lang,w,"SIZE",x.size,y.size); continue
            d=ImageChops.difference(x.convert("RGB"),y.convert("RGB")).convert("L"); print(lang,w,"SAME" if d.getextrema()[1]<=3 else f"DIFFERS most {d.getextrema()[1]} at {d.point(lambda v:255 if v>3 else 0).getbbox()} of {x.size}",flush=True)
def page():
    """The Customise page and what changed on the others, both languages and themes, normal and small."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en"),(0,"en"),(1,"ar")]:
        theme(light); a=App(f"page-{lang}-{light}",conf(lang,more="apollo = true\n" if light else "")); a.settings(940,960); m=f"{lang}-{'light' if light else 'dark'}"
        for t in range(4): a.go(8,t); a.pic(f"{m}-tab{t}")
        if (lang,light) in [("ar",0),("en",1)]:
            for p in (0,2,3,4): a.go(p); a.pic(f"{m}-page{p}")
            u.SetWindowPos(a.sw[0],None,400,100,780,520,4); time.sleep(1.2)
            for t in range(4): a.go(8,t); a.pic(f"{m}-small{t}")
        a.stop()
MINE="""settings_pages = prayer, sound, -display, batteries, pomodoro, -keyboard, integrations
menu = batteries, switches, sound, -display
menu_parts = setups, -outputs, apps, -awake, apollo
taskbar = pomodoro, prayer, -batteries
message_place = top-right
"""
def huge(a,name,w=2560,h=1400):
    """Larger than the runner's screen: the window paints itself into a file, laid over the blurred ground."""
    from PIL import ImageFilter
    a.cmd("w","huge=1",.5); u.SetWindowPos(a.sw[0],None,0,0,w,h,0x414); time.sleep(2); r=W.RECT(); u.GetWindowRect(a.sw[0],C.byref(r)); a.say(name,"window",(r.right-r.left,r.bottom-r.top))
    def take(n):
        a.cmd("w","snap=x",1)
        for f in os.listdir(a.dir+"/demo"):
            if f.endswith(".rgba"):
                size=tuple(int(v) for v in f[2:-5].split("x")); p=a.dir+"/demo/"+f; im=Image.frombuffer("RGBA",size,open(p,"rb").read(),"raw","RGBA",0,1); os.remove(p)
                print(n,size,"alpha",im.getchannel("A").getextrema()); g=Image.open(here+"/walls/dusk.png").convert("RGB").resize(size).filter(ImageFilter.GaussianBlur(40)); g.paste(im.convert("RGB"),(0,0),im.getchannel("A")) if im.getchannel("A").getextrema()[0]<255 else g.paste(im.convert("RGB")); g.save(f"{out}/{n}.png")
    return take
def wide():
    """Maximised on 1920x1080 and as large as 2560x1440; the board with pages hidden."""
    prepare(); n="1920"
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); a=App(f"wide-{lang}",conf(lang)); a.settings(big=True); m=f"{n}-{lang}"
        for t in range(4): a.go(8,t); a.pic(f"{m}-tab{t}")
        u.ShowWindow(a.sw[0],9); take=huge(a,m)
        for t in range(4): a.go(8,t); take(f"2560-{lang}-tab{t}")
        a.stop()
    theme(0); a=App("wide-mine",conf("en",more=MINE)); a.settings(big=True); a.pic(f"{n}-mine-tab0"); a.stop()
    a=App("board-mine",conf("ar",more=MINE+"settings_style = board\n")); a.settings(big=True,page=-1); a.pic(f"{n}-board-mine"); u.ShowWindow(a.sw[0],9); huge(a,"board")("2560-board-mine"); a.stop()
    a=App("board",conf("en",more="settings_style = board\n")); a.settings(big=True,page=-1); a.pic(f"{n}-board"); u.ShowWindow(a.sw[0],9); time.sleep(.5); u.SetWindowPos(a.sw[0],None,300,100,956,700,4); time.sleep(1.2); a.pic("board-small")
    a.go(8,3); a.pic("board-customise"); a.stop()
    a=App("board-small-mine",conf("en",more=MINE+"settings_style = board\n")); a.settings(940,660,page=-1); a.pic("board-small-mine"); a.stop()
def fresh():
    """The board as it opens, nothing touched."""
    prepare(); theme(0)
    for name,more,exe in [("main","","main"),("new","","new"),("mine",MINE,"new")]:
        a=App("fresh-"+name,conf("en",more=more+"settings_style = board\n"),exe); a.cmd("r","settings=1",3); a.sw=a.win("Settings"); a.pic(name)
        print(open(a.dir+"/demo/note.txt",encoding="utf-8").read()); a.stop()
BOX="""import tkinter as t,sys,ctypes
ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
r=t.Tk(); r.title('typing'); full=sys.argv[1]=='full'
r.geometry('%dx%d+0+0'%(r.winfo_screenwidth(),r.winfo_screenheight()) if full else '500x200+600+300')
if full: r.overrideredirect(1); r.attributes('-topmost',1)
e=t.Text(r,font=('Segoe UI',30)); e.pack(fill='both',expand=1); e.insert('1.0','\u0627\u062b\u0645\u0645\u062e'); e.tag_add('sel','1.0','end-1c')
def go(): r.focus_force(); e.focus_force(); e.tag_add('sel','1.0','end-1c')
def note(): open(sys.argv[2],'w',encoding='utf-8').write(e.get('1.0','end-1c')); r.after(200,note)
e.bind('<Control-k>',lambda _:'break'); r.after(300,go); note(); r.mainloop()"""
def typing(a,what,full):
    """Ctrl+K on a word typed in the wrong layout, in a plain window or one over the whole screen."""
    f=a.dir+"/typed.txt"; p=subprocess.Popen([sys.executable,"-c",BOX,"full" if full else "window",f]); time.sleep(3)
    x,y=(SW//2,SH//2+200) if full else (850,450); a.key(0x11,0x4B); time.sleep(2.5); a.say(what,"->",open(f,encoding="utf-8").read()); p.kill(); time.sleep(1.5)
def joined():
    """The shortcut in games and Customise together."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); a=App(f"joined-{lang}",conf(lang)); a.settings(940,700,page=6); m=f"{lang}-{'light' if light else 'dark'}"; a.pic(m+"-keyboard")
        a.ctl("games on",870 if lang=="en" else 70,512); a.pic(m+"-keyboard-on"); a.go(8,3); a.pic(m+"-pages"); a.stop()
    theme(0)
    for name,more in [("plain",""),("games","fix_in_games = true\n"),("hidden","fix_in_games = true\nlayout_fix = true\n"+MINE)]:
        a=App("keys-"+name,conf("en",more=more)); typing(a,"window",False); typing(a,"whole screen",True)
        if name=="hidden": a.settings(940,900,page=8,tab=3); a.pic("keyboard-hidden"); a.say([l for l in a.read() if "pages" in l or "games" in l])
        a.stop()
def use():
    """By hand: hide, move, put back; and what the menu, the taskbar and the right-click menu make of it."""
    prepare(); theme(0); a=App("use",conf("en")); a.menu("0-menu"); a.shut(); a.bar("0-bar"); a.context("0-context")
    a.settings(940,960,x=300,y=10)
    a.ctl("hide Keep awake",870,357); a.pic("1-awake-hidden"); a.menu("1-menu"); a.shut()
    a.ctl("hide Display",870,245); a.pic("2-display-hidden"); a.menu("2-menu"); a.shut()
    a.stay=1; old=a.read(); a.drag(*a.at(535,301),a.at(535,189)[1]-6); a.pic("3-held"); a.drop(); a.stay=0; time.sleep(.6); new=a.read(); a.say("batteries dragged to the top:",[l for l in new if l not in old]); a.pic("3-dropped"); a.menu("3-menu"); a.shut()
    u.SetForegroundWindow(a.sw[0]); a.click(*a.at(535,189)); time.sleep(.3); a.key(0x28); time.sleep(.5); a.say("arrow key down:",[l for l in a.read() if l.startswith("menu =")]); a.pic("4-key")
    a.ctl("apps chip off",755,431); a.ctl("right-click: start with Windows off",870,586+0); a.pic("5-more"); a.menu("5-menu"); a.shut(); a.context("5-context")
    a.ctl("Original",880,91); a.pic("6-original"); a.menu("6-menu"); a.shut(); a.ctl("Undo",885,91); a.pic("7-undone")
    # Keep awake on while it is hidden: it shows itself.
    a.go(2); u.SetForegroundWindow(a.sw[0]); a.click(*a.at(870,520)); time.sleep(.6); a.pic("8-display"); a.say("keep awake on, by its page")
    a.menu("8-menu-on"); a.shut(); a.context("8-context-on"); a.go(8,0); a.pic("8-customise-on"); a.go(2); u.SetForegroundWindow(a.sw[0]); a.click(*a.at(870,520)); time.sleep(.6); a.say("keep awake off again"); a.menu("8-menu-off"); a.shut()
    a.go(8,1); a.ctl("taskbar: hide prayer",870,338); a.bar("9-bar"); a.pic("9-tab")
    a.drag(*a.at(315,402),a.at(315,274)[1]-6); a.drop(); time.sleep(.5); a.bar("10-bar"); a.pic("10-tab"); a.say([l for l in a.read() if l.startswith("taskbar")])
    a.ctl("hide batteries",870,338); a.ctl("hide pomodoro",870,274); a.bar("11-bar"); a.ctl("show pomodoro",870,274); a.bar("12-bar")
    a.go(8,3); a.stop()
def say():
    """Messages: for how long, where, which."""
    prepare(); theme(0)
    def stays(a,what,go):
        go(); t=time.time()
        while not a.notice() and time.time()-t<3: time.sleep(.01)
        t=time.time(); w=a.notice()
        if not w: return a.say(what,"no message")
        time.sleep(.6); r=a.notice(); shot(what,(0,0,SW,SH)) if what.startswith("full") else None
        while a.notice() and time.time()-t<15: time.sleep(.01)
        a.say(what,f"stayed {time.time()-t:.2f} s at",r and r[0][3])
    up=lambda a: (lambda: a.key(0x11,0x12,0x26))
    a=App("say",conf("en")); stays(a,"brightness as it comes",up(a)); stays(a,"prayer as it comes",lambda: a.cmd("r","call=en",0)); stays(a,"mute as it comes",lambda: a.key(0x11,0x12,0x4D)); a.stop()
    for i,p in enumerate(["top-left","top","top-right","bottom-left","bottom","bottom-right"]):
        st=["classic","clear","fill","ring","capsule"][i%5]
        a=App(f"at-{p}",conf("ar" if i%2 else "en",more=f"message_place = {p}\nmessage_seconds = brightness 4, prayer 8\nnotice_style = {st}\n"),wait=4); a.key(0x11,0x12,0x26); time.sleep(.09); shot(f"at-{p}-coming",(0,0,SW,SH)); stays(a,f"full-{p}",lambda: None); a.stop()
    a=App("off",conf("en",more="messages_off = brightness\nbright_step = 25\n")); stays(a,"brightness off",up(a)); stays(a,"prayer still on",lambda: a.cmd("r","call=ar",0)); a.stop()
    a=App("keys",conf("en",more="bright_up = Ctrl+Alt+F7\nbright_down = Ctrl+Alt+F8\nbright_step = 25\n")); stays(a,"old key",up(a)); stays(a,"full-new-key",lambda: a.key(0x11,0x12,0x76)); a.stop()
    a=App("low",conf("en",more="notice_all = true\nmessage_place = bottom-right\n")); stays(a,"full-low battery",lambda: a.cmd("r","low=1",0)); a.stop()
    a=App("pomo",conf("en",more="message_seconds = pomodoro 5\nmessage_place = top-right\n")); a.cmd("r","do=click"); a.cmd("r","left=1",0); time.sleep(1.5); a.move(900,500); stays(a,"full-pomodoro",lambda: a.move(950,520)); a.stop()
    a=App("pomo-off",conf("en",more="messages_off = pomodoro\n")); a.cmd("r","do=click"); a.cmd("r","left=1",0); stays(a,"pomodoro off",lambda: time.sleep(1.5)); a.bar("pomo-off-bar"); a.stop()
def idle():
    """Left alone: processor time and memory of both."""
    prepare()
    for turn in range(2):
        for exe,more in [("main",""),("new",""),("new",MINE+"main_taskbar = true\n")]:
            a=App(f"idle-{exe}-{turn}",conf("ar",more=more),exe,wait=60); del a.env["LITETRAY_DEMO"]
            r=subprocess.run([os.path.abspath(f"bin/footprint-{exe}.exe"),str(a.pid),"60"],capture_output=True,text=True).stdout; a.say("arranged" if more else "as it comes",r.splitlines()[:2]); a.stop()

HOLD="""import ctypes as C,sys,time
u=C.windll.user32
for i,k in enumerate(sys.argv[1:]):
    m,v=k.split(':'); print(k,u.RegisterHotKey(None,i+1,int(m),int(v)),flush=True)
class M(C.Structure): _fields_=[('h',C.c_void_p),('m',C.c_uint),('w',C.c_void_p),('l',C.c_void_p),('t',C.c_uint),('p',C.c_long*2)]
m=M()
while u.GetMessageW(C.byref(m),None,0,0)>0: print('HOTKEY',m.m,m.w,flush=True)"""
def holder(*keys):
    """Another program with these shortcuts (modifiers:key)."""
    p=subprocess.Popen([sys.executable,"-c",HOLD,*keys],stdout=subprocess.PIPE,text=True); atexit.register(p.kill); time.sleep(1); return p
def btn(name,kind,target,hidden="false"): return f"\n[button]\nname = {name}\nkind = {kind}\nopen = {target}\nhidden = {hidden}\n"
W_="C:\\Windows\\"
TWELVE=[("Notepad","program",W_+"System32\\notepad.exe"),("Downloads","folder","C:\\Users"),("Youtube","site","https://youtube.com"),("Registry Editor","program",W_+"regedit.exe"),("Github","site","https://github.com"),("Task Manager","program",W_+"System32\\Taskmgr.exe"),("Calculator","program",W_+"System32\\calc.exe"),("Gone game","program","C:\\Games\\gone.exe"),("Wikipedia","site","https://wikipedia.org"),("Explorer","program",W_+"explorer.exe"),("Windows","folder","C:\\Windows"),("Control Panel","program",W_+"System32\\control.exe")]
def own(n): return "".join(btn(*b) for b in TWELVE[:n])
def title_drag(a,dx,dy,steps=40,every=0):
    """Drags Settings by its title bar; now and then a picture, to see whether its glass keeps up."""
    r=a.win("Settings")[3]; x,y=r[0]+300,r[1]+16; a.move(x,y); time.sleep(.2); u.mouse_event(2,0,0,0,0); time.sleep(.1); got=[]
    for i in range(1,steps+1):
        a.move(x+dx*i/steps,y+dy*i/steps); time.sleep(.012)
        if every and i%every==0: got.append((ImageGrab.grab(include_layered_windows=True,all_screens=True).convert("RGB"),a.win("Settings")[3]))
    u.mouse_event(4,0,0,0,0); time.sleep(.5); return got
def frame():
    """The title bar by hand: its buttons, moving, sizing, maximizing, snapping; and the glass under it."""
    prepare(); theme(0); ground("busy"); a=App("frame",conf("en")); a.settings(980,700,x=100,y=60,page=1); a.pic("0-there")
    r0=a.win("Settings")[3]
    for i,(im,r) in enumerate(title_drag(a,700,200,60,12)): im.save(f"{out}/1-moving-{i}.png")
    r1=a.win("Settings")[3]; a.say("moved by",r1[0]-r0[0],r1[1]-r0[1]); a.pic("2-moved")
    for n,dx in (("min",-115),("max",-69),("close",-23)):
        r=a.win("Settings")[3]; a.move(r[2]-8+dx,r[1]+16); time.sleep(.5); shot(f"3-over-{n}",(r[2]-260,r[1],r[2]+10,r[1]+60))
    a.move(5,5); time.sleep(.4); r=a.win("Settings")[3]; shot("3-over-none",(r[2]-260,r[1],r[2]+10,r[1]+60))
    a.click(r[2]-8-69,r[1]+16); time.sleep(.12); shot("4-maximizing"); time.sleep(1.2); a.say("maximized",bool(u.IsZoomed(a.sw[0])),a.win("Settings")[3]); a.move(5,500); shot("4-maximized")
    r=a.win("Settings")[3]; a.click(SW-69,12); time.sleep(.12); shot("5-restoring"); time.sleep(1.2); a.say("back",bool(u.IsZoomed(a.sw[0])),a.win("Settings")[3]); shot("5-restored")
    r=a.win("Settings")[3]; a.click(r[0]+400,r[1]+16); time.sleep(.05); u.mouse_event(2,0,0,0,0); u.mouse_event(4,0,0,0,0); time.sleep(1.2); a.say("double click on the title:",bool(u.IsZoomed(a.sw[0]))); u.ShowWindow(a.sw[0],9); time.sleep(1)
    u.SetWindowPos(a.sw[0],None,200,60,980,700,4); time.sleep(.8); r=a.win("Settings")[3]; x,y=r[2]-7,r[3]-7; a.move(x,y); time.sleep(.2); u.mouse_event(2,0,0,0,0)
    for i in range(20): a.move(x-i*8,y-i*6); time.sleep(.02)
    shot("6-sizing"); u.mouse_event(4,0,0,0,0); time.sleep(.6); r2=a.win("Settings")[3]; a.say("sized by",r2[2]-r[2],r2[3]-r[3]); shot("6-sized")
    r=a.win("Settings")[3]; x,y=r[0]+500,r[1]+1; a.move(x,y); time.sleep(.2); u.mouse_event(2,0,0,0,0)
    for i in range(10): a.move(x,y-i*4); time.sleep(.02)
    u.mouse_event(4,0,0,0,0); time.sleep(.6); r2=a.win("Settings")[3]; a.say("top edge moved by",r2[1]-r[1],"bottom",r2[3]-r[3])
    a.click(r2[0]+500,r2[1]+16,right=True); time.sleep(.8); shot("7-title-menu"); a.key(0x1B); time.sleep(.4)
    u.SetForegroundWindow(a.sw[0]); a.key(0x5B,0x25); time.sleep(1.5); shot("8-snapped"); a.key(0x1B); time.sleep(.5); a.say("snapped",a.win("Settings")[3]); u.ShowWindow(a.sw[0],9); time.sleep(.8)
    r=a.win("Settings")[3]; a.click(r[2]-8-115,r[1]+16); time.sleep(.1); shot("9-minimizing"); time.sleep(1); a.say("minimized",bool(u.IsIconic(a.sw[0]))); shot("9-minimized"); u.ShowWindow(a.sw[0],9); time.sleep(.1); shot("9-coming-back"); time.sleep(1); shot("9-back")
    # Another window in front, then back.
    p=subprocess.Popen(["notepad.exe"]); time.sleep(3); shot("10-behind"); u.SetForegroundWindow(a.sw[0]); time.sleep(.6); shot("10-front"); subprocess.run(["taskkill","/F","/IM","notepad.exe"],capture_output=True); time.sleep(.5)
    person(EnableTransparency=0); time.sleep(.8); shot("11-solid"); person(EnableTransparency=1); time.sleep(1.2); shot("11-glass")
    u.SetForegroundWindow(a.sw[0]); a.key(0x11,0x5B,0x44); time.sleep(2.5); shot("13-other-desktop"); a.key(0x11,0x5B,0x25); time.sleep(2.5); shot("13-back"); a.key(0x11,0x5B,0x27); time.sleep(2); a.key(0x11,0x5B,0x73); time.sleep(2); shot("13-alone")
    a.say("left over windows before closing:",[w[1] for w in a.windows()]); r=a.win("Settings")[3]; a.click(r[2]-8-23,r[1]+16); time.sleep(1); a.say("after closing:",[w[1] for w in a.windows()]); shot("12-closed"); a.stop()
def speed():
    """How long the menu and Settings take to open, first and again; memory and the compositor's work."""
    prepare(); theme(0); ground("dusk"); import re
    def cpu(pid):
        h=k.OpenProcess(0x1000,0,pid); t=[W.FILETIME() for _ in range(4)]; k.GetProcessTimes(h,*[C.byref(x) for x in t]); k.CloseHandle(h); return sum((x.dwHighDateTime<<32|x.dwLowDateTime) for x in t[2:])/1e4
    k.OpenProcess.restype=W.HANDLE; k.GetProcessTimes.argtypes=[W.HANDLE]+[C.c_void_p]*4; k.CloseHandle.argtypes=[W.HANDLE]
    class PM(C.Structure): _fields_=[("cb",W.DWORD),("pf",W.DWORD)]+[(f"x{i}",C.c_size_t) for i in range(8)]+[("priv",C.c_size_t),("pws",C.c_size_t),("shared",C.c_uint64)]
    def mem(pid):
        h=k.OpenProcess(0x1410,0,pid); m=PM(); m.cb=C.sizeof(PM); C.WinDLL("psapi").GetProcessMemoryInfo(W.HANDLE(h),C.byref(m),m.cb); k.CloseHandle(h); return round(m.priv/1048576,1),round(m.pws/1048576,1)
    dwm=[p for p,pp,n in procs() if n.lower()=="dwm.exe"][0]
    for turn in range(3):
        for exe in (EXES if turn%2==0 else EXES[::-1]):
            a=App(f"speed-{exe}-{turn}",conf("en"),exe,wait=6); log=a.dir+"/LiteTray/log.txt"
            for i in range(4): a.post(FLY); time.sleep(1.2); i==2 and a.say("menu open, memory (private, in use alone)",[mem(p) for p in a.kids()+[a.pid]]); a.shut()
            a.say("menu",re.findall(r"menu: painted at (\d+) ms, open at (\d+)",open(log,encoding="utf-8",errors="replace").read()))
            t0=time.time(); a.cmd("r","settings=1",0); w=a.win("Settings"); a.sw=w; t1=time.time(); c=W.DWORD(1)
            while time.time()-t1<4:
                C.WinDLL("dwmapi").DwmGetWindowAttribute(H(w[0]),14,C.byref(c),4)
                if not c.value: break
                time.sleep(.004)
            a.say(f"settings on screen after {1000*(time.time()-t0):.0f} ms"); time.sleep(1.5); a.say("settings open, memory",[mem(p) for p in a.kids()+[a.pid]])
            x=cpu(dwm); y=sum(cpu(p) for p in a.kids()+[a.pid]); time.sleep(5); a.say(f"settings open and still, 5 s: dwm {cpu(dwm)-x:.0f} ms, LiteTray {sum(cpu(p) for p in a.kids()+[a.pid])-y:.0f} ms")
            x=cpu(dwm); title_drag(a,300,100,150); a.say(f"dragging it: dwm {cpu(dwm)-x:.0f} ms"); a.stop()
def cost():
    """What Settings costs, old and new and new with one blur: opening it 6 times, moving it 4 times with its picture."""
    prepare(); theme(0); ground("dusk"); u.SystemParametersInfoW(37,1,None,2)
    k.OpenProcess.restype=W.HANDLE; k.GetProcessTimes.argtypes=[W.HANDLE]+[C.c_void_p]*4; k.CloseHandle.argtypes=[W.HANDLE]
    def cpu(pid):
        h=k.OpenProcess(0x1000,0,pid); t=[W.FILETIME() for _ in range(4)]; k.GetProcessTimes(h,*[C.byref(x) for x in t]); k.CloseHandle(h); return sum((x.dwHighDateTime<<32|x.dwLowDateTime) for x in t[2:])/1e4
    dwm=[p for p,pp,n in procs() if n.lower()=="dwm.exe"][0]; V=[("main",None),("new",None)]; allo={}
    for turn in range(3):
        for exe,one in V[turn%2:]+V[:turn%2]:
            n=exe+("-one" if one else ""); os.environ.pop("LITETRAY_ONE",None)
            if one: os.environ["LITETRAY_ONE"]="1"
            a=App(f"cost-{n}-{turn}",conf("en"),exe,wait=6); ms=[]; mv=[]; op=[]
            for i in range(6):
                x=cpu(dwm); t0=time.time(); a.cmd("r","settings=1",0); w=a.win("Settings"); c=W.DWORD(1)
                while time.time()-t0<4:
                    C.WinDLL("dwmapi").DwmGetWindowAttribute(H(w[0]),14,C.byref(c),4)
                    if not c.value: break
                    time.sleep(.002)
                ms.append(round(1000*(time.time()-t0))); time.sleep(1.2); op.append(round(cpu(dwm)-x))
                if i<5: u.PostMessageW(w[0],0x10,0,0); time.sleep(.8)
            a.sw=w; u.SetWindowPos(w[0],None,200,80,980,700,4); time.sleep(1); a.pic(f"cost-{n}-{turn}")
            for i in range(4):
                x=cpu(dwm); t0=time.time(); got=title_drag(a,(500,-500)[i%2],(150,-150)[i%2],100,50 if i==3 and turn==0 else 0); mv.append(round((cpu(dwm)-x)/(time.time()-t0),0))
                for j,(im,r) in enumerate(got): im.save(f"{out}/cost-{n}-move{j}.png")
            time.sleep(.5); x=cpu(dwm); time.sleep(4); still=round(cpu(dwm)-x)
            a.say("open ms",ms,"dwm ms to open",op,"dwm ms per second of moving",mv,"still 4 s",still); allo.setdefault(n,[]).append((sorted(ms)[3],sum(op)/6,sum(mv)/4)); a.stop()
    for n,v in allo.items(): print("MEAN",n,[round(sum(x[i] for x in v)/3) for i in range(3)])
EXES=['main','new']
def look():
    """First pictures of the page and the menu."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); m=f"{lang}-{'light' if light else 'dark'}"
        h=holder("3:83","3:77") if light else None
        a=App(f"look-{lang}",conf(lang,more="fix_undo = Ctrl+K\n" if light else "")+(own(5) if light else "")); time.sleep(4); shot(m+"-start",(0,0,SW,SH)); a.settings(940,960,page=6); a.pic(m+"-keys"); a.go(8,0); time.sleep(3); a.pic(m+"-menu-tab"); a.go(1); a.pic(m+"-sound"); a.go(2); a.pic(m+"-display")
        u.SetWindowPos(a.sw[0],None,400,100,780,520,4); time.sleep(1.2); a.go(6); a.pic(m+"-small-keys"); a.go(8,0); a.pic(m+"-small-menu"); a.stop()
        if h: h.kill()
    theme(0)
    for n in (0,1,2,3,5,7,12):
        a=App(f"menu-{n}",conf("ar" if n%2 else "en")+own(n)); a.menu(f"menu-{n}"); a.shut(); time.sleep(4); a.menu(f"menu-{n}-again"); a.stop()
def same():
    """No buttons: everything looks as before, pixel by pixel."""
    prepare(); got={}
    for light,lang in [(0,"en"),(1,"ar")]:
        theme(light)
        for exe in ("main","new"):
            a=App(f"same-{exe}-{lang}",conf(lang,"false","menu_parts = setups, outputs, apps, awake, apollo, -close\n" if exe=="new" else ""),exe); t=f"{lang}-{exe}"
            a.menu(t+"-menu"); got[t,"menu"]=Image.open(f"{out}/{t}-menu.png"); a.shut()
            a.context(t+"-context"); got[t,"context"]=Image.open(f"{out}/{t}-context.png"); a.stop()
        for w in ("menu","context"):
            x,y=got[f"{lang}-main",w],got[f"{lang}-new",w]
            if x.size!=y.size: print(lang,w,"SIZE",x.size,y.size); continue
            d=ImageChops.difference(x.convert("RGB"),y.convert("RGB")).convert("L"); print(lang,w,"SAME" if d.getextrema()[1]<=3 else f"DIFFERS most {d.getextrema()[1]} at {d.point(lambda v:255 if v>3 else 0).getbbox()} of {x.size}",flush=True)

CTRL,ALT,SHIFT=0x11,0x12,0x10
def kbd(t):
    for c in t:
        v=u.VkKeyScanW(C.c_wchar(c)); sh=v>>8&1
        if sh: u.keybd_event(SHIFT,0,0,0)
        u.keybd_event(v&255,0,0,0); u.keybd_event(v&255,0,2,0)
        if sh: u.keybd_event(SHIFT,0,2,0)
        time.sleep(.09)
def says(a,what,*keys,wait=.35):
    """Presses a shortcut and tells whether LiteTray answers."""
    t=time.time()
    while a.notice() and time.time()-t<6: time.sleep(.05)
    a.key(*keys); time.sleep(wait); n=a.notice(); a.say(what,"-> ANSWERS" if n else "-> nothing"); return n
ROW=dict(cycle=166,mute=227,mic=288,up=402,down=463,fix=688,ar=749,en=810,undo=871)
FX,CX,OX=734,880,846
def taking():
    """New keys by pressing them, with what can go wrong."""
    prepare(); theme(0); a=App("taking",conf("en")); a.stay=1
    says(a,"Ctrl+Alt+S before",CTRL,ALT,0x53)
    a.settings(940,960,page=6); S=lambda r,d=0: a.at(FX,ROW[r]+d)
    a.click(*S("cycle")); time.sleep(.5); a.pic("1-waiting")
    u.keybd_event(CTRL,0,0,0); u.keybd_event(ALT,0,0,0); time.sleep(.4); a.pic("2-held")
    old=a.read(); u.keybd_event(0x4A,0,0,0); time.sleep(.05); u.keybd_event(0x4A,0,2,0); u.keybd_event(ALT,0,2,0); u.keybd_event(CTRL,0,2,0); time.sleep(.8); a.say("Ctrl+Alt+J pressed:",[l for l in a.read() if l not in old]); a.pic("3-set")
    says(a,"Ctrl+Alt+J (new)",CTRL,ALT,0x4A); says(a,"Ctrl+Alt+S (old)",CTRL,ALT,0x53)
    u.SetForegroundWindow(a.sw[0])
    a.click(*S("mute")); time.sleep(.4); old=a.read(); a.key(CTRL,ALT,0x4A); time.sleep(.8); a.say("the same for Mute:",[l for l in a.read() if l not in old]); a.pic("4-own-clash")
    a.ctl("Use it here instead",380,ROW["mute"]+35); a.pic("5-moved"); says(a,"Ctrl+Alt+J mutes",CTRL,ALT,0x4A)
    a.ctl("Mute: original",OX,ROW["mute"]); a.ctl("Next setup: original",OX,ROW["cycle"]); a.pic("6-originals"); says(a,"Ctrl+Alt+S again",CTRL,ALT,0x53)
    a.ctl("clear Undo",CX,ROW["undo"]); a.pic("7-cleared"); a.ctl("Undo: original",OX,ROW["undo"])
    for what,keys in [("Ctrl+V",(CTRL,0x56)),("K alone",(0x4B,)),("Shift+K",(SHIFT,0x4B)),("volume key",(0xAF,))]:
        u.SetForegroundWindow(a.sw[0]); a.click(*S("mic")); time.sleep(.4); old=a.read(); a.key(*keys); time.sleep(.5); a.say(what,[l for l in a.read() if l not in old]); a.pic("8-"+what.replace(" ","-").replace("+","-")); a.key(0x1B); time.sleep(.4)
    a.click(*S("mic")); time.sleep(.4); old=a.read(); a.key(CTRL,0x47); time.sleep(.7); a.say("Ctrl+G",[l for l in a.read() if l not in old]); a.click(*S("mic")); time.sleep(.4); old=a.read(); a.key(CTRL,0x53); time.sleep(.7); a.say("Ctrl+S",[l for l in a.read() if l not in old]); a.pic("9-common")
    a.click(*S("mic")); time.sleep(.4); old=a.read(); a.key(0x7C); time.sleep(.7); a.say("F13",[l for l in a.read() if l not in old])
    a.click(*S("mic")); time.sleep(.4); a.key(0x1B); time.sleep(.4); a.pic("10-esc"); says(a,"Ctrl+Alt+S after Esc",CTRL,ALT,0x53)
    # Away while it listens: another window, closing, the end of the process.
    a.click(*S("mic")); time.sleep(.4); a.click(1700,300); time.sleep(.6); says(a,"after a click elsewhere",CTRL,ALT,0x53)
    u.SetForegroundWindow(a.sw[0]); time.sleep(.3); a.click(*S("mic")); time.sleep(.4); u.PostMessageW(a.sw[0],0x10,0,0); time.sleep(1); says(a,"after closing Settings",CTRL,ALT,0x53)
    a.settings(940,960,page=6); a.click(*S("mic")); time.sleep(.4); says(a,"while it listens",CTRL,0x12); k_=a.kids(); a.say("windows process",k_); subprocess.run(["taskkill","/F","/PID",str(k_[0])],capture_output=True); time.sleep(1); says(a,"after its windows were ended",CTRL,ALT,0x53)
    a.stop()
def taken():
    """Another program has them: from the start, and while new ones are pressed."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); m=f"{lang}"; h=holder("3:83","3:66")
        fx,cx,ox=(FX,CX,OX) if lang=="en" else tuple(940-v for v in (FX,CX,OX))
        a=App("taken-"+lang,conf(lang),wait=1); t=time.time()
        while not a.notice() and time.time()-t<8: time.sleep(.1)
        time.sleep(.5); shot(m+"-1-told",(560,760,1360,1080)); a.say("told at start",a.notice()); time.sleep(4)
        a.stay=1; a.settings(940,960,page=6); a.pic(m+"-2-page"); up=99
        a.click(*a.at(fx,ROW["mic"]+up)); time.sleep(.5); old=a.read(); a.key(CTRL,ALT,0x42); time.sleep(.8); a.say("Ctrl+Alt+B, which another program has:",[l for l in a.read() if l not in old]); a.pic(m+"-3-refused"); says(a,"Ctrl+Alt+M still",CTRL,ALT,0x4D); u.SetForegroundWindow(a.sw[0])
        says(a,"Ctrl+Alt+S, the other program's",CTRL,ALT,0x53)
        h.kill(); time.sleep(3); a.pic(m+"-4-freed"); says(a,"Ctrl+Alt+S once it closed",CTRL,ALT,0x53); u.SetForegroundWindow(a.sw[0])
        # And with Settings shut: a change of window in front is enough.
        a.stop(); h=holder("3:77"); print(h.stdout.readline()); a=App("later-"+lang,conf(lang),wait=6); says(a,"Ctrl+Alt+M, taken",CTRL,ALT,0x4D); h.kill(); a.click(1700,300); time.sleep(.5); p=subprocess.Popen(["notepad.exe"]); time.sleep(3); says(a,"Ctrl+Alt+M once free",CTRL,ALT,0x4D); p.kill(); a.stop()
def tops():
    o=[]
    @C.WINFUNCTYPE(C.c_bool,H,W.LPARAM)
    def f(h,_):
        if u.IsWindowVisible(h):
            p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p)); t=C.create_unicode_buffer(200); u.GetWindowTextW(h,t,200); c=C.create_unicode_buffer(200); u.GetClassNameW(h,c,200)
            if t.value: o.append((h,p.value,c.value,t.value))
        return True
    u.EnumWindows(f,0); return o
def elevated(pid):
    k.OpenProcess.restype=W.HANDLE; h=k.OpenProcess(0x1000,0,pid); t=W.HANDLE(); ad=C.windll.advapi32
    if not ad.OpenProcessToken(W.HANDLE(h),8,C.byref(t)): return "?"
    e=W.DWORD(); n=W.DWORD(); ad.GetTokenInformation(t,20,C.byref(e),4,C.byref(n)); return bool(e.value)
def opened(a,what,go,wait=5):
    before=tops(); go(); t=time.time(); new=[]; told=None
    while time.time()-t<wait:
        new=[w for w in tops() if w[0] not in [b[0] for b in before] and w[1]!=a.pid and w[1] not in a.kids()]
        if not told and a.notice(): told=(round(time.time()-t,2),a.notice()); time.sleep(.5); shot(what+"-told",(560,760,1360,1080))
        if new: break
        time.sleep(.02)
    dt=time.time()-t; names={p:(pp,n) for p,pp,n in procs()}
    a.say(what,"told:",told,f"{dt:.2f} s",[(w[2],w[3],names.get(w[1],(0,"?"))[1],"elevated" if elevated(w[1]) is True else elevated(w[1]),"child of",names.get(names.get(w[1],(0,""))[0],(0,"?"))[1]) for w in new]); f=u.GetForegroundWindow(); a.say("  in front:",[w[2:] for w in tops() if w[0]==f]); return new
def add():
    """A program, a website and a folder by hand, then used from the menu."""
    prepare(); theme(0); a=App("add",conf("en")); a.stay=1; a.settings(940,960,x=300,y=10,page=8); at=lambda x,y:a.at(x,y)
    B=dict(program=685,folder=769,website=853); y=644
    a.click(*at(B["program"],y)); time.sleep(.25); a.pic("1-programs-at-once"); time.sleep(6); a.pic("2-programs"); kbd("regi"); time.sleep(1.5); a.pic("3-search"); kbd("xx"); time.sleep(.8); a.pic("3-none")
    for _ in range(2): a.key(8)
    time.sleep(.5); old=a.read(); a.key(13); time.sleep(1.2); a.say("first of the search:",[l for l in a.read() if l not in old]); a.pic("4-added")
    y2=y+134; a.click(*at(B["website"],y2)); time.sleep(.6); a.pic("5-website"); kbd("not a site"); a.key(13); time.sleep(.6); a.pic("6-refused"); a.key(CTRL,0x41); kbd("github.com"); old=a.read(); a.key(13); time.sleep(5); a.say("website:",[l for l in a.read() if l not in old]); a.pic("7-website-added")
    y3=y2+78; a.click(*at(B["folder"],y3)); time.sleep(3); a.say("dialog",[w for w in a.windows()]); shot("8-folder-dialog"); kbd("C:\\Windows"); a.key(13); time.sleep(1.5); shot("8-folder-dialog-2")
    for _ in range(3):
        if [w for w in a.windows() if w[1]=="#32770"]: a.key(13); time.sleep(1.2)
    time.sleep(1); a.say("folder:",a.read()[-16:]); a.pic("9-folder-added")
    a.click(*at(B["program"],y3+78)); time.sleep(2.5); a.say("browse"); a.click(*at(778,y3+78)); time.sleep(3); shot("10-browse"); kbd("C:\\Windows\\System32\\notepad.exe"); a.key(13); time.sleep(2); a.pic("11-four"); a.say(a.read()[-21:])
    json.dump(a.read(),open(out+"/add.json","w")); a.menu("12-menu"); a.stop()
def press():
    """The buttons in the menu, pressed: both ways of opening."""
    e=winreg.CreateKey(winreg.HKEY_LOCAL_MACHINE,r"SOFTWARE\Policies\Microsoft\Edge"); winreg.SetValueEx(e,"HideFirstRunExperience",0,winreg.REG_DWORD,1)
    prepare(); theme(0); more="".join(btn(*b) for b in [("Notepad","program",W_+"System32\\notepad.exe"),("Fonts folder","folder","C:\\Windows\\Fonts"),("Gone game","program","C:\\Games\\gone.exe"),("A site","site","https://example.com")])
    for plain in (0,1):
        if plain: os.environ["LITETRAY_PLAIN"]="1"
        a=App(f"press-{plain}",conf("en")+more); 
        for i,what in enumerate(["notepad","folder","gone","site"]):
            a.post(FLY); w=a.win("LiteTray"); time.sleep(1); r=a.win("LiteTray")[3]
            if i==0: shot(f"{plain}-menu",(r[0]-20,r[1]-20,SW,SH)); a.say("menu",r)
            x=r[0]+(r[2]-r[0])*(2*i+1)/8; y_=r[3]-95
            new=opened(a,what,lambda: a.click(x,y_),12 if what=="site" else 5); time.sleep(3 if what=="site" else .6); shot(f"{plain}-{what}")
            a.say("  menu still there:",[w for w in a.windows() if w[2]=="LiteTray"],"notice:",bool(a.notice()))
            for w in new: u.PostMessageW(w[0],0x10,0,0)
            time.sleep(1.5)
        a.stop()
def arrange():
    """Rename, move, hide, remove and undo; more than fit."""
    prepare(); theme(0); a=App("arrange",conf("en")+own(5)); a.stay=1; a.settings(940,960,x=300,y=10,page=8); time.sleep(3); R=lambda i: 710+78*i
    a.click(*a.at(600,R(0)-9)); time.sleep(.2); a.key(CTRL,0x41); kbd("My notes"); time.sleep(.6); a.say("renamed:",[l for l in a.read() if l.startswith("name")]); a.pic("1-renamed")
    a.drag(*a.at(315,R(0)),a.at(315,R(2))[1]+6); a.pic("2-held"); a.drop(); time.sleep(.6); a.say("moved:",[l for l in a.read() if l.startswith("name")]); a.pic("3-moved")
    a.ctl("hide the second",830,R(1)); a.ctl("remove the first",875,R(0)); a.pic("4-removed"); a.say([l for l in a.read() if l.startswith("name")]); a.menu("5-menu"); a.shut()
    u.SetForegroundWindow(a.sw[0]); u.SetWindowPos(a.sw[0],None,300,10,956,999,4); a.move(*a.at(600,700)); u.mouse_event(0x800,0,0,-1200,0); time.sleep(1); a.pic("6-bottom"); a.stop()
    a=App("full",conf("ar")+own(12)); a.settings(big=True); time.sleep(3); a.pic("7-full-ar"); a.stop()
    a=App("nothing-else",conf("en",more="menu = buttons, -sound, -display, -batteries, -switches\n")+own(8)); a.menu("8-only-buttons"); a.stop()
def board():
    """The other look, and very large and small windows."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); h=holder("3:83") if light else None
        a=App("board-"+lang,conf(lang,more="settings_style = board\n")+own(5)); a.settings(big=True,page=-1); a.pic(lang+"-board"); a.go(6); a.pic(lang+"-board-keys"); u.ShowWindow(a.sw[0],9); time.sleep(.5); u.SetWindowPos(a.sw[0],None,300,20,796,559,4); time.sleep(1.2); a.go(-1); a.pic(lang+"-board-small"); a.stop()
        a=App("side-"+lang,conf(lang)+own(5)); a.settings(big=True,page=6); a.pic(lang+"-1920-keys"); a.go(8,0); time.sleep(2); a.pic(lang+"-1920-menu"); u.ShowWindow(a.sw[0],9); take=huge(a,lang)
        for n,p,t in [("keys",6,None),("menu",8,0),("sound",1,None)]: a.go(p,t); take(f"2560-{lang}-{n}")
        a.stop()
        if h: h.kill()
def idle():
    """Left alone: processor time and memory of both."""
    prepare()
    for turn in range(2):
        for exe,more in [("main",""),("new",""),("new",own(12))]:
            a=App(f"idle-{exe}-{turn}",conf("ar")+more,exe,wait=60)
            r=subprocess.run([os.path.abspath(f"bin/footprint-{exe}.exe"),str(a.pid),"60"],capture_output=True,text=True).stdout; a.say("12 buttons" if more else "as it comes",r.splitlines()[:2]); a.stop()
def left(a): return [n for p,pp,n in procs() if p==a.pid or p in a.seen]
def ended(a,what,go):
    a.seen=a.kids(); go(); t=time.time()
    while left(a) and time.time()-t<8: time.sleep(.05)
    a.say(what,"-> both processes gone after %.1f s"%(time.time()-t) if not left(a) else "-> STILL THERE "+str(left(a)),"exit code",a.p.poll()); time.sleep(.5)
def quit():
    """The menu's last line."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); start=(lambda r,d: r[0]+d) if lang=="en" else (lambda r,d: r[2]-d)
        a=App("quit-"+lang,conf(lang)); a.menu(lang+"-1-menu"); r=a.win("LiteTray")[3]; a.move(start(r,80),r[3]-30); time.sleep(.5); shot(lang+"-2-over",(r[0]-20,r[1]-20,min(SW,r[2]+20),SH)); ended(a,"pressed",lambda: a.click(start(r,80),r[3]-30)); shot(lang+"-3-gone",(SW-700,SH-300,SW,SH)); a.stop()
        a=App("busy-"+lang,conf(lang)+own(3)); a.cmd("r","do=click"); a.menu(lang+"-4-busy"); r=a.win("LiteTray")[3]; a.seen=a.kids(); a.click(start(r,80),r[3]-30); time.sleep(.8); shot(lang+"-5-asks",(r[0]-20,r[1]-20,min(SW,r[2]+20),SH)); a.say("asked, still there:",len(left(a))); a.click(start(r,80),r[3]-30); time.sleep(.6); a.say("same place again, still there:",len(left(a)))
        a.key(0x1B); time.sleep(.5); shot(lang+"-6-esc",(r[0]-20,r[1]-20,min(SW,r[2]+20),SH)); a.say("menu open after Esc:",bool([w for w in a.windows() if w[2]=="LiteTray"])); a.click(start(r,80),r[3]-30); time.sleep(.6); ended(a,"asked, then yes",lambda: a.click(start(r,380-40+10),r[3]-30)); a.stop()
        a=App("keys-"+lang,conf(lang)); a.menu(lang+"-7"); u.keybd_event(SHIFT,0,0,0); a.key(9); u.keybd_event(SHIFT,0,2,0); time.sleep(.5); r=a.win("LiteTray")[3]; shot(lang+"-7-keyboard",(r[0]-20,r[1]-20,min(SW,r[2]+20),SH)); ended(a,"by keyboard",lambda: a.key(13)); a.stop()
        a=App("hide-"+lang,conf(lang)+own(5)); a.settings(940,960,page=8); a.pic(lang+"-8-page"); a.ctl("hide it",870 if lang=="en" else 70,469); a.pic(lang+"-9-hidden"); a.menu(lang+"-9-menu"); a.stop()
def show():
    """For the report: the menu with a few and with many, icons fetched."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light)
        for n in (0,3,5,12):
            a=App(f"show-{lang}-{n}",conf(lang)+own(n).replace("gone.exe","gone.exe").replace("C:\\Games\\gone.exe","C:\\Windows\\System32\\mspaint.exe" if False else "C:\\Windows\\System32\\cmd.exe").replace("Gone game","Command Prompt")); a.settings(940,960,page=8); time.sleep(5 if n else 1); a.pic(f"{lang}-{n}-page"); u.PostMessageW(a.sw[0],0x10,0,0); time.sleep(.5); a.menu(f"{lang}-{n}-menu"); a.stop()
def empty():
    """Nothing but the closing line, and a menu taller than its screen."""
    prepare(); theme(0); H_="menu = -sound, -display, -batteries, -switches, -buttons\n"
    a=App("empty",conf("ar",more=H_)); a.menu("empty"); a.stop()
    a=App("one",conf("en",more=H_.replace("-display","display"))); a.menu("one"); a.stop()
    a=App("none",conf("en",more=H_+"menu_parts = setups, outputs, apps, awake, apollo, -close\n")); a.menu("none"); a.stop()
    mode(1024,768); ground(); a=App("low",conf("en")+own(12)); a.menu("low"); r=a.win("LiteTray")[3]; a.move((r[0]+r[2])//2,r[3]-120); u.mouse_event(0x800,0,0,-1200,0); time.sleep(1); shot("low-scrolled",(r[0]-20,0,SW,SH)); a.stop()
def rows():
    """The own buttons' rows, both languages; narrow, wide, one held, adding."""
    prepare()
    for light,lang in [(0,"ar"),(1,"en")]:
        theme(light); a=App("rows-"+lang,conf(lang)+own(5)); a.settings(940,960,page=8); time.sleep(4); a.pic(lang+"-1"); a.stay=1
        a.move(*a.at(470,700)); u.mouse_event(0x800,0,0,C.c_uint(-1200 & 0xffffffff),0); time.sleep(1); a.pic(lang+"-2-bottom"); a.stay=0
        u.ShowWindow(a.sw[0],3); time.sleep(1.5); a.pic(lang+"-3-wide"); u.ShowWindow(a.sw[0],9); u.SetWindowPos(a.sw[0],None,400,100,780,520,4); time.sleep(1.2); a.stay=1; a.move(*a.at(470 if lang=="en" else 300,350)); u.mouse_event(0x800,0,0,C.c_uint(-720 & 0xffffffff),0); time.sleep(1); a.pic(lang+"-4-small"); a.stop()
FIVE=[("Notepad","program",W_+"System32\\notepad.exe"),("Downloads","folder","C:\\Users"),("Calculator","program",W_+"System32\\calc.exe"),("Task Manager","program",W_+"System32\\Taskmgr.exe"),("Wikipedia","site","https://wikipedia.org")]
def readme():
    """The pictures of the README, and both themes in both languages side by side."""
    prepare(); five="".join(btn(*b) for b in FIVE); theme(0)
    for lang in ("en","ar"):
        a=App("r-"+lang,conf(lang,more="apollo = true\n")+five); a.menu("warm"); a.shut(); time.sleep(4); a.menu("panel-"+lang); a.shut(); a.settings(980,760,x=300,y=120,page=1); a.pic("settings-"+lang); a.stop()
    a=App("rb",conf("en",more="settings_style = board\n")); a.settings(big=True,page=-1); shot("large",(0,0,1920,1032)); a.stop()
    for light in (0,1):
        theme(light); ground("bright" if light else "dusk")
        for lang in ("en","ar"):
            m=f"{lang}-{'light' if light else 'dark'}"; a=App("f-"+m,conf(lang)+five); a.menu("warm"); a.shut(); time.sleep(4); a.menu(m+"-menu"); a.shut(); a.settings(980,760,x=300,y=120,page=6); a.pic(m+"-shortcuts"); a.go(8,0); time.sleep(2); a.pic(m+"-customise"); a.stop()
            a=App("g-"+m,conf(lang,more="settings_style = board\n")+five); a.settings(980,760,x=300,y=120,page=-1); a.pic(m+"-board"); a.stop()
globals()[sys.argv[1]]()
