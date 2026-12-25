// The connection in the title bar (spec 138b-A8 §19.3 item 2): a dot and one short word, "Connected"; a click opens a popover with the
// status, Delphi's version and the project (spec 151 §14.3 exception 6), "Updating…" while a refresh runs, and why a key was not accepted.
// Read-only stays in the word itself (spec 120 §6 item 2: whether this window is paired is never only in a tooltip). What this app may do is
// listed in Settings (§14.7); the pairing's name and the program's own words are behind Details.
// Every value here is drawn as a text node with its hidden characters shown as marks. Its one control, the prototype's Refresh (spec 151
// §15.1), reads the mission on the screen again and starts nothing.
import { useEffect, useRef, useState, type RefObject } from 'react';
import { staleWords } from '../cached.ts';
import { escapeHidden } from '../inert.ts';
import { connWords } from '../requests.ts';
import { anchorUnder } from '../titlebar.ts';
import type { Conn, Info } from '../types.ts';
import { dotClass } from '../projects.ts';

/** The word beside the dot: short, so nothing in the bar is cut off at 1,024 px. */
export function connLabel(conn: Conn, fixture: boolean, stale: boolean): string {
  if (fixture) return 'Sample data';
  if (!conn.connected) return stale ? 'Cached' : 'Not connected';
  if (stale) return 'Updating…';
  return conn.paired ? 'Connected' : 'Connected · read-only';
}

/** The popover's rows, label then value: the app's labels, the daemon's values. */
export function connFacts(conn: Conn, info: Info | null, project: string, fixture: boolean, stale: boolean): [string, string][] {
  const said = connWords(conn, fixture);
  // Spec 138a §14.2 item 4: a view drawn from the app cache says "Updating…" here, in the connection's words, and nowhere on a page.
  const rows: [string, string][] = [['Status', staleWords(conn.connected ? 'Connected' : escapeHidden(conn.detail || 'Not connected'), stale)]];
  if (said.why) rows.push(['Not paired because', escapeHidden(said.why)]);
  rows.push(['Delphi', info?.version ? escapeHidden(info.version) : 'not known yet']);
  rows.push(['Project', project ? escapeHidden(project) : 'none is open']);
  return rows;
}

/** What is behind the popover's Details: the pairing's name, and what went wrong in the program's own words. */
export const connDetails = (conn: Conn): string[] => [conn.paired ? `Paired as ${escapeHidden(conn.paired)}` : '', conn.technical ? escapeHidden(conn.technical) : ''].filter(Boolean);

/** The button in the bar. `open` and `onToggle` belong to the frame, which draws the popover outside the bar (its drag region). */
export function ConnButton({ conn, fixture, stale, open, onToggle, anchor }: { conn: Conn; fixture: boolean; stale: boolean; open: boolean; onToggle: () => void; anchor: RefObject<HTMLButtonElement | null> }) {
  const label = connLabel(conn, fixture, stale);
  return (
    <button type="button" ref={anchor} className="conn-btn" aria-haspopup="dialog" aria-expanded={open} aria-label={`${label}: show the connection`} onClick={onToggle}>
      <span className={`live-${dotClass(conn)}`} aria-hidden="true" />
      <span className="conn-text" role="status">{label}</span>
    </button>
  );
}

/** What the popover's Refresh is doing, or that its last read failed. */
export type Refreshing = '' | 'reading' | 'failed';

/** The popover, fixed under the button at its right edge, placed again when the window resizes; Escape or a press outside closes it. */
export function ConnPopover({ anchor, strip = '', conn, info, project, fixture, stale, refreshing = '', onRefresh, onClose }: { anchor: { current: Element | null }; strip?: string; conn: Conn; info: Info | null; project: string; fixture: boolean; stale: boolean; refreshing?: Refreshing; onRefresh: () => void; onClose: () => void }) {
  const [at, setAt] = useState(() => anchorUnder(anchor.current, typeof window === 'undefined' ? 0 : window.innerWidth));
  const box = useRef<HTMLDivElement>(null);
  // Under the strip that says what opens, never over it.
  useEffect(() => { setAt(anchorUnder(anchor.current, window.innerWidth)); }, [strip]);
  useEffect(() => {
    const place = () => setAt(anchorUnder(anchor.current, window.innerWidth));
    const outside = (e: MouseEvent) => {
      const t = e.target as Node | null;
      if (t && !box.current?.contains(t) && !anchor.current?.contains(t)) onClose();
    };
    const esc = (e: KeyboardEvent) => { if (e.key !== 'Escape') return;
      // The focus goes back to the button when it was in here, so the keyboard does not lose its place.
      if (box.current?.contains(document.activeElement)) (anchor.current as HTMLElement | null)?.focus?.();
      onClose();
    };
    window.addEventListener('resize', place);
    document.addEventListener('mousedown', outside);
    window.addEventListener('keydown', esc);
    return () => { window.removeEventListener('resize', place); document.removeEventListener('mousedown', outside); window.removeEventListener('keydown', esc); };
  }, []);
  return (
    <div ref={box} className="conn-popover" role="dialog" aria-label="Connection" style={at}>
      <div className="conn-pop-head">
        <strong className="conn-pop-title">Connection</strong>
        <button type="button" className="btn conn-refresh" aria-disabled={refreshing === 'reading' || undefined} onClick={() => { if (refreshing !== 'reading') onRefresh(); }}>Refresh</button>
      </div>
      {connFacts(conn, info, project, fixture, stale || refreshing === 'reading').map(([k, v]) => (
        <div key={k} className="conn-kv"><span>{k}</span><span className={k === 'Status' ? 'conn-v' : 'conn-v mono'} role={k === 'Status' ? 'status' : undefined}>{k === 'Status' && refreshing === 'failed' ? `${v} · couldn't refresh` : v}</span></div>
      ))}
      {connDetails(conn).length > 0 && <details className="strip-details"><summary>Details</summary>{connDetails(conn).map((d) => <div key={d} className="mono">{d}</div>)}</details>}
    </div>
  );
}
