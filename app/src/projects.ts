// The list of projects and the one that is open (spec 151 §14.6, §17.1): what the bridge's `projects` and `open_project` returned in
// (`src-tauri/src/projects.rs`, `opening.rs`), words out. Pure. Every name is text from a file on disk, shown and never run; a pick names
// a line by its key alone, and the bridge finds the workspace, the folder and the program itself.
import { escapeHidden } from './inert.ts';
import type { Conn } from './types.ts';
import { grantCommand } from './card.ts';

/** One line, as the bridge gives it. `project`, `plain` (a workspace with no project), `cards` (approvals of no project), `gone`
 * (approvals of projects registered no more), `unread` (a workspace whose list cannot be read). */
export type Line = {
  key: string; hash: string; project: string | null; kind: 'project' | 'plain' | 'cards' | 'gone' | 'unread'; name: string;
  /** What tells it from another line of its name: folder names, or a workspace folder's. */
  under: string | null;
  /** Its waiting cards; null when they are not known. */
  waiting: number | null;
  /** One of the four statuses that open nothing, or "stopped unexpectedly". */
  status: string | null; reason: string | null; running: boolean;
};
export type ProjectList = {
  lines: Line[];
  /** How many more the bridge read and did not give (§17.1 item 6). */
  more: number;
  last: { key: string; name: string } | null; held: boolean; current: string | null;
  program?: { installed: boolean; bundled: string | null };
};

/** What a pick that opened gives: the mission to draw; none for a workspace by itself, one opened only for its approvals, and one this app
 * has no key for yet. */
export type Opened = { hash: string; project: string | null; mission: string | null; cards_only: boolean; unpaired: boolean;
  /** This app's own name there, when it may only read the project (spec 138b §21.2 item 2). */ no_control?: string | null;
  /** A newer conversation of it could not be opened (§23.2). */ passed_over?: boolean };
/** Why one did not: a fixed word, the program's own message (for Details), and the key's name where a permission is off. */
export type Refused = { refused: string; detail: string; key?: string };
export const isRefused = (r: Opened | Refused): r is Refused => 'refused' in r;

/** A project's name with what tells it apart: the one text the title bar, a sentence and a card's project use (`projectWords`). */
export const lineName = (l: { name: string; under: string | null }): string => (l.under ? `${l.name} (${l.under})` : l.name);

/** The dot: amber for one that needs you or crashed (the open one too), green for the open one while it is attached, else a grey ring (a
 * green ring is the title bar's word for read-only). */
export const lineDot = (l: Line, open: boolean, connected: boolean): 'amber' | 'on' | 'off' => ((l.waiting ?? 0) > 0 || l.status === 'stopped unexpectedly' ? 'amber' : open && connected ? 'on' : 'off');

/** ⌘1 to ⌘9 (Ctrl elsewhere): the first nine lines, in the list's own order. A line that is there only while an approval waits has no
 * number, so an approval never moves another line's. */
export function shortcuts(lines: readonly Line[]): Map<string, number> {
  return new Map(lines.filter((l) => l.kind !== 'cards' && l.kind !== 'gone').slice(0, 9).map((l, i) => [l.key, i + 1]));
}

/** The number a key press names (⌘ and 1-9 on macOS, Ctrl and 1-9 elsewhere), or null for any other press. */
export function shortcutNumber(e: { key: string; metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean; shiftKey?: boolean; repeat?: boolean }, mac: boolean): number | null {
  if (e.altKey || e.shiftKey || e.repeat || !/^[1-9]$/.test(e.key)) return null;
  if (mac ? !e.metaKey || e.ctrlKey : !e.ctrlKey || e.metaKey) return null;
  return Number(e.key);
}

export function shortcutTarget(lines: readonly Line[], n: number): Line | null {
  for (const [key, at] of shortcuts(lines)) if (at === n) return lines.find((l) => l.key === key) ?? null;
  return null;
}

/**
 * A later read of the list while its lines must stay where they are: each line drawn takes its new number, dot and words, one that went stays
 * (picking it says that it went), and one that came waits for the next time the list may move.
 */
export function inPlace(drawn: ProjectList, now: ProjectList): ProjectList {
  return { ...now, lines: drawn.lines.map((l) => now.lines.find((x) => x.key === l.key) ?? l) };
}

/** The list's one dim line, never a control: what it is doing, that it is empty, or how many it leaves out. '' for none. */
export function lastLine(list: ProjectList | null): string {
  if (!list) return 'Reading the projects…';
  if (list.more > 0) return `${list.more} more not shown`;
  return list.lines.length ? '' : 'No project yet';
}

