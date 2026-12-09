(async () => {
  'use strict';
  const rows=[];
  const run=(name,fn)=>{try{rows.push([name,'ok',fn()])}catch(e){rows.push([name,e.name])}};
  let calls=0;
  const spoof=Object.create(Path2D.prototype);spoof.toString=()=>{calls++;return 'M0 0L1 1'};
  run('prototype spoof uses string union',()=>{new Path2D(spoof);return calls});
  const path=new Path2D('M0 0L1 1');Object.setPrototypeOf(path,null);
  path.toString=()=>{throw new Error('genuine path must not stringify')};
  run('genuine path with changed prototype',()=>{new Path2D(path);return true});
  run('symbol string conversion',()=>{new Path2D(Symbol('path'));return true});
  const saved=globalThis.String;
  globalThis.String=()=>{throw new Error('page String must not run')};
  try{run('captured conversion',()=>{new Path2D('M0 0L1 1');return true})}finally{globalThis.String=saved}
  return JSON.stringify(rows);
})();
