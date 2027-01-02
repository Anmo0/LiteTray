"""Starts programs as a normal (not elevated, medium) process from this elevated one, and watches for keys pressed by programs."""
import ctypes as C, ctypes.wintypes as W, subprocess, threading, _winapi
a=C.WinDLL("advapi32",use_last_error=True); k=C.WinDLL("kernel32",use_last_error=True); u=C.WinDLL("user32",use_last_error=True)
k.GetCurrentProcess.restype=W.HANDLE; k.OpenProcess.restype=W.HANDLE; k.OpenProcess.argtypes=[W.DWORD,W.BOOL,W.DWORD]; k.CloseHandle.argtypes=[W.HANDLE]
a.OpenProcessToken.argtypes=[W.HANDLE,W.DWORD,C.POINTER(W.HANDLE)]; a.GetTokenInformation.argtypes=[W.HANDLE,C.c_int,C.c_void_p,W.DWORD,C.POINTER(W.DWORD)]
a.CreateRestrictedToken.argtypes=[W.HANDLE,W.DWORD,W.DWORD,C.c_void_p,W.DWORD,C.c_void_p,W.DWORD,C.c_void_p,C.POINTER(W.HANDLE)]
a.SetTokenInformation.argtypes=[W.HANDLE,C.c_int,C.c_void_p,W.DWORD]; a.ConvertStringSidToSidW.argtypes=[W.LPCWSTR,C.POINTER(C.c_void_p)]; a.GetLengthSid.argtypes=[C.c_void_p]
a.GetSidSubAuthorityCount.restype=C.POINTER(C.c_ubyte); a.GetSidSubAuthorityCount.argtypes=[C.c_void_p]; a.GetSidSubAuthority.restype=C.POINTER(W.DWORD); a.GetSidSubAuthority.argtypes=[C.c_void_p,W.DWORD]
class SI(C.Structure): _fields_=[("cb",W.DWORD),("r",W.LPWSTR),("desk",W.LPWSTR),("t",W.LPWSTR),("x",W.DWORD),("y",W.DWORD),("xs",W.DWORD),("ys",W.DWORD),("xc",W.DWORD),("yc",W.DWORD),("fa",W.DWORD),("fl",W.DWORD),("sw",W.WORD),("cb2",W.WORD),("r2",C.c_void_p),("i",W.HANDLE),("o",W.HANDLE),("e",W.HANDLE)]
class PI(C.Structure): _fields_=[("p",W.HANDLE),("t",W.HANDLE),("pid",W.DWORD),("tid",W.DWORD)]
class SA(C.Structure): _fields_=[("sid",C.c_void_p),("attr",W.DWORD)]
a.CreateProcessAsUserW.argtypes=[W.HANDLE,W.LPCWSTR,W.LPWSTR,C.c_void_p,C.c_void_p,W.BOOL,W.DWORD,C.c_void_p,W.LPCWSTR,C.POINTER(SI),C.POINTER(PI)]
def token():
    t=W.HANDLE(); a.OpenProcessToken(k.GetCurrentProcess(),0xF01FF,C.byref(t)) or err("open"); n=W.HANDLE()
    a.CreateRestrictedToken(t,4,0,None,0,None,0,None,C.byref(n)) or err("restrict")   # LUA_TOKEN: as UAC makes for a usual start
    s=C.c_void_p(); a.ConvertStringSidToSidW("S-1-16-8192",C.byref(s)); l=SA(s,0x20)
    a.SetTokenInformation(n,25,C.byref(l),C.sizeof(l)+a.GetLengthSid(s)) or err("medium"); return n
def err(w): raise OSError(w,C.get_last_error())
def what(pid):
    """(elevated, integrity) of a process."""
    p=k.OpenProcess(0x1000,False,pid); t=W.HANDLE(); ok=a.OpenProcessToken(p,8,C.byref(t)); k.CloseHandle(p)
    if not ok: return "?"
    e=W.DWORD(); n=W.DWORD(); a.GetTokenInformation(t,20,C.byref(e),4,C.byref(n)); b=C.create_string_buffer(200); a.GetTokenInformation(t,25,b,200,C.byref(n)); s=SA.from_buffer(b).sid
    return bool(e.value),{0x2000:"medium",0x3000:"high",0x4000:"system"}.get(a.GetSidSubAuthority(s,a.GetSidSubAuthorityCount(s)[0]-1)[0],"?")
TOKEN=token(); real=_winapi.CreateProcess; LOW=False
def create(exe,args,_p,_t,inherit,flags,env,cwd,si):
    if not LOW: return real(exe,args,_p,_t,inherit,flags,env,cwd,si)
    s=SI(); s.cb=C.sizeof(s); s.desk="winsta0\\default"; h=getattr(si,"dwFlags",0)&0x100
    if h: s.fl=0x100; s.i,s.o,s.e=[int(x) if x is not None else None for x in (si.hStdInput,si.hStdOutput,si.hStdError)]
    block=C.create_unicode_buffer("".join(f"{x}={y}\0" for x,y in sorted(env.items()))+"\0") if env else None
    p=PI(); cmd=C.create_unicode_buffer(args)
    a.CreateProcessAsUserW(TOKEN,exe,cmd,None,None,bool(h or inherit),(flags&~0x80000)|0x400,block,cwd,C.byref(s),C.byref(p)) or err("start "+args)
    return p.p,p.t,p.pid,p.tid
_winapi.CreateProcess=create
def popen(*v,**o):
    global LOW
    LOW=True
    try: return subprocess.Popen(*v,**o)
    finally: LOW=False
# Keys pressed by programs: every injected key without our own mark. Flag 2 is Windows' own word for "from a lower process".
MARK=0x4C41; seen=[]
class KB(C.Structure): _fields_=[("vk",W.DWORD),("sc",W.DWORD),("fl",W.DWORD),("t",W.DWORD),("x",C.c_size_t)]
HP=C.WINFUNCTYPE(C.c_ssize_t,C.c_int,W.WPARAM,C.POINTER(KB))
u.SetWindowsHookExW.restype=W.HANDLE; u.SetWindowsHookExW.argtypes=[C.c_int,HP,W.HINSTANCE,W.DWORD]; u.CallNextHookEx.restype=C.c_ssize_t; u.CallNextHookEx.argtypes=[W.HANDLE,C.c_int,W.WPARAM,C.POINTER(KB)]
@HP
def hook(n,w,l):
    if n==0 and l[0].fl&0x10 and l[0].x!=MARK: seen.append((l[0].vk,l[0].fl))
    return u.CallNextHookEx(None,n,w,l)
def watch():
    print("key watch",bool(u.SetWindowsHookExW(13,hook,None,0)),flush=True); m=W.MSG()
    while u.GetMessageW(C.byref(m),None,0,0)>0: pass
threading.Thread(target=watch,daemon=True).start()