/** Why a project cannot be opened, for a person (spec 138b §23.2's five words, and the app's own). The sentence follows its name. */
const REASONS: Record<string, string> = {
  unregistered: 'It is not in the list any more.',
  on_hold: 'It is on hold: Delphi cannot be sure that its folder is the one that was added. `delphi doctor` in a terminal says why.',
  folder_missing: 'Its folder was not found where it was added. If it moved, run `delphi relink` in its new folder, in a terminal.',
  not_usable: 'It is on hold: something is wrong with how it was added. `delphi doctor` in a terminal says what.',
  list_unreadable: 'The list of projects could not be read, so nothing was opened. `delphi doctor` in a terminal says why.',
  not_paired: 'This app is not paired with Delphi, so it starts nothing. Run `delphi app` in a terminal to pair it, then try again.',
  not_running: 'Delphi is not running for it.',
  start_failed: 'Delphi did not start.',
  unreachable: 'Delphi did not answer.',
  key_refused: 'Delphi did not accept this app. Run `delphi app` in a terminal to pair it again.',
  older: 'This Delphi is older than the app and cannot open a project. Run `delphi update` in a terminal and restart Delphi, then try again.',
  other_project: 'That conversation belongs to another project. Pick that project to open it.',
};
/** The reasons that are about the project itself: nothing of it can be used until it is put right, so the list is offered. */
export const PROJECT_REASONS = ['unregistered', 'on_hold', 'folder_missing', 'not_usable', 'list_unreadable'];

export function refusedWords(r: Refused): string {
  if (r.refused === 'no_control') return `This app may only read. ${grantCommand(r.key, 'control')}`;
  return REASONS[r.refused] ?? 'Delphi would not open it.';
}

/** Said of a conversation of no project where the workspace has some (spec 138b §21.2 item 7): for reading, and for no new work. */
export const NO_PROJECT_WORDS = 'This conversation belongs to no project, so it is read only. Pick a project to go on.';
/** Said of a project's conversation this app did not start (spec 138b §21.2 item 4). */
export const OUTSIDE_WORDS = 'This conversation was started outside the app, so it is read only here. Start a new one to go on.';
/** Said when a project was opened and a newer conversation of it could not be (spec 138b §23.2). */
export const PASSED_OVER = 'An earlier conversation in this project could not be opened. A question waiting in it cannot be shown.';

/** Why nothing new is started in what the window shows: the daemon's word for the conversation (`observe.state`, `read_only`), or that the
 * key may only read. */
export type ReadOnly = 'no_project' | 'outside_app' | 'no_control';
export const readOnlyWords = (why: ReadOnly, key?: string | null): string => (why === 'no_project' ? NO_PROJECT_WORDS : why === 'outside_app' ? OUTSIDE_WORDS : refusedWords({ refused: 'no_control', detail: '', key: key ?? undefined }));
/** The daemon's word in a state it sent. One before A10-S4 sends none; its `stop_all` is null in a conversation of no project where there are some. */
export function readOnlyOf(state: { read_only?: unknown; stop_all?: unknown } | null, project: string | null): ReadOnly | null {
  if (state?.read_only === 'no_project' || state?.read_only === 'outside_app') return state.read_only;
  return project && state && state.read_only === undefined && state.stop_all === null ? 'no_project' : null;
}

/** What the older Delphi's Stop all would do, said before it is asked for (spec 138b §22.1 item 4). */
export const STOP_EVERYTHING = 'Stop everything Delphi is running there, in every project';

/** Where the window begins (§14.6 item 7), from the list and the last pick: open it, or the start screen, the focus on a line, saying why. */
export function landing(list: ProjectList): { open?: Line; focus?: string; say?: string } {
  const last = list.last;
  if (!last) return {};
  const line = list.lines.find((l) => l.key === last.key);
  const plain = last.key.endsWith('/');
  if (plain && (!line || line.kind !== 'plain')) {
    // It was a workspace with no project, and has some now: the first of them.
    const first = list.lines.find((l) => l.hash === last.key.slice(0, -1) && l.kind === 'project');
    if (first) return { focus: first.key };
  }
  if (!line) return { say: `${last.name || 'The last project'}: ${REASONS.unregistered}` };
  if (line.reason && line.reason !== 'not_paired') return { focus: line.key, say: `${lineName(line)}: ${refusedWords({ refused: line.reason, detail: '' })}` };
  return line.running ? { open: line, focus: line.key } : { focus: line.key };
}

/** Every `project` of a list of cards, or of an answer that holds such lists, in the list's own text, so both say one name the same way: the
 * daemon knows only its own workspace's projects. */
export function namedCards<T>(got: T, lines: readonly Line[], hash: string | null): T {
  if (!hash || !got || typeof got !== 'object') return got;
  const one = (c: unknown): unknown => {
    const p = (c as { project?: { id?: unknown } | null } | null)?.project;
    const l = p && lines.find((x) => x.hash === hash && x.project !== null && x.project === p.id);
    return l ? { ...(c as object), project: { ...p, name: l.name, under: l.under } } : c;
  };
  return (Array.isArray(got) ? got.map(one) : Object.fromEntries(Object.entries(got).map(([k, v]) => [k, Array.isArray(v) ? v.map(one) : v]))) as T;
}

/** The title row's dot: green attached and paired, hollow attached read-only, grey while not attached. */
export const dotClass = (conn: Conn): string => (!conn.connected ? 'dot wait' : conn.paired ? 'dot on' : 'dot hollow');

/**
 * Whether a batch of events belongs on screen (spec 136 §3.4 item 7): it is tagged with the daemon it came from, and once the window has
 * chosen one a batch from any other is dropped, including one that was already on its way.
 */
export const accepts = (current: string | null, from: string | undefined): boolean => !current || !from || from === current;

/** A name in a sentence of the window's own: its hidden characters are shown as marks. */
export const shownName = (s: string): string => escapeHidden(s);
