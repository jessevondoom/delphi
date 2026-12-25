// Connecting a host tool from Settings' first page (spec 152; spec 151 §17.2 item 6): what a plan and a run answered, checked for their
// shape, and why there is none, in plain words. Nothing here calls the bridge; `screens/Connect.tsx` does.
import type { ConnectAction } from './bridge.ts';
import { unsureWords } from './ratify.ts';

export type ConnectPlan = { host: string; action: ConnectAction; command: string; plan: string; plan_blake3: string; phrase: string };

/** The command that does the same at a terminal (the daemon's `cli_command`). */
export function connectCommand(host: string, action: ConnectAction): string {
  return action === 'update' ? `delphi connect ${host} --update` : `delphi connect ${host}`;
}

/** The plan for exactly what was asked, or `null`: a plan of another host or action, one the app cache kept, or one of another shape is
 * not drawn. */
export function planOf(reply: unknown, host: string, action: ConnectAction): ConnectPlan | null {
  const r = reply && typeof reply === 'object' ? (reply as Record<string, unknown>) : {};
  if (r.host !== host || r.action !== action || r.from_cache || typeof r.plan !== 'string' || !r.plan.trim()) return null;
  if (typeof r.plan_blake3 !== 'string' || !/^[0-9a-f]{64}$/.test(r.plan_blake3) || r.phrase !== `${action} ${host}` || r.command !== connectCommand(host, action)) return null;
  return { host, action, command: r.command as string, plan: r.plan, plan_blake3: r.plan_blake3, phrase: r.phrase };
}

/** "Delphi" for the process behind the window, which the app does not name (spec 151 §14.6 item 6). */
export const withoutDaemon = (s: string): string => s.replace(/\b(the |this )?daemon\b/gi, 'Delphi');

/** An error in the words of this app: no code, and no name for the process behind it. */
export function plainError(e: unknown): string {
  const raw = (e instanceof Error ? e.message : String(e)).replace(/^the daemon refused \(-?\d+\):\s*/, '').trim();
  const said = withoutDaemon(raw).replace(/^delphi connect:\s*/, '');
  return said || 'no reason was given';
}

/** The lines `delphi connect` prints after its plan when it asks no questions (`crates/delphi/src/connect_files.rs`, and
 * `Retired::report` in `crates/delphi-engine/src/host_install.rs`). It exits 0 with parts left undone, so its words are the only sign of
 * them. The test reads both files and fails when a line is added or its words change. */
