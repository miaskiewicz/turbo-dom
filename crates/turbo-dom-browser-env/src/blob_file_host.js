// Opt-in byte-backed Blob/File service. This factory runs before page code.
// Its private records are isolate-wide, so same-isolate realms share brands.
((bridge, nativeNewline) => {
  'use strict';
  const apply = Reflect.apply, define = Object.defineProperty, create = Object.create;
  const own = Object.hasOwn, freeze = Object.freeze, NativeString = String;
  const U8 = Uint8Array, AB = ArrayBuffer, isView = ArrayBuffer.isView;
  const setBytes = Uint8Array.prototype.set;
  const abLength = Object.getOwnPropertyDescriptor(AB.prototype, 'byteLength').get;
  const typedProto = Object.getPrototypeOf(U8.prototype);
  const typedBuffer = Object.getOwnPropertyDescriptor(typedProto, 'buffer').get;
  const typedOffset = Object.getOwnPropertyDescriptor(typedProto, 'byteOffset').get;
  const typedByteLength = Object.getOwnPropertyDescriptor(typedProto, 'byteLength').get;
  const dataBuffer = Object.getOwnPropertyDescriptor(DataView.prototype, 'buffer').get;
  const dataOffset = Object.getOwnPropertyDescriptor(DataView.prototype, 'byteOffset').get;
  const dataLength = Object.getOwnPropertyDescriptor(DataView.prototype, 'byteLength').get;
  const encoder = new TextEncoder(), decoder = new TextDecoder();
  const encode = TextEncoder.prototype.encode, decode = TextDecoder.prototype.decode;
  const toWellFormed = String.prototype.toWellFormed, lower = String.prototype.toLowerCase, charCodeAt = String.prototype.charCodeAt;
  const TypeErrorClass = TypeError, NativeNumber = Number, NativeDate = Date, now = Date.now;
  const isFiniteNumber = Number.isFinite, trunc = Math.trunc, min = Math.min, max = Math.max;
  const int64 = BigInt.asIntN, BigIntValue = BigInt;
  const usv = value => {
    if (typeof value === 'symbol') throw new TypeErrorClass('Cannot convert a Symbol value to a string');
    return apply(toWellFormed, NativeString(value), []);
  };
  const mime = value => {
    value = value === undefined ? '' : usv(value);
    for (let i=0; i<value.length; i++) { const code=apply(charCodeAt,value,[i]); if (code<32 || code>126) return ''; }
    return apply(lower, value, []);
  };
  function map(brand) {
    return {
      get(value) {
        if (value === null || (typeof value !== 'object' && typeof value !== 'function')) return undefined;
        const record = bridge('get', value);
        return record && own(record, 'runtime') ? record.runtime[brand] : undefined;
      },
      set(value, state) {
        let record = bridge('get', value);
        if (!record) { record=create(null); record.kind='runtime'; if (!bridge('set',value,record)) throw new TypeErrorClass('Private record is unavailable'); }
        if (!own(record,'runtime')) define(record,'runtime',{value:create(null)});
        define(record.runtime,brand,{value:state,writable:true,configurable:true});
      }
    };
  }
  const blobs=map('Blob'), files=map('File');
  const read = receiver => {const state=blobs.get(receiver); if(!state)throw new TypeErrorClass('Illegal invocation'); return state;};
  const file = receiver => {const state=files.get(receiver); if(!state)throw new TypeErrorClass('Illegal invocation'); return state;};
  const byteLength = bytes => apply(typedByteLength,bytes,[]);
  const copyRange = (bytes,start,end) => {const result=new U8(end-start);for(let i=start;i<end;i++)result[i-start]=bytes[i];return result;};
  const copy = bytes => copyRange(bytes,0,byteLength(bytes));
  const bufferBytes = part => {
    if (isView(part)) {
      let buffer, offset, length;
      try {buffer=apply(typedBuffer,part,[]);offset=apply(typedOffset,part,[]);length=apply(typedByteLength,part,[]);}
      catch (_) {buffer=apply(dataBuffer,part,[]);offset=apply(dataOffset,part,[]);length=apply(dataLength,part,[]);}
      return copy(new U8(buffer,offset,length));
    }
    let size;
    try {size=apply(abLength,part,[]);} catch (_) {return null;}
    return copy(new U8(part,0,size));
  };
  const internalFile = create(null);
  function collectParts(parts) {
    const chunks=[];
    for (const part of parts) {
      const existing=blobs.get(part);
      let value=existing ? existing.bytes : bufferBytes(part);
      if (value===null) value=usv(part);
      define(chunks,chunks.length,{value,writable:true,enumerable:true,configurable:true});
    }
    return chunks;
  }
  function nativeLines(value) {
    let result='';
    for (let i=0;i<value.length;i++) {
      const code=apply(charCodeAt,value,[i]);
      if (code===13) { if (i+1<value.length && apply(charCodeAt,value,[i+1])===10) i++; result+=nativeNewline; }
      else if (code===10) result+=nativeNewline;
      else result+=value[i];
    }
    return result;
  }
  function buildBytes(chunks,endings) {
    let size=0;
    for(let i=0;i<chunks.length;i++) {
      if (typeof chunks[i]==='string') chunks[i]=apply(encode,encoder,[endings==='native'?nativeLines(chunks[i]):chunks[i]]);
      size+=byteLength(chunks[i]);
    }
    const bytes=new U8(size);let offset=0;
    for (let i=0;i<chunks.length;i++){apply(setBytes,bytes,[chunks[i],offset]);offset+=byteLength(chunks[i]);}
    return bytes;
  }
  function optionsType(options) {
    options=options==null?{}:options;
    if (typeof options !== 'object' && typeof options !== 'function') throw new TypeErrorClass('Blob options must be a dictionary');
    let endings=options.endings;
    if (endings !== undefined) { endings=usv(endings); if (endings !== 'transparent' && endings !== 'native') throw new TypeErrorClass('Invalid endings'); }
    return {type:mime(options.type),endings};
  }
  class Blob {
    constructor(parts=[], options={}) {
      if (parts===internalFile) return;
      const chunks=collectParts(parts), settings=optionsType(options);
      blobs.set(this,{bytes:buildBytes(chunks,settings.endings),type:settings.type});
    }
    get size(){return byteLength(read(this).bytes);}
    get type(){return read(this).type;}
    async arrayBuffer(){return apply(typedBuffer,copy(read(this).bytes),[]);}
    async bytes(){return copy(read(this).bytes);}
    async text(){return apply(decode,decoder,[read(this).bytes]);}
    slice(start=0,end=undefined,type='') {
      const state=read(this), size=byteLength(state.bytes);
      start=+start; end=end===undefined?size:+end;
      if (!start || start!==start) start=0; else start=trunc(start);
      if (!end || end!==end) end=0; else end=trunc(end);
      start=start<0?max(size+start,0):min(start,size);
      end=end<0?max(size+end,0):min(end,size);
      const out=create(Blob.prototype); blobs.set(out,{bytes:copyRange(state.bytes,start,max(start,end)),type:mime(type)}); return out;
    }
  }
  class File extends Blob {
    constructor(parts,name,options={}) {
      if(arguments.length<2)throw new TypeErrorClass('File requires two arguments');
      const chunks=collectParts(parts), filename=usv(name);
      const settings=optionsType(options), modified=options==null?undefined:options.lastModified;
      let time=modified===undefined?now():+modified;
      if(!isFiniteNumber(time)) time=0; else time=NativeNumber(int64(64,BigIntValue(trunc(time))));
      const bytes=buildBytes(chunks,settings.endings);
      super(internalFile); blobs.set(this,{bytes,type:settings.type}); files.set(this,{name:filename,lastModified:time});
    }
    get name(){return file(this).name;}
    get lastModified(){return file(this).lastModified;}
    get lastModifiedDate(){return new NativeDate(file(this).lastModified);}
    get webkitRelativePath(){file(this);return '';}
  }
  const orderInterface = (prototype, names) => {
    const descriptors=Object.getOwnPropertyDescriptors(prototype);
    for (const name of names) {descriptors[name].enumerable=true;delete prototype[name];}
    delete prototype.constructor;
    for (const name of names) define(prototype,name,descriptors[name]);
    define(prototype,'constructor',descriptors.constructor);
  };
  orderInterface(Blob.prototype,['size','type','arrayBuffer','slice','text','bytes']);
  orderInterface(File.prototype,['name','lastModified','lastModifiedDate','webkitRelativePath']);
  define(Blob.prototype,Symbol.toStringTag,{value:'Blob',configurable:true});
  define(File.prototype,Symbol.toStringTag,{value:'File',configurable:true});
  const isBlob = value => !!blobs.get(value);
  const toFile = (value,name,provided) => {
    const state=read(value), prior=files.get(value);
    if(prior && !provided)return value;
    const out=create(File.prototype);blobs.set(out,state);
    files.set(out,{name:provided?name:'blob',lastModified:prior?prior.lastModified:now()});return out;
  };
  const snapshot = value => {const state=files.get(value);return state?freeze({kind:'file',value,name:state.name}):null;};
  return {Blob,File,isBlob,toFile,snapshot};
})
