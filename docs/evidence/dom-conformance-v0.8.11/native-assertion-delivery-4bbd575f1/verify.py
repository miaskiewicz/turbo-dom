#!/usr/bin/env python3
"""Verify a portable bounded native guard packet. Does not execute its scripts."""
import argparse,gzip,hashlib,json
from pathlib import Path,PurePosixPath
parser=argparse.ArgumentParser();parser.add_argument('archive',type=Path);args=parser.parse_args()
blob=args.archive.read_bytes();data=json.loads(gzip.decompress(blob));assert data['schema']==1
files={}
for row in data['files']:
 name=row['path'];parts=PurePosixPath(name).parts;assert not name.startswith('/') and '..' not in parts and name not in files
 body=row['text'].encode();assert len(body)==row['bytes'] and hashlib.sha256(body).hexdigest()==row['sha256'];files[name]=body
load=lambda name:json.loads(files[name]);prefix=data['recordedRoot']+'/'
def mapped(path):
 assert path.startswith(prefix),path
 name=path[len(prefix):];assert name in files,name
 return name
def recorded(path):return files[mapped(path)]
summary=load('summary.json');assert summary==data['summary']
assert hashlib.sha256(files['source/assertion-delivery-proof.mjs']).hexdigest()==summary['moduleSha256']
build=load('build.json');assert build['sourceCommit']==summary['guardSourceCommit'] and build['returnCode']==0;assert build['before']==build['after'] and not build['before']['status']
assert build['before']['files']['harness/dom-wpt/assertion-delivery-proof.mjs']==summary['moduleSha256']
assert len(build['artifacts'])==4 and all(len(row['sha256'])==64 for row in build['artifacts'].values())
guards=load('guards.json');assert guards['originalWptResourcesVerified']==455 and len(guards['originalWptResourceHashes'])==455;assert len(guards['frozenBc12NativeArtifactHashes'])==4
assert guards['followupChangedOnly']==['harness/dom-wpt/strict-expected-failures.test.mjs','harness/dom-wpt/test-support/native-assertion-unit-fixture.mjs']
frozen=load('frozen-selection.json');assert frozen['count']==401;selection={(x['source'],x['url'])for x in frozen['variants']}
packet=load('runs/packet-all.json');assert packet['sourceCommit']==summary['guardSourceCommit'];assert len(packet['baselines'])==20 and len(packet['records'])==20
expected=summary['assertionObservations'];assert len(expected)==13 and len(summary['registrationIdentities'])==8
def valid(proof):
 if not isinstance(proof,dict):return False
 if proof.get('captureSha256')!=summary['captureSha256'] or proof.get('harnessSha256')!=summary['harnessSha256'] or proof.get('deliveredHarnessSha256')!=summary['deliveredHarnessSha256']:return False
 if any(proof.get(key)is not True for key in ['engineRoots','assertionRoot','registrationRoot']):return False
 rows=proof.get('observations',[])
 return len(rows)==13 and all(row.get('name')==want['name'] and row.get('message')==want['message'] and all(row.get(key)is True for key in ['callable','identityMatches','threw','assertionPrototypeMatches']) for row,want in zip(rows,expected))
def read_run(row):
 ref=row['execution'];body=recorded(ref['rawPath']);assert hashlib.sha256(body).hexdigest()==ref['rawSha256'];raw=json.loads(body)
 assert raw['run']['status']==0 and raw['modeValid'] and raw['sameInventory'];execution=raw['run']['execution'];assert not execution.get('traceTruncated')
 assert not any(x.get('stage')=='invalid-trace' for x in execution['trace'])
 receipts=[x for x in execution['trace'] if x.get('stage')=='dom-conformance'];assert receipts
 assert all(x.get('engine')=='browserEnv' and x.get('mode')==row['mode'] and x.get('control')=='pi-replacement-character' and x.get('accepted')==(row['mode']=='spec') for x in receipts)
 for witness in raw['witness']:
  if witness.get('kind')=='native-payload':assert hashlib.sha256(recorded(witness['mutantPath'])).hexdigest()==witness['mutantSha256']
 return raw
for row in packet['baselines']:
 assert row['baselineSuccess'] and (row['source'],row['variant']) in selection
 raw=read_run(row);assert raw['prepared']['outcome']=='complete' and raw['report']['complete']['status']==0 and valid(raw['report']['assertionHost'])
for row in packet['records']:
 assert row['baselineSuccess'] and row['mutantExecuted'] and row['result']=='caught' and (row['source'],row['variant']) in selection
 raw=read_run(row);assert raw['calls']>0 and raw['applied'];assert raw['prepared']['outcome']=='harness-error' and raw['report']['outcome']=='harness-error';assert raw['report']['complete']is None and raw['report']['originalComplete']['status']==0;assert not valid(raw['report']['assertionHost'])
 baseline=json.loads(recorded(row['execution']['baselineRaw']));assert [x['name']for x in raw['report']['results']]==[x['name']for x in baseline['report']['results']]
assert len({x['route']for x in packet['records']})==10 and {x['mode']for x in packet['records']}=={'chrome-158','spec'}
recovered=load('recovered-originals.json');assert len(recovered)==40
for row in recovered:assert hashlib.sha256(recorded(row['path'])).hexdigest()==row['sha256']
audit=load('coverage/exact-coverage.json');totals=audit['totals'];assert totals['coveredLineCount']==totals['totalLineCount']>0 and totals['coveredFunctionCount']==totals['totalFunctionCount']>0;assert totals['coveredBranchCount']*1000>=totals['totalBranchCount']*973
assert sum(x['coveredBranches']for x in audit['sourceFiles'])==totals['coveredBranchCount'];assert sum(x['totalBranches']for x in audit['sourceFiles'])==totals['totalBranchCount'];assert load('coverage/merged-runtime-v8cov.json')['result']
assert 'tests 21' in files['native-controls.log'].decode() and 'pass 21' in files['native-controls.log'].decode() and 'skipped 0' in files['native-controls.log'].decode()
assert 'tests 891' in files['harness-controls-final.log'].decode() and 'fail 0' in files['harness-controls-final.log'].decode()
print(json.dumps({'archiveSha256':hashlib.sha256(blob).hexdigest(),'files':len(files),'source':summary['guardSourceCommit'],'healthyOriginalWpt':20,'caughtOriginalWptFaults':20,'escaped':0,'unexecuted':0,'controlTests':{'native':20,'schemaUnit':1},'branchCovered':totals['coveredBranchCount'],'branchTotal':totals['totalBranchCount'],'scope':'sampled final-state proof; no full battery certification'},indent=2))
