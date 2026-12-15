#!/usr/bin/env python3
import gzip,hashlib,json,pathlib,collections
root=pathlib.Path(__file__).resolve().parent
hashes=json.loads((root/'hashes.json').read_text())
def raw(name):
 data=(root/name).read_bytes()
 return gzip.decompress(data) if name.endswith('.gz') else data
def read(name):return json.loads(raw(name))
for name,entry in hashes.items():
 data=(root/name).read_bytes();payload=raw(name)
 assert hashlib.sha256(data).hexdigest()==entry['sha256'],name
 assert hashlib.sha256(payload).hexdigest()==entry['rawSha256'],name
 assert len(payload)==entry['rawBytes'],name
validation=read('run-validation.json');reports={}
for engine in ['npm','browserEnv','chrome']:
 report=read(engine+'-report.json.gz');reports[engine]=report
 lines=raw(engine+'-journal.jsonl.gz').decode().splitlines();journal=[json.loads(line) for line in lines]
 assert len(lines)==403 and journal[0]['kind']=='header' and journal[-1]['kind']=='complete'
 rows=journal[1:-1];assert len(rows)==len(report['reports'])==401
 assert all(r['kind']=='variant' and r['index']==i for i,r in enumerate(rows))
 assert [r['report'] for r in rows]==report['reports']
 assert journal[-1]['totals']==report['totals']==validation['engines'][engine]['totals']
 assert report['implementation']=='6a146a0049feda29de95edc28354e6c486bb53b6' and report['sourceState']['dirty'] is False
 assert report['totals']['complete']==401 and all(r['outcome']=='complete' for r in report['reports'])
 pairs=sorted([[r['file'],r['variant']] for r in report['reports']],key=lambda x:json.dumps(x,separators=(',',':')))
 assert len({tuple(x) for x in pairs})==401
 assert hashlib.sha256(json.dumps(pairs,separators=(',',':')).encode()).hexdigest()==report['selection']['sha256']=='2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3'
 counts=collections.Counter(t['status'] for r in report['reports'] for t in r['results'])
 expected=validation['engines'][engine]['completeRows'];assert counts[0]==expected['pass'] and counts[1]==expected['fail'] and sum(counts.values())==47048
 assert all(r['execution']['trace'] and not r['execution']['traceTruncated'] and not r['execution']['cleanup']['errors'] for r in report['reports'])
for candidate in ['npm','browserEnv']:
 assert reports[candidate]['selection']==reports['chrome']['selection']
 assert reports[candidate]['sourceState']['addons']==reports['chrome']['sourceState']['addons']
 comparison=read(candidate+'-vs-chrome.json.gz')
 assert len(comparison['variants'])==401
 assert sum(r['outcome']=='compared' for r in comparison['variants'])==386
 assert sum(r['outcome']=='uncomparable' for r in comparison['variants'])==15
blocked=read('blocked-chrome-environment/chrome-report.json.gz')
assert blocked['totals']['harnessError']==401 and blocked['totals']['complete']==0
assert all('listen EPERM' in r['error'] and not r['results'] for r in blocked['reports'])
print(f'Verified {len(hashes)} archived byte hashes; three 401-row reports and journals; 47,048 subtests per valid engine; blocked environment run kept separate.')
