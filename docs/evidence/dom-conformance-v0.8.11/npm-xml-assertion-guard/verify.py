#!/usr/bin/env python3
"""Check the bounded packet without executing its saved programs."""
import argparse,gzip,hashlib,json
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--source',type=Path);args=p.parse_args();base=Path(__file__).resolve().parent
sha=lambda x:hashlib.sha256(x).hexdigest();m=json.loads((base/'manifest.json').read_text())
def load(name):return json.loads(gzip.decompress((base/name).read_bytes()))
for name,want in m['files'].items():
 data=(base/name).read_bytes();raw=gzip.decompress(data)
 assert len(data)==want['bytes'] and sha(data)==want['sha256'],name
 assert len(raw)==want['unpackedBytes'] and sha(raw)==want['unpackedSha256'],name
sources=load('source-files.json.gz')
for name,want in m['sourceSha256'].items():
 assert sha(sources[name].encode())==want,name
 if args.source:assert sha((args.source/name).read_bytes())==want,name
wpt=load('wpt-files.json.gz')
for name,want in m['wptSha256'].items():assert sha(wpt[name].encode())==want,name
capture=load('clean-capture.json.gz');assert capture['before']==capture['after'];assert capture['returnCode']==0
assert capture['before']=={'commit':m['sourceCommit'],'tree':m['sourceTree'],'status':''}
def valid(proof):
 if not isinstance(proof,dict) or proof.get('model')!='measured-canonical-assertion-throws-v3' or proof.get('captureSha256')!=m['captureSha256']:return False
 if any(proof.get(key)is not True for key in ['engineRoots','assertionRoot','registrationRoot']):return False
 rows=proof.get('observations',[])
 return len(rows)==len(m['expectedObservations']) and all(row==want for row,want in zip(rows,m['expectedObservations']))
packets=load('controls.json.gz');assert len(packets)==8;baselines={};counts={'baseline':0,'assertionNoop':0,'registrationDrop':0,'domFault':0}
for packet in packets:
 mode=packet['mode'];run=packet['run'];assert mode in ['chrome-158','spec'];assert run['status']==0 and not run.get('error');execution=run['execution'];assert not execution['traceTruncated']
 controls=[row for row in execution['trace'] if row.get('stage')=='dom-conformance'];assert len(controls)==1
 control=controls[0];assert control['engine']=='npm' and control['mode']==mode and control['accepted']==(mode=='spec') and control['control']=='pi-replacement-character'
 row=json.loads(run['stdout']);assert row['resources']==m['wptSha256'];assert row['variant']=='/'+row['file'];assert row['file']=='dom/nodes/Element-childElement-null-xhtml.xhtml'
 if packet['preload'] is None:
  counts['baseline']+=1;assert row['complete']['status']==0 and not row.get('outcome');assert len(row['results'])==1 and row['results'][0]['status']==0;assert valid(row['assertionHost']);baselines[mode]=row['results'];continue
 if '__xmlSemanticHit' in packet['preload']:
  counts['domFault']+=1;assert run['stderr']=='xmlSemanticHits=1';assert row['complete']['status']==0 and not row.get('outcome');assert len(row['results'])==1 and row['results'][0]['status']==1;assert row['results'][0]['name']==baselines[mode][0]['name'];assert row['results'][0]['message'].startswith('assert_equals:');assert valid(row['assertionHost']);continue
 assert run['stderr'].startswith('xmlAssertionMutant=');witness=json.loads(run['stderr'].split('=',1)[1]);assert witness['applied']==1
 assert row['outcome']=='harness-error' and row['complete'] is None and not valid(row['assertionHost'])
 if witness['name']=='assert_equals':
  counts['assertionNoop']+=1;assert witness['calls']==2;assert row['results']==baselines[mode];assert row['originalComplete']['status']==0
 else:
  counts['registrationDrop']+=1;assert witness['name']=='test' and witness['calls']==1;assert row['results']==[];assert row['originalComplete']['status']==1
assert counts=={'baseline':2,'assertionNoop':2,'registrationDrop':2,'domFault':2}
old=load('historical-scope.json.gz');assert len(old['originalNpmEscapes'])==12 and len(old['notReplayedByThisPatch'])==10
if args.source:assert sha((args.source/'docs/evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/raw-files.json.gz').read_bytes())==old['archiveSha256']
logs=load('logs.json.gz')
for name,needles in {'npm-xml-assertion-normal-commit-v1.log':['tests 2514','pass 2511','fail 0','97.38'],'npm-xml-assertion-controls-v6.log':['tests 12','pass 12','fail 0','skipped 0']}.items():
 for needle in needles:assert needle in logs[name],(name,needle)
print(json.dumps({'sourceCommit':m['sourceCommit'],'sourceFiles':len(sources),'actualWorkerRuns':len(packets),'controls':counts,'historicalNpmSlotsNotReplayed':10,'scope':'one exact provisional XML route; no all401 certification'}))
