#!/usr/bin/env python3
import json,gzip,hashlib,sys
from pathlib import Path,PurePosixPath
blob=Path(sys.argv[1]).read_bytes();p=json.loads(gzip.decompress(blob));files={}
for r in p['files']:
 name=r['path'];assert name not in files and not name.startswith('/') and '..'not in PurePosixPath(name).parts;body=r['text'].encode();assert len(body)==r['bytes'] and hashlib.sha256(body).hexdigest()==r['sha256'];files[name]=body
s=p['summary'];assert s['sourceCommit']=='f745bda034c0717cb86d85b5f71fa9cb9ca494be';rows=json.loads(files['controls/controls.json']);assert len(rows)==14
for mode in ['chrome-158','spec']:
 group=[r for r in rows if r['mode']==mode];assert len(group)==7
 for r in group:
  assert r['run']['status']==0;trace=r['run']['execution']['trace'];receipts=[t for t in trace if t.get('stage')=='dom-conformance'];assert receipts and all(t['mode']==mode and t['accepted']==(mode=='spec')for t in receipts)
 baseline=json.loads(group[0]['run']['stdout']);assert baseline['complete']['status']==0 and [(r['name'],r['status'])for r in baseline['results']]==[('All records present',0),('No more records present',0),('unreachabled test',0)]
 outputs=[json.loads(r['run']['stdout'])for r in group];assert sum(r.get('outcome')=='harness-error'for r in outputs)==4 and sum(r.get('outcome')=='timeout'for r in outputs)==1
 assert any(r.get('complete',{} )and r['complete']['status']==0 and any(t['status']==1 for t in r['results'])for r in outputs)
command=json.loads(files['command.json']);assert command['returnCode']==0 and hashlib.sha256(files['test.log']).hexdigest()==command['logSha256'];assert 'pass 3' in files['test.log'].decode() and 'skipped 0' in files['test.log'].decode();print(json.dumps({'sha256':hashlib.sha256(blob).hexdigest(),'files':len(files),'summary':s},indent=2))
