#!/usr/bin/env python3
"""Check retained bytes and observations without executing saved code."""
import argparse,gzip,hashlib,json
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--source',type=Path);args=p.parse_args();base=Path(__file__).resolve().parent
sha=lambda x:hashlib.sha256(x).hexdigest();m=json.loads((base/'manifest.json').read_text())
def load(name):return json.loads(gzip.decompress((base/name).read_bytes()))
for name,want in m['files'].items():
 data=(base/name).read_bytes();raw=gzip.decompress(data)
 assert len(data)==want['bytes'] and sha(data)==want['sha256'],name
 assert len(raw)==want['rawBytes'] and sha(raw)==want['rawSha256'],name
sources=load('source-files.json.gz')
for name,want in m['sourceSha256'].items():
 assert sha(sources[name].encode())==want,name
 if args.source:assert sha((args.source/name).read_bytes())==want,name
for name,text in load('wpt-files.json.gz').items():assert sha(text.encode())==m['wptSha256'][name],name
capture=load('clean-capture.json.gz');assert capture['returnCode']==0 and capture['before']==capture['after']
assert capture['before']=={'commit':m['sourceCommit'],'tree':m['sourceTree'],'status':''}
def valid(proof):
 return proof.get('model')=='measured-canonical-assertion-throws-v3' and proof.get('captureSha256')==m['captureSha256'] and all(proof.get(k)is True for k in ['engineRoots','assertionRoot','registrationRoot']) and proof.get('observations')==m['expectedObservations']
def valid_mode(run,mode):
 assert run['status']==0 and not run.get('error');execution=run['execution'];assert execution['traceTruncated'] is False
 controls=[x for x in execution['trace'] if x.get('stage')=='dom-conformance'];assert len(controls)==2
 for control in controls:assert control['engine']=='npm' and control['mode']==mode and control['accepted']==(mode=='spec') and control['control']=='pi-replacement-character'
file='dom/events/Event-dispatch-bubble-canceled.html';prior=load('before-worker.json.gz');assert len(prior['packets'])==4 and sha(prior['workerSource'].encode())==prior['workerSha256']
for packet in prior['packets']:
 assert packet['sourceCommit']==m['priorWorkerCommit'];run=packet['run'];valid_mode(run,packet['mode']);row=json.loads(run['stdout']);assert row['file']==file and row['complete']['status']==0 and len(row['results'])==1 and row['results'][0]['status']==0
 assert run['stderr']==('canceledMutant={"calls":2,"applied":1}' if packet['mutant'] else '')
packets=load('controls.json.gz');assert len(packets)==12;baseline={};counts={k:0 for k in ['baseline','assertionNoop','registrationDrop','domFault','privateProofHooks','missingResources','refreshedHelper']}
for packet in packets:
 run=packet['run'];kind=packet['kind']
 if kind!='fixture':
  assert not [x for x in run['execution']['trace'] if x.get('stage')=='dom-conformance']
  if kind=='missingResources':
   counts[kind]+=1;assert run['status']==0;row=json.loads(run['stdout']);assert row['outcome']=='harness-error' and row['resourceMismatch'] is True and row['results']==[]
  else:
   assert kind=='refreshedHelper';counts[kind]+=1;assert run['status']==1 and not run['stdout'] and 'unreviewed fixture or harness' in run['stderr']
  continue
 mode=packet['mode'];assert mode in ['chrome-158','spec'];valid_mode(run,mode)
 row=json.loads(run['stdout']);assert row['resources']==m['wptSha256'] and row['file']==file and row['variant']=='/'+file
 body=packet['body']
 if body is None:
  counts['baseline']+=1;assert row['complete']['status']==0 and len(row['results'])==1 and row['results'][0]['status']==0 and valid(row['assertionHost']);baseline[mode]=row['results'];continue
 hit=json.loads(run['stderr'].split('=',1)[1]);assert hit['applied']==1
 if body.startswith('{const original=document.createEvent'):
  counts['domFault']+=1;assert hit['calls']==1 and row['complete']['status']==0 and not row.get('outcome') and len(row['results'])==1 and row['results'][0]['status']==1 and valid(row['assertionHost']);continue
 assert row['outcome']=='harness-error' and row['complete'] is None and not valid(row['assertionHost'])
 if body.startswith('assert_array_equals='):
  counts['assertionNoop']+=1;assert hit['calls']==2 and row['results']==baseline[mode] and row['originalComplete']['status']==0
 elif body.startswith('test='):
  counts['registrationDrop']+=1;assert hit['calls']==1 and row['results']==[] and row['originalComplete'] is None
 else:
  counts['privateProofHooks']+=1;assert "MainObject.prototype,'assertionHost'" in body and 'MainObject.prototype.toJSON' in body and hit['calls']==1 and row['results']==baseline[mode] and row['originalComplete']['status']==0
assert counts=={'baseline':2,'assertionNoop':2,'registrationDrop':2,'domFault':2,'privateProofHooks':2,'missingResources':1,'refreshedHelper':1}
cli=load('production-cli.json.gz');assert len(cli)==2
for packet in cli:
 assert packet['status']==0;report=json.loads(packet['stdout']);assert report['implementation']==m['sourceCommit'] and report['domConformance']==packet['mode'];assert len(report['reports'])==1
 row=report['reports'][0];assert row['file']==file and row['variant']=='/'+file and row['resources']==m['wptSha256'] and row['results']==baseline[packet['mode']] and row['outcome']=='complete' and valid(row['assertionHost']);valid_mode({'status':0,'execution':row['execution']},packet['mode'])
 assert report['totals']['windowHostPass']==1 and report['totals']['complete']==1 and report['totals']['harnessError']==0
chrome=load('frozen-chrome.json.gz');assert len(chrome['rows'])==1;oracle=chrome['rows'][0]
assert oracle['browserVersion']=='158.0.8127.88' and oracle['resources']==m['wptSha256'] and oracle['complete']['status']==0
for rows in baseline.values():assert rows==oracle['results']
history=load('historical-scope.json.gz');assert len(history['originalNpmEscapes'])==12 and len(history['notReplayedByThisPatch'])==4
if args.source:
 assert sha((args.source/'docs/evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/raw-files.json.gz').read_bytes())==history['archiveSha256']
 archived=(args.source/'docs/evidence/dom-conformance-v0.8.11/full-mode-5dc23323e/packet.json.gz').read_bytes();assert sha(archived)==chrome['archiveSha256'];entry=next(x for x in json.loads(gzip.decompress(archived))['files'] if x['path']==chrome['entry']);assert sha(entry['text'].encode())==chrome['entrySha256'];assert [r for r in json.loads(entry['text'])['reports'] if r['file']==file]==chrome['rows']
logs=load('logs.json.gz')
for name,needles in {'canceled-normal-commit-v1.log':['tests 2525','pass 2522','fail 0','97.38'],'canceled-controls-clean-v1.log':['tests 4','pass 4','fail 0','skipped 0'],'canceled-full-harness-v2.log':['tests 953','pass 616','fail 0','skipped 337'],'canceled-consumers-v1.log':['tests 4','pass 4','fail 0']}.items():
 for needle in needles:assert needle in logs[name],(name,needle)
print(json.dumps({'sourceCommit':m['sourceCommit'],'sourceFiles':len(sources),'priorWorkerRuns':4,'guardedWorkerRuns':len(packets),'productionCliRuns':2,'controls':counts,'historicalOtherSlotsNotReplayed':4,'scope':'one exact provisional canceled-event route; old full battery remains separate'}))
