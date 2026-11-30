import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DOMParser, createEnvironment, getParser, setParser } from '../src/runtime/index.mjs';

// Modes are parser results, not properties reconstructed from the mutable tree.
// The no-doctype, standard, and empty-system-identifier inputs are independently
// recorded in rtdom_core_chrome158.json; the full adapter matrix checks all 198.
test('parsed compatibility mode survives tree edits and document cloning', () => {
  const parser = new DOMParser();
  for (const [html, mode] of [
    ['<p>no doctype', 'BackCompat'],
    ['<!doctype html><p>standard', 'CSS1Compat'],
    ['<!DOCTYPE html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" ""><p>limited', 'BackCompat'],
  ]) {
    const document = parser.parseFromString(html, 'text/html');
    assert.equal(document.compatMode, mode);
    document.doctype?.remove();
    assert.equal(document.compatMode, mode);
    assert.equal(document.cloneNode(false).compatMode, mode);
    assert.equal(document.cloneNode(true).compatMode, mode);
    const template = document.createElement('template');
    assert.equal(template.content.ownerDocument.compatMode, mode);
  }
});

test('environment reset takes its new parse mode and legacy injected bindings keep their default', () => {
  const environment = createEnvironment('<p>quirks');
  assert.equal(environment.document.compatMode, 'BackCompat');
  environment.reset('<!doctype html><p>standard');
  assert.equal(environment.document.compatMode, 'CSS1Compat');
  environment.reset('<p>quirks again');
  assert.equal(environment.document.compatMode, 'BackCompat');
  const real = getParser();
  setParser({
    ...real,
    parseBuffer(html) {
      const { compatMode: _mode, ...legacy } = real.parseBuffer(html);
      return legacy;
    },
  });
  try {
    assert.equal(new DOMParser().parseFromString('<p>old binding', 'text/html').compatMode, 'CSS1Compat');
  } finally {
    setParser(real);
  }
});

test('compatibility metadata does not invoke own or inherited accessors', async () => {
  const { parsedCompatibilityMode } = await import('../src/runtime/buffer.mjs');
  const hostile = { get compatMode() { throw new Error('must not run'); } };
  assert.equal(parsedCompatibilityMode(hostile), 'CSS1Compat');
  assert.equal(parsedCompatibilityMode(Object.create(hostile)), 'CSS1Compat');
  assert.equal(parsedCompatibilityMode({ compatMode: 'BackCompat' }), 'BackCompat');
  assert.equal(parsedCompatibilityMode({ compatMode: 'CSS1Compat' }), 'CSS1Compat');
});
