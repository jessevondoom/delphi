import type { ReactNode } from 'react';
import type { Screen } from '../prefs.ts';

export type NavItem = { key: Screen; label: string; icon: ReactNode };
export type NavGroup = { id: string; title: string; items: NavItem[] };

/** A sidebar item's 15px stroke icon, its paths copied from the prototype's nav (specs/151 §1). */
const Icon = ({ children }: { children: ReactNode }) => (
  <svg className="nav-icon" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.4" aria-hidden="true">{children}</svg>
);
const round = { strokeLinecap: 'round', strokeLinejoin: 'round' } as const;

/**
 * The sidebar (spec 138b-A8 §19.3 item 1, over specs/151 §2.1): Chat, Decisions, Councils; Library, Work Output; History, Agents &
 * Skills; then Settings. "Research" is named "Library" (its pages stay `specs/097`'s). Missions and Handoffs left the sidebar: they are
 * reached from History's timeline (`HISTORY_AREA`), where §19.7 puts them: missions as chapters, handoffs as moments.
 */
export const NAV_GROUPS: NavGroup[] = [
  {
    id: 'now',
    title: 'NOW',
    items: [
      { key: 'activity', label: 'Chat', icon: <Icon><path d="M2.5 3.5h11v7.5h-6l-3 2.2v-2.2h-2z" strokeLinejoin="round" /></Icon> },
      { key: 'work', label: 'Decisions', icon: <Icon><circle cx="8" cy="8" r="5.5" /><path d="M5.6 8.1l1.7 1.7 3.3-3.5" {...round} /></Icon> },
      { key: 'council', label: 'Councils', icon: <Icon><circle cx="5.5" cy="5.5" r="2" /><circle cx="10.8" cy="6.2" r="1.7" /><path d="M2.3 12.5c.4-2 1.8-3 3.2-3s2.8 1 3.2 3M9.2 12.5c.3-1.4 1.3-2.2 2.4-2.2s2 .8 2.2 2.2" strokeLinecap="round" /></Icon> },
    ],
  },
  {
    id: 'knowledge',
    title: 'KNOWLEDGE',
    items: [
      { key: 'encyclopedia', label: 'Library', icon: <Icon><path d="M3 3h4.5c.3 0 .5.2.5.5v9.5l-1-.5H3V3zM13 3H8.5c-.3 0-.5.2-.5.5v9.5l1-.5H13V3z" strokeLinejoin="round" /></Icon> },
      { key: 'output', label: 'Work Output', icon: <Icon><rect x="2.5" y="3" width="11" height="2.6" rx="0.6" /><path d="M3.5 5.6v7.4h9V5.6M6.5 8.5h3" strokeLinecap="round" /></Icon> },
    ],
  },
  {
    id: 'archive',
    title: 'ARCHIVE & TEAM',
    items: [
      { key: 'history', label: 'History', icon: <Icon><path d="M3 8a5 5 0 1 0 1.4-3.5M3 2.8v2.4h2.4" {...round} /><path d="M8 5.2v3l2 1.2" strokeLinecap="round" /></Icon> },
      { key: 'agents', label: 'Agents & Skills', icon: <Icon><circle cx="6.2" cy="5.5" r="2.2" /><path d="M2.5 13c.5-2.2 2-3.3 3.7-3.3s3.2 1.1 3.7 3.3M11.5 6.5v3M10 8h3" strokeLinecap="round" /></Icon> },
    ],
  },
];

/**
 * The screens of History (§19.7 items 1 and 4, slice V5): the timeline, and the Missions and Handoffs views its chapters and handoff
 * moments open, each with a way back to the timeline. The sidebar's History item is current on each.
 */
export const HISTORY_AREA: readonly { key: Screen; label: string }[] = [
  { key: 'history', label: 'Timeline' },
  { key: 'missions', label: 'Missions' },
  { key: 'handoffs', label: 'Handoffs' },
];

