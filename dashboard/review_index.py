#!/usr/bin/env python3
"""Make the operator dashboard of a project, index.html, with every spec review in its folder and how far each is; with the Decisions page over the project's open list (REV-7); and file answers a person gave to a review (REV-5). `delphi spec review --dashboard` and `--answers <file>` run it.
Answers go beside their page as <page>.answers.txt. Every page is made again with the header and the look of page.html, so all of them are alike. No network."""
import argparse, base64, contextlib, datetime, fcntl, hashlib, html, json, os, pathlib, re, secrets, subprocess, sys, urllib.parse
sys.dont_write_bytecode = True
ANSWER = re.compile(r"(approved with the rest|approved|needs a change|not sure|\(no answer\))(?: \{([0-9a-f]{6})\})?(?:: |\s*$)")
WORD = {"approved with the rest": "rest", "approved": "approve", "needs a change": "change", "not sure": "unsure", "(no answer)": ""}

# Put in here and not in page.html, since the port and the key are the project's.
BUTTON = """<script data-submit>{const b=document.createElement('button'),c=document.querySelector('#copy'),said=document.querySelector('#said'),out=document.querySelector('#out');let filed=/*FILED*/null;b.className='big';b.id='submit';b.textContent='Submit answers';c.before(b,' ');c.style.cssText='background:var(--bg);color:var(--ink);border-color:var(--line)';
const none=()=>{const no=!filed&&!/\\] (approved|needs a change|not sure)/.test(out.now());if(no)said.textContent='You have not answered anything yet.';return no};
b.onclick=async()=>{if(none())return;b.disabled=true;said.textContent='Sending.';
// A session that has just taken an answer needs a moment before it waits again.
for(const end=Date.now()+20000;;){if(none())break;const body=out.now();try{const r=await fetch(/*TO*/null,{method:'POST',body});const t=await r.text();if(r.ok)filed=true;said.textContent=!r.ok?t:'Received. Your answers are filed.'+(out.now()===body?'':' You have changed something since, so submit again.');break}catch(e){if(Date.now()>end){said.textContent='No waiting session could be reached. Your answers are kept here: copy them and paste them into the session, or submit again later.';break}said.textContent='Looking for a waiting session.';await new Promise(r=>setTimeout(r,2000))}}b.disabled=false}}</script>"""

class Stop(Exception):
    """Why the script ends, and with which exit code: 1, what was given does not fit; 2, it could not run; 3, the time was up."""
    def __init__(self, code, why): super().__init__(why); self.code = code

def run(main):
    try: main()
    except Stop as e: print(e, file=sys.stderr); sys.exit(e.code)
    except Exception as e: print(f"{type(e).__name__}: {e}", file=sys.stderr); sys.exit(2)

def options(doc):
    p = argparse.ArgumentParser(description=doc, allow_abbrev=False)
    p.add_argument("--folder", type=pathlib.Path, required=True, help="the project's reviews/")
    p.add_argument("--keys", type=pathlib.Path, required=True, help="the file that holds the project's port and key")
    p.add_argument("--project", required=True, help="the project's id"); p.add_argument("--project-name", required=True); p.add_argument("--git", default="", help="the git to run, if there is one")
    return p

def arguments(p):
    """The options, and what `delphi` hands over on standard input for this run: `list`, what the open list holds for the Decisions page, `sites`, what is on offer below it, `brand`, the one in the settings or what is wrong with it, and `mark`, which tells that list from a later one."""
    a = p.parse_args(); a.given = json.load(sys.stdin)
    # A link to a page of the reviews is a file address, which needs a path from the root.
    a.folder, a.keys = (pathlib.Path(os.path.abspath(x)) for x in (a.folder, a.keys)); return a

@contextlib.contextmanager
def there(a):
    """One window at a time writes the pages of a project."""
    with open(a.keys.with_suffix(".lock"), "w") as f: fcntl.flock(f, fcntl.LOCK_EX); yield

def read(name): return (pathlib.Path(__file__).parent / name).read_text()

def write(path, text, mode=0o644):
    """Whole or not at all."""
    new = path.with_name(f".{path.name}.{os.getpid()}"); new.touch(mode); new.write_text(text); new.replace(path)

