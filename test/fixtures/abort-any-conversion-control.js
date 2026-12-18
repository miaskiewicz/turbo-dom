(function(AbortSignal, AbortController) {
  const out = {};
  const source = AbortSignal.abort('real');
  Object.defineProperties(source, {reason:{get(){throw Error('guest reason');}}, aborted:{get(){throw Error('guest aborted');}}});
  try {out.already = AbortSignal.any([source]).reason;} catch (error) {out.already = error.message;}
  const controller = new AbortController(), live = AbortSignal.any([controller.signal]);
  Object.defineProperty(controller.signal, 'reason', {get(){throw Error('guest live reason');}});
  controller.abort('live'); out.live = live.reason;
  let reads = 0, calls = 0;
  const sequence = {get [Symbol.iterator]() {reads++; if (reads > 1) throw Error('second lookup'); return function() {calls++; out.iteratorThis = this === sequence; return [][Symbol.iterator]();};}};
  try {AbortSignal.any(sequence); out.sequence = 'ok';} catch (error) {out.sequence = error.message;}
  out.reads = reads; out.calls = calls;
  const log = [];
  function* invalid() {try {yield {}; log.push('after'); throw Error('later');} finally {log.push('finally');}}
  try {AbortSignal.any(invalid());} catch (error) {out.invalidItem = error.name;}
  out.invalidLog = log;
  out.primitiveInputs = ['', 'abc', 1, null, undefined].map(value => {try {AbortSignal.any(value); return 'ok';} catch (error) {return error.name;}});
  const nextLog = [];
  const iterable = {[Symbol.iterator]() {let index = 0; return {get next() {nextLog.push('next getter'); return function() {nextLog.push('next call'); return index++ === 0 ? {value:AbortSignal.abort('first'), done:false} : {done:true};};}};}};
  out.nextReason = AbortSignal.any(iterable).reason; out.nextLog = nextLog;
  out.badIterators = [() => 1, () => ({next(){return 1;}}), () => ({next:1})].map(method => {try {AbortSignal.any({[Symbol.iterator]:method}); return 'ok';} catch (error) {return error.name;}});
  try {AbortSignal.any({}); out.noIterator = 'ok';} catch (error) {out.noIterator = error.name;}
  const callableSequence = function() {};
  callableSequence[Symbol.iterator] = function() {
    const iterator = function() {}; let index = 0;
    iterator.next = function() {
      const step = function() {}; step.done = index++ > 0;
      if (!step.done) step.value = AbortSignal.abort('callable');
      return step;
    };
    return iterator;
  };
  out.callableReason = AbortSignal.any(callableSequence).reason;
  out.nullIterators = [() => null, () => ({next(){return null;}})].map(method => {try {AbortSignal.any({[Symbol.iterator]:method}); return 'ok';} catch (error) {return error.name;}});
  return out;
})
