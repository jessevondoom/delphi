// Links to rejected hosts (spec 138b K3, amendment 138b-A3 §14.2 item 2). The operator rejects a source's host on its card, and the
// daemon then refuses every fetch from it and its subdomains (spec 098-A1 S3). The window still draws links to such hosts, in pages,
// documents, claims and the encyclopedia: each one is drawn with a "rejected source" mark, and opening one asks first, once.
//
// The list is the daemon's `sources.blocked` read (`{hosts, covers_subdomains}`), read once per attach, on a resync or focus, and
// again on a source event (`App.tsx`). A failure to read it marks nothing and says so in the view's footer ([`BlockedNotice`]); it
// never blocks a link silently. Nothing from the list is ever drawn but the one host a link matched, and that only once it passed
// [`listedHost`]. The window's list decides the marks; the bridge's own copy (`src-tauri/src/open_gate.rs`) decides what `open_url`
// opens: a link to a rejected host, or any link while the bridge could not read its list, opens there only with the one-time token
// `open_ask` issued for it when the question was drawn.

/** What the window knows of the rejected hosts: not read yet (or no daemon that has the read), read, or a read that failed. `dropped`:
 * the entries of the reply left out (not a host this app can match, or past [`BLOCKED_MAX`]), said in the footer. */
export type BlockedList =
  | { kind: 'unread' }
  | { kind: 'read'; hosts: ReadonlySet<string>; subdomains: boolean; dropped: number }
  | { kind: 'failed' };

/** The most hosts the window keeps from one reply. */
export const BLOCKED_MAX = 10_000;
/** The longest host name DNS allows. */
const HOST_MAX = 253;
/** A host as the daemon lists it: ASCII labels (a Unicode host in its punycode form), lower case, no empty label. */
const LISTED = /^[a-z0-9_](?:[a-z0-9_-]*[a-z0-9_])?(?:\.[a-z0-9_](?:[a-z0-9_-]*[a-z0-9_])?)*$/;

/** A listed host checked for shape: lower case, one trailing dot dropped, ASCII labels only. `null` for anything else. */
export function listedHost(h: unknown): string | null {
  if (typeof h !== 'string') return null;
  const s = h.toLowerCase().replace(/\.$/, '');
  return s.length > 0 && s.length <= HOST_MAX && LISTED.test(s) ? s : null;
}

/** The list from a `sources.blocked` reply; `failed` when the reply is not of the daemon's shape. An entry not of a host's shape is left
 * out, and so is every one past [`BLOCKED_MAX`], but never silently: `dropped` counts them, and the views' footers say so (red-team
 * read of #1073, P2). `covers_subdomains` other than `false` covers them: the daemon's own rule is that a rejection does, and a reply
 * that says less is not taken to say they are allowed. */
export function blockedOf(reply: unknown): BlockedList {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (!reply || typeof reply !== 'object' || !Array.isArray(r.hosts)) return { kind: 'failed' };
  const hosts = new Set<string>();
  let dropped = Math.max(0, r.hosts.length - BLOCKED_MAX);
  for (const h of r.hosts.slice(0, BLOCKED_MAX)) {
    const s = listedHost(h);
    if (s) hosts.add(s);
    else dropped++;
  }
  return { kind: 'read', hosts, subdomains: r.covers_subdomains !== false, dropped };
}

/**
 * The host a web address goes to, in its ASCII form, as the browser will look it up; `null` when there is none. The authority is
 * split as `open_url`'s `web_address` splits it (`src-tauri/src/lib.rs`: `http://` or `https://`, up to the first `/`, `?` or `#`,
 * the host before the first `:`), and that check refuses userinfo and an empty host, so such an address is never opened. To mark,
 * this reads wider than `web_address` admits, never narrower: the scheme in any case, a backslash ending the authority as a browser
 * ends it, and with userinfo the host after its last `@`, which is where a browser would go. The host is then put in its ASCII form by
 * the URL parser (IDNA): upper case and full-width letters (`ＥＶＩＬ.example`) become the host they stand for, and a look-alike from
 * another script (`еvil.example`, Cyrillic `е`) becomes its own punycode host, which is not the listed one. A trailing dot is dropped.
 */
