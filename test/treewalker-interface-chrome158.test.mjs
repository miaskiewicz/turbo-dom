import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('TreeWalker interface and root validation match Chrome 158',()=>{
  const source=readFileSync(new URL('./fixtures/treewalker-interface-control.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/treewalker-interface-chrome158.json',import.meta.url),'utf8'));
  assert.equal(control.version,'158.0.8127.88');
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(new Function(`return (${source})`)()(env.window),control.result)}
  finally {env.reset()}
});

test('TreeWalker root and filter getters reject impostors',()=>{
  const env=createEnvironment('<!doctype html><body></body>'); let hits=0;
  try {
    const w=env.window, desc=Object.getOwnPropertyDescriptor(w.TreeWalker.prototype,'root');
    const impostor=new Proxy({},{get(){hits++;throw Error('guest')}});
    assert.throws(()=>w.document.createTreeWalker(impostor),TypeError);
    assert.throws(()=>desc.get.call(impostor),TypeError);
    assert.equal(hits,0);
    assert.equal(w.document.createTreeWalker(w.document.body).whatToShow,0xffffffff);
  } finally {env.reset()}
});
