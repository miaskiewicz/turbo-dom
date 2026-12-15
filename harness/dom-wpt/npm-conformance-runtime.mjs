export {Node,MutationObserver} from '../../src/runtime/dom.mjs';
// Each harness environment gets an explicit trusted mode.
import {createEnvironment as createRuntimeEnvironment} from '../../src/runtime/index.mjs';
import {writeSync} from 'node:fs';
import {Document} from '../../src/runtime/dom.mjs';
import {setDocumentConformance} from '../../src/runtime/conformance.mjs';
import {CONFORMANCE_ENV, CHROME_VERSION_ENV, conformanceMode, expectedPiAcceptance} from './conformance-mode.mjs';

export function createEnvironment(html, options) {
  const mode = conformanceMode(process.env[CONFORMANCE_ENV],process.env[CHROME_VERSION_ENV]);
  if ((options?.domConformance !== undefined || options?.chromeVersion !== undefined) && conformanceMode(options?.domConformance,options?.chromeVersion) !== mode) throw Error('worker conformance option mismatch');
  const env = createRuntimeEnvironment(html, {...options, domConformance:mode,chromeVersion:undefined});
  attestDocument(env.document,mode);
  return env;
}
export function createHarnessDocument() {
  const mode=conformanceMode(process.env[CONFORMANCE_ENV],process.env[CHROME_VERSION_ENV]);
  const document=new Document();
  setDocumentConformance(document,mode);
  attestDocument(document,mode);
  return document;
}
function attestDocument(document,mode) {
  let accepted = false;
  try { accepted = document.createProcessingInstruction('\ufffd', '').target === '\ufffd'; }
  catch (error) { if (error.name !== 'InvalidCharacterError') throw error; }
  if (accepted !== expectedPiAcceptance(mode)) throw Error('runtime conformance control failed');
  try { writeSync(3, JSON.stringify({stage:'dom-conformance', engine:'npm', mode, control:'pi-replacement-character', accepted})+'\n'); } catch {}
}
