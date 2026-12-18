import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { xmlMime, validateXmlPath } from './xml-chrome-worker.mjs';

test('XML worker keeps XML and XHTML media types', () => {
  assert.equal(xmlMime('case.xhtml'), 'application/xhtml+xml');
  assert.equal(xmlMime('case.xht'), 'application/xhtml+xml');
  assert.equal(xmlMime('case.xml'), 'application/xml');
  assert.equal(xmlMime('case.svg'), 'image/svg+xml');
  assert.match(xmlMime('resources/testharness.js'), /^text\/javascript/);
});

test('XML worker rejects foreign paths and variants', () => {
  assert.doesNotThrow(() => validateXmlPath('dom/nodes/example.xhtml', '/dom/nodes/example.xhtml'));
  assert.doesNotThrow(() => validateXmlPath('dom/nodes/example.svg', '/dom/nodes/example.svg'));
  assert.throws(() => validateXmlPath('dom/../secrets.xml', '/dom/../secrets.xml'));
  assert.throws(() => validateXmlPath('dom/case.xml', '/dom/case.xml?other'));
  assert.throws(() => validateXmlPath('css/test.xml', '/css/test.xml'));
  assert.throws(() => validateXmlPath('dom/case.html', '/dom/case.html'));
});

test('XML Chrome worker rejects changed inputs before browser launch', async () => {
  const {createHash}=await import('node:crypto');
  const {mkdtempSync,mkdirSync,rmSync,writeFileSync}=await import('node:fs');
  const {join,dirname}=await import('node:path');
  const {tmpdir}=await import('node:os');
  const {spawnSync}=await import('node:child_process');
  const root=mkdtempSync(join(tmpdir(),'wpt-xml-chrome-input-'));
  try {
    const file='dom/nodes/test.xhtml';
    const inputs={[file]:'<html/>','resources/testharness.js':'','resources/testharnessreport.js':'','dom/nodes/helper.js':''};
    for(const [name,value] of Object.entries(inputs)){mkdirSync(dirname(join(root,name)),{recursive:true});writeFileSync(join(root,name),value)}
    const expected=Object.fromEntries(Object.entries(inputs).map(([name,value])=>[name,createHash('sha256').update(value).digest('hex')]));
    const worker=new URL('./xml-chrome-worker.mjs',import.meta.url);
    for(const name of Object.keys(inputs)){
      writeFileSync(join(root,name),inputs[name]+' ');
      const run=spawnSync(process.execPath,[worker.pathname,root,file,'/'+file,'unused','/unused',JSON.stringify(expected)],{encoding:'utf8',timeout:3000});
      assert.equal(run.status,0,run.stderr);
      const result=JSON.parse(run.stdout);assert.equal(result.outcome,'harness-error');assert.equal(result.resourceMismatch,true);assert.deepEqual(result.results,[]);
      writeFileSync(join(root,name),inputs[name]);
    }
  } finally {rmSync(root,{recursive:true,force:true});}
});
