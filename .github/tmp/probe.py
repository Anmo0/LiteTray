"""The probe's panes over a few grounds."""
import sys; sys.argv=["lab","_"]
exec(open(__file__.replace("probe.py","lab.py"),encoding="utf-8").read().replace("globals()[sys.argv[1]]()",""))
prepare(); quiet()
p=None
for n in ("busy","bright"):
    ground(n); p and p.kill(); p=subprocess.Popen([os.path.abspath("bin/probe.exe")],stdout=open("out/probe.txt","w")); time.sleep(4); u.SetCursorPos(1900,1000); shot("probe-"+n)
print(open("out/probe.txt").read()); p.kill()