safe = lambda x: json.dumps(x, ensure_ascii=False).replace("<", "\\u003c").replace(">", "\\u003e").replace("&", "\\u0026").replace("\u2028", "\\u2028").replace("\u2029", "\\u2029")
PROJECT_ID = re.compile(r"[a-zA-Z0-9_-]{1,64}")

def validate_project_id(project_id):
    """Validate projectId against ^[a-zA-Z0-9_-]{1,64}$ (REV-5)."""
    if not isinstance(project_id, str) or not PROJECT_ID.fullmatch(project_id):
        raise Stop(1, f"invalid project id {project_id!r}: must match ^[a-zA-Z0-9_-]{{1,64}}$")
    return project_id

def fill(text, marks):
    """Each mark replaced once, in one go: a mark that stands in what is put in stays as it is."""
    for m in marks: assert m in text, m
    return re.sub("|".join(map(re.escape, marks)), lambda m: marks[m[0]], text)

def fit(a):
    """No page is made while the brand in the settings cannot be used (REV-4)."""
    if a.given.get("brand_fault"): raise Stop(2, a.given["brand_fault"])

def pictured(brand):
    """A brand with its pictures in it, so that a page needs no other file."""
    data = lambda p: f"data:{p['kind']};base64," + base64.b64encode(pathlib.Path(p["file"]).read_bytes()).decode()
    return {**brand, **{s: {k: data(v) if k == "logo" else v for k, v in brand[s].items()} for s in ("light", "dark") if s in brand}}

def branded(text, brand):
    """page.html or index_page.html with a brand's looks and names in place of its own (REV-4); what it leaves out stays."""
    if not brand: return text
    light, dark = brand.get("light", {}), brand.get("dark", {}); e = html.escape
    for k in {*light, *dark} - {"logo"}: text = re.sub(rf"--{k}:light-dark\((#\w+),(#\w+)\)", lambda m: f"--{k}:light-dark({light.get(k, m[1])},{dark.get(k, m[2])})", text)
    for k in ("font", "display", "mono"):
        if k in brand: text = re.sub(rf'--{k}:"[^"]*"', lambda _: f'--{k}:"{brand[k]}"', text)
    day, night = light.get("logo") or dark.get("logo"), dark.get("logo") or light.get("logo")
    logo = f'<picture><source media="(prefers-color-scheme:dark)" srcset="{night}"><img src="{day}" alt="{e(brand["name"])}" style="display:block;height:28px;max-width:220px"></picture>' if day else f'<b>{e(brand["name"])}</b>'
    text = re.sub(r'(<a class="home"[^>]*>).*?(</a>)', lambda m: m[1] + logo + m[2], text, flags=re.S)
    title = e(brand.get("title") or "Operator dashboard")
    text = text.replace("Operator dashboard", title)
    if brand.get("title"):
        text = text.replace("<title>Spec review: <!--PROJECT--></title>", f"<title><!--PROJECT--> — {title}</title>")
    return text

def data_of(page):
    """What a page of a spec review holds; None when it is another page."""
    text = page.read_text(); at = text.find("\nconst D=")
    try: d = json.JSONDecoder().raw_decode(text, at + 9)[0] if at >= 0 else None
    except ValueError: return None
    return d if isinstance(d, dict) and "items" in d else None

def git(a, folder, *args):
    """What git says, as bytes, or None when it fails. No variable points it elsewhere, and it fetches nothing."""
    env = {**{k: v for k, v in os.environ.items() if not k.startswith("GIT_")}, "GIT_NO_LAZY_FETCH": "1", "GIT_TERMINAL_PROMPT": "0"}
    try: r = subprocess.run([a.git, "-C", folder, "-c", "protocol.allow=never", *args], capture_output=True, env=env)
    except OSError as e: raise Stop(2, f"git could not run: {e}")
    return r.stdout if r.returncode == 0 else None

