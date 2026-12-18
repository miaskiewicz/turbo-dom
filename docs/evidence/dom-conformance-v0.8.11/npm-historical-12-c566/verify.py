#!/usr/bin/env python3
"""Verify retained observations without running saved programs."""
import argparse,gzip,hashlib,json
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--source',type=Path);a=p.parse_args();base=Path(__file__).resolve().parent;m=json.loads((base/'manifest.json').read_text());sha=lambda x:hashlib.sha256(x).hexdigest()
def unpack(name,meta):
 data=(base/name).read_bytes();raw=gzip.decompress(data);assert len(data)==meta['bytes'] and sha(data)==meta['sha256'];assert len(raw)==meta['rawBytes'] and sha(raw)==meta['rawSha256'];return json.loads(raw)
packet=unpack('packet.json.gz',m['packet']);files=packet['files'];assert set(files)==set(m['packet']['files'])
for name,text in files.items():assert len(text.encode())==m['packet']['files'][name]['bytes'] and sha(text.encode())==m['packet']['files'][name]['sha256'],name
sources=unpack('source-files.json.gz',m['sourceSnapshot'])
for name,text in sources.items():
 assert sha(text.encode())==m['sourceSnapshot']['files'][name],name
 if a.source:assert sha((a.source/name).read_bytes())==sha(text.encode()),name
load=lambda name:json.loads(files[name]);before=load('before-identity.json');assert before==load('after-identity.json') and before['status']=='' and before['commit']==m['sourceCommit'] and before['tree']==m['sourceTree'];assert len(before['sourceFiles'])==2765
if a.source:
 for name,want in before['sourceFiles'].items():assert sha((a.source/name).read_bytes())==want,name
 assert sha((a.source/'docs/evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/raw-files.json.gz').read_bytes())==m['historicalArchiveSha256']
assert sha(files['driver-reviewed.mjs'].encode())==m['driverSha256'];assert sha(files['preload-original.mjs'].encode())==m['historicalPreloadSha256']
bundle=load('historical-slots.json');assert len(bundle['slots'])==12 and bundle['preloadSource']==files['preload-original.mjs']
result=load('results.json');assert result['summary']=={'caught':10,'escaped':0,'unexecuted':2} and result['timeout']==8000 and result['workerRuns']==36
modes=lambda run,mode:run['execution']['traceTruncated'] is False and bool([x for x in run['execution']['trace'] if x.get('stage')=='dom-conformance']) and all(x['engine']=='npm' and x['mode']==mode and x['control']=='pi-replacement-character' and x['accepted']==(mode=='spec') for x in run['execution']['trace'] if x.get('stage')=='dom-conformance')
observed=[];expected_calls={'events-passive-npm.mjs':59,'nodes-npm-authored-worker.mjs':1,'npm-window-event-worker.mjs':1,'npm-xml-worker.mjs':0,'take-records-npm-worker.mjs':47,'worker.mjs':4}
for record,slot in zip(result['records'],bundle['slots']):
 assert record['historicalId']==slot['id'] and record['source']==slot['source'] and record['mode']==slot['mode'];raws={}
 for key in ['plain','baseline','mutant']:
  name=record['raw'][key];assert sha(files[name].encode())==record['raw'][key+'Sha256'];raw=load(name);raws[key]=raw;assert raw['modeValid'] is True and modes(raw['run'],record['mode']);assert raw['run']['status']==0 and not raw['run'].get('error');assert raw['parseError'] is None and raw['prepareError'] is None and json.loads(raw['run']['stdout'])==raw['report']
  assert raw['run']['execution']['timeoutMs']==8000 and raw['report']['resources']==slot['resources'] and raw['nativeWitnesses']==[]
  if key!='mutant':assert raw['report']['complete']['status']==0 and all(x['status']==0 for x in raw['report']['results']) and raw['sameInventory'] and raw['prepared']['outcome']=='complete'
  else:
   assert raw['applied'] and raw['calls']==expected_calls[record['route']] and raw['report']['outcome']=='harness-error' and raw['prepared']['outcome']=='harness-error';calls=sum(x.get('kind')=='fault-call' for x in raw['witness']);assert calls==raw['calls'];assert record['result']==('caught' if calls else 'unexecuted')
  if raw['operation'] is not None:
   config=load(str(Path(name).parent/'config.json'));want={**slot['historicalConfig'],'operation':raw['operation'],'dir':config['dir'],'log':config['log']};assert config==want
 assert record['plainBaselineSuccess'] and record['instrumentedBaselineSuccess'];observed.append(record['result'])
assert observed.count('caught')==10 and observed.count('unexecuted')==2
supp=load('supplemental-xml-late-controls/controls.json');assert len(supp)==8;identity=load('supplemental-xml-late-identity.json');assert identity['status']==0 and identity['before']==identity['after'] and identity['before']['commit']==m['sourceCommit'] and identity['before']['status']==''
def valid_guard(proof):
 return proof.get('model')=='measured-canonical-assertion-throws-v3' and proof.get('captureSha256')=='844ff866d4bc805e528fa03c2d8733e1074c73781459a32add30e2a729cd89d6' and all(proof.get(k)is True for k in ['engineRoots','assertionRoot','registrationRoot']) and len(proof.get('observations',[]))==13 and all(all(x.get(k)is True for k in ['callable','identityMatches','threw','assertionPrototypeMatches']) for x in proof['observations'])
counts={'baseline':0,'assertion':0,'registration':0,'dom':0}
for row in supp:
 run=row['run'];assert run['status']==0 and modes(run,row['mode']);report=json.loads(run['stdout']);preload=row['preload'];assert run['execution']['timeoutMs']==12000
 if preload is None:counts['baseline']+=1;assert valid_guard(report['assertionHost']);assert report['complete']['status']==0 and report['results'][0]['status']==0
 elif 'xmlSemanticHits' in preload:counts['dom']+=1;assert valid_guard(report['assertionHost']);assert run['stderr']=='xmlSemanticHits=1' and report['results'][0]['status']==1 and report['complete']['status']==0
 else:
  witness=json.loads(run['stderr'].split('=',1)[1]);assert not valid_guard(report['assertionHost']);assert report['outcome']=='harness-error' and report['complete'] is None and witness['applied']==1
  if witness['name']=='assert_equals':counts['assertion']+=1;assert witness['calls']==2 and report['results'][0]['status']==0 and report['originalComplete']['status']==0
  else:counts['registration']+=1;assert witness['name']=='test' and witness['calls']==1 and report['results']==[]
assert counts=={k:2 for k in counts};assert 'tests 3' in files['supplemental-xml-late-controls.log'] and 'fail 0' in files['supplemental-xml-late-controls.log']
assert load('classifier-checks.json')['passed']==9 and load('prepare-admission-controls.json')['passed']==4
print(json.dumps({'source':m['sourceCommit'],'primaryWorkerRuns':36,'historical':result['summary'],'supplementalXmlWorkerRuns':8,'sources':2765,'packetFiles':len(files),'scope':'six exact npm fixtures, not all401 certification'}))
