import {test} from 'node:test';
import assert from 'node:assert/strict';
import {mkdtempSync,readFileSync,rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';

test('pinned Chrome collector preserves UTF-8 source and UTF-16 observations', {skip:!process.env.CHROME_ORACLE},()=>{
 const dir=mkdtempSync(join(tmpdir(),'core-oracle-test-'));
 try {
  const out=join(dir,'oracle.json'),collector=fileURLToPath(new URL('./collect-native-core-chrome.mjs',import.meta.url));
  const run=spawnSync(process.execPath,[collector,'--chrome',process.env.CHROME_ORACLE,'--out',out],{encoding:'utf8',timeout:70000});
  assert.equal(run.status,0,run.stderr);
  const oracle=JSON.parse(readFileSync(out,'utf8'));
  for(const id of ['dom-characterdata-utf16','dom-characterdata-boundaries','dom-characterdata-split-edges','dom-characterdata-replace-edges']){
   const row=oracle.cases.find(x=>x.id===id);assert.equal(row?.status,'ok',id);assert.deepEqual(row.actual,row.expected,id);
  }
 } finally {rmSync(dir,{recursive:true,force:true});}
});
