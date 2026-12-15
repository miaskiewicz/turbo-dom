import json,pathlib,subprocess,hashlib,os,shutil
out=pathlib.Path('/private/tmp/dom-full-6a146a0049')
exec((out/'identity.py').read_text().split("d={'atUTC'")[0])
meta=json.loads((out/'cargo-metadata.json').read_text())
paths=sorted({str(pathlib.Path(p['manifest_path']).parent) for p in meta['packages'] if not p['manifest_path'].startswith(str(repo)+'/')})
r={'method':'SHA-256 of compact JSON sorted [relative path, file SHA-256] pairs; .git, target and node_modules excluded; symlinks listed separately','externalCargoInputs':{p:tree(p) for p in paths},'fileHashes':{},'npmRuntime':'Root parser/CSS addons rebuilt. WPT Node deps and platform inputs are existing local dependencies; only lockfile and relevant dependency trees recorded. Not fully hermetic.'}
for p in ['crates/turbo-dom-v8/scripts/generate_158.py','scripts/prepare-generated.py','crates/turbo-dom-v8/sdk-release-158.json','/Users/grzegorz/.codex/worktrees/termination-recovery/turbo-dom/crates/turbo-dom-v8/.download/rusty_v8-548adfd54db42c670e0f3fd42211c3af109c0a73.tar.gz']:
 if pathlib.Path(p).is_file():r['fileHashes'][p]=sha(p)
for tool in ['rustc','cargo','node']:
 p=os.path.realpath(shutil.which(tool));r['fileHashes'][p]=sha(p)
r['npmInputs']={p:tree(p) for p in ['node_modules/@napi-rs/cli','node_modules/saxes','node_modules/xmlchars','/Users/grzegorz/.cache/codex-runtimes/codex-primary-runtime/dependencies/node/node_modules/playwright-core'] if pathlib.Path(p).is_dir()}
(out/'input-closure.json').write_text(json.dumps(r,indent=2)+'\n')
print('external Cargo packages',len(paths))
