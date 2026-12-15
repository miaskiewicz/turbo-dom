import json,pathlib,collections
p=pathlib.Path('/private/tmp/dom-full-6a146a0049');plan=json.load(open(p/'preflight.json'));known={(r['source'],r['url']):r for r in plan['commonVariants']};chrome=json.load(open(p/'chrome-report.json'));ref={(r['file'],r['variant']):r for r in chrome['reports']};result={'note':'Raw named status alignment is descriptive. No-known-adaptation does not certify host fidelity. Provisional rows remain provisional.','engines':{}}
for e in ['npm','browserEnv']:
 d=json.load(open(p/(e+'-report.json')));par=json.load(open(p/(e+'-raw-status-parity.json')));counts=collections.Counter();groups={k:collections.Counter() for k in ['noKnownAdaptation','provisional']};files=[]
 match={(r['source'],r['url']) for r in par['matchingVariants']}
 for r in d['reports']:
  key=(r['file'],r['variant']);prov=bool(known[key]['provisional'].get(e));group='provisional' if prov else 'noKnownAdaptation';g=groups[group];g['variants']+=1;g['fullyStatusMatchingVariants']+=key in match
  baseline={t['name']:t for t in ref[key]['results']};n=collections.Counter()
  for t in r['results']:
   g['pass' if t['status']==0 else 'fail']+=1
   if t['status']==1:n['fail']+=1;n['alsoFailsChrome' if baseline[t['name']]['status']==1 else 'failsAgainstPassingChrome']+=1
   elif baseline[t['name']]['status']==1:n['passesDespiteChromeFailure']+=1
  if n:files.append({'file':r['file'],'variant':r['variant'],'group':group,**n})
 result['engines'][e]={'groups':groups,'failuresByFile':files}
result['directDeviationControls']={'controlsMatched':2,'exactWptClassifications':0,'piReplacementCharacter':'Pinned WPT resource set and Chrome message match; current candidate message is Chrome-style Failed to execute… rather than old pinned Invalid processing instruction. Exact signature matcher rejects it.','standaloneEventTargetOrder':'Resource and messages match, but fixture uses provisional classic host. Comparator intentionally does not classify registered deviations for provisional rows.','sourceClaim':'Both direct controls used report-matched document probe; source-to-binary claim remains caller-supplied. No source mismatch found.'}
(p/'review-summary.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps({e:d['groups'] for e,d in result['engines'].items()},indent=2))
