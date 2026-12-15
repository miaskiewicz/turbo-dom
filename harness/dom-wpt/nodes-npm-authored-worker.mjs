import {heldCreateDocument} from './createdocument-generation-held.mjs';
import {heldDoctype} from './doctype-generation-held.mjs';
// The npm HTML host is admitted only for these exact reviewed WPT bytes.
import { createHash } from 'node:crypto';
import { readFileSync, realpathSync } from 'node:fs';
import { resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';
import { NODE_NPM_AUTHORED_BLOBS, NODE_NPM_AUTHORED_HELPERS } from './cohorts/nodes-npm-authored.mjs';

const HARNESS_BLOBS = Object.freeze({
  'resources/testharness.js':'7a108d7cfa98ac413ddb38f82fd509fb2037dfcc25ccf466567520cbb6bdf1fa',
  'resources/testharnessreport.js':'3777176fc736b0a78cf7617b9613b220f635daae7536ec7ebb99c61dbb525aae',
});
function digest(bytes) { return createHash('sha256').update(bytes).digest('hex'); }
function resource(root, name) {
  const path = realpathSync(resolve(root, name));
  if (!path.startsWith(root + sep)) throw new Error('resource outside WPT root');
  return readFileSync(path);
}
export function reviewed(rootArg, file) {
  try {
    const root = realpathSync(rootArg), expected = NODE_NPM_AUTHORED_BLOBS[file];
    const entry = NODE_NPM_AUTHORED_HELPERS[file];
    const helpers = entry ? (Array.isArray(entry) ? entry : [entry]) : [];
    return !!expected && digest(resource(root,file)) === expected &&
      helpers.every(helper => digest(resource(root,helper.path)) === helper.sha256) &&
      Object.entries(HARNESS_BLOBS).every(([name, hash]) => digest(resource(root,name)) === hash);
  } catch { return false; }
}
async function cli([root, file]) {
  if (heldCreateDocument('npm',file)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'generated subtests unverified',results:[],complete:null})); return; }
  if (heldDoctype('npm',file)) { process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'generated subtests unverified',results:[],complete:null})); return; }
  if (!reviewed(root,file)) {
    process.stdout.write(JSON.stringify({file,outcome:'unsupported',reason:'npm fixture or harness bytes not reviewed',results:[]}));
  } else {
    await import('./worker.mjs');
  }
}
if (process.argv[1] && fileURLToPath(import.meta.url) === realpathSync(process.argv[1])) await cli(process.argv.slice(2));
