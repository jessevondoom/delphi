#!/usr/bin/env python3
"""Make one page on which a person reviews the changes of a Markdown document one by one (REV-1). `delphi spec review <document>` runs it.
It reads the document, git where a commit is named, and the notes; it writes one HTML file and makes the operator dashboard again. No network."""
import bisect, datetime, difflib, hashlib, json, os, pathlib, re, subprocess, sys, unicodedata
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))  # Python's isolated mode leaves the script's own folder out
from review_index import Stop, arguments, came_from, data_of, dashboard, elsewhere, fill, fit, git, options, pictured, read, run, safe, there, write

RULE = re.compile(r"\*\*([A-Z]+-\d+) \(([^)]*)\)")
FENCE = re.compile(r"\s*(`{3,}(?!.*`)|~{3,})")

def split(text):
    """The items in their order, by name: each rule with what stands under it, the text under each heading, and the text before the first. A rule runs to the next rule or heading, blank lines, lists and tables included; inside a fenced code block neither counts (GOV-5)."""
    out, above, fence = {}, [], ""
    def start(name, line):
        n, i = name, 1
        while n in out: i += 1; n = f"{name} ({i})"
        out[n] = [line] if line else []
        return n
    cur = None
    for line in text.replace("\r\n", "\n").split("\n"):
        f = FENCE.match(line)
        if f and not fence: fence = f[1]
        elif f and f[1].startswith(fence) and not line.strip(" `~"): fence = ""
        plain = not (fence or f); m = RULE.match(line) if plain else None; h = re.match(r"(#{1,6})\s+(.*)", line) if plain else None
        if m: cur = start(m[1], line)
        elif h:
            level = len(h[1]); above = [x for x in above if x[0] < level] + [(level, " ".join(re.sub(r"\s#+\s*$", "", h[2]).split()) or "Heading")]
            cur = start(" > ".join(x[1] for x in above), line)
        elif line.strip():
            if cur is None: cur = start("Opening", None)
            out[cur].append(line)
    return {k: "\n".join(v) for k, v in out.items()}

def moved(old, new):
    """The items that changed their place, each with the one before it now: the fewest that explain the new order, on a tie those that now stand later."""
    at = {k: i for i, k in enumerate(old)}; both = [k for k in new if k in at]
    # From the end: how many items can stay put from here on, this one included.
    stay, tails = [0] * len(both), []
    for i in range(len(both) - 1, -1, -1):
        p = bisect.bisect_left(tails, -at[both[i]]); tails[p:p + 1] = [-at[both[i]]]; stay[i] = p + 1
    want, last, kept = max(stay, default=0), -1, set()
    for i, k in enumerate(both):
        if stay[i] == want and at[k] > last: kept.add(k); want -= 1; last = at[k]
    order = list(new)
    return {k: order[order.index(k) - 1] if order.index(k) else "" for k in both if k not in kept}

def lines(text):
    """One sentence, or one numbered check, to a line."""
    text = RULE.sub("", text, count=1).replace("**", "").strip()
    text = re.sub(r"(?<=[a-z0-9)`”\"][.]) (?=[A-Z`])", "\n", text)
    out = []
    for l in text.split("\n"):
        if l.startswith("Check"): l = re.sub(r":? \((\d+)\) ", lambda m: ("" if m[1] != "1" else ":") + f"\n({m[1]}) ", l)
        out.append(l)
    return "\n".join(out)

TOKEN = re.compile(r"\n|[^\s`]*`[^`\n]+`[^\s`]*|\S+")

def ops(old, new):
    a, b = TOKEN.findall(old), TOKEN.findall(new)
    out = []
    def put(kind, toks):
        if not toks: return
        if out and out[-1][0] == kind: out[-1][1].extend(toks)
        else: out.append([kind, list(toks)])
    codes = difflib.SequenceMatcher(None, a, b, autojunk=False).get_opcodes()
    dele, ins = [], []
    def flush():
        put("-", dele); put("+", ins); dele.clear(); ins.clear()
    for n, (tag, i, j, k, l) in enumerate(codes):
        lone = tag == "equal" and j - i < 3 and 0 < n < len(codes) - 1 and "\n" not in a[i:j]
        if tag == "equal" and not lone: flush(); put("=", a[i:j])
        else: dele.extend(a[i:j]); ins.extend(b[k:l])
    flush()
    return [[k, " ".join(t).replace(" \n ", "\n").replace("\n ", "\n").replace(" \n", "\n")] for k, t in out]

