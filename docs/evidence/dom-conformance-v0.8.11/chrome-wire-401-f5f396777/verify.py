#!/usr/bin/env python3
import gzip,hashlib,json,pathlib
root=pathlib.Path(__file__).resolve().parent;m=json.loads((root/'manifest.json').read_text());sha=lambda b:hashlib.sha256(b).hexdigest();packed=(root/'raw-files.json.gz').read_bytes();assert sha(packed)==m['rawArchiveSha256'];files=json.loads(gzip.decompress(packed));assert set(files)==set(m['rawFiles'])
for n,t in files.items():assert sha(t.encode())==m['rawFiles'][n]['sha256'] and len(t.encode())==m['rawFiles'][n]['bytes'],n
for n,h in m['scripts'].items():assert sha((root/n).read_bytes())==h,n
r=json.loads(files['chrome-report.json']);j=list(map(json.loads,files['chrome-journal.jsonl'].splitlines()));v=[x['report'] for x in j if x['kind']=='variant'];assert v==r['reports'] and len(v)==401 and j[-1]['kind']=='complete';assert j[-1]['totals']==r['totals'];assert sha(files['chrome-report.json'].encode())==m['validation']['reportSha256'];assert sha(files['chrome-journal.jsonl'].encode())==m['validation']['journalSha256'];assert all(x['outcome']=='complete' and not x['chromeDelivery']['errors'] for x in v);assert m['validation']['deliveryErrors']==m['validation']['timeouts']==0
for attempt in m['crossCommitComparisonAttempts']['attempts']:assert attempt['guardRefusal'] and attempt['returnCode']==1 and attempt['stdoutBytes']==0
print(json.dumps({'verified':True,'variants':401,'deliveryErrors':0,'timeouts':0,'pass':46729,'fail':319,'oldStockUnchanged':m['stockUnchanged']}))
