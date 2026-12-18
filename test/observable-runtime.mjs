import nodeTest from 'node:test';
import {getObservableSupport} from '../src/runtime/index.mjs';
const observableSupport=getObservableSupport();
const test=(name,fn)=>nodeTest(name,{skip:observableSupport.available?false:`Observable host unavailable: ${observableSupport.reason}`},fn);
import assert from 'node:assert/strict';
import { createEnvironment } from '../src/runtime/index.mjs';

test('Observable unsubscribe closes upstream before abort events and runs teardown once', () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  const events = [], controller = new w.AbortController();
  let sink;
  const source = new w.Observable(subscriber => {
    sink = subscriber;
    subscriber.addTeardown(() => events.push('teardown'));
    subscriber.signal.addEventListener('abort', () => events.push('source abort'));
  });
  source.map(value => value * 2).subscribe(value => events.push(value), { signal: controller.signal });
  controller.signal.addEventListener('abort', () => {
    assert.equal(sink.active, false);
    events.push('outer abort');
  });
  sink.next(3);
  controller.abort();
  sink.next(4);
  controller.abort();
  assert.deepEqual(events, [6, 'source abort', 'teardown', 'outer abort']);
});

test('Observable subscribers share a source until the final observer leaves', () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  const first = new w.AbortController(), second = new w.AbortController();
  let runs = 0, closed = 0, sink;
  const source = new w.Observable(subscriber => {
    runs++; sink = subscriber; subscriber.addTeardown(() => closed++);
  });
  const values = [];
  source.subscribe(value => values.push(['a', value]), {signal:first.signal});
  source.subscribe(value => values.push(['b', value]), {signal:second.signal});
  sink.next(1); first.abort(); sink.next(2);
  assert.equal(sink.active, true);
  second.abort();
  assert.equal(sink.active, false);
  assert.equal(runs, 1); assert.equal(closed, 1);
  assert.deepEqual(values, [['a', 1], ['b', 1], ['b', 2]]);
});

test('Observable transform failures stop synchronous source and reject terminals', async () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  const error = new Error('mapper');
  let active;
  const source = new w.Observable(subscriber => {
    subscriber.next(1); active = subscriber.active; subscriber.next(2);
  });
  await assert.rejects(source.map(() => { throw error; }).toArray(), value => value === error);
  assert.equal(active, false);
  assert.deepEqual(await w.Observable.from([1, 2, 3]).flatMap(value => [value, value * 10]).toArray(), [1, 10, 2, 20, 3, 30]);
});

test('EventTarget.when removes its listener on abort and rejects unbranded receivers', () => {
  const { window: w } = createEnvironment(undefined,{observable:true,domConformance:'spec'});
  const target = new w.EventTarget(), controller = new w.AbortController(), values = [];
  target.when('change').subscribe(event => values.push(event.type), {signal:controller.signal});
  target.dispatchEvent(new w.Event('change')); controller.abort(); target.dispatchEvent(new w.Event('change'));
  assert.deepEqual(values, ['change']);
  assert.throws(() => w.EventTarget.prototype.when.call({}, 'change'), TypeError);
  assert.throws(() => w.Observable.prototype.subscribe.call({}), TypeError);
  assert.equal(Object.prototype.toString.call(w.Observable.from([])), '[object Observable]');
});


test('Window.when delivers window events and stays separate from document events', () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  const controller = new w.AbortController(), values = [];
  w.when('change').subscribe(event => values.push(event.target), {signal:controller.signal});
  w.document.dispatchEvent(new w.Event('change'));
  w.dispatchEvent(new w.Event('change'));
  controller.abort(); w.dispatchEvent(new w.Event('change'));
  assert.deepEqual(values, [w]);
});

test('Observable terminal errors use the runtime realm and reject foreign error identity', async () => {
  const { runInNewContext } = await import('node:vm');
  const first = createEnvironment(undefined,{observable:true}).window, second = createEnvironment(undefined,{observable:true}).window;
  const ForeignRangeError = runInNewContext('RangeError');
  for (const w of [first, second]) {
    await assert.rejects(w.Observable.from([]).first(), error => error instanceof RangeError && !(error instanceof ForeignRangeError));
    await assert.rejects(w.Observable.from([]).reduce((a, b) => a + b), TypeError);
  }
});

