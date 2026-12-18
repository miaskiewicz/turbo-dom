#!/usr/bin/env python3
"""Bounded mode proof; never runs the frozen 401 battery."""
import argparse, datetime, gzip, hashlib, json, os, pathlib, platform, shutil, subprocess
p=argparse.ArgumentParser();p.add_argument('--repo',required=True);p.add_argument('--out',required=True);p.add_argument('--wpt',required=True);p.add_argument('--target',required=True);p.add_argument('--sdk',required=True);p.add_argument('--source',required=True);a=p.parse_args()
repo=pathlib.Path(a.repo).resolve();out=pathlib.Path(a.out).resolve();out.mkdir(parents=True,exist_ok=False)
def sha(path):return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args],text=True).strip()
def clean():
 assert git('rev-parse','HEAD')==source,'source commit changed'
 assert not git('status','--porcelain','--untracked-files=all'),'source checkout must be clean'
source=git('rev-parse',a.source);clean();node=shutil.which('node');cargo=shutil.which('cargo');sdk=pathlib.Path(a.sdk).resolve();identity=json.loads((sdk/'sdk.json').read_text())
archive=sdk/identity['archive'];binding=sdk/identity['binding'];assert sha(archive)==identity['archiveSha256'];assert sha(binding)==identity['bindingSha256']
env=os.environ.copy();sdk_env={'RUSTY_V8_ARCHIVE':str(archive),'RUSTY_V8_ARCHIVE_SHA256':sha(archive),'RUSTY_V8_SRC_BINDING_PATH':str(binding),'RUSTY_V8_SRC_BINDING_SHA256':sha(binding)};env.update(sdk_env)
examples=['parity_probe','wpt_document_probe','wpt_async_probe','wpt_classic_probe'];build=[cargo,'build','-p','turbo-dom-browser-env','--features','host-internals','--offline','--locked','--target-dir',str(pathlib.Path(a.target).resolve())]
for example in examples:build+=['--example',example]
started=datetime.datetime.now(datetime.timezone.utc).isoformat();build_result=subprocess.run(build,cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.STDOUT);(out/'native-build.log').write_bytes(build_result.stdout);assert build_result.returncode==0,build_result.stdout.decode();clean()
probes=out/'probes';probes.mkdir();binary_hashes={}
for example in examples:
 src=pathlib.Path(a.target)/'debug/examples'/example;dst=probes/example;shutil.copy2(src,dst);dst.chmod(0o555);binary_hashes[example]=sha(dst)