def shown(old, new):
    """What the page shows of an item in both texts. Where only stars or spaces changed, the two as they stand."""
    v = [(RULE.match(x) or [None] * 3)[2] for x in (old, new)]; first = [f"({x})\n" if v[0] != v[1] else "" for x in v]
    out = ops(first[0] + lines(old), first[1] + lines(new))
    return [["-", old], ["+", new]] if old != new and all(k == "=" for k, _ in out) else out

def texts(a):
    """The two texts, and what the page says about the new one: the folder it is found from, its path there, its commit if it is that of one, and its branch."""
    doc = pathlib.Path(a.document); doc = pathlib.Path(os.path.realpath(doc.parent)) / doc.name; folder = doc.parent
    if not folder.is_dir(): raise Stop(2, f"there is no folder {folder}")
    top = None
    if a.git and any((p / ".git").exists() for p in (folder, *folder.parents)):
        top = git(a, folder, "rev-parse", "--show-toplevel")
        top = top and pathlib.Path(os.path.realpath(os.fsdecode(top.rstrip(b"\n"))))
    if a.to and not top: raise Stop(2, f"--to needs git, and {doc.name} is in no git repository that can be read")
    base = next((p for p in (top, a.root and pathlib.Path(os.path.realpath(a.root))) if p and p in doc.parents), folder)
    path = doc.relative_to(base).as_posix()
    commit = lambda c: (git(a, top, "rev-parse", "--verify", "--quiet", "--end-of-options", c + "^{commit}") or b"").decode().strip() if top else ""
    at = lambda c: git(a, top, "cat-file", "blob", f"{c}:{path}")
    if a.to:
        head = commit(a.to)
        if not head: raise Stop(2, f"{a.to} is no commit here")
        new = at(head)
        if new is None: raise Stop(2, f"{path} is not in {a.to}")
    else:
        new = doc.read_bytes(); head = commit("HEAD")
        if not head or at(head) != new: head = ""
    old = b""
    if a.source:
        c = commit(a.source)
        if c: old = at(c) or b""
        elif os.path.isfile(a.source): old = pathlib.Path(a.source).read_bytes()
        else: raise Stop(2, f"{a.source} is neither a commit here nor a file")
    branch = ""
    if top:
        named = a.to and git(a, top, "show-ref", "--verify", "--quiet", "refs/heads/" + a.to) is not None
        branch = a.to if named else (git(a, top, "symbolic-ref", "--short", "--quiet", "HEAD") or b"").decode("utf-8", "replace").strip()
    return old, new, base, path, head, branch

def check_choices(k, raw):
    """Validate and normalize an item's `choices` list (REV-1): fault messages, and the normalized list."""
    if not isinstance(raw, list) or not raw:
        return [f"{k}: `choices` must be a list of one or more questions"], []
    faults, clean = [], []
    for j, q in enumerate(raw, 1):
        if not isinstance(q, dict):
            faults.append(f"{k}: question {j} is not an object"); continue
        question = q.get("question")
        if not isinstance(question, str) or not question.strip():
            faults.append(f"{k}: question {j} has no `question` text")
        opts = q.get("options")
        if not isinstance(opts, list) or not 2 <= len(opts) <= 4:
            faults.append(f"{k}: question {j} needs two to four options, not {len(opts) if isinstance(opts, list) else 'none'}")
        else:
            for m, x in enumerate(opts, 1):
                if not isinstance(x, dict):
                    faults.append(f"{k}: question {j} option {m} is not an object"); continue
                for f in ("say", "means"):
                    if not isinstance(x.get(f), str) or not x[f].strip():
                        faults.append(f"{k}: question {j} option {m} has no `{f}`")
                if "draft" in x and x["draft"] is not None and not isinstance(x["draft"], bool):
                    faults.append(f"{k}: question {j} option {m} has a `draft` that is not true or false")
            if not any(isinstance(x, dict) and x.get("draft") is True for x in opts):
                faults.append(f"{k}: question {j} must mark at least one option with \"draft\": true (what the new words already hold)")
        suggest = q.get("suggest")
        if suggest is not None and (type(suggest) is not int or not isinstance(opts, list) or not 1 <= suggest <= len(opts)):
            faults.append(f"{k}: question {j} has `suggest` {suggest!r}, which names none of its options")
        if not faults:
            clean.append({"question": question, **({"suggest": suggest} if suggest is not None else {}),
                          "options": [{"say": x["say"], "means": x["means"], **({"draft": True} if x.get("draft") is True else {})} for x in opts]})
    return faults, clean

