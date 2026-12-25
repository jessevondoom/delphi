// The daemons on this machine, as the bridge's `daemons` command returns them (spec 130 §3): what the update banner, the needs-you total and
// the program's install words are made of. Nobody picks one: the window's list is of projects (spec 151 §14.6, `projects.ts`). Pure.
// Everything a daemon's presence file said is text here, and a command is composed only from a name that is a plain one.

/** What a running daemon says about itself through `observe.state` (spec 130 §3.3). Tokens are counted; money never is. */
export type Summary = {
  running: number;
  waiting: number;
  escalated: number;
  /** The cards of every kind waiting in the whole daemon, in every project (spec 138b §21.2 item 5); null from a daemon that does not say. */
  approvals: number | null;
  /** When the oldest waiting card was raised, in ms since the epoch; null when a card waits outside the open mission. */
  oldest_approval_ms: number | null;
  mission: string | null;
  session: string | null;
  tokens: number;
};

export type Daemon = {
  /** The workspace hash that names the daemon's files: the only thing `attach` is given. */
  hash: string;
  /** `running`: its socket answered as the daemon that wrote the file. `stopped`: a file, and no such daemon. `older`: a socket with no
   * file that takes a connection. `unchecked`: a file, and a socket that took the connection but did not answer in time (a busy daemon;
   * spec 136 §3.4 item 6): never offered as stopped. */
  state: 'running' | 'stopped' | 'older' | 'unchecked';
  answers: boolean;
  workspace_name: string;
  workspace: string;
  home: string;
  version: string;
  pid: number;
  started: string;
  summary: Summary | null;
  /** The newest stable release the daemon found (`1.2.3`), from its presence file; spec 120 §13.2 item 12. Absent from a daemon that does not say. */
  update_available?: string | null;
  /** Set after an update was applied: the daemon still runs the old code until it is restarted. */
  restart_pending?: boolean;
};

export type DaemonList = {
  /** Nothing is attached until a daemon is chosen: the start screen is showing. */
  held: boolean;
  /** The hash of the daemon the window is attached to, or looking for. */
  current: string | null;
  /** The app's own version; `0.0.0` in a build that was not made for a release. */
  app_version: string;
  daemons: Daemon[];
  /** Whether an installed `delphi` was found, and the path of the one inside this app's bundle, when there is one (spec 122 §10.1). */
  program?: { installed: boolean; bundled: string | null };
};

/** A workspace name that may stand in a command: plain, and never an option. */
export const plainName = (n: string): boolean => /^[A-Za-z0-9_][A-Za-z0-9._-]{0,63}$/.test(n);

/** What adds a project, run in its folder, and how to get Delphi when there is none (spec 122 §3). */
export const REGISTER_COMMAND = 'delphi project register';
export const INSTALL_COMMAND = 'curl -fsSL https://github.com/jessevondoom/delphi/releases/latest/download/install.sh | sh';

/**
 * The command that installs the program inside the app (spec 122 §10.1 item 3): the bundled path in quotes, then `self-install`.
 * A path with a character a shell reads inside double quotes is single-quoted instead. Null when there is nothing to install
 * from, or when an installed `delphi` was found. This window never runs it.
 */
export function selfInstallCommand(program: DaemonList['program']): string | null {
  if (!program || program.installed || !program.bundled || !program.bundled.startsWith('/') || /[\u0000-\u001f\u007f\u2028\u2029]/.test(program.bundled)) return null;
  const p = program.bundled;
  const quoted = /["$`\\!]/.test(p) ? `'${p.replace(/'/g, `'\\''`)}'` : `"${p}"`;
  return `${quoted} self-install`;
}

/** `1`, `12.3k`, `1.2M`: tokens, never dollars. */
export function tokenWords(n: number): string {
  const unit = (v: number, u: string) => `${v >= 100 ? Math.round(v) : Math.round(v * 10) / 10}${u}`;
  const t = n >= 1_000_000 ? unit(n / 1_000_000, 'M') : n >= 1000 ? unit(n / 1000, 'k') : String(n);
  return `${t} ${n === 1 ? 'token' : 'tokens'}`;
}

/** What the update banner says (spec 120 §13.2 item 12): all of it is made from a version number and a plain workspace name. */
export type UpdateBannerWords = {
  /** `Update to v1.2.3 available`, or null when the daemon names no release. */
  text: string | null;
  /** The command to copy and run in a terminal. */
  command: string;
  /** Whether this window may offer "Update now": attached to this daemon with a key that holds `update`, and nothing waiting to restart. */
  canApply: boolean;
  /** `restart when idle`, with the command that restarts this daemon; shown after an update was applied. Never a button that restarts. */
  restart: { text: string; command: string } | null;
};

/** A release the daemon names is a number and never text: three dot-separated numbers, nothing more. */
export const releaseVersion = (v: unknown): string | null => (typeof v === 'string' && /^\d{1,4}\.\d{1,4}\.\d{1,4}$/.test(v) ? v : null);

/**
 * The banner for one daemon, from its presence file's fields. `attached` is whether this window is attached to it now: only
 * then, and only with a key that holds `update`, is "Update now" offered. Every other window copies the command.
 */
export function updateBannerWords(d: Daemon, attached: boolean, grants: string[] | undefined, paired: boolean): UpdateBannerWords | null {
  const version = releaseVersion(d.update_available);
  const restart = d.restart_pending === true && plainName(d.workspace_name) ? { text: 'Updated: restart when idle', command: `delphi daemon restart --workspace ${d.workspace_name}` } : null;
  if (!version && !restart) return null;
  return { text: version && !restart ? `Update to v${version} available` : null, command: 'delphi update', canApply: !!version && !restart && attached && paired && (grants ?? []).includes('update'), restart };
}
