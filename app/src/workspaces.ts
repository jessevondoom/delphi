// The list of workspaces in the title row (spec 136 §3.6): what the bridge's `workspaces` read returned in (S4,
// `src-tauri/src/locate.rs`), rows to draw out. Pure. Every field is text from files on disk: a name, a path or a command is
// shown and copied, never run, and a row offers nothing that answers a card. A row with no daemon may offer Start (spec 138a §2.6),
// which names the row by its hash only; the bridge builds the command.
import { tilde } from './view.ts';
import type { Conn } from './types.ts';

/** One workspace, as `delphi workspaces --json` gives it. */
export type WorkspaceEntry = {
  hash: string;
  name: string;
  state: string;
  path: string;
  version: string | null;
  /** Approvals, agents waiting on the operator and escalations; null when the daemon was not asked or is not running. */
  needs_you: number | null;
  /** Agents running, from the summary; null when the daemon was not asked or is not running. Absent from an older bridge. */
  running?: number | null;
  started_from: string | null;
  pid: number | null;
  selector: string | null;
  /** `delphi <selector>`: spec 130's command, until spec 137 S2b's `delphi daemon start` ships (spec 136 §3.6 item 2). */
  command: string | null;
};

/** `paired_key`: the app holds a paired key for this home, which shows Start on a row with no daemon (spec 138a §2.6 item 5). */
export type WorkspaceList = { home: string; workspaces: WorkspaceEntry[]; not_shown: number; overflow: string | null; paired_key?: boolean };

/** `needs you` first; a daemon that was not checked before any that was (spec 136 §3.4 item 6), `not running` last. */
export const WORKSPACE_ORDER = ['needs you', 'not checked', 'working', 'idle', 'stopped', 'older daemon', 'not running'];

/** How a daemon was started, from the closed list of spec 137 §4.2 item 7; anything else is `unknown` (spec 136 AC-10). */
export const STARTED_FROM = ['launchd', 'systemd', 'setsid', 'direct-authorized'];
export const startedFromShown = (raw: string | null | undefined): string => (typeof raw === 'string' && STARTED_FROM.includes(raw) ? raw : 'unknown');

/** A running daemon this window can be pointed at; a folder past the run folder's limit is `not checked` and has no pid. */
const ATTACHABLE = ['needs you', 'not checked', 'working', 'idle', 'older daemon'];

export type Row = {
  hash: string;
  name: string;
  state: string;
  /** Shown under the name when another workspace of the list has the same one (spec 136 §3.3 item 2), and for one outside
   * `<home>/workspaces/`, which no command names. */
  path: string | null;
  /** `1 waiting on you`, `started by launchd`, …: the row's small print. */
  lines: string[];
  needsYou: string | null;
  /** Agents running in a running daemon whose summary was read; null otherwise (spec 138b H4: Stop's confirmation names it). */
  running: number | null;
  /** For a workspace with no daemon: the command to copy. Null for one outside `<home>/workspaces/`, which no command reaches. */
  command: string | null;
  attachable: boolean;
  current: boolean;
  /** Start is offered (spec 138a §2.6 item 5): no running daemon, inside `<home>/workspaces/`, and the app holds a paired key for the home. */
  startable: boolean;
};

/** The rows with no running daemon: a folder nothing runs in, and a daemon that left its presence file behind (`src-tauri/src/start.rs`). */
export const STARTABLE = ['not running', 'stopped'];

export const ANSWER_IN_CONSOLE = 'Answer it in the console.';

const clean = (s: string) => [...s].filter((c) => { const n = c.charCodeAt(0); return n > 0x1f && n !== 0x7f && n !== 0x2028 && n !== 0x2029; }).join('');

export function rows(list: WorkspaceList, current: string | null): Row[] {
  const count = new Map<string, number>();
  for (const w of list.workspaces) count.set(w.name, (count.get(w.name) ?? 0) + 1);
  const rank = (w: WorkspaceEntry) => { const i = WORKSPACE_ORDER.indexOf(w.state); return i < 0 ? WORKSPACE_ORDER.length : i; };
  const sorted = [...list.workspaces].sort((a, b) => rank(a) - rank(b) || a.name.localeCompare(b.name) || a.hash.localeCompare(b.hash));
  return sorted.map((w) => {
    const running = w.pid !== null && ATTACHABLE.includes(w.state);
    const lines: string[] = [];
    if (w.needs_you) lines.push(`${w.needs_you} waiting on you`);
    if (w.state === 'not checked') lines.push('not checked: it may have something waiting');
    if (w.started_from !== null) lines.push(`started by ${startedFromShown(w.started_from)}`);
    return {
      hash: w.hash,
      name: clean(w.name) || w.hash,
      state: w.state,
      path: (count.get(w.name) ?? 0) > 1 || w.selector === null ? clean(tilde(w.path)) : null,
      lines,
      needsYou: w.state === 'needs you' ? ANSWER_IN_CONSOLE : null,
      running: running && typeof w.running === 'number' && Number.isSafeInteger(w.running) && w.running >= 0 ? w.running : null,
      command: running ? null : w.command,
      attachable: running,
      current: w.hash === current,
      startable: !running && STARTABLE.includes(w.state) && w.selector !== null && list.paired_key === true,
    };
  });
}

