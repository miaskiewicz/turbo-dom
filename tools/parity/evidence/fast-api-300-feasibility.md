# #300 fast API feasibility, Chrome 158 migration

The pinned V8 15.8.62.31 `include/v8-fast-api-calls.h` exposes `FastApiCallbackOptions` with only `isolate` and `data`; it has no request-slow-path or fallback field. The unpublished rusty_v8 158 binding at `548adfd5/src/fast_api.rs` mirrors that layout. Its `FunctionTemplate::builder(...).build_fast(...)` API is already present in published rusty_v8 150.4.0, so a V8 version bump alone does not enable a new fast call.

The same V8 header requires fast callbacks to avoid JavaScript heap allocation and JavaScript execution. Its introductory comment still describes `MakeWithFallbackSupport` and `options.fallback`, but neither symbol/field exists in this pinned header or the Rust binding. That prose cannot be used as an ABI contract. Calling `ownership_callback`'s lifecycle from a fast function would violate the stated fast-call restrictions.

The producer-local profiler (`fast_api_entry_profile`, added in `797831aa`) was run on the rebuilt Chrome 158 V8 SDK after the graph switch. The exact 2,000-iteration fixture yielded 4,000 `Node.nodeType` accessor crossings and 2,000 each of `Node.parentNode`, `collection_records::set_callback`, `doc_query_selector_all`, `el_has_attribute`, `el_has_child_nodes`, `el_matches`, and `make_native_named_object`. These are native entry counts, not wall-clock speedups. The count ranking is the measurement used for the candidate audit below.

The issue's original candidates need reclassification against current browser-env code:

| Candidate | Current boundary |
| --- | --- |
| `nodeType` | V8 accessor callback; `build_fast` applies to function templates, not property accessors. |
| `parentNode`, child and sibling | Return V8 wrapper objects, outside primitive-only fast returns. |
| `childNodes` / `children` epoch | A shared `Float64Array` read in JS already avoids a native call per access. |
| `matches`, `hasAttribute` | Need Web IDL string conversion, receiver brand/stale-tree validation and observable exceptions. Fast callback options cannot request fallback after seeing invalid state. |
| `hasChildNodes` | Boolean return fits the C signature, but wrong/stale receivers must throw and its `ownership_callback` performs observable lifecycle work. No direct fast fallback exists. |
| `collection_records::set_callback` | Writes a V8 private property using object/value handles, so it is not a primitive-only operation; it also uses the shared callback lifecycle. |
| `doc_query_selector_all`, `make_native_named_object` | Return V8 collection/object wrappers, outside primitive-only fast returns. |
| Internal computed-style epoch readers | Zero-argument numeric returns fit fast C signatures, but their current slow functions are installed through `ownership_callback`. An optimized call would skip mutation batch delivery, media insertion/removal steps, custom element reactions, termination checkpoints and ownership reconciliation. A source-only fast overload was reverted by `d5c1f0c6` before acceptance. |

`mutation_observers::flush` can deliver pending native and JS consumers, and `html_media::flush` can invoke JS hooks. An epoch read can occur during a computed-style query after a DOM/CSSOM mutation; the source does not prove no pending work at that point. The fast API cannot safely call these V8 reentrant operations as a primitive-only shortcut. Returning the correct number from a fast callback would not preserve the task boundary or exception behavior.

A sentinel result plus JS wrapper could call the old slow function when native work is pending. That requires a complete, no-handle `can_fast` predicate. `mutation_observers::flush` runs `form_checked_state::owner_changes()` **before** its recording early return, so “no observer” is insufficient after a tree change. `dom_ownership::reconcile_all` sweeps after a GC epoch change and releases deferred pins even when the current DOM is not dirty. The predicate must also cover other-document recording, media steps, custom element reactions and termination test checkpoints. Checking all of these on every read may cost as much as the old callback; one centralized dirty bit would require coordinated hooks throughout the mutation, GC and lifecycle subsystems. The current code has no such complete predicate, so the sentinel design is not ready to implement.

A viable next candidate needs that proven preflight/fallback protocol, or a primitive operation whose existing callback has no lifecycle work. It must retain wrong-receiver and stale-wrapper errors. Instrument optimized fast invocation count separately from slow fallback count, then benchmark a representative DOM workload and run the original parity, negative, resource and complexity gates on the actual rebuilt V8 15.8 engine. No fast-path acceptance or speedup is claimed by this note.

Primary source references: [V8 15.8.62.31 fast API header](https://chromium.googlesource.com/v8/v8/+/b601a2347f005e8bfadd32f285df97ffba5cf1bd/include/v8-fast-api-calls.h), [rusty_v8 158 binding](https://github.com/denoland/rusty_v8/blob/548adfd5/src/fast_api.rs). Local implementation boundaries are `crates/turbo-dom-browser-env/src/browser_env.rs`, `mutation_observers.rs`, `html_media.rs`, `custom_elements.rs` and `dom_ownership.rs`.