test('Promise conversion checks the real brand without user code or rejection handling', async () => {
  const { runInNewContext } = await import('node:vm');
  const { window: w } = createEnvironment(undefined,{observable:true});
  const promise = Promise.resolve(7);
  Object.defineProperty(promise, 'constructor', { get() { throw Error('constructor touched'); } });
  assert.doesNotThrow(() => w.Observable.from(promise));
  const foreign = runInNewContext('Promise.resolve(8)');
  assert.deepEqual(await w.Observable.from(foreign).toArray(), [8]);
  const forged = { [Symbol.toStringTag]: 'Promise', then() { throw Error('then touched'); } };
  assert.throws(() => w.Observable.from(forged), TypeError);
  const { spawnSync } = await import('node:child_process');
  const url = new URL('../src/runtime/index.mjs', import.meta.url).href;
  const result = spawnSync(process.execPath, ['--input-type=module', '-e', `
    const {createEnvironment} = await import(${JSON.stringify(url)});
    const {window:w} = createEnvironment(undefined,{observable:true});
    process.on('unhandledRejection', error => { if(error.message==='unobserved') process.stdout.write('unhandled'); });
    w.Observable.from(Promise.reject(Error('unobserved')));
    await new Promise(resolve=>setTimeout(resolve,10));
  `], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
  assert.equal(result.stdout, 'unhandled');
});

test('terminal operators preserve values, callback indices, early exit and cancellation reasons', async () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  const from = () => w.Observable.from([2, 4, 6]);
  assert.equal(await from().first(), 2); assert.equal(await from().last(), 6);
  assert.equal(await from().every(x => x % 2 === 0), true);
  assert.equal(await from().every(x => x < 4), false);
  assert.equal(await from().some(x => x === 4), true);
  assert.equal(await from().some(x => x === 7), false);
  assert.equal(await from().find(x => x > 2), 4);
  assert.equal(await from().find(x => x > 9), undefined);
  assert.equal(await from().reduce((a, b) => a + b), 12);
  assert.equal(await from().reduce((a, b) => a + b, 10), 22);
  const seen=[]; assert.equal(await from().forEach((value,index) => seen.push([value,index])), undefined);
  assert.deepEqual(seen, [[2,0],[4,1],[6,2]]);
  const reason=Error('stop'), controller=new w.AbortController();
  let sink; const source=new w.Observable(subscriber=>{sink=subscriber;});
  const pending=source.last({signal:controller.signal}); controller.abort(reason);
  await assert.rejects(pending, error=>error===reason); assert.equal(sink.active,false);
  await assert.rejects(from().first({signal:controller.signal}), error=>error===reason);
  await assert.rejects(from().every(()=>{throw reason}), error=>error===reason);
  await assert.rejects(from().every(), TypeError);
  await assert.rejects(from().toArray({signal:{}}), TypeError);
});

test('transform operators forward terminal signals and close their upstream', async () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  assert.deepEqual(await w.Observable.from([1,2,3,4]).filter(x=>x%2===0).drop(1).take(1).toArray(), [4]);
  let started=false;
  assert.deepEqual(await new w.Observable(()=>{started=true;}).take(0).toArray(), []);
  assert.equal(started,false);
  assert.deepEqual(await w.Observable.from([1,2]).drop(-1).toArray(), []);
  assert.deepEqual(await w.Observable.from([1,2]).take(Infinity).toArray(), []);
  const error=Error('source');
  for(const name of ['map','filter','drop','take']) {
    const source=new w.Observable(s=>s.error(error));
    const converted=name==='map'||name==='filter'?source[name](x=>x):source[name](1);
    await assert.rejects(converted.toArray(), reason=>reason===error);
  }
  await assert.rejects(w.Observable.from([1]).filter(()=>{throw error}).toArray(), reason=>reason===error);
});

