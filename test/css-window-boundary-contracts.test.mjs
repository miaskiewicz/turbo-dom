import test from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment, Document} from '../src/runtime/index.mjs';
import {bindNativeCssInstalledWindow, unbindNativeCssInstalledWindow, readNativeCssWindowContext} from '../src/runtime/window.mjs';

test('CSS window handoff rejects foreign owners and non-object targets', () => {
  const env = createEnvironment('', {observable:false});
  try {
    assert.throws(() => bindNativeCssInstalledWindow(new Document(), {}, {}), /foreign window owner/);
    for (const target of [null, 1, 'window']) {
      assert.throws(() => bindNativeCssInstalledWindow(env.document, target, {}), /target unavailable/);
    }
  } finally {env.reset();}
});

test('CSS viewport reads reject public accessors without invoking them', () => {
  const env = createEnvironment('', {observable:false});
  let calls = 0;
  try {
    Object.defineProperty(env.window, 'innerWidth', {configurable:true,get(){calls++;return 1;}});
    assert.throws(() => readNativeCssWindowContext(env.document), /innerWidth accessor unavailable/);
    assert.equal(calls, 0);
  } finally {env.reset();}
});

test('CSS installed targets reject proxies before descriptor traps can run', () => {
  const env = createEnvironment('', {observable:false});
  let calls = 0;
  const target = new Proxy({}, {getOwnPropertyDescriptor(){calls++;throw new Error('descriptor');}});
  try {
    bindNativeCssInstalledWindow(env.document, target, {});
    assert.throws(() => readNativeCssWindowContext(env.document), /proxy unavailable/);
    assert.equal(calls, 0);
  } finally {unbindNativeCssInstalledWindow(env.document,target);env.reset();}
});
