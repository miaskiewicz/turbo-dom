(function(){
  'use strict';
  const g=globalThis,ns=__tsNs,specMode=ns.domSpecMode,native=g.__windowListenerNative;delete g.__windowListenerNative;
  const make=ns.makeNativeFunction,apply=Reflect.apply,create=Object.create,StringValue=String,ErrorType=TypeError,define=Object.defineProperty,getPrototype=Object.getPrototypeOf,setPrototype=Object.setPrototypeOf,objectFreeze=Object.freeze;
  const Exception=__tsNs.DOMException,NumberValue=Number,weakGet=WeakMap.prototype.get,weakSet=WeakMap.prototype.set,weakHas=WeakMap.prototype.has;
  // Legacy window.event follows the listener's realm and is replaceable by assignment.
  define(g,'event',{configurable:true,enumerable:true,
    get:make(function(){if(!native('windowEventBrand',this))throw new ErrorType('Illegal invocation');return native('windowEvent',this)},'get event',0),
    set:make(function(value){if(!native('windowEventBrand',this))throw new ErrorType('Illegal invocation');define(this,'event',{value,writable:true,configurable:true,enumerable:true})},'set event',1)});
  const oldHost=g.__captureHostEventDispatch,BaseTarget=g.EventTarget,NodeConstructor=g.Node,EventType=g.Event,document=g.document;
  const ownIndex=(value,index,item)=>define(value,index,{__proto__:null,value:item,writable:true,configurable:true,enumerable:true});
  const push=(value,item)=>{ownIndex(value,value.length,item);return value.length;};
  const slice=value=>{const result=[];for(let index=0;index<value.length;index++)ownIndex(result,index,value[index]);return result;};
  const some=(value,test)=>{for(let index=0;index<value.length;index++)if(test(value[index]))return true;return false;};
  const indexOf=(value,item)=>{for(let index=0;index<value.length;index++)if(value[index]===item)return index;return -1;};
  const splice=(value,index)=>{for(let at=index;at+1<value.length;at++)ownIndex(value,at,value[at+1]);delete value[value.length-1];value.length--;};
  const NativeTarget=make(class EventTarget extends BaseTarget{constructor(){super();native('targetSet',this,{__proto__:null,listeners:[],handlers:create(null),parent:null})}},'EventTarget',0,true,true);
  NativeTarget.prototype=BaseTarget.prototype;define(NativeTarget.prototype,'constructor',{value:NativeTarget,writable:true,configurable:true});define(NativeTarget,'prototype',{writable:false});define(g,'EventTarget',{value:NativeTarget,writable:true,configurable:true});ns.eventTargetConstructor=NativeTarget;
  // An engine object that is an EventTarget without being constructed as one (html_media.js's
  // TextTrackList, a named object for its indexed tracks).
  ns.makeEventTarget=object=>{native('targetSet',object,{__proto__:null,listeners:[],handlers:create(null),parent:null});return object;};
  // turbo-dom#381: embedder-settable parent hook on a non-Node EventTarget. `fn(target)` returns
  // the next ancestor (or null/undefined to stop). Chain walks are capped at 100 hops.
  ns.setEventTargetParent=(target,fn)=>{const state=native('targetGet',target);if(!state)throw new ErrorType('Illegal invocation');if(fn!=null&&typeof fn!=='function')throw new ErrorType('parent must be a function');state.parent=fn==null?null:fn;};
  // Node was projected before the listener-backed constructor replaced EventTarget.
  // Keep its constructor inheritance aligned without replacing its instance prototype.
  if(getPrototype(NodeConstructor)===BaseTarget)setPrototype(NodeConstructor,NativeTarget);
  const readEvent=event=>{const state=native('event',event);if(!state)throw new ErrorType('Argument must be an Event');return state;};
  const method=(object,name,fn,length)=>define(object,name,{value:make(fn,name,length),writable:true,configurable:true,enumerable:true});
  const getter=(object,name,fn)=>define(object,name,{get:make(fn,'get '+name,0),configurable:true,enumerable:true});
  const string=value=>{if(typeof value==='symbol')throw new ErrorType('Cannot convert a Symbol to a string');return StringValue(value);};
  if(!Object.getOwnPropertyDescriptor(g.ErrorEvent.prototype,'message')?.get){
    const states=new WeakMap(),read=states.get.bind(states),write=states.set.bind(states);
    const fields=['message','filename','lineno','colno','error'];
    class ErrorImplementation extends EventType{
      constructor(type,init={}){if(!arguments.length)throw new ErrorType('ErrorEvent requires a type');super(type,init);init=init??{};const colno=(+init.colno)>>>0,error=init.error??null,rawFilename=init.filename,filename=rawFilename===undefined?'':string(rawFilename),lineno=(+init.lineno)>>>0,rawMessage=init.message,message=rawMessage===undefined?'':string(rawMessage);write(this,{message,filename,lineno,colno,error});}
    }
    const ErrorCtor=make(ErrorImplementation,'ErrorEvent',1,true,true);ErrorCtor.prototype=ErrorImplementation.prototype;define(ErrorCtor.prototype,'constructor',{value:ErrorCtor,writable:true,configurable:true});define(ErrorCtor,'prototype',{writable:false});define(ErrorCtor.prototype,Symbol.toStringTag,{value:'ErrorEvent',configurable:true});
    for(const name of fields)getter(ErrorCtor.prototype,name,function(){const state=read(this);if(!state)throw new ErrorType('Illegal invocation');return state[name];});
    define(g,'ErrorEvent',{value:ErrorCtor,writable:true,configurable:true});
  }
  let signalGetter=Object.getOwnPropertyDescriptor(g.AbortSignal.prototype,'aborted')?.get;
  let abortListenerChanged=()=>{},abortSubscription=()=>false;
  // Preserve an embedding runtime's genuine implementation. The standalone DOM
  // supplies a real abort primitive instead of its old empty constructor shells.
  if(!signalGetter){
    const Signal=make(function(){throw new ErrorType('Illegal constructor');},'AbortSignal',0,true,true);
    Object.setPrototypeOf(Signal.prototype,BaseTarget.prototype);Object.setPrototypeOf(Signal,NativeTarget);define(Signal.prototype,Symbol.toStringTag,{value:'AbortSignal',configurable:true});define(Signal,'prototype',{writable:false});
    const read=signal=>{const record=native('signalGet',signal);if(!record)throw new ErrorType('Illegal invocation');return record;};
    getter(Signal.prototype,'aborted',function(){return read(this).aborted;});getter(Signal.prototype,'reason',function(){return read(this).reason;});
    define(Signal.prototype,'onabort',{configurable:true,enumerable:true,get:make(function(){read(this);return targetRecord(this).handlers.abort?.callback??null},'get onabort',0),set:make(function(value){read(this);targetHandler(this,'abort',value)},'set onabort',1)});
    method(Signal.prototype,'throwIfAborted',function(){const record=read(this);if(record.aborted)throw record.reason;},0);
    const Controller=make(function(){const signal=new NativeTarget();setPrototype(signal,Signal.prototype);native('signalSet',signal,{aborted:false,reason:undefined});native('controllerSet',this,{signal});},'AbortController',0,true,true);
    const controller=receiver=>{const record=native('controllerGet',receiver);if(!record)throw new ErrorType('Illegal invocation');return record;};
    getter(Controller.prototype,'signal',function(){return controller(this).signal;});
    const weakDeref=WeakRef.prototype.deref,WeakRefValue=WeakRef,SetValue=Set,setAdd=Set.prototype.add,setDelete=Set.prototype.delete,setHas=Set.prototype.has;
    function updateRetention(signal,state,active){
      if(!state.sources)return;
      for(let index=0;index<state.sources.length;index++){
        const source=apply(weakDeref,state.sources[index],[]);if(!source)continue;
        const sourceState=read(source);if(sourceState.aborted)continue;
        if(active){if(!sourceState.retained)sourceState.retained=new SetValue();apply(setAdd,sourceState.retained,[signal]);}
        else if(sourceState.retained)apply(setDelete,sourceState.retained,[signal]);
      }
    }
    abortListenerChanged=(signal,target)=>{
      const state=native('signalGet',signal);if(!state||state.aborted||!state.sources)return;
      updateRetention(signal,state,!!state.algorithms?.length||some(target.listeners,item=>!item.removed&&item.type==='abort'));
    };
    abortSubscription=(signal,hook,subscribe)=>{
      const state=native('signalGet',signal);if(!state)return false;
      if(subscribe){
        if(state.aborted){apply(hook,undefined,[]);return true;}
        if(!state.algorithms)state.algorithms=[];push(state.algorithms,hook);
      }else if(state.algorithms){const at=indexOf(state.algorithms,hook);if(at>=0)splice(state.algorithms,at);}
      abortListenerChanged(signal,targetRecord(signal));return true;
    };
    function abortSignal(signal,reason){
      const first=read(signal);if(first.aborted)return;
      if(reason===undefined)reason=new Exception('signal is aborted without reason','AbortError');
      const pending=[signal];first.aborted=true;first.reason=reason;
      for(let index=0;index<pending.length;index++){
        const record=read(pending[index]),links=record.dependents;
        if(!links)continue;
        record.dependents=null;record.retained=null;
        for(let at=0;at<links.length;at++){
          const dependent=apply(weakDeref,links[at],[]);if(!dependent)continue;
          const state=read(dependent);if(state.aborted)continue;
          updateRetention(dependent,state,false);state.aborted=true;state.reason=reason;push(pending,dependent);
        }
      }
      for(let index=0;index<pending.length;index++){
        const state=read(pending[index]),algorithms=state.algorithms;state.algorithms=null;
        if(algorithms)for(let at=0;at<algorithms.length;at++)apply(algorithms[at],undefined,[]);
      }
      for(let index=0;index<pending.length;index++)dispatchTarget(new EventType('abort'),pending[index],true);
    }
    method(Controller.prototype,'abort',function(reason){abortSignal(controller(this).signal,reason);},0);
    ns.abortAny=function(signals){
      if(arguments.length===0||signals==null)throw new ErrorType('AbortSignal.any requires a sequence');
      const inputs=[];for(const signal of signals){read(signal);push(inputs,signal);}
      const dependent=new Controller().signal,record=read(dependent);
      for(let index=0;index<inputs.length;index++){
        const state=read(inputs[index]);if(state.aborted){record.aborted=true;record.reason=state.reason;return dependent;}
      }
      const sources=[],seen=new SetValue();
      for(let index=0;index<inputs.length;index++){
        const input=inputs[index],state=read(input);
        if(state.sources){
          for(let at=0;at<state.sources.length;at++){
            const source=apply(weakDeref,state.sources[at],[]);
            if(source&&!apply(setHas,seen,[source])){apply(setAdd,seen,[source]);push(sources,source);}
          }
        }else if(!apply(setHas,seen,[input])){apply(setAdd,seen,[input]);push(sources,input);}
      }
      record.sources=[];
      for(let index=0;index<sources.length;index++){
        const source=sources[index],state=read(source);if(!state.dependents)state.dependents=[];
        if(state.dependents.length >= (state.dependentLimit||32)){
          const live=[];for(let at=0;at<state.dependents.length;at++)if(apply(weakDeref,state.dependents[at],[]))push(live,state.dependents[at]);
          state.dependents=live;state.dependentLimit=live.length*2+32;
        }
        push(state.dependents,new WeakRefValue(dependent));push(record.sources,new WeakRefValue(source));
      }
      return dependent;
    };
    define(Controller.prototype,Symbol.toStringTag,{value:'AbortController',configurable:true});define(Controller,'prototype',{writable:false});
    method(Signal,'abort',function(reason){const controller=new Controller();controller.abort(reason);return controller.signal;},0);
    define(g,'AbortSignal',{value:Signal,writable:true,configurable:true});define(g,'AbortController',{value:Controller,writable:true,configurable:true});
    signalGetter=Object.getOwnPropertyDescriptor(Signal.prototype,'aborted').get;
  }
  const localAborted=signal=>apply(signalGetter,signal,[]);
  const aborted=signal=>{const value=native("aborted",signal);if(typeof value!=="boolean")throw new ErrorType("Signal must be an AbortSignal");return value;};
  let signalAdd=g.AbortSignal.prototype.addEventListener,signalRemove=g.AbortSignal.prototype.removeEventListener;
  g.__captureWindowEventInterfaces=interfaces=>{const signal=interfaces.AbortSignal;if(signal&&typeof signal[0]==='function'){signalGetter=signal[0];signalAdd=signal[1];signalRemove=signal[2];}};
  // Reads an options dictionary (or the legacy capture boolean) into a listener record.
  function readOptions(record,options,remove){
    if(options!=null&&(typeof options==='object'||typeof options==='function')){
      record.capture=!!options.capture;
      if(!remove){record.once=!!options.once;const value=options.passive;if(value!==undefined)record.passive=!!value;let signal=options.signal;if(signal===undefined)signal=null;else aborted(signal);record.signal=signal;}
    }else record.capture=!!options;
  }
  function flatten(type,callback,options,remove=false,passiveDefault=false){
    type=string(type);
    if(callback!=null&&typeof callback!=='function'&&typeof callback!=='object')throw new ErrorType('Listener must be an object');
    const record={__proto__:null,type,callback:callback??null,capture:false,once:false,passive:passiveDefault&&(type==='touchstart'||type==='touchmove'||type==='wheel'||type==='mousewheel'),signal:null,removed:false,abortHook:null};
    readOptions(record,options,remove);
    return record;
  }
  ns.eventTargetNativeBrand=receiver=>!!native('targetGet',receiver);
  function targetRecord(receiver){const record=native('targetGet',receiver);if(!record)throw new ErrorType('Illegal invocation');return record;}
  function targetRemove(target,state,record){record.removed=true;const index=indexOf(state.listeners,record);if(index>=0)splice(state.listeners,index);if(record.signal&&record.abortHook)native('subscription',record.signal,record.abortHook,false);if(record.type==='abort')abortListenerChanged(target,state);native('targetChanged',target);}
  function targetHandler(target,type,value){const state=targetRecord(target);value=typeof value==='function'?value:null;const previous=state.handlers[type];if(previous){if(value===null){targetRemove(target,state,previous);delete state.handlers[type];}else previous.callback=value;}else if(value){const record={__proto__:null,type,callback:value,capture:false,once:false,passive:false,signal:null,removed:false,handler:true};state.handlers[type]=record;push(state.listeners,record);if(type==='abort')abortListenerChanged(target,state);native('targetChanged',target);}}
  ns.messagePortHandler=(target,type,value,set)=>{if(set)targetHandler(target,type,value);return targetRecord(target).handlers[type]?.callback??null;};
  if(typeof g.performance==='undefined'){
    const PerformanceType=make(function Performance(){throw new ErrorType('Illegal constructor');},'Performance',0,true,true);
    setPrototype(PerformanceType.prototype,NativeTarget.prototype);setPrototype(PerformanceType,NativeTarget);
    define(PerformanceType.prototype,Symbol.toStringTag,{value:'Performance',configurable:true});
    const performanceObject=new NativeTarget();setPrototype(performanceObject,PerformanceType.prototype);
    const check=receiver=>{if(receiver!==performanceObject)throw new ErrorType('Illegal invocation');};
    const origin=native('performanceTimeOrigin');
    method(PerformanceType.prototype,'now',function(){check(this);return native('performanceNow');},0);
    getter(PerformanceType.prototype,'timeOrigin',function(){check(this);return origin;});
    define(g,'Performance',{value:PerformanceType,writable:true,configurable:true});
    native('windowPerformanceSet',g,performanceObject);
    const receiver=value=>{const target=value==null?g:value;if(!native('windowEventBrand',target))throw new ErrorType('Illegal invocation');return target;};
    define(g,'performance',{enumerable:true,configurable:true,
      get:make(function(){return native('windowPerformance',receiver(this));},'get performance',0),
      set:make(function(value){define(receiver(this),'performance',{value,writable:true,enumerable:true,configurable:true});},'set performance',1)});
  }
  for(const name of ['FileReader','XMLHttpRequest'])if(typeof g[name]==='undefined'){
    const Implementation=class extends NativeTarget{};
    const Constructor=make(Implementation,name,0,true,true);Constructor.prototype=Implementation.prototype;
    define(Constructor.prototype,'constructor',{value:Constructor,writable:true,configurable:true});define(Constructor,'prototype',{writable:false});
    define(Constructor.prototype,Symbol.toStringTag,{value:name,configurable:true});
    for(const type of ['loadstart','progress','abort','error','load','timeout','loadend','readystatechange'])define(Constructor.prototype,'on'+type,{enumerable:true,configurable:true,get:make(function(){return targetRecord(this).handlers[type]?.callback??null},'get on'+type,0),set:make(function(value){targetHandler(this,type,value)},'set on'+type,1)});
    define(g,name,{value:Constructor,writable:true,configurable:true});
  }
  if(typeof g.BeforeUnloadEvent!=='function'||!EventType.prototype.isPrototypeOf(g.BeforeUnloadEvent.prototype)){
    const values=new WeakMap();
    class BeforeUnloadImplementation extends EventType{constructor(type){super(type);values.set(this,'');}}
    const Constructor=make(function BeforeUnloadEvent(){throw new ErrorType('Illegal constructor');},'BeforeUnloadEvent',0,true,true);
    Constructor.prototype=BeforeUnloadImplementation.prototype;setPrototype(Constructor,EventType);
    define(Constructor.prototype,'constructor',{value:Constructor,writable:true,configurable:true});define(Constructor,'prototype',{writable:false});
    define(Constructor.prototype,Symbol.toStringTag,{value:'BeforeUnloadEvent',configurable:true});
    define(Constructor.prototype,'returnValue',{enumerable:true,configurable:true,get:make(function(){if(!values.has(this))throw new ErrorType('Illegal invocation');return values.get(this);},'get returnValue',0),set:make(function(value){if(!values.has(this))throw new ErrorType('Illegal invocation');values.set(this,string(value));},'set returnValue',1)});
    define(g,'BeforeUnloadEvent',{value:Constructor,writable:true,configurable:true});
    ns.constructLegacyEvent=name=>name==='BeforeUnloadEvent'?new BeforeUnloadImplementation(''):null;
  }
  for(const name of ['DeviceMotionEvent','DeviceOrientationEvent'])if(typeof g[name]!=='function'||!EventType.prototype.isPrototypeOf(g[name].prototype)){
    const values=new WeakMap(),fields=name==='DeviceMotionEvent'?['acceleration','accelerationIncludingGravity','rotationRate','interval']:['alpha','beta','gamma','absolute'];
    const Implementation=class extends EventType{constructor(type,init={}){if(!arguments.length)throw new ErrorType('Event type required');super(type,init);init??={};const record=create(null);for(let index=0;index<fields.length;index++){const field=fields[index],value=init[field];record[field]=field==='absolute'?!!value:field==='interval'?NumberValue(value??0):value??null;}apply(weakSet,values,[this,record]);}};
    const Constructor=make(Implementation,name,1,true,true);Constructor.prototype=Implementation.prototype;setPrototype(Constructor,EventType);
    define(Constructor.prototype,'constructor',{value:Constructor,writable:true,configurable:true});define(Constructor,'prototype',{writable:false});define(Constructor.prototype,Symbol.toStringTag,{value:name,configurable:true});
    for(const field of fields)getter(Constructor.prototype,field,function(){const record=apply(weakGet,values,[this]);if(!record)throw new ErrorType('Illegal invocation');return record[field];});
    define(g,name,{value:Constructor,writable:true,configurable:true});
  }
  if(typeof g.StorageEvent!=='function'||!EventType.prototype.isPrototypeOf(g.StorageEvent.prototype)){
    const values=new WeakMap(),initEvent=EventType.prototype.initEvent;
    const nullable=value=>value==null?null:string(value);
    const fields=(key,oldValue,newValue,url,storageArea)=>({key:nullable(key),oldValue:nullable(oldValue),newValue:nullable(newValue),url:string(url??''),storageArea:storageArea??null});
    class StorageImplementation extends EventType{constructor(type,init={}){if(!arguments.length)throw new ErrorType('Event type required');super(type,init);init??={};apply(weakSet,values,[this,fields(init.key,init.oldValue,init.newValue,init.url,init.storageArea)]);}}
    const Constructor=make(StorageImplementation,'StorageEvent',1,true,true);Constructor.prototype=StorageImplementation.prototype;setPrototype(Constructor,EventType);
    define(Constructor.prototype,'constructor',{value:Constructor,writable:true,configurable:true});define(Constructor,'prototype',{writable:false});define(Constructor.prototype,Symbol.toStringTag,{value:'StorageEvent',configurable:true});
    for(const field of ['key','oldValue','newValue','url','storageArea'])getter(Constructor.prototype,field,function(){const state=apply(weakGet,values,[this]);if(!state)throw new ErrorType('Illegal invocation');return state[field];});
    method(Constructor.prototype,'initStorageEvent',function(type,bubbles=false,cancelable=false,key=null,oldValue=null,newValue=null,url='',storageArea=null){if(!apply(weakHas,values,[this]))throw new ErrorType('Illegal invocation');if(!arguments.length)throw new ErrorType('Event type required');if(readEvent(this).dispatching)return;apply(initEvent,this,[type,bubbles,cancelable]);apply(weakSet,values,[this,fields(key,oldValue,newValue,url,storageArea)]);},1);
    define(g,'StorageEvent',{value:Constructor,writable:true,configurable:true});
  }
  if(typeof g.TextEvent!=='function'||!EventType.prototype.isPrototypeOf(g.TextEvent.prototype)){
    const values=new WeakMap(),Base=g.UIEvent,initUIEvent=Base.prototype.initUIEvent,previous=ns.constructLegacyEvent;
    class TextImplementation extends Base{constructor(type){super(type);values.set(this,'');}}
    const Constructor=make(function TextEvent(){throw new ErrorType('Illegal constructor');},'TextEvent',0,true,true);Constructor.prototype=TextImplementation.prototype;setPrototype(Constructor,Base);
    define(Constructor.prototype,'constructor',{value:Constructor,writable:true,configurable:true});define(Constructor,'prototype',{writable:false});define(Constructor.prototype,Symbol.toStringTag,{value:'TextEvent',configurable:true});
    getter(Constructor.prototype,'data',function(){if(!values.has(this))throw new ErrorType('Illegal invocation');return values.get(this);});
    method(Constructor.prototype,'initTextEvent',function(type,bubbles=false,cancelable=false,view=null,data=''){if(!values.has(this))throw new ErrorType('Illegal invocation');if(!arguments.length)throw new ErrorType('Event type required');if(readEvent(this).dispatching)return;apply(initUIEvent,this,[type,bubbles,cancelable,view,0]);values.set(this,string(data));},1);
    define(g,'TextEvent',{value:Constructor,writable:true,configurable:true});
    ns.constructLegacyEvent=name=>name==='TextEvent'?new TextImplementation(''):previous?previous(name):null;
  }
  function targetListen(type,callback,options){const state=targetRecord(this);if(arguments.length<2)throw new ErrorType('addEventListener requires 2 arguments');const record=flatten(type,callback,options);if(record.callback===null||record.signal&&aborted(record.signal))return;if(record.type==='unload'&&!native('windowUnloadAllowed',this))return;if(some(state.listeners,item=>!item.handler&&!item.removed&&item.type===record.type&&item.callback===record.callback&&item.capture===record.capture))return;record.removed=false;push(state.listeners,record);if(record.type==='abort')abortListenerChanged(this,state);if(record.signal){const target=this;record.abortHook=()=>targetRemove(target,state,record);native('subscription',record.signal,record.abortHook,true);}native('targetChanged',this);}
  function targetUnlisten(type,callback,options){const state=targetRecord(this);if(arguments.length<2)throw new ErrorType('removeEventListener requires 2 arguments');const wanted=flatten(type,callback,options,true);for(let index=0,list=slice(state.listeners);index<list.length;index++){const record=list[index];if(!record.handler&&!record.removed&&record.type===wanted.type&&record.callback===wanted.callback&&record.capture===wanted.capture)targetRemove(this,state,record);}}
  // turbo-dom#381: build the dispatch path by walking the embedder-set parent hook up the chain
  // (`request -> tx -> db` for IDB). Each hop reads its own target record; a missing or null
  // parent stops the walk.
  //
  // R1 expert H1: Chrome has no cap on the chain's depth. The pre-R1 limit of 100 silently
  // truncated deeper legitimate chains, so a bubble listener past hop 100 never fired. The cap
  // is now 10 000 and a chain that exceeds it throws a loud TypeError instead of silently
  // dropping ancestors (an adversarial infinite chain would otherwise DoS the dispatch).
  function collectPath(target,state){
    const path=[target];let node=target,hop=state.parent;
    while(hop){
      if(path.length>=10000)throw new ErrorType('EventTarget parent chain exceeded 10000 hops (runaway chain)');
      const next=hop(node);if(next==null)break;
      const record=native('targetGet',next);if(!record)break;
      push(path,next);node=next;hop=record.parent;
    }
    return path;
  }
  // Any listener for `type` on any level of `path`? Used by the listener-less fast-skip.
  function anyPathListener(path,type){
    for(let i=0;i<path.length;i++){const s=native('targetGet',path[i]);if(!s)continue;const list=s.listeners;for(let j=0;j<list.length;j++){const l=list[j];if(!l.removed&&l.type===type)return true;}}
    return false;
  }
  // Per-listener microtask drain is the OUTERMOST dispatch's job only.
  // The HTML spec's "clean up after running a callback" checkpoints
  // microtasks only when the realm is at the top of the script
  // settings stack — a page-script dispatch (`dispatchEvent`,
  // `AbortController.abort()`) that runs INSIDE another listener is
  // nested and never checkpoints between its own listeners. Chrome 156
  // matches: the surf abort_signal_any probe's `timeoutNestedAbort`
  // records `inner, after-inner, inner-microtask` — the inner
  // listener's microtask fires only after its outer continuation
  // (turbo-dom#456).
  //
  // `listenerDepth` tracks how deeply this dispatch is reentered;
  // `afterListener` decrements it and drains microtasks only when the
  // current listener call was the outermost one. Keeping the check in a
  // helper keeps the hot `invokeAt` / `invoke` loops at cc <= 15.
  //
  // turbo-dom#484: the drain also gates on `hostDispatchDepth > 0` — i.e.
  // the outermost `dispatchTarget` on the stack was fired by the engine
  // (routed through `__captureHostEventDispatch`), not by page script.
  // #382's "clean up after running a callback" checkpoint models Chrome's
  // HTML spec behaviour: the checkpoint runs when the realm is at the top
  // of the script settings stack — i.e. an engine-fired event where
  // between-listener calls return the stack to pure-engine. A page-script
  // `target.dispatchEvent(...)` or `controller.abort()` (which calls
  // `dispatchTarget('abort', signal, true)` internally — host=true sets
  // isTrusted but the call originates from JS) leaves active script on
  // the stack, so Chrome never checkpoints between its listeners (surf
  // abort-bridge oracle `official_abort_bridge_keeps_chrome_state_and_
  // unadapted_reaction_order`: the `signal` listener's queued microtask
  // fires AFTER the `dependent` listener in the same dispatch, not
  // between them).
  //
  // turbo-dom#484 regression (timer path): `hostDispatchDepth > 0` alone is
  // not enough. V8-native `AbortSignal.timeout` fires its abort reaction from
  // an engine-task entry whose C++ path never calls `__captureHostEventDispatch`
  // (surf's `__runLocalTimers` / V8's native timer runner), yet Chrome 156
  // DOES checkpoint microtasks between its listeners (the realm is at the top
  // of the script settings stack — no page JS called in). The embedding needs
  // a second seam to mark engine-task boundaries: `globalThis.__engineTaskScope(fn)`
  // (below) bumps `engineTaskDepth` around `fn` so the drain also fires inside
  // that bracket. Surf's abort-bridge oracle stays green because
  // `controller.abort()` is page-script (no scope, no bracket). Surf
  // `abort_signal_any_and_timeout_match_chrome156` goes green because the
  // timer runner wraps `__timerApply` with the new scope.
  let listenerDepth=0,hostDispatchDepth=0,engineTaskDepth=0;
  function afterListener(record){record.passive=false;if(--listenerDepth===0&&(hostDispatchDepth>0||engineTaskDepth>0))drainMicrotasksAcrossDispatch(record);}
  // Review R2 V8 M3: the per-listener microtask drain (R1 M3 / turbo-dom#382)
  // runs INSIDE dispatchTarget's try/finally while record.dispatching stays
  // true, so a microtask that synchronously re-dispatches the same event
  // would see `dispatching=true` on the shared record and throw
  // InvalidStateError — Chrome 156's dispatch flag is per-dispatch and
  // allows the re-dispatch (Chrome 156 probe:
  // `scripts/microtask-redispatch-chrome-control.mjs` records
  // `count=2, error=null`). Save every dispatch-scoped field, clear
  // dispatching for the drain, drain, then restore. A microtask's own
  // dispatch runs in its scope; the outer dispatch resumes unchanged.
  //
  // Review R3 H1: `stop` and `stopImmediate` are dispatch-scoped too —
  // dispatchTarget's outer finally unconditionally resets them, so a
  // nested re-dispatch's finally would otherwise wipe an outer
  // listener's `stopPropagation()`. Save and restore both, so the outer
  // dispatch's stop-propagation state survives the drain window. The
  // inner dispatch still sees its own fresh `stop`/`stopImmediate`
  // (restored to the saved values once the inner dispatch's finally has
  // reset them — which is its right: a re-dispatched event's stopping
  // state is its own, not the outer's).
  //
  // Review R4 H1: the save-set alone is not enough — the drain must also
  // CLEAR `stop`/`stopImmediate` BEFORE the checkpoint so a nested
  // re-dispatch (from a microtask) starts fresh. `dispatchTarget`'s entry
  // writes `dispatching` / `trusted` / `target` / `currentTarget` /
  // `eventPhase` / `path` but not `stop` / `stopImmediate`; it relies on
  // the previous dispatch's finally to have reset them. Without the
  // clear, an inner `dispatchMulti` enters with the outer's
  // `record.stop = true` and bails on its capture loop's first
  // `if (record.stop || record.stopImmediate) return;` — AT_TARGET and
  // bubble never run either, because `dispatchMulti` returns from the
  // capture loop, not per-phase.
  //
  // Review R4 H2: `record.trusted` is dispatch-scoped too —
  // `dispatchTarget`'s entry writes it from the `host` parameter but no
  // finally restores it. A trusted outer whose microtask re-dispatches
  // the same event (non-host) therefore flips the shared record's
  // `trusted` to false and leaves it false; the outer's subsequent
  // bubble listeners see `event.isTrusted === false`. Save `trusted`
  // alongside stop/stopImmediate. (No pre-checkpoint clear needed: the
  // inner's own `dispatchTarget` entry overwrites it anyway.)
  //
  // turbo-dom#450: `record.defaultPrevented` leaks the same way. A
  // microtask whose inner listener calls `event.preventDefault()`
  // mutates the shared record's `defaultPrevented = true`; the inner
  // `dispatchTarget`'s finally resets `stop` / `stopImmediate` /
  // `passive` but NOT `defaultPrevented` (it is spec-correct that
  // preventDefault persists on the event, so dispatchTarget cannot
  // clear it). The outer's `return !record.defaultPrevented` then
  // falsely reports canceled even though no outer listener cancelled.
  //
  // Chrome 156 control
  // (`event_defaultprevented_chrome156.json`.listenerQueuesMicrotask):
  // outerReturn=true, innerReturn=false — the outer dispatch's return
  // value is independent of the inner's preventDefault because Chrome
  // runs the microtask AFTER the outer dispatch completes (it does not
  // checkpoint microtasks between the outer's listeners when the
  // dispatch is issued from user script). Add `defaultPrevented` to
  // the save-set so turbo-dom matches that outer-return independence
  // while the drain window itself remains per-listener for the
  // #382 host-dispatch contract. (No pre-checkpoint clear needed: if
  // the outer DID cancel, its saved value is restored on finally; if
  // it did not, the inner's cancellation is confined to the inner
  // dispatch's own `return !record.defaultPrevented`.)
  function drainMicrotasksAcrossDispatch(record){
    const savedDispatching=record.dispatching;
    const savedCurrent=record.currentTarget;
    const savedPhase=record.eventPhase;
    const savedPath=record.path;
    const savedTarget=record.target;
    const savedStop=record.stop;
    const savedStopImmediate=record.stopImmediate;
    const savedTrusted=record.trusted;
    const savedDefaultPrevented=record.defaultPrevented;
    record.dispatching=false;
    record.stop=false;
    record.stopImmediate=false;
    // #483: a microtask that reads the event (e.g. an awaited Promise resolved from a
    // listener) must see the event as "no longer being dispatched" — Chrome 156 clears
    // currentTarget / eventPhase / path before the checkpoint so reads inside the drain
    // window observe the post-dispatch null/0/[] trio. Restored in the finally.
    record.currentTarget=null;
    record.eventPhase=0;
    record.path=objectFreeze([]);
    try{native('microtaskCheckpoint');}
    finally{
      record.dispatching=savedDispatching;
      record.currentTarget=savedCurrent;
      record.eventPhase=savedPhase;
      record.path=savedPath;
      record.target=savedTarget;
      record.stop=savedStop;
      record.stopImmediate=savedStopImmediate;
      record.trusted=savedTrusted;
      record.defaultPrevented=savedDefaultPrevented;
    }
  }
  // Run every listener of `event` on `level` whose capture flag matches `captureFilter`
  // (null = any, which is AT_TARGET's contract). Per-listener invocation sets
  // currentTarget/eventPhase and scopes `composedPath()` to `[level]` (Chrome 156's IDB
  // contract). Handler records that return false (legacy on* cancel) set defaultPrevented.
  // Whether this listener should be skipped on the current invocation pass.
  function skipListener(listener,record,captureFilter){
    if(listener.removed||listener.type!==record.type)return true;
    if(captureFilter!==null&&listener.capture!==captureFilter)return true;
    if(listener.signal&&aborted(listener.signal))return true;
    return false;
  }
  function callListener(event,record,listener,level){
    listenerDepth++;
    try{const result=native('call',event,listener.callback,level);if(listener.handler&&result===false&&record.cancelable&&!record.passive)record.defaultPrevented=true;}finally{afterListener(record);}
  }
  function invokeAt(event,record,level,captureFilter,phase){
    const state=native('targetGet',level);if(!state)return;
    record.currentTarget=level;record.eventPhase=phase;record.path=objectFreeze([level]);
    const list=slice(state.listeners);
    for(let index=0;index<list.length;index++){
      const listener=list[index];
      if(record.stopImmediate)break;
      if(skipListener(listener,record,captureFilter))continue;
      if(listener.once)targetRemove(level,state,listener);
      record.passive=listener.passive;
      callListener(event,record,listener,level);
    }
  }
  // DOM-DEVIATION:standalone-eventtarget-order: pinned Chrome runs target listeners in registration order.
  // Single-target fast path (no parent hook). Preserved from the pre-#381 implementation: at
  // AT_TARGET both capture and non-capture listeners fire in registration order.
  function dispatchSingle(event,record,target){if(specMode(target,'standalone-eventtarget-order')){invokeAt(event,record,target,true,2);if(!record.stop)invokeAt(event,record,target,false,2);}else invokeAt(event,record,target,null,2);}
  // Multi-level dispatch across the parent chain: capture -> AT_TARGET -> bubble, with the
  // listener-less fast-skip. `host` keeps the listener-less fast-skip from applying to
  // host-initiated dispatch (bubbling reaches side-effects on empty paths; preserved).
  function dispatchMulti(event,record,target,state,host){
    const path=collectPath(target,state);
    if(!host&&!anyPathListener(path,record.type))return;
    for(let i=path.length-1;i>0;i--){if(record.stop||record.stopImmediate)return;invokeAt(event,record,path[i],true,1);}
    if(!record.stop&&!record.stopImmediate)dispatchSingle(event,record,target);
    if(record.bubbles)for(let i=1;i<path.length;i++){if(record.stop||record.stopImmediate)return;invokeAt(event,record,path[i],false,3);}
  }
  function dispatchTarget(event,target,host=false){
    const state=targetRecord(target),record=readEvent(event);if(record.dispatching||record.initialized===false)throw new Exception('The event is already being dispatched or uninitialized','InvalidStateError');record.dispatching=true;record.trusted=host;record.target=target;record.currentTarget=target;record.eventPhase=2;record.path=objectFreeze([target]);
    try{if(state.parent)dispatchMulti(event,record,target,state,host);else dispatchSingle(event,record,target);}finally{record.currentTarget=null;record.eventPhase=0;record.path=objectFreeze([]);record.dispatching=false;record.stop=false;record.stopImmediate=false;record.passive=false;}return !record.defaultPrevented;
  }
  for(const [name,fn]of [['addEventListener',targetListen],['removeEventListener',targetUnlisten],['dispatchEvent',function(event){targetRecord(this);if(!arguments.length)throw new ErrorType('dispatchEvent requires 1 argument');return dispatchTarget(event,this)}]])ns.eventTargetCallbacks[name]=fn;
  const registry=new Map(),get=registry.get.bind(registry),set=registry.set.bind(registry),each=Map.prototype.forEach,resetWindowHandlers=[];
  ns.clearStreamWindowListeners=()=>{apply(each,registry,[list=>{const copy=slice(list);for(let i=0;i<copy.length;i++)remove(copy[i]);}]);for(let i=0;i<resetWindowHandlers.length;i++)resetWindowHandlers[i]();};
  function remove(record){record.removed=true;const list=get(record.type),index=list?indexOf(list,record):-1;if(index>=0)splice(list,index);if(record.signal&&record.abortHook)native('subscription',record.signal,record.abortHook,false);}
  function add(type,callback,options){
    if(this!==g)throw new ErrorType('Illegal invocation');if(arguments.length<2)throw new ErrorType('addEventListener requires 2 arguments');
    type=string(type);const record=flatten(type,callback,options,false,true);
    if(record.callback===null||record.signal&&aborted(record.signal))return;
    if(record.type==='unload'&&!native('windowUnloadAllowed',this))return;
    const list=get(record.type)||[];if(some(list,value=>!value.removed&&!value.handler&&value.callback===record.callback&&value.capture===record.capture))return;
    record.removed=false;push(list,record);set(record.type,list);
    if(record.signal){record.abortHook=()=>remove(record);native('subscription',record.signal,record.abortHook,true);}
  }
  function removeListener(type,callback,options){
    if(this!==g)throw new ErrorType('Illegal invocation');if(arguments.length<2)throw new ErrorType('removeEventListener requires 2 arguments');
    const wanted=flatten(type,callback,options,true);for(let index=0,list=slice(get(wanted.type)||[]);index<list.length;index++){const record=list[index];if(!record.removed&&!record.handler&&record.callback===wanted.callback&&record.capture===wanted.capture)remove(record);}
  }
  // An on* handler: error events pass their five arguments and cancel on true.
  function callHandler(event,state,record){let args,special=false;if(state.type==='error'){const values=native('error',event);if(values){args=values;special=true;}}const result=native('call',event,record.callback,g,args);if(state.cancelable&&(special?result===true:result===false))state.defaultPrevented=true;}
  function invoke(event,capture,phase){
    const state=readEvent(event),records=slice(get(state.type)||[]);state.currentTarget=g;state.eventPhase=phase;
    for(let index=0;index<records.length;index++){const record=records[index];if(state.stopImmediate)break;if(record.removed||(capture!==null&&record.capture!==capture)||record.signal&&aborted(record.signal))continue;if(record.once)remove(record);state.passive=record.passive;
      listenerDepth++;
      try{if(record.handler)callHandler(event,state,record);else native('call',event,record.callback,g);}finally{listenerDepth--;state.passive=false;}
    }
  }
  function dispatch(event,host=false){
    const state=readEvent(event);if(state.dispatching||state.initialized===false)throw new Exception('The event is already being dispatched or uninitialized','InvalidStateError');
    state.dispatching=true;state.trusted=host;state.target=g;state.currentTarget=g;state.eventPhase=2;state.path=objectFreeze([g]);
    const legacy=host&&(state.type==='load'||state.type==='pageshow'||state.type==='unload');if(legacy)state.target=document;
    try{if(specMode(g,'standalone-eventtarget-order')){invoke(event,true,2);if(!state.stop)invoke(event,false,2);}else invoke(event,null,2);}finally{if(!legacy){state.currentTarget=null;state.eventPhase=0;state.path=objectFreeze([]);state.dispatching=false;state.stop=false;state.stopImmediate=false;}state.passive=false;}
    return !state.defaultPrevented;
  }
  for(const type of 'abort blur cancel change click close contextmenu dblclick error focus hashchange input invalid keydown keypress keyup languagechange load message messageerror offline online pagehide pageshow popstate rejectionhandled reset resize scroll storage submit toggle unhandledrejection unload wheel beforeunload'.split(' ')){
    let current=null,record=null;push(resetWindowHandlers,()=>{current=null;record=null;});define(g,'on'+type,{enumerable:true,configurable:true,get:make(function(){if(this!==g)throw new ErrorType('Illegal invocation');return current;},'get on'+type,0),set:make(function(value){if(this!==g)throw new ErrorType('Illegal invocation');if(type==='unload'&&!native('windowUnloadAllowed',this))return;value=typeof value==='function'?value:null;current=value;if(record){if(value===null){remove(record);record=null;}else record.callback=value;}else if(value){record={__proto__:null,type,callback:value,capture:false,once:false,passive:false,signal:null,removed:false,handler:true};const list=get(type)||[];push(list,record);set(type,list);}},'set on'+type,1)});
  }
  method(g,'addEventListener',add,2);method(g,'removeEventListener',removeListener,2);method(g,'dispatchEvent',function(event){if(this!==g)throw new ErrorType('Illegal invocation');if(!arguments.length)throw new ErrorType('dispatchEvent requires 1 argument');return dispatch(event);},1);
  for(const name of ['addEventListener','removeEventListener','dispatchEvent'])ns.windowEventCallbacks[name]=g[name];
  // turbo-dom#484: mark the host-initiated entry so the per-listener microtask
  // drain fires only inside this bracket. A nested page-script dispatch that
  // runs inside a host-dispatched listener stays inside the bracket (correct —
  // it still follows an engine-fired callback), but an outer page-script
  // dispatch (`controller.abort()`, `target.dispatchEvent(...)`) never enters
  // the bracket and so never drains between its listeners.
  g.__captureHostEventDispatch=(event,target)=>{
    hostDispatchDepth++;
    try{return target===g?dispatch(event,true):native('targetGet',target)?dispatchTarget(event,target,true):oldHost(event,target);}
    finally{hostDispatchDepth--;}
  };
  // turbo-dom#484 timer regression: bracket an engine-task entry (timer
  // runner, microtask queue flush, V8-native AbortSignal timer fire, etc.)
  // so a dispatch inside `fn` checkpoints microtasks between listeners even
  // when it looks like a page-script `target.dispatchEvent` — the realm IS
  // at the top of the script settings stack for the duration of the task.
  // Single-function signature keeps pairing impossible to forget; the
  // `finally` restores the counter on any exit (return / throw / termination).
  g.__engineTaskScope=fn=>{engineTaskDepth++;try{return fn();}finally{engineTaskDepth--;}};
  // turbo-dom#488: the AbortSignal.timeout / .any polyfill is now in a
  // separate `run_js` call (abort_signal_polyfill.js) so that a throw inside
  // this IIFE cannot silently prevent the polyfill from installing. The
  // polyfill captures its dependencies from globalThis / AbortSignal.prototype
  // independently.
  g.__captureWindowEventPhase=(event,capture)=>invoke(event,capture,capture?1:3);
  g.__captureListenerOptions=flatten;g.__captureSignalAborted=localAborted;g.__captureSignalSubscription=(signal,hook,subscribe)=>abortSubscription(signal,hook,subscribe)||apply(subscribe?signalAdd:signalRemove,signal,['abort',hook,subscribe?{once:true}:undefined]);
  ns.observableSignalAborted=aborted;ns.observableSignalSubscription=(signal,hook,subscribe)=>native('subscription',signal,hook,subscribe);
})();
