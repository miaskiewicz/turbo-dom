import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { validateCodeMarkers, validateDeviations } from './deviations.mjs';
const sha = bytes => createHash('sha256').update(bytes).digest('hex');

test('requires exact code marker, pinned direct control and different observations', () => {
  const root=mkdtempSync(join(tmpdir(),'dom-deviation-'));
  try {
    mkdirSync(join(root,'src')); mkdirSync(join(root,'docs')); mkdirSync(join(root,'harness/dom-wpt/oracles'),{recursive:true});
    writeFileSync(join(root,'src/code.mjs'),'// DOM-DEVIATION:sample-case\n');
    const collector='// control collector\n';writeFileSync(join(root,'harness/dom-wpt/oracles/collector.mjs'),collector);
    const identity={source:'dom/a.html',variant:'/dom/a.html',subtest:'one',revision:'e4262470e942d456c363f674c6b5eec749845aca',sourceSha256:'a'.repeat(64)};
    const oracle=JSON.stringify({schema:1,chromeVersion:'158.0.8127.88',chromeExecutableSha256:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97',collector:{path:'harness/dom-wpt/oracles/collector.mjs',sha256:sha(collector)},controls:[{id:'one',test:identity,standardExpected:'a',chromeObserved:'b'}]});
    writeFileSync(join(root,'harness/dom-wpt/oracles/control.json'),oracle);
    writeFileSync(join(root,'docs/deviation.md'), 'sample-case https://dom.spec.whatwg.org/#example dom/a.html /dom/a.html one harness/dom-wpt/oracles/control.json');
    const row={documentation:{path:'docs/deviation.md'},id:'sample-case',specUrl:'https://dom.spec.whatwg.org/#example',test:identity,code:{path:'src/code.mjs',line:1},rationale:'Chrome has a verified different observable result in this exact situation, and the difference is retained for compatibility.',oracle:{path:'harness/dom-wpt/oracles/control.json',sha256:sha(oracle),controlId:'one'}};
    assert.equal(validateDeviations(root,{schema:1,records:[row]}),1);
    writeFileSync(join(root,'src/second.mjs'),'// DOM-DEVIATION:sample-case\n');
    assert.equal(validateDeviations(root,{schema:1,records:[{...row,additionalCode:[{path:'src/second.mjs',line:1}]}]}),1);
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,additionalCode:[row.code]}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,additionalCode:[{path:'src/second.mjs',line:2}]}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[row,row]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,code:{path:'src/code.mjs',line:2}}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,oracle:{...row.oracle,sha256:'bad'}}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,rationale:'short'}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,test:{...identity,sourceSha256:'bad'}}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,documentation:{path:'src/code.mjs'}}]}));
  } finally { rmSync(root,{recursive:true,force:true}); }
});
test('empty registry makes no deviation claims',()=>assert.equal(validateDeviations(process.cwd(),{schema:1,records:[]}),0));

test('tracked code deviation markers must have matching registry entries', () => {
  const root=mkdtempSync(join(tmpdir(),'dom-marker-'));
  try {
    mkdirSync(join(root,'src')); writeFileSync(join(root,'src/code.mjs'),'// DOM-DEVIATION:marker-test\n');
    assert.equal(spawnSync('git',['init','-q',root]).status,0);
    assert.equal(spawnSync('git',['-C',root,'add','src/code.mjs']).status,0);
    assert.throws(()=>validateCodeMarkers(root,{records:[]}));
    assert.doesNotThrow(()=>validateCodeMarkers(root,{records:[{id:'marker-test',code:{path:'src/code.mjs',line:1}}]}));
  } finally { rmSync(root,{recursive:true,force:true}); }
});

test('direct-only identity requires a pinned, distinct control and exact docs', () => {
  const root=mkdtempSync(join(tmpdir(),'dom-direct-deviation-'));
  try {
    mkdirSync(join(root,'src')); mkdirSync(join(root,'docs')); mkdirSync(join(root,'harness/dom-wpt/oracles'),{recursive:true});
    writeFileSync(join(root,'src/code.mjs'),'// DOM-DEVIATION:direct-case\n');
    const collector='// exact collector\n';writeFileSync(join(root,'harness/dom-wpt/oracles/collector.mjs'),collector);
    const identity={kind:'direct',id:'case-one'};
    const makeOracle=(observed)=>JSON.stringify({schema:1,chromeVersion:'158.0.8127.88',chromeExecutableSha256:'61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97',collector:{path:'harness/dom-wpt/oracles/collector.mjs',sha256:sha(collector)},controls:[{id:'one',test:identity,standardExpected:'a',chromeObserved:observed}]});
    let oracle=makeOracle('b');writeFileSync(join(root,'harness/dom-wpt/oracles/control.json'),oracle);
    writeFileSync(join(root,'docs/deviation.md'),'direct-case https://dom.spec.whatwg.org/#example case-one harness/dom-wpt/oracles/control.json');
    const row={documentation:{path:'docs/deviation.md'},id:'direct-case',specUrl:'https://dom.spec.whatwg.org/#example',test:identity,code:{path:'src/code.mjs',line:1},rationale:'Chrome has a verified different observable result in this exact situation, and the difference is retained for compatibility.',oracle:{path:'harness/dom-wpt/oracles/control.json',sha256:sha(oracle),controlId:'one'}};
    assert.equal(validateDeviations(root,{schema:1,records:[row]}),1);
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,test:{...identity,extra:'x'}}]}));
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,test:{...identity,id:'other'}}]}));
    oracle=makeOracle('a');writeFileSync(join(root,'harness/dom-wpt/oracles/control.json'),oracle);
    assert.throws(()=>validateDeviations(root,{schema:1,records:[{...row,oracle:{...row.oracle,sha256:sha(oracle)}}]}));
  } finally { rmSync(root,{recursive:true,force:true}); }
});