const DONE = [/^wrote /, /^ran /, /^updated .* \(only between Delphi's two marker lines\)$/, /: Delphi's block is already current$/, /^retired the writer worker /, /^kept from an earlier run: /];
const LEFT: [RegExp, (m: RegExpExecArray) => Left][] = [
  [/^Not run\. To add the server yourself: (.+)$/, (m) => ({ words: 'If the Delphi server is not in this tool yet, add it at a terminal:', command: m[1]! })],
  [/^Not run\. To remove the duplicate global server yourself: (.+)$/, (m) => ({ words: 'This tool also has a second Delphi server of its own. Remove it at a terminal:', command: m[1]! })],
  [/^Not changed: (.+)\. To add the section yourself, paste the block above into it\.$/, (m) => ({ words: `Delphi's section was not added to ${m[1]}. To add it, paste the block shown below into that file.`, command: '' })],
  [/^left alone \(Delphi did not write it\): (.+)$/, (m) => ({ words: `${m[1]} was left as it is, because it is not as Delphi wrote it.`, command: '' })],
  [/^(?:left as it is|conflict, nothing lost|an interrupted earlier run left).*$/, (m) => ({ words: m[0], command: '' })],
];
/** One part of a run that was not done: what it is, and the command for it where there is one. */
export type Left = { words: string; command: string };

/** Why nothing started without a terminal (`connect_run.rs`: `may_run_here`, `consent::ask`). The daemon's `tty_required` misses the first. */
const NEEDS_TERMINAL = /connecting needs a terminal on both stdin and stdout|there is no controlling terminal to ask on/;

/** What a run printed after its own plan, or `null` when it does not begin with the plan that was read. */
function afterPlan(output: string, plan: string): string[] | null {
  const head = plan.replace(/\n?Dry run: nothing was run or written\.\s*$/, '').trim();
  const said = output.trim();
  if (!said.startsWith(head)) return null;
  return said.slice(head.length).split('\n').map((l) => l.trim()).filter(Boolean);
}

/** The tools `--update` is refused for (`connect_cmd.rs`): Delphi writes their files itself, and Connect writes them again. */
const WRITTEN_AGAIN = ['agy', 'gemini'];
export const updatesByConnect = (host: string): boolean => WRITTEN_AGAIN.includes(host);
/** The plan names a file of Delphi's that is there already (`render` in `host_install.rs`): this is an update, not a first connection. */
const THERE_ALREADY = /^ {2}.*\((already there, unchanged|differs: it will be replaced)/m;

export type Ran = { ok: boolean; words: string; output: string; command: string; left: Left[]; unsure: boolean };

/** What a run's answer says. "Connected." only when every line it printed after the plan is one that says a part was done. */
export function ranOf(reply: unknown, p: ConnectPlan): Ran {
  const r = reply && typeof reply === 'object' ? (reply as Record<string, unknown>) : {};
  const output = typeof r.output === 'string' ? r.output : '';
  const status = `delphi connect ${p.host} --status`;
  const base = { ok: false, output, command: '', left: [] as Left[], unsure: false };
  if (r.ok === true) {
    const lines = afterPlan(output, p.plan);
    const left: Left[] = [];
    let odd = lines === null;
    for (const line of lines ?? output.split('\n').map((l) => l.trim())) {
      const known = LEFT.map(([re, to]) => { const m = re.exec(line); return m && to(m); }).find((x) => x);
      if (known) left.push(known);
      else if (!DONE.some((re) => re.test(line))) odd = true;
    }
    if (left.length) return { ...base, words: `Not finished. ${(lines ?? []).some((l) => l.startsWith('wrote ')) ? "Delphi's own files were written." : 'No new file was written.'} Still to do:`, left, command: odd ? status : '' };
    if (odd) return { ...base, words: 'It ran, but this app cannot tell from what it printed whether every part was done. Check at a terminal:', command: status };
    return { ...base, ok: true, words: p.action === 'update' ? 'Updated.' : THERE_ALREADY.test(p.plan) ? `Delphi's files for ${p.host} are up to date.` : 'Connected.' };
  }
  if (r.tty_required === true || (r.ok === false && NEEDS_TERMINAL.test(output))) return { ...base, words: 'Not run: this one asks its question at a terminal. Run it there:', output: '', command: p.command };
  if (r.ok === false) return { ...base, words: 'It did not finish. Run it at a terminal to see each step:', command: p.command };
  return { ...base, words: 'The answer does not say whether it ran. Check at a terminal:', output: '', command: status, unsure: true };
}

/** The one line kept when a run was sent and its answer never came. */
export const unsureRun = (host: string): string => unsureWords(`The setup of ${host} may have run`, `Check with delphi connect ${host} --status at a terminal`);

/** The tag words of the Status column (spec 151 §18.2 item 1), by the native side's word for each (`src-tauri/src/work.rs`, `tag_of`). */
export const STATUS_WORDS = { connected: 'Connected', old: 'Out of date', partly: 'Partly set up', none: 'Not connected', incompatible: 'Not compatible', unknown: 'Not known' } as const;
const PART_WORDS = { plugin: 'the Delphi plugin', launch: 'the delphi program that the plugin starts', server: 'the Delphi server', section: "Delphi's instructions" } as const;
type Part = keyof typeof PART_WORDS;
export type Status = { tag: keyof typeof STATUS_WORDS; missing: Part[]; old: Part[] };
export const UNKNOWN: Status = { tag: 'unknown', missing: [], old: [] };

/** One host's status from the native side's answer. Only its closed words are taken; anything else, or a cached answer, is not known. */
export function statusOf(reply: unknown, host: string): Status {
  const r = reply && typeof reply === 'object' ? (reply as Record<string, unknown>) : {};
  const mine = Array.isArray(r.hosts) && !r.from_cache ? (r.hosts as Record<string, unknown>[]).filter((h) => h?.host === host) : [];
  const h = mine.length === 1 ? mine[0]! : {};
  const parts = (v: unknown): v is Part[] => Array.isArray(v) && v.every((p) => typeof p === 'string' && Object.hasOwn(PART_WORDS, p));
  if (typeof h.tag !== 'string' || !Object.hasOwn(STATUS_WORDS, h.tag) || !parts(h.missing) || !parts(h.old)) return UNKNOWN;
  return { tag: h.tag as Status['tag'], missing: h.missing, old: h.old };
}

/** The tag's hint, in this app's words: which part is missing or old (§18.2 item 2). */
export function statusHint(s: Status): string {
  if (s.tag === 'unknown') return 'This app cannot tell what is set up here.';
  if (s.tag === 'incompatible') return 'The Delphi plugin there is newer than this Delphi. Update Delphi.';
  const list = (p: Part[]) => p.map((x) => PART_WORDS[x]).join(' and ');
  const said = [
    s.missing.length ? `Missing${s.missing.includes('plugin') ? ' or turned off' : ''}: ${list(s.missing)}.` : '',
    s.old.length ? `Out of date: ${list(s.old)}.` : '',
  ].filter(Boolean).join(' ');
  return said || "Delphi's tools are set up in this program.";
}
