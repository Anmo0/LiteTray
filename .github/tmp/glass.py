"""The glass option in main (one process) beside the joined one (two): the same pictures, live changes, a restart."""
import os, sys, time, subprocess, winreg, ctypes as C, ctypes.wintypes as W
sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
import ui; from ui import App, OWNER, FLY, STRIP, u, ini, log
from PIL import Image, ImageGrab, ImageDraw, ImageChops
out="out"; os.makedirs(out,exist_ok=True); here=os.path.dirname(os.path.abspath(__file__))
class DM(C.Structure): _fields_=[("n",W.WCHAR*32),("sv",W.WORD),("dv",W.WORD),("sz",W.WORD),("dx",W.WORD),("f",W.DWORD),("x",W.LONG),("y",W.LONG),("o",W.DWORD),("fo",W.DWORD),("c",C.c_short*5),("fn",W.WCHAR*32),("lp",W.WORD),("bpp",W.DWORD),("w",W.DWORD),("h",W.DWORD),("rest",W.DWORD*10)]
def mode(w,h):
    m=DM(); m.sz=C.sizeof(DM); i=0
    while u.EnumDisplaySettingsW(None,i,C.byref(m)):
        if (m.w,m.h)==(w,h): return u.ChangeDisplaySettingsW(C.byref(m),0)
        i+=1
    return -99
def tellall():
    r=C.c_void_p(); u.SendMessageTimeoutW(W.HWND(0xffff),0x1A,0,C.c_wchar_p("ImmersiveColorSet"),2,2000,C.byref(r)); time.sleep(1.3)
def person(**kv):
    k=winreg.CreateKey(winreg.HKEY_CURRENT_USER,r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
    for n,v in kv.items(): winreg.SetValueEx(k,n,0,winreg.REG_DWORD,v)
    tellall()
def theme(light): person(AppsUseLightTheme=light,SystemUsesLightTheme=light)
def prepare():
    k=winreg.CreateKey(winreg.HKEY_LOCAL_MACHINE,r"SOFTWARE\Microsoft\Windows\DWM"); winreg.SetValueEx(k,"ForceEffectMode",0,winreg.REG_DWORD,2)
    subprocess.run(["taskkill","/F","/IM","dwm.exe"],capture_output=True); time.sleep(6)
    print("mode",mode(1920,1080)); time.sleep(2); person(EnableTransparency=1)
    im=Image.new("RGB",(1920,1080),"#F7F8FA"); d=ImageDraw.Draw(im); cols=["#FF7A00","#1E66FF","#E0244F","#18A34A","#7A3CFF","#101218","#FFE3A0"]; n=0
    for y in range(0,1080,180):
        for x in range(0,1920,240): d.rectangle((x+15,y+15,x+225,y+165),fill=cols[n%7]); n+=1
        n+=2
    im.save(here+"/ground.png")
    return subprocess.Popen([sys.executable,"-c","import tkinter as t,ctypes;ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4));r=t.Tk();r.overrideredirect(1);r.geometry('1920x1000+0+0');i=t.PhotoImage(file=%r);t.Label(r,image=i,bd=0).pack();r.mainloop()"%(here+"/ground.png")])
def shot(name,box=None,show=True):
    im=ImageGrab.grab(include_layered_windows=True,all_screens=True).convert("RGB"); im=im.crop(box) if box else im; im.save(f"{out}/{name}.png")
    if show:
        import io,base64
        b=io.BytesIO(); im.save(b,"WEBP",quality=82); t=base64.b64encode(b.getvalue()).decode()
        for i in range(0,len(t),4000): print(f"@IMG {name} {t[i:i+4000]}")
    return im
def alike(a,what,w):
    """The same window of both versions, pixel by pixel."""
    if not w: return a.say(f"{what}: NOT there")
    b=(min(x[3][0] for x in w),min(x[3][1] for x in w),max(x[3][2] for x in w),max(x[3][3] for x in w)); im=shot(f"{a.name}-{what}",b,what.split("-")[-1] in SHOW)
    if a.name!="main" and a.name[:4] in ("main","join"):
        try: o=Image.open(f"{out}/{'main'}-{what}.png")
        except OSError: return a.say(f"{what}: no picture of main")
        if o.size!=im.size: return a.say(f"{what}: SIZE differs {o.size} {im.size}")
        d=ImageChops.difference(o,im).convert("L"); h=d.histogram(); n=im.size[0]*im.size[1]
        a.say(f"{what}: {'SAME' if d.getextrema()[1]<=3 else 'DIFFERS'}; most {d.getextrema()[1]}, more than 3 apart: {100*sum(h[4:])/n:.2f}%, box {d.point(lambda v:255 if v>3 else 0).getbbox()} of {im.size}")
def quiet():
    """The runner's own console comes to the front now and then: down with it, or it is part of the glass."""
    F=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM)
    def f(h,_):
        c=C.create_unicode_buffer(80); u.GetClassNameW(h,c,80)
        if c.value in ("CASCADIA_HOSTING_WINDOW_CLASS","ConsoleWindowClass") and u.IsWindowVisible(h) and not u.IsIconic(h): u.ShowWindow(h,7)
        return True
    u.EnumWindows(F(f),0); time.sleep(.4)
