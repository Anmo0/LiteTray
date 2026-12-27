# A stand-in for SteelSeries GG and Sonar: the same addresses, replies of a realistic size.
import http.server, json, ssl, sys, threading, os, subprocess
_d=json.dumps
json.dumps=lambda x: _d(x,separators=(",",":"))
G='{0.0.0.00000000}.{%s}'
names=["Headphones (2- Arctis Nova 7)","VG27AQ3A (NVIDIA High Definition Audio)","Speakers (Steam Streaming Speakers)","Headphones (GAMING DONGLE)","Realtek Digital Output (2- Realtek(R) Audio)","Speakers (VB-Audio Voicemeeter VAIO)"]
ids=[G%("%08x-56b5-43af-9c4b-57b4fa436ec6"%i) for i in range(len(names))]
def entry(l,i,ex): return dict(isPrevious=False,isNext=False,label=l,isActive=True,isSteelseriesWirelessSupported=False,isSteelseriesWirelessConnected=False,id=i,isExcluded=ex)
outs=[entry(n,i,k>=3) for k,(n,i) in enumerate(zip(names,ids))]
lists=json.dumps({**{r:outs for r in ["chatRender","game","media","aux"]},"chatCapture":[entry("Microphone (HyperX Quadcast)","{0.0.1.00000000}.{d8a7}",False)]})
devs=json.dumps([dict(friendlyName=n,id=i,dataFlow="render",role="none",channels=2,defaultRole="console",fwUpdateRequired=False,state="active",isVad=False) for n,i in zip(names,ids)])
cur=[ids[0]]
def red(): return json.dumps([dict(id=c,deviceId=cur[0],isRunning=True) for c in ["aux","chat","game","media"]]+[dict(id="mic",deviceId="{0.0.1.00000000}.{d8a7}",isRunning=True)])
vol=json.dumps({"masters":{"stream":{},"classic":{"volume":0.35,"muted":False}},"devices":{}})
count={}
class H(http.server.BaseHTTPRequestHandler):
    protocol_version="HTTP/1.1"
    disable_nagle_algorithm=True
    wbufsize=65536
    def go(self):
        p=self.path; count[p]=count.get(p,0)+1
        if p.startswith("/move/"): cur[0]=ids[int(p[6:])]; b="ok"
        elif p=="/count": b=json.dumps(count)
        elif p=="/subApps": b=json.dumps({"subApps":{"engine":{"metadata":{"webServerAddress":""}},"sonar":{"name":"sonar","isEnabled":True,"metadata":{"encryptedWebServerAddress":"","webServerAddress":"http://127.0.0.1:53744","offlineFrontendAddress":""}}}})
        elif p.startswith("/audioDevices"): b=devs
        elif p.startswith("/fallbackSettings/lists"): b=lists
        elif p=="/classicRedirections": b=red()
        else: b=vol
        b=b.encode(); self.send_response(200); self.send_header("Content-Type","application/json"); self.send_header("Content-Length",str(len(b))); self.end_headers(); self.wfile.write(b)
    do_GET=do_PUT=go
    def log_message(self,*a): pass
d=sys.argv[1]
s=http.server.ThreadingHTTPServer(("127.0.0.1",53598),H)
c=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(d+"/c.pem",d+"/k.pem"); s.socket=c.wrap_socket(s.socket,server_side=True)
threading.Thread(target=s.serve_forever,daemon=True).start()
http.server.ThreadingHTTPServer(("127.0.0.1",53744),H).serve_forever()
