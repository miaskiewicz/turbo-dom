import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

const { window } = createEnvironment('<!doctype html><body></body>');
const CSS = window.CSS;

test('CSS.supports — the issue examples (jsdom-equivalent results)', () => {
  assert.equal(CSS.supports('display', 'grid'), true);
  assert.equal(CSS.supports('display', 'not-a-value'), false);
  assert.equal(CSS.supports('not-a-property', 'x'), false);
  // Chrome supports -webkit-touch-callout; the engine does not model it, so (like jsdom) false.
  assert.equal(CSS.supports('-webkit-touch-callout', 'none'), false);
  assert.equal(CSS.supports('(display: grid) and (not-a-property: x)'), false);
});

test('CSS.supports — two-argument form validates known properties and values', () => {
  assert.equal(CSS.supports('color', 'red'), true);
  assert.equal(CSS.supports('color', 'definitely-not-a-color'), false); // grammar rejects value
  assert.equal(CSS.supports('margin', '0'), true); // shorthand
  assert.equal(CSS.supports('margin', 'bogus'), false); // shorthand rejects value
});

test('CSS.supports — single-argument condition form', () => {
  assert.equal(CSS.supports('color: red'), true); // bare declaration (no parens)
  assert.equal(CSS.supports('(color: red)'), true); // parenthesized declaration
  assert.equal(CSS.supports('(display: grid)'), true);
  assert.equal(CSS.supports('(not-a-property: x)'), false);
  assert.equal(CSS.supports('garbage-no-colon'), false);
});

test('CSS.supports — not / and / or combinators', () => {
  assert.equal(CSS.supports('not (display: grid)'), false); // display:grid supported → not → false
  assert.equal(CSS.supports('not (not-a-property: x)'), true);
  assert.equal(CSS.supports('(display: grid) or (not-a-property: x)'), true);
  assert.equal(CSS.supports('(not-a-property: x) or (also-bad: y)'), false);
  assert.equal(CSS.supports('(display: grid) and (color: red)'), true);
  assert.equal(CSS.supports('((display: grid) and (color: red)) or (bad: 1)'), true); // nested parens
});

test('CSS.supports — selector() is not implemented → false', () => {
  assert.equal(CSS.supports('selector(a > b)'), false);
  // A functional notation reached as an operand of a combinator is unsupported → false
  // (exercises the non-group leaf branch), so the whole `and` is false.
  assert.equal(CSS.supports('(color: red) and selector(a)'), false);
});

test('CSS.supports — a malformed / unclosed condition is false', () => {
  // No closing paren: the tokenizer's match-paren runs to end-of-string and the
  // truncated declaration fails to validate, so the condition is false (like a browser).
  assert.equal(CSS.supports('(display: grid'), false);
});

test('CSS.supports — non-string arguments are coerced', () => {
  // String(123) = '123' → not a valid property name → false; no throw.
  assert.equal(CSS.supports(123, 456), false);
  // Coercion of a number value against a known property.
  assert.equal(CSS.supports('opacity', 0.5), true);
  assert.equal(CSS.supports(null, undefined), false);
});

test('CSS.supports — custom properties accept any non-empty value', () => {
  assert.equal(CSS.supports('--my-var', 'anything'), true);
  assert.equal(CSS.supports('--my-var', ''), false);
});