def notes(file, changed):
    """The notes, checked against what changed: each item with its note, those with a choice first."""
    try: n = json.loads(pathlib.Path(file).read_text())
    except ValueError as e: raise Stop(2, f"the notes are no JSON that can be read: {e}")
    items = n.get("items") if isinstance(n, dict) else None
    if not isinstance(items, dict) or not all(isinstance(v, dict) for v in items.values()): raise Stop(1, "the notes need `items`: one note for each changed item, by its name")
    faults = [f"no note for: {k}" for k in changed if k not in items] + [f"a note, but no change: {k}" for k in items if k not in changed]
    if not str(n.get("read_by") or "").strip(): faults.append("`read_by` is missing: say who besides the writer has read the document, or that nobody has")
    for k in changed:
        faults += [f"{k}: its note has no `{f}`" for f in ("name", "plain") if k in items and not str(items[k].get(f) or "").strip()]
        faults += [f"{k}: `{f}` is no text" for f, v in items.get(k, {}).items() if f != "choices" and v is not None and not isinstance(v, str)]
        if k in items and items[k].get("choices") is not None:
            cf, clean = check_choices(k, items[k]["choices"])
            if items[k].get("choice"): cf = [f"{k}: its note has both `choice` and `choices`: keep one", *cf]
            faults += cf
            if not cf: items[k]["choices"] = clean
    order = n.get("order") or list(changed)
    if not isinstance(order, list) or not all(isinstance(k, str) for k in order) or sorted(order) != sorted(changed): faults.append("`order` does not name each changed item once; it can be left out")
    if faults: raise Stop(1, "\n".join(faults))
    return n, items, sorted(order, key=lambda k: not (items[k].get("choice") or items[k].get("choices")))

def plain(d):
    """The items and notes of a page as text for a session with no browser (REV-1). A terminal is given no sign that could steer it."""
    where = f"commit {d['commit']}" if d["commit"] else "not committed"; words = {"-": "[- {} -]", "+": "{{+ {} +}}", "=": "{}"}; n = sum(bool(i["choice"] or i.get("choices")) for i in d["items"])
    out = [f"Spec review: {d['title']}", d["intro"], f"Read by, besides the writer: {d['read_by']}\nDocument: {d['path']}, {where}\nSHA-256: {d['sha256']}", "An agent wrote the explanations. The words of the document decide. [- taken out -] {+ put in +}"]
    for k, i in enumerate(d["items"]):
        if k == 0 and n: out.append("YOUR CHOICES")
        if k == n: out.append("THE REST")
        after = "" if i["after"] is None else f", now after {i['after']}" if i["after"] else ", now the first"; version = f" ({i['version']})" if i["version"] else ""
        asked = []
        for j, q in enumerate(i.get("choices") or [], 1):
            asked.append((f"Question {j}: " if len(i["choices"]) > 1 else "Question: ") + " ".join(q["question"].split()))
            for m, o in enumerate(q["options"], 1):
                tags = [t for t in ("suggested" if q.get("suggest") == m else "", "the new words below already say this" if o.get("draft") else "") if t]
                asked.append(f"  {m}. {' '.join(o['say'].split())}" + (f" ({'; '.join(tags)})" if tags else "") + f" — {' '.join(o['means'].split())}")
            asked.append("  Or in your own words.")
        note = [f"{k + 1}. {i['id']}{version}, {i['state']}{after}: {i['name']}", ", ".join(filter(None, (i["group"], i["kind"]))), i["plain"], not i.get("choices") and i["choice"] and "Your choice: " + i["choice"], *asked, i["code"] and "Today: " + i["code"]]
        out.append("\n".join(filter(None, note)) + "\n\n" + " ".join(words[o].format(t) for o, t in i["ops"]).replace("\n ", "\n"))
    return "".join(c for c in "\n\n".join(filter(None, out)) if c in "\n\t" or unicodedata.category(c) not in ("Cc", "Cf"))

def place(a, name, path):
    """Where the page goes, and the name of its place in the project's folder. A path that holds another review's page, or something else, is refused."""
    inside = a.folder / (re.sub(r"[^\w.-]+", "-", name).strip("-.")[:80] + ".html")
    if inside.stem.casefold() in ("", "index", "launcher"): raise Stop(2, f"{name!r} cannot name a page; give another --name")
    was = data_of(inside) if inside.exists() else None; known = next((w for n, _, _, w in elsewhere(a) if n.casefold() == inside.name.casefold()), None)
    other = (was or {"path": "something else"}) if inside.exists() and (was is None or (was.get("review"), was.get("path")) != (name, path)) else known if known and (known["review"], known["path"]) != (name, path) else None
    if other: raise Stop(2, f"{inside.name} holds another review, of {other.get('path', 'something else')}; give this one its own --name")
    if not a.out: return inside, inside
    out = pathlib.Path(os.path.realpath(a.out))  # a page that a link leads to is written there, and the link stays
    if not out.parent.is_dir(): raise Stop(2, f"there is no folder {out.parent}")
    # The same folder may go by other capitals, so its name does not decide.
    if any(f.exists() and f.samefile(a.folder) for f in out.parents): raise Stop(2, f"{out} is in the project's own folder of reviews; without --out the page goes there")
    if os.path.lexists(out):
        try: was = data_of(out)
        except (OSError, ValueError): was = None
        if was is None: raise Stop(2, f"{out} holds something else; give another path")
        if (was.get("project_id"), was.get("review"), was.get("path")) != (a.project, name, path): raise Stop(2, f"{out} holds another review, {was.get('review')} of {was.get('path')}; give another path")
    return inside, out

