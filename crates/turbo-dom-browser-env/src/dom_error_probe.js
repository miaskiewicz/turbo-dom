JSON.stringify((()=>{
 const run=f=>{try{return ['ok',f()]}catch(e){return ['throw',e.name]}};
 const d=Object.getOwnPropertyDescriptor(globalThis,'DOMError'),ctor=d?.value;
 const a=new ctor('Bad','detail'),b=new ctor(undefined,null);
 return {descriptor:[typeof ctor,d.writable,d.enumerable,d.configurable],name:ctor.name,length:ctor.length,prototype:Object.getOwnPropertyNames(ctor.prototype),zero:run(()=>new ctor()),call:run(()=>ctor('x')),values:[a.name,a.message,b.name,b.message],tag:Object.prototype.toString.call(a),own:Object.keys(a),prototypeDescriptors:['name','message'].map(k=>{const p=Object.getOwnPropertyDescriptor(ctor.prototype,k);return[p.enumerable,p.configurable,typeof p.get,typeof p.set,run(()=>p.get.call({}))]}),symbol:run(()=>new ctor(Symbol())),nulls:run(()=>{const x=new ctor(null,undefined);return[x.name,x.message]}),extra:run(()=>{const x=new ctor('x','y','z');return[x.name,x.message]}),error:a instanceof Error,instance:a instanceof ctor};
})())
