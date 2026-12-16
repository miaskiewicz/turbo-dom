import {nativeAssertionFactory,nativeAssertionHarness,nativeAssertionReceiptSource} from './native-assertion-delivery.mjs';

// Keep every original classic script boundary and global declaration scope.
export function canonicalClassicScripts(scripts){
  if(!Array.isArray(scripts)||scripts.length<2||scripts.some(source=>typeof source!=='string'||source.includes('__nativeClassicCanonical')))throw Error('invalid canonical classic scripts');
  const harness=scripts[0],guarded=nativeAssertionHarness(harness);
  if(guarded===null)throw Error('canonical classic harness is not pinned');
  const factory=nativeAssertionFactory(scripts),delivered=scripts.slice();
  delivered[0]=`const __nativeClassicCanonicalStringify=JSON.stringify;
const __domWptAssertionFactory=${factory.source};
__domWptAssertionFactory.beforeHarness();
${guarded}
const __nativeClassicCanonicalReceipt=(()=>{
  const __nativeAssertionMeasure=__domWptAssertionFactory.bind();
  const __nativeAssertionSetPrototypeOf=Object.setPrototypeOf;
  return ()=>${nativeAssertionReceiptSource(harness,'',factory.captureSha256)};
})();`;
  return delivered;
}
