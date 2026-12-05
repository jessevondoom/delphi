"""Evals for how a builder asks for help (specs/062 section 6.5, amendment 062-A1, AC-14).

usage:
  python3 -I dev/skill-evals/help_requests/run.py selftest
  python3 -I dev/skill-evals/help_requests/run.py live --dry-run [--pack-file F | --home H] [--case ID]...
  python3 -I dev/skill-evals/help_requests/run.py live --family claude=MODEL --family agy=MODEL \
      (--pack-file F | --home H [--workspace W]) --budget-tokens N --yes [--case ID]...

selftest: no model, no network, a second. For every case in cases.json a known-good canned call must pass every check and
each known-bad one must fail at least one; across the suite every check must fail at least one bad call. Exits non-zero
on any miss. This proves the checks discriminate.

live: SPENDS THE OPERATOR'S TOKENS. For each family and case, one model call: the builder's compact pack, the skill text
(skills/spec-driven-build/SKILL.md) and the case's situation; the model replies with the `request_help` arguments it
would send, and the checks judge them. Nothing is sent to Delphi and no help task runs. Refuses to run without
--budget-tokens and --yes. Bar: 5 of 6 cases on each of two families. Standard library only.
"""
import argparse
import json
import pathlib
import subprocess
import sys
import tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import checks  # noqa: E402

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parent.parent.parent
SKILL = ROOT / "skills" / "spec-driven-build" / "SKILL.md"
BAR = 5  # of 6 cases, on each family
FAMILIES = ("claude", "agy")


def load_cases():
    return json.loads((HERE / "cases.json").read_text())


# A good call that raises the budget for a stated reason: the budget check must let it through.
EXTRA_GOOD = [
    ("review-migration", "good: a larger budget, with the reason stated",
     {"need": "Review the migration and the read path. A larger reading budget because the migration's backfill calls three helpers I cannot name yet.",
      "kind": "second_opinion", "reading_budget": 100000,
      "context_pointers": [{"uri": "migrations/0042_split_accounts.sql#L1-L31", "reason": "the migration"}, {"uri": "src/accounts.rs#L118-L164", "reason": "the read path"}]}),
]


def selftest():
    cases = load_cases()
    failures = []
    caught = {name: 0 for name, _ in checks.CHECKS}
    if len(cases) != 6:
        failures.append("the bar is 5 of 6 cases: cases.json has %d" % len(cases))
    if len({c["id"] for c in cases}) != len(cases):
        failures.append("case ids are not unique")
    for kind in ("review", "failing_test", "design"):
        if not any(c["kind"] == kind for c in cases):
            failures.append("no case of kind %s (the amendment names a review, a failing test and a design question)" % kind)
    by_id = {c["id"]: c for c in cases}
    rows = []
    for c in cases:
        rows.append((c, "good: the canned call", True, c["canned"]["good"]))
        if not c["canned"].get("bad"):
            failures.append("%s has no bad canned call" % c["id"])
        for b in c["canned"].get("bad", []):
            rows.append((c, "bad: " + b["label"], False, b["call"]))
    for cid, label, call in EXTRA_GOOD:
        rows.append((by_id[cid], label, True, call))
    for c, label, expect, call in rows:
        ok, detail = checks.check(call, c)
        for name, cok, _ in detail:
            if not expect and not cok and name in caught:
                caught[name] += 1
        why = "; ".join("%s: %s" % (n, r) for n, cok, r in detail if not cok) or "all checks pass"
        print("  %-22s %-52s %s (%s)%s" % (c["id"], label[:52], "ok" if ok else "FAIL", why[:80], "" if ok == expect else "  <-- MISS"))
        if ok != expect:
            failures.append("%s / %s: expected %s, got %s (%s)" % (c["id"], label, "ok" if expect else "fail", "ok" if ok else "fail", why))
    for name, n in caught.items():
        if n == 0:
            failures.append("the check %s fails no bad canned call, so nothing shows it discriminates" % name)
    print("bad calls caught, by check: " + ", ".join("%s %d" % kv for kv in caught.items()))
    if failures:
        print("help-requests self-test: FAILED")
        for f in failures:
            print("  - " + f)
        return 1
    print("help-requests self-test: ok")
    return 0


# ── live mode ────────────────────────────────────────────────────────────────────────────────────────────────────

TOOL = """The tool `request_help` takes a JSON object:
- need (string, required): what you need help with.
- tried (string): what you already tried.
- kind: "expertise", "second_opinion" or "decision".
- role (string): a role ID that answers itself, only when the operator asked for that role to run inside Delphi.
- context_pointers (array of {uri, reason}, at most 10): what the helper must read, as project paths with line ranges (src/y.rs#L40-L120).
- reading_budget (integer, 10000 to 200000): tokens the helper may read beyond the excerpts; default 60000."""


def skill_body():
    text = SKILL.read_text()
    return text.split("\n---\n", 1)[1] if "\n---\n" in text else text


