# Optional Observable host

The DOM package still supports Node 18+ and its existing native/WASM parser paths. Observable needs an additional native Promise reaction operation. A WASM module alone has no operation to register genuine JavaScript Promise reactions; calling back to JavaScript `then` retains the same species behavior. No WASM-only alternative has been found. There is no JavaScript `then` fallback: that would read an application's Promise constructor/species and can change a valid input into rejection.

```js
import { createEnvironment, getObservableSupport } from '@miaskiewicz/turbo-dom/runtime';
const support = getObservableSupport();
if (support.available) {
  const env = createEnvironment('<body>', { observable: true });
  console.log(await env.window.Observable.from([1, 2]).toArray());
}
```

With the option omitted, ordinary Windows enable the host only when the actual built-in parser is native and a genuine supported Promise payload is available. `observable: false` disables the feature and does not discover this addon. Fresh WASM and injected-parser defaults never discover or load it. Owned global Windows keep their existing raw Node graph; requesting `observable: true` for that context throws `NotSupportedError`.

`getObservableSupport()` explicitly probes the payload on first call. `observable: true` requests it even with a WASM parser, and throws `NotSupportedError` when the host or context is unavailable. It never substitutes JavaScript Promise reactions. Non-boolean option values throw `TypeError`.

Enabled Windows expose `Observable`, `Subscriber`, `window.when` and genuine scoped EventTarget, Node and signal interfaces. Their scoped prototypes carry `.when`; shared raw prototypes are unchanged. MessageChannel creates genuine runtime ports with the scoped MessagePort prototype. Creation-origin records stay private and survive adoption. Module Node/Element/Attr constructors retain ordinary prototype membership and additionally recognize genuine scoped nodes for import compatibility; this module compatibility predicate is not a private-brand check or full Window realm isolation.

The local targeted default run covers all14 original Observable variants,86 WPT assertions per profile, on macOS arm64 Node26 with its matching payload. It does not certify all browser APIs or foreign distributions. Known runtime MessagePort gaps remain: message data is passed by reference, and its property callback runs before event dispatch with a null target and an untrusted event. The channel provider proof checks this bounded runtime behavior and exact pinned constructor bindings; it is not browser MessagePort certification.

When the optional host is unavailable, default `Observable`, `Subscriber`, and `when` are absent. DOM creation, package `require`, and parser selection still work. `getObservableSupport()` returns a frozen status with an unavailable reason and, when known, Node ABI and target. This is host capability information, not a claim of full browser Window/realm equivalence.

The loader uses a separate context-aware C++ addon named `promise-host.node-v<ABI>.<target>.node`. It does not change the parser/CSS N-API payloads or introduce a V8 fork. ABI, API version and actual species-free behavior are checked before exposing reactions. Shipped ABI147 payloads use pointer compression0 and sandbox0; other or unknown values for those two flags are refused before loading the addon. This is not certification of arbitrary custom Node builds. The builder uses the running Node process configuration rather than potentially different header-package build settings, and receipts bind this tuple. Missing, mismatched and unsupported payloads report unavailable instead of breaking module import. There is no postinstall compiler, header download, or mandatory native dependency.

The retained reviewed proof is commit `8332725f5`. Its exact source and payload hashes are recorded there. Actual execution here covers macOS arm64 Node 26 ABI 147 (available), Node 22 ABI 127 (reviewed proof compiled but semantically unavailable; that payload is not distributed), and Node 18 ABI 108 (missing optional payload, DOM/WASM smoke only). Other platforms have target selection tests, not native execution or distribution certification. Native prebuild distribution and unsupported platform execution remain release-review requirements.

To build locally, use an installed Node executable, matching development headers, and a node-gyp version supporting that executable:

```sh
npm run build:promise-host -- NODE_PREFIX NODE_GYP_JS --require-capability
```

The command downloads nothing, rejects a header ABI mismatch, and writes a source/binary identity receipt. Only a payload passing the semantic check is copied into the package payload directory. Without `--require-capability`, compilation can succeed on an older engine while the receipt reports `available: false`. Full Observable tests should set `TURBO_DOM_PROMISE_HOST_REQUIRED=1`; an unsupported-host test run only verifies the unavailable/DOM paths and must not be counted as reaction conformance.

Public V8 `Promise::Then` creates a derived intrinsic Promise. The runtime registers only private wrappers that catch/report failures and return undefined; it never feeds a guest callback return into that result. The reviewed Node 26 implementation has a promiseHooks parent-link difference from ordinary JS `then`; AsyncLocalStorage registration contexts passed the proof. No global Promise hook, inspector session, polling, or input mutation supplies this feature.

Scoped constructors use their own actual prototypes and private origin records. They preserve constructor identity, subclasses and ordinary scoped `instanceof` behavior; private DOM, event and CSS operations still reject forged objects and proxies. Separate browser Window intrinsics are not provided by the host capability. Error-event filename/line metadata remains limited to empty/zero.


The prepared release path keeps Promise payloads in a separate `promise-host-node147-*` artifact family. The parser/CSS N-API jobs, artifact names and strict bundler are unchanged. `inventory.json` pins Node 26.11.0, ABI147, V8 14.6.202.34-node.37 and four planned targets: Linux x64 GNU, Linux arm64 GNU, macOS arm64 and Windows x64. Linux musl and macOS x64 remain unavailable. This source preparation is not proof that the foreign builds have run.

Each future CI runner must build the addon, pass required native semantic probes on its actual architecture, and validate its receipt, source closure, binary hash and machine before upload. CI installs a pinned build tool and fetches matching headers in a separate explicit step; consumer installation and the local builder still download nothing. The publish and resume paths download the optional family separately, require the complete four-target inventory, refuse duplicate/extra/missing/wrong-ABI files, and never replace existing payloads. Resume steps are conditional on the immutable source tag containing the inventory, so older tags retain their original publication path.

`python3 scripts/promise-host-artifacts.py check --target darwin-arm64` checks one runner payload and explicitly reports partial scope. Only `check` without a target and `bundle` accept the complete release inventory. Structural header/receipt fixture tests do not execute foreign addons and are not platform certification. Actual Linux/Windows builds, native probes, libc checks, and complete four-platform artifact assembly remain required before release approval.

Default `installGlobals` reporter calls use exact registered receiver aliases, including genuine Node VM sandbox/global identities. Teardown removes those aliases and restores prior nested installation state. Copied methods on unregistered objects or proxies still reject; no guest `window` getter supplies admission. `installGlobals` does not forward the optional Observable flag. Its backing runtime Window remains distinct from the installed target, so this is not complete browser Window/realm equivalence.
