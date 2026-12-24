(() => {
  const rows=[];
  function run(name, make){
    let reads=0;
    try{
      const {input, change}=make();
      const value=new TextDecoder('utf-8',{fatal:true}).decode(input,{get stream(){reads++;if(change)change();return false}});
      rows.push({name,value,reads});
    }catch(error){rows.push({name,error:error.name,reads})}
  }
  run('undefined',()=>({input:undefined}));
  run('null',()=>({input:null}));
  run('plain object',()=>({input:{}}));
  run('proxy view',()=>({input:new Proxy(Uint8Array.of(65),{})}));
  run('array buffer',()=>({input:Uint8Array.of(65,66).buffer}));
  run('view offset',()=>({input:Uint8Array.of(0,65,66,0).subarray(1,3)}));
  run('data view',()=>({input:new DataView(Uint8Array.of(0,65,66,0).buffer,1,2)}));
  for(const kind of ['buffer','typed','data'])run('detached '+kind,()=>{
    const buffer=new ArrayBuffer(2);
    const input=kind==='buffer'?buffer:kind==='typed'?new Uint8Array(buffer):new DataView(buffer);
    buffer.transfer();return {input};
  });
  run('detach in stream getter',()=>{
    const input=Uint8Array.of(65,66).buffer;
    return {input,change(){input.transfer()}};
  });
  run('grow buffer in stream getter',()=>{
    const input=new ArrayBuffer(2,{maxByteLength:4});new Uint8Array(input).set([65,66]);
    return {input,change(){input.resize(4);new Uint8Array(input).set([67,68],2)}};
  });
  run('shrink tracking view in stream getter',()=>{
    const buffer=new ArrayBuffer(4,{maxByteLength:8});const input=new Uint8Array(buffer);input.set([65,66,67,68]);
    return {input,change(){buffer.resize(2)}};
  });
  run('out of bounds data view',()=>{
    const buffer=new ArrayBuffer(4,{maxByteLength:8}),input=new DataView(buffer,1,2);buffer.resize(1);return {input};
  });
  for(const growable of [false,true])for(const view of ['buffer','typed','data'])run((growable?'growable':'fixed')+' shared '+view,()=>{
    const buffer=growable?new SharedArrayBuffer(2,{maxByteLength:4}):new SharedArrayBuffer(2);
    new Uint8Array(buffer).set([65,66]);
    return {input:view==='buffer'?buffer:view==='typed'?new Uint8Array(buffer):new DataView(buffer)};
  });
  return JSON.stringify(rows);
})()
