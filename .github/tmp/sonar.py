# A stand-in for SteelSeries GG and Sonar: the same addresses, replies of a realistic size.
import http.server, json, ssl, sys, threading, os, subprocess, time, base64, hashlib, struct, urllib.parse
_d=json.dumps
json.dumps=lambda x: _d(x,separators=(",",":"))
G='{0.0.0.00000000}.{%s}'
names=["Headphones (2- Arctis Nova 7)","VG27AQ3A (NVIDIA High Definition Audio)","Speakers (Steam Streaming Speakers)","Headphones (GAMING DONGLE)","Realtek Digital Output (2- Realtek(R) Audio)","Speakers (VB-Audio Voicemeeter VAIO)"]
ids=[G%("%08x-56b5-43af-9c4b-57b4fa436ec6"%i) for i in range(len(names))]
def entry(l,i,ex): return dict(isPrevious=False,isNext=False,label=l,isActive=True,isSteelseriesWirelessSupported=False,isSteelseriesWirelessConnected=False,id=i,isExcluded=ex)
state={"wireless":False,"on":True,"sock":True}
def lists():
    outs=[entry(n,i,k>=3) for k,(n,i) in enumerate(zip(names,ids))]
    if state["wireless"]: outs[0].update(isSteelseriesWirelessSupported=True,isSteelseriesWirelessConnected=state["on"])
    return json.dumps({**{r:outs for r in ["chatRender","game","media","aux"]},"chatCapture":[entry("Microphone (HyperX Quadcast)","{0.0.1.00000000}.{d8a7}",False)]})
ears=[]; puts=[]
def tell(event,data=None):
    m=json.dumps({"event":event,"data":data}).encode(); f=b"\x81"+(bytes([len(m)]) if len(m)<126 else b"\x7e"+struct.pack(">H",len(m)))+m
    for e in ears[:]:
        try: e.sendall(f)
        except OSError: ears.remove(e)
def fallback():
    for r in ["chatRender","game","media","aux"]*6: tell("SONAR_EVENT_FALLBACK_UPDATED",{r:json.loads(lists())["game"]})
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
        if p=="/sock":
            if not state["sock"]: self.send_error(404); return
            key=self.headers["Sec-WebSocket-Key"]; self.wfile.write(("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: "+base64.b64encode(hashlib.sha1((key+"258EAFA5-E914-47DA-95CA-C5AB0DC85B11").encode()).digest()).decode()+"\r\n\r\n").encode()); self.wfile.flush()
            c=self.connection; c.settimeout(None); ears.append(c); tell("SONAR_EVENT_VOLUME_DATA",json.loads(vol)); c.sendall(b"\x89\x02hi")
            try:
                while c.recv(4096): state["pongs"]=state.get("pongs",0)+1
            except OSError: pass
            if c in ears: ears.remove(c)
            self.close_connection=True; return
        if p.startswith("/move/"):
            cur[0]=ids[int(p[6:7])]; b="ok"
            if p.endswith("told"): tell("SONAR_EVENT_REDIRECTION_STATUS_UPDATE"); fallback()
        elif p.startswith("/set/"): k,v=p[5:].split("/"); state[k]=v=="1"; b=json.dumps(state)
        elif p.startswith("/wireless/"):
            state["on"]=p[10:12]=="on"; puts.clear(); state["t"]=time.perf_counter(); b="ok"
            if not state["on"]: cur[0]=ids[1]
            if p.endswith("told"): fallback()
        elif p=="/puts": b=json.dumps([[q,round(1000*(t-state.get("t",0)))] for q,t in puts])
        elif p=="/ears": b=json.dumps([len(ears),state])
        elif p=="/restart":
            b="ok"
            for e in ears[:]: e.shutdown(2)
        elif p.startswith("/classicRedirections/"):
            puts.append((p.split("/")[2],time.perf_counter())); b="[]"
            if p.split("/")[2]=="game": cur[0]=urllib.parse.unquote(p.split("/")[4])
        elif p=="/count": b=json.dumps(count)
        elif p=="/subApps": b=json.dumps({"subApps":{"engine":{"metadata":{"webServerAddress":""}},"sonar":{"name":"sonar","isEnabled":True,"metadata":{"encryptedWebServerAddress":"","webServerAddress":"http://127.0.0.1:53744","offlineFrontendAddress":""}}}})
        elif p.startswith("/audioDevices"): b=devs
        elif p.startswith("/fallbackSettings/lists"): b=lists()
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
