# #300 fast API feasibility, Chrome 158 migration

The pinned V8 15.8.62.31 `include/v8-fast-api-calls.h` exposes `FastApiCallbackOptions` with only `isolate` and `data`; it has no request-slow-path or fallback field. The unpublished rusty_v8 158 binding at `548adfd5/src/fast_api.rs` mirrors that layout. Its `FunctionTemplate::builder(...).build_fast(...)` API is already present in published rusty_v8 150.4.0, so a V8 version bump alone does not enable a new fast call.

The issue's original candidates need reclassification against current browser-env code:

| Candidate | Current boundary |
| --- | --- |
| `nodeType` | V8 accessor callback; `build_fast` applies to function templates, not property accessors. |
| `parentNode`, child and sibling | Return V8 wrapper objects, outside primitive-only fast returns. |
| `childNodes` / `children` epoch | A shared `Float64Array` read in JS already avoids a native call per access. |
| `matches`, `hasAttribute` | Need Web IDL string conversion, receiver brand/stale-tree validation and observable exceptions. Fast callback options cannot request fallback after seeing invalid state. |
| Internal computed-style epoch readers | Zero-argument numeric returns fit fast C signatures, but their current slow functions are installed through `ownership_callback`. An optimized call would skip mutation batch delivery, media insertion/removal steps, custom element reactions, termination checkpoints and ownership reconciliation. A source-only fast overload was reverted by `d5c1f0c6` before acceptance. |

`mutation_observers::flush` can deliver pending native and JS consumers, and `html_media::flush` can invoke JS hooks. An epoch read can occur during a computed-style query after a DOM/CSSOM mutation; the source does not prove no pending work at that point. The fast API cannot safely call these V8 reentrant operations as a primitive-only shortcut. Returning the correct number from a fast callback would not preserve the task boundary or exception behavior.

A viable next candidate needs an explicit preflight/fallback protocol with a no-handle pending-work predicate and a separate slow function, or a primitive operation whose existing callback has no lifecycle work. The protocol must cover pending mutation events, media steps, custom element reactions, termination and ownership dirty state across realms. It must retain wrong-receiver and stale-wrapper errors. Instrument optimized fast invocation count separately from slow fallback count, then benchmark a real representative DOM workload and run the original parity, negative, resource and complexity gates on the actual rebuilt V8 15.8 engine. No fast-path acceptance or speedup is claimed by this note.

Primary source references: [V8 15.8.62.31 fast API header](https://chromium.googlesource.com/v8/v8/+/b601a2347f005e8bfadd32f285df97ffba5cf1bd/include/v8-fast-api-calls.h), [rusty_v8 158 binding](https://github.com/denoland/rusty_v8/blob/548adfd5/src/fast_api.rs). Local implementation boundaries are `crates/turbo-dom-browser-env/src/browser_env.rs`, `mutation_observers.rs`, `html_media.rs`, `custom_elements.rs` and `dom_ownership.rs`.
