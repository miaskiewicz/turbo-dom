// File-state <input> members, FileList and the constructed DataTransfer data store.
// Files are the embedder's genuine File objects, captured before page code runs. A
// browserless engine has no OS file chooser, drag source or dropped directory, so
// webkitEntries and webkitGetAsEntry() are always empty, exactly as Chrome reports for
// files that were not dropped, and drop/effect state stays "none" outside a drag.
(function () {
  'use strict';
  const g = globalThis, ns = __tsNs, make = ns.makeNativeFunction, named = ns.makeNamedObject;
  // String.prototype.replace(regexp) looks up page-replaceable RegExp members; the bootstrap's
  // captured replace drives the captured exec instead (turbo-dom#194).
  const regexpReplace = ns.intrinsics.replace;
  const native = g.__fileInputNative; delete g.__fileInputNative;
  const apply = Reflect.apply, construct = Reflect.construct, define = Object.defineProperty, create = Object.create;
  const freeze = Object.freeze, describe = Object.getOwnPropertyDescriptor, hasOwn = Object.prototype.hasOwnProperty;
  const StringValue = String, NumberValue = Number, TypeErrorValue = TypeError, Exception = __tsNs.DOMException;
  const PromiseValue = Promise, resolve = Promise.resolve, values = Array.prototype.values;
  const replaceText = String.prototype.replace, charCode = String.prototype.charCodeAt, split = String.prototype.split;
  const startsWith = String.prototype.startsWith, getAttribute = Element.prototype.getAttribute;
  const checkInput = ns.domAccessor('nodeType', false, 'HTML:input'), nodeType = ns.domAccessor('nodeType', false, 'Node');
  const record = (object) => native('record', object), setRecord = (object, value) => native('set-record', object, value);
  const push = (rows, value) => define(rows, rows.length, {__proto__: null, value, writable: true, enumerable: true, configurable: true});
  // A loop, not String.prototype.replace(regexp), which looks up page-replaceable RegExp members (turbo-dom#194).
  const fromCharCode = StringValue.fromCharCode;
  const lowerAscii = (text) => { let out = ''; for (let index = 0; index < text.length; index++) { const c = apply(charCode, text, [index]); out += c >= 65 && c <= 90 ? fromCharCode(c + 32) : text[index]; } return out; };
  const stripAscii = (text) => regexpReplace(text, /^[\t\n\f\r ]+|[\t\n\f\r ]+$/g, '');

  // Web IDL conversions with Blink's messages.
  const failure = (kind, owner, member) => kind === 'set' ? "Failed to set the '" + member + "' property on '" + owner + "': " : "Failed to execute '" + member + "' on '" + owner + "': ";
  const string = (value, prefix) => { if (typeof value === 'symbol') throw new TypeErrorValue(prefix + 'Cannot convert a Symbol value to a string'); return StringValue(value); };
  const numeric = (value, prefix) => { if (typeof value === 'symbol') throw new TypeErrorValue(prefix + 'Cannot convert a Symbol value to a number'); return NumberValue(value); };
  const required = (count, wanted, prefix) => {
    if (count < wanted) throw new TypeErrorValue(prefix + wanted + (wanted === 1 ? ' argument' : ' arguments') + ' required, but only ' + count + ' present.');
  };
  const isElement = (value) => { try { return apply(nodeType, value, []) === 1; } catch { return false; } };
  const isInput = (value) => { try { apply(checkInput, value, []); return true; } catch { return false; } };
  const fileState = (element) => lowerAscii(apply(getAttribute, element, ['type']) || '') === 'file';

  // The embedder's File interface, captured before guest code (see capture_file_host).
  let host = null;
  g.__fileInputHost = function (File, prepare = false) {
    if (typeof File !== 'function') return;
    const prototype = File.prototype, blob = Object.getPrototypeOf(prototype);
    const getter = (object, name) => { const descriptor = object && describe(object, name); return descriptor && typeof descriptor.get === 'function' ? descriptor.get : null; };
    const branded = getter(prototype, 'name');
    const read = (accessor, name) => accessor ? (file) => apply(accessor, file, []) : (file) => file[name];
    const next = {
      File,
      isFile: branded ? (value) => { if (value === null || typeof value !== 'object') return false; try { apply(branded, value, []); return true; } catch { return false; } }
        : (value) => value instanceof File,
      name: read(branded, 'name'), type: read(getter(blob, 'type'), 'type'), lastModified: read(getter(prototype, 'lastModified'), 'lastModified'),
      // Genuine Blob.size, captured here so a guest `size` override cannot evade the quota.
      size: read(getter(blob, 'size'), 'size'),
    };
    if (prepare) {
      const previous = host;
      return {commit: () => { host = next; }, rollback: () => { host = previous; }};
    }
    host = next;
  };
  const isFile = (value) => host !== null && host.isFile(value);
  const newFile = (parts, name, type, lastModified) => {
    const options = {__proto__: null, type};
    if (lastModified !== undefined) options.lastModified = lastModified;
    return construct(host.File, [parts, name, options]);
  };
  const cloneFile = (file) => newFile([file], host.name(file), host.type(file), host.lastModified(file));

  // A named exotic object over a live row array: indices only, no setter or deleter. Like
  // Blink, a write or definition throws only where V8 says it must (strict mode,
  // Object.defineProperty) and otherwise reports success quietly; deleting a supported
  // index is refused.
  const indexOf = (key) => { const index = NumberValue(key); return index >= 0 && index < 4294967295 && index % 1 === 0 && StringValue(index) === key ? index : -1; };
  const indexedWriteNoop = (operation, interfaceName, index, throws) => {
    if (operation === 'define' || operation === 'set') {
      if (throws) throw new TypeErrorValue("Failed to set an indexed property [" + index + "] on '" + interfaceName + "': " + (operation === 'define' ? 'Index' : 'Indexed') + " property setter is not supported.");
      return true;
    }
    return undefined;
  };
  const indexedReadPresent = (operation, interfaceName, index, item, throws) => {
    if (operation === 'get') return item(index);
    if (operation === 'has') return true;
    if (operation === 'descriptor') return {__proto__: null, value: item(index), writable: false, enumerable: true, configurable: true};
    if (operation === 'delete') { if (throws) throw new TypeErrorValue("Failed to delete an indexed property [" + index + "] from '" + interfaceName + "': Index property deleter is not supported."); return false; }
    return undefined;
  };
  const indexed = (prototype, interfaceName, length, item) => named(prototype, function (operation, key, value, throws) {
    if (operation === 'keys') return [];
    if (operation === 'indices') { const keys = []; for (let at = 0; at < length(); at++) push(keys, at); return keys; }
    const index = indexOf(key);
    if (index < 0) return undefined;
    if (operation === 'define' || operation === 'set') return indexedWriteNoop(operation, interfaceName, index, throws);
    if (index >= length()) return undefined;
    return indexedReadPresent(operation, interfaceName, index, item, throws);
  }, true);

  const interfaceObject = (name, length, body, constructible) => {
    const constructor = make(constructible || function () {
      if (new.target === undefined) throw new TypeErrorValue('Illegal constructor');
      throw new TypeErrorValue("Failed to construct '" + name + "': Illegal constructor");
    }, name, length, true, true, false);
    const prototype = constructor.prototype, own = describe(prototype, 'constructor');
    delete prototype.constructor;
    body(prototype);
    define(prototype, 'constructor', own);
    define(prototype, Symbol.toStringTag, {__proto__: null, value: name, configurable: true});
    define(constructor, 'prototype', {__proto__: null, writable: false});
    define(g, name, {__proto__: null, value: constructor, writable: true, configurable: true});
    return prototype;
  };
  const method = (prototype, name, length, fn) => define(prototype, name, {__proto__: null, value: make(fn, name, length), writable: true, enumerable: true, configurable: true});
  const getter = (prototype, name, fn, setter) => define(prototype, name, {__proto__: null, get: make(fn, 'get ' + name, 0), set: setter ? make(setter, 'set ' + name, 1) : undefined, enumerable: true, configurable: true});
  const branded = (kind) => (receiver) => { const value = record(receiver); if (!value || value.kind !== kind) throw new TypeErrorValue('Illegal invocation'); return value; };

  // FileList.
  const listRecord = branded('FileList');
  const FileListPrototype = interfaceObject('FileList', 0, (prototype) => {
    getter(prototype, 'length', function () { return listRecord(this).files.length; });
    method(prototype, 'item', 1, function (index) {
      const files = listRecord(this).files, prefix = failure('execute', 'FileList', 'item');
      required(arguments.length, 1, prefix);
      index = numeric(index, prefix) >>> 0;
      return index < files.length ? files[index] : null;
    });
  });
  define(FileListPrototype, Symbol.iterator, {__proto__: null, value: values, writable: true, configurable: true});
  const createFileList = (files) => {
    const state = {__proto__: null, kind: 'FileList', files};
    const list = indexed(FileListPrototype, 'FileList', () => state.files.length, (index) => state.files[index]);
    setRecord(list, state);
    return list;
  };
  const replaceFiles = (list, files) => { ns.bumpStyleState(); const rows = listRecord(list).files; rows.length = 0; for (let at = 0; at < files.length; at++) push(rows, files[at]); };

  // Per-input selected files: a FileList the input owns, or one adopted from `files = list`.
  const elementState = (element) => {
    let shared = record(element);
    if (!shared) { shared = create(null); shared.kind = 'Element'; setRecord(element, shared); }
    if (!apply(hasOwn, shared, ['fileList'])) define(shared, 'fileList', {__proto__: null, value: null, writable: true});
    return shared;
  };
  const selected = (element) => { const state = record(element); return state && state.fileList ? listRecord(state.fileList).files : null; };
  const ownList = (element) => { const state = elementState(element); if (!state.fileList) state.fileList = createFileList([]); return state.fileList; };
  const clearSelection = (element) => { ns.bumpStyleState(); const files = selected(element); if (files) files.length = 0; };

  const inputPrototype = g.HTMLInputElement.prototype;
  getter(inputPrototype, 'files', function () {
    apply(checkInput, this, []);
    return fileState(this) ? ownList(this) : null;
  }, function (value) {
    apply(checkInput, this, []);
    if (value === null || value === undefined) return;
    if (!record(value) || record(value).kind !== 'FileList') throw new TypeErrorValue(failure('set', 'HTMLInputElement', 'files') + "Failed to convert value to 'FileList'.");
    if (fileState(this)) { ns.bumpStyleState(); elementState(this).fileList = value; }
  });
  getter(inputPrototype, 'webkitEntries', function () { apply(checkInput, this, []); return freeze([]); });

  // Value, reset and clone steps for the filename value mode, called by the form-control core.
  ns.registerFileControls({
    value(element) {
      if (!isInput(element) || !fileState(element)) return undefined;
      const files = selected(element);
      return files && files.length && host ? 'C:\\fakepath\\' + host.name(files[0]) : '';
    },
    setValue(element, value) {
      if (!isInput(element) || !fileState(element)) return false;
      value = value === null ? '' : string(value, failure('set', 'HTMLInputElement', 'value'));
      if (value !== '') throw new Exception(failure('set', 'HTMLInputElement', 'value') + 'This input element accepts a filename, which may only be programmatically set to the empty string.', 'InvalidStateError');
      clearSelection(element);
      return true;
    },
    reset(element) { if (isInput(element) && fileState(element)) clearSelection(element); },
    clone(source, clone) {
      const files = isInput(source) && fileState(source) ? selected(source) : null;
      if (!files || !files.length || !host) return;
      const copies = [];
      for (let at = 0; at < files.length; at++) push(copies, cloneFile(files[at]));
      elementState(clone).fileList = createFileList(copies);
    },
  });
  // Entering the file state discards the dirty value; leaving it detaches the FileList.
  native('type-hook', (element) => {
    if (!isInput(element)) return;
    if (fileState(element)) ns.resetControlValue(element);
    else { const state = record(element); if (state && state.fileList) { ns.bumpStyleState(); state.fileList = null; } }
  });
  // A file control contributes each selected File, or one empty octet-stream File.
  ns.registerFileEntries((element) => {
    if (!host) return null;
    const files = selected(element), entries = [];
    if (files && files.length) for (let at = 0; at < files.length; at++) push(entries, files[at]);
    else push(entries, newFile([], '', 'application/octet-stream'));
    return entries;
  });

  // DataTransfer: a read/write data store that is never in drag-and-drop mode.
  const transferRecord = branded('DataTransfer');
  const normalize = (type) => {
    type = lowerAscii(stripAscii(type));
    if (type === 'text' || apply(startsWith, type, ['text/plain;'])) return 'text/plain';
    return type === 'url' ? 'text/uri-list' : type;
  };
  const changed = (state) => {
    state.types = null;
    if (!state.files) return;
    const files = [];
    for (let at = 0; at < state.items.length; at++) if (state.items[at].kind === 'file') push(files, state.items[at].file);
    replaceFiles(state.files, files);
  };
  const removeAt = (items, index) => { for (let at = index; at < items.length - 1; at++) items[at] = items[at + 1]; items.length--; };
  const removeStrings = (state, type) => {
    let removed = false;
    for (let at = state.items.length - 1; at >= 0; at--) {
      const entry = state.items[at];
      if (entry.kind === 'string' && (type === undefined || entry.type === type)) { removeAt(state.items, at); removed = true; }
    }
    if (removed) changed(state);
  };
  const addString = (state, data, type) => { push(state.items, freeze({__proto__: null, kind: 'string', type, data})); changed(state); };
  const firstURL = (list) => {
    const lines = apply(split, list, ['\n']);
    for (let at = 0; at < lines.length; at++) {
      const line = stripAscii(lines[at]);
      if (line === '' || line[0] === '#') continue;
      const url = native('url', line);
      if (url !== undefined) return url;
    }
    return '';
  };
  // Host-backed operation store (#597 A): a genuine branded DataTransfer whose record holds
  // only {op, epoch}. Every access routes to the Rust operation registry, which owns the
  // store, the stage access mode, quota and the genuine Files; nothing here can forge mode or
  // accounting. Ordinary `new DataTransfer()` keeps the guest-side store above.
  const DRAG_OK = 0, DRAG_NOOP = 1, DRAG_QUOTA = 2, DRAG_DUP = 3;
  const drag = (verb, h, a, b, c, d) => native('hostDrag', verb, h.op, h.epoch, a, b, c, d);
  const quotaError = (prefix) => new Exception(prefix + 'The drag data store exceeded its quota.', 'QuotaExceededError');
  const hostWriteString = (h, replace, type, data, prefix) => {
    const code = drag('write-string', h, replace, type, data);
    if (code === DRAG_QUOTA) throw quotaError(prefix);
    if (code === DRAG_DUP) throw new Exception(prefix + "An item already exists for type '" + type + "'.", 'NotSupportedError');
    return code;
  };
  const effect = (member, which) => function (value) {
    const state = transferRecord(this);
    value = string(value, failure('set', 'DataTransfer', member));
    if (state.host) drag('effect-set', state.host, which, value);
  };
  const DataTransferPrototype = interfaceObject('DataTransfer', 0, (prototype) => {
    getter(prototype, 'dropEffect', function () { const s = transferRecord(this); return s.host ? drag('effect-get', s.host, 'drop') : 'none'; }, effect('dropEffect', 'drop'));
    getter(prototype, 'effectAllowed', function () { const s = transferRecord(this); return s.host ? drag('effect-get', s.host, 'allowed') : 'none'; }, effect('effectAllowed', 'allowed'));
    getter(prototype, 'items', function () { const s = transferRecord(this); return s.host ? createHostItemList(s.host) : createItemList(s); });
    getter(prototype, 'types', function () {
      const state = transferRecord(this);
      if (state.host) return freeze(drag('types', state.host));
      if (!state.types) {
        const types = [];
        let files = false;
        for (let at = 0; at < state.items.length; at++) { const entry = state.items[at]; if (entry.kind === 'file') files = true; else push(types, entry.type); }
        if (files) push(types, 'Files');
        state.types = freeze(types);
      }
      return state.types;
    });
    getter(prototype, 'files', function () {
      const state = transferRecord(this);
      if (state.host) return createFileList(drag('files', state.host));
      if (!state.files) { state.files = createFileList([]); changed(state); }
      return state.files;
    });
    method(prototype, 'clearData', 0, function (format) {
      const state = transferRecord(this);
      const type = format === undefined ? undefined : normalize(string(format, failure('execute', 'DataTransfer', 'clearData')));
      if (state.host) { drag('clear-data', state.host, type); return; }
      removeStrings(state, type);
    });
    method(prototype, 'getData', 1, function (format) {
      const state = transferRecord(this), prefix = failure('execute', 'DataTransfer', 'getData');
      required(arguments.length, 1, prefix);
      format = lowerAscii(stripAscii(string(format, prefix)));
      const type = normalize(format);
      if (state.host) { const data = drag('get-data', state.host, type); if (data === undefined) return ''; return format === 'url' ? firstURL(data) : data; }
      for (let at = 0; at < state.items.length; at++) {
        const entry = state.items[at];
        if (entry.kind === 'string' && entry.type === type) return format === 'url' ? firstURL(entry.data) : entry.data;
      }
      return '';
    });
    method(prototype, 'setData', 2, function (format, data) {
      const state = transferRecord(this), prefix = failure('execute', 'DataTransfer', 'setData');
      required(arguments.length, 2, prefix);
      const type = normalize(string(format, prefix));
      data = string(data, prefix);
      if (state.host) { hostWriteString(state.host, true, type, data, prefix); return; }
      removeStrings(state, type);
      addString(state, data, type);
    });
    method(prototype, 'setDragImage', 3, function (image, x, y) {
      transferRecord(this);
      const prefix = failure('execute', 'DataTransfer', 'setDragImage');
      required(arguments.length, 3, prefix);
      if (!isElement(image)) throw new TypeErrorValue(prefix + "parameter 1 is not of type 'Element'.");
      numeric(x, prefix);
      numeric(y, prefix);
    });
  }, function DataTransfer() {
    if (new.target === undefined) throw new TypeErrorValue("Failed to construct 'DataTransfer': Please use the 'new' operator, this DOM object constructor cannot be called as a function.");
    setRecord(this, {__proto__: null, kind: 'DataTransfer', items: [], files: null, types: null});
  });
  // Host factory, captured by the binding before any page script, then deleted (see
  // create_host_data_transfer). A guest never sees it, so it cannot build an op-backed wrapper.
  g.__dragHostFactory = (op, epoch) => {
    const transfer = create(DataTransferPrototype);
    setRecord(transfer, {__proto__: null, kind: 'DataTransfer', host: {__proto__: null, op, epoch}});
    return transfer;
  };

  // DataTransferItemList and DataTransferItem wrappers are new on every access, like Blink's.
  const itemListRecord = branded('DataTransferItemList'), itemRecord = branded('DataTransferItem');
  let ItemListPrototype, ItemPrototype;
  const createItem = (entry) => { const item = create(ItemPrototype); setRecord(item, {__proto__: null, kind: 'DataTransferItem', entry}); return item; };
  const createItemList = (owner) => {
    const list = indexed(ItemListPrototype, 'DataTransferItemList', () => owner.items.length, (index) => createItem(owner.items[index]));
    setRecord(list, {__proto__: null, kind: 'DataTransferItemList', owner});
    return list;
  };
  // Host-backed item / item-list wrappers (#597 A): a position into the operation store, not
  // a captured entry. Enumeration, payload reads and writes all route through the stage mode.
  const createHostItem = (h, index) => { const item = create(ItemPrototype); setRecord(item, {__proto__: null, kind: 'DataTransferItem', host: h, index}); return item; };
  const createHostItemList = (h) => {
    const list = indexed(ItemListPrototype, 'DataTransferItemList', () => drag('length', h), (index) => createHostItem(h, index));
    setRecord(list, {__proto__: null, kind: 'DataTransferItemList', host: h});
    return list;
  };
  const hostAdd = (h, argc, data, type, prefix) => {
    if (argc === 1) {
      if (!isFile(data)) throw new TypeErrorValue(prefix + "parameter 1 is not of type 'File'.");
      const code = drag('add-file', h, host.type(data), host.name(data), host.size(data), data);
      if (code === DRAG_QUOTA) throw quotaError(prefix);
      return code === DRAG_NOOP ? null : createHostItem(h, drag('length', h) - 1);
    }
    data = string(data, prefix); type = string(type, prefix);
    const code = hostWriteString(h, false, type, data, prefix);
    return code === DRAG_NOOP ? null : createHostItem(h, drag('length', h) - 1);
  };
  ItemListPrototype = interfaceObject('DataTransferItemList', 0, (prototype) => {
    getter(prototype, 'length', function () { const r = itemListRecord(this); return r.host ? drag('length', r.host) : r.owner.items.length; });
    method(prototype, 'add', 1, function (data, type) {
      const r = itemListRecord(this), prefix = failure('execute', 'DataTransferItemList', 'add');
      required(arguments.length, 1, prefix);
      if (r.host) return hostAdd(r.host, arguments.length, data, type, prefix);
      const owner = r.owner;
      if (arguments.length === 1) {
        if (!isFile(data)) throw new TypeErrorValue(prefix + "parameter 1 is not of type 'File'.");
        const entry = freeze({__proto__: null, kind: 'file', type: host.type(data), file: data});
        push(owner.items, entry);
        changed(owner);
        return createItem(entry);
      }
      data = string(data, prefix);
      type = string(type, prefix);
      for (let at = 0; at < owner.items.length; at++) {
        const entry = owner.items[at];
        if (entry.kind === 'string' && entry.type === type) throw new Exception(prefix + "An item already exists for type '" + type + "'.", 'NotSupportedError');
      }
      addString(owner, data, type);
      return createItem(owner.items[owner.items.length - 1]);
    });
    method(prototype, 'clear', 0, function () {
      const r = itemListRecord(this);
      if (r.host) { drag('clear-all', r.host); return; }
      const owner = r.owner;
      if (owner.items.length) { owner.items.length = 0; changed(owner); }
    });
    method(prototype, 'remove', 1, function (index) {
      const r = itemListRecord(this), prefix = failure('execute', 'DataTransferItemList', 'remove');
      required(arguments.length, 1, prefix);
      index = numeric(index, prefix) | 0;
      if (r.host) { if (drag('remove', r.host, index) === DRAG_NOOP) throw new Exception(prefix + 'The list is not writable.', 'InvalidStateError'); return; }
      const owner = r.owner;
      if (index >= 0 && index < owner.items.length) { removeAt(owner.items, index); changed(owner); }
    });
  });
  define(ItemListPrototype, Symbol.iterator, {__proto__: null, value: values, writable: true, configurable: true});
  ItemPrototype = interfaceObject('DataTransferItem', 0, (prototype) => {
    getter(prototype, 'kind', function () { const r = itemRecord(this); return r.host ? drag('item-kind', r.host, r.index) : r.entry.kind; });
    getter(prototype, 'type', function () { const r = itemRecord(this); return r.host ? drag('item-type', r.host, r.index) : r.entry.type; });
    method(prototype, 'getAsFile', 0, function () { const r = itemRecord(this); if (r.host) { const f = drag('item-file', r.host, r.index); return f === undefined ? null : f; } return r.entry.kind === 'file' ? r.entry.file : null; });
    method(prototype, 'getAsString', 1, function (callback) {
      const r = itemRecord(this), prefix = failure('execute', 'DataTransferItem', 'getAsString');
      required(arguments.length, 1, prefix);
      if (callback === null || callback === undefined) return;
      if (typeof callback !== 'function') throw new TypeErrorValue(prefix + "parameter 1 is not of type 'Function'.");
      // Capture the value NOW, under current access. A later disassociation cannot erase an
      // already-admitted callback, and cannot grant a new read (native returns undefined).
      if (r.host) { const value = drag('item-string', r.host, r.index); if (value !== undefined) native('schedule', () => apply(callback, undefined, [value])); return; }
      if (r.entry.kind === 'string') native('schedule', () => apply(callback, undefined, [r.entry.data]));
    });
    method(prototype, 'webkitGetAsEntry', 0, function () { itemRecord(this); return null; });
    method(prototype, 'getAsFileSystemHandle', 0, function () { itemRecord(this); return apply(resolve, PromiseValue, [undefined]); });
  });
})();
