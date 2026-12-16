// Use the selected Xcode or Command Line Tools installation.
import {existsSync,realpathSync} from 'node:fs';
import {isAbsolute,join,dirname,resolve} from 'node:path';
import {spawnSync} from 'node:child_process';
export function collectionHostToolchain({run=spawnSync,exists=existsSync,realpath=realpathSync}={}) {
 const probe=args=>{
  const result=run('/usr/bin/xcrun',args,{encoding:'utf8'});
  const value=result?.stdout?.trim();
  if(result?.status!==0||!value||!isAbsolute(value)||!exists(value))throw Error('Selected Apple toolchain unavailable: '+args.join(' '));
  return value;
 };
 const compiler=probe(['--find','clang++']),sdkPath=realpath(probe(['--sdk','macosx','--show-sdk-path']));
 const cxxHeaders=[join(sdkPath,'usr/include/c++/v1'),resolve(dirname(compiler),'../include/c++/v1')].find(exists);
 if(!cxxHeaders)throw Error('Selected Apple libc++ headers unavailable');
 const version=run(compiler,['--version'],{encoding:'utf8'});
 if(version?.status!==0||typeof version.stdout!=='string'||!version.stdout.trim())throw Error('Selected Apple compiler version unavailable');
 return {compiler,sdkPath,cxxHeaders:realpath(cxxHeaders),compilerVersion:version.stdout};
}

export function collectionHostDeploymentTarget(plan,commonGypi) {
 const matches=[...commonGypi.matchAll(/['"]MACOSX_DEPLOYMENT_TARGET['"]\s*:\s*['"]([^'"]+)['"]/g)];
 if(plan.macosDeploymentTarget!=='13.5'||matches.length!==1||matches[0][1]!==plan.macosDeploymentTarget)throw Error('Node header deployment target does not match the reviewed inventory');
 return plan.macosDeploymentTarget;
}
