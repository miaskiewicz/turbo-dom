#!/usr/bin/env python3
"""Check saved bytes and observations. Never execute saved code."""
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
packets=load('controls.json.gz');assert len(packets)==10;baseline={};counts={k:0 for k in ['baseline','assertionNoop','registrationDrop','domFault','pending']}
for packet in packets:
 mode=packet['mode'];run=packet['run'];assert mode in ['chrome-158','spec'] and not run.get('error');execution=run['execution'];assert execution['traceTruncated'] is False
 controls=[x for x in execution['trace'] if x.get('stage')=='dom-conformance'];assert len(controls)==1
 control=controls[0];assert control['engine']=='npm' and control['mode']==mode and control['accepted']==(mode=='spec') and control['control']=='pi-replacement-character'
 body=packet['body']
 if body and 't.done=' in body:
  counts['pending']+=1;assert run['status']==1 and not run['stdout'];assert 'passive synchronous tests did not complete' in run['stderr'];assert 'passiveMutant={"calls":1,"applied":1}' in run['stderr'];continue
 assert run['status']==0;row=json.loads(run['stdout']);assert row['resources']==m['wptSha256'] and row['file']=='dom/events/AddEventListenerOptions-passive.any.js' and row['variant']=='/dom/events/AddEventListenerOptions-passive.any.html'
 if body is None:
  counts['baseline']+=1;assert row['complete']['status']==0 and len(row['results'])==5 and all(x['status']==0 for x in row['results']);assert valid(row['assertionHost']);baseline[mode]=row['results'];continue
 hit=json.loads(run['stderr'].split('=',1)[1]);assert hit['applied']==1
 if body.startswith('Event.prototype'):
  counts['domFault']+=1;assert hit['calls']==3 and row['complete']['status']==0 and not row.get('outcome') and any(x['status']==1 for x in row['results']) and valid(row['assertionHost']);continue
 assert row['outcome']=='harness-error' and row['complete'] is None and row['originalComplete']['status']==0 and not valid(row['assertionHost'])
 if body.startswith('assert_equals'):
  counts['assertionNoop']+=1;assert hit['calls']==36 and row['results']==baseline[mode]
 else:
  counts['registrationDrop']+=1;assert body=='test=()=>__passiveHit();' and hit['calls']==4 and len(row['results'])==1
assert counts=={k:2 for k in counts}
old=load('historical-scope.json.gz');assert len(old['originalNpmEscapes'])==12 and len(old['notReplayedByThisPatch'])==8
if args.source:assert sha((args.source/'docs/evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/raw-files.json.gz').read_bytes())==old['archiveSha256']
logs=load('logs.json.gz')
for name,needles in {'passive-normal-commit-v1.log':['tests 2525','pass 2522','fail 0','97.38'],'passive-controls-clean-v1.log':['tests 6','pass 6','fail 0','skipped 0'],'passive-full-harness-v1.log':['tests 943','pass 608','fail 4','skipped 331'],'passive-baseline-strict-unit-v1.log':['fail 4']}.items():
 for needle in needles:assert needle in logs[name],(name,needle)
print(json.dumps({'sourceCommit':m['sourceCommit'],'sourceFiles':len(sources),'actualWorkerRuns':len(packets),'controls':counts,'historicalOtherSlotsNotReplayed':8,'scope':'one exact passive route; no all401 certification'}))
