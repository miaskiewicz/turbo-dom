import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {collectionHostToolchain,collectionHostDeploymentTarget} from '../scripts/agent/collection-host-toolchain.mjs';
const sdk='/Applications/Xcode.app/SDKs/MacOSX.sdk',compiler='/Applications/Xcode.app/Toolchain/usr/bin/clang++';
function platform(change={}){
 const files=new Set([compiler,sdk,sdk+'/usr/include/c++/v1']);
 return {exists:name=>files.has(name),realpath:name=>name,run:(file,args)=>({status:0,stdout:file===compiler?'Apple clang version\n':args[0]==='--find'?compiler+'\n':sdk+'\n'}),...change};
}
test('collection builder uses the selected Xcode toolchain and SDK',()=>{
 assert.deepEqual(collectionHostToolchain(platform()),{compiler,sdkPath:sdk,cxxHeaders:sdk+'/usr/include/c++/v1',compilerVersion:'Apple clang version\n'});
});
test('selected CLT compiler can supply libc++ headers outside the SDK',()=>{
 const clt='/Library/Developer/CommandLineTools',cc=clt+'/usr/bin/clang++',headers=clt+'/usr/include/c++/v1';
 const files=new Set([cc,sdk,headers]);
 assert.equal(collectionHostToolchain(platform({exists:name=>files.has(name),run:(file,args)=>({status:0,stdout:file===cc?'clang\n':args[0]==='--find'?cc:sdk})})).cxxHeaders,headers);
});
test('missing or malformed toolchain output refuses before compilation',()=>{
 for(const stdout of ['', 'relative/clang++','/missing'])assert.throws(()=>collectionHostToolchain(platform({run:()=>({status:0,stdout})})),/toolchain unavailable/);
 for(const result of [{status:1,stdout:compiler},{error:Error('missing')},null])assert.throws(()=>collectionHostToolchain(platform({run:()=>result})),/toolchain unavailable/);
 assert.throws(()=>collectionHostToolchain(platform({exists:name=>name===compiler||name===sdk})),/libc\+\+ headers unavailable/);
 for(const result of [{status:1,stdout:'clang'},{status:0,stdout:''}])assert.throws(()=>collectionHostToolchain(platform({run:(file,args)=>file===compiler?result:platform().run(file,args)})),/compiler version unavailable/);
});

test('compiler symlinks retain the clang++ driver name',()=>{
 const toolchain=collectionHostToolchain(platform({realpath:name=>name===compiler?name.slice(0,-2):name}));
 assert.equal(toolchain.compiler,compiler);
});

test('collection deployment minimum matches the pinned Node headers and inventory',()=>{
 const plan={macosDeploymentTarget:'13.5'},source="'MACOSX_DEPLOYMENT_TARGET': '13.5'";
 assert.equal(collectionHostDeploymentTarget(plan,source),'13.5');
 for(const body of ['',source+source,source.replace('13.5','27.2')])assert.throws(()=>collectionHostDeploymentTarget(plan,body),/deployment target/);
 for(const value of [undefined,13.5,'15.0'])assert.throws(()=>collectionHostDeploymentTarget({macosDeploymentTarget:value},source),/deployment target/);
});

test('packed builder includes its imported toolchain helper',()=>{
 const packageJson=JSON.parse(readFileSync(new URL('../package.json',import.meta.url)));
 for(const name of ['scripts/agent/build-collection-host.mjs','scripts/agent/collection-host-toolchain.mjs','native-collections/*.json'])assert.ok(packageJson.files.includes(name),name);
});
