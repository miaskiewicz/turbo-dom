# Public V8 Promise reaction proof

This is an isolated experiment, not a release change. Nothing in the package imports this directory. The package manifest, `engines.node >=18`, N-API parser/CSS payloads, and Rust/V8 dependencies are unchanged. No V8 fork, inspector session, polling loop, global promise hook, or guest Promise mutation implements this seam.

## Result

The installed Node 26.11.0 / V8 14.6.202.34 / ABI 147 supports the public C++ `v8::Promise::Then` operation without species lookup. The standalone, context-aware C++ addon proves this behavior using a private host-owned Promise before exposing its `attach` function. It never writes to the Promise supplied by an application. Node 22.23.3 / V8 12.4.254.21 / ABI 127 compiles and loads the same source, but fails the semantic check and exposes no attach function.

The upstream [V8 change](https://chromium.googlesource.com/v8/v8/+/51bc749e192c1c510a288cd48903426d24afda9f) changed this public API in October 2025. The [current API contract](https://v8.github.io/api/head/classv8_1_1Promise.html) specifies species-free native reactions. The [Node 18 source](https://github.com/nodejs/node/blob/v18.20.8/deps/v8/src/api/api.cc#L7103) instead calls the ordinary promise-then builtin. Node 18 was inspected, not executed here. Node 20, 24, 25 and other installations were not executed; the proof uses a behavior check rather than guessing from a Node version number.

The existing parser uses N-API 6 for stable cross-version binaries. The documented [Node-API Promise surface](https://nodejs.org/api/n-api.html#promises) creates promises, settles their own deferreds and checks brands; it has no operation to register a reaction on an arbitrary existing Promise. Direct [V8 APIs lack Node-API's ABI guarantee](https://nodejs.org/api/n-api.html#implications-of-abi-stability). This proof therefore uses a separate traditional addon, not unsafe casts from `napi_value` and not a change to the portable parser binary.

## What ran

`evidence.json` retains the source/binary identity claims, native and WASM-parser Observable control results, diagnostics, and raw benchmark samples. The original Chrome artifact and exact original control source are retained as `observable-original-control.json` and `observable-original-source.txt`; the replay checks their source hash before extracting and running only the probe function. It does not execute the old collector or overwrite old evidence.

The exact retained Observable control matches the Chrome result completely with the explicit experimental wiring, on both native and WASM parsers. The poisoned input Promise returns `[1]`, with zero constructor reads. The other retained outcomes, including the async iterator return rejection and GC controls, also match. The existing Observable tests and the held edge tests passed: 35 tests, zero failures.

The native host suite passed 14 tests on Node 26 with required capability enabled. It covers frozen/poisoned Promises, pending fulfillment/rejection, async order, cross-VM Promise and callback realms, callback throws/rejected returns, AsyncLocalStorage registration contexts, source rejection handling, worker isolates, non-Node import, missing payload, target metadata, inherited export setters, and frozen/proxied export failures. Node 22 passed four availability/import/metadata checks and skipped ten native reaction tests with an explicit unavailable reason. Those skips establish no reaction conformance for Node 22.

| Target or path | Actual evidence |
| --- | --- |
| macOS arm64, Node 26 ABI 147 | Native compilation and all reaction tests passed |
| macOS arm64, Node 22 ABI 127 | Native compilation passed; API correctly declared unavailable |
| Node 26 native and WASM parsers | Full retained Observable probe equals frozen Chrome result |
| Node 22 native and WASM parsers | DOM smoke passed; experimental Observable wiring exposes no Observable |
| Host with no Node builtins | Module import passed and capability is explicitly unavailable |
| Linux x64 GNU/musl, Linux arm64 GNU, Windows x64 MSVC, macOS x64 | Target selection tested as metadata only; no binary build or execution here |
| Node 18, browser-only WASM and other engines | No faithful reaction backend demonstrated; no conformance claim |

A local packed-package smoke also passed with native and WASM parsers on Node 22 and 26 after restoring the copied experimental source wiring. The package contained zero experiment files or proof binaries; its only native files were the existing parser and CSS N-API payloads. This checks that the committed proof does not introduce a package dependency. It does not certify a future published integration.

## Build and repeat locally

Use an installed Node executable and matching development headers, plus an installed node-gyp. This does not fetch a V8 SDK or Node headers. For this host:

```sh
node experiments/promise-host-seam/build.mjs /opt/homebrew/opt/node /opt/homebrew/lib/node_modules/npm/node_modules/node-gyp/bin/node-gyp.js
TURBO_DOM_PROMISE_HOST_REQUIRED=1 node --test experiments/promise-host-seam/host.test.mjs
/opt/homebrew/opt/node@22/bin/node experiments/promise-host-seam/build.mjs /opt/homebrew/opt/node@22 /opt/homebrew/lib/node_modules/npm/node_modules/node-gyp/bin/node-gyp.js
/opt/homebrew/opt/node@22/bin/node --test experiments/promise-host-seam/host.test.mjs
```

Payload filenames separate Node ABI, OS, CPU and, on Linux, libc. Missing payloads and engines that fail the semantic check return an unavailable capability. There is no `.then` fallback. Set `TURBO_DOM_PROMISE_HOST_REQUIRED=1` when checking a runtime that must supply the seam; otherwise a successful capability-only test run must not be read as a conformance pass. The build rejects headers whose Node ABI differs from the executable performing the build. Cross-platform builds and package publication are not wired into release tooling.

The source integration was tested against an exact held-work snapshot, not against the candidate source hash from the older Chrome artifact. To repeat that integration, use an isolated checkout of base `fb220a6bfd45c3db717e9a5ceefff4d7f19f7981`, apply `held-observable-input.patch`, then `observable-integration.patch`, and build the native proof. The first patch retains the held author's local changes solely as reproducible experiment input. Neither patch is applied in this committed proof tree.

```sh
git apply experiments/promise-host-seam/held-observable-input.patch
git apply experiments/promise-host-seam/observable-integration.patch
node --expose-gc experiments/promise-host-seam/replay-observable.mjs experiments/promise-host-seam/observable-original-source.txt experiments/promise-host-seam/observable-original-control.json /private/tmp/new-observable-native-proof.json native
```

Use a new output filename and repeat with `wasm` for the other parser. The integration patch deliberately requires the capability before exposing Observable. Its import from the experiment directory is test wiring, not a publishable package layout. A release integration needs a packaged internal loader and reviewed native artifacts, followed by package-level tests.

## Reaction and diagnostic limits

The public API creates a fresh intrinsic result Promise. The result rejects if its handler throws or returns a rejected promise. Discarding such a result emits a Node unhandled rejection. It is not a general no-result-capability reaction API for arbitrary guest callbacks. In the tested Observable integration the registered callbacks are private host functions that catch/report their errors and return undefined; the retained Chrome control matches. That condition must remain true in an integration.

AsyncLocalStorage retained the expected separate registration contexts. Node's promiseHooks observed one derived Promise for both the C++ API and ordinary JS `then`, but the installed C++ implementation did not link its result to the source as the hook's parent; ordinary JS `then` did. This instrumentation difference is retained in diagnostics, not hidden. If identical Node diagnostic parentage is required, the demonstrated API is insufficient on this installation; an upstream-supported runtime correction would be needed. No hook is installed by the normal proof loader or addon.

No portable JS-only replacement was found. Capturing `Promise.prototype.then` prevents method replacement but still performs the specified constructor/species lookup. `await` and `Promise.resolve` perform PromiseResolve constructor checks; wrapping an existing Promise introduces thenable assimilation and observable property reads. Node promise lifecycle hooks do not supply a supported settlement-value reaction API and would add process-wide instrumentation and ordering concerns. These are not offered as faithful fallbacks.

## Cost and production choices

On this macOS arm64 machine, seven alternating trials of 20,000 ordinary-Promise registrations measured median C++ registration near 0.046–0.048 microseconds, versus 0.017–0.019 microseconds for captured JS `then`: roughly 2.5–2.7 times the tiny registration cost, or an extra 28–29 nanoseconds per registration. Including drain was about 0.056–0.059 versus 0.027–0.030 microseconds. These are local microbenchmarks, not end-to-end Observable performance promises, and JS `then` is not semantically valid on the poisoned inputs.

A production option is an optional per-ABI, per-target host addon on runtimes that pass the semantic probe, while retaining Node 18+ DOM/WASM loading. Unsupported hosts must expose an unavailable Observable capability or retain an explicit conformance limitation; they cannot silently substitute the species-sensitive path and claim parity. A second option is to require a reviewed newer Node runtime for full npm Observable support. Universal full parity on all currently supported Node/browser-WASM targets has not been demonstrated without an upstream host capability. Shipping remains blocked on that policy choice, actual platform builds/tests, and review of the diagnostic and callback-result conditions above.
