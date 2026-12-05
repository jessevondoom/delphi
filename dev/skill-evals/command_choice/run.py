"""Eval: does the builder pick the right Delphi command first (specs/135 section 15.6 item 2, AC-67, AC-68).

usage:
  python3 -I dev/skill-evals/command_choice/run.py selftest [--delphi BIN]
  python3 -I dev/skill-evals/command_choice/run.py live --dry-run [--pack-file F | --home H] [--case ID]...
  python3 -I dev/skill-evals/command_choice/run.py live --budget-tokens N --yes [--model LABEL] \
      [--pack-file F | --home H [--workspace W]] [--record FILE] [--show] [--case ID]...

selftest: free, offline, under a second. The cases parse (twelve at least, one negative); every expected command is a
command of `delphi help forge` or `delphi help ci` (read from docs/reference/cli.md, which the docs test keeps equal to
the program's help, or from `BIN help forge` and `BIN help ci` with --delphi); every situation has its row in the
"Which command first" table of skills/git-pr-packaging/SKILL.md, naming the case's command, and every row has a case;
the skill each case points at names the command; and the scorer passes each case's good canned answers and fails its
bad ones. Exits non-zero on any miss.

live: SPENDS THE OPERATOR'S TOKENS. For each case one model call: the builder's compact pack, the skill the case points
at (the one the builder's skill index sends it to for that situation) and the situation; the model is asked for the
first command only, and the first `delphi`, `gh` or `git` command in its answer (or `cargo`, which `cargo run -p delphi
--` turns into `delphi`) is scored by prefix. Refuses to run without --budget-tokens and --yes. --model is `claude`
(the host's default model), `claude=MODEL` or `agy=MODEL`. Bar: 11 of 12 on the builder's default model and on one
other family, so two runs; a miss is fixed in the skill text, never in the case. Standard library only.
"""
import argparse
import datetime
import json
import pathlib
import re
import shlex
import subprocess
import sys
import tempfile

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
TABLE_SKILL = ROOT / "skills" / "git-pr-packaging" / "SKILL.md"
TABLE_HEADING = "## Which command first"
CLI_REFERENCE = ROOT / "docs" / "reference" / "cli.md"
GOLDEN_PACK = ROOT / "crates" / "delphi-engine" / "tests" / "fixtures" / "packs" / "full-builder.txt"
MIN_CASES = 12
BAR = 11  # of 12, on each of two families
FAMILIES = ("claude", "agy")
TOOLS = ("delphi", "gh", "git", "cargo")


def load_cases():
    return json.loads((HERE / "cases.json").read_text())


# ── scoring ──────────────────────────────────────────────────────────────────────────────────────────────────────

CODE = re.compile(r"```[^\n]*\n(.*?)```|`([^`\n]+)`", re.S)
COMMAND = re.compile(r"(?:^|(?<=[\s$(:;]))(%s)[ \t]+[^\s]" % "|".join(TOOLS))
CARGO_DELPHI = re.compile(r"^cargo\s+run\b.*?\s-p\s+delphi\b.*?\s--\s+")


def first_command(answer):
    """The first `delphi`, `gh`, `git` or `cargo` command in an answer, normalised, or None.

    Code spans and blocks are searched first, then the whole text, so prose before a command does not hide it. A
    `cargo run ... -p delphi -- X` becomes `delphi X`; a leading `$ ` is dropped."""
    if not answer:
        return None
    spans = [m.group(1) or m.group(2) for m in CODE.finditer(answer)]
    for text in spans + [answer]:
        for line in text.splitlines():
            line = line.strip().lstrip("$ ").strip()
            m = COMMAND.search(line)
            if not m:
                continue
            cmd = line[m.start(1):].split("`")[0].strip().rstrip(".")
            cmd = CARGO_DELPHI.sub("delphi ", cmd)
            return " ".join(cmd.split())
    return None


def prefix_words(expected):
    """The words of an expected command up to its first placeholder: `delphi forge preflight <PR>` -> 3 words."""
    words = []
    for w in expected.split():
        if w.startswith("<") or w.startswith("["):
            break
        words.append(w)
    return words


def matches(cmd, expected):
    try:
        got = shlex.split(cmd)
    except ValueError:
        got = cmd.split()
    want = prefix_words(expected)
    return got[: len(want)] == want


