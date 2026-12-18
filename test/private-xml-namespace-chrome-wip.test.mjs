import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {runInNewContext} from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';
test('XML element and attribute prefix fixup matches pinned Chrome',()=>{
 const fixture=JSON.parse(readFileSync(new URL('./fixtures/private-xml-namespace-chrome158-v1.json',import.meta.url)));
 const source=readFileSync(new URL('../scripts/private-xml-namespace-probe.js',import.meta.url),'utf8');
 assert.equal(createHash('sha256').update(source).digest('hex'),fixture.probeSha256);
 assert.equal(fixture.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 const {document,window}=createEnvironment();
 const result=runInNewContext(source,{document,XMLSerializer:window.XMLSerializer});
 assert.deepEqual(JSON.parse(JSON.stringify(result)),fixture.result);
});
test('XML default namespace and Attr setter ordering match pinned Chrome',()=>{
 const fixture=JSON.parse(readFileSync(new URL('./fixtures/private-xml-namespace-chrome158-v3.json',import.meta.url)));
 const source=readFileSync(new URL('../scripts/private-xml-namespace-v3-probe.js',import.meta.url),'utf8');
 assert.equal(createHash('sha256').update(source).digest('hex'),fixture.probeSha256);
 assert.equal(fixture.executableSha256,'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97');
 const {document,window}=createEnvironment();
 const result=runInNewContext(source,{document,XMLSerializer:window.XMLSerializer,Attr:window.Attr});
 assert.deepEqual(JSON.parse(JSON.stringify(result)),fixture.result);
});
