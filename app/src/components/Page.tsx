import { Fragment, useLayoutEffect, useRef, type ReactNode } from 'react';

/** The prototype's shared page primitives (specs/151 §1, `view-head`, `narrow-col`, `split`, `breadcrumbs`). Nothing here moves. */

/** A screen's bordered head bar: a 16px title, a muted sans line under it, and a right-hand slot (pills, buttons). */
export function PageHead({ title, sub, right }: { title: ReactNode; sub?: ReactNode; right?: ReactNode }) {
  return (
    <div className="view-head">
      <div className="view-head-text">
        <h1 className="view-title">{title}</h1>
        {sub !== undefined && sub !== '' && <div className="view-sub">{sub}</div>}
      </div>
      {right !== undefined && <div className="view-head-right">{right}</div>}
    </div>
  );
}

/** A centred column: 820px wide by default, 920 to 980 for the wider front pages. */
export function Narrow({ width = 820, children }: { width?: 820 | 920 | 940 | 980; children: ReactNode }) {
  return <div className="narrow-col" style={{ maxWidth: width }}>{children}</div>;
}

/** A 320px list beside the selected item's detail. The detail pane has the one scroll of what is drawn in it. `of` names the item it
 * shows: another one is drawn from its top, so a card opened from the end of the last one never starts at its answer buttons. */
export function Split({ list, detail, label, of }: { list: ReactNode; detail: ReactNode; label: string; of?: string }) {
  const pane = useRef<HTMLDivElement | null>(null);
  useLayoutEffect(() => { if (pane.current) pane.current.scrollTop = 0; }, [of]);
  return (
    <div className="split">
      <div className="split-list" role="list" aria-label={label}>{list}</div>
      <div className="split-detail" ref={pane}>{detail}</div>
    </div>
  );
}

/** One row of a `Split` list; the active one is drawn on the panel with a line border. */
export function SplitRow({ active, onPick, disabled, children, row }: { active: boolean; onPick: () => void; disabled?: boolean; children: ReactNode; row?: string }) {
  return (
    <button type="button" role="listitem" className={active ? 'split-row active' : 'split-row'} aria-current={active ? 'true' : undefined} disabled={disabled} onClick={onPick} data-row={row}>
      {children}
    </button>
  );
}

/** Breadcrumbs: every level is a button, the last one is the current item; `›` between them. */
export function Crumbs({ trail }: { trail: { label: ReactNode; go?: () => void }[] }) {
  return (
    <nav className="breadcrumbs" aria-label="Breadcrumb">
      {trail.map((c, i) => {
        const last = i === trail.length - 1;
        return (
          <Fragment key={i}>
            {i > 0 && <span className="crumb-sep" aria-hidden="true">›</span>}
            <button type="button" className={last ? 'crumb-btn current' : 'crumb-btn'} aria-current={last ? 'page' : undefined} onClick={last ? undefined : c.go}>{c.label}</button>
          </Fragment>
        );
      })}
    </nav>
  );
}
