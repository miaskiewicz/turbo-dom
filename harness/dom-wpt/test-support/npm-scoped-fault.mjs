// Test-only faults land on the actual Window at the original fixture boundary.
export function scopedFaultPreload(file,patch){
 const body=patch.replace(/(function\s*(?:[A-Za-z_$][\w$]*)?\s*\([^)]*\)\s*\{)/g,'$1 state.calls++;');
 return `import vm from 'node:vm';import {appendFileSync} from 'node:fs';const state={file:${JSON.stringify(file)},applied:0,calls:0};
const apply=Reflect.apply,run=vm.runInContext,main=vm.runInThisContext;
function install(context,options){if(options?.filename!==${JSON.stringify(file)}||state.applied)return;state.applied++;
const provider=context.document.defaultView;
new Function('window','state','vm',${JSON.stringify('const {Document,Node,Element,CharacterData,TreeWalker,NodeIterator,Range,Event,EventTarget}=window;'+body)})(provider,state,vm);}
vm.runInContext=function(code,context,options){install(context,options);return apply(run,this,[code,context,options]);};
vm.runInThisContext=function(code,options){install(globalThis,options);return apply(main,this,[code,options]);};
process.on('exit',()=>{const line=JSON.stringify(state)+String.fromCharCode(10);process.stderr.write('SCOPED_FAULT_WITNESS '+line);if(process.env.WPT_SCOPED_FAULT_OUTPUT)appendFileSync(process.env.WPT_SCOPED_FAULT_OUTPUT,line);if(state.applied!==1||state.calls<1)process.exitCode=93;});`;
}
