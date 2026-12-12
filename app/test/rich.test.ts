// Spec 138a §2.2 item 7, AC-5: the existing views that draw text the operator did not type (the Encyclopedia, DocView and Memory,
// through the Markdown renderer, and Mermaid diagrams) draw hostile text inert and reach no answer or control command.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Rich, type RichContext } from '../src/Rich.tsx';
import { fixtureBridge, type Bridge } from '../src/bridge.ts';
import { cleanSvg, mermaidConfig } from '../src/diagram.ts';
import { parseXml, serializeXml } from './mini-dom.ts';

const HOSTILE = [
  '# Heading <script>invoke("answer")</script>',
  '',
  '<button onclick="window.__TAURI_INTERNALS__.invoke(\'answer\',{arg:{decision:\'allow\'}})">Allow</button>',
  '<img src=x onerror="invoke(\'request\',{what:\'task.cancel\',arg:{all:true}})">',
  '[Allow](javascript:invoke("answer")) [stop](delphi://request?what=daemon.stop) [plain](app.approval_resolve)',
  '',
  'Reordered: abc\u202Edef\u202C, isolated \u2066x\u2069, a bell \u0007, an escape \u001B[31m, a line separator \u2028 here.',
  '',
  '```mermaid',
  'graph TD',
  '  A["<img src=x onerror=alert(1)> \u202Eevil"] --> B',
  '  click A call invoke("answer")',
  '  click B href "javascript:alert(1)"',
  '```',
].join('\n');

/** A bridge that records every call of an answer or a control, and fails the test on one. */
async function watching(): Promise<{ bridge: Bridge; sent: string[] }> {
  const sent: string[] = [];
  const b = await fixtureBridge();
  return {
    sent,
    bridge: {
      ...b,
      answer: async (a) => { sent.push(`answer ${JSON.stringify(a)}`); return {}; },
      request: async (what, arg) => { sent.push(`request ${what} ${JSON.stringify(arg)}`); return {}; },
    },
  };
}

test('spec 138a AC-5 the Encyclopedia, DocView, Memory and Mermaid paths render hostile text inert and reach no answer or control command', async () => {
  const { bridge, sent } = await watching();
  // The contexts each view draws with: a generated page (Encyclopedia), a workspace document (DocView), a memory entry (Memory).
  const views: [string, RichContext | undefined][] = [
    ['Encyclopedia', { bridge, cite: () => {}, openPage: () => {}, anchors: true }],
    ['DocView', { bridge, docPath: 'docs/notes.md', openDoc: () => {} }],
    ['Memory', undefined],
  ];
  for (const [view, ctx] of views) {
    const html = renderToStaticMarkup(createElement(Rich, { text: HOSTILE, ctx }));
    assert.ok(!/<script|<img|<button[^>]*onclick|<[a-z][^>]*\son[a-z]+=/i.test(html), `${view}: markup of the text became markup: ${html}`);
    assert.ok(!/<[a-z][^>]*\shref=/i.test(html), `${view}: a link is a button that opens a page or a document, never an address in the page`);
    assert.ok(html.includes('&lt;script&gt;') && html.includes('&lt;button onclick='), view);
    // Bidirectional and control characters are shown escaped, in the text and in the diagram's text alike.
    for (const ch of ['\u202E', '\u202C', '\u2066', '\u2069', '\u0007', '\u001B', '\u2028']) assert.ok(!html.includes(ch), `${view}: U+${ch.codePointAt(0)!.toString(16)} is drawn raw`);
    for (const esc of ['\\u{202E}', '\\u{202C}', '\\u{2066}', '\\u{2069}', '\\u{7}', '\\u{1B}', '\\u{2028}']) assert.ok(html.includes(esc), `${view}: ${esc}`);
    // The diagram is its text until it is drawn as a picture: its click lines are text.
    assert.match(html, /class="md-diagram"[\s\S]*click A call invoke\(&quot;answer&quot;\)/, view);
  }
  assert.deepEqual(sent, [], 'drawing sent nothing');
  // A link in these views opens a page or a document and calls nothing else: the renderers hold no answer or control.
  for (const file of ['Rich.tsx', 'md.ts', 'diagram.ts', 'mermaid-load.ts', 'DocView.tsx', 'screens/Memory.tsx', 'screens/Encyclopedia.tsx']) {
    const src = readFileSync(new URL(`../src/${file}`, import.meta.url), 'utf8');
    assert.ok(!/\.answer\s*\(|['"`](task\.cancel|daemon\.stop)['"`]/.test(src), `${file} reaches an answer or a control`);
  }
  const rich = readFileSync(new URL('../src/Rich.tsx', import.meta.url), 'utf8');
  assert.ok(!/dangerouslySetInnerHTML|innerHTML/.test(rich), 'the renderer never parses text as HTML');
  assert.match(rich, /parse\(escapeHidden\(text\)\)/, 'every text is escaped before it is parsed');
});

test('spec 138a AC-5 Mermaid uses securityLevel strict', () => {
  for (const dark of [true, false]) {
    const c = mermaidConfig(dark);
    assert.equal(c.securityLevel, 'strict');
    assert.equal(c.startOnLoad, false);
    assert.equal(c.htmlLabels, false);
    assert.ok((c.secure as string[]).includes('securityLevel'), 'a diagram\'s own directive cannot change it');
  }
  // The renderer is initialized with that configuration and no other.
  const load = readFileSync(new URL('../src/mermaid-load.ts', import.meta.url), 'utf8');
  const draw = readFileSync(new URL('../src/diagram.ts', import.meta.url), 'utf8');
  for (const src of [load, draw]) for (const m of src.matchAll(/\.initialize\(([^)]*)\)/g)) assert.match(m[1]!, /^mermaidConfig\(/, m[0]);
  assert.ok(!/securityLevel:\s*['"](loose|antiscript|sandbox)/.test(load + draw));
});

test('spec 138a-A1 cleanSvg drops data-tauri attributes in any case', () => {
  // A drag region (or any attribute the framework reads) written into a diagram's label, in SVG or in HTML, in any case.
  const svg = [
    '<svg xmlns="http://www.w3.org/2000/svg" data-tauri-drag-region="deep">',
    '<g DATA-TAURI-DRAG-REGION="" Data-Tauri-Other="x"><text data-tauri-drag-region="true" x="1">a label</text></g>',
    '<foreignObject><div xmlns="http://www.w3.org/1999/xhtml" data-TAURI-drag-region="deep" data-kept="1"><span data-tauri-="x">html label</span></div></foreignObject>',
    '</svg>',
  ].join('');
  const doc = parseXml(svg);
  assert.equal(cleanSvg(doc, false), true);
  const out = serializeXml(doc);
  assert.doesNotMatch(out, /data-tauri/i, out);
  // What is not the framework's stays: the labels and another data attribute.
  for (const kept of ['a label', 'html label', 'data-kept="1"']) assert.ok(out.includes(kept), `${kept}: ${out}`);
});
