import json, hashlib, collections
paths={'old':'/private/tmp/dom-browserenv-58472aa49.json','oldcmp':'/private/tmp/dom-browserenv-vs-chrome-58472aa49.json','new':'/private/tmp/dom-browserenv-9a5b1cb47.json','newcmp':'/private/tmp/dom-browserenv-vs-chrome-9a5b1cb47.json','chrome':'/private/tmp/dom-chrome-9a5b1cb47.report.json','rustJournal':'/private/tmp/dom-browserenv-9a5b1cb47.journal','chromeJournal':'/private/tmp/dom-chrome-9a5b1cb47.journal.jsonl','diagnostic':'/private/tmp/dom-browserenv-9a5-removeAttribute-diagnostic.json'}
hashes={k:hashlib.sha256(open(p,'rb').read()).hexdigest() for k,p in paths.items()}
d={k:json.load(open(p)) for k,p in paths.items() if not k.endswith('Journal')}
for host in ('rust','chrome'):
 lines=[json.loads(l) for l in open(paths[host+'Journal'])]
 report=d['new' if host=='rust' else 'chrome']
 assert lines[0]['kind']=='header' and lines[-1]['kind']=='complete'
 assert [x['report'] for x in lines if x['kind']=='variant']==report['reports'] and lines[-1]['totals']==report['totals']
assert d['new']['implementation']=='9a5b1cb478e40b7f1f846b4d016c2667bd861d15'
assert d['old']['selection']['sha256']==d['new']['selection']['sha256']==d['chrome']['selection']['sha256']=='2a3bf3127e6f7b9f613343575af7e1a3c84dcf49a84ec6f905dbd7c4712722c3'
def raw(x):
 c=collections.Counter()
 for r in x['reports']:
  t=r.get('results',[])
  if t and all(v['status']==0 for v in t) and r.get('complete',{}).get('status')==0: c['zeroFailure']+=1
  elif any(v['status']==1 for v in t): c['failing']+=1
  elif not t: c['empty']+=1
  else: c['other']+=1
 return dict(c)
def classes(x):
 groups=collections.defaultdict(list)
 for t in x['subtests']:groups[t['variant']].append(t)
 out={}
 for v in x['variants']:
  cat=v['outcome']; tests=groups[v['variant']]
  if cat=='compared':
   assert tests
   provisional=any(t['outcome'].endswith('needs-confirmation') or t['outcome']=='adapter-confounded-heuristic' for t in tests)
   failed=any(t['status']==1 for t in tests)
   cat=('provisional' if provisional else 'ordinary')+('Failure' if failed else 'Matched')
  out[v['variant']]=cat
 return out
a,b=classes(d['oldcmp']),classes(d['newcmp'])
assert set(a)==set(b) and len(a)==401
changes=[{'variant':k,'previous':a[k],'current':b[k]} for k in a if a[k]!=b[k]]
result={'kind':'Rust frozen WPT comparison; provisional hosts not certified','inputSha256':hashes,'source':d['new']['implementation'],'previousSource':d['old']['implementation'],'selectionSha256':d['new']['selection']['sha256'],'raw':{'previous':raw(d['old']),'current':raw(d['new'])},'comparedVariants':{'previous':dict(collections.Counter(a.values())),'current':dict(collections.Counter(b.values()))},'changes':changes,'newComparatorCounts':d['newcmp']['counts'],'excluded':[v for v in d['newcmp']['variants'] if v['outcome']=='excluded'],'uncomparable':[v for v in d['newcmp']['variants'] if v['outcome']=='uncomparable'],'diagnostic':{'outcome':d['diagnostic']['reports'][0]['outcome'],'totals':d['diagnostic']['totals'],'note':'Separate diagnostic; does not replace full-run timeout.'},'limitations':'Chrome failures unclassified unless directly evidenced; provisional hosts uncertified; binary/source build identity is caller-supplied. Timeout cause unknown.'}
print(json.dumps(result,indent=2))