test('flattening queues inner subscriptions, replaces switched sources and recovers errors', async () => {
  const { window: w } = createEnvironment(undefined,{observable:true});
  let outer, inner; const seen=[];
  const source=new w.Observable(s=>{outer=s;});
  const result=source.flatMap(value=>value===1?new w.Observable(s=>{inner=s;}):[value]);
  result.subscribe({next:value=>seen.push(value),complete:()=>seen.push('done')});
  outer.next(1);outer.next(2);outer.complete(); assert.deepEqual(seen,[]);
  inner.next(10);inner.complete();assert.deepEqual(seen,[10,2,'done']);
  let switchedOuter, first, second;
  const switched=new w.Observable(s=>{switchedOuter=s;}).switchMap(value=>new w.Observable(s=>{if(value===1)first=s;else second=s;}));
  const pending=switched.toArray(); switchedOuter.next(1);first.next('old');switchedOuter.next(2);
  assert.equal(first.active,false);first.next('ignored'); second.next('new');switchedOuter.complete();second.complete();
  assert.deepEqual(await pending,['old','new']);
  const error=Error('source');
  assert.deepEqual(await new w.Observable(s=>{s.next(1);s.error(error);}).catch(reason=>{assert.equal(reason,error);return [2];}).toArray(),[1,2]);
  assert.deepEqual(await w.Observable.from([1]).catch(()=>[]).toArray(),[1]);
  await assert.rejects(new w.Observable(s=>s.error(error)).catch(()=>{throw error}).toArray(),reason=>reason===error);
  for(const name of ['flatMap','switchMap']) {
    await assert.rejects(w.Observable.from([1])[name](()=>{throw error}).toArray(),reason=>reason===error);
    await assert.rejects(w.Observable.from([1])[name](()=>new w.Observable(s=>s.error(error))).toArray(),reason=>reason===error);
    await assert.rejects(new w.Observable(s=>s.error(error))[name](x=>[x]).toArray(),reason=>reason===error);
  }
});

test('finalization and takeUntil preserve teardown and terminal order', async () => {
  const { window: w } = createEnvironment(undefined,{observable:true}); const events=[];
  const source=new w.Observable(s=>{s.addTeardown(()=>events.push('source'));s.next(1);s.complete();});
  assert.deepEqual(await source.finally(()=>events.push('finally')).toArray(),[1]);
  assert.deepEqual(events,['source','finally']);
  const error=Error('failure');
  await assert.rejects(new w.Observable(s=>s.error(error)).finally(()=>events.push('error-finally')).toArray(),reason=>reason===error);
  let sink, notifier; const pending=new w.Observable(s=>{sink=s;}).takeUntil(new w.Observable(s=>{notifier=s;})).toArray();
  sink.next(1); notifier.next('stop'); assert.deepEqual(await pending,[1]);assert.equal(sink.active,false);
  assert.deepEqual(await w.Observable.from([1]).takeUntil(new w.Observable(s=>s.complete())).toArray(),[1]);
  await assert.rejects(w.Observable.from([1]).takeUntil(new w.Observable(s=>s.error(error))).toArray(),reason=>reason===error);
  await assert.rejects(new w.Observable(s=>s.error(error)).takeUntil(new w.Observable(()=>{})).toArray(),reason=>reason===error);
});

test('inspection sees subscription, values, terminal events and explicit abort', async () => {
  const { window: w }=createEnvironment(undefined,{observable:true}), events=[];
  assert.deepEqual(await w.Observable.from([1]).inspect({subscribe:()=>events.push('subscribe'),next:x=>events.push(x),complete:()=>events.push('complete')}).toArray(),[1]);
  assert.deepEqual(events,['subscribe',1,'complete']);
  const controller=new w.AbortController(), reason=Error('abort');let sink;
  new w.Observable(s=>{sink=s;}).inspect({abort:value=>events.push(value)}).subscribe(null,{signal:controller.signal});
  controller.abort(reason); assert.equal(events.at(-1),reason);assert.equal(sink.active,false);
  const error=Error('inspection');
  for(const hook of ['subscribe','next','complete']) {
    await assert.rejects(w.Observable.from([1]).inspect({[hook](){throw error}}).toArray(),reason=>reason===error);
  }
  await assert.rejects(new w.Observable(s=>s.error(error)).inspect({error:value=>assert.equal(value,error)}).toArray(),reason=>reason===error);
  await assert.rejects(new w.Observable(s=>s.error('source')).inspect({error(){throw error}}).toArray(),reason=>reason===error);
  assert.deepEqual(await w.Observable.from([1]).inspect().toArray(),[1]);
});

