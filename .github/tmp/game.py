"""A stand-in game: a borderless window over the whole monitor with one chat line. It looks at the keyboard the way games do:
msg = window messages, raw = raw input with the ordinary messages switched off, poll = the keys' state once a frame (60 a second)."""
import ctypes as C, ctypes.wintypes as W, sys, json, time, threading
import os; sys.path.insert(0,os.path.dirname(os.path.abspath(__file__)))
from chat import Chat
mode,*flags=sys.argv[1].split("-"); sp=sys.argv[2]; FPS=30 if "30" in flags else 60; X=Chat("nohome" not in flags,"noall" not in flags)
NAMES={0x41:"a",0x43:"c",0x56:"v",0x4B:"k",0x58:"x",0x25:"left",0x27:"right",0x24:"home"}
u=C.WinDLL("user32",use_last_error=True); k=C.WinDLL("kernel32"); C.WinDLL("winmm").timeBeginPeriod(1); u.GetAsyncKeyState.restype=C.c_short; g=C.WinDLL("gdi32"); u.SetProcessDpiAwarenessContext(C.c_void_p(-4))
LR=C.c_ssize_t; PROC=C.WINFUNCTYPE(LR,W.HWND,W.UINT,W.WPARAM,W.LPARAM)
u.DefWindowProcW.argtypes=[W.HWND,W.UINT,W.WPARAM,W.LPARAM]; u.DefWindowProcW.restype=LR
u.CreateWindowExW.restype=W.HWND; u.CreateWindowExW.argtypes=[W.DWORD,W.LPCWSTR,W.LPCWSTR,W.DWORD,C.c_int,C.c_int,C.c_int,C.c_int,W.HWND,W.HMENU,W.HINSTANCE,C.c_void_p]
k.GetModuleHandleW.restype=W.HMODULE; k.GlobalAlloc.restype=C.c_void_p; k.GlobalLock.restype=C.c_void_p; k.GlobalLock.argtypes=[C.c_void_p]; k.GlobalUnlock.argtypes=[C.c_void_p]
u.GetClipboardData.restype=C.c_void_p; u.SetClipboardData.argtypes=[W.UINT,C.c_void_p]; u.OpenClipboard.argtypes=[W.HWND]; u.GetRawInputData.argtypes=[C.c_void_p,W.UINT,C.c_void_p,C.POINTER(W.UINT),W.UINT]
S=dict(ctrl=False,shift=False)
def opened():
    for _ in range(20):
        if u.OpenClipboard(None if 'noowner' in flags else H): return True
        time.sleep(.01)
def copy(t):
    if not opened(): return
    t=(t+"\0").encode("utf-16-le"); u.EmptyClipboard(); h=k.GlobalAlloc(2,len(t)); C.memmove(k.GlobalLock(h),t,len(t)); k.GlobalUnlock(h); u.SetClipboardData(13,h); u.CloseClipboard()
def paste():
    if not opened(): return ""
    h=u.GetClipboardData(13); t=C.wstring_at(k.GlobalLock(h)) if h else ""
    if h: k.GlobalUnlock(h)
    u.CloseClipboard(); return t
def key(vk,down):
    vk={0xA2:0x11,0xA3:0x11,0xA0:0x10,0xA1:0x10}.get(vk,vk)
    if vk==0x11: S["ctrl"]=down
    elif vk==0x10: S["shift"]=down
    elif down and vk in NAMES:
        c,h=(u.GetAsyncKeyState(0x11)<0,u.GetAsyncKeyState(0x10)<0) if "async" in flags else (FR["ctrl"],FR["shift"]) if "frame" in flags else (S["ctrl"],S["shift"])
        X.key(NAMES[vk],c,h,copy,paste)
    u.InvalidateRect(H,None,True)