SHOW=("menu","card","notice","settings","d")
def notices(a): return [x for x in a.windows() if x[1] in ("LiteTrayNotice","LiteTrayGlass")]
def open_settings(a):
    # The menu's Settings button does the same; the message is what the tray menu's entry sends.
    st=a.strips(); r=W.RECT(); u.GetWindowRect(st,C.byref(r)); a.click(r.right-30,(r.top+r.bottom)//2,right=True); time.sleep(.3); a.move(600,300); a.post(0x8001,0,0x7B); time.sleep(1); a.key(0x28); a.key(0x0D); time.sleep(.5)
    w=[x for x in a.until("settings",True) if x[1]!="#32768"]; time.sleep(1); u.SetWindowPos.argtypes=[W.HWND,W.HWND,C.c_int,C.c_int,C.c_int,C.c_int,W.UINT]
    if w: u.SetWindowPos(w[0][0],None,372,8,890,980,4)
    time.sleep(1.5); return w and w[0][0]
def conf(clear,colour): return OWNER+f"glass = {clear}\nglass_colour = {colour}\nmonitor_step = 10\n"
def pictures(exe,name):
    for light in (0,1):
        theme(light)
        for clear,colour in [(50,"auto"),(0,"auto"),(100,"auto"),(50,"#3D7BFF"),(100,"#C040FF")]:
            tag=f"{'light' if light else 'dark'}-{clear:03}{'' if colour=='auto' else colour[1:]}"; a=App(exe,name,conf(clear,colour),out,True); time.sleep(6); quiet(); a.move(1900,500)
            a.post(FLY); w=a.until("menu open",True); time.sleep(2.2); alike(a,tag+"-menu",a.windows()); a.post(FLY); a.until("shut",False); time.sleep(.6)
            a.post(STRIP,a.strips() or 0,0); a.until("card open",True); time.sleep(1.5); alike(a,tag+"-card",a.windows()); a.post(STRIP,a.strips() or 0,0); a.until("shut",False); time.sleep(.6)
            a.key(0x11,0x12,0x26); time.sleep(.9); alike(a,tag+"-notice",notices(a)); a.until("shut",False); time.sleep(.3)
            open_settings(a); alike(a,tag+"-settings",a.windows()); log(a,6) if light+clear==0 else None; a.stop()
def everything(a,what):
    F=C.WINFUNCTYPE(W.BOOL,W.HWND,W.LPARAM); d=C.windll.dwmapi; names={p:n for p,pp,n in ui.procs()}
    def f(h,_):
        r=W.RECT(); u.GetWindowRect(h,C.byref(r)); c=C.create_unicode_buffer(80); u.GetClassNameW(h,c,80); t=C.create_unicode_buffer(80); u.GetWindowTextW(h,t,80); p=W.DWORD(); u.GetWindowThreadProcessId(h,C.byref(p)); k=C.c_int(); d.DwmGetWindowAttribute(W.HWND(h),14,C.byref(k),4)
        if u.IsWindowVisible(h) and r.right-r.left>30 and r.bottom-r.top>30: a.say(f"  {what} {names.get(p.value)} {p.value} {c.value!r} {t.value!r} {(r.left,r.top,r.right,r.bottom)} cloaked {k.value} ex {u.GetWindowLongW(h,-20)&0xffffffff:x}")
        return True
    u.EnumWindows(F(f),0)
def who(exe,name):
    theme(0); a=App(exe,name,conf(50,"auto"),out,True); time.sleep(6); quiet(); everything(a,"before"); open_settings(a); everything(a,"settings"); shot(name+"-who1-d"); general(a); everything(a,"general"); shot(name+"-who2-d"); a.stop()
def told(a): a.say("settings.ini: "+" ".join(l.strip() for l in open(a.ini,encoding="utf-8") if l.startswith("glass")))
def notice(a,what): a.key(0x11,0x12,0x26); time.sleep(.9); alike(a,what+"-notice",notices(a))
def menu(a,what):
    a.post(FLY); t=time.perf_counter()
    while not [x for x in a.windows() if x[3][2]-x[3][0]<900 and x[1] not in ("LiteTrayNotice","LiteTrayGlass")] and time.perf_counter()-t<8: time.sleep(.004)
    a.say(f"{what} open: {1000*(time.perf_counter()-t):.0f} ms"); time.sleep(2); alike(a,what+"-menu",[x for x in a.windows() if x[3][2]-x[3][0]<800]); a.post(FLY); time.sleep(1.2)
def card(a,what):
    a.post(STRIP,a.strips() or 0,0); time.sleep(2); alike(a,what+"-card",[x for x in a.windows() if x[3][2]-x[3][0]<800]); a.post(STRIP,a.strips() or 0,0); time.sleep(1.2)
def sett(a,what): alike(a,what+"-settings",[x for x in a.windows() if x[3][2]-x[3][0]>800])
def live(exe,name):
    theme(0); a=App(exe,name,conf(50,"auto"),out,True); time.sleep(6); quiet(); open_settings(a); general(a); sett(a,"1start"); everything(a,"1start")
    a.click(634,815); time.sleep(1.2); sett(a,"2purple"); told(a); notice(a,"2purple"); time.sleep(3); menu(a,"2purple"); card(a,"2purple")
    # The thumb held down, a notice on screen meanwhile.
    x=lambda c: 943-512*c/100
    a.key(0x11,0x12,0x26); time.sleep(.5); a.move(x(50),920); time.sleep(.2); u.mouse_event(2,0,0,0,0)
    for c in range(50,101,5): a.move(x(c),920); time.sleep(.06)
    time.sleep(.5); alike(a,"3held-notice",notices(a)); sett(a,"3held"); told(a)
    for c in range(100,79,-5): a.move(x(c),920); time.sleep(.06)
    u.mouse_event(4,0,0,0,0)
    for n,t in (("a",.1),("b",.4),("c",.5),("d",1.5)): time.sleep(t); sett(a,"4let-"+n)
    told(a); time.sleep(3); notice(a,"4let"); time.sleep(3); menu(a,"4let"); card(a,"4let")
    # Windows' own settings changed while the window is open.
    person(EnableTransparency=0); time.sleep(1); sett(a,"5flat"); notice(a,"5flat"); time.sleep(3); menu(a,"5flat")
    person(EnableTransparency=1); time.sleep(1); sett(a,"6glass"); notice(a,"6glass"); time.sleep(3)
    theme(1); time.sleep(1); sett(a,"7light"); notice(a,"7light"); time.sleep(3); menu(a,"7light"); card(a,"7light")
    theme(0); time.sleep(1); sett(a,"8dark"); told(a); kept=open(a.ini,encoding="utf-8").read(); log(a,8); a.stop()
    a=App(exe,name,kept,out,True); time.sleep(6); quiet(); told(a); notice(a,"9again"); time.sleep(3); menu(a,"9again"); card(a,"9again"); open_settings(a); general(a); sett(a,"9again"); told(a); a.stop()
def cold(exe,name):
    theme(0)
    for clear,colour in [(50,"auto"),(100,"auto"),(100,"#C040FF")]*3:
        a=App(exe,f"{name}-{clear}{colour[1:]}",conf(clear,colour),out); time.sleep(8); quiet()
        for k in range(3): a.post(FLY); a.until(f"menu {k+1}",True); time.sleep(1.5); a.post(FLY); a.until("shut",False); time.sleep(.7)
        a.stop()
def general(a): a.click(1142,926); time.sleep(1.5)
if __name__=="__main__":
    back=prepare(); time.sleep(3); what=sys.argv[1]
    l=[("bin/main.exe","main"),("bin/new.exe","joined")]
    for exe,name in (l[::-1]+l if what=="who" else [l[0],l[1],("bin/main.exe","main-again"),("bin/new.exe","joined-again")] if what=="live" else l): globals()[what](exe,name)
    back.kill()
