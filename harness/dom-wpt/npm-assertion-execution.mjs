import vm from 'node:vm';
import {ASSERTION_FACTORY_SOURCE,instrumentAssertionHarness} from './assertion-delivery-proof.mjs';
// The bridge stays in a function argument, outside the guest global.
export function initializeAssertionFactory(context,publisher,{main=false}={}) {
 const initialize=main?vm.runInThisContext(ASSERTION_FACTORY_SOURCE,{filename:'assertion-startup.js',timeout:5000}):vm.runInContext(ASSERTION_FACTORY_SOURCE,context,{filename:'assertion-startup.js',timeout:5000});
 return initialize(publisher);
}
export function executeAssertionHarness(source,context,factory,{main=false,filename='resources/testharness.js'}={}) {
 const delivered=instrumentAssertionHarness(source);
 const run=vm.compileFunction('return (()=>{__domWptAssertionFactory.beforeHarness();\n'+delivered+'\n;return __domWptAssertionFactory.bind();})();',['__domWptAssertionFactory'],{...(main?{}:{parsingContext:context}),filename});
 return run(factory);
}
