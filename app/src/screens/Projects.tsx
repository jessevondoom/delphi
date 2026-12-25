// The list of projects (spec 151 §14.6, §17.1; prototype `.ws-menu`): one line for each, in the menu under the title bar's button and, the
// same, on the start screen. A line is the only control in it. Nothing here moves.
import { useEffect, useRef, useState, type KeyboardEvent } from 'react';
import { lastLine, lineDot, shortcuts, type ProjectList } from '../projects.ts';
import { anchorUnder } from '../titlebar.ts';

/** Up and down move between the lines, round the ends; Enter and Space pick (a line is a button). */
function arrows(e: KeyboardEvent<HTMLDivElement>) {
  if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
  const all = [...e.currentTarget.querySelectorAll<HTMLButtonElement>('button.ws-opt')];
  if (!all.length) return;
  e.preventDefault();
  const at = all.indexOf(document.activeElement as HTMLButtonElement);
  all[(at + (e.key === 'ArrowDown' ? 1 : all.length - (at < 0 ? 0 : 1))) % all.length]?.focus();
}

/** `open`: the key of the project that is open. `focus`: the line that takes the focus when the list is first drawn with it. */
/** `held`: told that the pointer is on the list, or that it is being moved through with the keys, and when neither is so any more. */
export function ProjectLines({ list, open, connected, mac, focus = null, onPick, held }: { held?: (busy: boolean) => void; list: ProjectList | null; open: string | null; connected: boolean; mac: boolean; focus?: string | null; onPick: (key: string) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const focused = useRef<string | null>(null);
  const keys = shortcuts(list?.lines ?? []);
  const there = !!focus && !!list?.lines.some((l) => l.key === focus);
  useEffect(() => {
    // Once: a later read of the list never takes the focus from where the operator put it.
    if (!there || focused.current === focus) return;
    focused.current = focus;
    [...(box.current?.querySelectorAll?.<HTMLButtonElement>('button.ws-opt') ?? [])].find((b) => b.getAttribute('data-key') === focus)?.focus();
  }, [there, focus]);
  const hold = useRef({ over: false, keys: false });
  const tell = (now: Partial<{ over: boolean; keys: boolean }>) => { Object.assign(hold.current, now); held?.(hold.current.over || hold.current.keys); };
  useEffect(() => () => held?.(false), []); // eslint-disable-line react-hooks/exhaustive-deps
  const last = lastLine(list);
  return (
    <div ref={box} className="ws-list" onKeyDown={(e) => { tell({ keys: true }); arrows(e); }} onBlur={(e) => { if (!box.current?.contains(e.relatedTarget as Node | null)) tell({ keys: false }); }}
      onPointerEnter={() => tell({ over: true })} onPointerLeave={() => tell({ over: false })}>
      {(list?.lines ?? []).map((l) => {
        const n = keys.get(l.key);
        return (
          <button key={l.key} type="button" className="ws-opt" data-key={l.key} aria-current={l.key === open ? 'true' : undefined} title={l.under ? `${l.name} (${l.under})` : l.name} onClick={() => onPick(l.key)}>
            <span className="ws-opt-left">
              <span className={`live-dot ${lineDot(l, l.key === open, connected)}`} aria-hidden="true" />
              <span className="ws-name">{l.name}</span>
              {l.under && <span className="ws-under">({l.under})</span>}
            </span>
            {(l.waiting ?? 0) > 0 && <span className="badge warn" aria-label={`${l.waiting} waiting on you`}>{l.waiting}</span>}
            {l.status && <span className="ws-status">{l.status}</span>}
            {n !== undefined && <span className="kbd-hint" aria-label={`shortcut ${mac ? 'Command' : 'Control'} ${n}`}>{mac ? '⌘' : 'Ctrl+'}{n}</span>}
          </button>
        );
      })}
      {last && <div className="ws-last" role="status">{last}</div>}
    </div>
  );
}

/**
 * The menu, fixed under the title bar's button and never inside the bar, which is the window's drag region (spec 138a-A1). It opens with
 * the focus on the open project. A pick, Escape, a press outside and the button close it; Escape and a pick give the button the focus
 * back. `strip`: the strip that says what opens, which the menu is drawn under and never over (§17.1 item 5).
 */
export function SwitcherPanel({ anchor, strip, list, open, connected, mac, onPick, onClose, held }: {
  anchor: { current: Element | null }; strip: string; list: ProjectList | null; open: string | null; connected: boolean; mac: boolean; onPick: (key: string) => void; onClose: () => void; held?: (busy: boolean) => void;
}) {
  const [at, setAt] = useState(() => anchorUnder(anchor.current, typeof window === 'undefined' ? 0 : window.innerWidth));
  const box = useRef<HTMLDivElement>(null);
  const back = () => (anchor.current as HTMLElement | null)?.focus?.();
  useEffect(() => {
    const place = () => setAt(anchorUnder(anchor.current, window.innerWidth));
    place();
    window.addEventListener('resize', place);
    return () => window.removeEventListener('resize', place);
  }, [strip]);
  useEffect(() => {
    const outside = (e: MouseEvent) => {
      const t = e.target as Node | null;
      if (t && !box.current?.contains(t) && !anchor.current?.contains(t)) onClose();
    };
    const esc = (e: globalThis.KeyboardEvent) => { if (e.key === 'Escape') { back(); onClose(); } };
    document.addEventListener('mousedown', outside);
    window.addEventListener('keydown', esc);
    return () => { document.removeEventListener('mousedown', outside); window.removeEventListener('keydown', esc); };
  }, []);
  const lines = list?.lines ?? [];
  const focus = lines.find((l) => l.key === open)?.key ?? lines[0]?.key ?? null;
  return (
    <div ref={box} className="switcher" role="dialog" aria-label="Projects" style={at}>
      <ProjectLines list={list} open={open} connected={connected} mac={mac} focus={focus} held={held} onPick={(key) => { back(); onPick(key); }} />
    </div>
  );
}
