// The composer's @ list (spec 151-A3 §11.1 item 3, §11.6; slice S8): the hook the composer calls and the listbox it draws. The text
// box keeps focus the whole time (the list is pointed at by `aria-activedescendant`, and a click on a row does not take focus). Nothing
// here moves: the list appears and goes with no animation or transition, so reduce motion has nothing to still. The names come from
// the bridge's `info` (the theme's roles, the read the window already makes); the roles are the composer's own `session.snapshot` read.
// No daemon read, method or grant is added.
import { useEffect, useId, useState, type KeyboardEvent, type ReactNode, type SyntheticEvent } from 'react';
import type { Bridge } from '../bridge.ts';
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

type Args = { bridge: Bridge | null; roles: readonly string[]; typed: string; setTyped: (s: string) => void; setRole: (r: string) => void; disabled?: boolean };

/**
 * The @ autocomplete for one text box. `input` is spread on the text box (keys, caret, and the ARIA that ties it to the list); `list`
 * is drawn under it, `null` while closed. Picking calls `setRole` exactly as the `To` picker's change does, and `setTyped` with the
 * leading `@word` and one following space removed.
 */
export function useAtComplete({ bridge, roles, typed, setTyped, setRole, disabled }: Args): { input: Record<string, unknown>; list: ReactNode } {
  const [names, setNames] = useState<Info['roles'] | null>(null);
  // The caret as last reported for a given text; for any other text (just typed, or set from outside) the caret is at its end.
  const [caret, setCaret] = useState<{ text: string; at: number } | null>(null);
  const [active, setActive] = useState(0);
  // The `@word` the operator closed the list on with Esc; it stays closed until that word changes.
  const [closedOn, setClosedOn] = useState<string | null>(null);
  const id = `at-${useId().replace(/[^A-Za-z0-9_-]/g, '')}`;

  useEffect(() => {
    if (!bridge) return;
    let gone = false;
    void bridge.info().then((i) => { if (!gone) setNames(i.roles); }).catch(() => {});
    return () => { gone = true; };
  }, [bridge]);

  const query = disabled ? null : atQuery(typed, caret && caret.text === typed ? caret.at : typed.length);
  const word = query === null ? null : `@${query}`;
  const rows = query === null || word === closedOn ? [] : atMatches(atRoles(roles, names), query);
  const open = rows.length > 0;
  const current = open ? Math.min(Math.max(active, 0), rows.length - 1) : -1;

  useEffect(() => { setActive(0); }, [query]);
  useEffect(() => { if (word === null) setClosedOn(null); }, [word]);

  const pick = (r: AtRole) => {
    setRole(r.role);
    setTyped(atPick(typed));
    setCaret(null);
  };
  const onSelect = (e: SyntheticEvent<HTMLTextAreaElement>) => {
    const t = e.currentTarget;
    setCaret({ text: t.value, at: t.selectionStart ?? t.value.length });
  };
  const onKeyDown = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (!open || e.nativeEvent?.isComposing) return;
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); setActive(atMove(current, rows.length, e.key)); }
    else if ((e.key === 'Enter' && !e.shiftKey && !e.altKey && !e.ctrlKey && !e.metaKey) || (e.key === 'Tab' && !e.shiftKey)) { e.preventDefault(); pick(rows[current]); }
    else if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); setClosedOn(word); }
  };

  const input: Record<string, unknown> = {
    role: 'combobox', 'aria-autocomplete': 'list', 'aria-expanded': open, onKeyDown, onSelect,
    ...(open ? { 'aria-controls': id, 'aria-activedescendant': `${id}-${current}` } : {}),
  };
  return { input, list: open ? <AtList id={id} rows={rows} active={current} onPick={pick} onHover={setActive} /> : null };
}
