// `/retro`'s rules and the accepted lessons, from the window (spec 138b §2.3 C2; rows 29 and 30; §19.5 item 3, §19.16 item 2).
//
// The window reads `app.rules_list` (`private`) by the word `rules` and draws every string it holds inert. It acts by fixed act words
// with ids, the daemon's hashes and what the operator typed: a rule is kept (accepted) bound to the hash of the rule drawn, into its
// proposed scope or `workspace`, or dropped (rejected); "Keep all" sends every listed rule that nothing blocks as one batch, each with
// its own nonce, which the daemon applies whole or not at all. An accepted lesson is unlearned by its role and id; a lesson is taught
// in a form that is never filled in for the operator. Nothing here builds its words from a rule's or a lesson's text.
import type { Conn } from './types.ts';
import { daemonLacks, grantCommand, type NonceItem } from './card.ts';
import { holdsPrivate } from './owed.ts';

const HASH = /^[0-9a-f]{64}$/;
const REF = /^[a-z0-9][a-z0-9-]{0,63}\/[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/;
const KEY = /^rule:[0-9a-f]{24}$/;
const PLAIN = /^[A-Za-z0-9_-]{1,64}$/;
const SCOPES = ['workspace', 'operator'] as const;
export type Scope = (typeof SCOPES)[number];
/** The most rules one "Keep all" sends (the daemon's `BATCH_MAX`). */
export const BATCH_MAX = 25;
/** The longest typed lesson (the daemon's `TEACH_MAX`). */
export const TEACH_MAX = 2000;

export type Rule = {
  ref: string; key: string; op: string; scope: string; scopes: Scope[]; text: string; rationale: string; target: string; at: string;
  by: string; mission: string; taint: string; blocked: string[]; hash: string;
};
export type History = { event: string; date: string; channel: string };
export type Lesson = { role: string; scope: string; id: string; title: string; text: string; origin: string; history: History[]; hash: string };
export type Rules = { rules: Rule[]; promotions: number; lessons: Lesson[] };

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const rec = (v: unknown): Record<string, unknown> => (v && typeof v === 'object' && !Array.isArray(v) ? (v as Record<string, unknown>) : {});
const arr = (v: unknown): unknown[] => (Array.isArray(v) ? v : []);

/** The daemon's answer, as this window draws it: a row whose reference, key or hash is not of the daemon's form is left out. */
export function rulesOf(v: unknown): Rules {
  const o = rec(v);
  const rules = arr(o.rules).flatMap((x): Rule[] => {
    const r = rec(x);
    const ref = str(r.ref), key = str(r.key), hash = str(r.content_blake3);
    if (!REF.test(ref) || !KEY.test(key) || !HASH.test(hash)) return [];
    const scopes = arr(r.scopes).filter((s): s is Scope => SCOPES.includes(s as Scope));
    const src = rec(r.source);
    return [{
      ref, key, hash, scopes: scopes.length ? scopes : ['workspace'], op: str(r.op), scope: str(r.scope), text: str(r.text), rationale: str(r.rationale),
      target: str(r.target), at: str(r.at), by: str(src.by), mission: str(src.mission), taint: str(r.taint), blocked: arr(r.blocked).map(str).filter(Boolean),
    }];
  });
  const lessons = arr(o.lessons).flatMap((x): Lesson[] => {
    const l = rec(x);
    const role = str(l.role), id = str(l.id), hash = str(l.content_blake3);
    if (!PLAIN.test(role) || !PLAIN.test(id) || !HASH.test(hash)) return [];
    const history = arr(l.history).map((h) => { const r = rec(h); return { event: str(r.event), date: str(r.date), channel: str(r.channel) }; });
    return [{ role, id, hash, scope: str(l.scope), title: str(l.title), text: str(l.text), origin: str(rec(l.source).origin), history }];
  });
  const promotions = typeof o.promotions === 'number' && o.promotions >= 0 ? o.promotions : 0;
  return { rules, promotions, lessons };
}

/** The item a rule's nonce is bound to: the daemon's key for it (the bridge works it out again from the reference) and its hash. */
export const ruleItem = (r: Rule): NonceItem => ({ id: r.key, hash: r.hash });
/** The teach form's nonce. */
export const LESSON_FORM: NonceItem = { form: 'lesson' };

export type ReviewAct =
  | { act: 'retro_accept'; ref: string; content_blake3: string; scope?: Scope; nonce: string }
  | { act: 'retro_accept'; batch: { ref: string; content_blake3: string; nonce: string }[] }
  | { act: 'retro_reject'; ref: string }
  | { act: 'lesson_unteach'; role: string; id: string }
  | { act: 'lesson_teach'; role: string; text: string; nonce: string };

/** Keep one rule, into `scope` (one the daemon offers for it). */
export const keepArg = (r: Rule, scope: Scope, nonce: string): ReviewAct | null =>
  (REF.test(r.ref) && HASH.test(r.hash) && r.scopes.includes(scope) && nonce ? { act: 'retro_accept', ref: r.ref, content_blake3: r.hash, scope, nonce } : null);
export const dropArg = (r: Rule): ReviewAct | null => (REF.test(r.ref) ? { act: 'retro_reject', ref: r.ref } : null);
/** "Keep all": every rule given, each with its own nonce (`nonces` by the rule's key), into its proposed scope. `null` when one lacks one. */
export function keepAllArg(rules: Rule[], nonces: Record<string, string>): ReviewAct | null {
  if (rules.length === 0 || rules.length > BATCH_MAX) return null;
  const batch = rules.map((r) => ({ ref: r.ref, content_blake3: r.hash, nonce: nonces[r.key] ?? '' }));
  return batch.every((m) => REF.test(m.ref) && HASH.test(m.content_blake3) && m.nonce) ? { act: 'retro_accept', batch } : null;
}
/** The rules "Keep all" covers: those nothing blocks. */
export const keepable = (rules: Rule[]): Rule[] => rules.filter((r) => r.blocked.length === 0).slice(0, BATCH_MAX);
export const unteachArg = (l: Lesson): ReviewAct | null => (PLAIN.test(l.role) && PLAIN.test(l.id) ? { act: 'lesson_unteach', role: l.role, id: l.id } : null);
export const teachArg = (role: string, text: string, nonce: string): ReviewAct | null =>
  (PLAIN.test(role) && text.trim() && Array.from(text).length <= TEACH_MAX && nonce ? { act: 'lesson_teach', role, text, nonce } : null);

/** What stands between the window and the rules: `''` when nothing does. */
export function rulesWords(conn: Conn, kind: 'fixture' | 'app' | null): string {
  if (kind === 'fixture') return 'Sample data: there is no daemon to read rules or lessons from.';
  if (!conn.connected) return 'Not connected to the daemon.';
  if (!conn.paired) return 'This window only reads what any paired key may: it has no paired key. `delphi app` in a terminal pairs it.';
  if (daemonLacks(conn, 'rules.list', 'private')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  if (!holdsPrivate(conn)) return `Proposed rules and lessons can quote what you typed: this app reads them only with the \`private\` grant, which this key does not hold. ${grantCommand(conn.paired, 'private')}`;
  return '';
}

/** What stands between the window and a review: `''` when nothing does. `method` the window's word (`retro.accept`, `lesson.teach`, …). */
export function reviewWords(conn: Conn, method: string): string {
  if (!conn.paired) return 'Read-only: run `delphi app` in a terminal to pair this window.';
  if (!(conn.grants ?? []).includes('review')) return `This app's key does not hold \`review\`: ${grantCommand(conn.paired, 'review')}`;
  if (daemonLacks(conn, method, 'review')) return 'This daemon must be updated for this: `delphi update`, then restart it.';
  return '';
}

