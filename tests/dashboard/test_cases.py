"""python3 tests/dashboard/test_cases.py: how the scripts of dashboard/ take a document apart, and the cases the page once got wrong (REV-1, REV-5)."""
import json, pathlib, sys
sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[2] / "dashboard"))
import review_index, spec_review as s

def items(old, new):
    a, b = s.split(old), s.split(new); m = s.moved(a, b)
    return {k: [x for x in s.shown(a.get(k, ""), b.get(k, "")) if x[0] != "="] for k in {**b, **a} if a.get(k) != b.get(k) or k in m}, m
def same(got, want): assert got == want, got

r = "**A-1 (v0) One.** T.\n\n- x\n\n```\n# no heading\n**A-2 (v0) no rule**\n```\n\n"
same(items("**A-1 (later) One.** Old.\n", "**A-1 (later) One.** New.\n")[0], {"A-1": [["-", "Old."], ["+", "New."]]})
same(items("**A-1 (v0) One.** Same.\n", "**A-1 (v1) One.** Same.\n")[0], {"A-1": [["-", "(v0)"], ["+", "(v1)"]]})
assert items("Two.\n\nOne.\n", "One.\n\nTwo.\n")[0]["Opening"]
same(items("Twice.\n\nTwice.\n", "Twice.\n")[0], {"Opening": [["-", "\nTwice."]]})
same(items("- x\n\n**A-1 (v0) One.** T.\n- x\n", "**A-1 (v0) One.** T.\n- x\n")[0], {"Opening": [["-", "- x"]]})
same(items(r + "Old.\n\n## H\n\nEnd.\n", r + "New.\n\n## H\n\nEnd.\n")[0], {"A-1": [["-", "Old."], ["+", "New."]]})  # GOV-5
# A fence of tildes, one inside a list, one with a longer end, and a line that only looks like one.
for f in ("~~~\n# a\n```\n# b\n~~~\n", "- x\n    ```\n# a\n    ```\n", "````\n```\n# a\n````\n", "```x``` is code\n"): same(list(s.split("# T\n" + f + "\n# U\n")), ["T", "U"])
same(list(s.split("a\n# A\n### B\n## C\n# A\n**A-1 (v0) x.**\n**A-1 (v0) y.**\n")), ["Opening", "A", "A > B", "A > C", "A (2)", "A-1", "A-1 (2)"])
# Bold taken off, a space added or a heading one level deeper is still seen.
for a, b in (("**a** b\n", "a b\n"), ("a b\n", "a  b\n"), ("# A\n", "## A\n")): assert any(items(a, b)[0].values()), (a, b)
# The fewest that explain the order; on a tie the later ones.
d = lambda x: {k: k for k in x}
for old, new, want in (("ab", "ba", {"a": "b"}), ("abcd", "dabc", {"d": ""}), ("abcd", "bcda", {"a": "d"}), ("abc", "xacb", {"b": "c"}), ("abcdef", "badcfe", {"a": "b", "c": "d", "e": "f"}), ("abc", "ac", {})): same(s.moved(d(old), d(new)), want)
# A mark that stands in the words put in stays there, and what looks like the end of the data is not taken for it.
same(review_index.fill("[A][B]", {"[A]": "[B]", "[B]": "x"}), "[B]x")
i = [{"id": "A-1", "hash": "0123456789", "note": "aaaaaa"}, {"id": "Fees > (x) [y] ", "hash": "aaaaaaaaaa", "note": "bbbbbb"}]
text = "A-1 [0123456789] approved: yes\u2028A-1 [0123456789] not sure\nA-1 [9999999999] not sure\nFees > (x) [y]  [aaaaaaaaaa] approved with the rest {bbbbbb}: A-1 [0123456789] not sure\n"
same(review_index.answers(text, i), {"A-1": "approve", "Fees > (x) [y] ": "rest"})
same(review_index.answers(text + "A-1 [0123456789] (no answer)\n" + text.replace("{bbbbbb}", "{cccccc}")[60:], i)["Fees > (x) [y] "], "")  # its explanation changed since
# REV-1 (11), REV-3 (9): validation of `choices` and lapsing when note hash differs.
import tempfile
def bad_notes(obj):
    with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
        json.dump(obj, f); f.flush()
        try: s.notes(f.name, ["A-1"]); return ""
        except review_index.Stop as e: assert e.code == 1, e.code; return str(e)
