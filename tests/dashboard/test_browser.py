"""python3 tests/dashboard/test_browser.py <delphi> [browser]: the pages of the operator dashboard, clicked through in a headless Chrome with a throwaway profile, home and library (REV-1, REV-3, REV-5 to REV-7)."""
import html, http.server, json, os, pathlib, re, shutil, socket, subprocess, sys, tempfile, threading, time
BIN = os.path.abspath(sys.argv[1])
KNOWN = ["/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", *map(shutil.which, ("google-chrome", "chromium", "chromium-browser"))]
B = sys.argv[2] if len(sys.argv) > 2 else next((b for b in KNOWN if b and os.path.exists(b)), None)
if not B: print("skipped: no Chrome or Chromium here, so the pages were not clicked through"); sys.exit(0)
BAD = "</script><script>window.bad=1</script><img src=x onerror='window.bad=1'>"
START = "<script>const q=s=>document.querySelector(s),o={},wait=ms=>new Promise(r=>setTimeout(r,ms)),done=()=>{try{o.store={...localStorage}}catch(e){}o.bad=!!window.bad;o.wide=document.documentElement.scrollWidth-innerWidth;document.body.innerHTML='<pre id=\"r\">'+JSON.stringify(o).replace(/&/g,'&amp;').replace(/</g,'&lt;')+'</pre>'};(async()=>{try{"
END = "}catch(e){o.error=String(e)}done()})()</script></body></html>"
NAV = "const nav=i=>q(`#nav [data-i=\"${i}\"]`).click(),say=v=>{q('#why').value=v;q('#why').oninput({target:q('#why')})},ans=()=>{nav(11);return q('#out').value};"
NO_STORE = "<head><script>Object.defineProperty(window,'localStorage',{get(){throw new Error('no')}})</script>"

