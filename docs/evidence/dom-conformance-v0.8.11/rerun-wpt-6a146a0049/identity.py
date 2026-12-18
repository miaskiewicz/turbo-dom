import os,sys,json,hashlib,subprocess,pathlib,datetime
out=pathlib.Path('/private/tmp/dom-full-6a146a0049'); repo=pathlib.Path.cwd()
def sha(p): return hashlib.sha256(pathlib.Path(p).read_bytes()).hexdigest()
def tree(p):
 p=pathlib.Path(p); rows=[]; links=[]
 for root,dirs,files in os.walk(p):
  dirs[:]=sorted(x for x in dirs if x not in {'.git','target','node_modules'})
  for n in sorted(files):
   f=pathlib.Path(root)/n
   if f.is_symlink(): links.append([str(f.relative_to(p)),os.readlink(f)])
   else: rows.append([str(f.relative_to(p)),sha(f)])
 return {'sha256':hashlib.sha256(json.dumps(rows,separators=(',',':')).encode()).hexdigest(),'files':len(rows),'symlinks':links}
def cmd(a): return subprocess.check_output(a,text=True).strip()
d={'atUTC':datetime.datetime.now(datetime.timezone.utc).isoformat(),'sourceCommit':cmd(['git','rev-parse','HEAD']),'sourceTree':cmd(['git','rev-parse','HEAD^{tree}']),'status':cmd(['git','status','--porcelain','--untracked-files=all']),'trackedDiffSha256':hashlib.sha256(subprocess.check_output(['git','diff','--binary','HEAD'])).hexdigest(),'tools':{x:cmd([x,'--version']) for x in ['rustc','cargo','node']},'generatedInputs':{p:tree(p) for p in ['/private/tmp/turbo-popup-v8','crates/turbo-dom-v8/crate','crates/turbo-dom-tiny-skia/crate']},'files':{p:sha(p) for p in ['Cargo.lock','package-lock.json','/private/tmp/dom-full-6a146a0049/build.sh','/private/tmp/dom-full-6a146a0049/identity.py',os.environ['RUSTY_V8_ARCHIVE'],os.environ['RUSTY_V8_SRC_BINDING_PATH']]},'environment':{k:os.environ[k] for k in ['CARGO_TARGET_DIR','CARGO_NET_OFFLINE','RUSTY_V8_ARCHIVE','RUSTY_V8_ARCHIVE_SHA256','RUSTY_V8_SRC_BINDING_PATH','RUSTY_V8_SRC_BINDING_SHA256']},'artifacts':{str(p):sha(p) for p in sorted((out/'artifacts').iterdir()) if p.is_file()},'limitation':'Local incremental target reused; generated inputs hashed, upstream identity not independently proven. Toolchain support libraries, platform SDK, build environment, all npm transitive inputs and incremental intermediates are not fully hashed. Caller-observed local build, not reproducible-build certification.'}
(out/(sys.argv[1]+'-identity.json')).write_text(json.dumps(d,indent=2)+'\n')
print(sys.argv[1],d['sourceCommit'],d['status'] or 'clean')
