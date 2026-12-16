import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';

test('vendored XPath source and license retain upstream bytes',()=>{
 const read=path=>readFileSync(new URL(path,import.meta.url));
 const source=read('../src/vendor/xpath.cjs');
 assert.equal(createHash('sha256').update(source).digest('hex'),'4ee74ef09301a2c5c5ce194367286fda65b65e589150456d5a9d19bc6b517224');
 assert.deepEqual(source,read('../crates/turbo-dom-browser-env/src/xpath_provider/xpath.js'));
 assert.deepEqual(read('../src/vendor/xpath.LICENSE'),read('../crates/turbo-dom-browser-env/src/xpath_provider/LICENSE'));
});