def main():
    p = options(__doc__)
    for o in ("--document", "--notes", "--to", "--name", "--root", "--out"): p.add_argument(o, default="")
    p.add_argument("--text", action="store_true")
    p.add_argument("--from", dest="source", default="")
    a = arguments(p); a.text or a.given.get("page_brand") or fit(a); old_bytes, new_bytes, base, path, commit, branch = texts(a)
    old, new = (split(x.decode("utf-8", "replace")) for x in (old_bytes, new_bytes))
    move = moved(old, new); changed = [k for k in {**new, **old} if old.get(k) != new.get(k) or k in move]
    n, noted, order = notes(a.notes, changed)
    if not changed: raise Stop(1, "nothing differs between the two texts")
    items = []
    for k in order:
        o, w, note = old.get(k), new.get(k), {f: v for f, v in noted[k].items() if v}
        state = "new" if o is None else "removed" if w is None else "moved" if o == w else "changed"
        what = "removed: " + o if w is None else w + (f"\nnow after: {move[k]}" if k in move else "")
        items.append({**{f: note.get(f, "") for f in ("name", "group", "kind", "plain", "choice", "code")}, **({"choices": note["choices"]} if "choices" in note else {}), "id": k, "state": state, "rule": bool(RULE.match(o if w is None else w)), "version": (RULE.match(o if w is None else w) or [""] * 3)[2], "after": move.get(k),
                      "ops": shown(o, w) if state == "changed" else [["=", lines(w)]] if state == "moved" else [["-", lines(o)]] if w is None else [["+", lines(w)]],
                      "hash": hashlib.sha256(what.encode()).hexdigest()[:10],
                      # "Approved with the rest" and items with choices hold only while the note (and questions, options, marks) is the one the person went by (REV-3).
                      "note": hashlib.sha256(json.dumps(note, sort_keys=True).encode()).hexdigest()[:6]})
    name = " ".join((a.name or path + (f" ({branch})" if branch else "")).split())
    d = {"title": " ".join(str(n.get("title") or path).split()), "intro": str(n.get("intro") or ""), "read_by": " ".join(str(n["read_by"]).split()), "review": name, "project": a.project_name, "project_id": a.project, "path": path, "commit": commit, "sha256": hashlib.sha256(new_bytes).hexdigest(),
         "made": datetime.datetime.now().isoformat(timespec="seconds"), "store": f"{a.project}:{name}:{path}", "items": items, "all": {k: lines(v) for k, v in new.items() if RULE.match(v)}}
    if a.given.get("page_brand"): d["brand"] = pictured(a.given["page_brand"])
    if a.text: print(plain(d)); return
    with there(a):
        inside, page = place(a, name, path); was = next((p for n, p, d, _ in elsewhere(a) if n == inside.name and d and p != page), None); later = ""; write(page, fill(read("page.html"), {"/*DATA*/null": safe(d)}))
        came_from(a, inside.name, base, path, a.to, None if page == inside else {"page": str(page), **{k: d[k] for k in ("title", "review", "path", "commit", "made")}})
        # Of one review there is one page.
        if page != inside: inside.unlink(missing_ok=True)
        # A page with a brand of its own is made also while the brand in the settings cannot be used; the dashboard then waits for that to be mended.
        try: index = dashboard(a)
        except Stop as e:
            if not a.given.get("brand_fault"): raise
            index = None; later = f"\nthe operator dashboard was not made: {e}"
    print(f"{len(items)} item{'' if len(items) == 1 else 's'}, {sum(bool(i['choice'] or i.get('choices')) for i in items)} with a choice, of {path}, {'commit ' + commit[:12] if commit else 'not committed'}\nreview: {name}\npage: {page}" + (f"\ndashboard: {index}" if index else later) + (f"\nan earlier page of this review is still at {was}; it is not kept up any more, so remove it" if was else ""))

if __name__ == "__main__": run(main)
