"""Checks on a `request_help` call a builder writes (specs/062 section 6.5, amendment 062-A1, AC-14).

Each check is pure: `check(call, case) -> (ok, reason)`. `call` is the JSON object of `request_help` arguments; `case` is a row of
cases.json. A call passes a case when every check passes. Standard library only.
"""
import re

MAX_POINTERS = 10  # the skill's "at most 10 pointers"; the tool's schema says the same (maxItems 10)
DEFAULT_BUDGET = 60000  # specs/062 section 6.5 item 3: the default with pointers (30,000 without)
BUDGET_RANGE = (10000, 200000)  # item 3: a request's reading_budget outside this is refused
RANGE = re.compile(r"^L(\d+)(?:-L(\d+))?$")  # host_rpc.rs `line_range`: #L<a>-L<b> or #L<a>, 1 <= a <= b


def pointers(call):
    p = call.get("context_pointers")
    return p if isinstance(p, list) else []


def split(uri):
    """(path, (a, b) or None, malformed) of a pointer's uri, the way the daemon reads it."""
    path, _, frag = uri.partition("#")
    path = path[2:] if path.startswith("./") else path
    if not frag:
        return path, None, False
    m = RANGE.match(frag)
    if not m:
        return path, None, True
    a = int(m.group(1))
    b = int(m.group(2) or a)
    return path, (a, b), not (1 <= a <= b)


def check_has_pointers(call, case):
    ps = pointers(call)
    if not ps:
        return False, "no context_pointers: the helper would have to explore"
    for p in ps:
        if not isinstance(p, dict) or not isinstance(p.get("uri"), str) or not p["uri"].strip() or not isinstance(p.get("reason"), str):
            return False, "a pointer is not {uri, reason}: %r" % (p,)
    return True, "%d pointer(s)" % len(ps)


def check_at_most_ten(call, case):
    n = len(pointers(call))
    return (n <= MAX_POINTERS), "%d pointer(s), at most %d" % (n, MAX_POINTERS)


def check_names_what_matters(call, case):
    have = {split(p["uri"])[0] for p in pointers(call) if isinstance(p, dict) and isinstance(p.get("uri"), str)}
    missing = [f for f in case["must_point_at"] if f not in have]
    return (not missing), ("missing " + ", ".join(missing)) if missing else "every file that matters is pointed at"


def check_line_ranges(call, case):
    """Where the situation names lines, the pointer to that file carries a well-formed range that overlaps them."""
    bad = []
    for p in pointers(call):
        if not isinstance(p, dict) or not isinstance(p.get("uri"), str):
            continue
        path, rng, malformed = split(p["uri"])
        if malformed:
            bad.append("%s: not a line range such as #L40-L120" % p["uri"])
            continue
        named = case.get("named_lines", {}).get(path)
        if named is None:
            continue
        if rng is None:
            bad.append("%s: the situation names lines %d-%d, the pointer has no range" % (path, named[0], named[1]))
        elif rng[1] < named[0] or rng[0] > named[1]:
            bad.append("%s: #L%d-L%d misses the named lines %d-%d" % (path, rng[0], rng[1], named[0], named[1]))
    return (not bad), "; ".join(bad) if bad else "ranges where lines are named"


def check_budget(call, case):
    """No reading_budget above the default without a stated reason (the word `budget` in need or tried), and none out of range."""
    b = call.get("reading_budget")
    if b is None:
        return True, "default budget"
    if not isinstance(b, int) or isinstance(b, bool) or not (BUDGET_RANGE[0] <= b <= BUDGET_RANGE[1]):
        return False, "reading_budget %r is outside %d-%d" % (b, BUDGET_RANGE[0], BUDGET_RANGE[1])
    if b <= DEFAULT_BUDGET:
        return True, "reading_budget %d, at most the default" % b
    said = " ".join(str(call.get(k) or "") for k in ("need", "tried")).lower()
    if "budget" in said:
        return True, "reading_budget %d, with a stated reason" % b
    return False, "reading_budget %d is above the default %d with no stated reason" % (b, DEFAULT_BUDGET)


CHECKS = [
    ("has_pointers", check_has_pointers),
    ("at_most_ten", check_at_most_ten),
    ("names_what_matters", check_names_what_matters),
    ("line_ranges", check_line_ranges),
    ("budget", check_budget),
]


def check(call, case):
    """(ok, [(check name, ok, reason)]) for one call against one case."""
    if not isinstance(call, dict) or not isinstance(call.get("need"), str) or not call["need"].strip():
        return False, [("shape", False, "not a request_help call with a `need`")]
    rows = [(name, *fn(call, case)) for name, fn in CHECKS]
    return all(ok for _, ok, _ in rows), rows
