import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { createEnvironment } from '../src/runtime/index.mjs';
import { compileCssSelectorProgram, matchesCssProgram } from '../src/runtime/selectors.mjs';

test('documents have no ownerDocument but retain internal ownership', () => {
  for (const mode of ['chrome-158', 'spec']) {
    const env = createEnvironment('<body><div></div></body>', { domConformance: mode });
    try {
      const document = env.document;
      const xml = document.implementation.createDocument(null, 'root');
      const foreign = document.implementation.createHTMLDocument('foreign');
      for (const doc of [document, xml, foreign, xml.cloneNode(true)]) {
        assert.equal(doc.ownerDocument, null);
        assert.equal(doc.documentElement.ownerDocument, doc);
        const child = doc.createElement('p');
        doc.documentElement.appendChild(child);
        assert.equal(child.ownerDocument, doc);
        assert.equal(child.parentNode, doc.documentElement);
      }
      const target = document.querySelector('div');
      target.className = 'on';
      assert.equal(matchesCssProgram(target, compileCssSelectorProgram('.on'), { scopeRoot: document }), true);
      assert.equal(matchesCssProgram(target, compileCssSelectorProgram('.on'), { scopeRoot: foreign }), false);
    } finally { env.reset(); }
  }
});
