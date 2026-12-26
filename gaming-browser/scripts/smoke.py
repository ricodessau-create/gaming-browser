"""Startet die echte App gegen einen lokalen Server und prüft, was wirklich ankommt.

Voraussetzung: `127.0.0.1 hotjar.com` in der Hosts-Datei (bekannter Tracker der Sperrliste).
Aufruf: python smoke.py <Pfad zur Debug-App>
"""

import http.server
import os
import subprocess
import sys
import threading
import time

PAGE = b"""<!doctype html><meta charset=utf-8><title>smoke</title>
<img src="/control.png"><img src="http://hotjar.com:8099/tracker.png">
<script>
setTimeout(() => fetch("/done?cores=" + navigator.hardwareConcurrency
  + "&rtc=" + typeof window.RTCPeerConnection), 4000);
</script>"""

seen = []
done = threading.Event()


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        seen.append(self.path)
        self.send_response(200)
        self.send_header("Content-Type", "text/html" if self.path == "/" else "image/png")
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        if self.path == "/":
            self.wfile.write(PAGE)
        if self.path.startswith("/done"):
            done.set()

    def log_message(self, *args):
        pass


server = http.server.ThreadingHTTPServer(("127.0.0.1", 8099), Handler)
threading.Thread(target=server.serve_forever, daemon=True).start()
app = subprocess.Popen([sys.argv[1]], env={**os.environ, "ANDROMEDA_START_URL": "http://127.0.0.1:8099/"})
try:
    finished = done.wait(90)
    time.sleep(1)
finally:
    app.kill()

print("Anfragen:", seen)
assert finished, "Seite wurde nicht vollständig geladen"
assert "/control.png" in seen, "Kontrollbild fehlt"
assert "/tracker.png" not in seen, "Tracker wurde NICHT blockiert"
assert any(p.startswith("/done?cores=4&") for p in seen), "Seitenschutz (Fingerprinting) wirkt nicht"
print("OK: Tracker blockiert, Seitenschutz aktiv")
