# Working on Delphi

Delphi is one Rust program and three thin plugins. Nothing runs in the background.

## Before you build

1. **The rule comes first.** [`spec/CORE.md`](spec/CORE.md) says what Delphi does. New behaviour needs its rule on `main` before its code. Open a pull request with only the wording; the maintainer approves it. Fixing code so that it does what a rule already says needs no new rule.
2. **Look for a simpler way.** We leave out anything that adds steps without helping the person using it, and guards that whoever they are meant to stop can walk round.

## Make a change

You need the Rust version in `rust-toolchain.toml` (rustup fetches it), Python 3 and git. Work on a branch and open a pull request to `main`.

```sh
cargo fetch --locked      # once; the checks then run offline
bash scripts/gate.sh      # every check; it must end "gate: ok"
```

- Do not run `cargo fmt`: the code is not kept in its style.
- After changing a role, a skill or the entry text: `DELPHI_NEXT_BIN=./target/debug/delphi python3 scripts/gen-claude-workers.py` writes the plugins' worker files. Do not edit those by hand.
- After changing a rule: `./target/debug/delphi spec compile --release-dir .` checks the tags.
- Try it in a scratch home: `./target/debug/delphi --home <folder> --library <folder>/library ...`.
- Say in the pull request what you ran, and what you did not.

Some crates came from Delphi 0.7, and their comments name its specs, such as `specs/011`. Those are on the branch [`archive/0.7`](https://github.com/jessevondoom/delphi/tree/archive/0.7).

## Where things are

| To change | Look in |
| :-- | :-- |
| a command | `crates/delphi-next/src/cli.rs`, then the file it calls |
| a role, a skill | `roles/<role>/AGENT.md`, `skills/<name>/SKILL.md` |
| what a session is told | `plugins/ENTRY.txt`, and each plugin's hooks |
| fetching pages, reading documents | `crates/delphi-fetch`, `crates/delphi-docs` |
| bundles and signatures | `crates/delphi-bundle`, `crates/delphi-xenia` |
| a release folder | `scripts/pack.sh` |

What changed for users goes in `CHANGES.md`.
