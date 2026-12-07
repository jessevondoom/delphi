// The mission notebook, read (spec 138b §2.2 P1 item 5, AC-6): the entries `app.notes_get` returns for the open mission, oldest first,
// each with where it came from (its attribution), its taint and who selected it (`selected_by`), and "not recorded" where the console
// that pinned it recorded neither. Under the `private` grant: without it the view says what the grant is and how to give it, and
// shows nothing else. Every string is the daemon's, escaped by the bridge and drawn as text; nothing here pins, saves or exports.
import { useEffect, useState } from 'react';
import type { Bridge } from '../bridge.ts';
import { escapeHidden } from '../inert.ts';
import { privateWords } from '../owed.ts';
import type { Conn } from '../types.ts';

/** `verified` (spec 138b P4a): the daemon holds the app's own record of this entry in the mission's log; anything else (the console's
 * pins, an entry written or changed in the file) is unverified, its attribution only what the file claims. */
export type NoteEntry = { at?: string; attribution?: string; text?: string; cut?: boolean; taint?: string | null; selected_by?: string | null; written_by?: string | null; verified?: boolean };

const str = (v: unknown): string => (typeof v === 'string' ? v : '');
const NOT_RECORDED = 'not recorded';

/** The entries of one `app.notes_get` reply, drawn. Exported so the inert suite draws it. */
export function NotesBody({ entries }: { entries: NoteEntry[] }) {
  if (entries.length === 0) return <div className="empty">Nothing is pinned in this mission's notebook yet.</div>;
  return (
    <div className="stack">
      {entries.map((e, i) => (
        <article key={i} className="card">
          <div className="row">
            {e.verified === true ? <strong>{str(e.attribution) || 'unattributed'}</strong> : <span className="chip warn">unverified</span>}
            {e.verified !== true && <span className="muted">the file says: {str(e.attribution) || 'nothing'}</span>}
            <span className="time">{str(e.at)}</span>
          </div>
          <div className="time">{e.verified === true ? `written by: ${str(e.written_by) || NOT_RECORDED} · ` : ''}taint: {str(e.taint) || NOT_RECORDED} · selected by: {str(e.selected_by) || NOT_RECORDED}</div>
          <div className="doing" style={{ whiteSpace: 'pre-wrap' }}>{str(e.text)}{e.cut ? ' … (cut)' : ''}</div>
        </article>
      ))}
    </div>
  );
}

/** `where`: the attached workspace (its daemon's hash), so a switch between workspaces clears what was shown and reads again. */
/** `mission`: the mission the window shows (spec 138b §2.2 P1 item 5, `app.notes_get {mission_id}`); empty for the daemon's open one. */
export function Notes({ bridge, conn, where = '', mission = '' }: { bridge: Bridge | null; conn: Conn; where?: string; mission?: string }) {
  const [entries, setEntries] = useState<NoteEntry[] | null>(null);
  const [said, setSaid] = useState('');
  const blocked = privateWords(conn, bridge?.kind ?? null);
  // Read once when the view is shown, and again when the connection, the key or the workspace changes; never on a timer. What was
  // shown is cleared first, so another workspace's notebook is never drawn under this one.
  useEffect(() => {
    setEntries(null);
    setSaid('');
    if (!bridge || blocked) return;
    let gone = false;
    bridge.privy('notes', mission).then((v) => {
      if (gone) return;
      const got = (v as { entries?: unknown } | null)?.entries;
      setEntries(Array.isArray(got) ? (got as NoteEntry[]) : []);
    }, (e: unknown) => { if (!gone) setSaid(escapeHidden(e instanceof Error ? e.message : String(e))); });
    return () => { gone = true; };
  }, [bridge, blocked, conn.connected, conn.paired, where, mission]);
  return (
    <main className="main">
      <div className="stack" style={{ gap: 6 }}>
        <h1 className="title">Notebook</h1>
        <div className="sub">What was pinned in this mission, each entry with where it came from.</div>
      </div>
      {blocked ? <div className="empty">{blocked}</div> : said ? <div className="daemon-line" role="status">{said}</div> : entries ? <NotesBody entries={entries} /> : <div className="empty">Reading the notebook.</div>}
    </main>
  );
}