with tempfile.TemporaryDirectory() as t:
    t = pathlib.Path(os.path.realpath(t)); work = t / "work"; work.mkdir(); profile = t / "profile"
    env = {"HOME": str(t / "home"), "PATH": "/usr/bin:/bin", "DELPHI_NEXT_HOME": str(t / "home")}
    def delphi(*a):
        r = subprocess.run([BIN, *a], cwd=work, env=env, capture_output=True, text=True); assert r.returncode == 0, (a, r.stdout, r.stderr); return r.stdout
    kept = {}  # What the pages keep in the browser. Carried by hand: a Chrome that ends may not have written it to its profile yet.
    def click(page, script, head="", size="1200,900", ms=30000):
        """Open a copy of a page, with a script that clicks and reports."""
        mine = json.dumps(kept).replace("<", "\\u003c"); head = head or f"<head><script>localStorage.clear();for(const [k,v] of Object.entries({mine}))localStorage.setItem(k,v)</script>"
        copy = t / "click.html"; copy.write_text(page.read_text().replace("<head>", head, 1).replace("index.html#", "click.html#").replace("</body></html>", START + script + END))
        try:
            r = subprocess.run([B, "--headless=new", "--disable-gpu", "--no-first-run", f"--user-data-dir={profile}", f"--window-size={size}", f"--virtual-time-budget={ms}", "--dump-dom", copy.as_uri()], capture_output=True, text=True, timeout=120)
        except subprocess.TimeoutExpired as exc:
            err = (exc.stderr or b"").decode("utf-8", "replace") if isinstance(exc.stderr, bytes) else (exc.stderr or "")
            raise AssertionError(f"headless Chrome timed out after 120s on {page.name} (script={script[:120]!r}): {err[-800:]}") from exc
        m = re.search(r'<pre id="r">(.*?)</pre>', r.stdout, re.S); assert m, r.stderr[-800:]
        o = json.loads(html.unescape(m[1]))
        if "store" in o: kept.clear(); kept.update(o.pop("store"))
        assert "error" not in o and not o["bad"] and o["wide"] <= 0, o; return o
    def listen():
        p = subprocess.Popen([BIN, "spec", "review", "--wait", "2"], cwd=work, env=env, stdout=subprocess.PIPE, text=True); time.sleep(2); return p
    made = json.loads(delphi("project", "start", "--name", "Harbour <b>", "--json"))
    # A port of its own: the product takes one from 47000 to 47999, where the operator's own page may listen.
    # Below those a system gives to outgoing connections, so nothing takes it between two waits.
    def free(port):
        with socket.socket() as s: return s.connect_ex(("127.0.0.1", port)) != 0
    port = next(p for p in range(20000 + os.getpid() * 97 % 20000, 47000) if free(p))
    keys = t / "home/library/.local/reviews" / (made["id"] + ".json"); keys.parent.mkdir(parents=True, exist_ok=True); keys.write_text(json.dumps({"port": port, "key": "0" * 32}))

    # Ten items: two with a choice; of the other eight one "needs a change" and one has only a comment. Six are left.
    (work / "doc.md").write_text("".join(f"## Item {i}\n\nWords {i}. {BAD}\n\n" for i in range(1, 11)))
    notes = {"title": "T " + BAD, "intro": BAD, "read_by": BAD, "items": {f"Item {i}": {"name": f"Item {i}", "plain": f"Takes {i} away. More. {BAD}", **({"choice": "Which? " + BAD} if i < 3 else {})} for i in range(1, 11)}}
    def make(name="doc"): (work / "notes.json").write_text(json.dumps(notes)); return pathlib.Path(re.search(r"^page: (.*)$", delphi("spec", "review", "doc.md", "--notes", "notes.json", "--name", name), re.M)[1])
    page = make(); index = page.parent / "index.html"
    o = click(page, NAV + """o.first=q('#h').textContent;o.agent=q('#one').innerText.includes('An agent wrote this explanation');o.todo=q('#code').hidden;nav(2);o.list=!q('#rest').hidden&&q('#one').hidden;o.lines=q('#restlist').children.length;o.line=q('#restlist li').textContent;o.start=q('#yes').textContent;
nav(3);q('[data-v=change]').click();nav(4);say('hm');nav(2);o.button=q('#yes').textContent;q('#yes').click();o.gone=q('#yes').hidden;o.after=ans();
nav(9);say('later');nav(5);q('[data-v=approve]').click();o.single=ans();nav(2);q('#back').click();o.back=ans();o.count=q('#count').textContent""")
    REST = "approved with the rest"; row = lambda k: {m[1]: m[2] for m in re.finditer(r"^Item (\d+) \[\w{10}\] (.*)$", re.sub(r" \{\w{6}\}", "", o[k]), re.M)}
    assert o["first"] == "Item 1" and o["agent"] and o["todo"] and o["list"] and o["lines"] == 8 and "Takes 3 away." in o["line"] and "More." not in o["line"], o
    assert o["start"] == "Approve the rest (8)" and o["button"] == "Approve the rest (6)" and o["gone"], o  # REV-1 (9)
    a = row("after"); assert [a[str(i)] for i in range(1, 11)] == ["(no answer)"] * 2 + ["needs a change", "(no answer): hm"] + [REST] * 6, a  # REV-3 (6)
    s = row("single"); assert s["5"] == "approved" and s["6"] == REST, s  # REV-3 (7)
    b = row("back"); assert b["9"] == "(no answer): later" and b["3"] == "needs a change" and b["5"] == "approved" and REST not in b.values() and o["count"] == "2 of 10 answered", (b, o["count"])  # REV-1 (10)

    # Answers in the browser only: in progress. Submitted: filed, printed, and still in progress with one that needs a change.
    BADGE = "const badge=k=>{const b=q(`.site [data-badge=\"${k}\"]`);return b&&!b.hidden?Number(b.textContent):0};"
    LIST = "location.hash='#reviews';await wait(100);" + BADGE + "o.rows=[...document.querySelectorAll('#list li')].map(l=>l.innerText);o.bd=badge('decisions');o.br=badge('reviews');o.revEmpty=q('#rev-empty').hidden?'':q('#rev-empty').textContent;o.here=q('.site [aria-current]').textContent.trim();o.h=q('#h').textContent;o.header=q('header').innerText;"
    o = click(index, LIST + "o.hidden=q('#bar2').hidden", size="420,900"); assert "In progress" in o["rows"][0] and "2 not answered" not in o["rows"][0] and o["bd"] == 0 and o["br"] == 1 and o["here"].startswith("Spec reviews") and o["h"] == "Spec reviews" and o["hidden"] and "Harbour <b>" in o["header"], o
    SEND = "q('#submit').click();for(let i=0;i<250&&!/Received|reached|Reload|not answered/.test(q('#said').textContent);i++)await wait(100);o.said=q('#said').textContent;o.sent=q('#out').value;o.kept=Object.values(JSON.parse(localStorage.getItem(K0))).filter(s=>s.v).length;"
    K = f"const K0={json.dumps('spec-review:' + json.loads(re.search(r'const D=(.*),I=D.items', page.read_text())[1])['store'])};"
    o = click(page, NAV + K + "nav(11);" + SEND); assert "No waiting session could be reached" in o["said"] and o["kept"] == 2, o  # REV-6 (2)
    p = listen(); o = click(page, NAV + K + "nav(1);q('[data-v=approve]').click();nav(2);q('#yes').click();nav(11);" + SEND); said = p.communicate(timeout=60)[0]
    assert o["said"].startswith("Received") and o["sent"] in said and page.with_suffix(".answers.txt").read_text().strip() == o["sent"].strip(), (o, said)  # REV-6 (1)
    # The same page, the change withdrawn: every item approved, but not given yet; then given; then one changed again in the browser.
    ALL = "for(const i of [0,1,3,4,9]){nav(i);if(q('#bar [data-v=approve]').getAttribute('aria-pressed')!=='true')q('#bar [data-v=approve]').click()}nav(11);"
    click(page, NAV + K + ALL); o = click(index, LIST); assert "In progress" in o["rows"][0] and "10 approved (4 with the rest)" in o["rows"][0] and "Submit your answers" in o["rows"][0], o  # REV-5 (2)
    p = listen(); o = click(page, NAV + K + ALL + SEND); p.communicate(timeout=60); o = click(index, LIST); assert "Approval complete" in o["rows"][0] and o["bd"] == 0 and o["br"] == 0 and o["revEmpty"] == "Nothing waits on you here.", o
    o = click(index, LIST, NO_STORE); assert "Approval complete" in o["rows"][0], o  # REV-5 (7)
    click(page, NAV + "nav(0);q('[data-v=unsure]').click()"); o = click(index, LIST); assert "In progress" in o["rows"][0] and "1 not sure" in o["rows"][0], o  # REV-5 (4)
    click(page, NAV + "nav(0);q('[data-v=approve]').click()")

    # A new explanation keeps an answer given by itself and says so, and empties one given with the rest (REV-3 (4)). New words are asked again (REV-3 (1)).
    for i in (1, 7): notes["items"][f"Item {i}"]["plain"] = "Another story."
    make(); o = click(page, NAV + "nav(0);o.meta=q('#meta').textContent;o.all=ans()"); a = row("all"); assert "has changed since you answered" in o["meta"] and a["1"] == "approved" and a["7"] == "(no answer)" and a["6"] == REST, (o, a)
    (work / "doc.md").write_text((work / "doc.md").read_text().replace("Words 2.", "Other words.")); make(); o = click(page, NAV + "o.all=ans()"); a = row("all"); assert a["2"] == "(no answer)" and a["1"] == "approved", a
    o = click(index, LIST); assert "In progress" in o["rows"][0] and "2 not answered" in o["rows"][0], o  # REV-5 (3)
    # With the store refused the page says so before the first answer, and the text can still be copied (REV-3 (5)).
    o = click(page, NAV + "o.warned=q('#nav').innerText.includes('will not keep your answers');nav(3);q('[data-v=approve]').click();o.all=ans()", NO_STORE); assert o["warned"] and row("all")["3"] == "approved", o
    # REV-5 (9): one header, with actionable waiting-count badge and accessible label, the same on every page.
    head = lambda f: re.search(r"<header>.*?</header>", f.read_text(), re.S)[0].replace(' aria-current="page"', ""); second = make("second")
    assert head(index) == head(page) == head(second) and "Harbour &lt;b&gt;" in head(page) and 'aria-label="Spec reviews, 2 waiting"' in head(page)
    o = click(index, LIST); assert "Pending" in o["rows"][1] and o["br"] == 2, o

    # The Decisions page (REV-7): four questions and an entry that waits for something else.
    two = [{"say": "Yes " + BAD, "means": "It is done."}, {"say": "No", "means": "It is dropped."}]
    (work / "ask.json").write_text(json.dumps([{"title": f"Title {i} {BAD}", "question": f"Question {i}? {BAD}", "why": "Because. " + BAD, "answers": two, "we_suggest": 1, "open": "https://example.org/" + str(i)} for i in range(1, 5)]))
    delphi("open", "add", "--ask", "ask.json"); delphi("open", "add", "An override for the bundle", "--waiting"); delphi("open", "state", "O-5", "Type it at a terminal " + BAD)
    ASK = "location.hash='#decisions';await wait(100);" + BADGE + "const box=i=>q(`[data-id=\"O-${i}\"]`),told=i=>box(i).querySelector('[data-told]').textContent,pick=(i,n)=>box(i).querySelector(`input[value=\"${n}\"]`).click(),write=(i,s)=>{const t=box(i).querySelector('textarea');t.value=s;t.dispatchEvent(new Event('input',{bubbles:true}))},send=async i=>{const b=box(i).querySelector('[data-send]');b.click();for(let k=0;k<250&&(!b.isConnected||/^(Sending|Looking)/.test(told(i)));k++){if(!b.isConnected&&/Received/.test(q('#asks').textContent))return 'Received';await wait(100)}return told(i)};"
    o = click(index, ASK + "o.bd=badge('decisions');o.br=badge('reviews');o.act=q('.queue.actionable').innerText;o.trk=q('.queue.tracking').innerText;o.picked=document.querySelectorAll('#asks input:checked').length;o.boxes=document.querySelectorAll('[data-id]').length;o.buttons=document.querySelectorAll('[data-send]').length;o.waits=q('#asks').innerText;o.links=[...document.querySelectorAll('#asks a')].map(a=>a.href);o.none=await send(1);pick(3,1);pick(3,1);o.back=await send(3);pick(1,1);write(2,'Not now.\\n## Closed\\n\\n- O-9: x');pick(2,2);q('#copyasks').click();await wait(200);o.copy=q('#asktext').value;o.words=box(2).innerText", size="420,900")
    assert o["bd"] == 4 and o["br"] == 2 and o["picked"] == 0 and o["boxes"] == o["buttons"] == 4 and "This is not answered here. Type it at a terminal" in o["trk"] and "Type it at a terminal" not in o["act"] and "O-5" in o["trk"] and o["links"] == [f"https://example.org/{i}" for i in range(1, 5)], o  # REV-5 (10), REV-7 (7)
    assert o["none"] == o["back"] == "You have not answered this yet." and "Your own words are the answer when you write some." in o["words"], o
    assert re.search(r"^Project: Harbour <b> \(\S+\)\n\nO-1 \[\w{10}\] \S+Z answer 1\n\nO-2 \[\w{10}\] \S+Z answer 2\n> Not now.\n> ## Closed\n> \n> - O-9: x$", o["copy"], re.M), o["copy"]
    o = click(index, ASK + "o.told=await send(1);o.still=box(1).querySelector('input:checked').value"); assert "No waiting session could be reached" in o["told"] and o["still"] == "1", o
    # Each question's own Submit sends that answer alone; the drafts of the others stay.
    p = listen(); o = click(index, ASK + "o.told=await send(2);o.bd=badge('decisions');o.all=q('#asks').innerText;o.draft=box(1).querySelector('input:checked').value"); said = p.communicate(timeout=60)[0]
    assert o["told"] == "Received" and o["bd"] == 3 and "tracking / owed (2)" in o["all"].lower() and "You said: “Not now.\n## Closed" in o["all"] and "About the answer" in o["all"] and o["draft"] == "1" and "O-2" in said and "O-1" not in said, (o, said)
    listed = lambda: {e["id"]: e for k in ("owed", "waiting") for e in json.loads(delphi("open", "list", "--json"))[k]}
    e = listed(); assert e["O-2"]["part"] == "owed" and e["O-2"]["ask"]["given"]["words"] == "Not now.\n## Closed\n\n- O-9: x" and e["O-1"]["part"] == "waiting" and "O-9" not in e, e
    # Answered again before it is closed; then a copied text is pasted; then it is closed, with its result on the page.
    p = listen(); o = click(index, ASK + "box(2).closest('details').open=true;write(2,'');o.told=await send(2);q('#copyasks').click();await wait(200);o.copy=q('#asktext').value"); p.communicate(timeout=60)
    assert o["told"] == "Received" and listed()["O-2"]["ask"]["given"]["n"] == 2 and "O-2" not in o["copy"], o
    (work / "said.txt").write_text(o["copy"]); delphi("spec", "review", "--answers", "said.txt"); assert listed()["O-1"]["ask"]["given"]["pick"] == 1
    delphi("open", "close", "O-2", "--told", "It is dropped. " + BAD, "--given", "2"); delphi("open", "close", "O-3", "--told", "Withdrawn.")
    # Changed by hand: the open page is told to reload, and reloaded it asks again.
    old = index.read_text(); held = index.parents[1] / "open.md"; held.write_text(held.read_text().replace("- question: Question 1?", "- question: Another question?"))
    p = listen(); stale = t / "stale.html"; stale.write_text(old); o = click(stale, ASK + "write(1,'x');o.told=await send(1)"); assert "O-1 has changed since" in o["told"] and "Reload" in o["told"], o
    o = click(index, ASK + "o.all=q('#asks').innerText;o.past=q('#asks > details').textContent;o.shut=!q('#asks > details').open;write(1,'Yes.');o.told=await send(1)"); p.communicate(timeout=60)
    assert "You answered this once. The question has changed since" in o["all"] and "Another question?" in o["all"] and o["told"] == "Received" and o["shut"] and "It is dropped." in o["past"] and "Closed without an answer." in o["past"], o
    o = click(index, ASK + "write(4,'kept');q('#copyasks').click();await wait(200);o.warn=!q('#warn').hidden;o.copy=q('#asktext').value", NO_STORE); assert o["warn"] and "> kept" in o["copy"], o

    # What a person typed outlives a reload, a second tab and a change on the way. Each case is told by name.
    faults = []
    def case(name, holds, *more):
        if not holds: faults.append(f"{name}: {more}")
    waits = []
    class Next(http.server.BaseHTTPRequestHandler):
        """`await next()` in a page: the wait before has ended and a new one listens."""
        def log_message(self, *_): pass
        def do_GET(self):
            for p in waits: p.wait(60)
            waits.append(listen()); self.send_response(204); self.end_headers()
    helper = http.server.HTTPServer(("127.0.0.1", 0), Next); threading.Thread(target=helper.serve_forever, daemon=True).start()
    MORE = f"const next=()=>fetch('http://127.0.0.1:{helper.server_port}/',{{mode:'no-cors'}});"
    git = lambda *a: subprocess.run(["git", "-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *a], cwd=work, env=env, check=True, capture_output=True, text=True).stdout.strip()
    git("init", "-q"); fees = {"A-1": "One lamp.", "A-2": "Two lamps.", "A-3": "Three lamps."}
    def review(name, commit=True):
        (work / "fees.md").write_text("".join(f"**{k} (later) Name.** {v}\n\n" for k, v in fees.items()))
        if commit: git("add", "fees.md"); git("commit", "-q", "--allow-empty", "-m", "x")
        (work / "fees.json").write_text(json.dumps({"title": name, "read_by": "nobody", "items": {k: {"name": "About " + k, "plain": "It changes."} for k in fees}}))
        p = pathlib.Path(re.search(r"^page: (.*)$", delphi("spec", "review", "fees.md", "--notes", "fees.json", "--name", name), re.M)[1]); d = json.loads(re.search(r"const D=(.*),I=D.items", p.read_text())[1])
        return p, f"const K0={json.dumps('spec-review:' + d['store'])},F={json.dumps({i['id']: i['id'] + '@' + i['hash'] for i in d['items']})};" + MORE + "const nav=i=>q(`#nav [data-i=\"${i}\"]`).click(),say=v=>{q('#why').value=v;q('#why').oninput({target:q('#why')})},end=()=>{nav(4);return q('#out').value},press=v=>q(`#bar [data-v=${v}]`).click(),other=(k,v)=>{const s=JSON.parse(localStorage.getItem(K0)||'{}');s[F[k]]=v;localStorage.setItem(K0,JSON.stringify(s))};"
    def ends(o, k): return re.search(rf"^{k} \[\w{{10}}\] (.*)$", o, re.M)[1]
    row = lambda o, name: next(r for r in o["rows"] if r.startswith(name + "\n") or r.startswith(name))

    page, js = review("Lamps"); commit = git("rev-parse", "HEAD")
    o = click(page, js + "nav(1);o.meta=q('#meta').textContent;o.nav=q('#nav').innerText;o.full=q('#nav').innerHTML;o.out=end();o.gap=parseFloat(getComputedStyle(q('.by')||q('#one')).marginBottom)")
    case("REV-1 a new rule shows its version", "A-1 (later)" in o["meta"], o["meta"])
    case("the commit is cut to 12, whole on hover and in the text", commit[:12] in o["nav"] and commit not in o["nav"] and commit in o["full"] and commit in o["out"], o["nav"])
    case("room below who wrote the explanation", o["gap"] >= 12, o["gap"])
    # Submit, take that back, submit again, in one tab.
    o = click(page, js + "nav(0);await next();q('#yes').click();nav(4);" + SEND + "o.first=o.said;nav(0);q('#back').click();nav(4);await next();q('#said').textContent='';" + SEND)
    filed = page.with_suffix(".answers.txt").read_text(); case("REV-6 an approval taken back after Submit can be submitted", o["first"].startswith("Received") and o["said"].startswith("Received") and filed.count("(no answer)") == 3, o, filed)
    # The words change while the page looks for a session: what is filed is what stands in the page.
    o = click(page, js + "nav(1);press('approve');nav(4);q('#submit').click();for(let i=0;i<50&&!/Looking/.test(q('#said').textContent);i++)await wait(20);nav(1);press('change');say('wrong fee');nav(4);await next();for(let i=0;i<250&&!/Received|reached/.test(q('#said').textContent);i++)await wait(100);o.said=q('#said').textContent;o.out=q('#out').value")
    waits[-1].kill() if waits[-1].poll() is None else None
    last = page.with_suffix(".answers.txt").read_text().strip().split("\n\n")[-1]; case("REV-6 'Received' is said of the words that were sent", "Received" in o["said"] and ends(last, "A-1") == "needs a change: wrong fee" == ends(o["out"], "A-1"), o, last)
    # Another tab wrote since this one was opened: nothing of it is lost, and an approval withdrawn there stays withdrawn.
    o = click(page, js + "nav(1);press('approve');press('approve');press('approve');other('A-1',{v:'change',w:'wrong lamp'});other('A-2',{v:'approve'});nav(3);press('unsure');o.out=end();other('A-3',{v:'approve'});dispatchEvent(new StorageEvent('storage',{key:K0}));o.live=q('#out').value")
    case("REV-3 a second tab loses no answer", [ends(o["out"], k) for k in fees] == ["needs a change: wrong lamp", "approved", "not sure"], o["out"]); case("REV-3 an open tab follows another", ends(o["live"], "A-3") == "approved", o["live"])
    o = click(page, js + "nav(4);other('A-3',{v:'change',w:'late'});await next();" + SEND); waits[-1].wait(60); case("REV-6 Submit sends what the browser holds", ends(o["sent"], "A-3") == "needs a change: late", o["sent"])
    # Every item answered and submitted, one of them not approved: in progress, and the session's turn (REV-5 (10)).
    o = click(index, LIST); r = row(o, "Lamps"); case("REV-5 (10) a review whose answers are all in is not counted", "In progress" in r and "The next step is the session's." in r and o["br"] == 2, r, o["br"])
    # The document changed since: said on the dashboard, and never "Approval complete" (REV-5).
    page, js = review("Oil"); o = click(page, js + "nav(0);await next();q('#yes').click();nav(4);" + SEND); waits[-1].wait(60); o = click(index, LIST); case("REV-5 complete at first", "Approval complete" in row(o, "Oil"), row(o, "Oil"))
    fees["A-2"] = "No lamps."; (work / "fees.md").write_text((work / "fees.md").read_text().replace("Two lamps.", "No lamps.")); delphi("spec", "review", "--dashboard")
    o = click(index, LIST); r = row(o, "Oil"); case("REV-5 a finished review stays finished when its document changes, and says for which text", "Approval complete" in r and "\nThe document has changed since: this approval is for the text of commit " + git("rev-parse", "HEAD")[:12] + "\n" in r and "make the page again" not in r, r)
    r = row(o, "Lamps"); case("REV-5 an unfinished one has to be made again", "In progress" in r and "The document has changed since this page was made" in r and "make the page again" in r and "this approval" not in r, r)
    # A comment on words that changed since stands beside the new ones, and is no answer (REV-3).
    click(page, js + "nav(2);press('change');say('Two is <b>dear</b>.');nav(3);say('I like it.')"); fees["A-3"] = "Four lamps."; page, js = review("Oil", False)
    o = click(page, js + "nav(2);o.seen=q('#one').innerText;o.why=q('#why').value;o.on=document.querySelectorAll('#bar [aria-pressed=true]').length;nav(1);o.not=q('#one').innerText;o.out=end()")
    case("REV-3 what was written about the earlier words is shown", "You wrote this about the earlier words" in o["seen"] and "Two is <b>dear</b>." in o["seen"], o["seen"]); case("REV-3 it is no answer", o["why"] == "" and o["on"] == 0 and ends(o["out"], "A-2") == "(no answer)" and "earlier words" not in o["not"], o)
    o = click(index, LIST); r = row(o, "Oil"); case("REV-5 (3) made again, the changed items are open again", "In progress" in r and "2 not answered" in r and "this approval" not in r, r)

    # The same on the Decisions page (REV-7).
    (work / "ask.json").write_text(json.dumps([{"title": f"Lamp {i}", "question": f"Which lamp {i}?", "why": "Because.", "answers": two, "we_suggest": 1} for i in (6, 7, 8)])); delphi("open", "add", "--ask", "ask.json")
    D0 = f"const K1={json.dumps('operator-dashboard:' + json.loads(re.search(r'const D=(.*),I=D.items', page.read_text())[1])['project_id'])},hash=(i)=>Object.keys(JSON.parse(localStorage.getItem(K1))).find(k=>k.startsWith('O-'+i+'@'));" + MORE
    o = click(index, ASK + D0 + "o.look=q('#asks').innerText;write(6,'A long story.\\nIn two lines.');write(7,'Never sent.');const s=JSON.parse(localStorage.getItem(K1));s[hash(6)].words='From another tab.';localStorage.setItem(K1,JSON.stringify(s));write(8,'mine');o.kept=Object.values(JSON.parse(localStorage.getItem(K1))).map(m=>m.words);dispatchEvent(new StorageEvent('storage',{key:K1}));o.live=box(6).querySelector('textarea').value;write(6,'A long story.\\nIn two lines.')")
    case("REV-7 a second tab loses no answer", "From another tab." in o["kept"] and "mine" in o["kept"] and o["live"] == "From another tab.", o["kept"], o["live"]); case("the recommended answer is called that", "Recommended" in o["look"] and "We suggest" not in o["look"], o["look"][:300])
    held.write_text(held.read_text().replace("Which lamp 6?", "Which big lamp 6?")); delphi("open", "close", "O-7", "--told", "Withdrawn."); delphi("open", "list")
    o = click(index, ASK + D0 + "o.six=box(6).closest('li').innerText;o.box=box(6).querySelector('textarea').value;o.all=q('#asks').innerText;q('#copyasks').click();await wait(200);o.copy=q('#asktext').value;o.drop=document.querySelectorAll('[data-drop]').length;if(o.drop){q('[data-drop]').click();o.gone=!q('#asks').innerText.includes('Never sent.')}")
    case("REV-7 what was written about the earlier words is shown", "You wrote this about the earlier words" in o["six"] and "A long story.\nIn two lines." in o["six"], o["six"]); case("REV-7 it is no answer", o["box"] == "" and "A long story" not in o["copy"], o["box"], o["copy"])
    case("REV-7 words for a question closed meanwhile are shown, and can be put away", "Never sent." in o["all"] and o.get("gone"), o["all"][:600])
    # The words change while the page looks for a session.
    o = click(index, ASK + D0 + "box(8).querySelector('[data-send]').click();for(let i=0;i<50&&!/Looking/.test(told(8));i++)await wait(20);write(8,'Not mine.');await next();for(let i=0;i<250&&!/Received/.test(q('#asks').textContent)&&!/reached/.test(q('#asks').textContent);i++)await wait(100);o.all=q('#asks').innerText"); waits[-1].kill() if waits[-1].poll() is None else None
    case("REV-7 'Received' is said of the words that were sent", listed()["O-8"]["ask"]["given"] and listed()["O-8"]["ask"]["given"]["words"] == "Not mine.", o["all"][:300])
    # A box the person emptied on an answered question stays empty, and what was filed holds.
    o = click(index, ASK + "o.was=box(8).querySelector('textarea').value;write(8,'');dispatchEvent(new Event('focus'));o.now=box(8).querySelector('textarea').value"); again = click(index, ASK + "o.now=box(8).querySelector('textarea').value;o.all=box(8).closest('li').innerText")
    case("REV-7 an emptied box stays empty", o["was"] == "Not mine." and o["now"] == again["now"] == "" and "You said: “Not mine.”" in again["all"], o, again)

    # Sites on offer for the list of who the person relies on (CHK-26). Fourteen, cited by two works each, and s01 by a third.
    lib = index.parents[3]; pages = index.parents[1] / "pages"; pages.mkdir(exist_ok=True); own = lib / "relied-on.md"; site = lambda i: f"s{i:02}.example"
    def cite(name, which): (pages / f"{name}.md").write_text(f"---\ntitle: {name}\n---\n# {name}\n\n" + "".join(f"So it is [source: https://{site(i)}/{name}].\n\n" for i in which))
    offered = lambda: delphi("library", "relied-on", "--offered")
    cite("one", range(1, 15)); cite("two", range(1, 15)); (pages / "three.md").write_text("---\ntitle: three\n---\n# three\n\nSo it is [s-x].\n"); (index.parents[1] / "sources").mkdir(exist_ok=True)
    (index.parents[1] / "sources" / "x.md").write_text("---\ntitle: x\naddress: https://s01.example/three\npublisher: " + json.dumps(BAD) + "\n---\n"); out = offered()
    case("CHK-26 the command ends with the page", "12 sites on offer" in out and "2 more on offer" in out and str(index) in out, out)
    S0 = "const at=s=>q(`[data-site=\"${s}\"]`),choose=(s,v)=>at(s).querySelector(`input[value=\"${v}\"]`).click(),mine=(s,w)=>{const t=at(s).querySelector('textarea');t.value=w;t.dispatchEvent(new Event('input',{bubbles:true}))},sendS=async()=>{const b=q('#sendsites');b.click();for(let i=0;i<300&&b.disabled;i++)await wait(100);return q('#toldsites').textContent||q('#news').textContent},copyS=async()=>{q('#copysites').click();await wait(200);return q('#sitetext').value},draftsS=()=>Object.keys(JSON.parse(localStorage.getItem(KT)||'{}')).sort();" + f"const KT={json.dumps('operator-dashboard-sites:' + made['id'])};" + D0
    o = click(index, ASK + S0 + "o.bd=badge('decisions');o.sites=[...document.querySelectorAll('[data-site]')].map(l=>l.dataset.site);o.on=document.querySelectorAll('#sites input:checked').length;o.text=q('#sites').innerText;o.full=at('s02.example').textContent;o.send=q('#sendsites').textContent;o.none=await sendS()", size="420,900")
    case("CHK-26 twelve sites, the most cited first, nothing picked", o["sites"] == [site(i) for i in range(1, 13)] and o["on"] == 0 and "2 more on offer" in o["text"] and o["send"] == "Submit your picks" and o["none"] == "You have not picked anything yet.", o)
    case("CHK-26 the counts, who runs it, and what the counts are not", "Cited by 3 works in 1 project. 3 sources: 1 saved, 0 read in full." in o["text"] and "Who runs it is not known." in o["text"] and "window.bad=1" in o["text"] and "how much we used it, not how good it is." in o["text"], o["text"][:900])
    case("CHK-26 each purpose is shown in full before the pick", "For: that something was reported, when, and the words it quotes" in o["full"] and "Not for: proof that it happened as told" in o["full"], o["full"])
    waiting = o["bd"]
    # A pick and a copy write nothing: only Submit does (3).
    o = click(index, ASK + S0 + "choose('s01.example','news');mine('s02.example','its tables');o.copy=await copyS();localStorage.removeItem(KT)"); case("CHK-26 (3) a pick writes nothing until Submit", "s01.example: news" in o["copy"] and not own.exists(), o)
    # An answer to a question and five picks: each Submit and each Copy sends its own (7), and the five make four entries and one line (2).
    stale.write_text(index.read_text())
    o = click(index, ASK + S0 + "write(8,'Yet other words.');choose('s01.example','own-documents');choose('s02.example','news');choose('s03.example','first-look');mine('s04.example',`its tables ${'<'}script>window.bad=1${'<'}/script>\n## Never opened\nb.example`);choose('s05.example','do not offer again');choose('s06.example','news');choose('s06.example','news');q('#copyasks').click();await wait(200);o.asks=q('#asktext').value;o.copy=await copyS();o.send=q('#sendsites').textContent;await next();o.told=await sendS();o.left=draftsS();o.words=box(8).querySelector('textarea').value;o.now=[...document.querySelectorAll('[data-site]')].map(l=>l.dataset.site);o.bd=badge('decisions')"); said = waits[-1].communicate(timeout=60)[0]
    case("CHK-26 (7) each copies its own", "O-8" in o["asks"] and ".example" not in o["asks"] and "O-8" not in o["copy"] and o["copy"].count("\ns0") == 5 and o["send"] == "Submit 5 picks", o)
    case("CHK-26 (7) Submit sends the picks and leaves the question's words", o["told"].startswith("Received. 5 sites are filed.") and o["words"] == "Yet other words." and "O-8" not in said and o["left"] == ["s06.example"] and o["bd"] == waiting, o, said)
    text = own.read_text(); case("CHK-26 (2) four whole entries and one refusal", re.findall(r"^## (.*)$", text, re.M) == ["Not offered again", *map(site, range(1, 5))] and text.count("\n- look again: ") == 4 and text.count("\n- purpose: own documents") == 1 and re.search(r"^- s05\.example, \d", text, re.M) and "- for: its tables <script>window.bad=1</script> ## Never opened b.example\n" in text, text)
    case("CHK-26 (8) the waiting session is told what is on the list, and ends", waits[-1].returncode == 0 and "for the sites on the Decisions page" in said and "s01.example: relied on for" in said, said)
    o = click(index, ASK + S0 + "o.now=[...document.querySelectorAll('[data-site]')].map(l=>l.dataset.site);o.mine=q('#mylist').innerText;o.bad=document.querySelectorAll('#mylist script').length"); case("CHK-26 the page shows what is left and the person's own entries, the last first", o["now"] == [site(i) for i in range(6, 15)] and "On your list (4), newest first" in o["mine"] and o["mine"].index("s04.example") < o["mine"].index("s01.example"), o)
    # From the page as it was before: sent twice changes nothing (and says so), and one listed since is named while the others are written (5).
    before = own.read_text(); o = click(stale, ASK + S0 + "choose('s01.example','news');await next();o.told=await sendS()"); waits[-1].communicate(timeout=60); case("CHK-26 a site that is listed by now is named and left", o["told"].startswith("No changes. s01.example: left as it is, it is on the list already") and own.read_text() == before and waits[-1].returncode == 0, o)
    # Words typed for a site that is settled by now are not filed, so they are not thrown away.
    o = click(stale, ASK + S0 + "mine('s01.example','only its tide tables');await next();o.told=await sendS();o.left=draftsS();o.text=q('#sites').innerText"); waits[-1].communicate(timeout=60); again = click(index, ASK + S0 + "o.text=q('#sites').innerText;q('[data-dropsite=\"s01.example\"]')?.click();o.left=draftsS()")
    case("CHK-26 words that were not filed are kept and shown", o["told"].startswith("No changes.") and "s01.example" in o["left"] and "only its tide tables" in o["text"] and "only its tide tables" in again["text"] and "s01.example" not in again["left"], o, again)
    own.write_text(before + "\n## Never opened\ns07.example it lies\n"); o = click(stale, ASK + S0 + "choose('s06.example','papers');choose('s07.example','papers');choose('s08.example','papers');await next();o.told=await sendS()"); waits[-1].communicate(timeout=60); text = own.read_text()
    case("CHK-26 (5) one blocked since is named, the others are written", o["told"].startswith("Received. 2 sites are filed. s07.example: left as it is, ") and "## s06.example" in text and "## s08.example" in text and "## s07.example" not in text, o, text)
    # The twelfth, thirteenth or later by the time of Submit (6).
    cite("four", [9, 10, 11, 13, 14]); cite("five", [9, 10, 11, 13, 14]); offered(); o = click(stale, ASK + S0 + "choose('s12.example','papers');await next();o.told=await sendS()"); waits[-1].communicate(timeout=60); case("CHK-26 (6) a pick holds although the order changed", "Received. 1 site is filed." in o["told"] and "## s12.example" in own.read_text(), o)
    # A list that cannot be written: the page says so and keeps the picks (12). A pick for a site that is on offer no more stays in sight.
    own.chmod(0o444); o = click(index, ASK + S0 + "choose('s09.example','papers');await next();o.told=await sendS();o.left=draftsS();o.on=at('s09.example').querySelector('input:checked').value"); waits[-1].communicate(timeout=60); own.chmod(0o644)
    case("CHK-26 (12) a list that cannot be written keeps the picks", "could not be filed" in o["told"] and "s09.example" in o["left"] and o["on"] == "papers" and "## s09.example" not in own.read_text(), o)
    for n in ("one", "two", "four", "five"): cite(n, [10])
    offered(); o = click(index, ASK + S0 + "o.now=[...document.querySelectorAll('[data-site]')].map(l=>l.dataset.site);o.text=at('s09.example').innerText;o.copy=await copyS()"); case("CHK-26 a pick for a site on offer no more is kept and shown", o["now"] == ["s10.example", "s09.example"] and "It is not on offer just now" in o["text"] and "s09.example: papers" in o["copy"], o)
    # A copied text that is pasted counts the same, and its draft goes.
    (work / "picks.txt").write_text(o["copy"]); delphi("spec", "review", "--answers", "picks.txt"); o = click(index, ASK + S0 + "o.left=draftsS();o.now=[...document.querySelectorAll('[data-site]')].length"); case("CHK-26 a pasted text counts the same", "## s09.example" in own.read_text() and o["left"] == [] and o["now"] == 1, o)
    o = click(index, ASK + S0 + "choose('s10.example','news');o.warn=!q('#warn').hidden;o.copy=await copyS()", NO_STORE); case("CHK-26 with the store refused a pick can be copied", o["warn"] and "s10.example: news" in o["copy"], o)
    # The one sentence CHK-26 gives says "we".
    for f in (page, index): text = re.sub(r"\nconst D=.*", "", f.read_text()).replace("These counts show how much we used it", ""); case("no page says we", not re.search(r"\b(we|ours|us)\b", text, re.I), f.name, re.findall(r".{30}\b(?:we|ours|us)\b.{20}", text, re.I)[:3])
    # A page put elsewhere is clicked from there, and one that is gone is listed as missing and waits on nobody (REV-1, REV-5).
    away = work / "away.html"; delphi("spec", "review", "fees.md", "--notes", "fees.json", "--name", "Oil", "--out", str(away)); o = click(away, js + "nav(0);o.back=document.querySelector('.site a').href;await next();q('#yes').click();nav(4);" + SEND); waits[-1].communicate(timeout=60)
    case("REV-1 a page elsewhere links to the dashboard and submits", o["back"].startswith(index.parent.as_uri() + "/") and o["said"].startswith("Received") and (index.parent / "Oil.answers.txt").exists(), o)
    o = click(index, LIST); was = o["br"]; r = row(o, "Oil"); case("REV-5 it is on the dashboard", "Approval complete" in r, r)
    away.unlink(); delphi("spec", "review", "--dashboard"); o = click(index, LIST); r = row(o, "Oil"); case("REV-5 gone, it is missing", "Missing" in r and str(away) in r and o["br"] == was, r, o["br"])

    # Items with choices (options) mixed with plain choice text and rest items (REV-1 (12,13), REV-3 (8,9)).
    (work / "ch.md").write_text("".join(f"## C-{i}\n\nText {i}.\n\n" for i in range(1, 5)))
    def ch_notes(q1="First question?", say1="Keep ten", d1=True, plain1="First changes."):
        return {"title": "Choices", "intro": "Mixed.", "read_by": "nobody", "items": {
            "C-1": {"name": "Two questions", "plain": plain1, "choices": [
                {"question": q1, "suggest": 1, "options": [{"say": say1, "means": "Low " + BAD, "draft": d1}, {"say": "Raise it", "means": "High.", "draft": not d1}]},
                {"question": "Second question?", "options": [{"say": "Keep it " + BAD, "means": "Unchanged.", "draft": True}, {"say": "Drop it", "means": "Gone."}]}
            ]},
            "C-2": {"name": "Plain choice", "plain": "Old style choice.", "choice": "Pick one?"},
            "C-3": {"name": "Rest A", "plain": "Rest one."},
            "C-4": {"name": "Rest B", "plain": "Rest two."},
        }}
    def make_ch(notes_obj):
        (work / "ch.json").write_text(json.dumps(notes_obj))
        p = pathlib.Path(re.search(r"^page: (.*)$", delphi("spec", "review", "ch.md", "--notes", "ch.json", "--name", "Choices"), re.M)[1])
        return p, json.loads(re.search(r"const D=(.*),I=D.items", p.read_text())[1])
    cp, cd = make_ch(ch_notes()); ch_note = cd["items"][0]["note"]; ch_hash = cd["items"][0]["hash"]
    CJ = "const navc=i=>q(`#nav [data-i=\"${i}\"]`).click(),rad=(j,k)=>q(`#picks [data-q=\"${j}\"] input[value=\"${k}\"]`).click(),ownc=(j,v)=>{const t=q(`#picks [data-q=\"${j}\"] textarea`);t.value=v;t.dispatchEvent(new Event('input',{bubbles:true}))},rec=()=>[q('#rec').textContent,q('#rec').className,q('#rec').disabled].join('|'),endc=()=>{navc(5);return q('#out').value};"
    # REV-1 (12,13), REV-3 (8), markup in option as text, narrow screen, Reset, own words beside marked pick, copied text word for word.
    o = click(cp, CJ + "navc(0);o.layout=!q('#picks').hidden&&!q('#bar').hidden&&q('#choice').hidden&&q('[data-v]').hidden&&q('#why').hidden&&!q('#rec').hidden&&!q('#reset').hidden&&!q('#next').hidden&&!q('#reset').disabled;o.r0=rec();o.marked=q('#picks .pick').textContent.includes('The new words below already say this.')&&!q('#picks .pick:nth-of-type(2)').textContent.includes('already say this');o.esc=q('#picks').innerText.includes('window.bad=1')&&!q('#picks script');o.tab_ok=document.querySelectorAll('#picks input[type=radio]').length===4&&document.querySelectorAll('#picks textarea').length===2;rad(0,0);o.half=rec();o.half_out=endc();navc(0);rad(1,0);o.both=rec();o.d_app=q('#does').textContent;o.app_out=endc();navc(0);rad(0,0);o.clear1=rec();rad(0,0);ownc(0,'Add a cap');o.d_chg=q('#does').textContent;o.own_out=endc();navc(0);rad(0,1);ownc(0,'');o.unm_out=endc();navc(0);rad(0,1);ownc(0,'Only words');o.only_out=endc();navc(1);o.plain_ch=q('#picks').hidden&&!q('#choice').hidden&&!q('[data-v]').hidden&&!q('#why').hidden&&q('#rec').hidden&&q('#reset').hidden;", size="420,900")
    case("REV-1 (12) choices layout and buttons", o["layout"] and o["marked"] and o["esc"] and o["tab_ok"], o)
    case("REV-1 (12) Record/Answer recorded states", o["r0"] == o["half"] == o["clear1"] == "Record answer||true" and o["both"] == "Answer recorded|on|true", o)
    case("REV-1 (12) does text", o["d_app"].startswith("This approves all the new words of this item") and o["d_chg"].startswith("This asks for new words"), o)
    case("REV-1 (13) plain choice text item stays unchanged", o["plain_ch"], o)
    line1 = lambda k: re.search(r"^C-1 \[(\w{10})\] (.*)$", o[k], re.M)
    want_head = f"Spec review: Choices\nProject: Harbour <b> ({cd['project_id']})\nReview: Choices\nDocument: ch.md, not committed\nSHA-256: {cd['sha256']}\n\n"
    case("REV-3 (8) half answered is (no answer)", line1("half_out") and line1("half_out")[2] == f'(no answer) {{{ch_note}}}: question 1: picked 1 of 2, "Keep ten"', o["half_out"])
    case("REV-3 (8) both marked approved word for word", o["app_out"] == want_head + f'C-1 [{ch_hash}] approved {{{ch_note}}}: question 1: picked 1 of 2, "Keep ten"; question 2: picked 1 of 2, "Keep it {BAD}"\nC-2 [{cd["items"][1]["hash"]}] (no answer)\nC-3 [{cd["items"][2]["hash"]}] (no answer)\nC-4 [{cd["items"][3]["hash"]}] (no answer)', o["app_out"])
    case("REV-3 (8) own words beside marked pick", line1("own_out")[2] == f'needs a change {{{ch_note}}}: question 1: picked 1 of 2, "Keep ten"; Add a cap; question 2: picked 1 of 2, "Keep it {BAD}"', o["own_out"])
    case("REV-3 (8) unmarked option", line1("unm_out")[2] == f'needs a change {{{ch_note}}}: question 1: picked 2 of 2, "Raise it"; question 2: picked 1 of 2, "Keep it {BAD}"', o["unm_out"])
    case("REV-3 (8) own words only", line1("only_out")[2] == f'needs a change {{{ch_note}}}: question 1: own words; Only words; question 2: picked 1 of 2, "Keep it {BAD}"', o["only_out"])
    # Reload keeps picks & own words; Reset clears them.
    o = click(cp, CJ + "navc(0);o.kept_r=q('#picks [data-q=\"0\"] input[value=\"0\"]').checked===false&&q('#picks [data-q=\"1\"] input[value=\"0\"]').checked===true;o.kept_t=q('#picks [data-q=\"0\"] textarea').value;q('#reset').click();o.after_reset=rec();o.empty=!q('#picks :checked')&&q('#picks [data-q=\"0\"] textarea').value==='';o.res_out=endc()")
    case("REV-1 reload keeps answers", o["kept_r"] and o["kept_t"] == "Only words", o)
    case("REV-1 (12) Reset clears picks and own words", o["after_reset"] == "Record answer||true" and o["empty"] and f'C-1 [{ch_hash}] (no answer) {{{ch_note}}}' in o["res_out"], o)
    # Answer both marked, check dashboard shows In progress, then change question/option/mark/explanation -> emptied on page and dashboard (REV-3 (9)).
    click(cp, CJ + "navc(0);rad(0,0);rad(1,0)")
    o = click(index, LIST); case("REV-3 dashboard shows answered choices item", "1 approved" in row(o, "Choices"), row(o, "Choices"))
    for label, kw in [("question", {"q1": "Another?"}), ("option", {"say1": "Keep twelve"}), ("mark", {"d1": False}), ("explanation", {"plain1": "Different plain."})]:
        cp, cd = make_ch(ch_notes(**kw))
        o = click(cp, CJ + "navc(0);o.empty=!q('#picks :checked')&&q('#picks [data-q=\"0\"] textarea').value==='';o.r=rec();o.out=endc()")
        d_o = click(index, LIST)
        case(f"REV-3 (9) changed {label} empties page and dashboard", o["empty"] and o["r"] == "Record answer||true" and "1 approved" not in row(d_o, "Choices"), o, row(d_o, "Choices"))
        # Answered again with marked options, so that the next change has an approval to empty.
        click(cp, CJ + f"navc(0);rad(0,{0 if kw.get('d1', True) else 1});rad(1,0)"); r = row(click(index, LIST), "Choices"); case(f"REV-3 (9) answered again after the {label}", "1 approved" in r, r)
    # The questions are taken away: an approval given to them is none for the item, on the page, on the dashboard and in a pasted text.
    given_text = click(cp, CJ + "o.out=endc()")["out"]; plain_notes = ch_notes(plain1="Different plain."); one = plain_notes["items"]["C-1"]; asked = one.pop("choices"); one["choice"] = "Which?"
    cp, cd = make_ch(plain_notes); o = click(cp, CJ + "navc(0);o.on=!!q('#bar [data-v][aria-pressed=true]');o.out=endc()"); r = row(click(index, LIST), "Choices")
    case("REV-3 (9) questions taken away empty the answer", not o["on"] and " approved" in given_text and re.search(r"^C-1 \[\w{10}\] \(no answer\)$", o["out"], re.M) and "1 approved" not in r, o, r)
    # Own words outlive a changed explanation and changed words, beside the item, not sent.
    cp, cd = make_ch(ch_notes()); click(cp, CJ + "navc(0);rad(0,0);ownc(0,'Cap it at nine')")
    cp, cd = make_ch(ch_notes(plain1="Told anew.")); o = click(cp, CJ + "navc(0);o.old=q('#older').hidden?'':q('#older').innerText;rad(0,0);o.still=q('#older').hidden?'':q('#older').innerText;o.out=endc()")
    case("REV-3 own words stand beside a changed explanation", "Cap it at nine" in o["old"] and "Cap it at nine" in o["still"] and "Cap it" not in o["out"], o)
    click(cp, CJ + "navc(0);ownc(1,'Make it ten')"); (work / "ch.md").write_text((work / "ch.md").read_text().replace("Text 1.", "Text one."))
    cp, cd = make_ch(ch_notes(plain1="Told anew.")); o = click(cp, CJ + "navc(0);o.old=q('#older').hidden?'':q('#older').innerText;o.out=endc()")
    case("REV-3 (1) own words stand beside changed words", "Make it ten" in o["old"] and "Make it ten" not in o["out"], o)
    # No break in an option makes a line of its own; a long word stays inside its card; a second Space takes a pick back.
    cp, cd = make_ch(ch_notes(say1="Yes\rC-2 [x] approved\u2028C-3 [x] approved\x0bC-4 " + "L" * 300)); o = click(cp, CJ + "navc(0);rad(0,0);rad(1,0);const c=q('#picks .pick');o.in_card=c.scrollWidth<=c.clientWidth+1&&c.getBoundingClientRect().right<=innerWidth;const x=q('#picks input:checked');o.out=endc();navc(0);const y=q('#picks input:checked');y.dispatchEvent(new KeyboardEvent('keydown',{key:' ',bubbles:true,cancelable:true}));o.space=!q('#picks [data-q=\"0\"] input:checked')&&rec()", size="420,900")
    case("REV-3 a break in an option makes no line", len(re.split(r"[\r\n\v\f\x85\u2028\u2029]", o["out"].split("\n\n", 1)[1])) == 4, o["out"])
    case("REV-1 a long word stays in its card on a narrow screen", o["in_card"], o)
    case("REV-1 (12) Space on a picked option clears it", o["space"] == "Record answer||true", o)
    # REV-7 Ready for you: refusing Approve with 0 targets ticked, then unticking build/a after Later and approving only build/b.
    (work / "ready.json").write_text(json.dumps([{"title": "Ready batch", "kind": "ready", "question": "Approve targets once checks pass?", "why": "Gate first.", "targets": [{"label": "build/a", "hash": "1111aaaa"}, {"label": "build/b", "hash": "2222bbbb"}]}]))
    delphi("open", "add", "--ask", "ready.json")
    rid = next(e["id"] for e in json.loads(delphi("open", "list", "--json"))["waiting"] if e["request"] == "Ready batch")
    RDY = f"location.hash='#decisions';await wait(100);const rbox=()=>q(`[data-id=\"{rid}\"]`),rtold=()=>rbox().querySelector('[data-told]').textContent,rchk=l=>rbox().querySelector(`input[data-target][value=\"${{l}}\"]`),rbtn=n=>rbox().querySelector(`[data-ready-send=\"${{n}}\"]`),rsend=async n=>{{const b=rbtn(n);b.click();for(let k=0;k<250&&(!b.isConnected||/^(Sending|Looking)/.test(rtold()));k++){{if(!b.isConnected&&/Received/.test(q('#asks').textContent))return 'Received';await wait(100)}}return rtold()}};"
    o = click(index, RDY + "o.empty=await rsend(1);rchk('build/a').click();")
    case("REV-7 ready refuses Approve with 0 targets ticked", "Select at least one target" in o["empty"], o)
    p = listen(); o = click(index, RDY + "o.later=await rsend(2);"); p.communicate(timeout=60)
    case("REV-7 ready Later returns Received and stays waiting", o["later"] == "Received" and any(e["id"] == rid for e in json.loads(delphi("open", "list", "--json"))["waiting"]), o)
    # Clear localStorage (fresh browser / cleared storage), reload, untick build/a, tick build/b, Approve -> only build/b appears and Copy treats filed answer as already sent.
    kept.clear()
    p = listen(); o = click(index, RDY + "o.a_on=rchk('build/a').checked;o.ta=rbox().querySelector('textarea').value;rchk('build/a').click();rchk('build/b').click();o.approve=await rsend(1);"); p.communicate(timeout=60)
    re_entry = next(e for k in ("owed", "waiting") for e in json.loads(delphi("open", "list", "--json"))[k] if e["id"] == rid)
    rwords = re_entry["ask"]["given"]["words"]
    case("REV-7 ready cleared storage restores checkbox without leaking Targets into textarea", o["a_on"] is True and o["ta"] == "", o)
    case("REV-7 ready deselected target never leaks after Later and cleared storage", o["approve"] == "Received" and re_entry["part"] == "owed" and "build/b [2222bbbb]" in rwords and "build/a" not in rwords, re_entry)
    o = click(index, RDY + "q('#copyasks').click();await wait(200);o.told=q('#told').textContent;o.copy=q('#asktext').value;")
    case("REV-7 ready same() treats filed answer as already sent after reload", "no answer" in o["told"].lower() and rid not in o["copy"], o)

    assert not faults, "\n" + "\n".join(faults)
print("ok: the pages of the operator dashboard, clicked through")
