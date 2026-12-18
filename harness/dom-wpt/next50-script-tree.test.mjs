import test from'node:test';import assert from'node:assert/strict';import{readFileSync}from'node:fs';import{SCRIPT_TREE_SOURCES,scriptTreeProgram,validScriptTreeHost,consumeScriptTreeListener}from'./next50-script-tree.mjs';
test('script host proof rejects dropped or forged delivery fields',()=>{
 for(const file of Object.keys(SCRIPT_TREE_SOURCES))for(const engine of ['npm','browserEnv']){
  const namedProvider=file.includes('remove-next-')?(engine==='npm'?'runtime-window-live-delegates-v1':'native-window-named-access-v1'):null;
  const row={file,scriptHost:{model:'document-scoped-inline-execution',once:true,parserFragmentInert:true,templateScriptInitiallyInert:file.includes('remove-next-')?true:null,namedProvider}};
  assert.equal(validScriptTreeHost(engine,row),true);
  for(const field of Object.keys(row.scriptHost)){const bad=structuredClone(row);delete bad.scriptHost[field];assert.equal(validScriptTreeHost(engine,bad),false);}
  for(const value of ['fixture-id-getters','wrong-provider',undefined]){
   const bad=structuredClone(row);bad.scriptHost.namedProvider=value;assert.equal(validScriptTreeHost(engine,bad),false);
  }
 }
 const rows=[{name:'original',status:0},{name:'__script_tree_inline_listener',status:1,message:'assert_unreached: __script_tree_inline_listener'}];
 assert.equal(consumeScriptTreeListener(rows),true);assert.deepEqual(rows,[{name:'original',status:0}]);assert.equal(consumeScriptTreeListener(rows),false);
});
test('source pin rejects changed template execution boundaries',{skip:!process.env.WPT_ROOT},()=>{for(const file of Object.keys(SCRIPT_TREE_SOURCES)){const source=readFileSync(process.env.WPT_ROOT+'/'+file,'utf8');const program=scriptTreeProgram(file,source);assert.equal(program.length,1);assert.throws(()=>scriptTreeProgram(file,source+'\n'));if(file.includes('remove-next-'))assert.equal(program[0].source.includes("querySelector('b').remove()"),false);}});
