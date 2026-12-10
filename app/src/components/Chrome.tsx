import type { Screen } from '../prefs.ts';

export type NavItem = { key: Screen; label: string };
export type NavGroup = { id: string; title: string; items: NavItem[] };

/** Option B 4-group sidebar navigation (specs/151 §2.1). */
export const NAV_GROUPS: NavGroup[] = [
  {
    id: 'now',
    title: 'NOW',
    items: [
      { key: 'activity', label: 'Chat' },
      { key: 'work', label: 'Decisions' },
      { key: 'council', label: 'Councils' },
    ],
  },
  {
    id: 'knowledge',
    title: 'KNOWLEDGE',
    items: [
      { key: 'encyclopedia', label: 'Research' },
      { key: 'missions', label: 'Missions' },
      { key: 'output', label: 'Work Output' },
    ],
  },
  {
    id: 'archive',
    title: 'ARCHIVE',
    items: [
      { key: 'history', label: 'History' },
      { key: 'handoffs', label: 'Handoffs' },
    ],
  },
  {
    id: 'team',
    title: 'TEAM',
    items: [
      { key: 'agents', label: 'Agents & Skills' },
    ],
  },
];

export const FOOTER_ITEM: NavItem = { key: 'settings', label: 'Settings' };
