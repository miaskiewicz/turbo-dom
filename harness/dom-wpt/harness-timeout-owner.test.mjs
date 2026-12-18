import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHarnessTimeoutOwner} from './harness-timeout-owner.mjs';

test('completion cancels captured timer and preserves same-delay fixture callback', {timeout:1000}, async () => {
  const owner=createHarnessTimeoutOwner();let watchdog=false,guestTimer;
  owner.capture(()=>owner.setTimeout(()=>{watchdog=true},15));
  const guest=new Promise(resolve=>{guestTimer=owner.setTimeout(function(value){assert.equal(this,guestTimer);resolve(value)},15,'fixture')});
  owner.complete();
  assert.equal(await guest,'fixture');
  assert.equal(watchdog,false);
});

test('pending captured deadline stays referenced and fires before completion', {timeout:1000}, async () => {
  const owner=createHarnessTimeoutOwner();let timer;
  const fired=new Promise(resolve=>owner.capture(()=>{timer=owner.setTimeout(resolve,10,'deadline')}));
  assert.equal(timer.hasRef(),true);
  assert.equal(await fired,'deadline');
  owner.complete();
});

test('nested capture and thrown initialization do not claim later fixture timers', {timeout:1000}, async () => {
  const owner=createHarnessTimeoutOwner();let captured=false;
  assert.throws(()=>owner.capture(()=>{
    owner.capture(()=>owner.setTimeout(()=>{captured=true},15));
    throw Error('initialization failed');
  }),/initialization failed/);
  const later=new Promise(resolve=>owner.setTimeout(resolve,15,'later'));
  owner.complete();
  assert.equal(await later,'later');
  assert.equal(captured,false);
});

test('explicit clear retains native cancellation behavior', {timeout:1000}, async () => {
  const owner=createHarnessTimeoutOwner();let fired=false;
  const timer=owner.capture(()=>owner.setTimeout(()=>{fired=true},10));
  owner.clearTimeout(timer);
  await new Promise(resolve=>setTimeout(resolve,20));
  assert.equal(fired,false);
  owner.complete();owner.complete();
});

test('guest Set methods cannot receive private timer ownership state', {timeout:1000}, async () => {
  const owner=createHarnessTimeoutOwner();let captured=false,calls=0,later;
  const methods={add:Set.prototype.add,delete:Set.prototype.delete,clear:Set.prototype.clear,forEach:Set.prototype.forEach};
  try {
    for(const key of Object.keys(methods))Set.prototype[key]=function(){calls++;throw Error('guest Set hook')};
    const cleared=owner.capture(()=>owner.setTimeout(()=>{captured=true},10));
    owner.clearTimeout(cleared);
    owner.capture(()=>owner.setTimeout(()=>{captured=true},10));
    later=new Promise(resolve=>owner.setTimeout(resolve,15,'fixture'));
    owner.complete();
  } finally {for(const [key,value] of Object.entries(methods))Set.prototype[key]=value;}
  assert.equal(await later,'fixture');
  assert.equal(captured,false);
  assert.equal(calls,0);
});
