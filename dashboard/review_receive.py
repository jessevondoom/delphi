#!/usr/bin/env python3
"""Wait for a Submit button on the Decisions page of a project or on one of its spec reviews (REV-6). Ends with the answers, or when the time is up. `delphi spec review --wait` runs it.
It listens on this computer only. `delphi` files what comes in, through the same command as a pasted text, and makes the operator dashboard again.
exit 0: answers came, printed; 3: none came in time; 2: it could not listen, or not file the answers."""
import http.server, json, os, re, socketserver, subprocess, sys, time, urllib.parse
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))  # Python's isolated mode leaves the script's own folder out
from review_index import ANSWER, Stop, arguments, dashboard, filed, named, options, run, submit, there
LONGEST = 1_000_000

class Server(socketserver.TCPServer):
    allow_reuse_address, allow_reuse_port = True, False
    def handle_error(self, *_): pass  # a connection that broke off; the wait goes on

def main():
    p = options(__doc__); p.add_argument("--seconds", type=float, default=3600); a = arguments(p); got, failed, parent = [], [], os.getppid()
    with there(a):
        port, key = submit(a)
        # Answers can come from the pages that are there, so a dashboard that cannot be made keeps nobody from waiting.
        try: dashboard(a)
        except (OSError, Stop) as e: print(f"the operator dashboard was not made: {e}\n", flush=True)
    def why_not(text):
        """Why a text is no answer to a spec review as its page was last made; None when it is one."""
        with there(a):
            try: name, d = named(a, text)
            except Stop as e: return 400, f"This page is no spec review of the project that waits: {e}."
            # Item by item, in the page's order.
            lines = [l for l in text.split("\n\n", 1)[-1].split("\n") if l.strip()]
            if len(lines) != len(d["items"]) or not all(l.startswith(f"{i['id']} [{i['hash']}] ") for l, i in zip(lines, d["items"])): return 409, "The document has changed since you opened this page. Reload it, then submit again. What you wrote stays with each item that is still in the review; copy the rest first."
            for l, i in zip(lines, d["items"]):
                m = ANSWER.match(l, len(f"{i['id']} [{i['hash']}] "))
                if i.get("choices") and (not m or m[1] == "approved with the rest") or m and m[1] != "approved with the rest" and (m[2] or i.get("choices")) and m[2] != i["note"]:
                    return 409, "The questions or explanation changed since you opened this page. Reload it, then submit again. What you wrote stays with each item that is still in the review; copy the rest first."
            if not filed(a, name).exists() and not any(re.match(r"approved|needs a change|not sure", l[len(f"{i['id']} [{i['hash']}] "):]) for l, i in zip(lines, d["items"])): return 409, "You have not answered anything yet."
    def take(text):
        """Have `delphi` file a text, which also makes the dashboard again; the code and words for the page."""
        questions = text.startswith("Decisions, answered on the operator dashboard\n"); sites = text.startswith("Sites to rely on, answered on the Decisions page of the operator dashboard\n"); no = None if questions or sites else why_not(text)
        if no: return no
        r = subprocess.run(a.given["file"], input=text.encode(), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
        try: said = json.loads(r.stdout)
        except ValueError: said = {"detail": "the program that files them failed"}
        if r.returncode == 1: return 409, f"{said['detail']}. {'Reload this page: what you wrote is shown there. Then submit again.' if questions else 'Reload this page: your picks are kept. Then submit again.' if sites else 'Your answers are kept here.'}"
        if r.returncode: failed.append(said["detail"]); return 500, "Your answers could not be filed. They are kept here: copy them and paste them into the session."
        got.append((said["for"], said.get("text", ""), text)); return 200, said.get("page", "Received.")
    class Hand(http.server.BaseHTTPRequestHandler):
        timeout = 10
        def log_message(self, *_): pass
        def say(self, code, text):
            b = text.encode(); self.send_response(code)
            for k, v in (("Content-Type", "text/plain; charset=utf-8"), ("Content-Length", str(len(b))), ("Access-Control-Allow-Origin", "*"), ("Access-Control-Allow-Private-Network", "true")): self.send_header(k, v)
            self.end_headers(); self.wfile.write(b)
        def do_OPTIONS(self): self.say(204, "")
        def do_POST(self):
            q = dict(urllib.parse.parse_qsl(urllib.parse.urlsplit(self.path).query)); size = self.headers.get("Content-Length") or ""
            # The key keeps other web pages from sending answers.
            if q.get("key") != key: return self.say(403, "Not from a page of this project.")
            if not size.isdecimal() or int(size) > LONGEST: return self.say(400, "Too long.")
            self.say(*take(self.rfile.read(int(size)).decode("utf-8", "replace")))
    try: server = Server(("127.0.0.1", port), Hand)
    except OSError as e: raise Stop(2, f"it could not listen: {e}. Another session may be waiting for this project, or another program holds port {port}")
    end = time.monotonic() + a.seconds
    with server:
        # When the command that started this is gone, nobody would hear the answers.
        while not got and not failed and os.getppid() == parent and time.monotonic() < end:
            server.timeout = max(0.01, min(1, end - time.monotonic())); server.handle_request()
    if failed: raise Stop(2, f"the answers could not be filed: {failed[0]}")
    if not got: raise Stop(3, "no answers came in time")
    print(f"Submit was pressed: {got[0][0]}\n\n{(got[0][1] or got[0][2]).rstrip()}")

if __name__ == "__main__": run(main)
