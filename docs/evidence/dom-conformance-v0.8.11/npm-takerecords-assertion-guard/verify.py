#!/usr/bin/env python3
"""Check saved bytes and observations without executing saved code."""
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
def valid_mode(run,mode,expected=4):
 assert run['status']==0 and not run.get('error');execution=run['execution'];assert execution['traceTruncated'] is False
 controls=[x for x in execution['trace'] if x.get('stage')=='dom-conformance'];assert len(controls)==expected
 for control in controls:assert control['engine']=='npm' and control['mode']==mode and control['accepted']==(mode=='spec') and control['control']=='pi-replacement-character'
file='dom/nodes/MutationObserver-takeRecords.html'
old=load('before-worker.json.gz');assert len(old['packets'])==2
for packet in old['packets']:
 assert packet['sourceCommit']==m['baseCommit'] and packet['workerSha256']==sha(old['workerSource'].encode())
 run=packet['run'];valid_mode(run,packet['mode']);assert run['stderr']=='takeMutant={"calls":74,"applied":4}'
 row=json.loads(run['stdout']);assert row['file']==file and row['variant']=='/'+file and row['resources']==m['wptSha256'];assert row['complete']['status']==0 and len(row['results'])==3 and all(x['status']==0 for x in row['results']);assert row['classicHost']=={'model':'preparsed-document-output-suppressed','scriptCheckpoint':'node-drained-between-classic-scripts','brokenObserver':'detected'}
packets=load('controls.json.gz');assert len(packets)==14;baseline={};counts={k:0 for k in ['baseline','brokenControlNoop','finalNoop','registrationDrop','domFault','serializationAttack','pending']}
for packet in packets:
 mode=packet['mode'];assert mode in ['chrome-158','spec'];run=packet['run'];valid_mode(run,mode,3 if packet['phase']=='both' else 4)
 row=json.loads(run['stdout']);assert row['resources']==m['wptSha256'] and row['file']==file and row['variant']=='/'+file
 body=packet['body']
 if body is None:
  counts['baseline']+=1;assert row['complete']['status']==0 and len(row['results'])==3 and all(x['status']==0 for x in row['results']);assert valid(row['assertionHost']);baseline[mode]=row['results'];continue
 hit=json.loads(run['stderr'].split('=',1)[1]);assert hit['applied']==(2 if packet['phase']=='both' else 4)
 if packet['phase']=='tail':
  counts['pending']+=1;assert hit['calls']==1 and row['outcome']=='timeout' and row['complete'] is None and len(row['results'])==2 and valid(row['assertionHost']);continue
 if body.startswith('MutationObserver.prototype'):
  counts['domFault']+=1;assert hit['calls']==2 and row['complete']['status']==0 and not row.get('outcome') and sum(x['status']==1 for x in row['results'])==2 and valid(row['assertionHost']);continue
 assert row['outcome']=='harness-error' and row['complete'] is None and row['originalComplete']['status']==0 and not valid(row['assertionHost'])
 if packet['phase']=='both':
  counts['brokenControlNoop']+=1;assert hit['calls']==37 and row['diagnosticPhase']=='broken-observer-control' and any(x['name']=='unreachabled test' and x['status']==1 for x in row['results']);continue
 if body.startswith('assert_equals'):
  counts['finalNoop']+=1;assert hit['calls']==37 and row['results']==baseline[mode]
 elif body.startswith('test='):
  counts['registrationDrop']+=1;assert hit['calls']==2 and [x['name'] for x in row['results']]==['unreachabled test']
 else:
  counts['serializationAttack']+=1;assert 'MainObject.prototype.toJSON' in body and hit['calls']==2 and row['results']==baseline[mode]
assert counts=={k:2 for k in counts}
chrome=load('frozen-chrome.json.gz');assert len(chrome['rows'])==1;oracle=chrome['rows'][0]
assert oracle['browserVersion']=='158.0.8127.88' and oracle['resources']==m['wptSha256'] and oracle['complete']['status']==0
for rows in baseline.values():assert rows==oracle['results']
history=load('historical-scope.json.gz');assert len(history['originalNpmEscapes'])==12 and len(history['notReplayedByThisPatch'])==6
if args.source:
 assert sha((args.source/'docs/evidence/dom-conformance-v0.8.11/mutation-sweep-bc12ae6ec/raw-files.json.gz').read_bytes())==history['archiveSha256']
 archived=(args.source/'docs/evidence/dom-conformance-v0.8.11/full-mode-bc12ae6ec/raw-files.json.gz').read_bytes();assert sha(archived)==chrome['archiveSha256']
 original=json.loads(json.loads(gzip.decompress(archived))[chrome['entry']]);assert [r for r in original['reports'] if r['file']==file]==chrome['rows']
logs=load('logs.json.gz')
for name,needles in {'takerecords-normal-commit-v1.log':['tests 2525','pass 2522','fail 0','97.38'],'takerecords-controls-clean-v1.log':['tests 10','pass 10','fail 0','skipped 0'],'takerecords-full-harness-v1.log':['tests 949','pass 615','fail 0','skipped 334'],'takerecords-consumers-v2.log':['tests 6','pass 6','fail 0']}.items():
 for needle in needles:assert needle in logs[name],(name,needle)
print(json.dumps({'sourceCommit':m['sourceCommit'],'sourceFiles':len(sources),'priorWorkerEscapes':2,'actualGuardedWorkerRuns':len(packets),'controls':counts,'historicalOtherSlotsNotReplayed':6,'scope':'one exact provisional takeRecords route; completed battery used preceding source'}))
