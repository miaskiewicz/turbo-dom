# npm asynchronous abort controls

`results.json` SHA-256: `98d5c87e1e9ecc5353af032ee5ca9815ca9bd6be1ca26a2969be8d6356ebe8b1`.
It records paired npm and Chrome 158 results for the three exact Window sources
at WPT revision `e4262470e942d456c363f674c6b5eec749845aca`. Each pair has the
same 2, 3, or 14 named subtests and no failures. Source and harness hashes are
included with each result. The npm parser binary's build provenance was not
verified; its SHA-256 and Node version are recorded in the JSON.

The npm runtime exposes Node host AbortController, AbortSignal and DOMException.
The adapter uses real Node timers and a separate VM global, so all npm outcomes
are provisional host evidence and must not count as ordinary DOM passes. The
worker admits only the pinned Window variants, verifies their source and helper
bytes, preserves failures, and reports a timeout with completed results if the
WPT does not finish. It does not claim worker-global or browser event-loop
conformance.
