# turbo-dom-v8 158.0.0 source candidate

This fork starts from unpublished [rusty_v8 158.0.0 source](https://github.com/denoland/rusty_v8/commit/548adfd54db42c670e0f3fd42211c3af109c0a73) and targets the V8 revision in official desktop Chrome Stable 158.0.8127.88: `b601a2347f005e8bfadd32f285df97ffba5cf1bd` (V8 15.8.62.31).

The fork adds browser embedding callbacks, the interceptor `ShouldThrowOnError` fix, weak teardown protection, WindowProxy access checks, and per-isolate timezone override. The timezone override requires a native V8 patch and a C++ binding shim. An upstream prebuilt archive, including an archive labeled 158.0.0, is not interchangeable with the native archive built from the pinned patched source. Supply the rebuilt archive and binding via `RUSTY_V8_ARCHIVE` and `RUSTY_V8_SRC_BINDING_PATH`, and their SHA256 digests via `RUSTY_V8_ARCHIVE_SHA256` and `RUSTY_V8_SRC_BINDING_SHA256`. The build rejects a missing or mismatched digest.

The source and patch provenance, generation instructions, native build details, and validation gates live in [the turbo-dom repository](https://github.com/miaskiewicz/turbo-dom/blob/release/0.8.8/crates/turbo-dom-v8/CHROME-158-BUILD.md). The crate's `links = "rusty_v8"` key prevents a second copy of this fork in the Cargo dependency graph; consumers must also keep stock `v8` out of the graph.

License: MIT, inherited from rusty_v8.
