// Mock scorer input only. Real delivery controls live in native-classic-assertion-proof.test.mjs.
import {CLASSIC_ASSERTION_ROWS} from '../npm-classic-assertion-proof.mjs';
import {NATIVE_CLASSIC_ASSERTION_MODEL,NATIVE_CLASSIC_ASSERTION_SHA256} from '../native-classic-assertion-proof.mjs';
export function nativeClassicReceipt(extra={}) {
  return {model:'preparsed-document-output-suppressed',assertion:NATIVE_CLASSIC_ASSERTION_MODEL,assertionSourceSha256:NATIVE_CLASSIC_ASSERTION_SHA256,assertionResults:CLASSIC_ASSERTION_ROWS.map(row=>({...row})),...extra};
}
