// A small HTML document for mounted view tests that run without a browser (red-team read of #1129, P1 g): enough of the DOM that
// `react-dom/client` mounts a view into it, runs its effects and delivers clicks, keys and pointer moves to its handlers. There is no
// layout engine: a node's "position" here is its path from the root (which parent, which child) and the height its style reserves,
// which is what the restart banner's steady layout promises (spec 138b AC-18). Not a general DOM: no parser, no selectors beyond
// what `find` and `all` do, no CSS.
type Listener = { fn: (e: FakeEvent) => void; capture: boolean };
export type FakeEvent = {
  type: string; target: Node; currentTarget: Node | null; relatedTarget?: Node | null; bubbles: boolean; cancelable: boolean;
  defaultPrevented: boolean; eventPhase: number; timeStamp: number; key?: string; button?: number; isTrusted: boolean;
  preventDefault(): void; stopPropagation(): void; stopImmediatePropagation?(): void; composedPath(): Node[];
};

const HTML_NS = 'http://www.w3.org/1999/xhtml';

class Node {
  parentNode: Node | null = null;
  childNodes: Node[] = [];
  listeners = new Map<string, Listener[]>();
  constructor(readonly nodeType: number, readonly nodeName: string, public ownerDocument: Doc | null) {}
  get firstChild(): Node | null { return this.childNodes[0] ?? null; }
  get lastChild(): Node | null { return this.childNodes[this.childNodes.length - 1] ?? null; }
  get nextSibling(): Node | null { const p = this.parentNode; return p ? p.childNodes[p.childNodes.indexOf(this) + 1] ?? null : null; }
  get previousSibling(): Node | null { const p = this.parentNode; return p ? p.childNodes[p.childNodes.indexOf(this) - 1] ?? null : null; }
  get parentElement(): Node | null { return this.parentNode && this.parentNode.nodeType === 1 ? this.parentNode : null; }
  appendChild<T extends Node>(n: T): T { return this.insertBefore(n, null); }
  insertBefore<T extends Node>(n: T, ref: Node | null): T {
    n.parentNode?.removeChild(n);
    const at = ref ? this.childNodes.indexOf(ref) : -1;
    if (at < 0) this.childNodes.push(n); else this.childNodes.splice(at, 0, n);
    n.parentNode = this;
    return n;
  }
  removeChild<T extends Node>(n: T): T {
    this.childNodes = this.childNodes.filter((c) => c !== n);
    n.parentNode = null;
    return n;
  }
  contains(n: Node | null): boolean { for (let x = n; x; x = x.parentNode) if (x === this) return true; return false; }
  get textContent(): string { return this.childNodes.map((c) => c.textContent).join(''); }
  set textContent(s: string) { for (const c of [...this.childNodes]) this.removeChild(c); if (s) this.appendChild(new Text(s, this.ownerDocument)); }
  addEventListener(type: string, fn: (e: FakeEvent) => void, opt?: boolean | { capture?: boolean }): void {
    const capture = typeof opt === 'boolean' ? opt : !!opt?.capture;
    const l = this.listeners.get(type) ?? [];
    l.push({ fn, capture });
    this.listeners.set(type, l);
  }
  removeEventListener(type: string, fn: (e: FakeEvent) => void, opt?: boolean | { capture?: boolean }): void {
    const capture = typeof opt === 'boolean' ? opt : !!opt?.capture;
    this.listeners.set(type, (this.listeners.get(type) ?? []).filter((l) => l.fn !== fn || l.capture !== capture));
  }
}

class Text extends Node {
  constructor(public data: string, doc: Doc | null) { super(3, '#text', doc); }
  get nodeValue(): string { return this.data; }
  set nodeValue(s: string) { this.data = s; }
  override get textContent(): string { return this.data; }
  override set textContent(s: string) { this.data = s; }
}

class Comment extends Node {
  constructor(public data: string, doc: Doc | null) { super(8, '#comment', doc); }
  override get textContent(): string { return ''; }
}

type Style = Record<string, string> & { setProperty(k: string, v: string): void; removeProperty(k: string): void };
const newStyle = (): Style => {
  const s = {} as Style;
  Object.defineProperty(s, 'setProperty', { value: (k: string, v: string) => { s[k] = v; }, enumerable: false });
  Object.defineProperty(s, 'removeProperty', { value: (k: string) => { delete s[k]; }, enumerable: false });
  return s;
};

