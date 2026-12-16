(function () {
  const g = globalThis;
  const ReadonlyTypeError = g.TypeError;
  const ns = __tsNs, specMode = ns.domSpecMode;
  const native = g.__documentBasicsNative;
  delete g.__documentBasicsNative;
  const selectorDiagnostic = g.__selectorDiagnostic;
  delete g.__selectorDiagnostic;
  const nativeGetRecord=g.__getCollectionRecord, nativeSetRecord=g.__setCollectionRecord;
  // This realm's records, memoized in JS: a read of one of its own collections makes no
  // native call (another realm's collection still reads the V8-private record).
  const ownRecords=new WeakMap(), ownRecordGet=WeakMap.prototype.get, ownRecordSet=WeakMap.prototype.set;
  const getRecord=object=>{const own=typeof object==='object'&&object!==null?apply(ownRecordGet,ownRecords,[object]):undefined;return own!==undefined?own:nativeGetRecord(object);};
  const setRecord=(object,record)=>{apply(ownRecordSet,ownRecords,[object,record]);return nativeSetRecord(object,record);};
  delete g.__getCollectionRecord; delete g.__setCollectionRecord;
  const make = ns.makeNativeFunction;
  const type = Object.getOwnPropertyDescriptor(g.Node.prototype, 'nodeType').get;
  const rawChildren = Object.getOwnPropertyDescriptor(g.Node.prototype, 'childNodes').get;
  const tag = Object.getOwnPropertyDescriptor(g.Element.prototype, 'tagName').get;
  const namespace = Object.getOwnPropertyDescriptor(g.Element.prototype, 'namespaceURI').get;
  const getAttribute = g.Element.prototype.getAttribute;
  const hasAttribute = g.Element.prototype.hasAttribute;
  const setAttribute = g.Element.prototype.setAttribute;
  const html = 'http://www.w3.org/1999/xhtml';
  const StringValue = String;
  const string = value => { if (typeof value === 'symbol') throw new TypeError('Cannot convert a Symbol to a string'); return StringValue(value); };
  const check = (receiver, allowed) => { const kind = apply(type, receiver, []); for (let i = 0; i < allowed.length; i++) if (allowed[i] === kind) return; throw new TypeError('Illegal invocation'); };
  const state = document => native('state', document);
  const property = (proto, name, read, write) => {
    const descriptor = { configurable: true, enumerable: true, get: make(read, 'get ' + name, 0) };
    if (write) descriptor.set = make(write, 'set ' + name, 1);
    Object.defineProperty(proto, name, descriptor);
  };
  const method = (proto, name, delegate, arity) => Object.defineProperty(proto, name, { value: make(delegate, name, arity), writable: true, enumerable: true, configurable: true });
  const apply = Reflect.apply, ErrorType = TypeError;
  // Intrinsics captured at install time: page-replaced builtins never reach the engine's
  // own paths (miaskiewicz/turbo-dom#172).
  const call = (f, receiver, ...rest) => apply(f, receiver, rest);
  const sliceText = String.prototype.slice, textIncludes = String.prototype.includes, regExec = RegExp.prototype.exec, charCodeAt = String.prototype.charCodeAt, fromCharCode = String.fromCharCode;
  const localNameOf = Object.getOwnPropertyDescriptor(g.Element.prototype, 'localName').get;
  const local = node => apply(localNameOf, node, []);
  // The ASCII-whitespace-separated tokens of a string (HTML's split on ASCII whitespace).
  const asciiTokens = text => { const out = []; let token = ''; for (let i = 0; i <= text.length; i++) { const c = i < text.length ? apply(charCodeAt, text, [i]) : 32; if (c === 32 || c === 9 || c === 10 || c === 12 || c === 13) { if (token) out[out.length] = token; token = ''; } else token += text[i]; } return out; };
  const focusableTags = { __proto__: null, A: 1, INPUT: 1, BUTTON: 1, SELECT: 1, TEXTAREA: 1, IFRAME: 1, OBJECT: 1, AUDIO: 1, VIDEO: 1 };
  const test = (pattern, text) => { pattern.lastIndex = 0; return apply(regExec, pattern, [text]) !== null; };
  const asciiLower = text => { let out = ''; for (let i = 0; i < text.length; i++) { const c = apply(charCodeAt, text, [i]); out += c >= 65 && c <= 90 ? fromCharCode(c + 32) : text[i]; } return out; };
  const firstChild = (node, match) => { const children = call(rawChildren, node); for (let i = 0; i < children.length; i++) { const child = children[i]; if (match(child)) return child; } return null; };
  const documentElementOf = document => firstChild(document, node => call(type, node) === 1);
  // HTML's obsolete Document methods explicitly preserve the document and ignore arguments.
  for (const name of ['clear', 'captureEvents', 'releaseEvents']) {
    method(g.Document.prototype, name, function () {
      if (apply(type, this, []) !== 9) throw new ErrorType('Illegal invocation');
    }, 0);
  }
  // XML Name uses code-point ranges, rather than HTML's permissive attribute names.
  const xmlName = /^[:A-Z_a-z\u00c0-\u00d6\u00d8-\u00f6\u00f8-\u02ff\u0370-\u037d\u037f-\u1fff\u200c-\u200d\u2070-\u218f\u2c00-\u2fef\u3001-\udfff\uf900-\ufdcf\ufdf0-\ufffd\u{10000}-\u{effff}][:A-Z_a-z\u00c0-\u00d6\u00d8-\u00f6\u00f8-\u02ff\u0370-\u037d\u037f-\u1fff\u200c-\u200d\u2070-\u218f\u2c00-\u2fef\u3001-\udfff\uf900-\ufdcf\ufdf0-\ufffd\u{10000}-\u{effff}\-\.0-9\u00b7\u0300-\u036f\u203f-\u2040]*$/u;
  // Chrome's legacy XML name validation admits these ordinal letters in ASCII names.
  const ordinalName = /^[:A-Z_a-z\u00aa\u00ba][:A-Z_a-z\u00aa\u00ba0-9.\-]*$/u;
  // Pinned Chrome rejects these seven exact names although XML Name admits them.
  const piProfileCases=[['😀','pi-emoji-target'],['\u{effff}','pi-upper-plane-target'],['A‿','pi-legacy-connector'],['ʳA','pi-legacy-modifier'],['֑A.B','pi-legacy-hebrew-mark'],['िA','pi-legacy-devanagari-mark'],['⃣A','pi-legacy-enclosing-mark'],['AⅦ','pi-legacy-letter-number'],['豈','pi-legacy-compatibility']];
  method(g.Document.prototype, 'createProcessingInstruction', function (target, data) {
    check(this, [9]);
    if (arguments.length < 2) throw new TypeError('createProcessingInstruction requires 2 arguments');
    target = string(target); data = string(data);
    // DOM-DEVIATION:pi-replacement-character: DOM's XML Name permits U+FFFD,
    // but Chrome 158.0.8127.88 rejects it for HTML, XML and XHTML documents.
    // The exact WPT case and direct control are recorded in docs/evidence/dom-conformance-v0.8.11/xml-pi/README.md.
    // DOM-DEVIATION:pi-emoji-target: Chrome 158 rejects this valid XML name.
    // DOM-DEVIATION:pi-upper-plane-target: Chrome 158 rejects this valid XML name.
    // DOM-DEVIATION:pi-feminine-target: Chrome 158 accepts this non-XML name.
    // DOM-DEVIATION:pi-feminine-continuation: Chrome accepts this non-XML name.
    // DOM-DEVIATION:pi-masculine-start: Chrome accepts this non-XML name.
    // DOM-DEVIATION:pi-masculine-continuation: Chrome accepts this non-XML name.
    // DOM-DEVIATION:pi-legacy-connector: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-modifier: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-hebrew-mark: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-devanagari-mark: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-enclosing-mark: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-letter-number: Chrome rejects this valid XML name.
    // DOM-DEVIATION:pi-legacy-compatibility: Chrome rejects this valid XML name.
    let valid=test(xmlName,target);
    if(!valid&&test(ordinalName,target)) {
      valid=true;
      for(let i=0;i<target.length;i++) {
        const key=target[i]==='ª'?(i===0?'pi-feminine-target':'pi-feminine-continuation'):target[i]==='º'?(i===0?'pi-masculine-start':'pi-masculine-continuation'):null;
        if(key&&specMode(this,key))valid=false;
      }
    }

    for(let i=0;i<piProfileCases.length;i++)if(target===piProfileCases[i][0]&&!specMode(this,piProfileCases[i][1]))valid=false;
    if(test(/\ufffd/u,target)&&!specMode(this,'pi-replacement-character'))valid=false;
    if (!valid||test(/[\ud800-\udfff]/u,target)) throw new ns.DOMException("Failed to execute 'createProcessingInstruction' on 'Document': The target provided ('" + target + "') is not a valid name.", 'InvalidCharacterError');
    if (call(textIncludes, data, '?>')) throw new ns.DOMException("Failed to execute 'createProcessingInstruction' on 'Document': The data provided ('" + data + "') contains '?>'.", 'InvalidCharacterError');
    return native('createPI', this, target, data);
  }, 2);
  method(g.Document.prototype, 'createCDATASection', function (data) {
    check(this, [9]);
    if (!arguments.length) throw new TypeError('createCDATASection requires 1 argument');
    data = string(data);
    if (!native('isXML', this)) throw new ns.DOMException("Failed to execute 'createCDATASection' on 'Document': This operation is not supported for HTML documents.", 'NotSupportedError');
    if (data.includes(']]>')) throw new ns.DOMException("Failed to execute 'createCDATASection' on 'Document': String cannot contain ']]>' since that is the end delimiter of a CData section.", 'InvalidCharacterError');
    return native('createCDATA', this, data);
  }, 1);
  property(g.ProcessingInstruction.prototype, 'target', function () { check(this, [7]); return native('piTarget', this); });
  const data = Object.getOwnPropertyDescriptor(g.CharacterData.prototype, 'data');
  property(g.CharacterData.prototype, 'length', function () { check(this, [3, 4, 7, 8]); return call(data.get, this).length; });
  method(g.Node.prototype, 'normalize', function () { call(type, this); native('normalize', this); }, 0);
  const datasetValues = new WeakMap(), datasetGet=WeakMap.prototype.get, datasetSet=WeakMap.prototype.set;
  const nativeAttributes = Object.getOwnPropertyDescriptor(g.Element.prototype,'attributes').get;
  const nativeAttrName = Object.getOwnPropertyDescriptor(g.Attr.prototype,'name').get;
  const nativeRemoveAttribute = g.Element.prototype.removeAttribute, datasetFactory=ns.makeNamedObject;
  const datasetReplace=String.prototype.replace, datasetSlice=String.prototype.slice, datasetLower=String.prototype.toLowerCase, datasetUpper=String.prototype.toUpperCase;
  const datasetTest=RegExp.prototype.test;
  const propertyToAttribute=name=>'data-'+apply(datasetReplace,name,[/[A-Z]/g,character=>'-'+apply(datasetLower,character,[])]);
  const attributeToProperty=name=>apply(datasetReplace,apply(datasetSlice,name,[5]),[/-([a-z])/g,(_,character)=>apply(datasetUpper,character,[])]);
  // The dataset's property names ('keys') or array-index names ('indices'), in attribute order.
  const datasetKeys=(owner,operation)=>{
    const keys=[],attrs=apply(nativeAttributes,owner,[]);for(let index=0;index<attrs.length;index++){
      const name=apply(nativeAttrName,attrs[index],[]);if(apply(datasetSlice,name,[0,5])!=='data-'||apply(datasetTest,/[A-Z]/,[name]))continue;
      const property=attributeToProperty(name);if(operation==='keys')keys[keys.length]=property;else if(apply(datasetTest,/^(0|[1-9][0-9]*)$/,[property])&&+property<4294967295)keys[keys.length]=+property;
    }return keys;
  };
  const datasetWrite=(owner,operation,key,attribute,value)=>{
    if(operation==='define'){if('get'in value||'set'in value)return false;value=value.value;}
    if(apply(datasetTest,/-[a-z]/,[key]))throw new ns.DOMException('Invalid dataset property name','SyntaxError');
    apply(setAttribute,owner,[attribute,string(value)]);return true;
  };
  const dataset=function(){
    check(this,[1]);let value=apply(datasetGet,datasetValues,[this]);if(value)return value;const owner=this;
    value=datasetFactory(g.DOMStringMap.prototype,function(operation,key,value){
      if(operation==='keys'||operation==='indices')return datasetKeys(owner,operation);
      const attribute=propertyToAttribute(key),current=apply(getAttribute,owner,[attribute]);
      if(operation==='get')return current===null?undefined:current;
      if(operation==='has')return current!==null;
      if(operation==='descriptor')return current===null?undefined:{value:current,writable:true,enumerable:true,configurable:true};
      if(operation==='delete'){apply(nativeRemoveAttribute,owner,[attribute]);return true;}
      if(operation==='set'||operation==='define')return datasetWrite(owner,operation,key,attribute,value);
      return undefined;
    },true,true);
    apply(datasetSet,datasetValues,[owner,value]);return value;
  };
  // HTMLOrSVGElement (turbo-dom#87): HTMLElement, SVGElement and MathMLElement each own the
  // mixin's members, and each getter / setter brand-checks its interface's namespace.
  const spaces = [['HTMLElement', html], ['SVGElement', 'http://www.w3.org/2000/svg'], ['MathMLElement', 'http://www.w3.org/1998/Math/MathML']];
  const inSpace = (receiver, space) => { check(receiver, [1]); if (apply(namespace, receiver, []) !== space) throw new TypeError('Illegal invocation'); };
  const localName = Object.getOwnPropertyDescriptor(g.Element.prototype, 'localName').get;
  function installHtmlOrSvgMixin() {
    for (const [name, space] of spaces) {
      const proto = g[name].prototype;
      property(proto, 'dataset', function () { inSpace(this, space); return apply(dataset, this, []); });
      property(proto, 'nonce', function () { inSpace(this, space); return native('nonce', this); }, function (value) { inSpace(this, space); native('setNonce', this, string(value)); });
      property(proto, 'tabIndex', function () {
        inSpace(this, space);
        const fallback = space === html ? (focusableTags[apply(tag, this, [])] === 1 ? 0 : -1) : space === spaces[1][1] && apply(localName, this, []) === 'a' ? 0 : -1;
        const value = apply(getAttribute, this, ['tabindex']); const found = value == null ? null : /^[\t\n\f\r ]*([+-]?[0-9]+)/.exec(value);
        if (!found) return fallback; const number = Number(found[1]); return number >= -2147483648 && number <= 2147483647 ? number : fallback;
      }, function (value) { inSpace(this, space); apply(setAttribute, this, ['tabindex', String((+value) >> 0)]); });
    }
  }
  installHtmlOrSvgMixin();
  const uint = value => (+value) >>> 0;
  const character = receiver => { check(receiver, [3, 4, 7, 8]); return apply(data.get, receiver, []); };
  const range = (value, offset) => { if (offset > value.length) throw new ns.DOMException('Character-data offset is out of range', 'IndexSizeError'); };
  // Character-data offsets and native payloads both retain original UTF-16 units.
  method(g.CharacterData.prototype, 'substringData', function (offset, count) { const value = character(this); if (arguments.length < 2) throw new TypeError('substringData requires 2 arguments'); offset = uint(offset); count = uint(count); range(value, offset); return apply(sliceText, value, [offset, offset + count]); }, 2);
  method(g.CharacterData.prototype, 'replaceData', function (offset, count, value) { const current = character(this); if (arguments.length < 3) throw new TypeError('replaceData requires 3 arguments'); offset = uint(offset); count = uint(count); value = string(value); range(current, offset); native('replaceCharacterData', this, offset, count, value); }, 3);
  method(g.CharacterData.prototype, 'insertData', function (offset, value) { const current = character(this); if (arguments.length < 2) throw new TypeError('insertData requires 2 arguments'); offset = uint(offset); value = string(value); range(current, offset); native('replaceCharacterData', this, offset, 0, value); }, 2);
  method(g.CharacterData.prototype, 'deleteData', function (offset, count) { const current = character(this); if (arguments.length < 2) throw new TypeError('deleteData requires 2 arguments'); offset = uint(offset); count = uint(count); range(current, offset); native('replaceCharacterData', this, offset, count, ''); }, 2);
  method(g.CharacterData.prototype, 'appendData', function (value) { const current = character(this); if (!arguments.length) throw new TypeError('appendData requires 1 argument'); native('replaceCharacterData', this, current.length, 0, string(value)); }, 1);
  for (const name of ['xmlEncoding', 'rootElement']) property(g.Document.prototype, name, function () { check(this, [9]); return null; });
  property(g.Document.prototype, 'xmlStandalone', function () { check(this, [9]); return !!state(this).xmlStandalone; }, function (value) { check(this, [9]); state(this).xmlStandalone = !!value; });
  property(g.Document.prototype, 'xmlVersion', function () { check(this, [9]); return state(this).xmlVersion || native('xmlVersionDefault',this); }, function (value) { check(this, [9]); value = string(value); if (value !== '1.0') throw new ns.DOMException('Only XML version 1.0 is supported', 'NotSupportedError'); state(this).xmlVersion = value; });
  const legacyPrototype=g.Document.prototype,legacyOwn=Object.getOwnPropertyDescriptor,legacyDefine=Object.defineProperty,legacyRestore=Reflect.defineProperty,legacySetPrototypeOf=Object.setPrototypeOf,legacyDelete=Reflect.deleteProperty;
  const legacyXmlNames=['xmlEncoding','xmlStandalone','xmlVersion'],legacyXmlDescriptors=[];
  for(let i=0;i<legacyXmlNames.length;i++)legacyXmlDescriptors[i]=legacySetPrototypeOf(legacyOwn(legacyPrototype,legacyXmlNames[i]),null);
  function syncLegacyDocumentXmlProperties(standard){
    // DOM-DEVIATION:legacy-document-xml-properties: Chrome retains the three removed XML fields.
    for(let i=0;i<legacyXmlNames.length;i++){
      if(standard)legacyDelete(legacyPrototype,legacyXmlNames[i]);
      else legacyRestore(legacyPrototype,legacyXmlNames[i],legacyXmlDescriptors[i]);
    }
  }
  legacyDefine(ns,'syncLegacyDocumentXmlProperties',{__proto__:null,value:syncLegacyDocumentXmlProperties,configurable:true});
  const collectionDefine=Object.defineProperty, collectionApply=Reflect.apply;
  const collectionMapGet=Map.prototype.get, collectionMapHas=Map.prototype.has, collectionMapSet=Map.prototype.set;
  const collectionValues=Array.prototype.values, collectionEntries=Array.prototype.entries, collectionKeys=Array.prototype.keys, collectionForEach=Array.prototype.forEach;
  // One reused null-prototype row descriptor (no literal per row); cleared after each define.
  const collectionRow=Object.create(null); collectionRow.value=undefined; collectionRow.writable=true; collectionRow.configurable=true; collectionRow.enumerable=true;
  const collectionOwn=(rows,index,value)=>{collectionRow.value=value;collectionDefine(rows,index,collectionRow);collectionRow.value=undefined;};
  const copyRows=(rows,match)=>{const result=[];for(let index=0;index<rows.length;index++){const value=rows[index];if(!match||match(value))collectionOwn(result,result.length,value);}return result;};
  function descendants(receiver, match) {
    const result = [];
    function visit(node) {
      const children = call(rawChildren, node);
      for (let i = 0; i < children.length; i++) {
        const child = children[i];
        if (call(type, child) === 1 && match(child)) collectionOwn(result,result.length,child);
        visit(child);
      }
    }
    visit(receiver);
    return result;
  }

  // A title lookup stops in document order: unrelated later subtrees must not be
  // materialized, but a title moved outside the head still participates.
  function firstDescendant(receiver, match) {
    const children = call(rawChildren, receiver);
    for (let i = 0; i < children.length; i++) {
      const child = children[i];
      if (call(type, child) === 1 && match(child)) return child;
      const found = firstDescendant(child, match);
      if (found) return found;
    }
    return null;
  }

  let formIteratorRead = null;
  function collectionInterface(name) {
    const ctor = make(function () { throw new TypeError('Illegal constructor'); }, name, 0, true);
    const proto = ctor.prototype;
    Object.defineProperty(proto, Symbol.toStringTag, { value: name, configurable: true });
    Object.defineProperty(ctor, 'prototype', { writable: false });
    Object.defineProperty(g, name, { value: ctor, writable: true, configurable: true });
    const record = receiver => { const value = getRecord(receiver); if (!value || !(value.kind===name || name==='HTMLCollection'&&(value.kind==='HTMLFormControlsCollection'||value.kind==='HTMLOptionsCollection') || name==='NodeList'&&value.kind==='RadioNodeList')) throw new TypeError('Illegal invocation'); return value.read; };
    property(proto, 'length', function () { return record(this)().length; });
    method(proto, 'item', function (index) { if (!arguments.length) throw new TypeError('item requires 1 argument'); return record(this)()[(+index) >>> 0] || null; }, 1);
    Object.defineProperty(proto, Symbol.iterator, { value: make(function () { const own=typeof this==='object'&&this!==null&&apply(ownRecordGet,ownRecords,[this])!==undefined;if(!own&&name==='HTMLCollection'&&formIteratorRead){const target=formIteratorRead(this);if(target)return collectionApply(collectionValues,target,[]);}record(this); return collectionApply(collectionValues,this,[]); }, 'values', 0), writable: true, configurable: true });
    return { proto, record };
  }
  const collection = collectionInterface('HTMLCollection');
  const nodeList = collectionInterface('NodeList');
  // DOM-DEVIATION:htmlcollection-id-priority: Chrome prefers a matching ID.
  const named = (list,name)=>{if(name==='')return null;if(list.length&&specMode(list[0],'htmlcollection-id-priority')){for(let index=0;index<list.length;index++){const node=list[index];if(call(getAttribute,node,'id')===name||(call(namespace,node)===html&&call(getAttribute,node,'name')===name))return node;}return null;}for(let index=0;index<list.length;index++){const node=list[index];if(call(getAttribute, node,'id')===name)return node;}for(let index=0;index<list.length;index++){const node=list[index];if(call(namespace, node)===html&&call(getAttribute, node,'name')===name)return node;}return null;};
  method(collection.proto, 'namedItem', function (name) { if (!arguments.length) throw new TypeError('namedItem requires 1 argument'); return named(collection.record(this)(), string(name)); }, 1);
  // Web IDL iterable methods are the realm's Array methods, including identity.
  for (const [name,implementation] of [['entries',collectionEntries],['keys',collectionKeys],['values',collectionValues],['forEach',collectionForEach]])
    collectionDefine(nodeList.proto,name,{value:implementation,writable:true,enumerable:true,configurable:true});
  collectionDefine(nodeList.proto, Symbol.iterator, {value:collectionValues,writable:true,enumerable:false,configurable:true});
  function live(list, namedProperties, options) {
    const proto = options ? options.prototype : namedProperties ? collection.proto : nodeList.proto;
    const namedLookup = options && options.named || named;
    const writes = operation => operation==='set'||operation==='define';
    const supportedKey = (indexed,key,rows,operation,hiddenNames) => indexed ? Number(key) < rows.length || hiddenNames&&operation==='descriptor'&&namedLookup(rows,key)!==null : namedProperties && (hiddenNames||!(key in proto)) && namedLookup(rows, key) !== null;
    const indicesOf = rows => {const indices=[];for(let index=0;index<rows.length;index++)collectionOwn(indices,index,index);return indices;};
    // The supported property names: each row's id, then its HTML name, first occurrence only.
    const namesOf = (rows,hiddenNames) => {
      const names = [];
      if (namedProperties) for (let index=0;index<rows.length;index++) {
        const node=rows[index],values=[call(getAttribute, node,'id'),call(namespace, node)===html?call(getAttribute, node,'name'):null];
        for(let at=0;at<values.length;at++){
          const value=values[at];let duplicate=false;
          for(let existing=0;existing<names.length;existing++)if(names[existing]===value){duplicate=true;break;}
          if(value&&(hiddenNames||!test(/^(0|[1-9][0-9]*)$/, value)&&!(value in proto))&&!duplicate)collectionOwn(names,names.length,value);
        }
      }
      return names;
    };
    // A supported index or name: the operation's answer.
    const rejectReadonlyWrite = throws => {
      if (throws) throw new ReadonlyTypeError('Cannot write a readonly collection property');
      return true;
    };
    const standardNamedSet = rows => namedProperties && !options && rows.length && specMode(rows[0],'htmlcollection-inherited-name-write');
    const supportedAnswer = (operation,indexed,key,rows,throws) => {
      const found = indexed && Number(key)<rows.length ? rows[Number(key)] : namedLookup(rows, key);
      if (operation === 'get') return found;
      if (operation === 'has') return true;
      if (operation === 'descriptor') return { value: found, writable: indexed && !!(options&&options.setIndex), enumerable: indexed || !!(options&&options.namedEnumerable), configurable: true };
      if (operation === 'query') return { value: found, writable: !indexed && !!standardNamedSet(rows), enumerable: indexed, configurable: true };
      if (operation === 'delete') return false;
      if (writes(operation)) return rejectReadonlyWrite(throws);
      return undefined;
    };
    // Collection-wide lookups (indices, keys) short-circuit the supported-key test.
    const wholeCollectionAnswer = (operation, rows, hiddenNames) => {
      if (operation === 'indices') return indicesOf(rows);
      if (operation === 'keys') return namesOf(rows, hiddenNames);
      return undefined;
    };
    // An indexed setter (HTMLOptionsCollection) owns every index, supported or not, and runs
    // BEFORE list(). Readonly indices reject writes after list() is read.
    // A define also carries V8's should-throw mode (Object.defineProperty vs Reflect.defineProperty).
    const indexedWriteShortCircuit = (indexed, operation, key, value, throws, phase) => {
      if (!indexed || !writes(operation)) return undefined;
      if (phase === 'before' && options && options.setIndex) return { done: options.setIndex(Number(key), value, operation === 'define', throws === true) };
      if (phase === 'after' && !(options && options.setIndex)) return { done: rejectReadonlyWrite(throws) };
      return undefined;
    };
    const object = ns.makeNamedObject(proto, function (operation, key, value, throws) {
      const indexed = test(/^(0|[1-9][0-9]*)$/, key) && Number(key) < 4294967295;
      const before = indexedWriteShortCircuit(indexed, operation, key, value, throws, 'before');
      if (before) return before.done;
      const rows = list();
      const after = indexedWriteShortCircuit(indexed, operation, key, value, throws, 'after');
      if (after) return after.done;
      const hiddenNames=!!(options&&options.hiddenNames);
      if (operation === 'indices' || operation === 'keys') return wholeCollectionAnswer(operation, rows, hiddenNames);
      const supported = supportedKey(indexed,key,rows,operation,hiddenNames);
      if (!supported) return undefined;
      // DOM-DEVIATION:htmlcollection-inherited-name-write: standard named sets use V8's ordinary receiver path; Chrome retains the named interceptor.
      if (operation==='set' && !indexed && standardNamedSet(rows)) return undefined;
      return supportedAnswer(operation,indexed,key,rows,throws);
    }, true, false, namedProperties && !options);
    setRecord(object,{kind:options?options.kind:namedProperties?'HTMLCollection':'NodeList',read:list});
    return object;
  }
  // WindowProperties consumes these private services during bootstrap.
  ns.windowNamedLookup = (document, key) => native('windowNamed', document, key);
  ns.windowNamedCollection = read => live(read, true);
  ns.internalsLiveCollection = live;
  ns.formCollectionFactory={live,getRecord,setIterator:read=>{formIteratorRead=read;}};
  let epoch = null;
  const caches = new WeakMap(), cacheGet=WeakMap.prototype.get.bind(caches),cacheSet=WeakMap.prototype.set.bind(caches);
  function cached(receiver, key, read, namedProperties = true) {
    let cache = cacheGet(receiver);
    if (!cache) { cache = new Map(); cacheSet(receiver, cache); }
    if (!collectionApply(collectionMapHas,cache,[key])) {
      // Rows re-read only after the engine's mutation epoch moved (no native call per read).
      if (epoch === null) epoch = native('epoch');
      let seen = -1, rows = null;
      const current = () => { const next = epoch[0]; if (next !== seen) { rows = read(); seen = next; } return rows; };
      collectionApply(collectionMapSet,cache,[key,live(current,namedProperties)]);
    }
    return collectionApply(collectionMapGet,cache,[key]);
  }
  ns.tableCollectionFactory = cached;
  const mapBrand = ns.domAccessor('nodeType', false, 'HTML:map');
  property(g.HTMLMapElement.prototype, 'areas', function () {
    apply(mapBrand, this, []); const receiver = this;
    return cached(receiver, 'map.areas', () => descendants(receiver, node => call(localNameOf, node) === 'area' && call(namespace, node) === html));
  });
  property(g.Node.prototype, 'childNodes', function () {
    check(this, [1, 2, 3, 4, 7, 8, 9, 10, 11]);
    const receiver = this;
    return cached(receiver, 'childNodes', () => copyRows(call(rawChildren, receiver)), false);
  });
  for (const owner of ['Element', 'Document', 'DocumentFragment']) property(g[owner].prototype, 'children', function () {
    check(this, owner === 'Element' ? [1] : owner === 'Document' ? [9] : [11]);
    const receiver = this;
    return cached(receiver, 'children', () => native('elementChildren', receiver));
  });
  const queryTypeError = TypeError;
  const queryGet = Reflect.get, queryPrimitiveKey = Symbol.toPrimitive;
  const queryObject = value => value !== null && (typeof value === 'object' || typeof value === 'function');
  const queryOrdinaryPrimitive = (object, prefix) => {
    for (let index = 0; index < 2; index++) {
      const method = queryGet(object, index === 0 ? 'toString' : 'valueOf');
      if (typeof method !== 'function') continue;
      const primitive = apply(method, object, []);
      if (!queryObject(primitive)) return primitive;
    }
    throw new queryTypeError(prefix + 'Cannot convert object to primitive value');
  };
  const queryPrimitive = (object, prefix) => {
    const exotic = queryGet(object, queryPrimitiveKey);
    if (exotic == null) return queryOrdinaryPrimitive(object, prefix);
    if (typeof exotic !== 'function') throw new queryTypeError(prefix + selectorDiagnostic(exotic, object));
    const primitive = apply(exotic, object, ['string']);
    if (queryObject(primitive)) throw new queryTypeError(prefix + 'Cannot convert object to primitive value');
    return primitive;
  };
  const queryString = (value, owner) => {
    const prefix = "Failed to execute 'querySelectorAll' on '" + owner + "': ";
    if (queryObject(value)) value = queryPrimitive(value, prefix);
    if (typeof value === 'symbol') throw new queryTypeError("Failed to execute 'querySelectorAll' on '" + owner + "': Cannot convert a Symbol value to a string");
    return StringValue(value);
  };
  for (const owner of ['Document', 'Element', 'DocumentFragment']) {
    const proto = g[owner].prototype;
    const query = proto.querySelectorAll;
    method(proto, 'querySelectorAll', function (selector) {
      check(this, owner === 'Document' ? [9] : owner === 'Element' ? [1] : [11]);
      if (!arguments.length) throw new queryTypeError("Failed to execute 'querySelectorAll' on '" + owner + "': 1 argument required, but only 0 present.");
      const rows = copyRows(call(query, this,queryString(selector, owner)));
      return live(() => rows, false);
    }, 1);
  }
  const fragmentIdError = TypeError;
  method(g.DocumentFragment.prototype, 'getElementById', function (elementId) {
    if (!arguments.length) throw new fragmentIdError('getElementById requires 1 argument');
    return native('fragmentById', this, elementId);
  }, 1);
  const selectors = {
    forms: node => call(tag, node) === 'FORM' && call(namespace, node) === html,
    images: node => call(tag, node) === 'IMG' && call(namespace, node) === html,
    links: node => ['A', 'AREA'].includes(call(tag, node)) && call(namespace, node) === html && call(hasAttribute, node, 'href'),
    anchors: node => call(tag, node) === 'A' && call(namespace, node) === html && call(hasAttribute, node, 'name'),
    embeds: node => call(tag, node) === 'EMBED' && call(namespace, node) === html,
    scripts: node => call(tag, node) === 'SCRIPT' && call(namespace, node) === html,
    // Applet support was removed from HTML; Chrome's legacy collection stays empty.
    applets: () => false,
  };
  for (const [name, match] of Object.entries(selectors)) property(g.Document.prototype, name, function () {
    check(this, [9]); const receiver = this;
    return cached(receiver, name, () => descendants(receiver, match));
  });
  // plugins is its own accessor returning the very collection embeds returns, as in Chrome.
  property(g.Document.prototype, 'plugins', function () {
    check(this, [9]); const receiver = this;
    return cached(receiver, 'embeds', () => descendants(receiver, selectors.embeds));
  });
  // getElementsByTagName / -NS / -ClassName / -Name, and the document-instance factories moved to Document.prototype.
  function installElementQueries() {
  for (const owner of ['Document', 'Element']) {
    const valid = owner === 'Document' ? [9] : [1];
    method(g[owner].prototype, 'getElementsByTagName', function (name) {
      check(this, valid); if (!arguments.length) throw new TypeError('getElementsByTagName requires 1 argument');
      name = string(name); const folded = asciiLower(name), receiver = this, xml = native('isXML', receiver);
      // Each live list retains the document mode from the time it was requested.
      return cached(receiver, 'tag:' + (xml ? 'xml:' : 'html:') + name, () => descendants(receiver, node => {
        if (name === '*') return true;
        const qualified = native('qualifiedName', node);
        return qualified === (!xml && call(namespace, node) === html ? folded : name);
      }));
    }, 1);
    method(g[owner].prototype, 'getElementsByTagNameNS', function (uri, local) {
      check(this, valid); if (arguments.length < 2) throw new TypeError('getElementsByTagNameNS requires 2 arguments');
      uri = uri == null || uri === '' ? null : string(uri); local = string(local); const receiver = this;
      return cached(receiver, 'ns:' + (uri === null ? '-' : uri.length + ':' + uri) + ':' + local, () => descendants(receiver, node => (uri === '*' || call(namespace, node) === uri) && (local === '*' || apply(localNameOf, node, []) === local)));
    }, 2);
    method(g[owner].prototype, 'getElementsByClassName', function (classes) {
      check(this, valid); if (!arguments.length) throw new TypeError('getElementsByClassName requires 1 argument');
      classes = string(classes); const receiver=this;
      const tokens = asciiTokens(classes);
      return cached(receiver, 'class:' + classes, () => {
        const document=call(type, receiver)===9?receiver:receiver.ownerDocument, insensitive=document&&native('compatMode',document)==='BackCompat';
        const fold=value=>insensitive?value.replace(/[A-Z]/g,value=>value.toLowerCase()):value;
        const wanted=tokens.map(fold);
        return wanted.length ? descendants(receiver,node=>{const actual=(call(getAttribute, node,'class')||'').split(/[\t\n\f\r ]+/).map(fold);return wanted.every(value=>actual.includes(value));}):[];
      });
    }, 1);
  }
  method(g.Document.prototype, 'getElementsByName', function (name) {
    check(this, [9]); if (!arguments.length) throw new TypeError('getElementsByName requires 1 argument');
    name = string(name); const receiver = this;
    return cached(receiver, 'name:' + name, () => descendants(receiver, node => call(namespace, node) === html && call(getAttribute, node, 'name') === name), false);
  }, 1);
  for (const name of ['createElement','createAttribute','createAttributeNS']) {
    const descriptor=Object.getOwnPropertyDescriptor(g.document,name);
    if(descriptor){Object.defineProperty(g.Document.prototype,name,{...descriptor,enumerable:true});delete g.document[name];}
  }
  }
  installElementQueries();
  // DOM element local names allow more than XML Names after an ASCII letter.
  const elementName = /^(?:[A-Za-z][^\0\t\n\f\r\u0020/>]*|[:_\u0080-\u{10ffff}][A-Za-z0-9.\-:_\u0080-\u{10ffff}]*)$/u;
  const createElement=g.Document.prototype.createElement;
  method(g.Document.prototype,'createElement',function(name){
    check(this,[9]);if(!arguments.length)throw new TypeError('createElement requires 1 argument');
    name=string(name);if(!test(elementName, name))throw new ns.DOMException('Invalid element name','InvalidCharacterError');
    return apply(createElement,this,arguments.length>1?[name,arguments[1]]:[name]);
  },1);
  method(g.Document.prototype,'createNSResolver',function(node){
    check(this,[9]);if(!arguments.length)throw new TypeError('createNSResolver requires 1 argument');
    call(type, node);return node;
  },1);
  for (const [owner, localName] of [['HTMLScriptElement','script'],['HTMLLinkElement','link']]) {
    const branded = receiver => { check(receiver,[1]); if(call(namespace, receiver)!==html||local(receiver)!==localName)throw new TypeError('Illegal invocation'); };
    property(g[owner].prototype,'integrity',function(){branded(this);return call(getAttribute, this,'integrity')||'';},function(value){branded(this);call(setAttribute, this,'integrity',string(value));});
  }
  property(g.Document.prototype, 'documentElement', function () { check(this, [9]); return documentElementOf(this); });
  property(g.Document.prototype, 'head', function () { check(this, [9]); const root=documentElementOf(this); return root ? firstChild(root, node => call(type, node) === 1 && local(node) === 'head' && call(namespace, node) === html) : null; });
  property(g.Document.prototype, 'body', function () { return native('body', this); }, function (value) {
    check(this,[9]); if (!value || call(type, value)!==1 || !['body','frameset'].includes(value.localName) || call(namespace, value)!==html) throw new ns.DOMException('The new body is not a body or frameset element','HierarchyRequestError');
    const current=this.body;if(value===current)return;if(current)current.parentNode.replaceChild(value,current);else if(this.documentElement)this.documentElement.appendChild(value);else throw new ns.DOMException('The document has no document element','HierarchyRequestError');
  });
  for (const name of ['documentElement','head','body']) if(Object.hasOwn(g.document,name))delete g.document[name];
  property(g.Document.prototype, 'title', function () { check(this,[9]); const title=firstDescendant(this,node=>call(namespace, node)===html&&local(node)==='title');return title?(title.textContent||'').replace(/[\t\n\f\r ]+/g,' ').trim():''; },function(value){check(this,[9]);value=string(value);let title=firstDescendant(this,node=>call(namespace, node)===html&&local(node)==='title');if(!title){if(!this.head)return;title=this.createElement('title');this.head.append(title);}title.textContent=value;});
  property(g.Document.prototype, 'compatMode', function () { return native('compatMode', this); });
  property(g.Document.prototype, 'doctype', function () {
    const node = native('doctype', this);
    if (node && Object.prototype.toString.call(node) !== '[object DocumentType]') Object.setPrototypeOf(node, documentTypeProto);
    return node;
  });
  const documentType = make(function () { throw new TypeError('Illegal constructor'); }, 'DocumentType', 0, true);
  const documentTypeProto = documentType.prototype;
  Object.setPrototypeOf(documentTypeProto, g.Node.prototype);
  Object.setPrototypeOf(documentType, g.Node);
  Object.defineProperty(documentTypeProto, Symbol.toStringTag, { value: 'DocumentType', configurable: true });
  Object.defineProperty(documentType, 'prototype', { writable: false });
  Object.defineProperty(g, 'DocumentType', { value: documentType, writable: true, configurable: true });
  for (const [index, name] of ['name', 'publicId', 'systemId'].entries()) property(documentTypeProto, name, function () { return native('doctypeFields', this)[index]; });
  ns.doctypeFields = function (node) { return native('doctypeFields', node); };
  function installDoctypeChildNode() {
  // ChildNode: DocumentType's own copies brand-check a doctype receiver (turbo-dom#114).
  for (const name of ['before', 'after', 'remove', 'replaceWith']) {
    const operation = ns.childNodeOperations[name];
    method(documentTypeProto, name, function () { check(this, [10]); return apply(operation, this, arguments); }, 0);
  }
  if(Object.hasOwn(g.document,'title'))delete g.document.title;
  }
  installDoctypeChildNode();
  property(g.Document.prototype, 'designMode', function () { return state(this).designMode || 'off'; }, function (value) {
    const record = state(this); value = string(value).toLowerCase(); if (value === 'on' || value === 'off') record.designMode = value;
  });
  property(g.Document.prototype, 'dir', function () { check(this, [9]); return this.documentElement ? this.documentElement.dir : ''; }, function (value) { check(this, [9]); if (this.documentElement) this.documentElement.dir = string(value); });
  for (const [name, attribute] of Object.entries({ bgColor: 'bgcolor', fgColor: 'text', linkColor: 'link', vlinkColor: 'vlink', alinkColor: 'alink' })) property(g.Document.prototype, name, function () {
    check(this, [9]); return this.body ? call(getAttribute, this.body, attribute) || '' : '';
  }, function (value) { check(this, [9]); if (this.body) call(setAttribute, this.body, attribute, string(value)); });
  method(g.Document.prototype, 'importNode', function(node, deep=false) {
    check(this,[9]); if(!arguments.length) throw new TypeError('importNode requires 1 argument');
    apply(type,node,[]); const result=native('import',this,node,!!deep);
    if(typeof result==='string')throw new ns.DOMException(result,'NotSupportedError'); return result;
  },1);
  method(g.Document.prototype, 'adoptNode', function (node) {
    check(this, [9]); if (!arguments.length) throw new TypeError('adoptNode requires 1 argument');
    const result = native('adopt', this, node); if (typeof result === 'string') throw new ns.DOMException(result, 'NotSupportedError'); return result;
  }, 1);
  // moveBefore and the ParentNode / ChildNode unscopables.
  function installMoveBefore() {
  for (const owner of ['Document', 'Element', 'DocumentFragment']) {
    const allowed = owner === 'Document' ? [9] : owner === 'Element' ? [1] : [11];
    method(g[owner].prototype, 'moveBefore', function (node, child) {
      check(this, allowed);
      if (arguments.length < 2) throw new TypeError('moveBefore requires 2 arguments');
      const error = native('move', this, node, child);
      if (typeof error === 'string') throw new ns.DOMException('The node cannot be moved into this parent', error);
    }, 2);
  }
  const scoped = {
    Document: ['append', 'fullscreen', 'prepend', 'replaceChildren'],
    DocumentFragment: ['append', 'prepend', 'replaceChildren'],
    Element: ['after', 'append', 'before', 'prepend', 'remove', 'replaceChildren', 'replaceWith', 'slot'],
    CharacterData: ['after', 'before', 'remove', 'replaceWith'],
    DocumentType: ['after', 'before', 'remove', 'replaceWith'],
  };
  for (const [owner, names] of Object.entries(scoped)) {
    const blocked = Object.create(null);
    for (const name of names) blocked[name] = true;
    Object.defineProperty(g[owner].prototype, Symbol.unscopables, { value: blocked, configurable: true });
  }
  }
  installMoveBefore();
  // webkit aliases, the doctype projection and Document's on* handler attributes.
  function installDocumentAliasesAndHandlers() {
  // Alias the current document state; parsed documents and child realms supply
  // their own visibility/fullscreen state rather than inheriting this document's.
  for (const [alias, name] of Object.entries({webkitHidden: 'hidden', webkitVisibilityState: 'visibilityState', webkitFullscreenElement: 'fullscreenElement', webkitCurrentFullScreenElement: 'fullscreenElement'})) {
    property(g.Document.prototype, alias, function () { check(this, [9]); return this[name]; });
  }
  property(g.Document.prototype, 'webkitIsFullScreen', function () { check(this, [9]); return this.fullscreenElement != null; });
  const project = ns.projectNativeNode, projectSetPrototype = Object.setPrototypeOf;
  ns.projectNativeNode = function (node) { project(node); if (apply(type, node, []) === 10) projectSetPrototype(node, documentTypeProto); return node; };
  const projectedDoctype = g.document.doctype;
  if (projectedDoctype) ns.projectNativeNode(projectedDoctype);
  const clearStreamEvents = ns.clearDocumentStreamEvents, streamDefine = Object.defineProperty;
  ns.clearDocumentStreamEvents = function (document, nodes) {
    clearStreamEvents(document, nodes);
    // Keep an own slot: deleting it would expose page-authored inherited handlers.
    if (apply(type, document, []) === 9) streamDefine(state(document), 'handlers', { __proto__: null, value: undefined, writable: true, enumerable: true, configurable: true });
  };
  const handlerNames = 'abort animationcancel animationend animationiteration animationstart auxclick beforecopy beforecut beforeinput beforematch beforepaste beforetoggle beforexrselect blur cancel canplay canplaythrough change click close command contentvisibilityautostatechange contextlost contextmenu contextrestored copy cuechange cut dblclick drag dragend dragenter dragleave dragover dragstart drop durationchange emptied ended error focus formdata freeze fullscreenchange fullscreenerror gotpointercapture input invalid keydown keypress keyup load loadeddata loadedmetadata loadstart lostpointercapture mousedown mouseenter mouseleave mousemove mouseout mouseover mouseup mousewheel paste pause play playing pointercancel pointerdown pointerenter pointerleave pointerlockchange pointerlockerror pointermove pointerout pointerover pointerrawupdate pointerup prerenderingchange progress ratechange readystatechange reset resize resume scroll scrollend scrollsnapchange scrollsnapchanging search securitypolicyviolation seeked seeking select selectionchange selectstart slotchange stalled submit suspend timeupdate toggle transitioncancel transitionend transitionrun transitionstart visibilitychange volumechange waiting webkitanimationend webkitanimationiteration webkitanimationstart webkitfullscreenchange webkitfullscreenerror webkittransitionend wheel'.split(' ');
  for (const event of handlerNames) {
    const name = 'on' + event;
    property(g.Document.prototype, name, function () { const handlers = state(this).handlers; return handlers && handlers.get(name)?.value || null; }, function (value) {
      const record = state(this); const handlers = record.handlers || (record.handlers = new Map());
      value = typeof value === 'function' ? value : null;
      let entry = handlers.get(name);
      if (!entry) { entry = { value: null, callback: make(function (event) { const handler = state(this).handlers.get(name).value; if (handler && call(handler, this, event) === false) event.preventDefault(); }, name, 1) }; handlers.set(name, entry); }
      if (value && !entry.value) this.addEventListener(event, entry.callback);
      if (!value && entry.value) this.removeEventListener(event, entry.callback);
      entry.value = value;
    });
  }
  }
  installDocumentAliasesAndHandlers();
})();
