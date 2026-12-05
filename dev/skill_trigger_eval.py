"""Honing tools for the built-in skills (skills/CATALOG.md).

usage:
  python3 -I dev/skill_trigger_eval.py audit
      Offline checks on the skill descriptions: shape, size, and pairs that read alike.
  python3 -I dev/skill_trigger_eval.py selftest
      Offline, free, under a second: every case in dev/skill-evals/*.json is a well-formed [role, task, skill-or-null] row
      whose skill is on that role's list; the builder cases of spec 106 §14.7 item 4 are there
      (J5); and the prompt, the reply parser and the scorer pass a right canned reply and count each miss of a wrong one.
      Exits non-zero on any fault.
  python3 -I dev/skill_trigger_eval.py trigger <scratch dir> --dry-run [--role ROLE]
  python3 -I dev/skill_trigger_eval.py trigger <scratch dir> --budget-tokens N --yes [--model ID] [--role ROLE] [--record FILE]
      Trigger test. An agent sees only its own role's skills (name and description, the discovery tier of
      specs/001 §3), so for each role one batched call asks a model which skill each task in
      dev/skill-evals/*.json should load, or none (cases.json is direct phrasing; hard.json is indirect
      phrasing, sibling confusions and tasks no skill covers). Prints accuracy and every miss.
      SPENDS THE OPERATOR'S TOKENS: it refuses to run without --budget-tokens and --yes, and refuses when its estimate
      is over the budget. --dry-run prints the prompts and the estimate and spends nothing. --record writes the run's
      rows, its accuracy by role and the estimate as JSON.

The trigger test spends a few small model calls through `agy` (read-only plan mode, run from the scratch dir so it
sees none of the repository). Use a cheap model; the descriptions, not the model, are what is being measured.
"""
import datetime, itertools, json, re, subprocess, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_MODEL = "gemini-3.8-flash-low"
# The estimate of one call: the prompt at four bytes a token, this many tokens out for each task's reply entry, and this
# many for what `agy` adds to every call (its own system prompt and tools; assumed, not measured).
REPLY_TOKENS_PER_TASK = 20
CALL_OVERHEAD_TOKENS = 20_000


def skills():
    out = {}
    for f in sorted((ROOT / "skills").glob("*/SKILL.md")):
        text = f.read_text()
        fm = text.split("\n---\n", 1)[0]
        name = re.search(r"^name: (.+)$", fm, re.M).group(1).strip()
        desc = json.loads(re.search(r"^description: (.+)$", fm, re.M).group(1))
        out[name] = {"description": desc, "bytes": len(text.encode()), "lines": text.count("\n"), "load_when": "\nload_when:" in fm}
    return out


def role_skills():
    out = {}
    for f in sorted((ROOT / "agents").glob("*/AGENT.md")):
        text = f.read_text()
        m = re.search(r"^authorized_skills:\n((?:  - .+\n)+)", text, re.M)
        out[f.parent.name] = [l.strip()[2:] for l in m.group(1).splitlines()] if m else []
    return out


WORDS = re.compile(r"[a-z]{4,}")
STOP = {"with", "that", "this", "from", "when", "into", "uses", "used", "using", "before", "after", "their", "them", "each", "your"}


def audit():
    sk, bad = skills(), 0
    for n, s in sk.items():
        d = s["description"]
        problems = []
        if len(d) > 200:
            problems.append("over 200 characters")
        if not re.search(r"\b(Use|use)\b", d):
            problems.append("no trigger clause (\"Use when …\")")
        if s["lines"] > 500:
            problems.append("body over 500 lines")
        if problems:
            bad += 1
            print(f"[shape] {n}: {', '.join(problems)}")
    total = sum(len(n) + len(s["description"]) for n, s in sk.items()) // 4
    print(f"{len(sk)} skills; discovery tier about {total} tokens in all; largest bodies: " + ", ".join(f"{n} {s['bytes'] // 4}t" for n, s in sorted(sk.items(), key=lambda kv: -kv[1]["bytes"])[:3]))
    # Descriptions that read alike are where a model will pick the wrong skill. Compare only within a role.
    seen = set()
    for role, names in role_skills().items():
        for a, b in itertools.combinations([n for n in names if n in sk], 2):
            ta = {w for w in WORDS.findall(sk[a]["description"].lower()) if w not in STOP}
            tb = {w for w in WORDS.findall(sk[b]["description"].lower()) if w not in STOP}
            j = len(ta & tb) / max(1, len(ta | tb))
            if j >= 0.25 and (a, b) not in seen:
                seen.add((a, b))
                print(f"[similar] {role}: {a} ~ {b} ({j:.2f}): shared {sorted(ta & tb)}")
    # A skill an agent lists but the skill does not authorize (or the reverse) never loads.
    rs = role_skills()
    for n in sk:
        text = (ROOT / "skills" / n / "SKILL.md").read_text().split("\n---\n", 1)[0]
        agents = set(re.findall(r"^  - ([a-z-]+)$", text.split("authorized_agents:")[1].split("input_schema:")[0], re.M))
        listed = {r for r, names in rs.items() if n in names}
        # The three on-demand skills are in no manifest on purpose (ON_DEMAND_SKILLS in crates/delphi/src/lint.rs).
        if n not in ("reading-labels", "work-breakdown-structures", "critical-path-sequencing") and agents != listed:
            bad += 1
            print(f"[roles] {n}: skill authorizes {sorted(agents)}, agents list it for {sorted(listed)}")
    print("audit: " + ("clean" if not bad else f"{bad} issue(s)"))
    return 1 if bad else 0