test('from consumes async iterators, closes early and reports invalid iterator results', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true}); let closed=0;
  async function* values(){try{yield 1;yield 2;}finally{closed++;}}
  assert.deepEqual(await w.Observable.from(values()).toArray(),[1,2]);assert.equal(closed,1);
  assert.equal(await w.Observable.from(values()).first(),1);await new Promise(resolve=>setImmediate(resolve));assert.equal(closed,2);
  assert.deepEqual(await w.Observable.from(Promise.resolve(3)).toArray(),[3]);
  const error=Error('promise');await assert.rejects(w.Observable.from(Promise.reject(error)).toArray(),reason=>reason===error);
  const bad=[{[Symbol.iterator](){return null}}, {[Symbol.iterator](){return {next(){return 1}}}}, {[Symbol.asyncIterator](){return {next(){return Promise.resolve(1)}}}}];
  for(const input of bad)await assert.rejects(w.Observable.from(input).toArray(),TypeError);
  await assert.rejects(w.Observable.from({[Symbol.asyncIterator](){return {next(){throw error}}}}).toArray(),reason=>reason===error);
  await assert.rejects(w.Observable.from({[Symbol.asyncIterator](){return {next(){return Promise.reject(error)}}}}).toArray(),reason=>reason===error);
  const mutable={[Symbol.iterator](){return [1][Symbol.iterator]();}}, converted=w.Observable.from(mutable);
  delete mutable[Symbol.iterator];await assert.rejects(converted.toArray(),TypeError);
});

test('inactive and aborted subscriptions keep lifecycle and callback exceptions isolated', () => {
  const {window:w}=createEnvironment(undefined,{observable:true}); const error=Error('abort'), controller=new w.AbortController();
  controller.abort(error);let active;
  new w.Observable(s=>{active=s.active;assert.equal(s.signal.reason,error);s.addTeardown(()=>{});}).subscribe(null,{signal:controller.signal});
  assert.equal(active,false);
  let sink;const source=new w.Observable(s=>{sink=s;});let received=0;
  source.subscribe(()=>{throw error});source.subscribe(()=>received++);
  sink.next(1);assert.equal(received,1);sink.error(error);assert.equal(sink.active,false);sink.error(error);
  assert.doesNotThrow(()=>new w.Observable(s=>s.error(error)).subscribe());
  assert.throws(()=>new w.Subscriber(),TypeError);
  assert.throws(()=>w.Observable(()=>{}),TypeError);
  assert.throws(()=>new w.Observable(),TypeError);
  assert.throws(()=>new w.Observable(null),TypeError);
});

test('switchMap abort closes both the current inner and outer with the same reason', () => {
  const {window:w}=createEnvironment(undefined,{observable:true}), controller=new w.AbortController();let outer,inner;
  const reason=Error('cancel');
  new w.Observable(s=>{outer=s;}).switchMap(()=>new w.Observable(s=>{inner=s;})).subscribe(null,{signal:controller.signal});
  outer.next(1);controller.abort(reason);
  assert.equal(outer.active,false);assert.equal(inner.active,false);
  assert.equal(outer.signal.reason,reason);assert.equal(inner.signal.reason,reason);
});

test('catch forwards errors from a replacement Observable', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true}), original=Error('original'), replacement=Error('replacement');
  const source=new w.Observable(s=>s.error(original));
  await assert.rejects(source.catch(error=>{assert.equal(error,original);return new w.Observable(s=>s.error(replacement));}).toArray(),error=>error===replacement);
});

