# Container keyframe definitions

Captured on 2026-12-16 with headed Chrome for Testing 158.0.8127.88, a fresh
profile, a local HTML page and direct CDP. Executable SHA-256:
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The JSON pins probe/collector hashes and records browser version and flags.

Chrome applies the keyframe definition inside an unmatched container rule.
The animation exists and both opacity boundary frames are `1`. This differs
from an unresolved import, which has no resolved animation in this capture.

To recapture with the pinned executable and a fresh output:

```sh
TURBO_SURF_CHROME_PATH='/path/to/Google Chrome for Testing' node collect.mjs new-control.json
```
