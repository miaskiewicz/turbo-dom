// Mock scorer data only; native-load-proof.test.mjs executes real delivery controls.
import {nativeClassicReceipt} from './native-classic-receipt.mjs';
import {NATIVE_LOAD_MODEL,NATIVE_LOAD_SOURCE_SHA256} from '../native-load-proof.mjs';
export function nativeLoadReceipt() {
  const {model,...assertions}=nativeClassicReceipt();
  return {nativeLoadProof:{model:NATIVE_LOAD_MODEL,sourceSha256:NATIVE_LOAD_SOURCE_SHA256,observed:1,targetWindow:true,typeLoad:true,inFlightWindowPath:true,finiteTimeStamp:true,failed:false},nativeLoadAssertions:assertions};
}
