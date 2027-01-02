"""Runs low: what a normal program can see of the keys at the moment the clipboard changes."""
import ctypes as C, ctypes.wintypes as W, sys, time
u=C.WinDLL("user32"); u.GetAsyncKeyState.restype=C.c_short; u.GetKeyState.restype=C.c_short; u.GetClipboardSequenceNumber.restype=W.DWORD; u.CreateWindowExW.restype=W.HWND
f=open(sys.argv[1],"w"); q=u.GetClipboardSequenceNumber(); t=time.time(); last=None
while time.time()-t<14:
    n=u.GetClipboardSequenceNumber(); s=tuple(int(bool(u.GetAsyncKeyState(k)&0x8000)) for k in (0x11,0x58,0x43))
    if n!=q or s!=last: f.write(f"{time.time()-t:.3f} clip {n-q} ctrl,x,c {s}\n"); f.flush(); q=n; last=s
    time.sleep(.002)
