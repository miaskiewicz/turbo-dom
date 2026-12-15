import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

// Chrome for Testing 158.0.8127.88 exposes these as Web IDL constants.
test('Node constants match Chrome descriptors', () => {
  const env = createEnvironment('<!doctype html><body></body>');
  try {
    const { Node } = env.window;
    const values = { ELEMENT_NODE: 1, ATTRIBUTE_NODE: 2, TEXT_NODE: 3,
      CDATA_SECTION_NODE: 4, ENTITY_REFERENCE_NODE: 5, ENTITY_NODE: 6,
      PROCESSING_INSTRUCTION_NODE: 7, COMMENT_NODE: 8, DOCUMENT_NODE: 9,
      DOCUMENT_TYPE_NODE: 10, DOCUMENT_FRAGMENT_NODE: 11, NOTATION_NODE: 12,
      DOCUMENT_POSITION_DISCONNECTED: 1, DOCUMENT_POSITION_PRECEDING: 2,
      DOCUMENT_POSITION_FOLLOWING: 4, DOCUMENT_POSITION_CONTAINS: 8,
      DOCUMENT_POSITION_CONTAINED_BY: 16, DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC: 32 };
    for (const [name, value] of Object.entries(values)) {
      const descriptor = { value, writable: false, enumerable: true, configurable: false };
      assert.deepEqual(Object.getOwnPropertyDescriptor(Node, name), descriptor);
      assert.deepEqual(Object.getOwnPropertyDescriptor(Node.prototype, name), descriptor);
      assert.equal(env.window.document[name], value);
      assert.throws(() => { Node[name] = 100; }, TypeError);
      assert.throws(() => { Node.prototype[name] = 100; }, TypeError);
    }
  } finally { env.reset(); }
});
