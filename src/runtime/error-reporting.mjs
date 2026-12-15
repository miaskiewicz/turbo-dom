import { Event, addWindowEventListener, removeWindowEventListener, dispatchWindowErrorEvent } from './events.mjs';

const hostLogError = globalThis.console?.error?.bind(globalThis.console);
export function reportToHost(error) { try { hostLogError?.(error); } catch {} }
export class ErrorEvent extends Event {
  #fields;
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

export function installErrorReporting(window, base) {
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
  base.reportError = makeReporter(window);
}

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
    const event = new ErrorEvent('error', {message,error,cancelable:true});
    reporting = true;
    try {
      const result = dispatchWindowErrorEvent(window, event);
      for (const failure of result.errors) reportToHost(failure);
      if (result.uncanceled) reportToHost(error);
    } catch (failure) { reportToHost(failure); }
    finally { reporting = false; }
  };
}
