// A small XML document for tests that run without a browser (spec 138b H1): enough of the DOM that `cleanSvg` (diagram.ts) walks
// to clean a drawing in place, and a serializer to read the result. Not a general parser: elements, attributes with namespaces,
// text, comments, processing instructions and a doctype.
class MiniNode {
  parentNode: MiniNode | null = null;
  childNodes: MiniNode[] = [];
  constructor(readonly nodeType: number) {}
  get firstChild(): MiniNode | null { return this.childNodes[0] ?? null; }
  appendChild(n: MiniNode): MiniNode {
    n.parentNode?.removeChild(n);
    n.parentNode = this;
    this.childNodes.push(n);
    return n;
  }
  removeChild(n: MiniNode): MiniNode {
    this.childNodes = this.childNodes.filter((c) => c !== n);
    n.parentNode = null;
    return n;
  }
  remove(): void { this.parentNode?.removeChild(this); }
  replaceWith(n: MiniNode): void {
    const p = this.parentNode;
    if (!p) return;
    n.parentNode?.removeChild(n);
    p.childNodes[p.childNodes.indexOf(this)] = n;
    n.parentNode = p;
    this.parentNode = null;
  }
  get textContent(): string { return this.childNodes.map((c) => c.textContent).join(''); }
  set textContent(s: string) { this.childNodes = []; this.appendChild(new MiniText(s)); }
}

class MiniText extends MiniNode {
  constructor(public data: string, type = 3) { super(type); }
  override get textContent(): string { return this.nodeType === 3 ? this.data : ''; }
}

class MiniAttr {
  constructor(readonly name: string, public value: string) {}
  get localName(): string { return this.name.includes(':') ? this.name.slice(this.name.indexOf(':') + 1) : this.name; }
}

class MiniElement extends MiniNode {
  attrs: MiniAttr[] = [];
  constructor(readonly tagName: string, readonly namespaceURI: string | null) { super(1); }
  get localName(): string { return this.tagName.includes(':') ? this.tagName.slice(this.tagName.indexOf(':') + 1) : this.tagName; }
  get children(): MiniElement[] { return this.childNodes.filter((c): c is MiniElement => c instanceof MiniElement); }
  get attributes(): MiniAttr[] { return [...this.attrs]; }
  removeAttributeNode(a: MiniAttr): void { this.attrs = this.attrs.filter((x) => x !== a); }
}

class MiniDocument extends MiniNode {
  constructor() { super(9); }
  get documentElement(): MiniElement | null { return this.childNodes.find((c): c is MiniElement => c instanceof MiniElement) ?? null; }
  createElementNS(ns: string, name: string): MiniElement { return new MiniElement(name, ns); }
  getElementsByTagName(name: string): MiniElement[] {
    const out: MiniElement[] = [];
    const walk = (n: MiniNode) => { for (const c of n.childNodes) if (c instanceof MiniElement) { if (c.localName === name) out.push(c); walk(c); } };
    walk(this);
    return out;
  }
}

const decode = (s: string): string => s.replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&amp;/g, '&');
const encode = (s: string): string => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');

/** Parse `xml` into a document `cleanSvg` accepts (`as unknown as Document`). */
export function parseXml(xml: string): Document {
  const doc = new MiniDocument();
  const stack: { node: MiniNode; ns: Map<string, string> }[] = [{ node: doc, ns: new Map([['xml', 'http://www.w3.org/XML/1998/namespace']]) }];
  const TOKEN = /<!--([\s\S]*?)-->|<\?([\s\S]*?)\?>|<!DOCTYPE[^>]*>|<\/([^\s>]+)\s*>|<([^\s/>]+)((?:\s+[^\s=/>]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(\/?)>|([^<]+)/g;
  for (const m of xml.matchAll(TOKEN)) {
    const top = stack[stack.length - 1]!;
    if (m[1] !== undefined) top.node.appendChild(new MiniText(m[1], 8));
    else if (m[2] !== undefined) top.node.appendChild(new MiniText(m[2], 7));
    else if (m[0].startsWith('<!DOCTYPE')) top.node.appendChild(new MiniText(m[0], 10));
    else if (m[3] !== undefined) stack.pop();
    else if (m[4] !== undefined) {
      const ns = new Map(top.ns);
      const attrs = Array.from((m[5] ?? '').matchAll(/([^\s=/>]+)\s*=\s*(?:"([^"]*)"|'([^']*)')/g), (a) => new MiniAttr(a[1]!, decode(a[2] ?? a[3] ?? '')));
      for (const a of attrs) if (a.name === 'xmlns') ns.set('', a.value); else if (a.name.startsWith('xmlns:')) ns.set(a.localName, a.value);
      const prefix = m[4].includes(':') ? m[4].slice(0, m[4].indexOf(':')) : '';
      const el = new MiniElement(m[4], ns.get(prefix) ?? null);
      el.attrs = attrs;
      top.node.appendChild(el);
      if (!m[6]) stack.push({ node: el, ns });
    } else if (m[7] !== undefined && top.node !== doc) top.node.appendChild(new MiniText(decode(m[7])));
  }
  return doc as unknown as Document;
}

/** The document written back out, as `XMLSerializer` would, near enough to read what is left. */
export function serializeXml(doc: Document): string {
  const out = (n: MiniNode): string => {
    if (n instanceof MiniElement) return `<${n.tagName}${n.attrs.map((a) => ` ${a.name}="${encode(a.value)}"`).join('')}>${n.childNodes.map(out).join('')}</${n.tagName}>`;
    if (n instanceof MiniText) return n.nodeType === 3 ? encode(n.data) : n.nodeType === 8 ? `<!--${n.data}-->` : n.nodeType === 7 ? `<?${n.data}?>` : n.data;
    return n.childNodes.map(out).join('');
  };
  return out(doc as unknown as MiniNode);
}
