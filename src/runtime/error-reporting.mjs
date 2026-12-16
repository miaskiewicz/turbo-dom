import { Event, addWindowEventListener, removeWindowEventListener, dispatchWindowErrorEvent, isWindowEventTarget, installEventExceptionReporter } from './events.mjs';

installEventExceptionReporter((window,error)=>windowErrorReporter(window)(error));

const hostLogError = globalThis.console?.error?.bind(globalThis.console);
export function reportToHost(error) { try { hostLogError?.(error); } catch {} }
const reporters = new WeakMap(), reporterGet = WeakMap.prototype.get, reporterSet = WeakMap.prototype.set, reporterDelete = WeakMap.prototype.delete, reporterApply = Reflect.apply;
const reporterAliases = new WeakMap();
const reportingError = Error, reportingDescriptor = Object.getOwnPropertyDescriptor;
const reportingIsError = reportingDescriptor(reportingError, 'isError')?.value;
const reportingStackGetter = reportingDescriptor(new reportingError(), 'stack')?.get;
const reportingPrepareStack = reportingDescriptor(reportingError, 'prepareStackTrace');
const reportingStackPattern = /(?:\(|\s)([^()\n]+):(\d+):(\d+)\)?$/m;
const reportingStackMatch = RegExp.prototype.exec, reportingTrim = String.prototype.trim, reportingNumber = Number;
function originalErrorStack(error) {
  const stack = reportingDescriptor(error, 'stack');
  const prepare = reportingDescriptor(reportingError, 'prepareStackTrace');
  if (!reportingStackGetter || stack?.get !== reportingStackGetter) return false;
  return prepare?.value === reportingPrepareStack?.value && prepare?.get === reportingPrepareStack?.get;
}
function errorLocation(error) {
  try {
    if (typeof reportingIsError !== 'function' || !reporterApply(reportingIsError, reportingError, [error])) return {};
    if (!originalErrorStack(error)) return {};
    const text = reporterApply(reportingStackGetter, error, []);
    if (typeof text !== 'string') return {};
    const match = reporterApply(reportingStackMatch, reportingStackPattern, [text]);
    return match ? {filename:reporterApply(reportingTrim,match[1],[]), lineno:reportingNumber(match[2]), colno:reportingNumber(match[3])} : {};
  } catch { return {}; }
}
let setReportedException;
export class ErrorEvent extends Event {
  #fields;
  static { setReportedException = (event, error) => { event.#fields.error = error; }; }
  constructor(type, init = {}) {
    if (!arguments.length) throw new TypeError('Event type required');
    super(type, init);
    init ??= {};
    const colno=init.colno, error=init.error, filename=init.filename, lineno=init.lineno, message=init.message;
    this.#fields = {
      colno: colno === undefined ? 0 : +colno >>> 0,
      error: error === undefined ? null : error,
      filename: filename === undefined ? '' : `${filename}`,
      lineno: lineno === undefined ? 0 : +lineno >>> 0,
      message: message === undefined ? '' : `${message}`,
    };
  }
  get message() { return this.#fields.message; }
  get filename() { return this.#fields.filename; }
  get lineno() { return this.#fields.lineno; }
  get colno() { return this.#fields.colno; }
  get error() { return this.#fields.error; }
}
for (const name of ['message', 'filename', 'lineno', 'colno', 'error']) {
  Object.defineProperty(ErrorEvent.prototype, name, {enumerable:true});
}
Object.defineProperty(ErrorEvent.prototype, Symbol.toStringTag, {value:'ErrorEvent',configurable:true});

export function windowErrorReporter(window) {
  const reporter = reporterApply(reporterGet, reporters, [window]);
  if (!reporter) throw new TypeError('Illegal invocation');
  return reporter;
}

function restoreReporterAlias(target, entry) {
  while (entry && !entry.active) entry = entry.previous;
  if (entry) reporterApply(reporterSet, reporterAliases, [target, entry]);
  else reporterApply(reporterDelete, reporterAliases, [target]);
}

export function bindInstalledWindowReporter(window, target) {
  if (!isWindowEventTarget(window) || target === null || typeof target !== 'object') throw new TypeError('Invalid installed Window receiver');
  const entry = {reporter:windowErrorReporter(window), previous:reporterApply(reporterGet, reporterAliases, [target]), active:true};
  reporterApply(reporterSet, reporterAliases, [target, entry]);
  return () => {
    entry.active = false;
    if (reporterApply(reporterGet, reporterAliases, [target]) === entry) restoreReporterAlias(target, entry.previous);
  };
}

function operationReporter(receiver) {
  const alias = reporterApply(reporterGet, reporterAliases, [receiver]);
  return alias ? alias.reporter : windowErrorReporter(receiver);
}

function reportOperation(window) {
  const fallback = new WeakRef(window);
  return {reportError(error) {
    if (!arguments.length) throw new TypeError('An error is required');
    const receiver = this ?? fallback.deref();
    if (receiver === undefined) { reportToHost(error); return; }
    const reporter = operationReporter(receiver);
    try { reporter(error); } catch { reportToHost(error); }
  }}.reportError;
}

export function installErrorReporting(window, base) {
  if (!isWindowEventTarget(window)) throw new TypeError('Illegal invocation');
  let handler = null, listener = null;
  Object.defineProperty(base, 'onerror', {enumerable:true, configurable:true,
    get() { return handler; },
    set(value) {
      if (listener) removeWindowEventListener(window, ['error', listener]);
      handler = typeof value === 'function' ? value : null;
      listener = handler ? event => {
        if (Reflect.apply(handler, window, [event.message, event.filename, event.lineno, event.colno, event.error]) === true) event.preventDefault();
      } : null;
      if (listener) addWindowEventListener(window, ['error', listener]);
    },
  });
  reporterApply(reporterSet, reporters, [window, makeReporter(window)]);
  base.reportError = reportOperation(window);
}

export function uninstallErrorReporting(window) {reporterApply(reporterDelete,reporters,[window]);}

function makeReporter(window) {
  const target = new WeakRef(window);
  let reporting = false;
  return function reportError(error) {
    if (!arguments.length) throw new TypeError('An error is required');
    const window = target.deref();
    if (!window) { reportToHost(error); return; }
    if (reporting) { reportToHost(error); return; }
    let message;
    try { message = 'Uncaught ' + String(error); } catch { message = 'Uncaught'; }
    const event = new ErrorEvent('error', {message,error,cancelable:true,...errorLocation(error)});
    setReportedException(event, error);
    reporting = true;
    try {
      const result = dispatchWindowErrorEvent(window, event);
      for (const failure of result.errors) reportToHost(failure);
      if (result.uncanceled) reportToHost(error);
    } catch (failure) { reportToHost(failure); }
    finally { reporting = false; }
  };
}
