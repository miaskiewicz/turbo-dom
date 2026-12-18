// Observable algorithms shared in behavior with the native browser environment.
// Host calls stay here; subscription state stays private to this window.
import { EventTarget as RuntimeEventTarget, eventCreationWindow, eventTargetObservableTypes, setEventTargetScopeTypes, setEventTargetScopeWhen, isEventTarget, isWindowEventTarget, addWindowEventListener, removeWindowEventListener } from './events.mjs';
import { AbortSignal as RuntimeAbortSignal } from './abort.mjs';
import { signalAborted, signalReason, signalSubscription as addSignalSubscription } from './abort-signal-state.mjs';

import { promiseHost } from './promise-host.mjs';
import { reportToHost, windowErrorReporter } from './error-reporting.mjs';
const ObservableTypeError=TypeError;
let observableSupport;
export function getObservableSupport() {
  if (!observableSupport) {
    const {react, isPromise, ...support}=promiseHost();
    observableSupport=Object.freeze(support);
  }
  return observableSupport;
}

const records = new WeakMap(), windowTypes = new WeakMap();
const whenDispatcher = {when(type, options = undefined) {
  if(!isEventTarget(this))throw new ObservableTypeError('Illegal invocation');
  const owner=eventCreationWindow(this);
  const types=(owner&&windowTypes.get(owner))||eventTargetObservableTypes(this);
  if(!types){const error=new Error('Observable window is unavailable');error.name='NotSupportedError';throw error;}
  return Reflect.apply(types.when,this,arguments);
}}.when;
function installWhen(prototype,method) {
  if(!Object.getOwnPropertyDescriptor(prototype,'when'))Object.defineProperty(prototype,'when',{value:method,writable:true,enumerable:true,configurable:true});
}
function scopedWhen(window) {
  const fallback=new WeakRef(window);
  return {when(type,options=undefined){return Reflect.apply(whenDispatcher,this??fallback.deref(),arguments);}}.when;
}

function installScopedWhen(window,scope,method) {
  if(window.EventTarget!==RuntimeEventTarget)installWhen(window.EventTarget.prototype,method);
  if(scope)setEventTargetScopeWhen(scope,method);
  if(window.AbortSignal!==RuntimeAbortSignal)installWhen(window.AbortSignal.prototype,method);
}
export function installObservable(window,scope=null) {
  if (Object.getOwnPropertyDescriptor(window, 'Observable') || Object.getOwnPropertyDescriptor(window, 'Subscriber')) return;
  if(typeof window.AbortController!=='function')return;
  const host=promiseHost();
  if (!host.available) {
    const error=new Error(`Observable host unavailable: ${host.reason}`);
    error.name='NotSupportedError';throw error;
  }
  const types = { AbortController: window.AbortController, AbortSignal: window.AbortSignal, EventTarget: {prototype:window.EventTarget.prototype}, reportError: windowErrorReporter(window) };
  createObservableTypes(types,host);
  windowTypes.set(window, types);
  if(scope)setEventTargetScopeTypes(scope,types);
  const method=scopedWhen(window);
  // Only private scoped prototypes can gain methods without changing defaults.
  installScopedWhen(window,scope,method);
  for (const name of ['Observable', 'Subscriber']) Object.defineProperty(window, name, {value:types[name],writable:true,configurable:true});
  return method;
}