def came_from(a, name, folder, path, to, elsewhere=None):
    """Keep where the text of a review is found again, and its page when that was put elsewhere. They are paths of this computer, so they stay in `.local/`, beside the port and the key."""
    submit(a); d = json.loads(a.keys.read_text()); d.setdefault("documents", {})[name] = [str(folder), path, to]; out = d.setdefault("elsewhere", {}); out.pop(name, None)
    if elsewhere: out[name] = elsewhere
    write(a.keys, json.dumps(d), 0o600)

def changed(a, name, d):
    """Whether the document no longer holds the text the page was made from, or cannot be found."""
    folder, path, to = json.loads(a.keys.read_text()).get("documents", {}).get(name) or ("", "", "")
    if not path: return True
    try: now = git(a, folder, "cat-file", "blob", f"{to}:{path}") if to else (pathlib.Path(folder) / path).read_bytes()
    except (OSError, Stop): return True
    return now is None or hashlib.sha256(now).hexdigest() != d["sha256"]

def submit(a):
    """Where the pages of this project send answers, made once: the port and the key."""
    if not a.keys.exists():
        others = {json.loads(f.read_text())["port"] for f in a.keys.parent.glob("*.json")}; port = 47000 + int(hashlib.sha256(str(a.keys).encode()).hexdigest(), 16) % 1000
        while port in others: port += 1
        write(a.keys, json.dumps({"port": port, "key": secrets.token_hex(16)}), 0o600)
    d = json.loads(a.keys.read_text()); return d["port"], d["key"]

def answers(text, items):
    """What a text says about these items, each with the hash it has now: the answer, by item; the last one holds."""
    out = {}
    for line in text.split("\n"):
        for i in items:
            head = f"{i['id']} [{i['hash']}] "; m = ANSWER.match(line, len(head)) if line.startswith(head) else None
            # An approval with the rest, or an answer to questions, holds only for the note it was given to: such a line names it.
            if m: out[i["id"]] = "" if (WORD[m[1]] == "rest" or m[2] or i.get("choices")) and m[2] != i["note"] else WORD[m[1]]
    return out

def reviews(a):
    """Every spec review of the project whose page is there: the name of its page in the project's folder, the page, and what that holds."""
    return [(p.name, p, d) for p in sorted(a.folder.glob("*.html")) if p.name not in ("index.html", "launcher.html") for d in [data_of(p)] if d] + [(n, p, d) for n, p, d, _ in elsewhere(a) if d]

def elsewhere(a):
    """The reviews whose page `--out` put elsewhere, each with what was kept of it; for a page that is there no more, or holds something else now, no data."""
    out = []
    for n, was in (json.loads(a.keys.read_text()).get("elsewhere", {}) if a.keys.exists() else {}).items():
        p = pathlib.Path(was["page"])
        try: d = data_of(p)
        except (OSError, ValueError): d = None
        out.append((n, p, d if d and (d.get("project_id"), d.get("review"), d.get("path")) == (a.project, was["review"], was["path"]) else None, was))
    return out

def filed(a, name):
    """Where the answers to a review are, wherever its page is."""
    return (a.folder / name).with_suffix(".answers.txt")

def named(a, text):
    """The spec review of this project that a text of answers is for."""
    project = re.findall(r"^Project: .*\(([^()]*)\)\s*$", text, re.M); review = {x.strip() for x in re.findall(r"^Review: (.*)$", text, re.M)}
    if len(review) > 1: raise Stop(1, "the text holds the answers of more than one spec review; give them one at a time")
    found = [(n, d) for n, _, d in reviews(a) if {d["review"]} == review and project and set(project) == {a.project}]
    gone = not found and any(not d and was["review"] in review for _, _, d, was in elsewhere(a))
    if gone and set(project) != {a.project}: raise Stop(1, "the text is of another project: its project does not match this one")
    if gone: raise Stop(1, "the page of that spec review was moved or removed, and its answers cannot be filed to it; make the page again")
    if not found: raise Stop(1, "the text names no spec review of this project")
    return found[0]

def file(a, name, text):
    with open(filed(a, name), "a") as f: f.write(text.strip("\n") + "\n\n")

BADGE_NAME = {"decisions": "Decisions", "reviews": "Spec reviews"}