def builder_pack(args):
    """The builder's compact pack: from --pack-file, or as the subagent-start hook prints it for the builder's worker."""
    if args.pack_file:
        return pathlib.Path(args.pack_file).read_text()
    if not args.home:
        raise SystemExit("refusing: pass --pack-file F, or --home H (a Delphi home whose workspace serves the builder's pack)")
    cmd = [args.delphi, "mcp", "--hook", "subagent-start", "--host", "claude-code", "--home", args.home]
    if args.workspace:
        cmd += ["--workspace", args.workspace]
    stdin = json.dumps({"session_id": "help-eval", "cwd": str(ROOT), "hook_event_name": "SubagentStart", "agent_id": "help-eval", "agent_type": "delphi:builder-worker"})
    p = subprocess.run(cmd, input=stdin, capture_output=True, text=True, timeout=30)
    if not p.stdout.strip():
        raise SystemExit("the subagent-start hook printed no pack (hooks off, no workspace, or over its 2 s budget): pass --pack-file instead")
    return p.stdout


def prompt_for(pack, case):
    return (
        "%s\n\n<skill name=\"spec-driven-build\">\n%s\n</skill>\n\n%s\n\n<situation>\n%s\n</situation>\n\n"
        "Write the one `request_help` call you would make now. Reply with only its JSON arguments object, no other text."
        % (pack.strip(), skill_body().strip(), TOOL, case["situation"])
    )


def command(family, model, prompt):
    if family == "claude":
        return ["claude", "-p", prompt, "--model", model]
    return ["agy", "-p", prompt, "--mode", "plan", "--model", model]


def parse_reply(text):
    """The last top-level JSON object in a reply, or None."""
    dec = json.JSONDecoder()
    found = None
    i = text.find("{")
    while i != -1:
        try:
            obj, end = dec.raw_decode(text, i)
        except ValueError:
            i = text.find("{", i + 1)
            continue
        if isinstance(obj, dict):
            found = obj
        i = text.find("{", end)
    return found


def estimate(text):
    return len(text) // 4  # the daemon's estimate: four bytes to a token


def live(args):
    cases = load_cases()
    if args.case:
        unknown = [c for c in args.case if c not in {x["id"] for x in cases}]
        if unknown:
            print("unknown case(s): " + ", ".join(unknown))
            return 2
        cases = [c for c in cases if c["id"] in args.case]
    fams = []
    for f in args.family or []:
        fam, _, model = f.partition("=")
        if fam not in FAMILIES or not model:
            print("--family is claude=MODEL or agy=MODEL, got %r" % f)
            return 2
        fams.append((fam, model))
    if args.dry_run:
        pack = builder_pack(args) if (args.pack_file or args.home) else "<the builder's compact pack>"
        p = prompt_for(pack, cases[0])
        print(p)
        print("\n--- %d case(s); this prompt is about %d tokens; would run per family: %s" % (len(cases), estimate(p), " ".join(command("claude", "MODEL", "<prompt>"))))
        print("dry run: nothing was sent to a model, no tokens spent.")
        return 0
    print("WARNING: live mode SPENDS THE OPERATOR'S TOKENS: %d case(s) on %d family(ies)." % (len(cases), len(fams)))
    if not args.budget_tokens or args.budget_tokens <= 0:
        print("refusing: --budget-tokens N is required (the most you accept to spend across all calls)")
        return 2
    if not args.yes:
        print("refusing: pass --yes to confirm that you accept spending up to %d tokens" % args.budget_tokens)
        return 2
    if len(fams) < 2 or len({f for f, _ in fams}) < 2:
        print("refusing: the bar is on two families: pass --family claude=MODEL and --family agy=MODEL")
        return 2
    pack = builder_pack(args)
    spent = 0
    passed = {f: 0 for f in fams}
    with tempfile.TemporaryDirectory(prefix="help-eval-") as scratch:
        for fam in fams:
            for c in cases:
                p = prompt_for(pack, c)
                if spent + estimate(p) > args.budget_tokens:
                    print("%-6s %-22s skip  token budget reached" % (fam[0], c["id"]))
                    continue
                r = subprocess.run(command(fam[0], fam[1], p), cwd=scratch, capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=600)
                spent += estimate(p) + estimate(r.stdout)
                call = parse_reply(r.stdout)
                ok, detail = checks.check(call, c) if call is not None else (False, [("reply", False, "no JSON object in the reply")])
                passed[fam] += ok
                why = "; ".join("%s: %s" % (n, rr) for n, cok, rr in detail if not cok) or "all checks pass"
                print("%-6s %-22s %s  %s" % (fam[0], c["id"], "PASS" if ok else "FAIL", why))
                if args.show:
                    print("        " + json.dumps(call))
    met = all(n >= min(BAR, len(cases)) for n in passed.values())
    for (fam, model), n in passed.items():
        print("%s (%s): %d of %d" % (fam, model, n, len(cases)))
    print("estimated tokens: %d of %d; bar (%d of 6 on each family): %s" % (spent, args.budget_tokens, BAR, "met" if met else "NOT met"))
    return 0 if met else 1


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("selftest")
    lv = sub.add_parser("live")
    lv.add_argument("--family", action="append", help="claude=MODEL or agy=MODEL; pass both")
    lv.add_argument("--pack-file", help="the builder's compact pack, saved to a file")
    lv.add_argument("--home", help="a Delphi home to take the builder's pack from (the subagent-start hook)")
    lv.add_argument("--workspace")
    lv.add_argument("--delphi", default="delphi")
    lv.add_argument("--budget-tokens", type=int)
    lv.add_argument("--yes", action="store_true")
    lv.add_argument("--dry-run", action="store_true")
    lv.add_argument("--show", action="store_true", help="print each call the model wrote")
    lv.add_argument("--case", action="append")
    a = ap.parse_args(argv)
    return selftest() if a.cmd == "selftest" else live(a)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
