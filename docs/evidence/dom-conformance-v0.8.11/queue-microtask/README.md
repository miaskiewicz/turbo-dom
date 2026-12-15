# queueMicrotask Chrome controls

Chrome for Testing 158.0.8127.88 on macOS ARM64 was used. The result files pin the binary and script SHA-256 values. The scripts use the local Playwright path in the source; change it to rerun elsewhere.

The controls cover ordering with promises and MutationObserver, error delivery, receiver and callback checks, function descriptors, same-origin frame calls, retained frame methods, callable proxies, and revoked proxies. The Rust focused tests check these behaviors, snapshot restore, missing child context identity, and direct V8 termination. They do not prove all browser task scheduling or frame lifecycle behavior. The virtual-clock WPT adapter remains provisional.

Run the Rust tests with `cargo test -p turbo-dom-browser-env --features host-internals --lib queue_microtask_`. The older frozen 9a5 probe predates this host function; its saved results remain unchanged.
