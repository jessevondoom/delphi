// The organization, read-only (spec 138b §2.2 P7, row 26; AC-11): what the console's `/org` shows, from the daemon's `org.view`
// (026 §7.1) under the `read` grant: the added bundles, their goals and perspectives, and the open items. Every word of it was written
// by a bundle's publisher or by the daemon about one, never by the operator, so all of it is drawn as text with its hidden characters
// escaped: no markup, no link, nothing that calls a command. There is no button here at all: adding, updating, rolling back, removing
// or raising a bundle stays with `delphi bundle` at a terminal.
import { useEffect, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { escapeHidden } from '../inert.ts';
import type { Conn } from '../types.ts';

/** The most rows of each kind drawn; a longer list says how many more there are. */
export const ORG_ROWS_MAX = 200;
/** The most characters of one field drawn; a longer one says how many were left out. */
export const ORG_FIELD_MAX = 2_000;

export type OrgBundle = { id: string; title: string; version: string; tier: string; reviewBy: string; stale: boolean; matched: boolean; source: string; update: string; note: string; vectors: string };
export type OrgGoal = { bundle: string; id: string; title: string; horizon: string; measure: string; status: string };
export type OrgPerspective = { bundle: string; id: string; title: string; statement: string };
export type OrgView = { bundles: OrgBundle[]; goals: OrgGoal[]; perspectives: OrgPerspective[]; open: string[]; more: number };

/** One field as text: a string, escaped and cut to [`ORG_FIELD_MAX`]; anything else is empty. */
function field(v: unknown): string {
  if (typeof v !== 'string') return '';
  const s = escapeHidden(v);
  return s.length > ORG_FIELD_MAX ? `${s.slice(0, ORG_FIELD_MAX)} (${(s.length - ORG_FIELD_MAX).toLocaleString('en')} more characters)` : s;
}

const list = (v: unknown): Record<string, unknown>[] => (Array.isArray(v) ? v.filter((x): x is Record<string, unknown> => !!x && typeof x === 'object' && !Array.isArray(x)) : []);

/** `org.view`'s reply, as this view draws it: every field a string of text or a flag, every list bounded. `null`: not of its shape. */
export function orgOf(reply: unknown): OrgView | null {
  if (!reply || typeof reply !== 'object' || Array.isArray(reply)) return null;
  const r = reply as Record<string, unknown>;
  if (!Array.isArray(r.bundles)) return null;
  let more = 0;
  const cap = <T,>(xs: T[]): T[] => { more += Math.max(0, xs.length - ORG_ROWS_MAX); return xs.slice(0, ORG_ROWS_MAX); };
  const bundles = cap(list(r.bundles)).map((b): OrgBundle => {
    const src = (b.source ?? {}) as Record<string, unknown>;
    return {
      id: field(b.id), title: field(b.title), version: field(b.version), tier: field(b.tier), reviewBy: field(b.review_by),
      stale: b.stale === true, matched: b.matched === true, source: [field(src.kind), field(src.path)].filter(Boolean).join(' '),
      update: field(b.update_available), note: field(b.update_note), vectors: field(b.vectors),
    };
  });
  const goals = cap(list(r.goals)).map((g): OrgGoal => ({ bundle: field(g.bundle), id: field(g.id), title: field(g.title), horizon: field(g.horizon), measure: field(g.measure), status: field(g.status) }));
  const perspectives = cap(list(r.perspectives)).map((p): OrgPerspective => ({ bundle: field(p.bundle), id: field(p.id), title: field(p.title), statement: field(p.statement) }));
  const open = cap(Array.isArray(r.open) ? r.open : []).map(field).filter(Boolean);
  return { bundles, goals, perspectives, open, more };
}

/** Where changes are made: never here. */
export const ORG_CHANGES = 'This view only reads. Adding, updating, rolling back or removing a bundle, and raising its trust, stay at a terminal: delphi bundle, or /org in the console.';

/** What the view says when the daemon will not answer it: an older daemon serves `org.view` to the console only. */
export function orgRefusal(e: unknown): string {
  const m = e instanceof Error ? e.message : String(e);
  if (/console scope|listed under no grant|-32001/.test(m)) return 'This daemon must be updated to show the organization here: `delphi update`, then restart it. Until then, /org in the console shows it.';
  return escapeHidden(m);
}

/** The view's body, from a reply already checked by [`orgOf`]. No button, no link. Exported so the inert suite draws it. */
export function OrgBody({ v }: { v: OrgView }) {
  return (
    <div className="stack">
      <section className="stack" aria-label="Bundles">
        <h2 className="caps">Bundles</h2>
        {v.bundles.length === 0 && <div className="empty">No bundle is added to this workspace.</div>}
        {v.bundles.map((b, i) => (
          <article key={`${b.id}:${i}`} className="card">
            <div className="row">
              <strong className="mono">{b.id}</strong>
              {b.version && <span className="chip line">{b.version}</span>}
              {b.tier && <span className="chip line">{b.tier}</span>}
              {b.stale && <span className="chip warn">past its review date</span>}
              {!b.matched && <span className="chip line">applies to no project here</span>}
            </div>
            {b.title && <div className="said">{b.title}</div>}
            <dl className="card-facts">
              {b.reviewBy && <><dt>Review by</dt><dd>{b.reviewBy}</dd></>}
              {b.source && <><dt>Source</dt><dd className="mono">{b.source}</dd></>}
              {b.update && <><dt>Update</dt><dd>{b.update}</dd></>}
              {b.note && <><dt>Update check</dt><dd>{b.note}</dd></>}
              {b.vectors && <><dt>Index</dt><dd>{b.vectors}</dd></>}
            </dl>
          </article>
        ))}
      </section>
      <section className="stack" aria-label="Goals">
        <h2 className="caps">Goals</h2>
        {v.goals.length === 0 && <div className="empty">No bundle sets a goal.</div>}
        {v.goals.map((g, i) => (
          <article key={`${g.bundle}:${g.id}:${i}`} className="card">
            <div className="row"><strong className="mono">{g.id}</strong>{g.status && <span className="chip line">{g.status}</span>}<span className="time mono push">{g.bundle}</span></div>
            {g.title && <div className="said">{g.title}</div>}
            <dl className="card-facts">
              {g.horizon && <><dt>Horizon</dt><dd>{g.horizon}</dd></>}
              {g.measure && <><dt>Measure</dt><dd>{g.measure}</dd></>}
            </dl>
          </article>
        ))}
      </section>
      <section className="stack" aria-label="Perspectives">
        <h2 className="caps">Perspectives</h2>
        {v.perspectives.length === 0 && <div className="empty">No bundle states a perspective.</div>}
        {v.perspectives.map((p, i) => (
          <article key={`${p.bundle}:${p.id}:${i}`} className="card">
            <div className="row"><strong className="mono">{p.id}</strong><span className="time mono push">{p.bundle}</span></div>
            {p.title && <div><strong>{p.title}</strong></div>}
            {p.statement && <div className="said">{p.statement}</div>}
          </article>
        ))}
      </section>
      <section className="stack" aria-label="Open items">
        <h2 className="caps">Open items</h2>
        {v.open.length === 0 ? <div className="empty">Nothing is open.</div> : <ul className="stack">{v.open.map((o, i) => <li key={i} className="said">{o}</li>)}</ul>}
      </section>
      {v.more > 0 && <div className="time">{v.more.toLocaleString('en')} more rows are not shown here; delphi bundle list shows them all.</div>}
    </div>
  );
}

/** The Org view: one `org.view` read when it is shown, on a paired key. */
export function Org({ bridge, conn }: { bridge: Bridge | null; conn: Conn }) {
  const [v, setV] = useState<OrgView | null>(null);
  const [said, setSaid] = useState('');
  const cannot = !bridge ? 'Not attached to a daemon.'
    : bridge.kind === 'app' && !conn.paired ? 'Read-only without a key: run `delphi app` in a terminal to pair this window; the organization is read with a paired key.'
    : bridge.kind === 'app' && !(conn.grants ?? []).includes('read') ? "This app's key does not hold `read`." : '';
  useEffect(() => {
    if (!bridge || cannot) return;
    let gone = false;
    setSaid('');
    bridge.org().then(
      (r) => { if (gone) return; const o = orgOf(r); setV(o); if (!o) setSaid('The daemon sent the organization in a shape this app does not read.'); },
      (e: unknown) => { if (!gone) { setV(null); setSaid(orgRefusal(e)); } },
    );
    return () => { gone = true; };
  }, [bridge, cannot, conn.connected]);
  return (
    <main className="main">
      <h1 className="title">Organization</h1>
      <div className="sub">{ORG_CHANGES}</div>
      {cannot ? <div className="empty">{cannot}</div>
        : said ? <div className="empty" role="status">{said}</div>
        : v ? <OrgBody v={v} />
        : <div className="empty">Reading the organization.</div>}
    </main>
  );
}
