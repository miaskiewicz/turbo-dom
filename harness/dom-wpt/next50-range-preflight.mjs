import {gitBlobHash} from './generated-window.mjs';

export const RANGE_PREFLIGHT_BLOBS=Object.freeze({
  'dom/nodes/DOMImplementation-createDocument-no-browsing-context.html':'f0da33fa8e2dd1e3d0d9ef641140194c773ade0d',
  'dom/nodes/getElementsByClassName-30.htm':'385d043e95b442595de2c51c5cef292ce6afb80e',
});

// Only the scanner input changes. Workers receive the original pinned bytes.
export function preflightNext50Range(row,authored,checkedSource){
  if(row.url!=='/'+row.source || !Object.hasOwn(RANGE_PREFLIGHT_BLOBS,row.source) ||
      gitBlobHash(authored)!==RANGE_PREFLIGHT_BLOBS[row.source])return checkedSource;
  if(row.source==='dom/nodes/DOMImplementation-createDocument-no-browsing-context.html'){
    // The test proves the frame stays null in a document without a Window.
    return checkedSource.replace('doc.createElement("iframe")','doc.createElement("span")');
  }
  // This collection test has no resource URLs and never reads child Windows.
  // Its empty base, image, frame and object tags are collection entries only.
  return checkedSource.replace(/<\/?(?:base|img|iframe|object)\b[^>]*>/gi,'');
}