test('Observable rejects invalid callbacks, dictionaries and subscriber calls before source work', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true,domConformance:'spec'});let runs=0,sink;
  const source=new w.Observable(s=>{runs++;sink=s;});
  for(const name of ['map','filter','flatMap','switchMap','catch','finally','take','drop','takeUntil'])assert.throws(()=>source[name](),TypeError);
  for(const value of [false,1,'bad',Symbol('bad')]) {
    assert.throws(()=>source.subscribe(value),TypeError);
    assert.throws(()=>source.subscribe(null,value),TypeError);
    assert.throws(()=>source.inspect(value),TypeError);
  }
  assert.equal(runs,0);
  source.subscribe(null,{signal:null});
  assert.throws(()=>sink.next(),TypeError);assert.throws(()=>sink.error(),TypeError);assert.throws(()=>sink.addTeardown(),TypeError);
  sink.complete();sink.complete();sink.next(1);assert.equal(sink.active,false);
  assert.throws(()=>w.Observable.from(),TypeError);
  for(const value of [null,1,false])assert.throws(()=>w.Observable.from(value),TypeError);
  assert.deepEqual(await w.Observable.from([]).toArray({signal:null}),[]);
  assert.throws(()=>new w.EventTarget().when(),TypeError);
  assert.throws(()=>new w.EventTarget().when(Symbol('type')),TypeError);
});

test('source exceptions and pre-aborted additional observers preserve active subscription', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true}),error=Error('source');let sink;
  await assert.rejects(new w.Observable(()=>{throw error}).toArray(),reason=>reason===error);
  assert.doesNotThrow(()=>new w.Observable(s=>{s.complete();throw error}).subscribe());
  const source=new w.Observable(s=>{sink=s;}),first=new w.AbortController(),second=new w.AbortController();
  let firstCalls=0,secondCalls=0;
  source.subscribe(()=>firstCalls++,{signal:first.signal});second.abort();
  source.subscribe(()=>secondCalls++,{signal:second.signal});sink.next(1);
  assert.equal(firstCalls,1);assert.equal(secondCalls,0);assert.equal(sink.active,true);first.abort();
});

test('observer removal during next skips its pending callback and options preserve passive semantics', () => {
  const {window:w}=createEnvironment(undefined,{observable:true,domConformance:'spec'});let sink;
  const controller=new w.AbortController(),source=new w.Observable(s=>{sink=s;}),seen=[];
  source.subscribe(()=>{seen.push('first');controller.abort();});
  source.subscribe(()=>seen.push('removed'),{signal:controller.signal});sink.next(1);sink.complete();
  assert.deepEqual(seen,['first']);
  for(const passive of [true,false]) {
    const target=new w.EventTarget();target.when('x',{capture:true,passive}).subscribe(event=>event.preventDefault());
    const event=new w.Event('x',{cancelable:true});target.dispatchEvent(event);assert.equal(event.defaultPrevented,!passive);
  }
});

test('async iterator records can be synchronous and pending delivery stops after cancellation', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true});let index=0;
  const plain={[Symbol.asyncIterator](){return {next(){return index++?{done:true}:{value:3,done:false}}}}};
  assert.deepEqual(await w.Observable.from(plain).toArray(),[3]);
  let resolve;const controller=new w.AbortController(),seen=[];
  const input={[Symbol.asyncIterator](){return {next(){return new Promise(done=>{resolve=done;});},return(){return {done:true}}}}};
  w.Observable.from(input).subscribe(value=>seen.push(value),{signal:controller.signal});
  controller.abort();resolve({value:4,done:false});await new Promise(done=>setImmediate(done));assert.deepEqual(seen,[]);
});

test('Observable install preserves existing interfaces and declines missing host capability', async () => {
  const {installObservable}=await import('../src/runtime/observable.mjs');
  const {window:w}=createEnvironment(undefined,{observable:true}),original=w.Observable;
  installObservable(w);assert.equal(w.Observable,original);
  const Subscriber=function ExistingSubscriber(){},provided={Subscriber};
  installObservable(provided);assert.equal(provided.Subscriber,Subscriber);assert.equal(provided.Observable,undefined);
  const bare={};installObservable(bare);assert.equal(bare.Observable,undefined);
});

test('empty switchMap completes and invalid iterator return does not replace first value', async () => {
  const {window:w}=createEnvironment(undefined,{observable:true});
  assert.deepEqual(await w.Observable.from([]).switchMap(value=>[value]).toArray(),[]);
  let closed=0;
  const input={[Symbol.iterator](){return {next(){return {value:4,done:false}},return(){closed++;return 1}}}};
  assert.equal(await w.Observable.from(input).first(),4);assert.equal(closed,1);
});
