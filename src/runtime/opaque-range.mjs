// Private value-space range registry. The DOM host supplies validated edits.
const apply = Reflect.apply, create = Object.create;
const WeakMapCtor = WeakMap, weakGet = WeakMap.prototype.get, weakSet = WeakMap.prototype.set, weakDelete = WeakMap.prototype.delete;
const WeakRefCtor = typeof WeakRef === 'function' ? WeakRef : null;
const weakDeref = WeakRefCtor ? WeakRefCtor.prototype.deref : null;
const Finalizer = typeof FinalizationRegistry === 'function' ? FinalizationRegistry : null;
const finalRegister = Finalizer ? Finalizer.prototype.register : null, finalUnregister = Finalizer ? Finalizer.prototype.unregister : null;
const slice = String.prototype.slice, isInteger = Number.isSafeInteger;
const controls = new WeakMapCtor(), states = new WeakMapCtor();
let controlHead = null, activeCount = 0;
const finalizer = Finalizer ? new Finalizer(entry => removeEntry(entry, false)) : null;
function object() { return create(null); }
function get(map, key) { return apply(weakGet, map, [key]); }
function set(map, key, value) { apply(weakSet, map, [key, value]); }
function deref(ref) { return apply(weakDeref, ref, []); }
function removeRecord(record) {
  if (!record.linked) return;
  record.linked = false;
  if (record.previous) record.previous.next = record.next; else controlHead = record.next;
  if (record.next) record.next.previous = record.previous;
  record.previous = record.next = null;
  const control = deref(record.control);
  if (control && get(controls, control) === record) apply(weakDelete, controls, [control]);
}
function removeEntry(entry, unregister) {
  if (!entry.active) return;
  entry.active = false;
  const record = entry.record;
  if (entry.previous) entry.previous.next = entry.next; else record.head = entry.next;
  if (entry.next) entry.next.previous = entry.previous;
  entry.previous = entry.next = null;
  record.count--; activeCount--;
  if (unregister && finalizer) apply(finalUnregister, finalizer, [entry]);
  if (record.count === 0) removeRecord(record);
}
function sweep(record) {
  let entry = record.head;
  while (entry) { const next = entry.next; if (!deref(entry.range)) removeEntry(entry, true); entry = next; }
  record.sweepAt = record.count * 2 > 256 ? record.count * 2 : 256;
}
function state(range) {
  const value = get(states, range);
  if (!value) throw new TypeError('Illegal invocation');
  return value;
}
function rangeObject(value) {return value!==null&&(typeof value==='object'||typeof value==='function');}
function validateOpaqueRange(control,range,start,end) {
  if (!rangeObject(control) || !rangeObject(range) || get(states, range)) throw new TypeError('Invalid opaque range');
  if (!isInteger(start) || !isInteger(end) || start < 0 || end < start) throw new TypeError('Invalid opaque offsets');
}
function relinkRecord(record,control) {
  record.previous = null; record.next = controlHead; record.linked = true;
  if (controlHead) controlHead.previous = record;
  controlHead = record; set(controls, control, record);
}
export function registerOpaqueValueRange(control, range, start, end) {
  if (!WeakRefCtor) throw new TypeError('WeakRef is unavailable');
  validateOpaqueRange(control,range,start,end);
  let record = get(controls, control);
  if (!record) {
    record = object(); record.control = new WeakRefCtor(control); record.head = null; record.count = 0; record.sweepAt = 256;
    record.previous = null; record.next = controlHead; record.linked = true;
    if (controlHead) controlHead.previous = record;
    controlHead = record; set(controls, control, record);
  } else if (!finalizer && record.count >= record.sweepAt) sweep(record);
  // A sweep may remove an empty record; re-register it before adding a range.
  if (!record.linked) relinkRecord(record,control);
  const entry = object(); entry.range = new WeakRefCtor(range); entry.record = record; entry.previous = null; entry.next = record.head; entry.active = true;
  if (record.head) record.head.previous = entry;
  record.head = entry; record.count++; activeCount++;
  const value = object(); value.start = start; value.end = end; value.control = control; value.entry = entry;
  set(states, range, value);
  if (finalizer) apply(finalRegister, finalizer, [range, entry, entry]);
}
export function opaqueValueRangeControl(range) { return state(range).control; }
export function opaqueValueRangeStart(range) { return state(range).start; }
export function opaqueValueRangeEnd(range) { return state(range).end; }
export function opaqueValueRangeCollapsed(range) { const value = state(range); return value.start === value.end; }
export function disconnectOpaqueValueRange(range) {
  const value = state(range); value.start = value.end = 0; value.control = null;
  if (value.entry) { removeEntry(value.entry, true); value.entry = null; }
}
export function disconnectOpaqueValueRanges(control) {
  const record = get(controls, control);
  if (!record) return;
  let entry = record.head;
  while (entry) {
    const next = entry.next, range = deref(entry.range);
    if (range) disconnectOpaqueValueRange(range); else removeEntry(entry, true);
    entry = next;
  }
}
export function hasActiveOpaqueRanges() { return activeCount !== 0; }
export function forEachOpaqueControl(callback) {
  const snapshot = object(); let count = 0;
  for (let record = controlHead; record; record = record.next) snapshot[count++] = record;
  for (let i = 0; i < count; i++) {
    const record = snapshot[i];
    if (!record.linked) continue;
    const control = deref(record.control);
    if (control) { if (!finalizer) sweep(record); if (record.linked) callback(control); }
    else { let entry = record.head; while (entry) { const after = entry.next; removeEntry(entry, true); entry = after; } }
  }
}

