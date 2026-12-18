(function () {
  'use strict';
  const g=globalThis, ns=__tsNs, native=g.__documentStreamNative;
  delete g.__documentStreamNative;
  const define=Object.defineProperty, apply=Reflect.apply, make=ns.makeNativeFunction;
  const StringValue=String, TypeErrorValue=TypeError, Exception=ns.DOMException;
  const EventValue=Event, descriptor=Object.getOwnPropertyDescriptor;
  const own=Object.hasOwn, create=Object.create;
  const seedLocation=ns.seedFrameLocation,seedHostLocation=ns.seedHostLocation;delete ns.seedFrameLocation;delete ns.seedHostLocation;
  const clear=ns.clearDocumentStreamEvents; delete ns.clearDocumentStreamEvents;
  const contextDocument=g.document, previousReady=descriptor(Document.prototype,'readyState');
  const previousGetter=own(previousReady,'get')?previousReady.get:undefined, previousValue=own(previousReady,'value')?previousReady.value:undefined;
  ns.createNativeFrame=function(element){return native('frame',element);};
  ns.isNativeFrameDocument=function(doc){return native('isdocument',doc);};
  ns.seedNativeFrameLocation=function(doc,url){native('seedframe',doc,url);};
  function emit(doc,type,bubbles){const init=create(null);init.bubbles=!!bubbles;native('event',doc===g?contextDocument:doc,new EventValue(type,init),doc===g);}
  native('register',function(operation,doc,value){
    if(operation==='seedLocation'){if(seedLocation)seedLocation(value);return;}
    if(operation==='seedHostLocation')return seedHostLocation?seedHostLocation(value):false;
    if(operation==='registerReady'){return prepareReady(doc);}
    if(operation==='clear'){clear(doc,value);return;}
    if(!native('phase',doc,value,2))return;
    emit(doc,'readystatechange');
    if(!native('phase',doc,value,2))return;
    emit(doc,'DOMContentLoaded',true);
    if(!native('phase',doc,value,0))return;
    emit(doc,'readystatechange');
    if(doc===contextDocument&&native('phase',doc,value,0))emit(g,'load');
  });
  function prepareReady(doc){
    const record=descriptor(doc,'readyState');
    if(!record)return true;
    if(!record.configurable)return false;
    const getter=own(record,'get')?record.get:undefined, setter=own(record,'set')?record.set:undefined;
    let stored=own(record,'value')?record.value:undefined;
    const get=make(function(){
      const phase=native('ready',this);
      return phase===undefined?(getter?apply(getter,this,[]):stored):phase;
    },'get readyState',0);
    const set=setter||(own(record,'writable')&&record.writable?function(value){stored=value;}:undefined);
    define(doc,'readyState',{__proto__:null,get,set,configurable:record.configurable,enumerable:record.enumerable});
    return true;
  }
  function write(doc,args,newline){
    native('check',doc);
    let text='',allTrusted=true;
    for(let i=0;i<args.length;i++){
      const value=args[i];
      if(typeof value==='symbol')throw new TypeErrorValue("Failed to execute 'write' on 'Document': Cannot convert a Symbol value to a string");
      const trusted=native('trusted',doc,value);
      if(trusted===undefined){allTrusted=false;text+=StringValue(value);}else text+=trusted;
    }
    native('write',doc,text,allTrusted,newline);
  }
  function open(doc,args){
    native('check',doc);
    if(args.length>=3)throw new Exception('The window-opening document.open overload is not supported','NotSupportedError');
    // Web IDL converts even the two ignored HTML-stream arguments before open.
    for(let i=0;i<args.length;i++){
      if(typeof args[i]==='symbol')throw new TypeErrorValue("Failed to execute 'open' on 'Document': Cannot convert a Symbol value to a string");
      StringValue(args[i]);
    }
    return native('open',doc);
  }
  const methods={
    open(){return open(this,arguments);},
    write(){write(this,arguments,false);},
    writeln(){write(this,arguments,true);},
    close(){native('check',this);native('close',this);},
  };
  for(const name of ['open','write','writeln','close']){
    define(Document.prototype,name,{__proto__:null,value:make(methods[name],name,0),writable:true,configurable:true,enumerable:true});
    if(Object.hasOwn(contextDocument,name))delete contextDocument[name];
  }
  define(Document.prototype,'readyState',{__proto__:null,get:make(function(){const value=native('ready',this);return value===undefined?(previousGetter?apply(previousGetter,this,[]):previousValue):value;},'get readyState',0),configurable:true,enumerable:true});
})();