good_opt = {"say": "Yes", "means": "It stays.", "draft": True}
other_opt = {"say": "No", "means": "It goes."}
wrap = lambda c: {"read_by": "nobody", "items": {"A-1": {"name": "One", "plain": "Changes.", "choices": c}}}
for label, c in [
    ("not a list", "oops"),
    ("empty list", []),
    ("no question", [{"options": [good_opt, other_opt]}]),
    ("one option", [{"question": "Q?", "options": [good_opt]}]),
    ("five options", [{"question": "Q?", "options": [good_opt] + [other_opt] * 4}]),
    ("missing say", [{"question": "Q?", "options": [{"means": "m", "draft": True}, other_opt]}]),
    ("missing means", [{"question": "Q?", "options": [{"say": "s", "draft": True}, other_opt]}]),
    ("suggest 0", [{"question": "Q?", "suggest": 0, "options": [good_opt, other_opt]}]),
    ("suggest high", [{"question": "Q?", "suggest": 3, "options": [good_opt, other_opt]}]),
    ("suggest bool", [{"question": "Q?", "suggest": True, "options": [good_opt, other_opt]}]),
    ("no draft", [{"question": "Q?", "options": [other_opt, other_opt]}]),
    ("draft string", [{"question": "Q?", "options": [{"say": "Yes", "means": "m", "draft": "yes"}, other_opt]}]),
]:
    err = bad_notes(wrap(c))
    assert "A-1" in err, (label, err)
# Valid choices pass and stay under "Your choices" before plain items.
with tempfile.NamedTemporaryFile("w", suffix=".json") as f:
    json.dump({"read_by": "nobody", "items": {"A-1": {"name": "One", "plain": "Plain."}, "A-2": {"name": "Two", "plain": "Choice.", "choices": [{"question": "Q?", "suggest": 1, "options": [good_opt, other_opt]}]}}}, f); f.flush()
    _, _, order = s.notes(f.name, ["A-1", "A-2"])
    same(order, ["A-2", "A-1"])
# REV-3 (9): an item with choices lapses in review_index.answers() when its note hash differs or is absent.
ci = [{"id": "A-1", "hash": "0123456789", "note": "abcdef", "choices": [{"question": "Q?", "options": [good_opt, other_opt]}]}, {"id": "A-2", "hash": "1111111111", "note": "222222"}]
same(review_index.answers('A-1 [0123456789] approved {abcdef}: picked 1 of 2, "Yes"\n', ci), {"A-1": "approve"})
same(review_index.answers('A-1 [0123456789] approved {999999}: picked 1 of 2, "Yes"\n', ci), {"A-1": ""})
same(review_index.answers('A-1 [0123456789] approved: picked 1 of 2, "Yes"\n', ci), {"A-1": ""})
same(review_index.answers('A-1 [0123456789] (no answer) {abcdef}: question 1: picked 1 of 2, "Yes"\nA-2 [1111111111] approved\n', ci), {"A-1": "", "A-2": "approve"})
# An approval given to questions is none once the item asks none, and none for another explanation.
same(review_index.answers('A-1 [0123456789] approved {999999}: picked 1 of 2, "Yes"\nA-2 [1111111111] needs a change\n', [{k: v for k, v in ci[0].items() if k != "choices"}, ci[1]]), {"A-1": "", "A-2": "change"})
both = wrap([{"question": "Q?", "options": [good_opt, other_opt]}]); both["items"]["A-1"]["choice"] = "Which?"
assert "A-1" in bad_notes(both), "a note with both kinds of choice"
print("ok: the cases of the dashboard's scripts")