/** The sidebar item that is current for a screen: History for each screen of its area, the screen's own item otherwise. */
export const navKeyOf = (screen: Screen): Screen => (HISTORY_AREA.some((a) => a.key === screen) ? 'history' : screen);

export const FOOTER_ITEM: NavItem = {
  key: 'settings',
  label: 'Settings',
  icon: <Icon><circle cx="8" cy="8" r="2.2" /><path d="M8 2.2v1.3M8 12.5v1.3M2.2 8h1.3M12.5 8h1.3M3.9 3.9l.9.9M11.2 11.2l.9.9M12.1 3.9l-.9.9M4.8 11.2l-.9.9" strokeLinecap="round" /></Icon>,
};

/**
 * The logo and the wordmark (spec 151 §14.5): prototype v2's lockup, its two images copied shape for shape (`.brand-lockup-dark`,
 * `.brand-lockup-light`). The three circles are screened over each other on dark and multiplied on light, inside the image alone
 * (`isolation`). Nothing is fetched: the word is text in the machine's monospaced font until the fonts row is built. A change here is a
 * change of the prototype first (§14.2 rule 3).
 */
const LOCKUP = {
  dark: { fills: ['#0099FF', '#FF1A53', '#00E676'], blend: 'screen', word: '#9AA1AC' },
  light: { fills: ['#00AEEF', '#EC008C', '#FFF200'], blend: 'multiply', word: '#5C6370' },
} as const;
export function Lockup({ light }: { light: boolean }) {
  const { fills, blend, word } = LOCKUP[light ? 'light' : 'dark'];
  return (
    <svg role="img" aria-label="DELPHI" width="144" height="22" viewBox="0 0 160 24" style={{ isolation: 'isolate' }}>
      <g>{fills.map((fill, i) => <circle key={fill} cx={12 + 14 * i} cy="12" r="10" fill={fill} style={{ mixBlendMode: blend }} />)}</g>
      <text x="64" y="16.5" fill={word} fontFamily="'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace" fontSize="13" fontWeight="500" letterSpacing="3.5">DELPHI</text>
    </svg>
  );
}

/** The titlebar's sidebar toggle: the prototype's "panel" icon. */
export const PanelIcon = () => (
  <svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.35"><rect x="1.75" y="2.5" width="12.5" height="11" rx="2" /><line x1="6" y1="2.5" x2="6" y2="13.5" /></svg>
);

/** The switcher's chevron. */
export const Chevron = () => (
  <svg aria-hidden="true" width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.5"><path d="M3 4.5L6 7.5L9 4.5" strokeLinecap="round" strokeLinejoin="round" /></svg>
);

/** The words read for a count badge or a live dot (spec 151 §9.6): a number of waiting items, or how many Councils are in session. */
export const navName = (label: string, count?: number | string, live?: number): string | undefined =>
  count !== undefined ? `${label}, ${count} waiting for you` : live ? `${label}, ${live} ${live === 1 ? 'council' : 'councils'} in session` : undefined;

/**
 * One sidebar item: icon and label on the left; on the right a count (Decisions only: what waits on you, `?` when the daemon cannot say),
 * or a 7px live dot while `live` Councils are in round 1 or 2 (§9.6, OD-3): no number drawn, nothing at all when none is live. The dot
 * fades slowly in CSS alone and is solid under reduce motion (the root's `still` class and the media query).
 */
export function NavButton({ item, current, count, live, onOpen }: { item: NavItem; current: boolean; count?: number | string; live?: number; onOpen: () => void }) {
  const name = navName(item.label, count, live);
  return (
    <button type="button" className="menu-item" aria-current={current ? 'page' : undefined} aria-label={name} title={name} onClick={onOpen}>
      <span className="nav-left">{item.icon}<span>{item.label}</span></span>
      {count !== undefined && <span className="menu-badge">{count}</span>}
      {count === undefined && !!live && <span className="nav-live" aria-hidden="true" />}
    </button>
  );
}
