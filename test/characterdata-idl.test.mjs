import {test} from 'node:test';
import assert from 'node:assert/strict';
import {CharacterData,Document} from '../src/runtime/dom.mjs';

test('CharacterData setters use the correct nullable conversions',()=>{
 const doc=new Document();for(const node of [doc.createTextNode('abc'),doc.createComment('abc')]){
  for(const [key,expected] of [['data','undefined'],['nodeValue',''],['textContent','']]){
   node.data='abc';node[key]=null;assert.equal(node.data,'');node.data='abc';node[key]=undefined;assert.equal(node.data,expected);
  }
  assert.throws(()=>{node.data=Symbol()},TypeError);
 }
});
test('CharacterData methods require arguments and reject Symbol strings',()=>{
 const node=new Document().createTextNode('abc');
 for(const fn of [()=>node.appendData(),()=>node.substringData(),()=>node.substringData(0),()=>node.insertData(0),()=>node.deleteData(0),()=>node.replaceData(0,0),()=>node.splitText()])assert.throws(fn,TypeError);
 for(const fn of [()=>node.appendData(Symbol()),()=>node.insertData(0,Symbol()),()=>node.replaceData(0,1,Symbol())])assert.throws(fn,TypeError);
 assert.equal(node.data,'abc');
});
test('argument conversions precede range checks and observe reentrant changes',()=>{
 const node=new Document().createTextNode('abc'),trace=[];
 const offset={valueOf(){trace.push('offset');return 99}},count={valueOf(){trace.push('count');return 2}},value={toString(){trace.push('data');return 'z'}};
 assert.throws(()=>node.replaceData(offset,count,value),{name:'IndexSizeError'});assert.deepEqual(trace,['offset','count','data']);assert.equal(node.data,'abc');
 node.data='a';node.appendData({toString(){node.data='xyz';return '!'}});assert.equal(node.data,'xyz!');
 node.data='a';node.data={toString(){node.appendData('bc');return 'z'}};assert.equal(node.data,'z');
});

test('borrowed CharacterData methods reject before argument coercion',()=>{
 let calls=0;const value={toString(){calls++;return 'x'}};
 for(const name of ['appendData','insertData','deleteData','replaceData','substringData']){
  const args=name==='appendData'?[value]:name==='replaceData'?[value,0,'x']:[value,0];
  assert.throws(()=>Reflect.apply(CharacterData.prototype[name],{},args),TypeError);
 }
 const setter=Object.getOwnPropertyDescriptor(CharacterData.prototype,'data').set;assert.throws(()=>Reflect.apply(setter,{},[value]),TypeError);assert.equal(calls,0);
});
