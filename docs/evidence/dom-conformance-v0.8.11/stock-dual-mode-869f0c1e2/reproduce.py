#!/usr/bin/env python3
import argparse,gzip,json,pathlib,subprocess,sys
p=argparse.ArgumentParser()
for key in ['repo','out','wpt','target','sdk','chrome','playwright']:p.add_argument('--'+key,required=True)
a=p.parse_args();here=pathlib.Path(__file__).resolve().parent;source=json.loads((here/'manifest.json').read_text())['sourceCommit'];repo=pathlib.Path(a.repo).resolve();out=pathlib.Path(a.out).resolve();assert not out.exists(),'fresh output directory required';out.mkdir(parents=True);(out/'logs').mkdir();files=json.loads(gzip.decompress((here/'raw-files.json.gz').read_bytes()));(out/'frozen-selection.json').write_text(files['frozen-selection.json'])
assert subprocess.check_output(['git','-C',str(repo),'rev-parse','HEAD'],text=True).strip()==source
assert not subprocess.check_output(['git','-C',str(repo),'status','--porcelain','--untracked-files=all'],text=True).strip()
with (out/'preflight.json').open('wb') as stdout,(out/'logs/preflight.stderr').open('wb') as stderr:subprocess.run(['node','harness/dom-wpt/battery-plan.mjs','--wpt',a.wpt,'--full','--preflight'],cwd=repo,stdout=stdout,stderr=stderr,check=True)
frozen=json.loads((out/'frozen-selection.json').read_text());plan=json.loads((out/'preflight.json').read_text());chosen=[r for r in plan['commonVariants'] if all(v=='ready' for v in r['preflight'].values())];assert sorted((r['source'],r['url'])for r in chosen)==sorted((r['source'],r['url'])for r in frozen['variants']) and len(chosen)==401
# These are ignored build outputs, never source or links into another checkout.
for name in ['turbo-dom-parser.darwin-arm64.node','native-css/turbo-dom-css.darwin-arm64.node']:
 path=repo/name
 if path.is_file() and not path.is_symlink():path.unlink()
command=[sys.executable,str(here/'controller.py'),'--source',source]
for key in ['repo','out','wpt','target','sdk','chrome','playwright']:command+=['--'+key,getattr(a,key)]
subprocess.run(command,check=True)
subprocess.run(['node',str(here/'validate.mjs'),a.repo,a.out],check=True)
subprocess.run(['node',str(here/'delivery-diagnostics.mjs'),a.repo,a.out,a.wpt],check=True)
