import {createHash} from 'node:crypto';

export const CONSTRUCTIBLE_SOURCE='dom/events/EventTarget-constructible.any.js';
export const CONSTRUCTIBLE_GUARD='callback-and-assertions-v1';
const SOURCE_SHA='f345e70db0bfcfe8a6a5e0ba4251ad55c79ce6955998991243d6e3277b80ae0e';
const HARNESS_SHA='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER_SHA='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const digest=value=>createHash('sha256').update(value).digest('hex');

// This exact fixture's second test never checks whether its listener ran.
// Route its assertions through the test and require one callback.
export function guardConstructible(source,resources) {
 const keys=[CONSTRUCTIBLE_SOURCE,'resources/testharness.js','resources/testharnessreport.js'].sort();
 if(JSON.stringify(Object.keys(resources).sort())!==JSON.stringify(keys) || digest(source)!==SOURCE_SHA || resources[CONSTRUCTIBLE_SOURCE]!==SOURCE_SHA || resources['resources/testharness.js']!==HARNESS_SHA || resources['resources/testharnessreport.js']!==REPORTER_SHA) throw Error('unreviewed constructible resources');
 const start='test(() => {\n  const target = new EventTarget();\n  const event = new Event("foo");';
 const before='  target.addEventListener("foo", listener, { once: true });\n  target.dispatchEvent(event);';
 if(source.split(start).length!==2 || source.split(before).length!==2) throw Error('constructible fixture shape changed');
 return source.replace(start,start.replace('test(() => {','test(t => {')).replace(before,`  let __wptListenerCalls = 0;
  target.addEventListener("foo", t.step_func(function(e) { __wptListenerCalls++; listener(e); }), { once: true });
  target.dispatchEvent(event);
  assert_equals(__wptListenerCalls, 1, "listener must run once");`);
}
