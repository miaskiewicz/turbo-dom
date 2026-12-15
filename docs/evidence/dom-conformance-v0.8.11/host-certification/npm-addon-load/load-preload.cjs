// Observational only: record Node CommonJS .node loader calls in this process.
const fs=require('node:fs');
const crypto=require('node:crypto');
const Module=require('node:module');
const original=Module._extensions['.node'];
const log=process.env.TURBO_DOM_LOAD_AUDIT_LOG;
if(!log)throw Error('load audit log required');
Module._extensions['.node']=function(mod,filename) {
  const path=fs.realpathSync(filename);
  const hash=()=>crypto.createHash('sha256').update(fs.readFileSync(path)).digest('hex');
  const before=hash();let failure=null;
  try {return Reflect.apply(original,this,[mod,filename]);}
  catch(error) {failure=error.name;throw error;}
  finally {fs.appendFileSync(log,JSON.stringify({pid:process.pid,path,before,after:hash(),failure})+'\n');}
};
