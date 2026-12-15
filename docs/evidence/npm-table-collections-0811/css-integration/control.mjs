import {createEnvironment}from'/Users/grzegorz/github-flux/turbo-dom/src/runtime/index.mjs';
import{createDefaultCssCapture}from'/Users/grzegorz/github-flux/turbo-dom/src/runtime/css-default-capture.mjs';
import{writeFileSync}from'node:fs';
const policy={maxNodes:128,maxDepth:64,maxPathUnits:4096,maxTextUnits:4096,maxAttributes:128,maxAttributeUnits:4096};
const rows=[];
for(const mode of ['chrome','spec'])for(const kind of ['real','unknown-prototype']){
 const e=createEnvironment('<!doctype html><table><thead><tr><th>head</th></tr></thead><tbody><tr><td>body</td></tr></tbody><tfoot><tr><td>foot</td></tr></tfoot></table>',{domConformance:mode});
 try{if(kind==='unknown-prototype'){const td=e.document.querySelector('td');Object.setPrototypeOf(td,Object.create(Object.getPrototypeOf(td)));}let outcome;try{createDefaultCssCapture().capture(e.document,policy);outcome='captured'}catch(error){outcome=error.message}rows.push({mode,kind,outcome});}finally{e.reset()}
}
writeFileSync(process.argv[2]||'/private/tmp/table-css-combined-check.json',JSON.stringify(rows,null,2));console.log(JSON.stringify(rows));
if(rows.some(r=>r.kind==='real'?r.outcome!=='captured':!/unknown native prototype/.test(r.outcome)))process.exitCode=1;
