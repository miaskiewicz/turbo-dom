# npm Range and Node position controls

Chrome for Testing 158.0.8127.88, executable SHA-256 `61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`, produced the adjacent JSON controls. The collectors include the local executable and Playwright paths used for this run.

- `node-position-chrome-control.cjs`: SHA-256 `c0e930027458d31bb0c5ecfd6103ffd042242a4bd7d36d79908329e6b74322f7`; JSON SHA-256 `fad8731bdeaea5f2164e7f1030050a1cc43e3c7ad4cca70fff61b94429319151`.
- `range-boundary-chrome-control.cjs`: SHA-256 `595dba97bb5b8e8eda99893088bb4e31c1a0eb07aaefca0f0591da1ec754c0ad`; JSON SHA-256 `bdd8dfb31c6a6d2245756778b26012f67d3243a1588b225c875a4b88f00984a5`.

For disconnected nodes, Chrome permits implementation-specific ordering. The test checks stable inverse order and required flags, rather than one arbitrary order.

The local provisional WPT host ran `battery-run.mjs --execute --wpt /private/tmp/turbo-dom-wpt-checkout --only /dom/<path> --engine npm`. Results matched all named subtests in the saved Chrome run at source 7c1e278a9, with no npm or Chrome failures:

| Fixture | Matching subtests |
| --- | ---: |
| ranges/Range-comparePoint.html | 5,580 |
| ranges/Range-compareBoundaryPoints.html | 9,313 |
| ranges/Range-intersectsNode.html | 2,356 |
| ranges/Range-isPointInRange.html | 5,733 |
| nodes/Node-compareDocumentPosition.html | 1,444 |

These npm host results remain provisional; the shared classic adapter uses a preparsed document and split realm. Missing static Node constants previously corrupted the Range fixtures' own expected-order calculations. The count improvement must not be presented as fixing the same number of independent Range defects. The controls above independently exercise the changed npm behavior. Final release source and artifacts must be rechecked in the final battery.
