import {readFileSync} from 'node:fs';
const [baselinePath,...paths]=process.argv.slice(2);
const baseline=JSON.parse(readFileSync(baselinePath,'utf8'));
const base=new Map(baseline.results.map(r=>[r.name,r.status]));
function cause(row){
 const m=row.message??'';
 if(/self does not have own property/.test(m))return 'missing interface globals';
 if(/self.s property .*should not have a getter/.test(m))return 'interface global accessors';
 if(/property should be enumerable/.test(m))return 'member enumerability';
 if(/Called with \d+ arguments/.test(m))return 'required argument checks';
 if(/should not be writable|should not be configurable/.test(m))return 'constant or prototype descriptors';
 if(/prototype object must have a property|prototype object missing/.test(m))return 'missing prototype members';
 if(/found on object expected in prototype chain/.test(m))return 'instance attributes need prototype accessors';
 if(/getting property on prototype object must throw/.test(m))return 'getter receiver checks';
 if(/unscopables/.test(row.name))return 'unscopables';
 if(/length/.test(row.name))return 'function arity';
 if(/prototype|class string/.test(m))return 'prototype inheritance or class string';
 if(/Cannot convert undefined or null to object/.test(m))return 'downstream missing interface';
 return 'other';
}
console.log(JSON.stringify(paths.map(path=>{
 const report=JSON.parse(readFileSync(path,'utf8')),groups={};
 for(const row of report.results.filter(r=>r.status===1&&!r.name.startsWith('harness control '))){const key=cause(row);(groups[key]??=[]).push({...row,baselineStatus:base.get(row.name)??null});}
 return {engine:report.engine,mode:report.mode,groups:Object.fromEntries(Object.entries(groups).sort((a,b)=>b[1].length-a[1].length).map(([name,rows])=>[name,{count:rows.length,alsoFailsChrome:rows.filter(r=>r.baselineStatus===1).length,rows}]))};
}),null,2));
