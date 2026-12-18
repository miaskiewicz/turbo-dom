#!/usr/bin/env python3
import pathlib,json,gzip,hashlib
root=pathlib.Path(__file__).resolve().parent;m=json.loads((root/'manifest.json').read_text());sha=lambda b:hashlib.sha256(b).hexdigest();packed=(root/m['rawArchive']['file']).read_bytes();assert sha(packed)==m['rawArchive']['sha256'];files=json.loads(gzip.decompress(packed));assert set(files)==set(m['rawArchive']['files'])
for name,text in files.items():assert sha(text.encode())==m['rawArchive']['files'][name]['sha256'] and len(text.encode())==m['rawArchive']['files'][name]['bytes'],name
for name,digest in m['scripts'].items():assert sha((root/name).read_bytes())==digest,name
before=json.loads(files['before-identity.json']);after=json.loads(files['after-identity.json']);assert before['sourceCommit']==after['sourceCommit']==m['sourceCommit'];assert after['sourceStatus']=='clean';assert before['frozenArtifacts']==after['frozenArtifacts']==m['frozenArtifacts'];assert before['installedAddons']==after['installedAddons'];assert files['wpt-before-identity.json']==files['wpt-after-identity.json']
r=json.loads(files['mutation-sweep-report.json']);assert len(r['rows'])==1604 and r['summary']==m['summary'];assert len({(x['engine'],x['mode'],x['source'],x['url'])for x in r['rows']})==1604
for control in r['records']:
 execution=control.get('execution')
 if execution and execution.get('rawFile') and execution.get('rawSha256'):
  path=execution['rawFile'];prefix='/private/tmp/mutation-sweep-bc12ae6ec/';assert path.startswith(prefix);assert sha(files[path[len(prefix):]].encode())==execution['rawSha256'],control['id']
 if execution and execution.get('preloadVersion'):
  sources=json.loads(files['semantic-controls/packet-combined-final.json'])['sources'];source=sources[execution['preloadVersion']]['preload'];prefix='/private/tmp/mutation-sweep-bc12ae6ec/';assert source.startswith(prefix);assert sha(files[source[len(prefix):]].encode())==execution['preloadSha256']
 if execution and execution.get('testControllerSha256'):
  name=pathlib.Path(execution['testController']).name;assert sha(files['rich-controls/frozen-test-controllers/'+name].encode())==execution['testControllerSha256']
 if control['result']!='unexecuted':assert control['baselineSuccess'] and control['mutantExecuted'] and control['witness']
print(json.dumps({'verified':True,'sourceCommit':m['sourceCommit'],'rawFiles':len(files),'variantModeSlots':1604,'controlsByScope':m['summary']['controlsByScope']}))
