import {test} from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync,writeFileSync,rmSync} from 'node:fs';
import {join} from 'node:path';
import {tmpdir} from 'node:os';
import {scopedFaultPreload} from './test-support/npm-scoped-fault.mjs';
test('scoped fault witnesses reject inactive hooks and prove actual calls',()=>{
 const dir=mkdtempSync(join(tmpdir(),'scoped-fault-self-'));
 try{
  const preload=join(dir,'preload.mjs'),runtime=new URL('./npm-conformance-runtime.mjs',import.meta.url).href;
  writeFileSync(preload,scopedFaultPreload('fixture.js',`Document.prototype.createTextNode=function(){return this.createComment('fault');};`));
  for(const active of [true,false]){
   const code=`import vm from 'node:vm';import assert from 'node:assert/strict';import {createEnvironment} from ${JSON.stringify(runtime)};const env=createEnvironment('');try{const ctx=vm.createContext({document:env.document});const value=vm.runInContext('document.createTextNode("x").nodeType',ctx,{filename:${JSON.stringify(active?'fixture.js':'other.js')}});assert.equal(value,${active?8:3});}finally{env.reset();}`;
   const child=spawnSync(process.execPath,['--import',preload,'--input-type=module','-e',code],{encoding:'utf8',timeout:5000});
   assert.equal(child.status,active?0:93,child.stderr);
   const witness=JSON.parse(child.stderr.trim().split('SCOPED_FAULT_WITNESS ')[1]);assert.equal(witness.applied,active?1:0);assert.equal(witness.calls,active?1:0);
  }
 }finally{rmSync(dir,{recursive:true,force:true})}
});
