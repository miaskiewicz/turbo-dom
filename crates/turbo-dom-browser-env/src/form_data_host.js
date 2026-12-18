// A FormData implementation over native form entries and host-owned Blob/File authority.
// This factory runs before page script; none of its bridge functions are exposed.
((bridge, isBlob, toFile, snapshotFile) => {
  'use strict';
  const apply = Reflect.apply, define = Object.defineProperty, create = Object.create;
  const own = Object.hasOwn, freeze = Object.freeze, NativeString = String;
  const toWellFormed = String.prototype.toWellFormed, splice = Array.prototype.splice;
  const TypeErrorClass = TypeError;
  const usv = value => {
    if (typeof value === 'symbol') throw new TypeErrorClass('Cannot convert a Symbol value to a string');
    return apply(toWellFormed, NativeString(value), []);
  };
  const push = (array, item) => define(array, array.length, {__proto__:null,value:item,writable:true,enumerable:true,configurable:true});
  const pair = (a,b) => {const result=[];push(result,a);push(result,b);return result;};
  function map(brand) {
    return {
      get(value) {
        if (value === null || (typeof value !== 'object' && typeof value !== 'function')) return undefined;
        const record = bridge('get', value);
        return record && own(record, 'runtime') ? record.runtime[brand] : undefined;
      },
      set(value, state) {
        let record = bridge('get', value);
        if (!record) { record = create(null); record.kind = 'runtime'; if (!bridge('set', value, record)) throw new TypeErrorClass('Private record is unavailable'); }
        if (!own(record, 'runtime')) define(record, 'runtime', {value:create(null)});
        record.runtime[brand] = state;
      },
    };
  }
  const records = map('FormData'), iterators = map('FormData Iterator');
  const entries = receiver => {
    const record = records.get(receiver);
    if (!record) throw new TypeErrorClass('Illegal invocation');
    return record.entries;
  };
  const value = (input, filename, hasFilename) => {
    if (isBlob(input)) {
      const provided = hasFilename && filename !== undefined;
      return toFile(input, provided ? usv(filename) : undefined, provided);
    }
    if (hasFilename) throw new TypeErrorClass('The third argument requires a Blob');
    return usv(input);
  };
  const iteratorPrototype = create(Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())));
  define(iteratorPrototype, Symbol.toStringTag, {value:'FormData Iterator', configurable:true});
  define(iteratorPrototype, 'next', {value:function next() {
    const state = iterators.get(this);
    if (!state) throw new TypeErrorClass('Illegal invocation');
    const rows = entries(state.receiver);
    if (state.index >= rows.length) return {value:undefined, done:true};
    const row = rows[state.index++];
    return {value:state.kind === 'key' ? row[0] : state.kind === 'value' ? row[1] : pair(row[0], row[1]), done:false};
  }, writable:true, enumerable:true, configurable:true});
  const iterator = (receiver, kind) => {
    entries(receiver);
    const object = create(iteratorPrototype); iterators.set(object, {receiver, kind, index:0}); return object;
  };
  let prototype;
  const alias = record => { const object = create(prototype); records.set(object, record); return object; };
  class FormData {
    constructor(form = undefined, submitter = undefined) {
      const rows = bridge('begin', form, submitter);
      if (rows === undefined) throw new TypeErrorClass('Native form entry list is unavailable');
      try {
        const list = [];
        for (let i=0; i<rows.length; i++) push(list,pair(usv(rows[i][0]), value(rows[i][1], undefined, false)));
        const record = {entries:list}; records.set(this, record);
        if (form !== undefined && !bridge('event', form, alias(record))) throw new TypeErrorClass('FormData event dispatch failed');
      } finally { bridge('finish', form); }
    }
    append(name, input, filename = undefined) { const rows=entries(this); if(arguments.length<2)throw new TypeErrorClass('FormData.append requires two arguments'); push(rows,pair(usv(name),value(input,filename,arguments.length>2))); }
    set(name, input, filename = undefined) { const rows=entries(this);if(arguments.length<2)throw new TypeErrorClass('FormData.set requires two arguments');name=usv(name);input=value(input,filename,arguments.length>2);let first=-1;for(let i=0;i<rows.length;i++)if(rows[i][0]===name){if(first<0){first=i;rows[i]=pair(name,input);}else{apply(splice,rows,[i,1]);i--;}}if(first<0)push(rows,pair(name,input)); }
    get(name) {const rows=entries(this);if(!arguments.length)throw new TypeErrorClass('FormData.get requires an argument');name=usv(name);for(let i=0;i<rows.length;i++)if(rows[i][0]===name)return rows[i][1];return null;}
    getAll(name) {const rows=entries(this);if(!arguments.length)throw new TypeErrorClass('FormData.getAll requires an argument');name=usv(name);const out=[];for(let i=0;i<rows.length;i++)if(rows[i][0]===name)push(out,rows[i][1]);return out;}
    has(name) {const rows=entries(this);if(!arguments.length)throw new TypeErrorClass('FormData.has requires an argument');name=usv(name);for(let i=0;i<rows.length;i++)if(rows[i][0]===name)return true;return false;}
    delete(name) {const rows=entries(this);if(!arguments.length)throw new TypeErrorClass('FormData.delete requires an argument');name=usv(name);for(let i=rows.length-1;i>=0;i--)if(rows[i][0]===name)apply(splice,rows,[i,1]);}
    forEach(callback, thisArg = undefined) {const rows=entries(this);if(typeof callback!=='function')throw new TypeErrorClass('FormData.forEach requires a function');for(let i=0;i<rows.length;i++)apply(callback,thisArg,[rows[i][1],rows[i][0],this]);}
    keys() {return iterator(this,'key');}
    values() {return iterator(this,'value');}
    entries() {return iterator(this,'entry');}
  }
  prototype=FormData.prototype;
  define(prototype, Symbol.iterator, {value:prototype.entries,writable:true,configurable:true});
  define(prototype, Symbol.toStringTag, {value:'FormData',configurable:true});
  const names = ['append','delete','get','getAll','has','set','entries','forEach','keys','values'];
  const descriptors = Object.getOwnPropertyDescriptors(prototype);
  for (const name of names) { descriptors[name].enumerable=true; delete prototype[name]; }
  delete prototype.constructor;
  for (const name of names) define(prototype,name,descriptors[name]);
  define(prototype,'constructor',descriptors.constructor);
  const snapshot = item => {
    const record=records.get(item);
    if(record){const rows=[];for(let i=0;i<record.entries.length;i++)push(rows,freeze(pair(record.entries[i][0],record.entries[i][1])));return freeze({kind:'formdata',entries:freeze(rows)});}
    return snapshotFile(item);
  };
  return {FormData,snapshot};
})
