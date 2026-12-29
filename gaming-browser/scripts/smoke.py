"""Startet die echte App, steuert sie über den Testkanal (nur Debug-Builds) und prüft an
einem lokalen Server und am gemeldeten Zustand, was wirklich passiert.

Voraussetzung: `127.0.0.1 hotjar.com` in der Hosts-Datei (bekannter Tracker der Sperrliste).
Aufruf: python smoke.py <Pfad zur Debug-App>
"""

import http.server
import json
import os
import pathlib
import queue
import subprocess
import sys
import threading
import time
import traceback
import urllib.parse

WINDOWS = os.name == "nt"
BASE = "http://127.0.0.1:8099"
OTHER_SITE = "http://localhost:8099"
MB = 1024 * 1024
for stream in (sys.stdout, sys.stderr):
    stream.reconfigure(encoding="utf-8", errors="replace")

BEACON = """<!doctype html><meta charset=utf-8><title>%s</title><body>
<script>const beacon = (name, data = {}) => fetch("/beacon/" + name + "?" + new URLSearchParams(data));</script>
"""
PAGES = {
    "/shield": """<img src="/control.png"><img src="http://hotjar.com:8099/tracker.png">
<script>setTimeout(() => beacon("shield", {cores: navigator.hardwareConcurrency}), 3000);</script>""",
    "/plain": """<img src="/pixel.png"><noscript><img src="/noscript.png"></noscript>
<script>beacon("plain")</script>""",
    # Erst setzen lassen, dann nachsehen, ob der Cookie zurückkommt.
    "/third": f"""<script>
const load = (url) => new Promise((done) => {{ const i = new Image(); i.onload = i.onerror = done; i.src = url; }});
(async () => {{
  await load("{OTHER_SITE}/third-set.png?" + Math.random());
  await load("{OTHER_SITE}/third-check.png?" + Math.random());
  beacon("third");
}})();</script>""",
    "/cpu": """<script>
const spin = () => { const start = Date.now(); let x = 0;
  for (let i = 0; i < 6e7; i++) x = (x * 31 + i) | 0; return [Date.now() - start, x]; };
setTimeout(() => { spin(); beacon("cpu", {ms: Math.min(spin()[0], spin()[0], spin()[0])}); }, 1000);
</script>""",
    "/net": """<script>(async () => {
await new Promise((go) => setTimeout(go, 1000));
const start = Date.now(); await (await fetch("/blob?" + Math.random())).arrayBuffer();
beacon("net", {ms: Date.now() - start}); })();</script>""",
    "/busy": """<script>
setInterval(() => { const end = Date.now() + 70; while (Date.now() < end); }, 100); beacon("busy");
</script>""",
    "/login": """<form><input type=text name=user><input type=password name=secret></form><script>
beacon("login");
const watch = setInterval(() => { const [user, secret] = document.querySelectorAll("input");
  if (secret.value) { clearInterval(watch); beacon("filled", {user: user.value, secret: secret.value}); } }, 100);
</script>""",
    "/find": """<p>Im Heuhaufen liegt eine Nadel.</p><script>
beacon("find");
const watch = setInterval(() => { const text = String(getSelection());
  if (text) { clearInterval(watch); beacon("found", {text}); } }, 100);</script>""",
    # Viele Bilder, während die Seite ständig ihren Titel ändert (hält den Kern beschäftigt).
    "/images": """<script>
let n = 0; const keep = []; const load = (url) => { const i = new Image(); keep.push(i); i.src = url; };
const titles = setInterval(() => { document.title = "t" + n++; }, 1);
for (let i = 0; i < 300; i++) setTimeout(() => {
  load("/burst.png?" + i); load("http://hotjar.com:8099/burst-tracker.png?" + i); }, i * 10);
setTimeout(() => { clearInterval(titles); beacon("images"); }, 4000);</script>""",
    "/cached": """<script src="/cached.js"></script><script>beacon("cached")</script>""",
}


