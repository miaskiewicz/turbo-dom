import pathlib,json,hashlib,collections
repo=pathlib.Path('/Users/grzegorz/.codex/worktrees/mutation-sweep-bc12/turbo-dom');baseline=pathlib.Path('/private/tmp/full-mode-bc12ae6ec');out=pathlib.Path('/private/tmp/mutation-sweep-bc12ae6ec');sha=lambda p:hashlib.sha256(p.read_bytes()).hexdigest()
frozen=json.loads((baseline/'frozen-selection.json').read_text());pairs={(x['source'],x['url'])for x in frozen['variants']};assert len(pairs)==401
rows=[]
for label in ['npm-chrome-158','browserEnv-chrome-158','npm-spec','browserEnv-spec']:
 p=baseline/(label+'-report.json');report=json.loads(p.read_text());assert report['implementation']=='bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530' and not report['sourceState']['dirty'];assert {(x['file'],x['variant'])for x in report['reports']}==pairs
 for r in report['reports']:
  script=pathlib.Path(r.get('execution',{}).get('script','')).name or None
  path=repo/'harness/dom-wpt'/script if script else None
  rows.append({'source':r['file'],'url':r['variant'],'engine':report['engine'],'mode':report['domConformance'],'baselineOutcome':r['outcome'],'baselineReason':r.get('reason'),'baselineReport':label+'-report.json','baselineReportSha256':sha(p),'actualWorker':script,'workerSha256':sha(path) if path and path.is_file()else None,'hostModels':{k:v.get('model') if isinstance(v,dict)else v for k,v in r.items()if k in ['generatedHost','clock','windowHost','classicHost','loadHost','frameHost','queryHost','observerHost']},'controlEvidence':[],'mutationCoverage':'unexecuted','limits':'Baseline execution identifies route only. No behavioral mutation has yet been associated with this source/URL/mode.'})
assert len(rows)==1604
summary={'variantModeSlots':len(rows),'uniqueFrozenVariants':401,'behavioralControlAssociatedSlots':0,'unexecutedSlots':1604,'groups':[{'engine':engine,'mode':mode,'worker':worker,'baselineVariants':n,'mutationCoverage':'unexecuted'}for(engine,mode,worker),n in sorted(collections.Counter((r['engine'],r['mode'],r['actualWorker'] or 'missing')for r in rows).items())]}
result={'kind':'Frozen401 actual baseline worker mapping; inventory is not behavioral mutation certification','sourceCommit':'bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530','baselineEvidenceCommit':'33db224dd','frozenSelectionSha256':sha(baseline/'frozen-selection.json'),'selectionSha256':frozen['selectionSha256'],'summary':summary,'rows':rows};(out/'route-mapping-before-controls.json').write_text(json.dumps(result,indent=2)+'\n');print(json.dumps(summary,indent=2))
