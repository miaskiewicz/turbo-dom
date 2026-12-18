import {createEnvironment,attestDocument} from './npm-conformance-runtime.mjs';
import {DOMParser} from '../../src/runtime/dom.mjs';
import {createWindow} from '../../src/runtime/window.mjs';
import {setDocumentConformance,resolveDomConformance} from '../../src/runtime/conformance.mjs';
import {initializeDocumentBase} from '../../src/runtime/url-reflection.mjs';
import {setDocumentCollectionBackend} from '../../src/runtime/collections.mjs';
import {parserAllowsOptionalNativeHost} from '../../src/runtime/parser.mjs';
import {CONFORMANCE_ENV,CHROME_VERSION_ENV,conformanceMode} from './conformance-mode.mjs';

// Parse the response before binding any Window or creation realm to its nodes.
export function createFrameDocumentEnvironment(source,mimeType,options={}){
  if(mimeType==='text/html')return createEnvironment(source,options);
  const mode=conformanceMode(process.env[CONFORMANCE_ENV],process.env[CHROME_VERSION_ENV]);
  if(options.domConformance!==undefined&&conformanceMode(options.domConformance)!==mode)throw Error('frame document mode mismatch');
  const document=new DOMParser().parseFromString(source,mimeType);
  setDocumentConformance(document,mode);
  const backend=process.env.TURBO_DOM_WPT_COLLECTION_BACKEND??options.collectionBackend??'auto';
  setDocumentCollectionBackend(document,backend,backend==='auto'&&parserAllowsOptionalNativeHost());
  const realm=createWindow(document,{...options,observable:options.observable!==false});
  initializeDocumentBase(document);
  attestDocument(document,mode);
  return {document,window:realm.window,globalKeys:realm.globalKeys,conformance:resolveDomConformance(mode),reset:()=>realm.resetGlobals()};
}