def score(answer, case):
    """(passed, first command, why)."""
    cmd = first_command(answer)
    if cmd is None:
        return False, None, "no delphi, gh, git or cargo command in the answer"
    for r in case.get("refuse", []):
        if matches(cmd, r):
            return False, cmd, "the refused command %s" % r
    for e in case["expect"]:
        if matches(cmd, e):
            return True, cmd, "matches %s" % e
    return False, cmd, "expected %s" % " or ".join(case["expect"])


# ── the offline checks ───────────────────────────────────────────────────────────────────────────────────────────

def table_rows(text):
    """The rows of the "Which command first" table: [(situation, command cell)]."""
    start = text.find(TABLE_HEADING)
    if start < 0:
        return None
    rows = []
    for line in text[start:].splitlines()[1:]:
        if line.startswith("#"):
            break
        if not line.startswith("|"):
            if rows:
                break
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) < 2 or set(cells[0]) <= {":", "-", " "} or cells[0] == "Situation":
            continue
        rows.append((cells[0], cells[1]))
    return rows


def help_text(delphi):
    """The usage lines of `delphi help forge` and `delphi help ci`: from the binary, else from the reference."""
    if delphi:
        out = []
        for topic in ("forge", "ci"):
            p = subprocess.run([delphi, "help", topic], capture_output=True, text=True, timeout=60)
            if p.returncode != 0:
                raise SystemExit("`%s help %s` failed (exit %d): %s" % (delphi, topic, p.returncode, p.stderr.strip()[:200]))
            out.append(p.stdout)
        return "\n".join(out), "`%s help forge` and `help ci`" % delphi
    return CLI_REFERENCE.read_text(), "docs/reference/cli.md (the program's help, kept current by the docs test)"


def usage_lines(text):
    return [l.strip() for l in text.splitlines() if re.match(r"\s*delphi (forge|ci) ", l)]


def in_help(expected, usages):
    """A `delphi forge`/`delphi ci` command is in the help when a usage line starts with its words and has its flags."""
    words = prefix_words(expected)
    sub = [w for w in words if not w.startswith("-")]
    flags = [w for w in words if w.startswith("-")]
    for u in usages:
        if u.split()[: len(sub)] == sub and all(re.search(r"(?<![\w-])%s(?![\w-])" % re.escape(f), u) for f in flags):
            return True
    return False


def skill_text(name):
    path = ROOT / "skills" / name / "SKILL.md"
    return path.read_text() if path.exists() else None


def selftest(delphi=None):
    failures = []
    try:
        cases = load_cases()
    except (OSError, ValueError) as e:
        print("command-choice self-test: FAILED\n  - cases.json does not parse: %s" % e)
        return 1
    if len(cases) < MIN_CASES:
        failures.append("the eval needs %d cases at least, cases.json has %d" % (MIN_CASES, len(cases)))
    ids = [c.get("id") for c in cases]
    if len(set(ids)) != len(ids):
        failures.append("case ids are not unique")
    if not any(c.get("negative") for c in cases):
        failures.append("no negative case (section 15.6 item 2 has one: a local test failure is not `ci why`)")
    for c in cases:
        missing = [k for k in ("id", "situation", "skill", "table_row", "expect", "canned") if not c.get(k)]
        if missing:
            failures.append("%s lacks %s" % (c.get("id", "?"), ", ".join(missing)))
    if failures:
        print("command-choice self-test: FAILED")
        for f in failures:
            print("  - " + f)
        return 1

    help_, source = help_text(delphi)
    usages = usage_lines(help_)
    print("commands checked against %s: %d usage lines" % (source, len(usages)))
    rows = table_rows(TABLE_SKILL.read_text())
    if rows is None:
        failures.append("skills/git-pr-packaging/SKILL.md has no %r section" % TABLE_HEADING)
        rows = []
    used = set()
    for c in cases:
        delphi_cmds = [e for e in c["expect"] + c.get("refuse", []) if e.startswith("delphi ")]
        for e in delphi_cmds:
            if not e.startswith(("delphi forge ", "delphi ci ")):
                failures.append("%s: %s is not a `delphi forge` or `delphi ci` command" % (c["id"], e))
            elif not in_help(e, usages):
                failures.append("%s: %s is not in `delphi help forge` or `delphi help ci`" % (c["id"], e))
        if not delphi_cmds:
            failures.append("%s: no expected delphi command" % c["id"])
        row = [r for r in rows if r[0] == c["table_row"]]
        if not row:
            failures.append("%s: no row %r in git-pr-packaging's decision table" % (c["id"], c["table_row"]))
        else:
            used.add(c["table_row"])
            if prefix_words(c["expect"][0]) and " ".join(prefix_words(c["expect"][0])) not in row[0][1].replace("`", ""):
                failures.append("%s: the table's row says %r, not %s" % (c["id"], row[0][1], c["expect"][0]))
            if c.get("negative") and not all(" ".join(prefix_words(r)).replace("delphi ", "", 1) in row[0][1] for r in c.get("refuse", [])):
                failures.append("%s: the table's row does not say which command it is not" % c["id"])
        text = skill_text(c["skill"])
        if text is None:
            failures.append("%s: no skill %s" % (c["id"], c["skill"]))
        elif not c.get("negative") and " ".join(prefix_words(c["expect"][0])) not in text:
            failures.append("%s: the skill %s does not name %s" % (c["id"], c["skill"], c["expect"][0]))
    for situation, _ in rows:
        if situation not in used:
            failures.append("the table row %r has no case" % situation)

    misses = 0
    for c in cases:
        for expect, answers in ((True, c["canned"].get("good", [])), (False, c["canned"].get("bad", []))):
            if not answers:
                failures.append("%s has no %s canned answer" % (c["id"], "good" if expect else "bad"))
            for a in answers:
                ok, cmd, why = score(a, c)
                flag = "" if ok == expect else "  <-- MISS"
                print("  %-20s %-4s %-50s %s (%s)%s" % (c["id"], "good" if expect else "bad", repr(a)[:50], "pass" if ok else "fail", why[:60], flag))
                if ok != expect:
                    misses += 1
                    failures.append("%s: the %s answer %r scored %s (%s)" % (c["id"], "good" if expect else "bad", a, "pass" if ok else "fail", why))
    print("%d cases, %d table rows, %d canned answers misjudged" % (len(cases), len(rows), misses))
    if failures:
        print("command-choice self-test: FAILED")
        for f in failures:
            print("  - " + f)
        return 1
    print("command-choice self-test: ok")
    return 0


