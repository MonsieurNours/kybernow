#!/usr/bin/env python3
"""Fausse Station pour l'essai des titres (run.sh) : info, titres, une image, favoris.
Tout ce qu'elle reçoit va sur la sortie, une ligne par demande. Le fichier `mode` du
dossier de travail dit ce qu'elle est : normal, invite ou eteint."""
import base64, http.server, json, os, ssl, sys
HERE = sys.argv[1]
PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
IMAGE = "ab" * 16 + ".png"
favourites = set()
def mode(): return open(os.path.join(HERE, "mode")).read().strip()
def titles():
    guest = mode() == "invite"
    one = lambda i, name, at: {"id": i, "name": name, "kind": "game", "source": "steam", "image": IMAGE if i == "steam-1" else None, "favourite": i in favourites, "opened": None if guest or not at else {"at": at, "seconds": 60}}
    v = {"show": True, "reading": False, "can_launch": not guest, "can_change": not guest, "resume": None if guest else "steam-1", "titles": [one("steam-1", "Valrouge", 1766900000), one("steam-2", "Cap Mistral", 0)], "cut": 0}
    return {**v, "version": f"{mode()}{sorted(favourites)}"}
class Station(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def answer(self, code, body, kind="application/json"):
        body = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code); self.send_header("Content-Type", kind); self.send_header("Content-Length", str(len(body))); self.end_headers(); self.wfile.write(body)
    def do(self):
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0)); path = self.path.split("?")[0]
        if mode() == "eteint": self.close_connection = True; return
        print(self.command, path, body.decode(errors="replace"), flush=True)
        if path == "/api/stream/info":
            v = titles()
            self.answer(200, {"hostname": "PC-ESSAI", "os": "Windows 11", "admin_version": "0.90.0", "station": {"version": "0.90.0"}, "titles": {"show": True, "version": v["version"]}})
        elif path == "/api/titles": self.answer(200, titles())
        elif path == "/api/titles/image/" + IMAGE: self.answer(200, PNG, "image/png")
        elif path.startswith("/api/computer/titles/") and self.command == "PUT":
            (favourites.add if json.loads(body).get("favourite") else favourites.discard)(path.split("/")[-1]); self.answer(200, {"guests": "none", "shown": 2, "list": titles()})
        else: self.answer(404, {"error": "inconnu"})
    do_GET = do_POST = do_PUT = do
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Station)
tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER); tls.load_cert_chain(os.path.join(HERE, "c.pem"), os.path.join(HERE, "k.pem"))
server.socket = tls.wrap_socket(server.socket, server_side=True)
open(os.path.join(HERE, "port"), "w").write(str(server.server_address[1])); print("prête", flush=True)
server.serve_forever()