tracked=git('ls-files').splitlines();source_paths=[x for x in tracked if x.startswith('harness/dom-wpt/') and x.endswith(('.mjs','.cjs')) or x in ['Cargo.toml','Cargo.lock'] or x.startswith('crates/turbo-dom-browser-env/') and x.endswith('.rs')]
source_hashes={x:sha(repo/x) for x in source_paths}
addons={str(x.relative_to(repo)):sha(x) for folder in [repo,repo/'native-css'] for x in folder.glob('*.node')}
v8_inputs={name:sha(repo/'crates/turbo-dom-v8/crate'/name) for name in ['Cargo.toml','build.rs','src/lib.rs','src/function.rs','src/isolate.rs','src/binding.cc']}
manifest={'kind':'bounded integrated conformance-mode proof; not a 401 battery','sourceCommit':source,'sourceTree':git('rev-parse','HEAD^{tree}'),'sourceStatus':'clean before build and after each run','startedAt':started,'platform':platform.platform(),'node':subprocess.check_output([node,'--version'],text=True).strip(),'nodeExecutableSha256':sha(pathlib.Path(node).resolve()),'cargo':subprocess.check_output([cargo,'--version'],text=True).strip(),'nativeBuild':{'command':build,'environment':sdk_env,'returnCode':build_result.returncode,'logSha256':sha(out/'native-build.log'),'note':'Direct local build from this clean checkout; recorded inputs are not independent build attestation.'},'nativeBinaries':binary_hashes,'nativeGeneratedV8Inputs':v8_inputs,'npmAddonInputs':addons,'npmAddonLimit':'Existing parser/CSS addon bytes are recorded; these addons were not rebuilt from this commit. npm runtime JS is from the clean tracked source.','sourceFilesSha256':source_hashes,'samples':[]}
base=[node,'harness/dom-wpt/battery-run.mjs','--execute','--wpt',str(pathlib.Path(a.wpt).resolve())]
probe_flags=['--probe',str(probes/'parity_probe'),'--document-probe',str(probes/'wpt_document_probe'),'--async-probe',str(probes/'wpt_async_probe'),'--classic-probe',str(probes/'wpt_classic_probe')]
# Avoid any source rewriting: these are the metadata's exact original WPT variants.
obs=json.loads(subprocess.check_output([node,'--input-type=module','-e',"import {SAME_REALM_OBSERVABLE_SOURCES as s} from './harness/dom-wpt/npm-observable-same-realm.mjs';console.log(JSON.stringify(Object.keys(s)));"],cwd=repo,text=True))
cases=[('npm','pi','/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml'),('browserEnv','pi','/dom/nodes/Document-createProcessingInstruction-xhtml.xhtml'),('browserEnv','parity-route','/dom/traversal/NodeFilter-constants.html'),('browserEnv','async-route','/dom/abort/abort-signal-any.any.html'),('browserEnv','classic-route','/dom/ranges/Range-collapse.html'),('browserEnv','frame-route','/dom/nodes/node-creation-realm.html')]
cases += [('npm','observable-'+str(i),'/'+file.removesuffix('.js')+'.html') for i,file in enumerate(obs)]
for engine,label,variant in cases:
 for mode in ['chrome-158','spec']:
  clean();name=f'{engine}-{label}-{mode}';args=base+['--engine',engine,'--dom-conformance',mode,'--only',variant,'--journal',str(out/(name+'.jsonl'))]+(probe_flags if engine=='browserEnv' else [])
  run=subprocess.run(args,cwd=repo,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=120)
  (out/(name+'.json')).write_bytes(run.stdout);(out/(name+'.stderr')).write_bytes(run.stderr)
  data=json.loads(run.stdout);assert data['implementation']==source;assert data['sourceState']['dirty'] is False;assert data['domConformance']==mode;assert len(data['reports'])==1
  row=data['reports'][0];controls=[x for x in row.get('execution',{}).get('trace',[]) if x.get('stage')=='dom-conformance'];assert row.get('domConformance')==mode
  if row['outcome'] in ['complete','incomplete']:
   assert row['execution']['traceTruncated'] is False and controls
   assert all(x['engine']==engine and x['mode']==mode and x['accepted']==(mode=='spec') for x in controls)
  sample={'name':name,'engine':engine,'mode':mode,'variant':variant,'command':args,'returnCode':run.returncode,'reportSha256':sha(out/(name+'.json')),'journalSha256':sha(out/(name+'.jsonl')),'stderrSha256':sha(out/(name+'.stderr')),'outcome':row['outcome'],'reason':row.get('reason') or row.get('error'),'pass':sum(x['status']==0 for x in row['results']),'fail':sum(x['status']==1 for x in row['results']),'other':sum(x['status'] not in [0,1] for x in row['results']),'modeControls':controls,'windowHost':row.get('windowHost'),'frameHost':row.get('frameHost'),'workerScript':row.get('execution',{}).get('script')}
  if mode=='spec':
   score_args=[node,'harness/dom-wpt/battery-spec-report.mjs',str(out/(name+'.json'))];score=subprocess.run(score_args,cwd=repo,stdout=subprocess.PIPE,stderr=subprocess.PIPE);assert score.returncode==0,score.stderr.decode();(out/(name+'-score.json')).write_bytes(score.stdout);sample['scoreCommand']=score_args;sample['scoreSha256']=sha(out/(name+'-score.json'));sample['counts']=json.loads(score.stdout)['counts']
  manifest['samples'].append(sample);(out/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n');print(json.dumps({key:sample[key] for key in ['name','outcome','pass','fail','other']}),flush=True);clean()
assert {example:sha(probes/example) for example in examples}==binary_hashes
assert addons=={str(x.relative_to(repo)):sha(x) for folder in [repo,repo/'native-css'] for x in folder.glob('*.node')}
manifest['finishedAt']=datetime.datetime.now(datetime.timezone.utc).isoformat();manifest['finalSourceStatus']='clean';manifest['reproduceScriptSha256']=sha(__file__);(out/'manifest.json').write_text(json.dumps(manifest,indent=2)+'\n')
print(json.dumps({'samples':len(manifest['samples']),'complete':sum(x['outcome']=='complete' for x in manifest['samples']),'pass':sum(x['pass'] for x in manifest['samples']),'fail':sum(x['fail'] for x in manifest['samples'])}),flush=True)
