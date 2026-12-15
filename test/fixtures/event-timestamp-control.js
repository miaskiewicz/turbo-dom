(function(window) {
  const Event=window.Event, perf=window.performance, descriptor=Object.getOwnPropertyDescriptor(Event.prototype,'timeStamp');
  const before=perf.now(), event=new Event('x'), after=perf.now(), initial=event.timeStamp;
  let brand; try { descriptor.get.call({}); } catch (error) { brand=error.name; }
  let calls=0; const old=Object.getOwnPropertyDescriptor(perf,'now');
  Object.defineProperty(perf,'now',{configurable:true,value(){calls++;throw Error('guest');}});
  const next=new Event('x');
  if(old) Object.defineProperty(perf,'now',old); else delete perf.now;
  try { event.timeStamp=-1; } catch {}
  return {ordered:before<=initial && initial<=after,positive:next.timeStamp>0,guestCalls:calls,accessor:!!descriptor.get&&!descriptor.set,own:Object.hasOwn(event,'timeStamp'),unchanged:event.timeStamp===initial,brand};
})
