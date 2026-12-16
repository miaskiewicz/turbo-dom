# Independent abort GC diagnostic

This diagnostic makes **no conformance pass claim** and does not change or replace
`test/abort-gc.test.mjs`. A zero exit status means both bounded measurements
completed, not that the existing test passed.

```sh
/opt/homebrew/opt/node@22/bin/node harness/dom-wpt/native-abort-gc-proof.mjs --output=/tmp/gc-node22.json
node harness/dom-wpt/native-abort-gc-proof.mjs --output=/tmp/gc-node26.json
```

The runner launches two separate `--expose-gc` processes, each bounded to 15
seconds. The native child imports no runtime module. Both execute the identical
source in `test/fixtures/native-abort-gc-control.js`. Reports retain the source
SHA-256, runtime source hashes, Node version, executable, and every raw result.
Rooted source controllers survive throughout each measurement. Each phase uses
50 `setImmediate`/GC rounds. Requests stay rooted through the post-abort phase,
then are released before the final phase.

Recorded outcomes in `oracles/native-abort-gc-node{22,26}.json`:

| Source composite | Before abort | After abort, Request alive | After Request release |
| --- | --- | --- | --- |
| Node22 native Request source | alive | collected | collected |
| Node22 runtime Request source | alive | collected | collected |
| Node26 native Request source | alive | alive | collected |
| Node26 runtime Request source | alive | alive | collected |

Every request receives the exact abort reason. Every active callback runs once.
Active abort delivery survives GC in both hosts. The old test still fails on
Node22 at its `after['runtime-request']` assertion: it expects Node26's source
retention after abort. That difference also occurs with purely native Node22
objects; it does not demonstrate lost runtime abort work.

A second recorded difference is the native listener composite: Node22 retains it
after abort; Node26 and runtime composites collect it. The original loop would
also reject the native Node22 listener result after the earlier request failure.

Node22's bundled Undici `buildAbort` unregisters its Request finalizer holdings
when cancellation is delivered. Those holdings previously retained the source
signal. Forcing the runtime source to outlive its delivered abort until a native
Request is released would require ownership of a native Request that the runtime
does not receive. No host patch or caller heuristic is added here. GC timing can
vary; these are bounded host observations, not a browser GC guarantee.
