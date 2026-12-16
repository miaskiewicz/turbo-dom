import {spawnSync} from 'node:child_process';
import {test} from 'node:test';
import assert from 'node:assert/strict';
import vm from 'node:vm';
import {CLASSIC_ASSERTIONS,CLASSIC_ASSERTION_MODEL,CLASSIC_ASSERTION_ROWS,consumeClassicAssertionProof} from './npm-classic-assertion-proof.mjs';
import {classicPlan,executeClassic} from './npm-classic-worker.mjs';
import {CLASSIC_NPM_CASES,validClassicEvidence} from './cohorts/range-classic.mjs';
import {createEnvironment,readDocumentNodeConstructor} from './npm-conformance-runtime.mjs';
const root=process.env.WPT_ROOT;
test('only all nine captured failure rows are removed',()=>{
  const rows=structuredClone(CLASSIC_ASSERTION_ROWS);
  const before=[{name:'authored failure',status:1}];
  const valid=[...before,...rows];assert.equal(consumeClassicAssertionProof(valid,1),true);assert.deepEqual(valid,before);
  for(const mutate of [rows=>rows.pop(),rows=>rows.push(rows[0]),rows=>rows[0].status=0,rows=>rows[0].name='foreign',rows=>rows[0].message='foreign']){
    const invalid=structuredClone(rows);mutate(invalid);const original=structuredClone(invalid);
    assert.equal(consumeClassicAssertionProof(invalid,0),false);assert.deepEqual(invalid,original);
  }
  for(const file of CLASSIC_NPM_CASES){
    assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed'},file,'npm'),false);
    assert.equal(validClassicEvidence({model:'preparsed-document-output-suppressed',assertion:CLASSIC_ASSERTION_MODEL,assertionResults:CLASSIC_ASSERTION_ROWS},file,'npm'),true);
  }
});
test('all classic pinned sources keep their original result inventory',{skip:!root,timeout:60000},async()=>{
  const used=new Set();
  for(const file of CLASSIC_NPM_CASES){
    const plan=classicPlan(root,file,'/'+file);
    for(const script of plan.scripts.filter(row=>row.name!=='resources/testharness.js'))for(const match of script.source.matchAll(/\b(assert_\w+)\(/g))used.add(match[1]);
    const code=`import {classicPlan,executeClassic} from ${JSON.stringify(new URL('./npm-classic-worker.mjs',import.meta.url).href)};const plan=classicPlan(process.argv[1],process.argv[2],'/'+process.argv[2]);const report=await executeClassic(process.argv[3]==='baseline'?{...plan,file:'baseline-'+plan.file}:plan);process.stdout.write(JSON.stringify(report));`;
    // Each run gets the same fresh-process lifetime as the real worker.
    const outputs=['baseline','checked'].map(kind=>{
      const child=spawnSync(process.execPath,['--input-type=module','-e',code,root,file,kind],{encoding:'utf8',timeout:15000,maxBuffer:16000000});
      assert.equal(child.status,0,file+' '+kind+' '+child.stderr);
      const report=JSON.parse(child.stdout);assert.equal(report.outcome,undefined,file+' '+kind+' '+report.reason);assert.equal(report.complete?.status,0,file+' '+kind);return report;
    });
    const [baseline,checked]=outputs;
    assert.deepEqual(checked.results,baseline.results,file);assert.deepEqual(checked.complete,baseline.complete,file);
    assert.equal(checked.classicHost.assertion,CLASSIC_ASSERTION_MODEL);assert.ok(checked.results.length);
    assert.equal(checked.results.some(row=>row.name.startsWith('__npm_classic_')),false);
    console.log('classic-original-result-control '+JSON.stringify({file,rows:checked.results.length,failures:checked.results.filter(row=>row.status===1).length}));


  }
  assert.deepEqual([...used].sort(),Object.keys(CLASSIC_ASSERTIONS).sort());
});
test('real npm API failures remain visible in authored node and traversal rows',{skip:!root,timeout:20000},async()=>{
  for(const [file,constructor,method,replacement] of [
    ['dom/nodes/Node-contains.html','Node','contains',function(){return false;}],
    ['dom/nodes/Node-compareDocumentPosition.html','Node','compareDocumentPosition',function(){return 0;}],
    ['dom/traversal/NodeIterator.html','NodeIterator','nextNode',function(){return null;}],
    ['dom/traversal/TreeWalker.html','TreeWalker','firstChild',function(){return null;}],
  ]){
    const healthy=await executeClassic(classicPlan(root,file,'/'+file));
    const prior=new Map(healthy.results.map(row=>[row.name,row.status]));
    let target,old,calls=0;
    try{
      const result=await executeClassic(classicPlan(root,file,'/'+file),html=>{
        const env=createEnvironment(html);assert.equal(env.window.Node,readDocumentNodeConstructor(env.document),'uses the exact private realm Node constructor');
        target=env.window[constructor].prototype;old=Object.getOwnPropertyDescriptor(target,method);
        Object.defineProperty(target,method,{...old,value:function(...args){calls++;return Reflect.apply(replacement,this,args);}});return env;
      });
      assert.equal(result.classicHost.assertion,CLASSIC_ASSERTION_MODEL,file);
      const changed=result.results.filter(row=>row.status===1&&prior.get(row.name)===0);
      assert.ok(calls>0,file+' must exercise the actual scoped method');assert.ok(changed.length,file+' must turn a healthy assertion into a failure');
      console.log('classic-native-fault-control '+JSON.stringify({file,healthyToFailed:changed.map(row=>row.name)}));
    }finally{if(target)Object.defineProperty(target,method,old);}
  }
});
test('swallowed assertion families fail the actual classic host',{skip:!root,timeout:20000},async()=>{
  const original=vm.runInContext;
  try{
    for(const family of Object.keys(CLASSIC_ASSERTIONS)){
      vm.runInContext=function(source,context,options){
        const result=Reflect.apply(original,this,arguments);
        if(options?.filename==='resources/testharness.js')Reflect.apply(original,this,[family+'=()=>{}',context]);
        return result;
      };
      const result=await executeClassic(classicPlan(root,'dom/nodes/Node-contains.html','/dom/nodes/Node-contains.html'));
      assert.equal(result.outcome,'harness-error',family);assert.match(result.reason,/classic assertion failure delivery unverified/,family);
      assert.equal(Object.hasOwn(result.classicHost,'assertion'),false,family);
      assert.ok(result.results.some(row=>row.name==='__npm_classic_'+family+'__'&&row.status===0),family);
    }
  }finally{vm.runInContext=original;}
});