export class Element extends Node {
  attributes = new Map<string, string>();
  style: Style = newStyle();
  readonly namespaceURI = HTML_NS;
  constructor(readonly tagName: string, doc: Doc | null) { super(1, tagName.toUpperCase(), doc); }
  get localName(): string { return this.tagName.toLowerCase(); }
  setAttribute(k: string, v: unknown): void { this.attributes.set(k, String(v)); }
  getAttribute(k: string): string | null { return this.attributes.get(k) ?? null; }
  hasAttribute(k: string): boolean { return this.attributes.has(k); }
  removeAttribute(k: string): void { this.attributes.delete(k); }
  setAttributeNS(_ns: string | null, k: string, v: unknown): void { this.setAttribute(k, v); }
  removeAttributeNS(_ns: string | null, k: string): void { this.removeAttribute(k); }
  get className(): string { return this.getAttribute('class') ?? ''; }
  focus(): void { if (this.ownerDocument) this.ownerDocument.activeElement = this; }
  blur(): void { if (this.ownerDocument) this.ownerDocument.activeElement = this.ownerDocument.body; }
  /** `tag.class` only: what the list's arrow keys ask for. */
  querySelectorAll(sel: string): Element[] {
    const [tag, cls = ''] = sel.split('.');
    const under = (n: Node): Element[] => n.childNodes.flatMap((c) => [...(c instanceof Element && c.tagName === tag && c.className.split(' ').includes(cls) ? [c] : []), ...under(c)]);
    return under(this);
  }
  get innerHTML(): string { return ''; }
  set innerHTML(_s: string) { this.textContent = ''; }
}

/** A `<select>` and its `<option>`s as a browser has them: `options` and `value`, and one option selected at a time. */
function choices(el: Element): Element {
  if (el.tagName === 'option') {
    let on = false;
    Object.defineProperties(el, {
      value: { get: () => el.getAttribute('value') ?? el.textContent, configurable: true },
      selected: { get: () => on, set: (v: boolean) => { if (v) for (const o of el.parentNode?.childNodes ?? []) if (o !== el) (o as unknown as { selected: boolean }).selected = false; on = v; }, configurable: true },
    });
  }
  if (el.tagName === 'select') {
    const opts = () => el.childNodes.filter((n) => (n as Element).tagName === 'option') as (Element & { selected?: boolean; value: string })[];
    Object.defineProperties(el, {
      options: { get: opts, configurable: true },
      value: { get: () => (opts().find((o) => o.selected) ?? opts()[0])?.value ?? '', set: (v: string) => { for (const o of opts()) o.selected = o.value === v; }, configurable: true },
    });
  }
  return el;
}

class Doc extends Node {
  documentElement: Element;
  body: Element;
  head: Element;
  activeElement: Element;
  defaultView: unknown = null;
  constructor() {
    super(9, '#document', null);
    this.documentElement = new Element('html', this);
    this.head = new Element('head', this);
    this.body = new Element('body', this);
    this.appendChild(this.documentElement);
    this.documentElement.appendChild(this.head);
    this.documentElement.appendChild(this.body);
    this.activeElement = this.body;
  }
  createElement(tag: string): Element { return choices(new Element(tag.toLowerCase(), this)); }
  createElementNS(_ns: string, tag: string): Element { return new Element(tag, this); }
  createTextNode(s: string): Text { return new Text(s, this); }
  createComment(s: string): Comment { return new Comment(s, this); }
  get visibilityState(): string { return 'visible'; }
  hasFocus(): boolean { return true; }
}

/** Install a document and a window on `globalThis` (once), for `react-dom/client`. Returns the document. */
export function installDom(): Doc {
  const g = globalThis as Record<string, unknown>;
  if (g.document) return g.document as Doc;
  const doc = new Doc();
  const win = new Node(0, '#window', doc) as Node & Record<string, unknown>;
  Object.assign(win, { document: doc, event: undefined, navigator: { userAgent: 'node' }, HTMLElement: Element, HTMLIFrameElement: class {}, getComputedStyle: () => ({}) });
  doc.defaultView = win;
  g.window = win;
  g.document = doc;
  g.IS_REACT_ACT_ENVIRONMENT = true;
  return doc;
}

