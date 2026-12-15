import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {createHash} from 'node:crypto';
import vm from 'node:vm';
import {createEnvironment} from '../src/runtime/index.mjs';

test('adjacent insertion validates and converts arguments in Chrome order', () => {
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const el=env.document.createElement('div'), child=env.document.createElement('i');
    assert.throws(()=>el.insertAdjacentElement('bad', child), {name:'SyntaxError'});
    assert.throws(()=>el.insertAdjacentElement('bad', null), TypeError);
    assert.throws(()=>el.insertAdjacentText('bad', 'x'), {name:'SyntaxError'});
    for (const method of ['insertAdjacentElement','insertAdjacentText']) assert.throws(()=>el[method]('beforeend'), TypeError);
    const calls=[];
    assert.throws(()=>el.insertAdjacentText({toString(){calls.push('position');return 'bad'}},{toString(){calls.push('text');throw Error('marker')}}),/marker/);
    assert.deepEqual(calls,['position','text']);
    assert.throws(()=>el.insertAdjacentElement(Symbol(),child),TypeError);
    assert.throws(()=>el.insertAdjacentText('aKterbegin','x'),{name:'SyntaxError'});
    assert.equal(el.insertAdjacentElement('BEFOREBEGIN',child), null);
    assert.equal(el.insertAdjacentElement('BEFOREEND',child),child);
    el.insertAdjacentText('AFTERBEGIN','ok');
    assert.equal(el.firstChild.data,'ok');
  } finally {env.reset()}
});

test('adjacent insertion controls match pinned Chrome', () => {
  const probe=readFileSync(new URL('./fixtures/adjacent-validation-probe.js',import.meta.url),'utf8');
  const chrome=JSON.parse(readFileSync(new URL('./fixtures/adjacent-validation-chrome158.json',import.meta.url),'utf8'));
  assert.equal(createHash('sha256').update(probe).digest('hex'),chrome.probeSha256);
  const env=createEnvironment('<!doctype html><body></body>');
  try { assert.deepEqual(JSON.parse(JSON.stringify(vm.runInNewContext(probe,{document:env.document}))),chrome.result); }
  finally {env.reset()}
});

test('bad position avoids tree getters and conversions run before validation', () => {
  const env=createEnvironment('<!doctype html><body></body>');
  try {
    const el=env.document.createElement('div'), child=env.document.createElement('i'), calls=[];
    Object.defineProperty(el,'parentNode',{configurable:true,get(){throw Error('parent getter')}});
    Object.defineProperty(el,'ownerDocument',{configurable:true,get(){throw Error('owner getter')}});
    assert.throws(()=>el.insertAdjacentElement('bad', child),{name:'SyntaxError'});
    assert.throws(()=>el.insertAdjacentText('bad', 'x'),{name:'SyntaxError'});
    assert.throws(()=>el.insertAdjacentElement({toString(){calls.push('position');return 'bad'}},{toString(){calls.push('element');throw Error('element')}}),TypeError);
    assert.deepEqual(calls,['position']);
    assert.throws(()=>el.insertAdjacentText({toString(){calls.push('position2');throw Error('position marker')}},{toString(){calls.push('text');return 'x'}}),/position marker/);
    assert.deepEqual(calls,['position','position2']);
  } finally {env.reset()}
});
