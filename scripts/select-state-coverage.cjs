const fs=require('node:fs'),path=require('node:path'),cp=require('node:child_process');
const {createInstrumenter}=require('istanbul-lib-instrument');
const root=process.cwd(),dst=fs.mkdtempSync('/private/tmp/select-instrumented-');fs.mkdirSync(dst,{recursive:true});fs.cpSync(root+'/src',dst+'/src',{recursive:true});for(let n of ['pkg','native-collections','native-css','native-promise','turbo-dom-parser.darwin-arm64.node','node_modules']){try{fs.symlinkSync(root+'/'+n,dst+'/'+n)}catch(e){if(e.code!=='EEXIST')throw e}}
for(const n of ['dom.mjs','form-validity.mjs','conformance.mjs']){const f=dst+'/src/runtime/'+n;fs.writeFileSync(f,createInstrumenter({esModules:true,compact:false}).instrumentSync(fs.readFileSync(f,'utf8'),root+'/src/runtime/'+n))}
const src=`import{createEnvironment,Node}from './src/runtime/index.mjs';import{readFileSync,writeFileSync}from 'node:fs';import assert from'node:assert/strict';const probe=eval(readFileSync(${JSON.stringify(root+'/test/fixtures/select-state-probe.js')},'utf8'));const surface=JSON.parse(readFileSync(${JSON.stringify(root+'/harness/dom-wpt/oracles/select-state-chrome158.json')},'utf8')).surface;for(const mode of ['chrome-158','spec']){const expected={...surface};if(mode==='spec'){expected.emptyThenOption=[0,'a',1,false,1];expected.dirtyDefault=[0,'a',1,false,1];}assert.deepEqual(probe(createEnvironment('<body>',{domConformance:mode}).document),expected);}assert.doesNotThrow(()=>new Node().__touch());writeFileSync(${JSON.stringify(dst+'/coverage.json')},JSON.stringify(globalThis.__coverage__));`;

fs.writeFileSync(dst+'/run.mjs',src);cp.execFileSync(process.execPath,[dst+'/run.mjs'],{stdio:'inherit'});
const cov=JSON.parse(fs.readFileSync(dst+'/coverage.json'));const diff=cp.execFileSync('git',['diff',process.argv[2]||'HEAD','--unified=0','--','src/runtime/dom.mjs','src/runtime/form-validity.mjs','src/runtime/conformance.mjs'],{encoding:'utf8'});let file,added={};for(const line of diff.split('\n')){if(line.startsWith('+++ b/')){file=root+'/'+line.slice(6);added[file]=new Set()}const m=line.match(/^@@ .*\+(\d+)(?:,(\d+))? @@/);if(m)for(let i=+m[1];i<+m[1]+(m[2]===undefined?1:+m[2]);i++)added[file].add(i)}
const files=[];
const {createFileCoverage}=require('istanbul-lib-coverage');
for(const [f,v]of Object.entries(cov)){
 const lines=added[f],branches=[],statements=[];if(!lines)continue;
 for(const [id,b]of Object.entries(v.branchMap))if([...lines].some(l=>l>=b.loc.start.line&&l<=b.loc.end.line))branches.push({id,type:b.type,location:b.loc,counts:v.b[id]});
 for(const[id,statement]of Object.entries(v.statementMap))if(lines.has(statement.start.line))statements.push({id,location:statement,count:v.s[id]});
 const uncoveredStatements=statements.filter(s=>!s.count),uncoveredBranches=branches.filter(b=>b.counts.some(x=>!x));
 const counts=createFileCoverage(v).getLineCoverage(),lineCoverage=Object.entries(counts).filter(([line])=>lines.has(+line)).map(([line,count])=>({line:+line,count}));
 files.push({lineCoverage,path:path.relative(root,f),sha256:require('node:crypto').createHash('sha256').update(fs.readFileSync(f)).digest('hex'),changedLines:[...lines],statements,branches,uncoveredStatements,uncoveredBranches});
}
const result={scope:'All added production lines in the three changed modules; branch sites whose source ranges intersect these lines. Istanbul statement and branch instrumentation, no exclusions. This is not a full-module coverage claim.',base:process.argv[2]||'HEAD',scriptSha256:require('node:crypto').createHash('sha256').update(fs.readFileSync(__filename)).digest('hex'),probeSha256:require('node:crypto').createHash('sha256').update(fs.readFileSync(root+'/test/fixtures/select-state-probe.js')).digest('hex'),instrumenterVersion:require('istanbul-lib-instrument/package.json').version,files,rawCoverage:dst+'/coverage.json'};
const out=process.env.SELECT_COVERAGE_OUT||'/private/tmp/select-state-coverage-result.json';fs.writeFileSync(out,JSON.stringify(result,null,2)+'\n');
for(const f of files)console.log(f.path, f.statements.length+' statements',f.branches.length+' branch sites',f.uncoveredStatements.length+' missed statements',f.uncoveredBranches.length+' missed branch sites');
if(files.length!==3||files.some(f=>!f.statements.length||f.lineCoverage.some(line=>!line.count)||f.uncoveredStatements.length||f.uncoveredBranches.length))process.exitCode=1;