function event(type: string, target: Node, extra: Partial<FakeEvent> = {}): FakeEvent {
  let stopped = false;
  const e: FakeEvent = {
    type, target, currentTarget: null, bubbles: true, cancelable: true, defaultPrevented: false, eventPhase: 0, timeStamp: Date.now(), isTrusted: true,
    preventDefault() { e.defaultPrevented = true; },
    stopPropagation() { stopped = true; },
    composedPath() { const p: Node[] = []; for (let x: Node | null = target; x; x = x.parentNode) p.push(x); return p; },
    ...extra,
  };
  Object.defineProperty(e, '_stopped', { get: () => stopped });
  return e;
}

/** Dispatch an event at `target`: capture from the document down, then bubble up, as a browser does. */
export function dispatch(target: Node, type: string, extra: Partial<FakeEvent> = {}): FakeEvent {
  const e = event(type, target, extra);
  const path = e.composedPath();
  const stopped = () => (e as unknown as { _stopped: boolean })._stopped;
  for (const n of [...path].reverse()) {
    e.currentTarget = n;
    e.eventPhase = n === target ? 2 : 1;
    for (const l of n.listeners.get(type) ?? []) if (l.capture) l.fn(e);
    if (stopped()) return e;
  }
  for (const n of path) {
    e.currentTarget = n;
    e.eventPhase = n === target ? 2 : 3;
    for (const l of n.listeners.get(type) ?? []) if (!l.capture) l.fn(e);
    if (stopped() || !e.bubbles) return e;
  }
  return e;
}

/** A click as a browser sends it: pointer down and up, then `click`. */
export function click(el: Node): void {
  dispatch(el, 'pointerdown', { button: 0 });
  dispatch(el, 'mousedown', { button: 0 });
  dispatch(el, 'pointerup', { button: 0 });
  dispatch(el, 'mouseup', { button: 0 });
  dispatch(el, 'click', { button: 0 });
}

/** The pointer comes over `el` from `from` (React reads enter and leave from `pointerover`/`pointerout`). */
export function pointerInto(el: Node, from: Node | null): void {
  dispatch(el, 'pointerover', { relatedTarget: from });
  if (from) dispatch(from, 'pointerout', { relatedTarget: el });
}

/** Every element under `root` (itself included) that `ok` accepts, in document order. */
export function all(root: Node, ok: (e: Element) => boolean): Element[] {
  const out: Element[] = [];
  const walk = (n: Node) => { if (n instanceof Element && ok(n)) out.push(n); n.childNodes.forEach(walk); };
  walk(root);
  return out;
}

export const find = (root: Node, ok: (e: Element) => boolean): Element | null => all(root, ok)[0] ?? null;
export const byText = (root: Node, tag: string, text: string): Element | null => find(root, (e) => e.tagName === tag && e.textContent === text);

/** Where `n` sits: the index of each ancestor among its parent's children, from `root` down. */
export function path(root: Node, n: Node): number[] {
  const out: number[] = [];
  for (let x: Node | null = n; x && x !== root; x = x.parentNode) out.unshift(x.parentNode ? x.parentNode.childNodes.indexOf(x) : -1);
  return out;
}

const esc = (s: string, attr: boolean) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(attr ? /"/g : /$^/, '&quot;');

/** `n` written out as HTML, text and attribute values escaped as a browser serializes them: what the inert checks read. */
export function html(n: Node): string {
  if (n.nodeType === 3) return esc((n as Text).data, false);
  if (n.nodeType === 8) return '';
  if (!(n instanceof Element)) return n.childNodes.map(html).join('');
  const style = Object.entries(n.style).map(([k, v]) => `${k}:${v}`).join(';');
  const attrs = [...n.attributes].map(([k, v]) => ` ${k}="${esc(v, true)}"`).join('') + (style ? ` style="${esc(style, true)}"` : '');
  return `<${n.tagName}${attrs}>${n.childNodes.map(html).join('')}</${n.tagName}>`;
}
