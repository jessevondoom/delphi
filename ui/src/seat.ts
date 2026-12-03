// The driver seat (`specs/136` §3.2): one console drives a workspace at a time. Both of this console's connections claim it with
// one instance; each reply's generation and daemon instance go with the next claim; `--take` goes with the first claim only.
import { randomBytes } from 'node:crypto';

export const DRIVER_SEAT_HELD = -32010;
export const DRIVER_SEAT_LOST = -32011;

export type Role = 'command' | 'events';
export type Refusal = { kind: 'held' | 'lost'; tty: string; since: string };

export const NO_SEAT_NOTICE = 'this daemon keeps no driver seat; another console may be open (delphi daemon restart runs the new one)';

export class Seat {
  readonly instance = randomBytes(16).toString('hex');
  generation?: number;
  daemon?: string;
  /** Whether the daemon keeps a seat: unknown until the first reply. */
  keeps: boolean | null = null;

  constructor(private take: boolean, readonly tty: string) {}

  /** The `driver` object for one claim. `take` is sent once, on the first claim of the process, never on a reconnect. */
  claim(role: Role): Record<string, unknown> {
    const d: Record<string, unknown> = { instance: this.instance, role, tty: this.tty };
    if (this.generation !== undefined) { d.generation = this.generation; d.daemon = this.daemon; }
    if (this.take) { d.take = true; this.take = false; }
    return d;
  }

  /** Keep what a granted `hello` says. A reply without `seat` is an older daemon that keeps none (§3.2 item 11). */
  accept(reply: any): boolean {
    const s = reply?.seat;
    this.keeps = typeof s?.generation === 'number';
    if (this.keeps) { this.generation = s.generation; this.daemon = reply.instance; }
    return this.keeps;
  }
}

/** A seat refusal from a `hello`, or null for any other error. */
export function seatRefusal(e: any): Refusal | null {
  if (e?.code !== DRIVER_SEAT_HELD && e?.code !== DRIVER_SEAT_LOST) return null;
  return { kind: e.code === DRIVER_SEAT_HELD ? 'held' : 'lost', tty: String(e.data?.tty ?? ''), since: String(e.data?.since ?? '') };
}

const clean = (s: string) => s.replace(/[\u0000-\u001f\u007f-\u009f]/g, '');
const pad = (n: number) => String(n).padStart(2, '0');

/** `since` as the words show it: the local clock time, with the date when it is not today. */
export function sinceShown(since: string, now = new Date()): string {
  const t = new Date(since);
  if (Number.isNaN(t.getTime())) return 'earlier';
  const day = (d: Date) => `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  const clock = `${pad(t.getHours())}:${pad(t.getMinutes())}`;
  return day(t) === day(now) ? clock : `${day(t)} ${clock}`;
}

const where = (r: Refusal) => clean(r.tty) || 'another terminal';

/** The refusal at start (§3.2 item 9). `takeCommand` is `delphi <selector> --take`, from `delphi`. */
export function heldAtStartText(name: string, r: Refusal, takeCommand?: string, now = new Date()): string {
  if (r.kind === 'lost') return `Another console has driven "${clean(name)}" since this one claimed it. This one has stopped.`;
  const take = takeCommand ? `take it over here with: ${clean(takeCommand)}` : 'take it over here with --take';
  return `A console is already open for "${clean(name)}" on ${where(r)} (since ${sinceShown(r.since, now)}). Use that one, or ${take}. To watch without typing, use the desktop app.`;
}

/** The line a console prints when its reconnect is refused (§3.2 item 9). */
export function nowOpenText(name: string, r: Refusal, now = new Date()): string {
  if (r.kind === 'lost') return `Another console has driven "${clean(name)}" since this one lost its connection. This one has stopped.`;
  return `The console for "${clean(name)}" is now open on ${where(r)} (since ${sinceShown(r.since, now)}). This one has stopped.`;
}
