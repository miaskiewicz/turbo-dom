import {performance} from 'node:perf_hooks';
import {createRequire} from 'node:module';
const require=createRequire(import.meta.url),parser=require('/private/tmp/turbo-dom-document-utf16-a43ca62d3-parser.node');
const old=await import('/private/tmp/window-interface-base/src/runtime/index.mjs'),now=await import('/Users/grzegorz/.codex/worktrees/issue-648-events/turbo-dom/src/runtime/index.mjs');old.setParser(parser);now.setParser(parser);
const windows=[old.createEnvironment().window,now.createEnvironment().window],samples=[[],[]];let n=0;
for(let run=0;run<30;run++)for(const i of run%2?[1,0]:[0,1]){const w=windows[i],start=performance.now();for(let j=0;j<300000;j++){n+=(w.Node!==undefined)+(w.document!==undefined)+(w.Event!==undefined)}let d=performance.now()-start;if(run>=6)samples[i].push(d)}for(const x of samples)x.sort((a,b)=>a-b);console.log(JSON.stringify({base:(samples[0][11]+samples[0][12])/2,changed:(samples[1][11]+samples[1][12])/2,n}));
