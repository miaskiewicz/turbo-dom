# Historical mutation event fixture

At WPT revision `e4262470e942d456c363f674c6b5eec749845aca`, npm and Chrome
158.0.8127.88 completed the same 10 named subtests with no failures. The source
uses Promise tests and real zero-delay timers. It reads no parser-time state and
loads only the two pinned testharness resources. The npm adapter uses a separate
VM global and real npm Window, so its outcomes remain provisional split-Window
evidence rather than ordinary passes.

The npm run was recorded from a dirty working tree. Its parser binary hash and
tracked diff hash are in the report; binary-to-source identity is not proven.
The result files have SHA-256:

- `npm.json`: `4ef3a1cdc2640fa63dac0ef34a9b683120c95f932f937a8d27af133bb686f6a2`
- `chrome.json`: `1f8f4f6be44ef29f145722827bfebf0e5d4bd74685508a5cda9d830ece9d0985`
