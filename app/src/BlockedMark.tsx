// The marks and the one question of spec 138b K3 (`blocked.ts` keeps the list and decides): a "rejected source" mark beside a link
// whose host the operator rejected, a footer line when the list could not be read, and the confirmation before such a link opens.
// Every word here is the app's own; the only text from outside is the matched host (checked by `listedHost`) and the address the
// operator is about to open, drawn through `addressShown`, so a look-alike or a hidden character is shown for what it is.
import { useEffect, useRef, useState, useSyncExternalStore } from 'react';
import { ClickGuard, GUARD_MS } from './card.ts';
import { addressShown, hostShown } from './inert.ts';
import { answerAsk, askingNow, blockedNow, rejectedHost, watchBlocked, type BlockedList } from './blocked.ts';

/** The window's list of rejected hosts, drawn again when it changes. */
export function useBlocked(): BlockedList {
  return useSyncExternalStore(watchBlocked, blockedNow, blockedNow);
}

/** The words of the mark, the app's own: what a screen reader and a test read. */
export const markWords = (host: string): string => `rejected source: ${host}`;
export const MARK_TITLE = 'You rejected this host as a source. Delphi does not fetch from it, and the app asks before it opens the link.';
export const NOT_READ = 'The list of hosts you rejected as sources could not be read, so no link here is marked. Links open as before.';

/** The mark beside a link whose host is rejected, or nothing. Pure: from the address and the list. */
export function MarkFor({ url, list }: { url: string; list: BlockedList }) {
  const host = rejectedHost(url, list);
  if (!host) return null;
  return <span className="chip warn rejected-mark" title={MARK_TITLE} data-rejected={host}>{markWords(host)}</span>;
}

/** [`MarkFor`] with the window's own list. */
export function RejectedMark({ url }: { url: string }) {
  return <MarkFor url={url} list={useBlocked()} />;
}

/** The view's footer line when the list could not be read; nothing otherwise. Pure. */
export function NoticeFor({ list }: { list: BlockedList }) {
  if (list.kind !== 'failed') return null;
  return <div className="muted blocked-notice" role="note" style={{ fontSize: 12 }}>{NOT_READ}</div>;
}

/** [`NoticeFor`] with the window's own list. */
export function BlockedNotice() {
  return <NoticeFor list={useBlocked()} />;
}

export type AskProps = { url: string; host: string; armed: boolean; onOpen: () => void; onCancel: () => void };

/**
 * The question before a link to a rejected host opens, as drawn: pure, from its props. Fixed words, the rejected host, the host the
 * address goes to and the whole address, each drawn through `addressShown`. "Open it" takes a click only once it is armed (the card's
 * guard, [`GUARD_MS`], H2's pattern), so a click meant for the link cannot land on it.
 */
export function AskBody({ url, host, armed, onOpen, onCancel }: AskProps) {
  const guard = { 'aria-disabled': !armed ? true : undefined, 'data-guard': armed ? undefined : 'wait' } as const;
  return (
    <div className="card gold open-ask" role="alertdialog" aria-label="Open a link to a host you rejected?" onKeyDown={(e) => { if (e.key === 'Escape') onCancel(); }}>
      <strong>This link goes to a host you rejected as a source.</strong>
      <dl className="facts">
        <div><dt>Rejected host</dt><dd className="mono">{host}</dd></div>
        <div><dt>The link's host</dt><dd className="mono">{hostShown(url) || '(none)'}</dd></div>
        <div><dt>Whole address</dt><dd className="mono" style={{ overflowWrap: 'anywhere' }}>{addressShown(url)}</dd></div>
      </dl>
      <div className="muted" style={{ fontSize: 12 }}>Delphi does not fetch from this host. Opening the link shows the page in your browser; nothing is fetched into Delphi.</div>
      <div className="row">
        <button type="button" className="btn small" {...guard} onClick={() => { if (armed) onOpen(); }}>Open it in your browser</button>
        <button type="button" className="btn small" autoFocus onClick={onCancel}>Do not open it</button>
      </div>
      {!armed && <span className="sr-only">The buttons take a click in a moment.</span>}
    </div>
  );
}

/** The window's one confirmation (spec 138b K3), drawn while an address to a rejected host waits ([`askingNow`]). */
export function OpenAsk() {
  const waiting = useSyncExternalStore(watchBlocked, askingNow, askingNow);
  const guard = useRef(new ClickGuard(() => Date.now()));
  const [, tick] = useState(0);
  guard.current.relayout(waiting ? `${waiting.host}\n${waiting.url}` : '');
  const armed = !!waiting && guard.current.accepts();
  useEffect(() => {
    if (!waiting || armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current.wait()));
    return () => clearTimeout(t);
  }, [waiting, armed]);
  if (!waiting) return null;
  return <AskBody url={waiting.url} host={waiting.host} armed={armed} onOpen={() => answerAsk(true)} onCancel={() => answerAsk(false)} />;
}
