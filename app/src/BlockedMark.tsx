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

/** The footer words when entries of the list were left out (red-team read of #1073, P2): never dropped silently. */
export const droppedWords = (n: number): string => `${n.toLocaleString('en')} ${n === 1 ? 'entry' : 'entries'} of the list of hosts you rejected could not be matched by this app, so links to ${n === 1 ? 'it' : 'them'} are not marked.`;

/** The view's footer line when the list could not be read, or when entries of it were left out; nothing otherwise. Pure. */
export function NoticeFor({ list }: { list: BlockedList }) {
  const words = list.kind === 'failed' ? NOT_READ : list.kind === 'read' && list.dropped > 0 ? droppedWords(list.dropped) : null;
  if (!words) return null;
  return <div className="muted blocked-notice" role="note" style={{ fontSize: 12 }}>{words}</div>;
}

/** [`NoticeFor`] with the window's own list. */
export function BlockedNotice() {
  return <NoticeFor list={useBlocked()} />;
}

/** `host`: the listed host the link matched; `null` when the bridge could not read the list, and every link asks. */
export type AskProps = { url: string; host: string | null; armed: boolean; onOpen: () => void; onCancel: () => void };
export const UNREAD_WORDS = 'The list of hosts you rejected as sources could not be read, so this app cannot tell whether this link goes to one.';

/**
 * The question before a link to a rejected host opens, as drawn: pure, from its props. Fixed words, the rejected host, the host the
 * address goes to and the whole address, each drawn through `addressShown`. "Open it" takes a click only once it is armed (the card's
 * guard, [`GUARD_MS`], H2's pattern), so a click meant for the link cannot land on it.
 */
export function AskBody({ url, host, armed, onOpen, onCancel }: AskProps) {
  const guard = { 'aria-disabled': !armed ? true : undefined, 'data-guard': armed ? undefined : 'wait' } as const;
  return (
    <div className="card gold open-ask" role="alertdialog" aria-label={host ? 'Open a link to a host you rejected?' : 'Open a link while the rejected-source list could not be read?'} onKeyDown={(e) => { if (e.key === 'Escape') onCancel(); }}>
      <strong>{host ? 'This link goes to a host you rejected as a source.' : UNREAD_WORDS}</strong>
      <dl className="facts">
        {host && <div><dt>Rejected host</dt><dd className="mono">{host}</dd></div>}
        <div><dt>The link's host</dt><dd className="mono">{hostShown(url) || '(none)'}</dd></div>
        <div><dt>Whole address</dt><dd className="mono" style={{ overflowWrap: 'anywhere' }}>{addressShown(url)}</dd></div>
      </dl>
      <div className="muted" style={{ fontSize: 12 }}>{host ? 'Delphi does not fetch from this host. ' : ''}Opening the link shows the page in your browser; nothing is fetched into Delphi.</div>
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
  // The question, and whether its token has come: each change starts the 500 ms again, so "Open it" waits past the bridge's own count.
  guard.current.relayout(waiting ? `${waiting.id}\n${waiting.ready}` : '');
  const armed = !!waiting && waiting.ready && guard.current.accepts();
  useEffect(() => {
    if (!waiting || armed) return;
    const t = setTimeout(() => tick((n) => n + 1), Math.max(GUARD_MS, guard.current.wait()));
    return () => clearTimeout(t);
  }, [waiting, armed]);
  if (!waiting) return null;
  // Keyed on the question: a second one is a new dialog, so its focus and Escape work again (red-team read of #1073, P2).
  return <AskBody key={waiting.id} url={waiting.url} host={waiting.host} armed={armed} onOpen={() => answerAsk(true)} onCancel={() => answerAsk(false)} />;
}