/**
 * Stop on a workspace this window is not attached to (spec 138b §2.5 H4, AC-19): a running row other than the attached one, for a
 * window attached with a key that holds `control`. The bridge proves the same home's key to that daemon, and the daemon reads its
 * grants again, so this decides only what is drawn.
 */
export const canStopElsewhere = (r: Row, conn: Conn | null): boolean => r.attachable && !r.current && !!conn?.connected && !!conn.paired && (conn.grants ?? []).includes('control');

/**
 * Its one confirmation (OD-5): asked only when the row's summary shows running tasks, with one button that names how many. `null`:
 * none runs, or the summary was not read, and one click stops it. Built from the count alone: no name or text of the workspace's.
 */
export function stopElsewhereConfirm(running: number | null): string | null {
  if (running === null || running <= 0) return null;
  return running === 1 ? 'Stop it and its 1 running task' : `Stop it and its ${running} running tasks`;
}

/** The list's footer: the key this window proved and its grants, or that it reads without one (the key's name moved here, §3.6). */
export function footerWords(conn: Conn | null): string | null {
  if (!conn || !conn.connected) return null;
  if (!conn.paired) return 'read-only: no key paired with this window';
  const grants = (conn.grants ?? []).filter((g) => /^[a-z]{1,20}$/.test(g));
  return `paired as ${conn.paired} · ${grants.length ? grants.join(', ') : 'no grants'}`;
}

/** The title row's dot (§3.6 item 3): green attached and paired, hollow attached read-only, grey while not attached. */
export const dotClass = (conn: Conn): string => (!conn.connected ? 'dot wait' : conn.paired ? 'dot on' : 'dot hollow');

/**
 * Whether a batch of events belongs on screen (§3.4 item 7): it is tagged with the daemon it came from, and once the window has
 * chosen a daemon a batch from any other is dropped, including one that was already on its way.
 */
export const accepts = (current: string | null, from: string | undefined): boolean => !current || !from || from === current;

/**
 * The switcher's shortcuts (spec 138b-A8 §19.3 item 2, ⌘1 to ⌘9): the running workspaces of the home, in a fixed order (by name, then
 * hash) that a summary cannot change, the first nine numbered. A row's place in the menu still follows `WORKSPACE_ORDER`; its number
 * does not, so a key always means the same workspace while the set of running ones stays the same.
 */
export function shortcuts(list: WorkspaceList): Map<string, number> {
  const running = list.workspaces.filter((w) => w.pid !== null && ATTACHABLE.includes(w.state));
  running.sort((a, b) => (clean(a.name) || a.hash).localeCompare(clean(b.name) || b.hash) || a.hash.localeCompare(b.hash));
  return new Map(running.slice(0, 9).map((w, i) => [w.hash, i + 1]));
}

/** The number a key press names (⌘ and 1-9 on macOS, Ctrl and 1-9 elsewhere), or null for any other press. */
export function shortcutNumber(e: { key: string; metaKey?: boolean; ctrlKey?: boolean; altKey?: boolean; shiftKey?: boolean; repeat?: boolean }, mac: boolean): number | null {
  if (e.altKey || e.shiftKey || e.repeat || !/^[1-9]$/.test(e.key)) return null;
  if (mac ? !e.metaKey || e.ctrlKey : !e.ctrlKey || e.metaKey) return null;
  return Number(e.key);
}

/** The workspace a shortcut's number attaches to, from the list read at the press; null when none has that number. */
export function shortcutTarget(list: WorkspaceList, n: number): string | null {
  for (const [hash, at] of shortcuts(list)) if (at === n) return hash;
  return null;
}

/** The status dot of a row in the switcher's menu, by its state: never the only sign (the state is written beside it). */
export function stateDot(state: string): 'on' | 'amber' | 'hollow' | 'off' {
  if (state === 'needs you' || state === 'older daemon') return 'amber';
  if (state === 'working' || state === 'idle') return 'on';
  if (state === 'not checked') return 'hollow';
  return 'off';
}
