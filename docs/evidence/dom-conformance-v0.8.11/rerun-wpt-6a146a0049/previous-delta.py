import json,gzip,pathlib,collections
p=pathlib.Path('/private/tmp/dom-full-6a146a0049');old=pathlib.Path('/Users/grzegorz/github-flux/turbo-dom/docs/evidence/dom-conformance-v0.8.11/rerun-wpt-9a5b1cb47')
result={'note':'Two source commits and host revisions differ; this delta is descriptive, not isolated causal attribution. Old incomplete rows remain old incomplete rows.','engines':{}}
for engine,name in [('npm','npm'),('browserEnv','browserenv'),('chrome','chrome')]:
 before=json.load(gzip.open(old/(name+'-report.json.gz')));after=json.load(open(p/(engine+'-report.json')))
 a={(r['file'],r['variant']):r for r in before['reports']};b={(r['file'],r['variant']):r for r in after['reports']}
 assert set(a)==set(b)
 delta=[]
 for key in a:
  x,y=a[key],b[key];change={'file':key[0],'variant':key[1]}
  if x['outcome']!=y['outcome']:change['outcome']=[x['outcome'],y['outcome']]
  if x.get('resources')!=y.get('resources'):change['resourcesChanged']=True
  if x['outcome']=='complete' and y['outcome']=='complete':
   xrows={r['name']:r for r in x['results']};yrows={r['name']:r for r in y['results']}
   lost=sorted(set(xrows)-set(yrows));added=sorted(set(yrows)-set(xrows))
   transitions=collections.Counter(str(xrows[k]['status'])+'->'+str(yrows[k]['status']) for k in set(xrows)&set(yrows) if xrows[k]['status']!=yrows[k]['status'])
   if lost:change['removedSubtests']=lost
   if added:change['addedSubtests']=added
   if transitions:change['statusTransitions']=dict(transitions)
  if len(change)>2:delta.append(change)
 result['engines'][engine]={'beforeSource':before['implementation'],'afterSource':after['implementation'],'beforeTotals':before['totals'],'afterTotals':after['totals'],'variantChanges':delta}
(p/'previous-delta.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({e:{'changedVariants':len(d['variantChanges']),'resourceChanges':sum(bool(x.get('resourcesChanged')) for x in d['variantChanges']),'removedSubtests':sum(len(x.get('removedSubtests',[])) for x in d['variantChanges']),'addedSubtests':sum(len(x.get('addedSubtests',[])) for x in d['variantChanges'])} for e,d in result['engines'].items()},indent=2))
