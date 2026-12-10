import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Encyclopedia } from '../src/screens/Encyclopedia.tsx';
import { Output } from '../src/screens/Output.tsx';

test('specs/151 AC-7: Research home renders Research title and recessed search input', () => {
  const html = renderToStaticMarkup(createElement(Encyclopedia, { bridge: null, info: null, light: false, searchKb: () => {} }));
  assert.ok(html.includes('>Research</h1>'), 'expected Research heading');
  assert.ok(html.includes('search-input'), 'expected recessed search-input');
});

test('specs/151 AC-8: Work Output renders Work Output heading', () => {
  const html = renderToStaticMarkup(createElement(Output, { bridge: null, info: null, state: null, light: false }));
  assert.ok(html.includes('>Work Output</h1>'), 'expected Work Output heading');
});
