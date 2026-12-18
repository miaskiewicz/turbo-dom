import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createEnvironment} from '../src/runtime/index.mjs';

test('MutationRecord exposes branded readonly fields and static node lists', async () => {
 const env=createEnvironment('<div id=target></div>');
 try {
  const {window,document}=env,target=document.getElementById('target');
  const records=await new Promise(resolve=>{new window.MutationObserver(resolve).observe(target,{childList:true});target.append(document.createElement('span'));});
  const record=records[0];
  assert.ok(record instanceof window.MutationRecord);
  assert.equal(Object.prototype.toString.call(record),'[object MutationRecord]');
  assert.equal(record.addedNodes.item(0),target.firstChild);
  assert.equal(record.addedNodes.length,1);
  target.append(document.createElement('i'));
  assert.equal(record.addedNodes.length,1);
  assert.throws(()=>new window.MutationRecord(),TypeError);
  assert.throws(()=>{record.target=null},TypeError);
  const getter=Object.getOwnPropertyDescriptor(window.MutationRecord.prototype,'target').get;
  assert.throws(()=>getter.call({}),TypeError);
 } finally {env.reset();}
});

test('replaceChild queues a single destination replacement after source removal', () => {
 const env=createEnvironment('<div id=target><i></i><b></b></div>');
 try {
  const target=env.document.getElementById('target'),old=target.firstChild,replacement=target.lastChild;
  const observer=new env.window.MutationObserver(()=>{});observer.observe(target,{childList:true});
  target.replaceChild(replacement,old);
  const records=observer.takeRecords();
  assert.equal(records.length,2);
  assert.deepEqual([...records[0].removedNodes],[replacement]);
  assert.deepEqual([...records[1].removedNodes],[old]);
  assert.deepEqual([...records[1].addedNodes],[replacement]);
  observer.disconnect();
 } finally {env.reset();}
});

test('replaceChildren folds a moved child into the replace-all record', () => {
 const env=createEnvironment('<div id=target><i></i><b></b><u></u></div>');
 try {
  const target=env.document.getElementById('target'),before=[...target.childNodes];
  const observer=new env.window.MutationObserver(()=>{});observer.observe(target,{childList:true});
  target.replaceChildren(before[1]);
  const records=observer.takeRecords();
  assert.equal(records.length,1);
  assert.deepEqual([...records[0].removedNodes],before);
  assert.deepEqual([...records[0].addedNodes],[before[1]]);
  observer.disconnect();
 } finally {env.reset();}
});