class Server(http.server.BaseHTTPRequestHandler):
    seen = []  # (Pfad, Abfrage, Cookie)

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        path, query = url.path, dict(urllib.parse.parse_qsl(url.query))
        Server.seen.append((path, query, self.headers.get("Cookie", "")))
        head = {"Content-Type": "image/png", "Cache-Control": "no-store"}
        body = b""
        if path in PAGES:
            head["Content-Type"] = "text/html"
            body = (BEACON % path[1:] + PAGES[path]).encode()
            if "cookie" in query:
                head["Set-Cookie"] = "first=1; Path=/; Max-Age=3600"
        elif path == "/third-set.png":
            head["Set-Cookie"] = "third=1; Secure; SameSite=None; Path=/; Max-Age=3600"
        elif path == "/blob":
            head["Content-Type"] = "application/octet-stream"
            body = b"x" * MB
        elif path == "/cached.js":
            head.update({"Content-Type": "text/javascript", "Cache-Control": "max-age=600"})
            body = b"1;"
        elif path == "/quick":
            head.update(attachment("../../andromeda-schnell.txt"))
            body = b"fertig"
        elif path == "/slow":
            return self.slow()
        self.reply(head, len(body))
        self.wfile.write(body)

    def reply(self, head, length):
        self.send_response(200)
        for name, value in head.items():
            self.send_header(name, value)
        self.send_header("Content-Length", str(length))
        self.end_headers()

    def slow(self):
        self.reply({**attachment("andromeda-langsam.bin"), "Cache-Control": "no-store"}, 20 * MB)
        try:
            for _ in range(80):
                self.wfile.write(b"y" * (MB // 4))
                time.sleep(0.25)
            Server.seen.append(("/slow-complete", {}, ""))
        except OSError:
            Server.seen.append(("/slow-aborted", {}, ""))

    def log_message(self, *args):
        pass


def attachment(name):
    return {
        "Content-Type": "application/octet-stream",
        "Content-Disposition": f'attachment; filename="{name}"',
    }


def requests(path):
    return [entry for entry in list(Server.seen) if entry[0] == path]


def until(check, seconds, what):
    end = time.time() + seconds
    while time.time() < end:
        if result := check():
            return result
        time.sleep(0.2)
    raise AssertionError(f"Zeit abgelaufen: {what}")


class App:
    # Meldungen auf stderr, die auf eine nicht wirksame Funktion hinweisen.
    TROUBLE = ("fehlgeschlagen", "nicht angenommen", "nicht gesperrt", "nicht verfügbar",
               "nicht installiert", "nicht geleert", "nicht erzeugt", "panicked")

    def __init__(self, path, **env):
        self.replies, self.errors = queue.Queue(), []
        self.process = subprocess.Popen(
            [path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            encoding="utf-8", errors="replace", env={**os.environ, "ANDROMEDA_TESTKIT": "1", **env})
        threading.Thread(target=self._read, daemon=True).start()
        threading.Thread(target=self._read_errors, daemon=True).start()
        self.ask("getState")
        time.sleep(4)  # Die Oberfläche braucht einen Moment bis zum ersten Zeichnen.

    def _read(self):
        for line in self.process.stdout:
            if line.startswith("@@"):
                self.replies.put(json.loads(line[2:]))

    def _read_errors(self):
        for line in self.process.stderr:
            self.errors.append(line.rstrip())

    def send(self, command, **payload):
        message = {"type": command, "payload": payload} if payload else {"type": command}
        self.process.stdin.write(json.dumps(message) + "\n")
        self.process.stdin.flush()
        return self.replies.get(timeout=60)

    def ask(self, command, **payload):
        response = self.send(command, **payload)
        assert response["type"] != "error", f"{command}: {response['payload']['message']}"
        return response["payload"]

    def state(self):
        return self.ask("getState")

    def tab(self):
        return self.state()["activeTabId"]

    def open(self, path, extra=""):
        """Lädt eine Testseite neu und wartet auf ihre Meldung."""
        name = path[1:]
        before = len(requests("/beacon/" + name))
        self.ask("navigate", tabId=self.tab(), input=f"{BASE}{path}?n={time.time_ns()}{extra}")
        until(lambda: len(requests("/beacon/" + name)) > before, 45, f"Meldung von {path}")
        return requests("/beacon/" + name)[-1][1]

    def privacy(self, **changes):
        settings = self.ask("getPrivacyPolicy")["global"]
        self.ask("setGlobalPrivacySettings", settings={**settings, **changes})

    def stop(self):
        self.process.kill()
        self.process.wait()
        time.sleep(3)


def tracker_and_page_guard(app):
    cores = app.open("/shield")["cores"]
    assert requests("/control.png"), "Kontrollbild fehlt"
    assert not requests("/tracker.png"), "Tracker wurde NICHT blockiert"
    assert cores == "4", f"Seitenschutz (Fingerprinting) wirkt nicht: {cores}"
    if WINDOWS:
        assert app.state()["pageBlocked"] >= 1, "Zähler je Seite bleibt 0"


def third_party_cookies(app):
    def cookie():
        app.open("/third")
        return requests("/third-check.png")[-1][2]

    assert "third" not in cookie(), "Drittanbieter-Cookie kam zurück"
    app.privacy(thirdPartyCookiesEnabled=True)
    try:
        # Gegenprobe: Ohne Sperre muss derselbe Weg einen Cookie liefern.
        assert "third" in cookie(), "Gegenprobe ohne Sperre liefert keinen Cookie"
    finally:
        app.privacy(thirdPartyCookiesEnabled=False)
    assert "third" not in cookie(), "Drittanbieter-Cookie nach erneutem Sperren"


def cpu_limit(app):
    free = int(app.open("/cpu")["ms"])
    app.ask("setCpuLimit", percent=25)
    try:
        limited = int(app.open("/cpu")["ms"])
    finally:
        app.ask("setCpuLimit", percent=None)
    again = int(app.open("/cpu")["ms"])
    print(f"   ohne {free} ms, 25 % {limited} ms, danach {again} ms")
    assert limited > 2 * free, "CPU-Limit bremst nicht"
    assert again < limited / 1.5, "CPU-Limit lässt sich nicht aufheben"


def network_limit(app):
    free = int(app.open("/net")["ms"])
    app.ask("setNetworkLimit", mbit=2)
    try:
        limited = int(app.open("/net")["ms"])
    finally:
        app.ask("setNetworkLimit", mbit=None)
    again = int(app.open("/net")["ms"])
    print(f"   1 MB: ohne {free} ms, 2 Mbit/s {limited} ms, danach {again} ms")
    assert limited > 2500, "Netzwerk-Limit bremst nicht"
    assert again < 1500, "Netzwerk-Limit lässt sich nicht aufheben"


def usage_per_tab(app):
    app.open("/busy")

    def measured():
        tab = next(tab for tab in app.state()["tabs"] if tab["isActive"])
        return (tab["cpuPercent"] or 0) > 20 and tab

    tab = until(measured, 30, "Messwerte des beschäftigten Tabs")
    print(f"   {tab['cpuPercent']} % CPU, {tab['heapMb']} MB")
    assert tab["heapMb"] is not None


def memory(app):
    used = until(lambda: app.state()["memoryMb"], 20, "Speichermessung")
    print(f"   {used} MB")
    assert used > 50, "Speicher der Webseiten-Prozesse fehlt"


def mute(app):
    app.open("/plain")
    tab = app.tab()
    app.ask("setMuted", tabId=tab, muted=True)
    assert next(t for t in app.state()["tabs"] if t["id"] == tab)["isMuted"]
    app.ask("setMuted", tabId=tab, muted=False)


def passwords(app):
    vault = app.ask("getPasswords")
    assert vault["available"], "Tresor nicht verfügbar"
    app.ask("savePassword", site=BASE, username="rico", password="Pr\u00fcf \"1'")
    app.open("/login")
    entry = next(item for item in app.ask("getPasswords")["items"] if item["matches"])
    app.ask("fillPassword", id=entry["id"])
    until(lambda: requests("/beacon/filled"), 15, "ausgefülltes Formular")
    filled = requests("/beacon/filled")[-1][1]
    app.ask("removePassword", id=entry["id"])
    assert filled == {"user": "rico", "secret": "Pr\u00fcf \"1'"}, filled


def find_in_page(app):
    app.open("/find")
    app.ask("findInPage", text="nadel", backwards=False)
    until(lambda: requests("/beacon/found"), 15, "Treffer der Seitensuche")
    assert requests("/beacon/found")[-1][1]["text"] == "Nadel"


def switches(app):
    def count(path):
        return len(requests(path))

    app.open("/plain")
    app.privacy(imagesEnabled=False)
    try:
        before = count("/pixel.png")
        app.open("/plain")
        time.sleep(1)
        assert count("/pixel.png") == before, "Bild trotz Schalter geladen"
    finally:
        app.privacy(imagesEnabled=True)
    app.open("/plain")
    until(lambda: count("/pixel.png") > before, 10, "Bild nach dem Einschalten")
    app.privacy(javascriptEnabled=False)
    try:
        beacons, plain = count("/beacon/plain"), count("/noscript.png")
        app.ask("navigate", tabId=app.tab(), input=f"{BASE}/plain?n={time.time_ns()}")
        until(lambda: count("/noscript.png") > plain, 20, "Seite ohne JavaScript")
        time.sleep(1)
        assert count("/beacon/plain") == beacons, "JavaScript lief trotz Schalter"
    finally:
        app.privacy(javascriptEnabled=True)
    app.open("/plain")


def blocks_under_load(app):
    """Kein einziges Bild und kein Tracker darf durchrutschen, während der Kern arbeitet."""
    app.privacy(imagesEnabled=False)
    try:
        app.open("/images")
        time.sleep(1)
        images, trackers = len(requests("/burst.png")), len(requests("/burst-tracker.png"))
        print(f"   durchgerutscht: {images} Bilder, {trackers} Tracker von je 300")
        assert not images and not trackers, "Filter lässt unter Last Anfragen durch"
    finally:
        app.privacy(imagesEnabled=True)
    app.open("/images")
    time.sleep(1)
    print(f"   Gegenprobe: {len(requests('/burst.png'))} Bilder ohne Sperre")
    assert len(requests("/burst.png")) >= 300, "Gegenprobe: Bilder fehlen"
    assert not requests("/burst-tracker.png"), "Tracker rutscht unter Last durch"


def quick_address_change(app):
    """Neues Ziel, während die Webview noch gebaut wird: Die alte Adresse darf nicht gewinnen."""
    for enabled in (True, False, True, False):
        app.open("/plain")
        app.privacy(popupsEnabled=enabled)
        app.open("/find")
        time.sleep(1.5)
        shown = next(tab["url"] for tab in app.state()["tabs"] if tab["isActive"])
        last = next(path for path, _, _ in reversed(Server.seen) if path in PAGES)
        assert "/find" in shown and last == "/find", f"angezeigt {shown}, zuletzt geladen {last}"


def private_mode(app):
    app.open("/plain", "&cookie=1")
    app.open("/plain")
    assert "first=1" in requests("/plain")[-1][2], "Cookie im normalen Modus fehlt"
    app.ask("setPrivateMode", enabled=True)
    try:
        app.open("/plain")
        assert not requests("/plain")[-1][2], "Privatmodus sendet normale Cookies"
    finally:
        app.ask("setPrivateMode", enabled=False)
    app.open("/plain")
    assert "first=1" in requests("/plain")[-1][2], "Normale Cookies nach Privatmodus weg"


def clear_cache(app):
    app.open("/cached")
    first = len(requests("/cached.js"))
    app.open("/cached")
    assert len(requests("/cached.js")) == first, "Zwischenspeicher wird nicht genutzt"
    app.open("/plain")
    time.sleep(4)  # WebKit legt Neues verzögert ab; sonst löschen wir vor dem Schreiben.
    app.ask("clearCache")
    time.sleep(2)
    app.open("/cached")
    assert len(requests("/cached.js")) > first, "Zwischenspeicher wurde nicht geleert"
    app.open("/plain")
    assert "first=1" in requests("/plain")[-1][2], "Anmeldung (Cookie) ging verloren"


def downloads(app):
    # Ohne eingerichteten Download-Ordner (GitHub-Linux) nutzt die App ihren eigenen.
    data = pathlib.Path(os.environ.get("XDG_DATA_HOME") or pathlib.Path.home() / ".local/share")
    folders = [pathlib.Path.home() / "Downloads", data / "com.andromeda.browser/downloads"]

    def entry(name):
        return next((d for d in app.state()["downloads"] if d["url"].startswith(BASE + name)), None)

    def go(path):
        app.ask("navigate", tabId=app.tab(), input=f"{BASE}{path}?n={time.time_ns()}")

    go("/slow")
    running = until(lambda: (d := entry("/slow")) and d["receivedBytes"] > 0 and d, 20, "Fortschritt")
    assert running["totalBytes"] == 20 * MB, running
    app.ask("cancelDownload", id=running["id"])
    until(lambda: requests("/slow-aborted"), 15, "Abbruch beim Server")
    until(lambda: entry("/slow")["status"] == "cancelled", 10, "Status „abgebrochen“")
    time.sleep(1)
    assert not [f for folder in folders for f in folder.glob("*andromeda-langsam*")], "Teildatei übrig"

    time.sleep(5)  # Schutz vor Download-Salven
    go("/quick")
    done = until(lambda: (d := entry("/quick")) and d["status"] == "done" and d, 20, "Download")
    assert "/" not in done["fileName"] and "\\" not in done["fileName"], done
    file = next((f / done["fileName"] for f in folders if (f / done["fileName"]).is_file()), None)
    assert file and file.read_bytes() == b"fertig", f"{done['fileName']} fehlt oder ist falsch"
    file.unlink()
    app.ask("clearDownloads")
    go("/quick")
    until(lambda: (d := entry("/quick")) and d["status"] == "blocked", 10, "Schutz vor Salven")


def side_panel(app):
    app.open("/plain")
    state = app.ask("setSidePanel", panel="twitch")
    assert state["sidePanel"] == "twitch"
    time.sleep(3)
    app.open("/plain")
    app.ask("setSidePanel", panel=None)
    assert app.state()["sidePanel"] is None


def restart_and_sleep(path):
    """Zweiter Start: Tabs kommen zurück (Schlüsselbund lesbar), Hintergrund-Tabs schlafen."""
    app = App(path)
    app.open("/plain")
    address = next(tab["url"] for tab in app.state()["tabs"] if tab["isActive"])
    app.stop()
    app = App(path, ANDROMEDA_SLEEP_SECS="6")
    try:
        first = app.tab()
        assert next(tab["url"] for tab in app.state()["tabs"] if tab["isActive"]) == address, \
            "Sitzung wurde nicht wiederhergestellt"
        app.ask("createTab", url=f"{BASE}/plain?zweiter")

        def sleeping():
            return next(tab for tab in app.state()["tabs"] if tab["id"] == first)["isSleeping"]

        until(sleeping, 40, "schlafender Hintergrund-Tab")
        loads = len(requests("/plain"))
        app.ask("activateTab", tabId=first)
        until(lambda: len(requests("/plain")) > loads, 20, "aufgewachter Tab")
        assert not sleeping()
    finally:
        app.stop()
    return app


CHECKS = [
    ("Tracker blockiert, Seitenschutz aktiv", tracker_and_page_guard, True),
    ("Drittanbieter-Cookies gesperrt", third_party_cookies, WINDOWS),
    ("CPU-Limit", cpu_limit, WINDOWS),
    ("Netzwerk-Limit", network_limit, WINDOWS),
    ("Verbrauch je Tab", usage_per_tab, WINDOWS),
    ("Speichermessung", memory, True),
    ("Stummschalten", mute, True),
    ("Passwort ausfüllen", passwords, True),
    ("Suche auf der Seite", find_in_page, True),
    ("Schalter für Bilder und JavaScript", switches, True),
    ("Filter unter Last", blocks_under_load, True),
    ("Schneller Adresswechsel", quick_address_change, True),
    ("Privatmodus trennt Cookies", private_mode, True),
    ("Zwischenspeicher leeren", clear_cache, True),
    ("Seitenleiste", side_panel, True),
    ("Downloads", downloads, True),
]


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 8099), Server)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    failed, errors = [], []

    def run(name, check):
        try:
            result = check()
            print(f"OK      {name}", flush=True)
            return result
        except Exception:  # noqa: BLE001 – jede Prüfung einzeln melden
            failed.append(name)
            print(f"FEHLER  {name}\n{traceback.format_exc(limit=-2)}", flush=True)

    app = App(sys.argv[1])
    for name, check, applies in CHECKS:
        if not applies:
            print(f"–       {name} (hier nicht vorhanden)")
            continue
        run(name, lambda check=check: check(app))
        if app.process.poll() is not None:
            failed.append("App ist abgestürzt")
            break
    app.stop()
    errors += app.errors
    second = run("Neustart und Tab-Schlaf", lambda: restart_and_sleep(sys.argv[1]))
    errors += second.errors if second else []

    trouble = [line for line in errors if any(word in line for word in App.TROUBLE)]
    print("Meldungen der App:", *(errors or ["keine"]), sep="\n   ")
    if trouble:
        failed.append("Fehlermeldungen der App")
    print("Fehlgeschlagen: " + ", ".join(failed) if failed else "Alles in Ordnung")
    sys.exit(bool(failed))


main()
