#!/usr/bin/env python3
import argparse,gzip,json,hashlib,collections
from pathlib import Path,PurePosixPath
p=argparse.ArgumentParser();p.add_argument('archive',type=Path);a=p.parse_args();blob=a.archive.read_bytes();x=json.loads(gzip.decompress(blob));assert x['schema']==1;files={}
for row in x['files']:
 name=row['path'];assert not name.startswith('/') and '..'not in PurePosixPath(name).parts and name not in files
 body=row['text'].encode();assert len(body)==row['bytes'] and hashlib.sha256(body).hexdigest()==row['sha256'];files[name]=body
load=lambda name:json.loads(files[name]);summary=load('all-five-validated-summary.json');assert summary==x['summary'];source=summary['sourceCommit'];assert source=='1b6451543dafead82ffbbcb1d39d1389dd9cd02b'
for label,expected in summary['runs'].items():
 report=load(label+'-report.json');journal=[json.loads(line)for line in files[label+'-journal.jsonl'].decode().splitlines()if line.strip()]
 assert journal[-1]['kind']=='complete' and [r['report']for r in journal if r['kind']=='variant']==report['reports']
 assert len(report['reports'])==401 and report['implementation']==source and not report['sourceState']['dirty']
 assert dict(collections.Counter(r['outcome']for r in report['reports']))==expected['outcomes']
 assert dict(collections.Counter(str(t['status'])for r in report['reports']for t in r['results']))==expected['observedNamedStatuses']
 assert hashlib.sha256(files[label+'-report.json']).hexdigest()==expected['reportSha256']
 assert hashlib.sha256(files[label+'-journal.jsonl']).hexdigest()==expected['journalSha256']
 assert report['domConformance']==(None if label=='chrome' else 'spec' if label.endswith('-spec') else 'chrome-158')
build=load('build-provenance.json');after=load('validated-after-identity.json');assert len(build['artifacts'])==8 and after['artifacts']==build['artifacts'] and after['installedAddons']==build['installedAddons'];assert len(build['frozenPreflightResourceHashes'])==455
for name,digest in build['nativePayloadBuilds']['receipts'].items():assert hashlib.sha256(files['artifacts/'+name]).hexdigest()==digest
assert load('summary.json')['postProcessingOutcome']=='complete'
for label in ['npm-chrome-158','browserEnv-chrome-158']:
 pairs=load(label+'-raw-status-pairs.json');assert pairs==summary['runs'][label]['rawStatusPairs'];assert pairs['candidateReportSha256']==hashlib.sha256(files[label+'-report.json']).hexdigest();assert pairs['oracleReportSha256']==hashlib.sha256(files['chrome-report.json']).hexdigest()
 def rows(report):
  out={}
  for row in report['reports']:
   count=collections.Counter()
   for test in row['results']:
    name=test['name'];key=(row['variant'],name,count[name]);count[name]+=1;assert key not in out;out[key]=test['status']
  return out
 oracle=rows(load('chrome-report.json'));candidate=rows(load(label+'-report.json'));paired=oracle.keys()&candidate.keys()
 assert pairs['paired']==len(paired) and pairs['matched']==sum(oracle[k]==candidate[k]for k in paired) and pairs['differ']==sum(oracle[k]!=candidate[k]for k in paired)
 assert pairs['candidateOnly']==len(candidate.keys()-oracle.keys()) and pairs['oracleOnly']==len(oracle.keys()-candidate.keys())
 assert load(label+'-vs-chrome.json')['counts']==summary['runs'][label]['comparatorQualifiedCounts']
for label in ['npm-spec','browserEnv-spec']:
 score=load(label+'-strict-score.json');assert score['counts']==summary['runs'][label]['strict']['counts'] and score['observedCounts']==summary['runs'][label]['strict']['observedCounts']
 assert score['expectations']['counts']==summary['runs'][label]['strict']['expectationCounts']
print(json.dumps({'archiveSha256':hashlib.sha256(blob).hexdigest(),'files':len(files),'source':source,'rawRuns':5,'variantsEach':401,'summary':{k:{'outcomes':v['outcomes'],'observedNamedStatuses':v['observedNamedStatuses']}for k,v in summary['runs'].items()},'scope':'raw WPT results and scoped qualified/strict analysis; provisional hosts remain provisional'},indent=2))