function createObservableTypes(g, {react,isPromise:hostIsPromise}) {
  const subscriptions = new WeakMap();
  const get = value => records.get(value), set = (value, state) => records.set(value, state);
  function signalSubscription(signal, callback, add) {
    let hooks = subscriptions.get(signal);
    if (add) {
      if (!hooks) subscriptions.set(signal, hooks = new Map());
      hooks.set(callback, addSignalSubscription(signal, callback));
    } else if (hooks) {
      const cleanup = hooks.get(callback); hooks.delete(callback); cleanup?.();
    }
  }
  function make(delegate, name, length, constructable) {
    const fn = constructable ? function (...args) {
      if (!new.target) throw new ObservableTypeError('Constructor requires new');
      return Reflect.apply(delegate, this, args);
    } : ({ [name](...args) { return Reflect.apply(delegate, this, args); } })[name];
    Object.defineProperty(fn, 'name', { value: name, configurable: true });
    Object.defineProperty(fn, 'length', { value: length, configurable: true });
    return fn;
  }
  const nativeReport = error => { try { g.reportError(error); } catch { reportToHost(error); } };
  const nativeCall = (callback, receiver, hasValue, value) => {
    try { return Reflect.apply(callback, receiver, hasValue ? [value] : []); }
    catch (error) { nativeReport(error); }
  };
  const reaction = callback => value => {
    try { callback(value); } catch (error) { nativeReport(error); }
  };
  const nativePromiseThen = (promise, fulfilled, rejected) => {
    // Private reactions never return guest values into the derived Promise.
    react(promise, reaction(fulfilled), reaction(rejected));
  };
  const isPromise = hostIsPromise;
  const errorFactory = delegate => ({ error(value) { return delegate.call(this, value, undefined, arguments.length); } }).error;
  const apply = Reflect.apply, define = Object.defineProperty, create = Object.create;
  const TypeErrorValue = ObservableTypeError, StringValue = String, AbortControllerValue = g.AbortController;
  const controllerSignal = Object.getOwnPropertyDescriptor(AbortControllerValue.prototype, 'signal').get;
  const controllerAbort = AbortControllerValue.prototype.abort, report = nativeReport;
  const reasonGetter = function () { return signalReason(this); };
  const finite = Number.isFinite, trunc = Math.trunc;
  const PromiseValue = Promise, RangeErrorValue = RangeError;
  const promiseResolve = PromiseValue.resolve;
  const iteratorSymbol = Symbol.iterator, asyncIteratorSymbol = Symbol.asyncIterator;
  const nativeTarget = isEventTarget;
  const addEvent = g.EventTarget.prototype.addEventListener, removeEvent = g.EventTarget.prototype.removeEventListener;
  const own = (array, index, value) => define(array, index, {__proto__:null,value,writable:true,enumerable:true,configurable:true});
  const push = (array, value) => own(array, array.length, value);
  const remove = (array, index) => { for (let i=index;i+1<array.length;i++) own(array,i,array[i+1]); delete array[array.length-1]; array.length--; };
  const typeError = text => { throw new TypeErrorValue(text); };
  const string = value => { if(typeof value==='symbol') typeError('Cannot convert a Symbol to a string'); return StringValue(value); };
  const dictionary = (value, label) => { if(value!==undefined&&value!==null&&typeof value!=='object'&&typeof value!=='function') typeError(label+' must be an object'); return value; };
  const callable = (value, label) => { if(typeof value!=='function') typeError(label+' must be a function'); return value; };
  const record = (value, kind) => { const result=get(value); if(!result||result.kind!==kind) typeError('Illegal invocation'); return result; };
  const safe = (callback, receiver, args) => args.length ? nativeCall(callback,receiver,true,args[0]) : nativeCall(callback,receiver,false);
  const Observable = make(function (callback) {
    if(arguments.length<1) typeError('Observable requires a callback');
    callable(callback,'Observable callback');
    set(this,{__proto__:null,kind:'Observable',callback,current:null});
  },'Observable',1,true,true);
  const Subscriber = make(function () { typeError('Illegal constructor'); },'Subscriber',0,true,true);
  const observableProto = Observable.prototype, subscriberProto = Subscriber.prototype;
  define(observableProto,Symbol.toStringTag,{value:'Observable',configurable:true});
  define(subscriberProto,Symbol.toStringTag,{value:'Subscriber',configurable:true});
  define(Observable,'prototype',{writable:false}); define(Subscriber,'prototype',{writable:false});
  const method = (proto,name,length,fn) => define(proto,name,{value:make(fn,name,length),writable:true,enumerable:true,configurable:true});
  const getter = (proto,name,fn) => define(proto,name,{get:make(fn,'get '+name,0),enumerable:true,configurable:true});
  function detachObserver(state, observer) {
    if(!observer.active)return;
    observer.active=false;
    if(observer.signal&&observer.hook) signalSubscription(observer.signal,observer.hook,false);
    const list=state.observers;
    for(let i=0;i<list.length;i++)if(list[i]===observer){remove(list,i);break;}
    if(state.active&&list.length===0)close(state,observer.signal?apply(reasonGetter,observer.signal,[]):undefined);
  }
  function close(state, reason) {
    if(!state.active)return;
    state.active=false;
    if(state.source.current?.deref()===state)state.source.current=null;
    const observers=state.observers;
    for(let i=0;i<observers.length;i++){
      const o=observers[i];if(o.signal&&o.hook)signalSubscription(o.signal,o.hook,false);
    }
    apply(controllerAbort,state.controller,[reason]);
    for(let i=state.teardowns.length-1;i>=0;i--)safe(state.teardowns[i],undefined,[]);
    state.teardowns.length=0;
  }
  function notify(state,name,value) {
    const copy=[]; for(let i=0;i<state.observers.length;i++)push(copy,state.observers[i]);
    for(let i=0;i<copy.length;i++){
      const observer=copy[i];if(!observer.active)continue;
      const callback=observer[name];if(callback)safe(callback,observer.receiver,name==='complete'?[]:[value]);
      else if(name==='error')apply(report,g,[value]);
    }
  }
  function clearObservers(state) {
    const list=state.observers;
    for(let i=0;i<list.length;i++){
      const observer=list[i];observer.active=false;observer.next=null;observer.error=null;observer.complete=null;
      observer.signal=null;observer.hook=null;
    }
    list.length=0;
  }
  getter(subscriberProto,'active',function(){return record(this,'Subscriber').active;});
  getter(subscriberProto,'signal',function(){return record(this,'Subscriber').signal;});
  method(subscriberProto,'next',1,function(value){const state=record(this,'Subscriber');if(arguments.length<1)typeError('next requires a value');if(state.active)notify(state,'next',value);});
  define(subscriberProto,'error',{value:errorFactory(function(value,incumbent,count){const state=record(this,'Subscriber');if(count<1)typeError('error requires a value');if(!state.active){nativeReport(value,incumbent);return;}close(state,value);notify(state,'error',value,incumbent);clearObservers(state);}),writable:true,enumerable:true,configurable:true});
  method(subscriberProto,'complete',0,function(){const state=record(this,'Subscriber');if(!state.active)return;close(state,undefined);notify(state,'complete');clearObservers(state);});
  method(subscriberProto,'addTeardown',1,function(callback){const state=record(this,'Subscriber');if(arguments.length<1)typeError('addTeardown requires a callback');callable(callback,'teardown');if(state.active)push(state.teardowns,callback);else safe(callback,undefined,[]);});
  const optionalCallback=(value,label)=>value===undefined||value===null?null:callable(value,label);
  function observerFrom(value) {
    const observer={__proto__:null,active:true,receiver:undefined,next:null,error:null,complete:null,signal:null,hook:null};
    if(value===undefined||value===null)return observer;
    if(typeof value==='function'){observer.next=value;return observer;}
    dictionary(value,'Observer');
    observer.complete=optionalCallback(value.complete,'complete');
    observer.error=optionalCallback(value.error,'error');
    observer.next=optionalCallback(value.next,'next');
    return observer;
  }
  function addObserver(state,observer,signal) {
    push(state.observers,observer);
    if(signal){observer.signal=signal;observer.hook=()=>detachObserver(state,observer);signalSubscription(signal,observer.hook,true);}
  }
  function runSource(source,state,subscriber) {
    try{apply(source.callback,undefined,[subscriber]);}catch(error){if(state.active){close(state,error);notify(state,'error',error);clearObservers(state);}else apply(report,g,[error]);}
  }
  function subscribe(source, observer, signal) {
    let state=source.current?.deref();
    if(state&&state.active){
      if(signal&&signalAborted(signal))return;
      addObserver(state,observer,signal);
      return;
    }
    const controller=new AbortControllerValue(),signalValue=apply(controllerSignal,controller,[]);
    const subscriber=create(subscriberProto);
    state={__proto__:null,kind:'Subscriber',source,controller,signal:signalValue,active:true,observers:[],teardowns:[],object:subscriber};
    set(subscriber,state);
    if(signal&&signalAborted(signal)){
      state.active=false;apply(controllerAbort,controller,[apply(reasonGetter,signal,[])]);
    }else{
      source.current=new WeakRef(state);addObserver(state,observer,signal);
    }
    runSource(source,state,subscriber);
  }
  method(observableProto,'subscribe',0,function(observer,options){
    const source=record(this,'Observable'),converted=observerFrom(observer);dictionary(options,'SubscribeOptions');
    let signal=options==null?undefined:options.signal;if(signal===null)signal=undefined;
    if(signal!==undefined)signalAborted(signal);
    subscribe(source,converted,signal);
  });
  const subscribeMethod = observableProto.subscribe, sinkNext = subscriberProto.next, sinkError = subscriberProto.error, sinkComplete = subscriberProto.complete, sinkTeardown = subscriberProto.addTeardown;
  const sinkSignal = Object.getOwnPropertyDescriptor(subscriberProto,'signal').get;
  function transform(source, callback, mode, amount) {
    return new Observable(sink=>{
      let index=0, remaining=amount;
      if(mode==='take'&&remaining===0){apply(sinkComplete,sink,[]);return;}
      const observer={__proto__:null,next(value){
        if(mode==='drop'){if(remaining>0){remaining--;return;}apply(sinkNext,sink,[value]);return;}
        if(mode==='take'){if(remaining>0){remaining--;apply(sinkNext,sink,[value]);if(remaining===0)apply(sinkComplete,sink,[]);}return;}
        let output;try{output=apply(callback,undefined,[value,index++]);}catch(error){apply(sinkError,sink,[error]);return;}
        if(mode==='map')apply(sinkNext,sink,[output]);else if(output)apply(sinkNext,sink,[value]);
      },error(error){apply(sinkError,sink,[error]);},complete(){apply(sinkComplete,sink,[]);}};
      apply(subscribeMethod,source,[observer,{signal:apply(sinkSignal,sink,[])}]);
    });
  }
  for(const name of ['map','filter'])method(observableProto,name,1,function(callback){record(this,'Observable');if(arguments.length<1)typeError(name+' requires a callback');callable(callback,name);return transform(this,callback,name,0);});
  const integer=value=>{let n=+value;if(!finite(n)||n===0)return 0;n=trunc(n);const modulus=18446744073709551616;n%=modulus;if(n<0)n+=modulus;return n;};
  for(const name of ['drop','take'])method(observableProto,name,1,function(value){record(this,'Observable');if(arguments.length<1)typeError(name+' requires a count');return transform(this,null,name,integer(value));});
  function terminalOptions(source,mode,callback,options,count) {
    record(source,'Observable');
    if(mode==='every'||mode==='some'||mode==='find'||mode==='reduce'||mode==='forEach'){
      if(count<1)typeError(mode+' requires a callback');
      callable(callback,mode);
    }
    dictionary(options,'ObservableSubscriptionOptions');
    const signal=options==null?undefined:options.signal;
    return signal===null?undefined:signal;
  }
  function predicateResult(mode,result,item,finish) {
    if(mode==='find'&&result)finish(true,item);
    else if(mode==='every'&&!result)finish(true,false);
    else if(mode==='some'&&result)finish(true,true);
  }
  function finishValue(mode,seen,value,finish) {
    if(seen){finish(true,value);return;}
    const ErrorValue=mode==='reduce'?TypeErrorValue:RangeErrorValue;
    finish(false,new ErrorValue(mode==='reduce'?'Reduce of empty array with no initial value':'No values in Observable'));
  }
  function terminal(source,mode,callback,seed,hasSeed,options,argumentCount) {
    return new PromiseValue((resolve,reject)=>{
      let external,hook,finished=false,index=0,seen=hasSeed,value=seed;
      const controller=new AbortControllerValue(),signal=apply(controllerSignal,controller,[]);
      function finish(ok,result) {
        if(finished)return;
        finished=true;
        if(external&&hook)signalSubscription(external,hook,false);
        apply(controllerAbort,controller,[ok?undefined:result]);
        if(ok)resolve(result);else reject(result);
      }
      try {
        external=terminalOptions(source,mode,callback,options,argumentCount);
        if(external!==undefined){
          if(signalAborted(external)){finish(false,apply(reasonGetter,external,[]));return;}
          hook=()=>finish(false,apply(reasonGetter,external,[]));
          signalSubscription(external,hook,true);
        }
        const values=[];
        const observer={__proto__:null,next(item){
          if(finished)return;
          try {
            if(mode==='first'){finish(true,item);return;}
            if(mode==='last'){seen=true;value=item;return;}
            if(mode==='toArray'){push(values,item);return;}
            if(mode==='reduce'){
              if(!seen){seen=true;value=item;index++;return;}
              value=apply(callback,undefined,[value,item,index++]);return;
            }
            const result=apply(callback,undefined,[item,index++]);
            predicateResult(mode,result,item,finish);
          }catch(error){finish(false,error);}
        },error(error){finish(false,error);},complete(){
          if(finished)return;
          if(mode==='first'||mode==='last'||mode==='reduce'){
            finishValue(mode,seen,value,finish);
          }else if(mode==='every')finish(true,true);
          else if(mode==='some')finish(true,false);
          else if(mode==='toArray')finish(true,values);
          else finish(true,undefined);
        }};
        apply(subscribeMethod,source,[observer,{signal}]);
      }catch(error){finish(false,error);}
    });
  }
  for(const name of ['every','some','find','forEach'])method(observableProto,name,1,function(callback,options){return terminal(this,name,callback,undefined,false,options,arguments.length);});
  for(const name of ['first','last','toArray'])method(observableProto,name,0,function(options){return terminal(this,name,undefined,undefined,false,options,arguments.length);});
  method(observableProto,'reduce',1,function(callback,initial,options){return terminal(this,'reduce',callback,initial,arguments.length>1&&initial!==undefined,options,arguments.length);});
  const sinkActive=Object.getOwnPropertyDescriptor(subscriberProto,'active').get;
  function inputMethod(input,key) {
    const value=input[key];
    if(value===undefined||value===null)return undefined;
    return callable(value,'iterator method');
  }
  function objectResult(value) {
    if(value===null||(typeof value!=='object'&&typeof value!=='function'))typeError('Expected iterator.next() to return an Object');
    return value;
  }
  function promiseStep(value,onValue,onError) {
    const promise=isPromise(value)?value:apply(promiseResolve,PromiseValue,[value]);
    nativePromiseThen(promise,onValue,onError);
  }
  function inputKind(input) {
    const asyncMethod=inputMethod(input,asyncIteratorSymbol);
    if(asyncMethod)return {asyncMethod,promise:false};
    if(inputMethod(input,iteratorSymbol))return {promise:false};
    if(isPromise(input))return {promise:true};
    typeError('Input cannot be converted to an Observable');
  }
  function fromInput(input) {
    if(input===null||(typeof input!=='object'&&typeof input!=='function'))typeError('Input cannot be converted to an Observable');
    const existing=get(input);if(existing&&existing.kind==='Observable')return input;
    const {asyncMethod,promise}=inputKind(input);
    return new Observable(sink=>{
      if(promise){
        nativePromiseThen(input,value=>{if(apply(sinkActive,sink,[])){apply(sinkNext,sink,[value]);apply(sinkComplete,sink,[]);}},error=>{apply(sinkError,sink,[error]);});
        return;
      }
      if(!apply(sinkActive,sink,[]))return;
      let iterator,next,closed=false;
      function fail(error){closed=true;apply(sinkError,sink,[error]);}
      try {
        const method=inputMethod(input,asyncMethod?asyncIteratorSymbol:iteratorSymbol);
        if(!method)typeError('Iterator method is missing');
        iterator=objectResult(apply(method,input,[]));next=callable(iterator.next,'iterator next');
      }catch(error){fail(error);return;}
      apply(sinkTeardown,sink,[()=>{
        if(closed)return;closed=true;
        const close=iterator.return;
        if(close!==undefined&&close!==null){callable(close,'iterator return');const result=apply(close,iterator,[]);if(result===null||(typeof result!=='object'&&typeof result!=='function'))typeError('Expected return() to return an Object');}
      }]);
      if(asyncMethod){
        const pump=()=>{
          if(closed||!apply(sinkActive,sink,[]))return;
          let result;try{result=apply(next,iterator,[]);}catch(error){fail(error);return;}
          try {promiseStep(result,step=>{
            if(closed||!apply(sinkActive,sink,[]))return;
            try{step=objectResult(step);if(step.done){closed=true;apply(sinkComplete,sink,[]);}else{apply(sinkNext,sink,[step.value]);pump();}}catch(error){fail(error);}
          },fail);}catch(error){fail(error);}
        };
        pump();return;
      }
      function pumpSync() {
      while(!closed&&apply(sinkActive,sink,[])){
        try{const step=objectResult(apply(next,iterator,[]));const value=step.value;if(step.done){closed=true;apply(sinkComplete,sink,[]);return;}apply(sinkNext,sink,[value]);}
        catch(error){fail(error);return;}
      }
      }
      pumpSync();
    });
  }
  define(Observable,'from',{value:make(function(input){if(arguments.length<1)typeError('from requires an input');return fromInput(input);},'from',1),writable:true,enumerable:true,configurable:true});
  function recovered(source,callback) {
    return new Observable(sink=>{
      const signal=apply(sinkSignal,sink,[]);
      const observer={__proto__:null,next(value){apply(sinkNext,sink,[value]);},complete(){apply(sinkComplete,sink,[]);},error(error){
        if(!apply(sinkActive,sink,[]))return;
        try{
          const replacement=fromInput(apply(callback,undefined,[error]));
          apply(subscribeMethod,replacement,[{__proto__:null,next(value){apply(sinkNext,sink,[value]);},error(error){apply(sinkError,sink,[error]);},complete(){apply(sinkComplete,sink,[]);}},{signal}]);
        }catch(error){apply(sinkError,sink,[error]);}
      }};
      apply(subscribeMethod,source,[observer,{signal}]);
    });
  }
  function flat(source,callback) {
    return new Observable(sink=>{
      const signal=apply(sinkSignal,sink,[]),queue=[];
      let head=0,index=0,inner=false,outerDone=false,draining=false;
      function finishFlat(){if(outerDone&&!inner&&queue.length===0&&apply(sinkActive,sink,[]))apply(sinkComplete,sink,[]);}
      function drain(){
        if(draining||inner||!apply(sinkActive,sink,[]))return;
        draining=true;
        try{
          while(!inner&&head<queue.length&&apply(sinkActive,sink,[])){
            const item=queue[head];own(queue,head++,undefined);
            let mapped;try{mapped=fromInput(apply(callback,undefined,[item,++index]));}catch(error){apply(sinkError,sink,[error]);return;}
            inner=true;
            apply(subscribeMethod,mapped,[{__proto__:null,next(value){apply(sinkNext,sink,[value]);},error(error){apply(sinkError,sink,[error]);},complete(){inner=false;drain();}},{signal}]);
          }
          if(head===queue.length){queue.length=0;head=0;}
          finishFlat();
        }finally{draining=false;}
      }
      apply(subscribeMethod,source,[{__proto__:null,next(value){push(queue,value);drain();},error(error){apply(sinkError,sink,[error]);},complete(){outerDone=true;drain();}},{signal}]);
    });
  }
  function switched(source,callback) {
    return new Observable(sink=>{
      const signal=apply(sinkSignal,sink,[]);let current=null,index=0,outerDone=false;
      function unlink(item){if(item&&item.hook){signalSubscription(signal,item.hook,false);item.hook=null;}}
      function stop(item){if(!item)return;unlink(item);apply(controllerAbort,item.controller,[undefined]);}
      function next(value){
        const old=current;current=null;stop(old);
        let mapped;try{mapped=fromInput(apply(callback,undefined,[value,++index]));}catch(error){apply(sinkError,sink,[error]);return;}
        const controller=new AbortControllerValue(),innerSignal=apply(controllerSignal,controller,[]);
        const item={__proto__:null,controller,hook:null};current=item;
        item.hook=()=>{unlink(item);apply(controllerAbort,controller,[apply(reasonGetter,signal,[])]);};
        if(signalAborted(signal))item.hook();else signalSubscription(signal,item.hook,true);
        apply(subscribeMethod,mapped,[{__proto__:null,next(value){apply(sinkNext,sink,[value]);},error(error){apply(sinkError,sink,[error]);},complete(){unlink(item);if(current!==item)return;current=null;if(outerDone)apply(sinkComplete,sink,[]);}},{signal:innerSignal}]);
      }
      apply(subscribeMethod,source,[{__proto__:null,next,error(error){apply(sinkError,sink,[error]);},complete(){outerDone=true;if(!current)apply(sinkComplete,sink,[]);}},{signal}]);
    });
  }
  for(const name of ['flatMap','switchMap','catch'])method(observableProto,name,1,function(callback){record(this,'Observable');if(arguments.length<1)typeError(name+' requires a callback');callable(callback,name);return name==='flatMap'?flat(this,callback):name==='switchMap'?switched(this,callback):recovered(this,callback);});
  method(observableProto,'finally',1,function(callback){
    record(this,'Observable');if(arguments.length<1)typeError('finally requires a callback');callable(callback,'finally');const source=this;
    return new Observable(sink=>{
      apply(sinkTeardown,sink,[callback]);
      apply(subscribeMethod,source,[{__proto__:null,next(value){apply(sinkNext,sink,[value]);},error(error){apply(sinkError,sink,[error]);},complete(){apply(sinkComplete,sink,[]);}},{signal:apply(sinkSignal,sink,[])}]);
    });
  });
  method(observableProto,'takeUntil',1,function(notifier){
    record(this,'Observable');if(arguments.length<1)typeError('takeUntil requires an Observable');record(notifier,'Observable');const source=this;
    return new Observable(sink=>{
      const signal=apply(sinkSignal,sink,[]);
      apply(subscribeMethod,notifier,[{__proto__:null,next(){apply(sinkComplete,sink,[]);},error(error){apply(sinkError,sink,[error]);},complete(){}},{signal}]);
      if(apply(sinkActive,sink,[]))apply(subscribeMethod,source,[{__proto__:null,next(value){apply(sinkNext,sink,[value]);},error(error){apply(sinkError,sink,[error]);},complete(){apply(sinkComplete,sink,[]);}},{signal}]);
    });
  });
  method(observableProto,'inspect',0,function(hooks){
    record(this,'Observable');dictionary(hooks,'ObservableInspector');const source=this,inspector={__proto__:null};
    if(hooks!=null){const names=['abort','complete','error','next','subscribe'];for(let i=0;i<names.length;i++){const name=names[i],fn=hooks[name];if(fn!==undefined&&fn!==null)inspector[name]=callable(fn,name);}}
    return new Observable(sink=>{
      let terminal=false;const signal=apply(sinkSignal,sink,[]);
      try{if(inspector.subscribe)apply(inspector.subscribe,undefined,[]);}catch(error){terminal=true;apply(sinkError,sink,[error]);return;}
      if(inspector.abort&&!signalAborted(signal))signalSubscription(signal,()=>{if(!terminal)safe(inspector.abort,undefined,[apply(reasonGetter,signal,[])]);},true);
      apply(subscribeMethod,source,[{__proto__:null,next(value){
        try{if(inspector.next)apply(inspector.next,undefined,[value]);}catch(error){terminal=true;apply(sinkError,sink,[error]);return;}
        apply(sinkNext,sink,[value]);
      },error(error){
        terminal=true;try{if(inspector.error)apply(inspector.error,undefined,[error]);}catch(replacement){apply(sinkError,sink,[replacement]);apply(report,g,[error]);return;}
        apply(sinkError,sink,[error]);
      },complete(){
        terminal=true;try{if(inspector.complete)apply(inspector.complete,undefined,[]);}catch(error){apply(sinkError,sink,[error]);return;}
        apply(sinkComplete,sink,[]);
      }},{signal}]);
    });
  });
  g.when=make(function(type,options){
    const branded=nativeTarget(this);
    if(!branded)typeError('Illegal invocation');if(arguments.length<1)typeError('when requires an event type');
    type=string(type);dictionary(options,'ObservableEventListenerOptions');let capture=false,passive;
    if(options!=null){capture=!!options.capture;const value=options.passive;if(value!==undefined)passive=!!value;}
    const target=this,listenerOptions={__proto__:null,capture};if(passive!==undefined)listenerOptions.passive=passive;
    return new Observable(sink=>{
      const listener=event=>apply(sinkNext,sink,[event]);
      if(isWindowEventTarget(target))addWindowEventListener(target,[type,listener,listenerOptions]);
      else apply(addEvent,target,[type,listener,listenerOptions]);
      apply(sinkTeardown,sink,[()=>{
        if(isWindowEventTarget(target))removeWindowEventListener(target,[type,listener,capture]);
        else apply(removeEvent,target,[type,listener,capture]);
      }]);
    });
  },'when',1);
  define(g,'Observable',{value:Observable,writable:true,configurable:true});
  define(g,'Subscriber',{value:Subscriber,writable:true,configurable:true});

}
