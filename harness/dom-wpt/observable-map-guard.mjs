import {createHash} from 'node:crypto';
export const OBSERVABLE_MAP_SOURCE='dom/observable/tentative/observable-map.any.js';
export const OBSERVABLE_MAP_GUARD='subscriber-step-and-count-v1';
const SHA='da0b81ddcdf6be7ca772013b6d3e3f98b3e2b00edd40c9eb58e8c3718b0a4a67';
const HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export function guardObservableMap(source,resources) {
 const expected={[OBSERVABLE_MAP_SOURCE]:SHA,'resources/testharness.js':HARNESS,'resources/testharnessreport.js':REPORTER};
 if(createHash('sha256').update(source).digest('hex')!==SHA || JSON.stringify(Object.keys(resources).sort())!==JSON.stringify(Object.keys(expected).sort()) || !Object.entries(expected).every(([name,hash])=>resources[name]===hash)) throw Error('unreviewed observable map resources');
 const start='test(() => {\n  const error = new Error("error");\n  const results = [];\n  let teardownCalled = false;\n\n  const source = new Observable((subscriber) => {';
 const finish='    assert_false(subscriber.active, "Unsubscription makes Subscriber inactive");\n    subscriber.next(3);\n    subscriber.complete();\n  });';
 const result='  assert_array_equals(results, [2, error],\n      "Mapper errors are emitted to Observer error() handler");';
 for(const text of [start,finish,result]) if(source.split(text).length!==2) throw Error('observable map fixture shape changed');
 return source.replace(start,start.replace('test(() => {','test(t => {').replace('  const source = new Observable((subscriber) => {','  let __wptMapChecks = 0;\n  const source = new Observable(t.step_func((subscriber) => {')).replace(finish,'    assert_false(subscriber.active, "Unsubscription makes Subscriber inactive");\n    __wptMapChecks++;\n    subscriber.next(3);\n    subscriber.complete();\n  }));').replace(result,'  assert_equals(__wptMapChecks, 1, "subscriber checks must run once");\n'+result);
}
