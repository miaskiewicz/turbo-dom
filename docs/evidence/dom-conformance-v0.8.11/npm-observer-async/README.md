# npm MutationObserver async controls

`results.json` SHA-256: `30a060e2c79e21f73a4ea92d6b4137558e95bbea8806ea802566fe1b84f01624`.
At WPT revision `e4262470e942d456c363f674c6b5eec749845aca`, npm and Chrome
158.0.8127.88 returned the same 3 callback-order and 17 transient-observer IDs.
Chrome passed all 20. npm reported 6 passes and 14 failures, including callback
order and removed-subtree observation. All npm outcomes remain provisional.

The npm host uses real Node timers, a split VM global and the runtime observer.
Before each run, a separate environment checks Promise and queueMicrotask order
and verifies that a deliberate observer callback assertion becomes a WPT
failure. The worker pins source and testharness bytes, records both host checks,
and reports incomplete runs as timeouts with prior results retained. This is a
bounded host check, not a complete browser microtask or Window conformance claim.
The npm reports record dirty source and parser hashes; binary-to-source identity
is not proven.