def set_badge(text, kind, count):
    """Fill an inline waiting-count badge inside a header link; hide it when 0 (REV-5)."""
    label = BADGE_NAME[kind]
    def rep(m):
        attrs = re.sub(r' aria-label="[^"]*"', "", m[1])
        if count:
            return f'<a{attrs} aria-label="{label}, {count} waiting">{m[2]}<span class="badge" data-badge="{kind}" aria-hidden="true">{count}</span></a>'
        return f'<a{attrs}>{m[2]}<span class="badge" data-badge="{kind}" aria-hidden="true" hidden></span></a>'
    return re.sub(rf'<a([^>]*href="index\.html#{kind}"[^>]*)>([^<]*)<span class="badge" data-badge="{kind}"[^>]*>.*?</span></a>', rep, text)

def review_waits(p):
    """Whether a spec review waits on the person from filed answers alone (REV-5)."""
    if p.get("gone"): return False
    keys, given = p["keys"], p["given"]
    all_approved = all(given.get(k) in ("approve", "rest") for k in keys)
    all_answered = all(given.get(k) in ("approve", "rest", "change", "unsure") for k in keys)
    return not all_approved and not all_answered

def decision_waits(q):
    """Whether a question on the Decisions page waits on the operator (REV-7)."""
    if q.get("closed") or not q.get("hash"): return False
    g = q.get("given")
    if not g: return True
    if q.get("kind") == "ready" and g.get("pick"):
        answers = q.get("answers") or []
        idx = g["pick"] - 1
        if 0 <= idx < len(answers) and answers[idx].get("say", "").strip().lower() == "later":
            return True
    return False

def write_launcher(a, brand, style, logo_html):
    """Emit bookmarkable launcher.html alongside index.html (REV-5)."""
    project_id = validate_project_id(a.project)
    dashboard_url = pathlib.Path(os.path.realpath(a.folder / "index.html")).as_uri()
    escaped_url = html.escape(dashboard_url, quote=True)
    logo = re.sub(r'href="[^"]*"', lambda _: f'href="{escaped_url}"', logo_html, count=1)
    text = branded(read("launcher.html"), brand)
    if a.project_name.strip().lower() == (brand or {"name": "Delphi"})["name"].lower():
        text = text.replace('<b class="proj"><!--PROJECT--></b>', "")
    out = fill(text, {
        "/*STYLE*/": style,
        "<!--LOGO-->": logo,
        "<!--PROJECT-->": html.escape(a.project_name),
        "<!--DASHBOARD_URL-->": escaped_url,
        "/*PROJECT_ID*/null": safe(project_id),
        "/*DASHBOARD_URL_JSON*/null": safe(dashboard_url),
    })
    write(a.folder / "launcher.html", out)
    return a.folder / "launcher.html"

