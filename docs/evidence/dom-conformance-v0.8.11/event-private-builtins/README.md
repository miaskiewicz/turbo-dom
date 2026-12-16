# Sensor/storage captured intrinsics and performance replacement

Base: `66a03fb08`. Runtime/tests: `86b316c56`.
Three separate commits preserve the boundaries of the repairs:

- `345c8a969`: DeviceMotionEvent and DeviceOrientationEvent use an indexed walk
  over private field names, captured Number, and captured WeakMap operations.
  StorageEvent's constructor, getters and legacy initializer use captured
  WeakMap get/set/has. The original mechanical builtin sweep and its known
  violation list remain unchanged. The new hostile-patch regression covers all
  three constructors, getters, storage reinitialization and invalid receivers.
- `2115c579e`: window.performance is a branded replaceable accessor, as observed
  in pinned Chrome 158.0.8127.88. Assignment now creates writable, enumerable,
  configurable own data. Its original platform object is held in a native V8
  private slot, so a getter borrowed onto another genuine Window obtains that
  Window's original object without guest property reads or strong Rust roots.
  Null/undefined receivers default to the getter's Window; fake receivers fail
  without executing proxy traps. The original CSS inspection-clock test is
  unchanged and now passes all four clock-poison cases.
- `86b316c56`: the public createEvent test retains its original captured-interface
  guarantee for the now-supported StorageEvent. Both fake and genuine subclass
  replacements must leave the captured built-in constructor intact. The test
  additionally checks legacy initialization, private field values, real dispatch
  and listener identity. A fresh pinned Chrome control observes both cases.

The first full package check exposed two failures outside the original mutation
library baseline: the CSS clock test and an obsolete StorageEvent test expectation.
The clock test also fails when the exact parent event_listeners.js is restored;
that raw control is retained. The non-writable performance data property silently
ignored assignment-based poison cases. Fixing its real replaceable behavior
repairs the test without changing its assertions. Both Chrome controls retain
exact collector and executable hashes in the adjacent source fixtures:
`performance_replaceable_chrome158.json` and `storage_event_capture_chrome158.json`.

Final command:

```
cargo test --offline -p turbo-dom-browser-env --features host-internals,test-support --no-fail-fast
```

All 37 library, enabled integration and doctest result sets pass: **2030 passed,
0 failed**, with **10 existing ignored performance tests**. The library result is
1768 passed, 0 failed, 10 ignored. No tests or known violations were skipped or
added to an exception list by these fixes. The final targeted event/sweep run
passes 34/34. The two previously failing external binaries pass 15/15 together.
Rust formatting and the DOM deviation registry check also pass; only the two
shifted existing code-marker line numbers were refreshed.

`manifest.json` retains the runtime/base commits, exact SDK hashes, toolchain,
source hashes and compressed raw logs, including all earlier failures. The
separate native-entry-profile feature is not enabled by this command, matching
its declared Cargo feature requirement. Run `node` on `verify.mjs` in this folder
to check log hashes, passing totals and the retained pinned Chrome receipts.
