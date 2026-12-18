// Entangled ports use the embedder's trusted task scheduler and V8 cloning.
(() => {
  'use strict';
  const g=globalThis, ns=__tsNs, schedule=g.__messageChannelSchedule,
    dispatch=g.__messageChannelDispatch, record=g.__messageChannelRecord, sameRealm=g.__messageChannelSameRealm,
    clone=g.__messageChannelClone, Base=ns.eventTargetConstructor,
    MessageEventType=g.MessageEvent, Exception=ns.DOMException, portBrand=g.__messagePortBrand,
    define=Object.defineProperty, getDescriptor=Object.getOwnPropertyDescriptor, setPrototype=Object.setPrototypeOf, apply=Reflect.apply, TypeErrorValue=TypeError, RangeErrorValue=RangeError, iterator=Symbol.iterator,
    SetValue=Set, setHas=Set.prototype.has, setAdd=Set.prototype.add, setDelete=Set.prototype.delete, setEach=Set.prototype.forEach, setClear=Set.prototype.clear,
    isArray=Array.isArray;
  delete g.__messagePortBrand; ns.messageEventPortBrand=portBrand;
  delete g.__messageChannelSchedule;delete g.__messageChannelDispatch;
  delete g.__messageChannelRecord;delete g.__messageChannelClone;delete g.__messageChannelSameRealm;
  const key={}, handler=ns.messagePortHandler, pending=new Set();
  let active=true;
  ns.retireMessagePorts=()=>{active=false;apply(setClear,pending,[]);};
  ns.resumeMessagePorts=()=>{const list=[];setPrototype(list,null);apply(setEach,pending,[s=>{list[list.length]=s;}]);for(let i=0;i<list.length;i++)enqueue(list[i]);};
  function state(port){const s=record(port);if(!s||s.kind!=='port')throw new TypeErrorValue('Illegal invocation');return s;}
  function enqueue(s){
    if(!active||!s.started||s.closed||s.scheduled||!s.head)return;
    s.scheduled=true;
    apply(setDelete,pending,[s]);
    if(!schedule(()=>{
      s.scheduled=false;
      if(!active||s.closed){s.head=s.tail=null;s.bytes=s.count=0;return;}
      const item=s.head;if(!item)return;
      s.head=item.next;if(!s.head)s.tail=null;s.bytes-=item.bytes;s.count--;
      const init={__proto__:null,data:item.value,ports:item.ports};
      dispatch(new MessageEventType('message',init),s.port);
      enqueue(s);
    })){s.scheduled=false;apply(setAdd,pending,[s]);}
  }
  class MessagePort extends Base {
    constructor(token){if(token!==key)throw new TypeErrorValue('Illegal constructor');super();}
    postMessage(value,options){
      const s=state(this);
      if(!arguments.length)throw new TypeErrorValue('1 argument required');
      let transfer=options;
      if(options!==undefined&&options!==null&&!isArray(options)){if(typeof options!=='object'&&typeof options!=='function')throw new TypeErrorValue('Invalid options');transfer=options[iterator]===undefined?options.transfer:options;}
      const transfers=[];setPrototype(transfers,null);
      if(transfer!==undefined&&transfer!==null){
        let transferCount=0; for(const item of transfer){if((typeof item!=='object'&&typeof item!=='function')||item===null)throw new TypeErrorValue('Invalid transferable');if(++transferCount>4096)throw new RangeErrorValue('Transfer list exceeds budget');transfers[transfers.length]=item;}
      }
      if(s.closed)return;
      const other=s.peer;
      const admit=size=>{if(other&&!other.closed&&(other.count>=4096||other.bytes+size>4194304))throw new RangeErrorValue('MessagePort queue exceeds the serialized budget');};
      const commit=(before,after)=>{
        const plans=[],seen=new SetValue();setPrototype(plans,null);let copiedBytes=0,copiedMessages=0;
        function prepare(sources,targets,depth){
          if(depth>32)throw new Exception('Port transfer graph exceeds depth budget','NotSupportedError');
          const first=plans.length;
          for(let i=0;i<sources.length;i++){
            const old=record(sources[i]),next=record(targets[i]);
            if(!old||old.kind!=='port'||old.moved)throw new Exception('Invalid transferred port','DataCloneError');
            if(apply(setHas,seen,[old.port])||plans.length>=4096)throw new Exception('Port transfer graph is repeated or too large','NotSupportedError');
            apply(setAdd,seen,[old.port]);plans[plans.length]={__proto__:null,old,next,source:sources[i],target:targets[i],queue:null};
          }
          for(let i=0;i<sources.length;i++){
            const entry=plans[first+i],old=entry.old;
            if(old.head&&!sameRealm(entry.source,entry.target)){
              const queue={__proto__:null,head:null,tail:null,bytes:0};entry.queue=queue;
              for(let item=old.head;item;item=item.next){
                if(++copiedMessages>4096)throw new RangeErrorValue('Queued transfer exceeds the message budget');
                const copy=clone(item.value,entry.target,item.ports,()=>{},entry.target,(a,b)=>prepare(a,b,depth+1));
                copiedBytes+=copy.bytes;if(copiedBytes>4194304)throw new RangeErrorValue('Queued transfer exceeds the copy budget');
                const node={__proto__:null,value:copy.value,ports:copy.ports,bytes:copy.bytes,next:null};
                if(queue.tail)queue.tail.next=node;else queue.head=node;queue.tail=node;queue.bytes+=copy.bytes;
              }
            }
          }
        }
        // Check the whole graph without recursive JS/native clone frames first.
        // Validation cannot detach buffers or change source port queues.
        const work=[],visited=new SetValue();setPrototype(work,null);let nodes=0,messages=0;
        function push(source,target,depth){
          if(nodes+work.length>=4096)throw new Exception('Port transfer graph is repeated or too large','NotSupportedError');
          work[work.length]={__proto__:null,source,target,depth};
        }
        for(let i=before.length-1;i>=0;i--)push(before[i],after[i],0);
        while(work.length){
          const entry=work[work.length-1];work.length--;
          if(entry.depth>32)throw new Exception('Port transfer graph exceeds depth budget','NotSupportedError');
          const old=record(entry.source);
          if(!old||old.kind!=='port'||old.moved)throw new Exception('Invalid transferred port','DataCloneError');
          if(apply(setHas,visited,[old.port]))throw new Exception('Port transfer graph is repeated or too large','NotSupportedError');
          apply(setAdd,visited,[old.port]);nodes++;
          if(old.head&&!sameRealm(entry.source,entry.target)){
            for(let item=old.head;item;item=item.next){
              if(++messages>4096)throw new RangeErrorValue('Queued transfer exceeds the message budget');
              if(entry.depth>=32)throw new Exception('Port transfer graph exceeds depth budget','NotSupportedError');
              for(let i=item.ports.length-1;i>=0;i--)push(item.ports[i],entry.target,entry.depth+1);
            }
          }
        }
        prepare(before,after,0);
        for(let i=0;i<plans.length;i++){
          const entry=plans[i],old=entry.old,next=entry.next,queue=entry.queue;old.cancel();
          next.peer=old.peer;next.head=queue?queue.head:old.head;next.tail=queue?queue.tail:old.tail;next.bytes=queue?queue.bytes:old.bytes;next.count=old.count;next.closed=old.closed;
          if(next.peer)next.peer.peer=next;
          old.moved=true;old.closed=true;old.peer=null;old.head=old.tail=null;old.bytes=old.count=0;
        }
      };
      let packet=clone(value,other?other.port:this,transfers,admit,this,commit);
      if(!other||other.closed)return;
      if(other.count>=4096||other.bytes+packet.bytes>4194304)throw new RangeErrorValue('MessagePort queue exceeds the serialized budget');
      const item={__proto__:null,value:packet.value,bytes:packet.bytes,ports:packet.ports,next:null};
      other.count++;other.bytes+=packet.bytes;
      if(other.tail)other.tail.next=item;else other.head=item;
      other.tail=item;other.wake();
    }
    start(){const s=state(this);s.started=true;s.wake();}
    close(){const s=state(this);s.closed=true;s.cancel();s.head=s.tail=null;s.bytes=s.count=0;if(s.peer)s.peer.peer=null;s.peer=null;}
    get onmessage(){state(this);return handler(this,'message',null,false);}
    set onmessage(value){const s=state(this);handler(this,'message',value,true);s.started=true;s.wake();}
    get onmessageerror(){state(this);return handler(this,'messageerror',null,false);}
    set onmessageerror(value){state(this);handler(this,'messageerror',value,true);}
  }
  // Web IDL members are enumerable and the constructor follows the members.
  const portNames=['onmessage','onmessageerror','close','postMessage','start'], portMembers=Object.create(null);
  for(let i=0;i<portNames.length;i++){portMembers[i]=getDescriptor(MessagePort.prototype,portNames[i]);delete MessagePort.prototype[portNames[i]];}
  delete MessagePort.prototype.constructor;
  for(let i=0;i<portNames.length;i++){portMembers[i].enumerable=true;define(MessagePort.prototype,portNames[i],portMembers[i]);}
  define(MessagePort.prototype,'constructor',{value:MessagePort,writable:true,configurable:true});
  define(MessagePort,'length',{value:0,configurable:true});define(MessagePort.prototype.postMessage,'length',{value:1,configurable:true});
  define(MessagePort.prototype,Symbol.toStringTag,{value:'MessagePort',configurable:true});
  ns.makeTransferredMessagePort=()=>{
    const port=new MessagePort(key),s={__proto__:null,kind:'port',port,peer:null,head:null,tail:null,bytes:0,count:0,started:false,closed:false,moved:false,scheduled:false,wake:null,cancel:null};
    s.wake=()=>enqueue(s);s.cancel=()=>apply(setDelete,pending,[s]);record(port,s);return port;
  };
  class MessageChannel {
    constructor(){
      const a=new MessagePort(key),b=new MessagePort(key),
        sa={__proto__:null,kind:'port',port:a,peer:null,head:null,tail:null,bytes:0,count:0,started:false,closed:false,scheduled:false,wake:null,cancel:null},
        sb={__proto__:null,kind:'port',port:b,peer:sa,head:null,tail:null,bytes:0,count:0,started:false,closed:false,scheduled:false,wake:null,cancel:null};
      sa.peer=sb;sa.wake=()=>enqueue(sa);sb.wake=()=>enqueue(sb);sa.cancel=()=>apply(setDelete,pending,[sa]);sb.cancel=()=>apply(setDelete,pending,[sb]);record(a,sa);record(b,sb);
      const pair={__proto__:null,kind:'channel',port1:a,port2:b};record(this,pair);
    }
    get port1(){const s=record(this);if(!s||s.kind!=='channel')throw new TypeErrorValue('Illegal invocation');return s.port1;}
    get port2(){const s=record(this);if(!s||s.kind!=='channel')throw new TypeErrorValue('Illegal invocation');return s.port2;}
  }
  const port1=getDescriptor(MessageChannel.prototype,'port1'),port2=getDescriptor(MessageChannel.prototype,'port2');
  delete MessageChannel.prototype.port1;delete MessageChannel.prototype.port2;delete MessageChannel.prototype.constructor;
  port1.enumerable=port2.enumerable=true;define(MessageChannel.prototype,'port1',port1);define(MessageChannel.prototype,'port2',port2);
  define(MessageChannel.prototype,'constructor',{value:MessageChannel,writable:true,configurable:true});
  define(MessageChannel.prototype,Symbol.toStringTag,{value:'MessageChannel',configurable:true});
  define(g,'MessagePort',{value:MessagePort,writable:true,configurable:true});
  define(g,'MessageChannel',{value:MessageChannel,writable:true,configurable:true});
})();