def dashboard(a):
    fit(a); validate_project_id(a.project); port, key = submit(a); to = json.dumps(f"http://127.0.0.1:{port}/?key={key}"); pages = []; found = []; brand = a.given["brand"] and pictured(a.given["brand"])
    decisions_count = sum(1 for q in a.given["list"] if decision_waits(q))
    for n, p, d in reviews(a):
        said = filed(a, n); given = answers(said.read_text(), d["items"]) if said.exists() else {}; inside = p.parent == a.folder
        entry = {"file": urllib.parse.quote(p.name) if inside else p.as_uri(), **{k: d[k] for k in ("title", "intro", "path", "commit", "made")}, "keys": [f"{i['id']}@{i['hash']}" for i in d["items"]], "notes": [i["note"] for i in d["items"]], "choices": [bool(i.get("choices")) for i in d["items"]], "changed": changed(a, n, d),
                 "stores": ["spec-review:" + d["store"]], "given": {f"{i['id']}@{i['hash']}": given[i["id"]] for i in d["items"] if i["id"] in given}}
        pages.append(entry); found.append((n, p, d, said.exists(), inside))
    reviews_count = sum(1 for p in pages if review_waits(p))
    def look(brand):
        text = branded(read("page.html"), brand)
        proj = html.escape(a.project_name)
        # The logo already says the project name in the header; <title> always includes it (REV-5).
        if a.project_name.strip().lower() == (brand or {"name": "Delphi"})["name"].lower():
            text = text.replace('<b class="proj"><!--PROJECT--></b>', "")
        text = text.replace("<!--PROJECT-->", proj)
        return set_badge(set_badge(text, "decisions", decisions_count), "reviews", reviews_count)
    for n, p, d, has_filed, inside in found:
        active_brand = d.get("brand") or brand
        bt = safe((active_brand or {}).get("title") or None)
        button = fill(BUTTON, {"/*FILED*/null": json.dumps(has_filed), "/*TO*/null": to}); new = fill(look(active_brand), {"/*DATA*/null": safe(d), "/*BRAND_TITLE*/null": bt, "</body></html>": button + "</body></html>"})
        # A page elsewhere finds the dashboard by its whole address.
        if not inside: new = new.replace('href="index.html', f'href="{html.escape((a.folder / "index.html").as_uri())}')
        try:
            if new != p.read_text(): write(p, new)
        except OSError:
            if inside: raise
    pages += [{**{k: was[k] for k in ("title", "path", "commit", "made")}, "gone": was["page"]} for _, _, d, was in elsewhere(a) if not d]
    pages.sort(key=lambda p: p["made"], reverse=True)
    status_raw = a.given.get("status")
    if isinstance(status_raw, dict):
        status = {**status_raw}
    else:
        facts = {"built": "unknown", "on_main": "unknown", "installed": "unknown", "tried_live": "unknown", "unread": {"state": "unknown", "reason": "unreadable"}}
        status = {**facts, "hash": hashlib.sha256(json.dumps(facts, separators=(",", ":")).encode()).hexdigest()}
    status.setdefault("generated_at", datetime.datetime.now().astimezone().isoformat(timespec="seconds"))
    own = look(brand); style, header = re.search(r"<style>(.*?)</style>", own, re.S)[1], re.search(r"<header>.*?</header>", own, re.S)[0].replace(' aria-current="page"', "")
    logo_html = re.search(r'<a class="home"[^>]*>.*?</a>', header, re.S)[0]
    write(a.folder / "index.html", fill(branded(read("index_page.html"), brand), {"/*STYLE*/": style, "<!--HEADER-->": header, "<!--PROJECT-->": html.escape(a.project_name), "/*PAGES*/null": safe(pages), "/*ASKS*/null": safe(a.given["list"]), "/*SITES*/null": safe(a.given["sites"]), "/*STATUS*/null": safe(status), "/*TO*/null": to, "/*PROJECT*/null": safe(a.project_name), "/*PROJECT_ID*/null": safe(a.project), "<!--LIST-->": html.escape(a.given["mark"])}))
    write_launcher(a, brand, style, logo_html)
    return a.folder / "index.html"

def main():
    p = options(__doc__); p.add_argument("--file", action="store_true", help="file the text on standard input first"); a = arguments(p)
    with there(a):
        if a.file:
            text = a.given["text"]; name, d = named(a, text); now = answers(text, d["items"])
            file(a, name, text); late = changed(a, name, d); c = lambda *kinds: sum(v in kinds for v in now.values()); given = c("approve", "rest", "change", "unsure"); n = len(d["items"]); rest = f" ({c('rest')} with the rest)" if c("rest") else ""
            said = (f"for the spec review {d['review']}: {given} of its {n} items are answered in {'the words of the page as last made' if late else 'their present words'}: {c('approve', 'rest')} approved{rest}, {c('change')} need a change, {c('unsure')} not sure; no answer: {n - given}"
                  + (". The document has changed since this page was made, or cannot be found: make the page again before you act on these answers." if late else ""))
        # The answers are on file by now: a dashboard that cannot be made is said apart.
        try: index = dashboard(a)
        except (OSError, Stop) as e:
            if not a.file: raise
            print(f"{said}; the operator dashboard was not made: {e}"); return
        if a.file: print(said)
        n = len(reviews(a)) + sum(not d for _, _, d, _ in elsewhere(a)); print(f"{n} spec review{'' if n == 1 else 's'}\ndashboard: {index}")

if __name__ == "__main__": run(main)
