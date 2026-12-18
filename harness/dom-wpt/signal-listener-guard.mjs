import {createHash} from 'node:crypto';
export const SIGNAL_GUARD_SOURCE='dom/events/AddEventListenerOptions-signal.any.js';
export const SIGNAL_GUARD='positive-listener-controls-v1';
const SOURCE_SHA='26d439086c069f05f930ee3a3fda181e0034b489a89a7031696106cbdd97bc4c';
const HARNESS='7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa';
const REPORTER='3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae';
const sha=x=>createHash('sha256').update(x).digest('hex');
export function guardSignal(source,resources){
 const keys=[SIGNAL_GUARD_SOURCE,'resources/testharness.js','resources/testharnessreport.js'].sort();
 if(JSON.stringify(Object.keys(resources).sort())!==JSON.stringify(keys)||sha(source)!==SOURCE_SHA||resources[SIGNAL_GUARD_SOURCE]!==SOURCE_SHA||resources['resources/testharness.js']!==HARNESS||resources['resources/testharnessreport.js']!==REPORTER)throw Error('unreviewed signal resources');
 function edit(name,fn){const tail=`}, "${name}");`,end=source.indexOf(tail),start=source.lastIndexOf('test(function() {',end);if(end<0||start<0||source.indexOf(tail,end+1)!==-1)throw Error('signal fixture shape changed');const block=source.slice(start,end),updated=fn(block);source=source.slice(0,start)+updated+source.slice(end);}
 function once(block,needle,replacement){if(block.split(needle).length!==2)throw Error('signal fixture shape changed');return block.replace(needle,replacement);}
 const single="  et.addEventListener('test', handler, { signal: controller.signal });";
 const onceAdd="  et.addEventListener('test', handler, { signal: controller.signal, once: true });";
 const captureAdd="  et.addEventListener('test', handler, { signal: controller.signal, capture: true });";
 const warm="\n  et.dispatchEvent(new Event('test'));\n  assert_equals(count, 1, 'positive listener control');\n  count = 0;";
 edit('Passing an AbortSignal to addEventListener does not prevent removeEventListener',b=>once(b,single,single+warm));
 for(const name of ['Passing an AbortSignal to addEventListener works with the once flag','Removing a once listener works with a passed signal'])edit(name,b=>once(b,onceAdd,onceAdd+warm+'\n'+onceAdd));
 edit('Passing an AbortSignal to addEventListener works with the capture flag',b=>once(b,captureAdd,captureAdd+warm));
 edit('Passing an AbortSignal to multiple listeners',b=>{const both="  et.addEventListener('first', handler, { signal: controller.signal, once: true });\n  et.addEventListener('second', handler, { signal: controller.signal, once: true });";return once(b,both,both+"\n  et.dispatchEvent(new Event('first'));\n  et.dispatchEvent(new Event('second'));\n  assert_equals(count, 2, 'positive listener controls');\n  count = 0;\n"+both);});
 for(const name of ['Aborting from a listener does not call future listeners','Adding then aborting a listener in another listener does not call it'])edit(name,b=>{b=once(b,"  et.addEventListener('test', () => {", "  let __wptCalled = false;\n  et.addEventListener('test', () => {\n    __wptCalled = true;");return b+"  assert_true(__wptCalled, 'aborting listener must run');\n  assert_true(controller.signal.aborted, 'controller must abort');\n";});
 edit('Aborting from a nested listener should remove it',b=>b+"  assert_equals(count, 6, 'nested listener count');\n  assert_true(ac.signal.aborted, 'nested listener must abort');\n");
 return source;
}