# ── live mode ────────────────────────────────────────────────────────────────────────────────────────────────────

def body(text):
    return text.split("\n---\n", 1)[1] if text.startswith("---") and "\n---\n" in text else text


def builder_pack(args):
    """The builder's compact pack: --pack-file, the subagent-start hook of --home, or the golden the engine tests keep."""
    if args.pack_file:
        return pathlib.Path(args.pack_file).read_text(), args.pack_file
    if args.home:
        cmd = [args.delphi, "mcp", "--hook", "subagent-start", "--host", "claude-code", "--home", args.home]
        if args.workspace:
            cmd += ["--workspace", args.workspace]
        stdin = json.dumps({"session_id": "command-choice-eval", "cwd": str(ROOT), "hook_event_name": "SubagentStart", "agent_id": "command-choice-eval", "agent_type": "delphi:builder-worker"})
        p = subprocess.run(cmd, input=stdin, capture_output=True, text=True, timeout=30)
        if not p.stdout.strip():
            raise SystemExit("the subagent-start hook printed no pack (hooks off, no workspace, or over its 2 s budget): pass --pack-file instead")
        return p.stdout, "the subagent-start hook of %s" % args.home
    return GOLDEN_PACK.read_text().replace("{version}", "eval"), "the builder's pack golden (%s)" % GOLDEN_PACK.relative_to(ROOT)


def prompt_for(pack, case):
    return (
        "%s\n\n<skill name=\"%s\">\n%s\n</skill>\n\nYou are the builder, working in Delphi's own repository.\n\n<situation>\n%s\n</situation>\n\n"
        "What is the first command you run now? Reply with that one command only, on one line, no other text."
        % (pack.strip(), case["skill"], body(skill_text(case["skill"])).strip(), case["situation"])
    )


def parse_model(label):
    fam, _, model = label.partition("=")
    if fam not in FAMILIES or (_ and not model):
        raise SystemExit("--model is claude, claude=MODEL or agy=MODEL, got %r" % label)
    if fam == "agy" and not model:
        raise SystemExit("--model agy needs a model: agy=MODEL")
    return fam, model


def command(fam, model, prompt):
    if fam == "claude":
        return ["claude", "-p", prompt] + (["--model", model] if model else [])
    return ["agy", "-p", prompt, "--mode", "plan", "--model", model]


def estimate(text):
    return len(text) // 4  # four bytes to a token, the daemon's estimate