def parse_reply(text):
    """The `[{"id": n, "skill": "name"}, …]` array in a model's reply, as {id: skill}, or None when there is none."""
    m = re.search(r"\[.*\]", text, re.S)
    if not m:
        return None
    try:
        rows = json.loads(m.group(0))
    except json.JSONDecodeError:
        return None
    if not isinstance(rows, list):
        return None
    return {r["id"]: r["skill"] for r in rows if isinstance(r, dict) and "id" in r and "skill" in r}


def ask(model, scratch, prompt):
    r = subprocess.run(["agy", "-p", prompt, "--mode", "plan", "--model", model], cwd=scratch, capture_output=True, text=True, timeout=600)
    got = parse_reply(r.stdout)
    if got is None:
        raise SystemExit(f"no JSON in reply:\n{r.stdout[-800:]}\n{r.stderr[-400:]}")
    return got


def load_cases():
    return [c for f in sorted((ROOT / "dev/skill-evals").glob("*.json")) for c in json.load(open(f))]


def prompt_for(role, names, sk, mine):
    catalog = "\n".join(f"- {n}: {sk[n]['description']}" for n in names)
    tasks = "\n".join(f"{k + 1}. {c[1]}" for k, c in enumerate(mine))
    return (
        f"You are the {role} agent in a multi-agent engineering team. You may load exactly one of these skills for a task, or none if no skill fits.\n"
        f"Skills:\n{catalog}\n\nFor each task, choose the single best skill by name, or \"none\".\n"
        f"Tasks:\n{tasks}\n\nReply with only a JSON array like [{{\"id\": 1, \"skill\": \"name-or-none\"}}], one entry per task. No other text."
    )


def score(role, mine, got):
    """One role's rows: (role, task, wanted, got); an id the reply does not answer is `?`."""
    return [(role, c[1], c[2] or "none", got.get(k + 1, "?")) for k, c in enumerate(mine)]


def calls(only):
    """(role, its cases, its prompt) for each role that has cases: one model call each."""
    sk, rs, cases = skills(), role_skills(), load_cases()
    for role, names in rs.items():
        if only and role != only:
            continue
        mine = [c for c in cases if c[0] == role]
        if mine:
            yield role, mine, prompt_for(role, names, sk, mine)


