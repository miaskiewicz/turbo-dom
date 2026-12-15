// Static route/resource inventory only. This never executes a WPT battery.
import {createHash} from 'node:crypto';
import {readFileSync,realpathSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {loadOfficialManifest,WPT_REVISION} from './official-manifest.mjs';
import {readCohorts,plan,provisionalHost} from './battery-plan.mjs';
import {dispatch} from './dispatch.mjs';
import {preflightResource} from './battery-run.mjs';
import {validateFrozenSelection} from './common-selection.mjs';
const base=fileURLToPath(new URL('.',import.meta.url)),sha=bytes=>createHash('sha256').update(bytes).digest('hex');
export async function auditNpmNodeHosts(root,selection) {
  const frozen=JSON.parse(readFileSync(selection));
  validateFrozenSelection(frozen,frozen.variants,WPT_REVISION);
  if(frozen.count!==401 || frozen.selectionSha256!=='2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3')throw Error('not the frozen401selection');
  const rows=plan(loadOfficialManifest(resolve(base,'official-dom-manifest.json'),root),await readCohorts(resolve(base,'cohorts')));
  const byKey=new Map(rows.map(row=>[row.source+'\0'+row.url,row]));
  const tracked=new Set(execFileSync('git',['ls-tree','-r','--name-only','HEAD','--','dom','domxpath','css/selectors','resources','_headers'],{cwd:root,encoding:'utf8'}).trim().split('\n'));
  const routes=[],hosts=[];
  for(const item of frozen.variants){
    const row=byKey.get(item.source+'\0'+item.url);if(!row)throw Error('missing planned source '+item.source);
    const route=dispatch(row,'npm',{});
    const entry={source:row.source,url:row.url,route:route?.script??null,provisional:route?provisionalHost('npm',route):null};routes.push(entry);
    if(route && (['npm-classic-worker.mjs','nodes-npm-authored-worker.mjs'].includes(route.script) || route.script==='worker.mjs' && /^dom\/(nodes|collections|traversal)\//.test(row.source))){
      const checked=preflightResource(root,row,'npm',tracked);
      hosts.push({...entry,semanticExecution:'not-run',preflight:checked});
    }
  }
  const files=['runtime-event-error-proof.mjs','npm-authored-host.mjs','cohorts/npm-window-events.mjs','npm-node-host-audit.mjs','npm-classic-worker.mjs','npm-classic-assertion-proof.mjs','nodes-npm-authored-worker.mjs','worker.mjs','dispatch.mjs','battery-plan.mjs','battery-run.mjs','cohorts/range-classic.mjs','cohorts/nodes-npm-authored.mjs','collection-iteration-proof.mjs','nodelist-iteration-proof.mjs','tokenlist-iteration-proof.mjs'];
  return {kind:'bounded npm authored node/collection/traversal host audit; not a full battery or browser-host certification',wptRevision:WPT_REVISION,selectionSha256:frozen.selectionSha256,selectionVariants:401,
    sourceCommit:execFileSync('git',['rev-parse','HEAD'],{cwd:base,encoding:'utf8'}).trim(),trackedDiffSha256:sha(execFileSync('git',['diff','HEAD','--'],{cwd:base})),
    sourceHashes:Object.fromEntries(files.map(file=>[file,sha(readFileSync(resolve(base,file)))])),routes,hosts};
}
if(process.argv[1] && realpathSync(process.argv[1])===fileURLToPath(import.meta.url))process.stdout.write(JSON.stringify(await auditNpmNodeHosts(...process.argv.slice(2)),null,2)+'\n');
