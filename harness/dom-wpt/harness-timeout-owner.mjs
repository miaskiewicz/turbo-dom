const SetCtor = Set, apply = Reflect.apply;
const {add,delete:remove,clear,forEach} = Set.prototype;

// Capture only synchronous host initialization, before fixture code runs.
export function createHarnessTimeoutOwner() {
  const schedule = globalThis.setTimeout, cancel = globalThis.clearTimeout;
  const owned = new SetCtor();
  let depth = 0;
  return {
    setTimeout(...args) {
      const timer = schedule(...args);
      if (depth) apply(add,owned,[timer]);
      return timer;
    },
    clearTimeout(timer) {
      apply(remove,owned,[timer]);
      return cancel(timer);
    },
    capture(run) {
      depth++;
      try { return run(); } finally { depth--; }
    },
    complete() {
      apply(forEach,owned,[timer=>cancel(timer)]);
      apply(clear,owned,[]);
    },
  };
}
