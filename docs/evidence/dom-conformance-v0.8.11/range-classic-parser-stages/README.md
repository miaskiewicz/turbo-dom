# Range classic parser script stages

The five pinned Range fixtures load testharness, the suppressed reporter, a shared helper, and a final inline script. Chrome 158 sees 3 body children at testharness entry, 7 at helper entry, and 10 at the final script. The former native tail-only host saw 9 at both early boundaries. The saved Chrome control records those boundaries and Promise, mutation observer and load order.

For those exact pinned resource closures, the native host now keeps the future script and text nodes private until their parser boundary. It checks the node shape, insertion parent, anchor, owners and ordering, and fails closed on drift. It checkpoints between script stages and before load. Real-worker controls match the saved Chrome trace across all five files, detect altered insertion, reject v1 or missing proof, and check V8 termination. The host still suppresses the reporter and is not a full streaming parser; all cases remain provisional.

The compressed reports contain 33,902 passing rows. Their ordered names, statuses and resource hashes match the frozen 9a5 Chrome report. The saved candidate probe was an incremental local build; its binary hash alone does not establish source identity. Old tail-only reports remain saved as history but lack the v2 stage proof and are now uncomparable.

Run `WPT_CHECKOUT=/path/to/wpt WPT_CLASSIC_PROBE=/path/to/wpt_classic_probe node --test harness/dom-wpt/range-stages-classic.test.mjs`. The Chrome collector uses local Playwright and binary paths.
