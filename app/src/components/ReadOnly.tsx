// What stands where the composer would be when nothing new is started in what the window shows (spec 138b §21.2 items 2, 4 and 7), and the
// daemon's notices under the title bar (§23.1 item 3, §23.2). Both only say something: the one button here opens the project that is open
// again, which starts nothing in the conversation that is read. A notice is the daemon's own sentence, with no text of a timer or a task.
import { useState } from 'react';
import { CopyButton } from '../screens/Start.tsx';
import { NO_PROJECT_WORDS, OUTSIDE_WORDS, PASSED_OVER, type ReadOnly } from '../projects.ts';
import { PERMISSIONS } from '../permissions.ts';
import { escapeHidden } from '../inert.ts';
import { Words } from './OpenStrip.tsx';

/** The command that lets this app start work: with its own name when that is of the daemon's form (spec 151 §14.7 item 3). */
export const controlCommand = (key: string | null | undefined): string => `delphi app grant ${key && /^app-[0-9a-f]{6}$/.test(key) ? `'${key}'` : '<name>'} control`;
const PERMISSION = PERMISSIONS.find(([, grant]) => grant === 'control')![0];

/** `onOpen`: open this project's own conversation, or, for a key that may only read, try again once the command was run. */
export function ReadOnlyNote({ why, keyName, onOpen, onHistory }: { why: ReadOnly; keyName?: string | null; onOpen?: () => void; onHistory?: () => void }) {
  return (
    <section className="card composer read-only" role="note" aria-label="Read only">
      {why === 'no_control' ? (
        <>
          <div>This app may only read this project: its permission “{PERMISSION}” is off. To give it, run this in a terminal:</div>
          <CopyButton command={controlCommand(keyName)} />
        </>
      ) : <div>{why === 'no_project' ? NO_PROJECT_WORDS : OUTSIDE_WORDS}</div>}
      {(onOpen || onHistory) && (
        <div className="row">
          {onHistory && <button type="button" className="btn small" onClick={onHistory}>Show its History</button>}
          {onOpen && <button type="button" className="btn small" onClick={onOpen}>{why === 'no_control' ? 'Try again' : 'Open this project’s conversation'}</button>}
        </div>
      )}
    </section>
  );
}

/** `notices` of `session.snapshot`: sentences the daemon wrote, each once. */
export function noticesOf(session: unknown): string[] {
  const list = (session as { notices?: unknown } | null)?.notices;
  return Array.isArray(list) ? [...new Set(list.filter((n): n is string => typeof n === 'string' && n.trim() !== ''))] : [];
}

/** How many are drawn at once; the rest are behind one line. */
const AT_ONCE = 2;

/** The notices of the Delphi this window shows. One that was dismissed stays away for as long as it says the same. */
export function Notices({ notices, passedOver }: { notices: readonly string[]; passedOver: boolean }) {
  const [gone, setGone] = useState<ReadonlySet<string>>(new Set());
  const all = [...(passedOver ? [PASSED_OVER] : []), ...notices].filter((n) => !gone.has(n));
  if (!all.length) return null;
  const line = (n: string) => (
    <div key={n} className="notice-line">
      <span><Words s={escapeHidden(n)} /></span>
      <button type="button" className="btn small" aria-label={`Dismiss: ${escapeHidden(n)}`} onClick={() => setGone((g) => new Set(g).add(n))}>Dismiss</button>
    </div>
  );
  const rest = all.slice(AT_ONCE);
  return (
    <div className="notices" role="status" aria-label="Notices">
      {all.slice(0, AT_ONCE).map(line)}
      {rest.length > 0 && <details><summary>{rest.length} more</summary>{rest.map(line)}</details>}
    </div>
  );
}
