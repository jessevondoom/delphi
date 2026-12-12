// The composer's @ list (spec 151-A3 §11.1 item 3, §11.6; slice S8): the hook the composer calls and the listbox it draws. The text
// box keeps focus the whole time (the list is pointed at by `aria-activedescendant`, and a click on a row does not take focus). Nothing
// here moves: the list appears and goes with no animation or transition, so reduce motion has nothing to still. The names come from
// the window's `info` (the theme's roles, App's read); the roles are the composer's own `session.snapshot` read.
// No daemon read, method or grant is added.
import { useEffect, useId, useState, type KeyboardEvent, type ReactNode, type SyntheticEvent } from 'react';
import type { Info } from '../types.ts';
import { atMatches, atMove, atPick, atQuery, atRoles, type AtRole } from '../atComplete.ts';

/** The listbox: one option per role, its theme name and its role ID, the active one marked. Exported so tests draw it. */
export function AtList({ id, rows, active, onPick, onHover }: { id: string; rows: readonly AtRole[]; active: number; onPick: (r: AtRole) => void; onHover?: (i: number) => void }) {
  return (
    <ul className="at-list" role="listbox" id={id} aria-label="Send to">
      {rows.map((r, i) => (
        <li key={r.role} id={`${id}-${i}`} role="option" aria-selected={i === active} className={i === active ? 'at-option active' : 'at-option'}
          onMouseDown={(e) => e.preventDefault()} onMouseEnter={() => onHover?.(i)} onClick={() => onPick(r)}>
          <span className="at-name">{r.name}</span> <span className="time">{r.role}</span>
        </li>
      ))}
    </ul>
  );
}

/** The window's `info`, as the composer takes it. */
export type AtInfo = Info | null;

type Args = { info?: AtInfo; roles: readonly string[]; typed: string; setTyped: (s: string) => void; setRole: (r: string) => void; disabled?: boolean };

/** The polite line a screen reader hears as the list opens and narrows. */
export function atCountWords(open: boolean, n: number): string {
  return open ? `${n} ${n === 1 ? 'role matches' : 'roles match'}; arrows move, Enter or Tab picks, Esc closes` : '';
}

/**
 * The @ autocomplete for one text box. `input` is spread on the text box (keys, caret, and while the list is open the ARIA that ties
 * it to the list; the box keeps its own textbox role); `list` is drawn under it: a polite status line, always present so it is
 * announced, and the listbox while open. Picking calls `setRole` exactly as the `To` picker's change does, and `setTyped` with the
 * `@` through the caret removed (`atPick`). `info` is the window's `info` (App's), for the theme's names: no read of its own.
 */
export function useAtComplete({ info, roles, typed, setTyped, setRole, disabled }: Args): { input: Record<string, unknown>; list: ReactNode } {
  // The caret as last reported for a given text; for any other text (just typed, or set from outside) the caret is at its end.
  const [caret, setCaret] = useState<{ text: string; at: number } | null>(null);
  const [active, setActive] = useState(0);
  // The `@word` the operator closed the list on with Esc; it stays closed until that word changes.
  const [closedOn, setClosedOn] = useState<string | null>(null);
  const id = `at-${useId().replace(/[^A-Za-z0-9_-]/g, '')}`;

  const at = caret && caret.text === typed ? caret.at : typed.length;
  const query = disabled ? null : atQuery(typed, at);
  const word = query === null ? null : `@${query}`;
  const rows = query === null || word === closedOn ? [] : atMatches(atRoles(roles, info?.roles), query);
  const open = rows.length > 0;
  const current = open ? Math.min(Math.max(active, 0), rows.length - 1) : -1;

  useEffect(() => { setActive(0); }, [query]);
  useEffect(() => { if (word === null) setClosedOn(null); }, [word]);

  const pick = (r: AtRole) => {
    setRole(r.role);
    setTyped(atPick(typed, at));
    setCaret(null);
  };
  const onSelect = (e: SyntheticEvent<HTMLTextAreaElement>) => {
    const t = e.currentTarget;
    setCaret({ text: t.value, at: t.selectionStart ?? t.value.length });
  };
  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    // While an input method is composing, its keys are its own (Enter confirms the composition, not a pick).
    if (!open || e.nativeEvent?.isComposing || e.keyCode === 229) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setActive(atMove(current, rows.length, e.key)); }
    else if ((e.key === 'Enter' && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) || (e.key === 'Tab' && !e.shiftKey)) { e.preventDefault(); pick(rows[current]); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setClosedOn(word); }
  };

  const input: Record<string, unknown> = {
    onKeyDown, onSelect,
    ...(open ? { 'aria-autocomplete': 'list', 'aria-controls': id, 'aria-activedescendant': `${id}-${current}` } : {}),
  };
  return {
    input,
    list: <>
      <span className="sr-only" role="status" aria-live="polite">{atCountWords(open, rows.length)}</span>
      {open && <AtList id={id} rows={rows} active={current} onPick={pick} onHover={setActive} />}
    </>,
  };
}
