# Delphi

**Delphi helps you do better research, strategy, writing, and people and process work, by remembering what you have decided and learned.** It works inside the AI tool you already use: Claude Code, Copilot CLI or Antigravity.

You keep working as you do now. Delphi adds:

- **A memory you can read.** Decisions in your own words, findings with how sure you are, and the sources behind them: ordinary text files in one folder on your computer. A new session starts with what you decided, and stops to ask when a request goes against it.
- **Twelve specialists,** such as a strategist, a scout, a writer and a red team. Ask for one by name, or let the orchestrator bring in several.
- **Eighty-two skills,** from building an argument to finding your way through a grant's requirements. A session looks one up when the work calls for it.
- **Checks that use no AI.** Is the quote in the source? Is the number? What was never checked?
- **Ways to pass it on.** A page of findings anyone can open, or a bundle that gives a colleague what your organisation knows.

No background service, no account, no server. You do not need to use git.

## Install

You need a Mac and at least one of the three tools. Linux is not supported yet.

1. Download the newest file from [Releases](https://github.com/jessevondoom/delphi/releases) and unpack it.
2. In a terminal, go to that folder and run `./delphi setup`. It shows what it will do and asks once.
3. Open a new session in your AI tool and ask: *Which Delphi roles are on call?*

`delphi setup --check` says what is installed and how to fix what is not. `delphi update` changes to a newer version, `delphi update --back` returns, and `delphi setup --undo` takes it out. Your library stays.

## A first day with it

Say these in a session, in your own words:

| You say | What happens |
| :-- | :-- |
| "From now on, never name a guest in print." | Saved word for word, and followed in later sessions |
| "What do we know about why volunteers leave?" | It searches your library before the web |
| "Ask the red team what is wrong with this plan." | A specialist reads it and attacks it |
| "Make a research package of that for Sam." | A page Sam can open, after you have seen all of it and said yes |

Start a folder's own memory with `delphi project start`.

## What stays yours

Your library is a folder of plain files, `~/Delphi` unless you choose another. Delphi sends nothing by itself. It asks before a package or bundle is made, before a job likely to use much of your weekly allowance, and before it writes a skill. A project marked `--separate` never goes into anything you share. Your AI tool still sends what it reads to its own model, as it does without Delphi.

It cannot stop an agent from doing in a terminal what you let that tool do.

Copilot keeps a session log with the work and its sources in its own home folder, and shows no option against it. Antigravity keeps its conversations, under `~/.gemini`; whether it has an option against that is not checked yet. Claude Code is told to keep none.

## How well does it work?

Early, and measured on small tests:

- In a blind comparison of short essays and memos, AI judges preferred work made with Delphi about two times in three. A person has judged only ten pairs, the one who built it: five for Delphi, four for the plain tool, one even.
- Recorded decisions were followed in every finished test on two large models, late in long sessions too. A small model needed a fix, and still slips with hundreds of decisions.
- Most use so far is in Claude Code. Copilot CLI and Antigravity have had less, and each plugin's README lists what is not proven there.
- An interactive overview is at [`docs/index.html`](https://jessevondoom.github.io/delphi/).

## Upgrading from 0.7

This is a new program under the same name. The background service, terminal interface and desktop app are gone. `delphi setup` offers to copy your old library and only reads it; it does not remove 0.7. The old version is kept on the branch [`archive/0.7`](https://github.com/jessevondoom/delphi/tree/archive/0.7).

## Working on Delphi

Rust, one program, no daemon. `scripts/gate.sh` runs every check. The rules are in [`spec/CORE.md`](spec/CORE.md); see [`CONTRIBUTING.md`](CONTRIBUTING.md). MIT licence.
