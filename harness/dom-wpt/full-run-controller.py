#!/usr/bin/env python3
"""Five frozen DOM WPT runs with qualified default native payloads. No opt-in."""
import argparse,shlex,collections,datetime,hashlib,json,os,pathlib,shutil,subprocess,time
p=argparse.ArgumentParser();
for key in ['repo','out','wpt','target','sdk','chrome','playwright','source','node-prefix','node-gyp','frozen-selection']:p.add_argument('--'+key,required=True)
mode=p.add_mutually_exclusive_group(required=True);mode.add_argument('--prepare-only',action='store_true');mode.add_argument('--execute-all',action='store_true')
a=p.parse_args();repo=pathlib.Path(a.repo).resolve();out=pathlib.Path(a.out).resolve();art=out/'artifacts';logs=out/'logs'
node_prefix=pathlib.Path(a.node_prefix).resolve();node=str(node_prefix/'bin/node');node_gyp=pathlib.Path(a.node_gyp).resolve();headers=node_prefix/'include/node'
assert not out.is_relative_to(repo),'write evidence outside the immutable source checkout'
if a.prepare_only:
 status=subprocess.check_output(['git','-C',str(repo),'status','--porcelain','--untracked-files=all'],text=True)
 print(json.dumps({'state':'prepared only; no build, payload load, host control or WPT execution','requestedSource':a.source,'observedHead':subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD'],text=True).strip(),'sourceStatus':status,'outMustBeFresh':not out.exists(),'pathsExist':{str(x):pathlib.Path(x).exists() for x in [a.wpt,a.sdk,a.chrome,a.playwright,node,node_gyp,headers,a.frozen_selection]},'sequence':['fresh Chrome158','npm chrome-158','browserEnv chrome-158','npm spec','browserEnv spec'],'requiredContract':'ordinary Window + default built-in native parser uses genuine default Observable and auto native HTMLCollection on this qualified Node26 host; no opt-in override','receiptPolicy':'Fresh generated receipts are retained in the evidence directory; existing untracked receipts cause clean-source rejection and are never deleted or ignored. Use a separate clean checkout.','runGate':'Final source merge and coordinated build slot must be confirmed before --execute-all.'},indent=2));raise SystemExit(0)
def require_owned_directory(base, relative, reject_child_links=False):
 directory=base/relative
 assert directory.resolve().is_relative_to(base),'write directory resolves outside source checkout: '+relative
 current=base
 for part in pathlib.Path(relative).parts:
  current=current/part
  assert not current.is_symlink(),'write directory has a symlink parent: '+str(current)
 if reject_child_links and directory.exists():
  assert all(not child.is_symlink() for child in directory.rglob('*')),'existing build tree has symlinks: '+relative
for relative in ['native-css','native-promise','native-collections']:
 require_owned_directory(repo,relative)
require_owned_directory(repo,'native-promise/build',True)
assert not out.exists(),'refusing to reuse an evidence directory'
out.mkdir(parents=True);art.mkdir();logs.mkdir()
frozen=json.loads(pathlib.Path(a.frozen_selection).read_text());assert frozen['count']==401 and frozen['selectionSha256']=='2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3'
shutil.copy2(a.frozen_selection,out/'frozen-selection.json')
def sha(path):return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args],text=True).strip()
def now():return datetime.datetime.now(datetime.timezone.utc).isoformat()
source=git('rev-parse',a.source);empty=hashlib.sha256(b'').hexdigest()
def clean():
 assert git('rev-parse','HEAD')==source,'source commit changed'
 assert not git('status','--porcelain','--untracked-files=all'),'source checkout is dirty'
 assert hashlib.sha256(subprocess.check_output(['git','-C',str(repo),'diff','--binary','HEAD'])).hexdigest()==empty
clean();removed_env=sorted(k for k in os.environ if k.startswith(('TURBO_DOM_','WPT_','HOST_SWEEP_')) or k in {'NODE_OPTIONS','NODE_PATH','NODE_V8_COVERAGE'});env={k:v for k,v in os.environ.items() if k not in removed_env};env['PATH']=str(node_prefix/'bin')+os.pathsep+env.get('PATH','');sdk=pathlib.Path(a.sdk).resolve();sdk_id=json.loads((sdk/'sdk.json').read_text());archive=sdk/sdk_id['archive'];binding=sdk/sdk_id['binding'];assert sha(archive)==sdk_id['archiveSha256'];assert sha(binding)==sdk_id['bindingSha256']
env.update({'CARGO_TARGET_DIR':str(pathlib.Path(a.target).resolve()),'CARGO_NET_OFFLINE':'true','RUSTY_V8_ARCHIVE':str(archive),'RUSTY_V8_ARCHIVE_SHA256':sha(archive),'RUSTY_V8_SRC_BINDING_PATH':str(binding),'RUSTY_V8_SRC_BINDING_SHA256':sha(binding)})
cargo=shutil.which('cargo');commands={};events=[]
assert pathlib.Path(node).is_file() and node_gyp.is_file() and headers.is_dir()
def journal_progress(path):
 if not path or not path.exists():return None
 try:
  rows=[json.loads(line) for line in path.read_text().splitlines() if line.strip()];variants=[x['report'] for x in rows if x.get('kind')=='variant'];return {'recorded':len(variants),'outcomes':dict(collections.Counter(x['outcome'] for x in variants)),'last':variants[-1]['variant'] if variants else None}
 except Exception:return {'status':'journal append in progress'}
def run(label,args,output=None,allowed=(0,),journal=None):
 output=pathlib.Path(output) if output else logs/(label+'.stdout');stderr=logs/(label+'.stderr');assert not output.exists() and not stderr.exists(),label+' output already exists'
 commands[label]={'args':[str(x) for x in args],'cwd':str(repo),'stdout':str(output),'stderr':str(stderr),'startedAt':now()};(out/'commands.json').write_text(json.dumps(commands,indent=2)+'\n');print(json.dumps({'stage':'START','label':label,'at':now()}),flush=True);start=time.monotonic()
 with output.open('wb') as stdout,stderr.open('wb') as err:
  process=subprocess.Popen([str(x) for x in args],cwd=repo,env=env,stdout=stdout,stderr=err)
  while True:
   try:code=process.wait(timeout=30);break
   except subprocess.TimeoutExpired:print(json.dumps({'stage':'PROGRESS','label':label,'elapsedSeconds':round(time.monotonic()-start),'journal':journal_progress(journal)}),flush=True)
 commands[label].update(returnCode=code,finishedAt=now(),elapsedSeconds=time.monotonic()-start,stdoutSha256=sha(output),stderrSha256=sha(stderr));(out/'commands.json').write_text(json.dumps(commands,indent=2)+'\n');print(json.dumps({'stage':'END','label':label,'code':code,'elapsedSeconds':round(time.monotonic()-start),'journal':journal_progress(journal)}),flush=True);assert code in allowed,(label,code,str(stderr));return code

def tree(path):
 path=pathlib.Path(path);files=[];links=[];cycles=[]
 def walk(directory,relative,ancestors):
  real=directory.resolve();
  if real in ancestors:cycles.append(relative);return
  for child in sorted(directory.iterdir(),key=lambda x:x.name):
   if child.name in {'.git','target','node_modules','__pycache__'}:continue
   name=str(pathlib.PurePosixPath(relative)/child.name)
   if child.is_symlink():links.append([name,os.readlink(child)])
   if child.is_dir():walk(child,name,ancestors|{real})
   elif child.is_file():files.append([name,sha(child)])
 walk(path,'',set());return {'sha256':hashlib.sha256(json.dumps(files,separators=(',',':')).encode()).hexdigest(),'files':len(files),'symlinks':links,'cyclesExcluded':cycles}

generated={str(x):tree(x) for x in [repo/'crates/turbo-dom-v8/crate',repo/'crates/turbo-dom-tiny-skia/crate']}
identity={'kind':'Five exact-source full frozen DOM WPT runs with fresh raw-wire Chrome oracle','sourceCommit':source,'sourceTree':git('rev-parse','HEAD^{tree}'),'sourceStatus':'clean','relinkControl':'Source contents unchanged; own root src/lib.rs and four example source mtimes advanced before builds to force own-package relinks after shared-target alias use. Compiler log package paths checked.','startedAt':now(),'tools':{x:subprocess.check_output([x,'--version'],text=True).strip() for x in [node,'rustc','cargo']},'toolExecutableSha256':{x:sha(pathlib.Path(shutil.which(x)).resolve()) for x in [node,'rustc','cargo']},'removedTaskOverrideNames':removed_env,'nodeHeaderInput':tree(headers),'nodeGypInput':tree(node_gyp.parent.parent),'environment':{k:env[k] for k in ['CARGO_TARGET_DIR','CARGO_NET_OFFLINE','RUSTY_V8_ARCHIVE','RUSTY_V8_ARCHIVE_SHA256','RUSTY_V8_SRC_BINDING_PATH','RUSTY_V8_SRC_BINDING_SHA256']},'generatedInputsBefore':generated,'sourceFiles':{name:sha(repo/name) for name in ['Cargo.toml','Cargo.lock','package.json','package-lock.json','index.js','index.d.ts']},'chromeSha256':sha(a.chrome),'playwrightInput':tree(a.playwright),'controllerSha256':sha(__file__),'limits':'Controlled local incremental builds with input hashes. Not independent build attestation or fully hermetic/reproducible-build certification; platform SDK/toolchain support libraries and every npm transitive dependency are not fully hashed.'}
assert identity['chromeSha256']=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'
(out/'before-identity.json').write_text(json.dumps(identity,indent=2)+'\n')
# Only mtimes change; source bytes and Git diff remain fixed.
for rel in ['src/lib.rs']+[f'crates/turbo-dom-browser-env/examples/{name}.rs' for name in ['parity_probe','wpt_document_probe','wpt_async_probe','wpt_classic_probe']]:os.utime(repo/rel,None)
clean()
run('cargo-metadata',[cargo,'metadata','--offline','--locked','--format-version','1'],out/'cargo-metadata.json')
# Own ordinary files only: never rebuild through links into another checkout.
linked_targets={}
for name in ['turbo-dom-parser.darwin-arm64.node','native-css/turbo-dom-css.darwin-arm64.node','native-promise/promise-host.node-v147.darwin-arm64.node','native-collections/collection-host.node-v147.darwin-arm64.node']:
 path=repo/name
 if path.is_symlink():linked_targets[str(path.resolve())]=sha(path);path.unlink()
 elif path.is_file():
  assert subprocess.run(['git','-C',str(repo),'check-ignore','-q',str(path)],stdout=subprocess.DEVNULL).returncode==0
  path.unlink()
originals={name:(repo/name).read_bytes() for name in ['index.js','index.d.ts']}
for name,data in originals.items():(art/(name+'.before')).write_bytes(data)
parser_cmd=[str(repo/'node_modules/.bin/napi'),'build','--platform','--cargo-flags=--offline --locked']
try:
 run('parser-build',parser_cmd)
 assert 'Compiling turbo-dom-parser' in ((logs/'parser-build.stdout').read_text()+(logs/'parser-build.stderr').read_text()) and str(repo) in ((logs/'parser-build.stdout').read_text()+(logs/'parser-build.stderr').read_text())
 for name in originals:shutil.copyfile(repo/name,art/(name+'.generated'))
finally:
 for name,data in originals.items():(repo/name).write_bytes(data)
clean();assert (repo/'turbo-dom-parser.darwin-arm64.node').is_file();assert not (repo/'turbo-dom-parser.darwin-arm64.node').is_symlink()
shutil.copy2(repo/'turbo-dom-parser.darwin-arm64.node',art/'turbo-dom-parser.darwin-arm64.node')
css_cmd=[cargo,'build','--offline','--locked','--release','--no-default-features','--features','napi-bind,css-backend','--target','aarch64-apple-darwin'];run('css-build',css_cmd)
assert 'Compiling turbo-dom-parser' in ((logs/'css-build.stdout').read_text()+(logs/'css-build.stderr').read_text())
css_library=pathlib.Path(a.target)/'aarch64-apple-darwin/release/libturbo_dom_parser.dylib';shutil.copy2(css_library,repo/'native-css/turbo-dom-css.darwin-arm64.node');shutil.copy2(css_library,art/'turbo-dom-css.darwin-arm64.node');clean()
probes=['parity_probe','wpt_document_probe','wpt_async_probe','wpt_classic_probe'];native_cmd=[cargo,'build','--offline','--locked','-p','turbo-dom-browser-env','--features','host-internals']
for name in probes:native_cmd+=['--example',name]
run('native-build',native_cmd)
assert 'Compiling turbo-dom-browser-env' in ((logs/'native-build.stdout').read_text()+(logs/'native-build.stderr').read_text()) and str(repo/'crates/turbo-dom-browser-env') in ((logs/'native-build.stdout').read_text()+(logs/'native-build.stderr').read_text())
for name in probes:shutil.copy2(pathlib.Path(a.target)/'debug/examples'/name,art/name)
# Build the two matching public-V8 payloads. No prebuilt identity is relabeled.
promise_name='promise-host.node-v147.darwin-arm64.node';promise_json='promise-host.node-v147.darwin-arm64.json';collection_name='collection-host.node-v147.darwin-arm64.node'
promise_receipt=repo/'native-promise'/promise_json;assert not promise_receipt.exists(),'preserve existing receipts; start in a clean checkout'
promise_cmd=[node,'scripts/build-promise-host.mjs',str(node_prefix),str(node_gyp),'--require-capability'];run('promise-build',promise_cmd)
run('promise-receipt-check',['python3','scripts/promise-host-artifacts.py','check','--target','darwin-arm64'])
promise_record=json.loads(promise_receipt.read_text());assert promise_record['available'] is True and promise_record['binarySha256']==sha(repo/'native-promise'/promise_name)
shutil.copy2(repo/'native-promise'/promise_name,art/promise_name);shutil.move(str(promise_receipt),str(art/promise_json));clean()
collection_cmd=[node,'scripts/agent/build-collection-host.mjs','--headers',str(headers),'--out',str(art/collection_name)];run('collection-build',collection_cmd)
collection_receipt=art/(collection_name+'.json');collection_record=json.loads(collection_receipt.read_text())
assert collection_record['apiVersion']==2 and collection_record['available'] is True and collection_record['binarySha256']==sha(art/collection_name)
assert collection_record['sourceSha256']==sha(repo/'native-collections/collection_host.cc') and collection_record['builderSha256']==sha(repo/'scripts/agent/build-collection-host.mjs')
(repo/'native-collections').mkdir(exist_ok=True);shutil.copy2(art/collection_name,repo/'native-collections'/collection_name)
payload_receipts={promise_json:sha(art/promise_json),collection_name+'.json':sha(collection_receipt)}
assert tree(headers)==identity['nodeHeaderInput'] and tree(node_gyp.parent.parent)==identity['nodeGypInput'],'build tool/header input changed'
extra_builds={'promise':shlex.join(promise_cmd),'collection':shlex.join(collection_cmd)}
identity['nativePayloadBuilds']={'commands':extra_builds,'receipts':payload_receipts,'promise':promise_record,'collections':collection_record,'generatedReceiptMove':{'from':str(promise_receipt),'to':str(art/promise_json),'reason':'Fresh generated receipt retained outside immutable source checkout; no existing receipt removed.'},'scope':'Actual darwin-arm64 Node26/ABI147 only; not complete release platform inventory.'}
for name in probes+['turbo-dom-parser.darwin-arm64.node','turbo-dom-css.darwin-arm64.node',promise_name,collection_name]:(art/name).chmod(0o555)
for name in ['turbo-dom-parser.darwin-arm64.node','native-css/turbo-dom-css.darwin-arm64.node','native-promise/'+promise_name,'native-collections/'+collection_name]:(repo/name).chmod(0o555)
run('css-abi',[node,'scripts/check-css-host.cjs','--native-only'])
assert all(sha(path)==value for path,value in linked_targets.items()),'another checkout addon was changed'
assert {str(x):tree(x) for x in [repo/'crates/turbo-dom-v8/crate',repo/'crates/turbo-dom-tiny-skia/crate']}==generated,'generated build input changed'
clean();build_claim={'sourceCommit':source,'trackedDiffSha256':empty,'commands':{'parser':shlex.join(parser_cmd),'css':shlex.join(css_cmd),'native':shlex.join(native_cmd),**extra_builds}};(out/'build-claim.json').write_text(json.dumps(build_claim,indent=2)+'\n')
addons={name:sha(repo/name) for name in ['turbo-dom-parser.darwin-arm64.node','native-css/turbo-dom-css.darwin-arm64.node','native-promise/'+promise_name,'native-collections/'+collection_name]};binaries={name:sha(art/name) for name in probes+['turbo-dom-parser.darwin-arm64.node','turbo-dom-css.darwin-arm64.node',promise_name,collection_name]}
identity.update(generatedInputsAfter=generated,artifacts=binaries,installedAddons=addons,rootLinkedAddonsUnchanged=linked_targets,buildCommands=build_claim['commands'],buildFinishedAt=now());(out/'build-provenance.json').write_text(json.dumps(identity,indent=2)+'\n')
# Lockfile plus all external resolved Cargo source trees and main Node adapter deps.
meta=json.loads((out/'cargo-metadata.json').read_text());paths=sorted({str(pathlib.Path(x['manifest_path']).parent) for x in meta['packages'] if not x['manifest_path'].startswith(str(repo)+'/')});closure={'externalCargoInputs':{x:tree(x) for x in paths},'npmAdapterInputs':{name:tree(repo/'node_modules'/name) for name in ['@napi-rs/cli','saxes','xmlchars']},'nodeHeaderInput':tree(headers),'nodeGypInput':tree(node_gyp.parent.parent),'method':'Sorted logical [relative path, SHA256] pairs, following source symlinks; .git/target/node_modules excluded and cycles recorded.'};(out/'input-closure.json').write_text(json.dumps(closure,indent=2)+'\n')
print(json.dumps({'stage':'BUILD_READY','source':source,'binaries':binaries}),flush=True)
# Default behavior is measured without parser/backend/Observable opt-in overrides.
run('default-capabilities',[node,'harness/dom-wpt/full-run-capabilities.mjs'],out/'default-capabilities.json')
# A fresh plan is source-bound. Never rewrite preflight outcomes to retain a list.
run('preflight',[node,'harness/dom-wpt/battery-plan.mjs','--wpt',a.wpt,'--preflight','--full'],out/'preflight.json')
plan=json.loads((out/'preflight.json').read_text());assert plan['implementation']==source and plan['trackedDiffSha256']==empty and plan['preflight'] is True
ready=[row for row in plan['commonVariants'] if all(value=='ready' for value in row['preflight'].values())]
actual=sorted((row['source'],row['url'])for row in ready);expected=sorted((row['source'],row['url'])for row in frozen['variants']);assert actual==expected and len(actual)==401,'fresh preflight differs from frozen401; no filtering/bypass'
wpt_resources={}
for row in plan['preflightResults']:
 for path,digest in row.get('resources',{}).items():
  assert path not in wpt_resources or wpt_resources[path]==digest
  wpt_resources[path]=digest
assert all(sha(pathlib.Path(a.wpt)/path)==digest for path,digest in wpt_resources.items())
identity['frozenPreflightResourceHashes']=wpt_resources
(out/'build-provenance.json').write_text(json.dumps(identity,indent=2)+'\n')
base=[node,'harness/dom-wpt/battery-run.mjs','--execute','--wpt',a.wpt,'--common-selection',str(out/'preflight.json'),'--frozen-selection',str(out/'frozen-selection.json'),'--build-provenance',str(out/'build-claim.json')]
probe_args=['--probe',str(art/'parity_probe'),'--document-probe',str(art/'wpt_document_probe'),'--async-probe',str(art/'wpt_async_probe'),'--classic-probe',str(art/'wpt_classic_probe')]
cases=[('chrome','chrome',None),('npm-chrome-158','npm','chrome-158'),('browserEnv-chrome-158','browserEnv','chrome-158'),('npm-spec','npm','spec'),('browserEnv-spec','browserEnv','spec')]
summary={'kind':identity['kind'],'sourceCommit':source,'runs':{},'limits':identity['limits'],'selection':json.loads((out/'frozen-selection.json').read_text())['selectionSha256']}
for label,engine,mode in cases:
 clean();assert {x:sha(art/x) for x in payload_receipts}==payload_receipts;assert all(sha(pathlib.Path(a.wpt)/path)==digest for path,digest in wpt_resources.items());assert {x:sha(repo/x) for x in addons}==addons;assert {x:sha(art/x) for x in binaries}==binaries;assert sha(a.chrome)==identity['chromeSha256']
 args=base+['--engine',engine,'--journal',str(out/(label+'-journal.jsonl'))]
 if engine=='chrome':args+=['--chrome',a.chrome,'--playwright',a.playwright]
 else:args+=['--dom-conformance',mode]
 if engine=='browserEnv':args+=probe_args
 code=run(label,args,out/(label+'-report.json'),allowed=(0,2),journal=out/(label+'-journal.jsonl'));data=json.loads((out/(label+'-report.json')).read_text());journal_data=[json.loads(line)for line in (out/(label+'-journal.jsonl')).read_text().splitlines() if line.strip()];assert journal_data[-1]['kind']=='complete' and [row['report'] for row in journal_data if row['kind']=='variant']==data['reports'];assert len(data['reports'])==401 and not data['sourceState']['dirty'] and data['implementation']==source
 outcomes=dict(collections.Counter(x['outcome'] for x in data['reports']));raw=dict(collections.Counter(str(t['status']) for x in data['reports'] for t in x['results']));complete=dict(collections.Counter(str(t['status']) for x in data['reports'] if x['outcome']=='complete' for t in x['results']));summary['runs'][label]={'engine':engine,'domConformance':mode,'returnCode':code,'outcomes':outcomes,'rawNamedSubtestsByStatus':raw,'completeNamedSubtestsByStatus':complete,'totals':data['totals'],'reportSha256':sha(out/(label+'-report.json')),'journalSha256':sha(out/(label+'-journal.jsonl'))};(out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps({'stage':'TALLY','run':label,**summary['runs'][label]}),flush=True)
 if mode=='spec':run(label+'-strict-score',[node,'harness/dom-wpt/battery-spec-report.mjs',str(out/(label+'-report.json'))],out/(label+'-strict-score.json'))
 elif mode=='chrome-158':run(label+'-comparison',[node,'harness/dom-wpt/battery-compare.mjs',str(out/(label+'-report.json')),str(out/'chrome-report.json')],out/(label+'-vs-chrome.json'))
 clean()
assert {x:sha(repo/x) for x in addons}==addons and {x:sha(art/x) for x in binaries}==binaries
identity.update(finishedAt=now(),finalSourceStatus='clean',finalArtifacts={x:sha(art/x) for x in binaries},finalInstalledAddons={x:sha(repo/x) for x in addons});(out/'after-identity.json').write_text(json.dumps(identity,indent=2)+'\n');assert all(sha(pathlib.Path(a.wpt)/path)==digest for path,digest in wpt_resources.items());assert {x:sha(art/x) for x in payload_receipts}==payload_receipts;summary['finishedAt']=now();(out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps({'stage':'ALL_FIVE_RECORDED','summary':summary}),flush=True)
