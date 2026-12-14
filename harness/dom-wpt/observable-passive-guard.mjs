import {createHash} from 'node:crypto';
export const OBSERVABLE_PASSIVE_SOURCE='dom/observable/tentative/observable-event-target.window.js';
export const OBSERVABLE_PASSIVE_GUARD='subscriber-step-and-count-v1';
const SHA='db71a89e90d40a3fe2f2b3910c453c3fc31e74cef098fe80bc5e0ccff358adaf';
const HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
export function guardObservablePassive(source,resources) {
 const expected={[OBSERVABLE_PASSIVE_SOURCE]:SHA,'resources/testharness.js':HARNESS,'resources/testharnessreport.js':REPORTER};
 if(createHash('sha256').update(source).digest('hex')!==SHA || JSON.stringify(Object.keys(resources).sort())!==JSON.stringify(Object.keys(expected).sort()) || !Object.entries(expected).every(([name,hash])=>resources[name]===hash)) throw Error('unreviewed observable passive resources');
 const start="test(() => {\n  const target = new EventTarget();\n\n  const observable = target.when('event', {passive: true});";
 const before="  observable.subscribe(event => {\n    assert_false(event.defaultPrevented);";
 const end="    assert_false(event.defaultPrevented);\n  });\n\n  // Create a cancelable event";
 const dispatch="  target.dispatchEvent(event);\n}, \"EventTarget Observables can be 'passive'\");";
 for(const text of [start,before,end,dispatch]) if(source.split(text).length!==2) throw Error('observable passive fixture shape changed');
 return source.replace(start,start.replace('test(() => {','test(t => {')).replace(before,"  let __wptPassiveCalls = 0;\n  observable.subscribe(t.step_func(event => {\n    __wptPassiveCalls++;\n    assert_false(event.defaultPrevented);").replace(end,"    assert_false(event.defaultPrevented);\n  }));\n\n  // Create a cancelable event").replace(dispatch,"  target.dispatchEvent(event);\n  assert_equals(__wptPassiveCalls, 1, 'passive subscriber must run once');\n}, \"EventTarget Observables can be 'passive'\");");
}
