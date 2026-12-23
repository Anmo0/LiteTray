"""Stands in for GitHub on this throwaway runner. srv/mode.txt picks what it answers:
building (release without files yet), bad (checksum of something else), good."""
import http.server, ssl, json, sys, os
S, NEW = sys.argv[1], sys.argv[2]
mode = lambda: open(os.path.join(S, "mode.txt")).read().strip()
class H(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    def out(self, code, body=b"", **h):
        self.send_response(code)
        for k, v in h.items(): self.send_header(k, v)
        self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def do_GET(self):
        host = self.headers.get("Host", ""); m = mode()
        with open(os.path.join(S, "requests.txt"), "a") as f: f.write(f"{m}: {host}{self.path}\n")
        if host.startswith("api."):
            r = json.load(open(os.path.join(S, "latest.json"), encoding="utf-8"))
            if m == "building": r["assets"] = []
            return self.out(200, json.dumps(r if self.path.endswith("latest") else [r]).encode())
        if host.startswith("github.com"):
            return self.out(302, Location="https://release-assets.githubusercontent.com/" + self.path.rsplit("/", 1)[1])
        name = self.path.strip("/")
        if name not in ("litetray.exe", "litetray.exe.sha256"): return self.out(404)
        b = open(os.path.join(NEW, name), "rb").read()
        if m == "bad" and name.endswith("sha256"): b = b"0" * 64 + b"  litetray.exe"
        self.out(200, b)
    def log_message(self, *a): pass
s = http.server.ThreadingHTTPServer(("127.0.0.1", 443), H)
c = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); c.load_cert_chain(os.path.join(S, "cert.pem"), os.path.join(S, "key.pem"))
s.socket = c.wrap_socket(s.socket, server_side=True); s.serve_forever()