// Pinned Chrome uses a distinct end-boundary rule for edits at offset zero.
function shifted(point, start, end, added) {
  if (point <= start) return point;
  if (point < end) return start;
  return point + added - (end - start);
}
function validateOpaqueEdit(start,end,oldValue,newValue) {
  if (typeof oldValue !== 'string' || typeof newValue !== 'string' || !isInteger(start) || !isInteger(end) || start < 0 || end < start || end > oldValue.length) throw new TypeError('Invalid opaque edit');
}
function shiftOpaqueRange(range,start,end,added,newValue) {
      const value = state(range), originalEnd = value.end;
      value.start = shifted(value.start, start, end, added);
      value.end = start === 0 && end > 0 && originalEnd === end ? 0 : shifted(originalEnd, start, end, added);
      if (value.start > newValue.length) value.start = value.end = newValue.length;
      if (value.start > value.end) value.start = value.end;
}
export function replaceOpaqueValueRanges(control, start, end, oldValue, newValue) {
  validateOpaqueEdit(start,end,oldValue,newValue);
  if (oldValue === newValue) return;
  const added = newValue.length - (oldValue.length - (end - start));
  if (added < 0 || apply(slice, oldValue, [0, start]) !== apply(slice, newValue, [0, start]) || apply(slice, oldValue, [end]) !== apply(slice, newValue, [start + added])) throw new TypeError('Opaque edit changed outside replacement');
  const record = get(controls, control);
  if (!record) return;
  let entry = record.head;
  while (entry) {
    const next = entry.next, range = deref(entry.range);
    if (!range) removeEntry(entry, true);
    else {
      shiftOpaqueRange(range,start,end,added,newValue);
    }
    entry = next;
  }
}

// Convert both Web IDL offsets before reading the current control value.
// readLength must return the actual nonnegative integer value length.
// A null result means the host must throw IndexSizeError in its own realm.
export function opaqueValueOffsets(start, end, readLength) {
  const first = start >>> 0, last = end >>> 0;
  const length = readLength();
  if (first > length || last > length) return null;
  return {__proto__: null, start: first, end: last < first ? first : last};
}

// The caller supplies the current null-namespace type attribute or null.
const opaqueCharCodeAt = String.prototype.charCodeAt, opaqueFromCharCode = String.fromCharCode;
const opaqueInputTypes = {__proto__: null, text: true, search: true, tel: true, url: true, password: true,
  email: true, number: true, range: true, date: true, 'datetime-local': true, month: true,
  week: true, time: true, color: true, checkbox: true, radio: true, file: true, hidden: true,
  submit: true, image: true, reset: true, button: true};
export function opaqueInputType(raw) {
  if (raw === null) return 'text';
  if (typeof raw !== 'string') throw new TypeError('Expected input type attribute');
  if (raw.length > 14) return 'text';
  let type = '';
  for (let i = 0; i < raw.length; i++) {
    const code = apply(opaqueCharCodeAt, raw, [i]);
    type += code >= 65 && code <= 90 ? apply(opaqueFromCharCode, undefined, [code + 32]) : apply(slice, raw, [i, i + 1]);
  }
  return opaqueInputTypes[type] ? type : 'text';
}
export function opaqueInputTypeSupported(type) {
  return type === 'text' || type === 'search' || type === 'tel' || type === 'url' || type === 'password';
}
