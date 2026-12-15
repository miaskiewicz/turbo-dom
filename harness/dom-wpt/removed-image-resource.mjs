// This exact upstream fixture replaces the image before checking selector IDs.
// The URL is absent in pinned WPT; Chrome may make a genuine failing image GET.
import { execFileSync } from 'node:child_process';
import { lstatSync, realpathSync } from 'node:fs';
import { resolve } from 'node:path';
import { WPT_REVISION } from './official-manifest.mjs';
import { REMOVED_IMAGE_SOURCE, REMOVED_IMAGE_SHA } from './cohorts/inert-image-node.mjs';
export const MISSING_IMAGE_PATH = '/dom/nodes/foo.jpg';
const resources = Object.freeze({[REMOVED_IMAGE_SOURCE]:REMOVED_IMAGE_SHA,
  'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
  'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae'});
const template = () => ({schema:1,kind:'source-pinned-missing-image-v1',revision:WPT_REVISION,
  source:REMOVED_IMAGE_SOURCE,variant:'/'+REMOVED_IMAGE_SOURCE,resources:{...resources},
  missing:{path:MISSING_IMAGE_PATH,method:'GET',resourceType:'Image',frameScope:'main',status:404,maxResponses:1,
    bodySha256:'2e41191bc53c37df108dda8cfb0ce468a7eae14639c895548c6d5162992cb143',bytes:20,
    absence:{revision:WPT_REVISION,treeEntry:null,workingTree:'absent'}}});
function canonical(value) {
  if (Array.isArray(value)) return value.map(canonical);
  if (value && typeof value === 'object') return Object.fromEntries(Object.keys(value).sort().map(key=>[key,canonical(value[key])]));
  return value;
}
function same(a,b) { return JSON.stringify(canonical(a))===JSON.stringify(canonical(b)); }
export function reviewMissingImageResource(rootArg,file,variant,observed) {
  if (file!==REMOVED_IMAGE_SOURCE || variant!=='/'+file) return null;
  if (!same(observed,resources)) throw Error('unreviewed removed-image resource closure');
  const root=realpathSync(rootArg),path=MISSING_IMAGE_PATH.slice(1);
  const commit=execFileSync('git',['rev-parse','--verify',WPT_REVISION+'^{commit}'],{cwd:root,encoding:'utf8'}).trim();
  if (commit!==WPT_REVISION || execFileSync('git',['ls-tree','-r',WPT_REVISION,'--',path],{cwd:root,encoding:'utf8'}).trim()) throw Error('removed-image resource is not absent from pinned WPT tree');
  try {lstatSync(resolve(root,path));throw Error('removed-image resource exists in working tree');}
  catch(error) {if(error.code!=='ENOENT')throw error;}
  return template();
}
export function validMissingImageManifest(report,manifest) {
  return !!manifest && report.file===REMOVED_IMAGE_SOURCE && report.variant==='/'+REMOVED_IMAGE_SOURCE && same(report.resources,resources) && same(manifest,template());
}
export function validMissingImageResponse(response,manifest,origin) {
  return response.kind==='expected-missing' && response.path===MISSING_IMAGE_PATH &&
    response.url===origin+MISSING_IMAGE_PATH && response.status===404 && response.requestMethod==='GET' &&
    response.resourceType==='Image' && response.frameScope==='main' && response.mainDocument===false &&
    (response.referrer==='' || response.referrer===origin+manifest.variant) && response.resource===undefined && response.sha256===manifest.missing.bodySha256 && response.bytes===manifest.missing.bytes;
}
