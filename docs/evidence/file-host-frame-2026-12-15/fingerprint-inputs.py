import hashlib,json,os,stat
from pathlib import Path
base=Path('/Users/grzegorz/github-flux/turbo-dom')
result={}
for label,relative in [('v8','crates/turbo-dom-v8/crate'),('tiny_skia','crates/turbo-dom-tiny-skia/crate')]:
 root=base/relative; digest=hashlib.sha256(); count=0
 for path in sorted(root.rglob('*')):
  if path.is_dir() and not path.is_symlink(): continue
  rel=path.relative_to(root).as_posix().encode(); mode=path.lstat().st_mode
  if stat.S_ISLNK(mode): data=os.readlink(path).encode(); kind=b'L'
  elif stat.S_ISREG(mode): data=path.read_bytes(); kind=b'F'
  else: raise RuntimeError(f'unexpected {path}')
  digest.update(kind+len(rel).to_bytes(8,'big')+rel+len(data).to_bytes(8,'big')+data); count+=1
 result[label]={'files':count,'sha256':digest.hexdigest()}
for name,path in [('cargo_lock',base/'Cargo.lock'),('sdk_env',Path('/private/tmp/turbo-surf-v0810-sdk/env.sh'))]:result[name]=hashlib.sha256(path.read_bytes()).hexdigest()
print(json.dumps(result,sort_keys=True))
for key in ('RUSTY_V8_ARCHIVE','RUSTY_V8_SRC_BINDING_PATH'):
 path=os.environ[key]; h=hashlib.sha256()
 with open(path,'rb') as f:
  for chunk in iter(lambda:f.read(1024*1024),b''): h.update(chunk)
 print(json.dumps({key:h.hexdigest()},sort_keys=True))
