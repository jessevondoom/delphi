// Connecting a host tool from Settings' first page (spec 152; spec 151 §17.2 item 6): what a plan and a run answered, checked for their
// shape, and why there is none, in plain words. Nothing here calls the bridge; `screens/Connect.tsx` does.
import type { ConnectAction } from './bridge.ts';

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

/** What a run's answer says. `ok`: it is done. Otherwise what to do, with the command where a terminal is needed. */
export function ranOf(reply: unknown, p: ConnectPlan): { ok: boolean; words: string; output: string; command: string } {
  const r = reply && typeof reply === 'object' ? (reply as Record<string, unknown>) : {};
  const output = typeof r.output === 'string' ? r.output : '';
  if (r.ok === true) return { ok: true, words: p.action === 'update' ? 'Updated.' : 'Connected.', output, command: '' };
  if (r.tty_required === true) return { ok: false, words: 'Not run: this one asks its question at a terminal. Run it there:', output: '', command: p.command };
  if (r.ok === false) return { ok: false, words: 'It did not finish. Run it at a terminal to see each step:', output, command: p.command };
  return { ok: false, words: 'The answer does not say whether it ran. Check at a terminal:', output: '', command: `delphi connect ${p.host} --status` };
}