export function hostOf(url: string): string | null {
  const m = /^https?:\/\//i.exec(url);
  if (!m) return null;
  const authority = url.slice(m[0].length).split(/[/?#\\]/)[0] ?? '';
  const host = authority.slice(authority.lastIndexOf('@') + 1).split(':')[0] ?? '';
  if (!host) return null;
  let ascii: string;
  try {
    ascii = new URL(`http://${host}/`).hostname;
  } catch {
    // A host the URL parser refuses is not one a browser opens; an ASCII one is still compared as it is written.
    if (!/^[\x21-\x7e]+$/.test(host)) return null;
    ascii = host.toLowerCase();
  }
  const s = ascii.replace(/\.+$/, '');
  return s || null;
}

/** The listed host a web address goes to, or one it is a subdomain of (the longest such), or `null`. Labels match whole and on ASCII:
 * `a.evil.example` matches `evil.example`; `notevil.example` and `evil.example.net` do not. */
export function rejectedHost(url: string, list: BlockedList): string | null {
  if (list.kind !== 'read' || list.hosts.size === 0) return null;
  const host = hostOf(url);
  if (!host) return null;
  if (list.hosts.has(host)) return host;
  if (!list.subdomains) return null;
  // Every parent of the host, longest first: `a.b.evil.example` tries `b.evil.example`, then `evil.example`, then `example`.
  for (let i = host.indexOf('.'); i >= 0; i = host.indexOf('.', i + 1)) {
    const parent = host.slice(i + 1);
    if (list.hosts.has(parent)) return parent;
  }
  return null;
}

// The window's one copy of the list, and the one address waiting for the operator's answer. Both are kept here, outside React, so the
// bridge's `openUrl` (wrapped in `bridge.ts`, `inertBridge`) and every view read the same list.

/** The question as the window draws it: the address, the listed host it matched (`null` when the list could not be read), whether
 * the token to open it has come (the button waits for it), and a number new with each question (the dialog's key). */
export type Asking = { id: number; url: string; host: string | null; ready: boolean };
type Ask = { view: Asking; token: string | null; reply: (open: boolean) => void };

let list: BlockedList = { kind: 'unread' };
let asking: Ask | null = null;
let asked = 0;
const listeners = new Set<() => void>();
const told = () => listeners.forEach((l) => l());

/** Listen for a change to the list or to the address waiting; returns the way to stop. For `useSyncExternalStore`. */
export function watchBlocked(l: () => void): () => void {
  listeners.add(l);
  return () => { listeners.delete(l); };
}
export const blockedNow = (): BlockedList => list;
export const askingNow = (): Asking | null => asking?.view ?? null;

function setBlocked(next: BlockedList): void {
  list = next;
  told();
}

/** Counts the reads, so that of two in flight only the newest one's answer is kept, and none once the list was forgotten. */
let generation = 0;
/** The read in flight, which an open waits for rather than judge by a list not yet read (red-team read of #1073, P1). */
let inflight: Promise<void> | null = null;

/**
 * Read the list through the bridge: `read` on the daemon's reply, `failed` on a refusal or a reply of another shape. A bridge with no
 * such read leaves it `unread`, which marks nothing and shows no failure: there is no daemon to have a list.
 */
export function readBlocked(read: (() => Promise<unknown>) | undefined): Promise<void> {
  const g = ++generation;
  if (!read) { inflight = null; setBlocked({ kind: 'unread' }); return Promise.resolve(); }
  const p: Promise<void> = read().then(
    (r) => { if (g === generation) setBlocked(blockedOf(r)); },
    () => { if (g === generation) setBlocked({ kind: 'failed' }); },
  ).finally(() => { if (inflight === p) inflight = null; });
  inflight = p;
  return p;
}

/** Forget the list (the window left the daemon, or is choosing another): nothing is marked until the next read, and a read still in
 * flight for the last daemon is not kept. A question still waiting is answered "do not open". */
export function forgetBlocked(): void {
  generation++;
  inflight = null;
  asking?.reply(false);
  setBlocked({ kind: 'unread' });
}

/** Whether an event is a source event, after which the list is read again: a `source.` or `sources.` event, a source card raised
 * (`decision.raised` of kind `source`, or of no kind said), or any decision answered (`decision.resolved`: a source card's answer names
 * the trust kind it chose, not that it was a source card). The read is cheap; a needless one costs nothing. */
export function isSourceEvent(e: { type: string; payload?: unknown }): boolean {
  if (/^sources?\./.test(e.type) || e.type === 'decision.resolved') return true;
  if (e.type !== 'decision.raised') return false;
  const kind = ((e.payload ?? {}) as Record<string, unknown>).kind;
  return kind === undefined || kind === 'source';
}

/** `open_url`'s refusal that asks (`open_gate::ASK`), matched whole: a listed host, or the bridge's list unread. */
const ASKS = /^ask before opening: (?:rejected host ([a-z0-9_.-]{1,253})|the rejected-source list could not be read)$/;

/** Opens an address (`open_url`), with the token of its question when it was asked. */
export type Opener = (url: string, token?: string | null) => Promise<void>;

/**
 * Open an address, asking first when it must (spec 138b K3: "`open_url` asks once before opening it"): when the window's list says its
 * host is rejected (or a subdomain of one), when that list could not be read, or when `open_url` itself refuses it with the words that
 * ask (the bridge judges by its own copy, and it is the bridge that decides). A read in flight is waited for first. Any other address
 * opens as before. The question is the window's one confirmation ([`askingNow`], drawn by `OpenAsk` in `BlockedMark.tsx`); its token
 * is asked of the bridge (`issue`, `open_ask`) when it is drawn, and `open_url` spends it on "Open it". A second question replaces the
 * first, which is then not opened.
 */
export async function openChecked(url: string, open: Opener, issue?: (url: string) => Promise<string>): Promise<void> {
  if (inflight) await inflight;
  const host = rejectedHost(url, list);
  if (!host && list.kind !== 'failed') {
    try {
      return await open(url, null);
    } catch (e) {
      const said = ASKS.exec(e instanceof Error ? e.message : String(e));
      if (!said) throw e;
      return ask(url, said[1] ?? null, open, issue);
    }
  }
  return ask(url, host, open, issue);
}

function ask(url: string, host: string | null, open: Opener, issue?: (url: string) => Promise<string>): Promise<void> {
  return new Promise<{ yes: boolean; token: string | null }>((resolve) => {
    asking?.reply(false);
    const me: Ask = { view: { id: ++asked, url, host, ready: !issue }, token: null, reply: (yes) => { if (asking === me) asking = null; told(); resolve({ yes, token: me.token }); } };
    asking = me;
    told();
    // The token, issued now that the question is drawn; the button waits for it, and its 500 ms count from its coming.
    issue?.(url).then((t) => { if (asking === me) { me.token = t; me.view = { ...me.view, ready: true }; told(); } }, () => {});
  }).then(({ yes, token }) => (yes ? open(url, token) : undefined));
}

/** The operator's answer to the address waiting: open it, or not. "Open" counts only once its token has come. */
export function answerAsk(open: boolean): void {
  if (open && asking && !asking.view.ready) return;
  asking?.reply(open);
}
