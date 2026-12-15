import {test} from 'node:test';
import assert from 'node:assert/strict';
import {compileSharedShadowFacts} from '../src/runtime/css-shared-shadow-facts.mjs';

function metadata(item) {
  return {selectors:[],groups:[{id:1,scope:{start:'x',startItems:[item],end:null}}]};
}

test('shadow facts reject unsupported and inaccessible boundary policies',()=>{
  const cases=[
    [{pseudo:null},/scope boundary policy unavailable/],
    [{policy:{target:{kind:'unsupported_composed'}},pseudo:null},/unsupported composed scope boundary/],
    [{policy:null,pseudo:'before'},/non-element scope boundary unavailable/],
    [{policy:{},pseudo:null},/invalid scope boundary policy/],
  ];
  for(const [item,error] of cases)assert.throws(()=>compileSharedShadowFacts(metadata(item)),error);
  const item={pseudo:null};Object.defineProperty(item,'policy',{get(){throw Error('must not invoke getter');}});
  assert.throws(()=>compileSharedShadowFacts(metadata(item)),/scope boundary policy unavailable/);
});

test('shadow facts reject malformed budgets and excessive contexts',()=>{
  const compiled=compileSharedShadowFacts({selectors:[],groups:[]});
  const snapshot={roots:[]};
  const limits={maxContexts:1,maxAnswers:1,maxDomainUnits:1};
  for(const name of Object.keys(limits))for(const value of [-1,NaN,Infinity,'1'])
    assert.throws(()=>compiled.collect(snapshot,null,{...limits,[name]:value}),/invalid CSS contextual fact limits/);
  assert.throws(()=>compiled.collect({roots:[{},{}]},null,limits),/contexts/);
});

test('shadow facts do not compile missing scope boundaries',()=>{
  const groups=[
    {id:1,scope:{start:'a',startItems:null,end:null}},
    {id:2,scope:{start:null,end:'b',endItems:null}},
  ];
  for(const group of groups)
    assert.throws(()=>compileSharedShadowFacts({selectors:[],groups:[group]}),/uncompiled scope boundary/);
  assert.equal(typeof compileSharedShadowFacts({selectors:[{items:null}],groups:[{scope:null},{scope:{},invalidScope:true}]}).collect,'function');
});
