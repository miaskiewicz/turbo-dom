# Virtual timer errors

Chrome for Testing 158.0.8127.88 on macOS ARM64 ran `chrome-control.cjs` with the pinned WPT `testharness.js`. The saved JSON records source, harness, and binary hashes. It shows a thrown timer reports a Window error, a later timer runs, and the harness finishes with error status.

The native virtual host reports same-realm timer errors and continues tasks with normal microtask checkpoints. A run with any thrown timer remains a harness error; delivered rows are diagnostic only. Foreign callbacks fail closed because this host does not certify frames. The tests cover prevented and unprevented errors, throwing error listeners, later tasks, microtask order, task limits, and termination. They do not prove a full browser event loop.

Run the proof with `WPT_CHECKOUT=/path/to/wpt WPT_ASYNC_PROBE=/path/to/wpt_async_probe node --test harness/dom-wpt/virtual-error-retention.test.mjs`. The Chrome control has local binary and Playwright paths that must be adjusted elsewhere.
