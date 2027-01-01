"""The probe's panes over a few grounds."""
import sys; sys.argv=["lab","_"]
exec(open(__file__.replace("probe.py","lab.py"),encoding="utf-8").read().replace("globals()[sys.argv[1]]()",""))
def wall(n):
    global back
    if back: back.kill()
    f=[here+"/walls/"+x for x in os.listdir(here+"/walls") if x.startswith(n+".")][0]
    Image.open(f).convert("RGB").resize((SW,SH)).save(here+"/ground.png")
    back=subprocess.Popen([sys.executable,"-c","import tkinter as t,ctypes;ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4));r=t.Tk();r.overrideredirect(1);r.geometry('%dx%d+0+0');i=t.PhotoImage(file=%r);t.Label(r,image=i,bd=0).pack();r.mainloop()"%(SW,SH,here+"/ground.png")]); time.sleep(2.5)
prepare(); quiet()
p=None
for n in ("busy","bright"):
    wall(n); p and p.kill(); p=subprocess.Popen([os.path.abspath("bin/probe.exe")],stdout=open("out/probe.txt","w")); time.sleep(4); u.SetCursorPos(1900,1000); shot("probe-"+n)
print(open("out/probe.txt").read()); p.kill()
