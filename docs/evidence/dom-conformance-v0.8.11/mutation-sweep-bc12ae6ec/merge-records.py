import json,pathlib,hashlib,collections,sys
out=pathlib.Path('/private/tmp/mutation-sweep-bc12ae6ec');mapping=json.loads((out/'route-mapping-before-controls.json').read_text());rows=mapping['rows'];index={(r['engine'],r['mode'],r['actualWorker'],r['source'],r['url']):r for r in rows};assert len(index)==1604
for r in rows:r.update(controlEvidence=[],resourceIntegrityCoverage='unexecuted',originalWptHostCoverage='unexecuted',supplementOriginalWptHostCoverage='unexecuted')
packets=[out/'resource-controls/classified-records.json']+[pathlib.Path(x)for x in sys.argv[1:]];allrecords=[];ids=set();inputs={};unmapped=[]
allowed={'resource-integrity-only','original-wpt-host','custom-fixture-host','consumer-only','original-wpt-host-supplement'}
for p in packets:
 data=json.loads(p.read_text());inputs[str(p)]={'sha256':hashlib.sha256(p.read_bytes()).hexdigest(),'excludedDiagnostics':data.get('excludedDiagnostics',{}),'sources':data.get('sources',{})}
 for original in data['records']:
  r=dict(original);assert r['id']not in ids,r['id'];ids.add(r['id']);kind=r.get('evidenceKind',data.get('evidenceKind'));assert kind in allowed,(r['id'],kind);
  if data.get('kind','').startswith('Named existing actual-host controls supplement') and kind=='original-wpt-host':r['originalEvidenceKind']=kind;kind='original-wpt-host-supplement'
  r['evidenceKind']=kind;assert r['result']in ['caught','escaped','unexecuted'];assert r['engine']in ['npm','browserEnv'];assert r['mode']in ['chrome-158','spec']
  if r['result']!='unexecuted':assert r['baselineSuccess'] is True and r['mutantExecuted'] is True and r.get('witness'),r['id']
  execution=r.get('execution')
  if execution and execution.get('rawPath') and not execution.get('rawFile'):
   execution={**execution,'rawFile':execution['rawPath']};r['execution']=execution
  if execution and execution.get('preloadVersion'):
   source=data['sources'][execution['preloadVersion']]['preload'];assert hashlib.sha256(pathlib.Path(source).read_bytes()).hexdigest()==execution['preloadSha256'],r['id']
  if execution and execution.get('rawFile') and execution.get('rawSha256'):
   assert hashlib.sha256(pathlib.Path(execution['rawFile']).read_bytes()).hexdigest()==execution['rawSha256'],r['id']
  route=pathlib.Path(r['route']).name;key=(r['engine'],r['mode'],route,r.get('source'),r.get('variant',r.get('url')));target=index.get(key)
  r['mappedFrozenSlot']=target is not None and kind in ['resource-integrity-only','original-wpt-host','original-wpt-host-supplement'];allrecords.append(r)
  if r['mappedFrozenSlot']:
   target['controlEvidence'].append({'id':r['id'],'kind':kind,'result':r['result'],'operation':r['operation']})
   if r['result']!='unexecuted':target['resourceIntegrityCoverage' if kind=='resource-integrity-only' else 'supplementOriginalWptHostCoverage' if kind=='original-wpt-host-supplement' else 'originalWptHostCoverage']='sampled'
  else:unmapped.append({'id':r['id'],'kind':kind,'reason':'outside frozen source/URL/actual-worker/mode association or explicitly non-original-WPT scope'})
for r in rows:
 r['mutationCoverage']='sampled' if r['originalWptHostCoverage']=='sampled' or r['supplementOriginalWptHostCoverage']=='sampled' else 'unexecuted';r['limits']='Controls attach only to this exact original source/URL/actual-worker/mode. Sampled controls do not certify every behavior, route, or other variant.'
counts=lambda rs:dict(collections.Counter(r['result']for r in rs))
scopes={kind:{'records':len(rs:=[r for r in allrecords if r['evidenceKind']==kind]),'results':counts(rs)}for kind in sorted(allowed)}
groups=[]
for key in sorted({(r['engine'],r['mode'],r['actualWorker'])for r in rows}):
 members=[r for r in rows if(r['engine'],r['mode'],r['actualWorker'])==key];controls=[r for r in allrecords if(r['engine'],r['mode'],pathlib.Path(r['route']).name)==key]
 groups.append({'engine':key[0],'mode':key[1],'worker':key[2],'baselineVariants':len(members),'resourceSampledVariantSlots':sum(r['resourceIntegrityCoverage']=='sampled'for r in members),'originalWptHostSampledVariantSlots':sum(r['originalWptHostCoverage']=='sampled'for r in members),'supplementOriginalWptHostSampledVariantSlots':sum(r['supplementOriginalWptHostCoverage']=='sampled'for r in members),'originalWptHostUnexecutedVariantSlots':sum(r['originalWptHostCoverage']=='unexecuted'for r in members),'controlsByScope':{kind:counts([r for r in controls if r['evidenceKind']==kind])for kind in sorted(allowed)}})
summary={'kind':'Scoped control counts and original frozen variant-mode slot coverage are separate units','variantModeSlots':1604,'uniqueFrozenVariants':401,'resourceSampledSlots':sum(r['resourceIntegrityCoverage']=='sampled'for r in rows),'resourceUnexecutedSlots':sum(r['resourceIntegrityCoverage']=='unexecuted'for r in rows),'originalWptHostSampledSlots':sum(r['originalWptHostCoverage']=='sampled'for r in rows),'originalWptHostUnexecutedSlots':sum(r['originalWptHostCoverage']=='unexecuted'for r in rows),'supplementOriginalWptHostSampledSlots':sum(r['supplementOriginalWptHostCoverage']=='sampled'for r in rows),'supplementOriginalWptHostUnexecutedSlots':sum(r['supplementOriginalWptHostCoverage']=='unexecuted'for r in rows),'anyOriginalWptHostSampledSlots':sum(r['mutationCoverage']=='sampled'for r in rows),'anyOriginalWptHostUnexecutedSlots':sum(r['mutationCoverage']=='unexecuted'for r in rows),'controlsByScope':scopes,'groups':groups}
result={'kind':'Post-baseline scoped live mutation sweep; no inventory-wide host certification','sourceCommit':mapping['sourceCommit'],'baselineEvidenceCommit':'33db224dd','selectionSha256':mapping['selectionSha256'],'inputs':inputs,'summary':summary,'unmappedControls':unmapped,'records':allrecords,'rows':rows};(out/'mutation-sweep-report.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps({k:v for k,v in summary.items()if k!='groups'},indent=2))
