// Links to rejected hosts (spec 138b K3, amendment 138b-A3 §14.2 item 2). The operator rejects a source's host on its card, and the
// daemon then refuses every fetch from it and its subdomains (spec 098-A1 S3). The window still draws links to such hosts, in pages,
// documents, claims and the encyclopedia: each one is drawn with a "rejected source" mark, and opening one asks first, once.
//
// The list is the daemon's `sources.blocked` read (`{hosts, covers_subdomains}`), read once per attach and again on a source event
// (`App.tsx`). A failure to read it marks nothing and says so in the view's footer ([`BlockedNotice`]); it never blocks a link
// silently. Nothing from the list is ever drawn but the one host a link matched, and that only once it passed [`listedHost`].

/** What the window knows of the rejected hosts: not read yet (or no daemon that has the read), read, or a read that failed. */
export type BlockedList =
  | { kind: 'unread' }
  | { kind: 'read'; hosts: ReadonlySet<string>; subdomains: boolean }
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

/** The list from a `sources.blocked` reply; `failed` when the reply is not of the daemon's shape. A host not of a host's shape is left
 * out (it could match nothing a browser opens); at most [`BLOCKED_MAX`] are kept. `covers_subdomains` other than `false` covers them:
 * the daemon's own rule is that a rejection does, and a reply that says less is not taken to say they are allowed. */
export function blockedOf(reply: unknown): BlockedList {
  const r = (reply ?? {}) as Record<string, unknown>;
  if (!reply || typeof reply !== 'object' || !Array.isArray(r.hosts)) return { kind: 'failed' };
  const hosts = new Set<string>();
  for (const h of r.hosts.slice(0, BLOCKED_MAX)) {
    const s = listedHost(h);
    if (s) hosts.add(s);
  }
  return { kind: 'read', hosts, subdomains: r.covers_subdomains !== false };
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

type Ask = { view: { url: string; host: string }; reply: (open: boolean) => void };

let list: BlockedList = { kind: 'unread' };
let asking: Ask | null = null;
const listeners = new Set<() => void>();
const told = () => listeners.forEach((l) => l());

/** Listen for a change to the list or to the address waiting; returns the way to stop. For `useSyncExternalStore`. */
export function watchBlocked(l: () => void): () => void {
  listeners.add(l);
  return () => { listeners.delete(l); };
}
export const blockedNow = (): BlockedList => list;
export const askingNow = (): { url: string; host: string } | null => asking?.view ?? null;

function setBlocked(next: BlockedList): void {
  list = next;
  told();
}

/** Counts the reads, so that of two in flight only the newest one's answer is kept, and none once the list was forgotten. */
let generation = 0;

/**
 * Read the list through the bridge: `read` on the daemon's reply, `failed` on a refusal or a reply of another shape. A bridge with no
 * such read leaves it `unread`, which marks nothing and shows no failure: there is no daemon to have a list.
 */
export function readBlocked(read: (() => Promise<unknown>) | undefined): Promise<void> {
  const g = ++generation;
  if (!read) { setBlocked({ kind: 'unread' }); return Promise.resolve(); }
  return read().then(
    (r) => { if (g === generation) setBlocked(blockedOf(r)); },
    () => { if (g === generation) setBlocked({ kind: 'failed' }); },
  );
}

/** Forget the list (the window left the daemon, or is choosing another): nothing is marked until the next read, and a read still in
 * flight for the last daemon is not kept. A question still waiting is answered "do not open". */
export function forgetBlocked(): void {
  generation++;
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

/**
 * Open an address, asking first when its host is rejected (spec 138b K3: "`open_url` asks once before opening it"). An address whose
 * host is not on the list goes straight to `open`, as before. One whose host is waits for the operator's answer in the window's one
 * confirmation ([`askingNow`], drawn by `OpenAsk` in `BlockedMark.tsx`); a second such address replaces the first, which is then not
 * opened. `open` is the bridge's own `open_url`, which keeps its own checks; this adds a question, never a way around them.
 */
export function openChecked(url: string, open: (url: string) => Promise<void>): Promise<void> {
  const host = rejectedHost(url, list);
  if (!host) return open(url);
  return new Promise<boolean>((resolve) => {
    asking?.reply(false);
    asking = { view: { url, host }, reply: (yes) => { asking = null; told(); resolve(yes); } };
    told();
  }).then((yes) => (yes ? open(url) : undefined));
}

/** The operator's answer to the address waiting: open it, or not. Nothing when none waits. */
export function answerAsk(open: boolean): void {
  asking?.reply(open);
}