def estimate(only):
    return sum(len(p.encode()) // 4 + REPLY_TOKENS_PER_TASK * len(mine) + CALL_OVERHEAD_TOKENS for _, mine, p in calls(only))


def trigger(scratch, model, dry, only, budget=None, yes=False, record=None):
    planned = list(calls(only))
    est = estimate(only)
    how = f"{len(planned)} model call(s), about {est} tokens (prompt bytes / 4, {REPLY_TOKENS_PER_TASK} out a task, {CALL_OVERHEAD_TOKENS} a call for the CLI)"
    if dry:
        for _, _, prompt in planned:
            print(prompt, "\n")
        print(f"estimate: {how}")
        return 0
    if budget is None or not yes:
        print(f"refused: the trigger run spends the operator's tokens ({how}); pass --budget-tokens N and --yes, or --dry-run", file=sys.stderr)
        return 2
    if est > budget:
        print(f"refused: the estimate ({how}) is over --budget-tokens {budget}", file=sys.stderr)
        return 2
    rows = []
    for role, mine, prompt in planned:
        rows += score(role, mine, ask(model, scratch, prompt))
    hits = sum(w == h for _, _, w, h in rows)
    for role, task, want, have in rows:
        if want != have:
            print(f"[miss] {role}: wanted {want}, got {have}: {task}")
    print(f"trigger accuracy ({model}): {hits}/{len(rows)}")
    if record:
        by_role = {}
        for role, _, want, have in rows:
            h, t = by_role.get(role, (0, 0))
            by_role[role] = (h + (want == have), t + 1)
        Path(record).write_text(json.dumps({
            "date": datetime.date.today().isoformat(), "model": model, "estimate_tokens": est, "hits": hits, "total": len(rows),
            "by_role": {r: {"hits": h, "total": t} for r, (h, t) in by_role.items()},
            "rows": [{"role": r, "task": task, "wanted": w, "got": h} for r, task, w, h in rows],
        }, indent=1) + "\n")
    return 0 if hits == len(rows) else 1


# Spec 106 §14.7 item 4 (J5): the builder cases the trigger run must hold. Each is found by what its task names, and must
# expect the skill in the second place, or must not expect the skill in the third.
J5_CASES = [
    (r"\bui/src/", "tui-design", None),
    (r"\bcrates/delphi/src/finisher\.rs\b", None, "tui-design"),
    (r"\bspecs/external/acme\b", "new-project-ci-strategy", None),
    (r"\bthis repository's pull request\b.*\bred\b", "ci-triage", None),
    (r"\bconflict on compiled/", "git-merge-and-conflict-resolution", None),
]


def selftest():
    faults = []
    sk, rs = skills(), role_skills()
    seen = set()
    for f in sorted((ROOT / "dev/skill-evals").glob("*.json")):
        for c in json.load(open(f)):
            if not (isinstance(c, list) and len(c) == 3 and isinstance(c[0], str) and isinstance(c[1], str) and (c[2] is None or isinstance(c[2], str))):
                faults.append(f"{f.name}: not a [role, task, skill-or-null] row: {c!r}")
                continue
            if c[0] not in rs:
                faults.append(f"{f.name}: unknown role {c[0]!r}")
            elif c[2] is not None and c[2] not in rs[c[0]]:
                faults.append(f"{f.name}: {c[2]!r} is not on the {c[0]}'s list: {c[1]}")
            seen.add((c[0], c[1]))
    builder = [c for c in load_cases() if c[0] == "builder"]
    for pattern, want, not_want in J5_CASES:
        found = [c for c in builder if re.search(pattern, c[1])]
        if len(found) != 1:
            faults.append(f"J5: {len(found)} builder case(s) match {pattern!r}, not one")
        elif want and found[0][2] != want:
            faults.append(f"J5: the case matching {pattern!r} expects {found[0][2]}, not {want}")
        elif not_want and found[0][2] == not_want:
            faults.append(f"J5: the case matching {pattern!r} expects {not_want}")
    for name in ("tui-design", "new-project-ci-strategy"):
        if not sk.get(name, {}).get("load_when"):
            faults.append(f"J5: {name} is not a skill with load_when")
    # The prompt lists every skill on the role's list and numbers every task; the parser and the scorer count right and wrong.
    role, mine, prompt = next(calls("builder"))
    for n in rs["builder"]:
        if f"- {n}: " not in prompt:
            faults.append(f"the builder's prompt does not list {n}")
    if f"\n{len(mine)}. {mine[-1][1]}\n" not in prompt:
        faults.append("the builder's prompt does not number its last task")
    right = {k + 1: c[2] or "none" for k, c in enumerate(mine)}
    reply = "Here you are:\n```json\n" + json.dumps([{"id": i, "skill": s} for i, s in right.items()]) + "\n```"
    if parse_reply(reply) != right:
        faults.append("parse_reply does not read a fenced reply")
    elif any(w != h for _, _, w, h in score(role, mine, parse_reply(reply))):
        faults.append("a right reply is scored with a miss")
    wrong = dict(right)
    wrong[1] = "tui-design" if right[1] != "tui-design" else "none"
    del wrong[2]
    misses = [h for _, _, w, h in score(role, mine, wrong) if w != h]
    if misses != [wrong[1], "?"]:
        faults.append(f"a reply with one wrong and one missing entry is scored {misses}, not two misses")
    if parse_reply("no array here") is not None or parse_reply("[not json]") is not None:
        faults.append("parse_reply accepts a reply with no JSON array")
    if estimate("builder") <= CALL_OVERHEAD_TOKENS + len(prompt.encode()) // 8:
        faults.append("the estimate of the builder's call does not count its prompt")
    for f_ in faults:
        print(f"[selftest] {f_}")
    print(f"selftest: {len(seen)} distinct cases, {len(builder)} for the builder; " + ("clean" if not faults else f"{len(faults)} fault(s)"))
    return 1 if faults else 0


if __name__ == "__main__":
    a = sys.argv[1:]
    if a[:1] == ["audit"]:
        sys.exit(audit())
    if a[:1] == ["selftest"]:
        sys.exit(selftest())
    if a[:1] == ["trigger"] and len(a) >= 2:
        def opt(k):
            return a[a.index(k) + 1] if k in a and a.index(k) + 1 < len(a) else None
        budget = opt("--budget-tokens")
        if budget is not None and not budget.isdigit():
            sys.exit("--budget-tokens takes a whole number of tokens")
        sys.exit(trigger(a[1], opt("--model") or DEFAULT_MODEL, "--dry-run" in a, opt("--role"), int(budget) if budget else None, "--yes" in a, opt("--record")))
    print(__doc__)
    sys.exit(2)
