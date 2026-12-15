# Range classic lifecycle

In Chrome 158, the five pinned Range fixtures see `loading` at each script boundary. Chrome then fires trusted `readystatechange`, `DOMContentLoaded`, `readystatechange` and `load` events, with the expected interactive/complete phases and a microtask checkpoint after each event. The load event has the legacy document target and Window current target. The saved Chrome control records this trace. The prior v2 native host reported `complete` during every script; the v3 host reports `loading` and matches the tested lifecycle trace.

The host parser token is bound to the native document, tree serial, generation and thread. `document.open`, document replacement, invalid phase order, changed body, own readiness property or prototype getter, event dispatch failure, handler error and termination fail closed. Native tests cover token reentry, inert and replaced documents, snapshot restore and missing or failed private event dispatch. Real-worker controls cover all five files, old v2 proof rejection and lifecycle faults. The guard checks the readiness getter and value; it does not attest its setter or descriptor flags.

The compressed reports contain 33,902 passing rows whose ordered names, statuses and resource hashes match the frozen 9a5 Chrome report. The local candidate probe was an incremental build; its binary hash alone does not establish source identity. The v3 proof is required for these cases; old reports are not rewritten.

The host still uses `about:blank`, does not provide Chrome's null `window.opener`, suppresses the reporter and is not a full streaming parser. Those gaps are visible in the Chrome control. The five outcomes remain provisional.

Set `WPT_CHECKOUT` and `WPT_CLASSIC_PROBE` to run `node --test harness/dom-wpt/range-lifecycle-classic.test.mjs`. The old/new native control also needs `WPT_OLD_CLASSIC_PROBE`. The Chrome collector uses local Playwright and binary paths.