LANG=[0]
FR=dict(ctrl=False,shift=False)
class RH(C.Structure): _fields_=[("t",W.DWORD),("s",W.DWORD),("d",W.HANDLE),("w",W.WPARAM)]
class RK(C.Structure): _fields_=[("h",RH),("mk",W.USHORT),("fl",W.USHORT),("r",W.USHORT),("vk",W.USHORT),("msg",W.UINT),("x",W.ULONG)]
class RD(C.Structure): _fields_=[("p",W.USHORT),("u",W.USHORT),("f",W.DWORD),("h",W.HWND)]
class PS(C.Structure): _fields_=[("dc",W.HDC),("e",W.BOOL),("r",W.RECT),("a",W.BOOL),("b",W.BOOL),("c",C.c_byte*32)]
@PROC
def wp(h,m,w,l):
    if mode=="msg" and m in (0x100,0x101,0x104,0x105): key(w,m in (0x100,0x104)); return 0
    if m==0xFF and mode=="raw":
        r=RK(); n=W.UINT(C.sizeof(r)); u.GetRawInputData(C.c_void_p(l),0x10000003,C.byref(r),C.byref(n),C.sizeof(RH))
        if r.h.t==1: key(r.vk,not r.fl&1)
    if m==0xF:
        p=PS(); d=u.BeginPaint(h,C.byref(p)); g.SetTextColor(d,0xFFFFFF); g.SetBkMode(d,1); g.SelectObject(d,F)
        for i,t in enumerate([f"Stand-in game ({mode})","Chat: "+X.text[:60]]): g.TextOutW(d,80,300+i*70,t,len(t))
        u.EndPaint(h,C.byref(p)); return 0
    if m==0x50: LANG[0]+=1
    if m==2: u.PostQuitMessage(0)
    return u.DefWindowProcW(h,m,w,l)
class WC(C.Structure): _fields_=[("s",W.UINT),("p",PROC),("a",C.c_int),("b",C.c_int),("i",W.HINSTANCE),("ic",W.HICON),("cu",W.HANDLE),("br",W.HBRUSH),("m",W.LPCWSTR),("n",W.LPCWSTR)]
g.CreateSolidBrush.restype=W.HBRUSH; g.CreateFontW.restype=W.HANDLE; F=g.CreateFontW(44,0,0,0,500,0,0,0,1,0,0,5,0,"Segoe UI"); g.SelectObject.argtypes=[W.HDC,W.HANDLE]; u.BeginPaint.restype=W.HDC; u.BeginPaint.argtypes=[W.HWND,C.c_void_p]; u.EndPaint.argtypes=[W.HWND,C.c_void_p]
g.TextOutW.argtypes=[W.HDC,C.c_int,C.c_int,W.LPCWSTR,C.c_int]; g.SetTextColor.argtypes=[W.HDC,W.DWORD]; g.SetBkMode.argtypes=[W.HDC,C.c_int]; u.InvalidateRect.argtypes=[W.HWND,C.c_void_p,W.BOOL]
c=WC(p=wp,i=k.GetModuleHandleW(None),n="StandInGame",br=g.CreateSolidBrush(0x402010)); u.RegisterClassW(C.byref(c))
H=u.CreateWindowExW(0,"StandInGame","Stand-in game",*((0x90CF0000,200,80,760,420) if "win" in flags else (0x90000000,0,0,u.GetSystemMetrics(0),u.GetSystemMetrics(1))),None,None,c.i,None)
if mode=="raw":
    r=RD(1,6,0x30,H); print("raw input",u.RegisterRawInputDevices(C.byref(r),1,C.sizeof(r)),flush=True)
def rep():
    import os,time
    for _ in range(100):
        try: return os.replace(sp+'.t',sp)
        except OSError: time.sleep(.005)
def orders():
    for line in sys.stdin:
        o=json.loads(line)
        if "text" in o: X.put(o["text"],o["a"],o["c"]); u.InvalidateRect(H,None,True)
        if "type" in o: X.insert(o["type"])
        open(sp+".t","w",encoding="utf-8").write(json.dumps(dict(X.state(),lang=LANG[0],seen=X.seen,hwnd=H,n=o["n"])))
        rep()
threading.Thread(target=orders,daemon=True).start()
m=W.MSG(); was={}
while True:
    t=time.perf_counter()
    FR.update(ctrl=u.GetAsyncKeyState(0x11)<0,shift=u.GetAsyncKeyState(0x10)<0)
    while u.PeekMessageW(C.byref(m),None,0,0,1):
        if m.message==0x12: sys.exit()
        u.DispatchMessageW(C.byref(m))
    if mode=="poll":
        for v in [0x11,0x10,0x41,0x43,0x56,0x4B,0x58,0x25,0x27,0x24]:
            d=bool(u.GetAsyncKeyState(v)&0x8000)
            if d!=was.get(v,False): was[v]=d; key(v,d)
    time.sleep(max(0,1/FPS-(time.perf_counter()-t)))