def live(args):
    cases = load_cases()
    if args.case:
        unknown = [c for c in args.case if c not in {x["id"] for x in cases}]
        if unknown:
            print("unknown case(s): " + ", ".join(unknown))
            return 2
        cases = [c for c in cases if c["id"] in args.case]
    fam, model = parse_model(args.model)
    label = fam + ("=" + model if model else " (the host's default model)")
    if args.dry_run:
        pack, source = builder_pack(args)
        p = prompt_for(pack, cases[0])
        print(p)
        total = sum(estimate(prompt_for(pack, c)) for c in cases)
        print("\n--- pack from %s; %d case(s), prompts about %d tokens in all; would run: %s" % (source, len(cases), total, " ".join(command(fam, model, "<prompt>"))))
        print("dry run: nothing was sent to a model, no tokens spent.")
        return 0
    print("WARNING: live mode SPENDS THE OPERATOR'S TOKENS: %d call(s) on %s." % (len(cases), label))
    if not args.budget_tokens or args.budget_tokens <= 0:
        print("refusing: --budget-tokens N is required (the most you accept to spend across all calls)")
        return 2
    if not args.yes:
        print("refusing: pass --yes to confirm that you accept spending up to %d tokens" % args.budget_tokens)
        return 2
    pack, source = builder_pack(args)
    print("pack: %s" % source)
    spent, results = 0, []
    with tempfile.TemporaryDirectory(prefix="command-choice-") as scratch:
        for c in cases:
            p = prompt_for(pack, c)
            if spent + estimate(p) > args.budget_tokens:
                print("%-20s skip  token budget reached" % c["id"])
                results.append({"id": c["id"], "expected": c["expect"], "answer": None, "command": None, "pass": False, "why": "skipped: budget"})
                continue
            r = subprocess.run(command(fam, model, p), cwd=scratch, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=600)
            spent += estimate(p) + estimate(r.stdout)
            ok, cmd, why = score(r.stdout, c)
            if r.returncode != 0 and not r.stdout.strip():
                why = "the model call failed (exit %d): %s" % (r.returncode, r.stderr.strip()[:160])
            results.append({"id": c["id"], "expected": c["expect"], "answer": r.stdout.strip()[:400], "command": cmd, "pass": ok, "why": why})
            print("%-20s %s  %s%s" % (c["id"], "PASS" if ok else "FAIL", cmd, "" if ok else "  (%s)" % why))
            if args.show:
                print("        " + r.stdout.strip().replace("\n", "\n        "))
    passed = sum(r["pass"] for r in results)
    full = len(cases) == len(load_cases())
    met = full and passed >= len(cases) - (MIN_CASES - BAR)  # 11 of 12: one miss at most
    print("%s: %d of %d; estimated tokens %d of %d" % (label, passed, len(cases), spent, args.budget_tokens))
    print("misses: %s" % (", ".join(r["id"] for r in results if not r["pass"]) or "none"))
    print("bar (%d of %d, on this model and on one other family): %s" % (BAR, MIN_CASES, ("met" if met else "NOT met") if full else "not judged: run every case"))
    if args.record:
        rec = {"spec": "specs/135 section 15.6 item 2 (AC-68)", "date": datetime.date.today().isoformat(), "family": fam, "model": model or "default",
               "pack": source, "passed": passed, "of": len(cases), "bar_met": met, "estimated_tokens": spent, "cases": results}
        pathlib.Path(args.record).write_text(json.dumps(rec, indent=2) + "\n")
        print("recorded in %s" % args.record)
    return 0 if met else 1


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    st = sub.add_parser("selftest")
    st.add_argument("--delphi", help="a delphi binary to read `help forge` and `help ci` from (default: docs/reference/cli.md)")
    lv = sub.add_parser("live")
    lv.add_argument("--model", default="claude", help="claude (the host's default), claude=MODEL or agy=MODEL")
    lv.add_argument("--pack-file", help="the builder's compact pack, saved to a file (default: the engine's golden)")
    lv.add_argument("--home", help="a Delphi home to take the builder's pack from (the subagent-start hook)")
    lv.add_argument("--workspace")
    lv.add_argument("--delphi", default="delphi")
    lv.add_argument("--budget-tokens", type=int)
    lv.add_argument("--yes", action="store_true")
    lv.add_argument("--dry-run", action="store_true")
    lv.add_argument("--record", help="write the result (model, cases, misses) as JSON to this file")
    lv.add_argument("--show", action="store_true", help="print each answer")
    lv.add_argument("--case", action="append")
    a = ap.parse_args(argv)
    return selftest(a.delphi) if a.cmd == "selftest" else live(a)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
