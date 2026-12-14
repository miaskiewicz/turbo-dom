# Synchronous npm node fixtures

Six reviewed authored HTML fixtures were run with the npm worker and Chrome for Testing 158.0.8127.88. Both completed and reported the same ordered 22 subtest names, all passing. The worker pins the source bytes and testharness files before execution. These fixtures do not need a frame, parser-time execution, asynchronous tasks, or cross-realm exception checks.

The WPT checkout was at `e4262470e942d456c363f674c6b5eec749845aca`. `smoke.json` SHA-256: `b59781bd9d4a94626826dc169afbb9ccc8a939ccd0a9135b8f679c3c6f8b1450`; its records contain exact source hashes and both raw outputs. The Chrome executable SHA-256 was `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`. The local parser addon was `4f7de29ee31a0a31cef3a9f0c60b7ac18d31347ea4cf32d60810dd5231da3a8a`; the local parser WASM was `dc415e98d28305bf34aea65444cdbee1e63bced705c6213b6b77b1392f1bf833`. These hashes identify files used locally, not their build source.

For each source in `harness/dom-wpt/cohorts/nodes-npm-authored.mjs`, run `nodes-npm-authored-worker.mjs WPT_ROOT SOURCE` and `chrome-worker.mjs WPT_ROOT SOURCE CHROME PLAYWRIGHT`, then compare harness completion and each ordered name and status. This targeted smoke does not claim a full battery run.
