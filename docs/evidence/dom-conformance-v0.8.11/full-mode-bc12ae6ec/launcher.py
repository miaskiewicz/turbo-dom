import pathlib,json,subprocess,shutil,hashlib,datetime
repo=pathlib.Path('/Users/grzegorz/.codex/worktrees/dual-mode-wpt/turbo-dom');out=pathlib.Path('/private/tmp/full-mode-bc12ae6ec');source='bc12ae6ec3988a9a7b1d0eb2c55c0d9cb55a2530'
assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=repo,text=True).strip()==source
assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=all'],cwd=repo,text=True).strip()
out.mkdir(exist_ok=False);(out/'logs').mkdir();shutil.copyfile(repo/'docs/evidence/dom-conformance-v0.8.11/rerun-wpt-6a146a0049/frozen-selection.json',out/'frozen-selection.json')
args=['node','harness/dom-wpt/battery-plan.mjs','--wpt','/private/tmp/wpt-e4262470','--full','--preflight'];record={'argv':args,'cwd':str(repo),'sourceCommit':source,'startedAt':datetime.datetime.now(datetime.timezone.utc).isoformat()};print('PREFLIGHT_START',flush=True)
with (out/'preflight.json').open('wb') as stdout,(out/'logs/preflight.stderr').open('wb') as stderr:r=subprocess.run(args,cwd=repo,stdout=stdout,stderr=stderr)
record.update(returnCode=r.returncode,finishedAt=datetime.datetime.now(datetime.timezone.utc).isoformat());(out/'preflight-command.json').write_text(json.dumps(record,indent=2)+'\n');assert r.returncode==0
frozen=json.loads((out/'frozen-selection.json').read_text());plan=json.loads((out/'preflight.json').read_text());chosen=[r for r in plan['commonVariants'] if all(v=='ready' for v in r['preflight'].values())];assert sorted((r['source'],r['url'])for r in chosen)==sorted((r['source'],r['url'])for r in frozen['variants']) and len(chosen)==401
print('PREFLIGHT_401_SAME_FROZEN_PAIRS',flush=True)
args=['python3','/private/tmp/post-fixes-full-401-controller.py','--repo',str(repo),'--out',str(out),'--wpt','/private/tmp/wpt-e4262470','--target','/private/tmp/turbo-dom-wpt-target','--sdk','/Users/grzegorz/github-flux/turbo-dom/.evidence/release-0.8.10-parity-session-2026-12-08/dependencies/turbo-test-0810-sdk','--chrome','/private/tmp/turbo-dom-chrome-158/chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing','--playwright','/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core','--source',source]
(out/'controller-command.json').write_text(json.dumps({'argv':args,'cwd':str(repo)},indent=2)+'\n');subprocess.run(args,cwd=repo,check=True)
