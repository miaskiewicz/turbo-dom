import {nativeCssFilename,nativeParserFilename,nativeSuffix} from './opt-in-helpers/native.mjs';
import {tmpdir} from 'node:os';
import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {cpSync,mkdirSync,mkdtempSync,writeFileSync,rmSync,realpathSync} from 'node:fs';
import {join} from 'node:path';
const root=process.env.CSS_LOADER_TEST_ROOT||fileURLToPath(new URL('../',import.meta.url));
const helper=fileURLToPath(new URL('./helpers/css-combined-loader-child.mjs',import.meta.url));
function run(scenario,mode='native',packageRoot=root){const child=spawnSync(process.execPath,[helper,packageRoot,scenario],{env:{...process.env,TURBO_DOM_PARSER:mode},encoding:'utf8'});assert.equal(child.status,0,child.stderr);return JSON.parse(child.stdout);}
function healthy(row){assert.equal(row.error,undefined);assert.equal(row.originError,undefined);assert.equal(row.after,'rgb(255, 0, 0)');}
function expectedModules(row,core,packageRoot=root){
 packageRoot=realpathSync(packageRoot);
 const paths=core.map(kind=>kind==='css'?join(packageRoot,'native-css',nativeCssFilename):join(packageRoot,nativeParserFilename));
 if(row.nativeCollection)paths.splice(1,0,join(packageRoot,'native-collections','collection-host.node-v147.darwin-arm64.node'));
 if(row.observable){const index=core[0]==='parser'&&core.includes('css')?paths.indexOf(join(packageRoot,'native-css',nativeCssFilename)):paths.length;paths.splice(index,0,join(packageRoot,'native-promise',`promise-host.node-v${process.versions.modules}.${nativeSuffix}.node`));}
 return paths;
}
function modules(row,core,packageRoot=root){assert.deepEqual(row.nativeModules,expectedModules(row,core,packageRoot));}

test('explicit native Rust CSS uses one real combined addon with native origin',()=>{
 const row=run('native');healthy(row);modules(row,['css']);assert.match(row.nativeModules[0],/native-css/);
 assert.deepEqual(row.xmlProbe,['r',7,'b']);
 assert.deepEqual(row.facadeKeys,['TextDecoderState','parse','parseBuffer','parseFragment','parseHtmlPiDocumentUnits','parseHtmlPiFragment','parseHtmlPiFragmentUnits','parseRaw','parseXml']);assert.deepEqual(row.beforeCss,row.nativeModules);
});
test('default JS and auto/WASM parser modes keep their existing loader behavior',()=>{
 const js=run('js');healthy(js);modules(js,['parser']);assert.doesNotMatch(js.nativeModules[0],/native-css/);
 const auto=run('auto','auto');healthy(auto);assert.deepEqual(auto.beforeCss,expectedModules(auto,['parser']));modules(auto,['parser','css']);
 const wasm=run('wasm','wasm');healthy(wasm);assert.equal(wasm.nativeModules.length,0);
});
test('explicit Observable opt-out keeps the native CSS addon set unchanged',()=>{
 const row=run('optout');healthy(row);assert.equal(row.observable,false);modules(row,['css']);assert.equal(row.nativeModules.some(path=>path.includes('promise-host')),false);
});

test('already selected native parser is never replaced to force single-addon loading',()=>{
 const row=run('selected');healthy(row);assert.equal(row.selectedPreserved,true);modules(row,['parser','css']);
});
test('explicit and global injected parsers never acquire builtin origin',()=>{
 for(const scenario of ['injected','global']){const row=run(scenario);assert.equal(row.error,undefined);assert.equal(row.selectedPreserved,true);assert.match(row.originError.message,/CSS buffer|input|origin/);}
});
test('mixed JS environment and reset preserve parser ownership and current CSS',()=>{
 const mixed=run('mixed');healthy(mixed);assert.equal(mixed.first,'sample|second');modules(mixed,['css']);
 const reset=run('reset');assert.equal(reset.error,undefined);assert.equal(reset.originError,undefined);assert.equal(reset.first,'reset');assert.equal(reset.after,'rgb(0, 0, 255)');modules(reset,['css']);
});
test('replacing an actual builtin parseBuffer still revokes certification',()=>{
 const row=run('changed');assert.equal(row.error,undefined);assert.match(row.originError.message,/CSS buffer|input|origin/);modules(row,['css']);
});
function fixture(action){
 const path=mkdtempSync(join(tmpdir(),'turbo-dom-loader-'));
 try{for(const file of ['src','index.js','package.json',nativeParserFilename])cpSync(join(root,file),join(path,file),{recursive:true});mkdirSync(join(path,'native-css'));return action(path);}finally{rmSync(path,{recursive:true,force:true});}
}
test('known combined artifact absence preserves parsing and later explicit CSS refusal',()=>fixture(path=>{
 const row=run('missing','native',path);assert.equal(row.error,undefined);assert.equal(row.first,'sample');assert.match(row.originError.message,/capability unavailable: Rust CSS artifact/);modules(row,['parser'],path);assert.doesNotMatch(row.nativeModules[0],/native-css/);
}));
test('present malformed combined artifact propagates startup error without parser fallback',()=>fixture(path=>{
 writeFileSync(join(path,'native-css',nativeCssFilename),'not a native addon');
 const row=run('invalid','native',path);assert.equal(row.error.code,'ERR_DLOPEN_FAILED');assert.equal(row.first,undefined);assert.equal(row.nativeModules.length,0);
}));

test('combined builtin facade never invokes an overridden public array iterator',()=>{const row=run('iterator');healthy(row);assert.equal(row.iteratorCalls,0);modules(row,['css']);});

test('malformed builtin parser exports refuse without invoking accessors or falling back',()=>{
 for(const scenario of ['export-missing','export-value','export-accessor']){
  const row=run(scenario);
  assert.equal(row.error.name,'TypeError');
  assert.match(row.error.message,/combined native parser missing parseRaw/);
  assert.equal(row.exportGetterCalls,0);
  assert.equal(row.first,undefined);
  modules(row,['css']);
  assert.match(row.nativeModules[0],/native-css/);
 }
});
