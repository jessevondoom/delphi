#!/usr/bin/env python3
"""Copy one host's plugin to a new folder for a trial, with every hook and server entry calling the program being tried by its full path,
never the `delphi` that is installed (HOST-7).

    python3 scripts/scratch_plugin.py <claude-code|copilot|antigravity> <new folder> <path to delphi>
"""
import json, os, shlex, shutil, sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def entries(value, program):
    """Every `command` in a host's file, with `delphi` turned into the program's path."""
    if isinstance(value, list):
        return [entries(v, program) for v in value]
    if not isinstance(value, dict):
        return value
    out = {k: entries(v, program) for k, v in value.items()}
    command = out.get("command")
    if command == "delphi":  # a server: the host starts it itself, with no shell
        out["command"] = program
    elif isinstance(command, str) and command.startswith("delphi "):  # a hook: one shell line
        out["command"] = shlex.quote(program) + command[len("delphi"):]
    return out


def make(host, to, program):
    program = os.path.abspath(program)
    shutil.copytree(os.path.join(ROOT, "plugins", host), to)
    for name in ("hooks/hooks.json", "hooks.json", ".mcp.json", "mcp_config.json"):
        path = os.path.join(to, name)
        if os.path.exists(path):
            with open(path) as f:
                whole = entries(json.load(f), program)
            with open(path, "w") as f:
                json.dump(whole, f, indent=2)
    launcher = os.path.join(to, "mcp-launcher.sh")
    if os.path.exists(launcher):
        with open(launcher) as f:
            text = f.read()
        with open(launcher, "w") as f:
            f.write(text.replace("exec delphi mcp", "exec %s mcp" % shlex.quote(program)))


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    if not (os.path.isfile(sys.argv[3]) and os.access(sys.argv[3], os.X_OK)):
        sys.exit("scratch_plugin: no program at %s" % sys.argv[3])
    make(*sys.argv[1:])
