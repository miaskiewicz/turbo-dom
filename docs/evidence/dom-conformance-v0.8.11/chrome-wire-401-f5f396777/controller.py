#!/usr/bin/env python3
import argparse,collections,datetime,hashlib,json,os,pathlib,shutil,subprocess,time
p=argparse.ArgumentParser()
for key in ['repo','out','wpt','chrome','playwright','source']:p.add_argument('--'+key,required=True)
a=p.parse_args();repo=pathlib.Path(a.repo).resolve();out=pathlib.Path(a.out).resolve();out.mkdir(parents=True,exist_ok=False);(out/'logs').mkdir();node=shutil.which('node');sha=lambda path:hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()
def git(*args):return subprocess.check_output(['git','-C',str(repo),*args],text=True).strip()
def now():return datetime.datetime.now(datetime.timezone.utc).isoformat()
source=git('rev-parse',a.source)
def clean():assert git('rev-parse','HEAD')==source and not git('status','--porcelain','--untracked-files=all'),'source changed/dirty'
clean();shutil.copyfile(repo/'docs/evidence/dom-conformance-v0.8.11/rerun-wpt-6a146a0049/frozen-selection.json',out/'frozen-selection.json');commands={}
def progress():
 path=out/'chrome-journal.jsonl'
 if not path.exists():return None
 try:
  rows=[r['report'] for r in map(json.loads,path.read_text().splitlines()) if r['kind']=='variant'];return {'recorded':len(rows),'outcomes':dict(collections.Counter(r['outcome'] for r in rows)),'last':rows[-1]['variant'] if rows else None}
 except Exception:return {'status':'journal append in progress'}
def run(label,args,output,allowed=(0,)):
 stderr=out/'logs'/(label+'.stderr');commands[label]={'args':args,'cwd':str(repo),'startedAt':now(),'stdout':str(output),'stderr':str(stderr)};print(json.dumps({'stage':'START','label':label,'at':now()}),flush=True);start=time.monotonic()
 with pathlib.Path(output).open('wb') as stdout,stderr.open('wb') as err:
  child=subprocess.Popen(args,cwd=repo,stdout=stdout,stderr=err)
  while True:
   try:code=child.wait(timeout=30);break
   except subprocess.TimeoutExpired:print(json.dumps({'stage':'PROGRESS','label':label,'seconds':round(time.monotonic()-start),'journal':progress()}),flush=True)
 commands[label].update(returnCode=code,finishedAt=now(),elapsedSeconds=time.monotonic()-start,stdoutSha256=sha(output),stderrSha256=sha(stderr));(out/'commands.json').write_text(json.dumps(commands,indent=2)+'\n');print(json.dumps({'stage':'END','label':label,'code':code,'seconds':round(time.monotonic()-start),'journal':progress()}),flush=True);assert code in allowed,(label,code);clean()

def tree(path):
 path=pathlib.Path(path).resolve();pairs=[]
 for folder,dirs,files in os.walk(path):
  dirs[:]=sorted(x for x in dirs if x not in {'.git','node_modules','target'})
  for name in sorted(files):
   file=pathlib.Path(folder)/name
   if file.is_file():pairs.append([str(file.relative_to(path)),sha(file)])
 return {'files':len(pairs),'sha256':hashlib.sha256(json.dumps(pairs,separators=(',',':')).encode()).hexdigest()}
inputs={'chromeExecutable':str(pathlib.Path(a.chrome).resolve()),'chromeSha256':sha(a.chrome),'nodeVersion':subprocess.check_output([node,'--version'],text=True).strip(),'nodeExecutableSha256':sha(pathlib.Path(node).resolve()),'playwright':tree(a.playwright),'importOnlyProductAddons':{str(x.relative_to(repo)):sha(x) for folder in [repo,repo/'native-css'] for x in folder.glob('*.node')},'sourceFilesSha256':{name:sha(repo/name) for name in git('ls-files','harness/dom-wpt').splitlines() if name.endswith(('.mjs','.cjs','.json'))},'controllerSha256':sha(__file__)}
assert inputs['chromeSha256']=='61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97'
identity={'kind':'Fresh pinned Chrome 158 full frozen401 raw-wire oracle','sourceCommit':source,'sourceTree':git('rev-parse','HEAD^{tree}'),'status':'clean','startedAt':now(),'inputs':inputs,'limits':'Chrome is the pinned externally built vendor executable; no local Chrome build or independent reproducible-build attestation is claimed. Product addons are recorded because imported planning modules load runtime code; they do not execute the Chrome WPT fixtures and were not rebuilt for this Chrome-only run.'};(out/'before-identity.json').write_text(json.dumps(identity,indent=2)+'\n')
run('chrome-version',[a.chrome,'--version'],out/'chrome-version.txt');run('preflight',[node,'harness/dom-wpt/battery-plan.mjs','--wpt',a.wpt,'--full','--preflight'],out/'preflight.json')
frozen=json.loads((out/'frozen-selection.json').read_text());plan=json.loads((out/'preflight.json').read_text());selected=[r for r in plan['commonVariants'] if all(v=='ready' for v in r['preflight'].values())];assert len(selected)==401 and sorted((r['source'],r['url'])for r in selected)==sorted((r['source'],r['url'])for r in frozen['variants']);(out/'preflight-validation.json').write_text(json.dumps({'sourceCommit':source,'count':401,'selectionSha256':frozen['selectionSha256'],'frozenSelectionSha256':sha(out/'frozen-selection.json'),'preflightSha256':sha(out/'preflight.json'),'note':'Only route/resource planning; no fixture execution or delivery certification.'},indent=2)+'\n')
run('chrome',[node,'harness/dom-wpt/battery-run.mjs','--execute','--wpt',a.wpt,'--common-selection',str(out/'preflight.json'),'--frozen-selection',str(out/'frozen-selection.json'),'--engine','chrome','--journal',str(out/'chrome-journal.jsonl'),'--chrome',a.chrome,'--playwright',a.playwright],out/'chrome-report.json',allowed=(0,2))
report=json.loads((out/'chrome-report.json').read_text());assert len(report['reports'])==401 and not report['sourceState']['dirty'] and report['implementation']==source
assert sha(a.chrome)==inputs['chromeSha256'] and sha(pathlib.Path(node).resolve())==inputs['nodeExecutableSha256'];assert tree(a.playwright)==inputs['playwright'];assert all(sha(repo/name)==value for name,value in inputs['sourceFilesSha256'].items());assert {str(x.relative_to(repo)):sha(x) for folder in [repo,repo/'native-css'] for x in folder.glob('*.node')}==inputs['importOnlyProductAddons'];clean()
identity.update(finishedAt=now(),finalStatus='clean',finalChromeSha256=sha(a.chrome));(out/'after-identity.json').write_text(json.dumps(identity,indent=2)+'\n')
rows=report['reports'];summary={'sourceCommit':source,'selection':report['selection'],'outcomes':dict(collections.Counter(r['outcome'] for r in rows)),'rawNamedSubtestsByStatus':dict(collections.Counter(str(t['status']) for r in rows for t in r['results'])),'reportSha256':sha(out/'chrome-report.json'),'journalSha256':sha(out/'chrome-journal.jsonl'),'deliveryErrors':sum(bool(r.get('chromeDelivery',{}).get('errors')) for r in rows),'guardRejections':sum(r.get('reason')=='missing or invalid Chrome delivery evidence' for r in rows),'timeouts':sum(r['outcome']=='timeout' for r in rows)};(out/'summary.json').write_text(json.dumps(summary,indent=2)+'\n');print(json.dumps({'stage':'RECORDED','summary':summary}),flush=True)
