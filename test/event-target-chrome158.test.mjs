import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import {createEnvironment} from '../src/runtime/index.mjs';

test('Event target and srcElement lifecycle match Chrome 158',()=>{
  const source=readFileSync(new URL('./fixtures/event-target-control.js',import.meta.url),'utf8');
  const control=JSON.parse(readFileSync(new URL('./fixtures/event-target-chrome158.json',import.meta.url),'utf8'));
  assert.equal(control.version,'158.0.8127.88');
  assert.equal(createHash('sha256').update(source).digest('hex'),control.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try {assert.deepEqual(new Function(`return (${source})`)()(env.window),control.result)}
  finally {env.reset()}
});

test('Event target accessors reject impostors without invoking traps',()=>{
  const env=createEnvironment('<!doctype html><body></body>');let hits=0;
  try {
    const fake=new Proxy({},{get(){hits++;throw Error('guest')}});
    for (const name of ['target','srcElement']) {
      const getter=Object.getOwnPropertyDescriptor(env.window.Event.prototype,name).get;
      assert.throws(()=>getter.call(fake),TypeError);
    }
    assert.equal(hits,0);
  } finally {env.reset()}
});

test('private Event target state works for subclasses and ignores shadow properties',()=>{
  const env=createEnvironment('<!doctype html><body><span></span></body>');
  try {
    const w=env.window, node=env.document.querySelector('span');
    class Child extends w.Event {}
    const event=new Child('x'), target=Object.getOwnPropertyDescriptor(w.Event.prototype,'target').get;
    node.dispatchEvent(event);
    Object.defineProperty(event,'target',{get(){throw Error('guest')},configurable:true});
    assert.equal(target.call(event),node);assert.equal(event.srcElement,node);
  } finally {env.reset()}
});
