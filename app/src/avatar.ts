// A role's look in the window (spec 111 §4), computed from what the daemon's CLI sent. Pure: no DOM, no table of the app's own
// beyond the built-in copy of the avatar library that stands in when the CLI could not be asked.
import builtIn from './avatar-spec.json' with { type: 'json' };
import type { AvatarSpec, Info } from './types.ts';

export const BUILT_IN = builtIn as unknown as AvatarSpec;
/** The six roles whose colours made the title bar's mark until spec 151 §14.5, in the order the operator chose (2026-11-14): lists of roles keep that order. */
export const MARK_ROLES = ['orchestrator', 'strategist', 'architect', 'scout', 'red-team', 'builder'];
const FALLBACK = { dark: '#94a3b8', light: '#475569' };

/**
 * Five roles' colours read under 4.5:1 as a name on the dark theme's grounds. The operator, 2026-12-24: "change the five colors to the
 * closest perceived match that meets needed contrast specs". Each is the nearest shade in OKLab with 4.5:1 on `--bg`, `--panel` and
 * `--hover`. Keyed by the shade that was too faint, so a better one from the daemon is drawn as sent. Here alone: the table is shared
 * with the terminal, which keeps its own.
 */
const READS_ON_DARK: Record<string, string> = {
  '#a855f7': '#b268ff', // orchestrator
  '#ef4444': '#f9514e', // red-team
  '#68798f': '#7890a3', // administrator
  '#3b82f6': '#3e8bfd', // assistant
  '#f43f5e': '#fc4a67', // advocate
};

export const spec = (info: Info | null): AvatarSpec => info?.avatar ?? BUILT_IN;

/**
 * A role's two light colours (spec 111 §4). A `delphi` that predates the fill sends an older, darker light colour and no fill;
 * for a role the built-in table knows, its pair is used then, so a name and a chip are never drawn from two different sets.
 */
function lightPair(info: Info | null, role: string): { text: string; fill: string } | null {
  const sent = spec(info).roles[role];
  const r = sent?.chassis_light_fill ? sent : BUILT_IN.roles[role] ?? sent;
  if (!r) return null;
  const text = r.chassis_light ?? r.chassis;
  return { text, fill: r.chassis_light_fill ?? text };
}

/** The colour a role's name is written in. A role the library does not know (a bundle's own) gets the neutral pair. */
export function colorOf(info: Info | null, role: string, light: boolean): string {
  if (light) return lightPair(info, role)?.text ?? FALLBACK.light;
  const sent = spec(info).roles[role]?.chassis ?? info?.roles[role]?.chassis ?? FALLBACK.dark;
  return READS_ON_DARK[sent.toLowerCase()] ?? sent;
}

/** The colour of a role's chip, bar or tint: its colour on dark, its brighter fill on light. */
export function fillOf(info: Info | null, role: string, light: boolean): string {
  if (light) return lightPair(info, role)?.fill ?? FALLBACK.light;
  return colorOf(info, role, false);
}

/** The name to show: what the CLI sent, else the role's id. */
export const nameOf = (info: Info | null, role: string): string => info?.roles[role]?.name || role;

/** The daemon's word for what an agent or a node is doing, as one of the avatar library's activities. */
export function activityOf(state: string): string {
  switch (state) {
    case 'waiting on you': return 'waiting_approval';
    case 'running': case 'working': return 'working';
    case 'thinking': return 'thinking_left';
    case 'escalated': case 'failed': return 'escalated';
    case 'done': return 'success';
    default: return 'idle';
  }
}

export type Face = { cells: [string, string, string]; mouth: number | null; activity: string };

/** The three cells of a role's badge for an activity, and which is the mouth. `face` overrides the cells (a one-off agent's own). */
export function faceOf(info: Info | null, role: string, activity: string, face?: string): Face {
  const r = spec(info).roles[role];
  const b = r?.badge[activity] ?? r?.badge.idle ?? { cells: '•_•', mouth: 1 };
  const src = face && activity === 'idle' ? face : b.cells;
  const c = Array.from(src);
  return { cells: [c[0] ?? ' ', c[1] ?? ' ', c[2] ?? ' '], mouth: face && activity === 'idle' ? 1 : b.mouth, activity };
}

/** The CSS class that carries an activity's motion. */
export function motionOf(activity: string): string {
  if (activity === 'waiting_approval') return 'wait';
  if (activity === 'thinking_left' || activity === 'thinking_right') return 'think';
  if (activity === 'idle' || activity === 'working') return '';
  return 'still';
}

// ---- Expression and motion (spec 111 §4) ----

/** A face starts a blink this long after its last one: a time of its own between the two, so no two faces blink together. */
export const BLINK_MIN_MS = 9000;
export const BLINK_MAX_MS = 33000;
/** How long each frame of a blink is held, and how long a thinking face looks each way. */
export const BLINK_FRAME_MS = 150;
export const PAN_MS = 900;

/** When the next blink starts, in ms from now: `rand` is a number in [0, 1), `Math.random()` by default. */
export function nextBlinkDelay(rand: number = Math.random()): number {
  const r = Number.isFinite(rand) ? Math.min(Math.max(rand, 0), 1) : 0.5;
  return Math.round(BLINK_MIN_MS + r * (BLINK_MAX_MS - BLINK_MIN_MS));
}

/** A face blinks while the agent is idle or working; every other expression holds. */
export const blinks = (activity: string): boolean => activity === 'idle' || activity === 'working';

/**
 * The frames of a role's blink, as three-cell faces: the table's `blink_steps`, else its one blink face. A one-off agent's own
 * face blinks mechanically: each eye becomes `-` and the mouth stays (spec 087 §3.2).
 */
export function blinkFrames(info: Info | null, role: string, face?: string): string[] {
  if (face) {
    const c = Array.from(face);
    return [[c[0] === ' ' ? ' ' : '-', c[1] ?? ' ', c[2] === ' ' ? ' ' : '-'].join('')];
  }
  const r = spec(info).roles[role];
  if (!r) return ['-_-'];
  if (r.blink_steps?.length) return r.blink_steps;
  return r.badge.blink ? [r.badge.blink.cells] : [];
}

