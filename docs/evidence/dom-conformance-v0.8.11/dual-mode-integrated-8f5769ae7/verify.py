#!/usr/bin/env python3
import argparse,gzip,hashlib,json,pathlib,subprocess
p=argparse.ArgumentParser();p.add_argument('--repo');p.add_argument('--probes');a=p.parse_args();root=pathlib.Path(__file__).resolve().parent
sha=lambda b:hashlib.sha256(b).hexdigest()
m=json.loads((root/'manifest.json').read_text());packed=(root/'raw-files.json.gz').read_bytes();assert sha(packed)==m['packedRawFilesSha256']
files=json.loads(gzip.decompress(packed));assert sorted(files)==sorted(m['packedRawFiles'])
for name,text in files.items():assert sha(text.encode())==m['packedRawFiles'][name]['sha256'] and len(text.encode())==m['packedRawFiles'][name]['bytes'],name
assert sha((root/'reproduce.py').read_bytes())==m['reproduceScriptSha256']
complete=unsupported=0
for sample in m['samples']:
 name=sample['name'];data=json.loads(files[name+'.json']);row=data['reports'][0]
 assert sha(files[name+'.json'].encode())==sample['reportSha256'];assert sha(files[name+'.jsonl'].encode())==sample['journalSha256'];assert sha(files[name+'.stderr'].encode())==sample['stderrSha256']
 assert data['implementation']==m['sourceCommit'] and data['sourceState']['dirty'] is False
 assert row['domConformance']==data['domConformance']==sample['mode'];assert row['outcome']==sample['outcome']
 controls=[x for x in row['execution']['trace'] if x['stage']=='dom-conformance'];assert controls and row['execution']['traceTruncated'] is False
 assert all(x['engine']==sample['engine'] and x['mode']==sample['mode'] and x['accepted']==(sample['mode']=='spec') for x in controls)
 if row['outcome']=='complete':complete+=1
 elif row['outcome']=='unsupported':unsupported+=1;assert row['reason']=='Observable runtime provider unavailable' and not row['results']
 else:raise AssertionError(row['outcome'])
 if sample['mode']=='spec':assert sha(files[name+'-score.json'].encode())==sample['scoreSha256']
assert len(m['samples'])==40 and complete==12 and unsupported==28
if a.repo:
 for name,expected in m['sourceFilesSha256'].items():
  data=subprocess.check_output(['git','-C',a.repo,'show',m['sourceCommit']+':'+name]);assert sha(data)==expected,name
if a.probes:
 for name,expected in m['nativeBinaries'].items():assert sha((pathlib.Path(a.probes)/name).read_bytes())==expected,name
print(json.dumps({'samples':40,'complete':complete,'unsupported':unsupported,'sourceCommit':m['sourceCommit'],'verified':True}))
