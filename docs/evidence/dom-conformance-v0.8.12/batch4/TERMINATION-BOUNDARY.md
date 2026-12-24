# #680: current SDK termination boundary

This issue is **not fixed**. The original ignored regression remains intact.
Its unchanged explicit run fails: a native input listener requests termination,
yet change fires before the outer JavaScript evaluation receives termination.
It is kept in v0.9.0 pending a supported SDK mechanism; no V8 fork update is
included in this release. This is a supported-API boundary finding, not a claim
that every possible no-fork design has been mathematically ruled out.

The diagnostic on the current SDK records the following at the native callback
and listener return: IsExecutionTerminating=false, HasTerminated=false,
HasCaught=false, CanContinue=true, and a successful undefined callback return.
The raw request and the active termination state are different states. The
outer test subsequently catches termination, so the request was genuine.

The [pinned V8 API implementation](https://github.com/v8/v8/blob/b601a2347f005e8bfadd32f285df97ffba5cf1bd/src/api/api.cc#L9379)
queues the request in the stack guard. Its public termination query reads the
active state. The [pinned public header](https://github.com/v8/v8/blob/b601a2347f005e8bfadd32f285df97ffba5cf1bd/include/v8-isolate.h)
and the current Rust/C bindings expose terminate/query-active/cancel, with no
pending-request query. The TryCatch fields report the caught exception, not
that pending request. The exact SDK archive/binding hashes remain unchanged.

A Rust dispatch latch only helps after some supported check observes the
request. Requiring callers to use a new cooperative termination wrapper would
leave this original direct-V8 callback regression unresolved. Draining extra
guest microtasks changes ordering; wrapping callbacks or forcing extra guest
execution changes the stated stack/error contract. Guessing private V8 memory
offsets is not a supported solution. No such workaround is merged.

A future supported request-state hook, or another validated design preserving
the original callback/error contract, can unblock the issue. The failing test
must remain visible until then. Temporary diagnostic prints are removed from
the producer code before integration; raw trace and source receipts are kept
with this review. #681's separate input-state adoption fix can proceed.
