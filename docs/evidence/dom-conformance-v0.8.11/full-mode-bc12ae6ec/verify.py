#!/usr/bin/env python3
import gzip,hashlib,json,pathlib
root=pathlib.Path(__file__).resolve().parent;m=json.loads((root/'manifest.json').read_text());sha=lambda b:hashlib.sha256(b).hexdigest();packed=(root/m['rawArchive']['file']).read_bytes();assert sha(packed)==m['rawArchive']['sha256'];files=json.loads(gzip.decompress(packed));assert set(files)==set(m['rawArchive']['files'])
for name,text in files.items():assert sha(text.encode())==m['rawArchive']['files'][name]['sha256'] and len(text.encode())==m['rawArchive']['files'][name]['bytes'],name
for name,expected in m['scripts'].items():assert sha((root/name).read_bytes())==expected,name
for label,summary in m['runs'].items():
 report=json.loads(files[label+'-report.json']);journal=[json.loads(line) for line in files[label+'-journal.jsonl'].splitlines()];rows=[r['report'] for r in journal if r['kind']=='variant'];assert report['implementation']==m['sourceCommit'] and not report['sourceState']['dirty'];assert len(rows)==len(report['reports'])==401 and rows==report['reports'];assert journal[-1]['kind']=='complete' and journal[-1]['totals']==report['totals'];assert sha(files[label+'-report.json'].encode())==summary['reportSha256'];assert sha(files[label+'-journal.jsonl'].encode())==summary['journalSha256'];assert report['selection']['sha256']==m['selectionSha256'];assert report['domConformance']==summary['domConformance']
 if summary['domConformance']=='spec':assert json.loads(files[label+'-strict-score.json'])['candidateSha256']==summary['reportSha256']
assert sha(files['frozen-selection.json'].encode())==m['frozenSelectionSha256']
print(json.dumps({'verified':True,'sourceCommit':m['sourceCommit'],'runs':5,'variantsPerRun':401,'rawFiles':len(files)}))
