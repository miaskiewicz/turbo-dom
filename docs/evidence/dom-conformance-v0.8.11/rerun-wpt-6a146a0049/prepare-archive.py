import pathlib,json,hashlib,gzip,shutil
base=pathlib.Path('/private/tmp/dom-full-6a146a0049');dest=pathlib.Path('/Users/grzegorz/.codex/worktrees/wpt-rerun-6a146a0049/turbo-dom/docs/evidence/dom-conformance-v0.8.11/rerun-wpt-6a146a0049');dest.mkdir(parents=True,exist_ok=False)
files={'README.md':'archive-README.md','verify-evidence.py':'verify-evidence.py'}
for engine in ['npm','browserEnv','chrome']:
 for kind,ext in [('report','json'),('journal','jsonl')]:files[f'{engine}-{kind}.{ext}.gz']=f'{engine}-{kind}.{ext}'
for name in ['npm-vs-chrome.json','browserEnv-vs-chrome.json','preflight.json','cargo-metadata.json']:files[name+'.gz']=name
for name in ['before-identity.json','after-identity.json','input-closure.json','build-provenance.json','build-claim.json','run-validation.json','preflight-validation.json','frozen-selection.json','review-summary.json','previous-delta.json','npm-raw-status-parity.json','browserEnv-raw-status-parity.json','build.sh','identity.py','closure.py','validate-preflight.mjs','verify-runs.mjs','previous-delta.py','review-summary.py','run-engines.sh','run-chrome-real.sh','prepare-archive.py']:files[name]=name
for x in (base/'logs').iterdir():files['logs/'+x.name]='logs/'+x.name
for x in (base/'blocked-chrome-environment').iterdir():
 name='blocked-chrome-environment/'+x.name
 files[name+('.gz' if x.name in ['chrome-report.json','chrome-journal.jsonl'] else '')]=name
hashes={}
for target,source in files.items():
 raw=(base/source).read_bytes();payload=gzip.compress(raw,mtime=0) if target.endswith('.gz') else raw;p=dest/target;p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(payload)
 hashes[target]={'originalPath':str(base/source),'sha256':hashlib.sha256(payload).hexdigest(),'rawSha256':hashlib.sha256(raw).hexdigest(),'rawBytes':len(raw)}
(dest/'hashes.json').write_text(json.dumps(hashes,indent=2)+'\n')
print(dest);print('files',len(hashes),'compressed bytes',sum((dest/k).stat().st_size for k in hashes))
