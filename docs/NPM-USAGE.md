# npm usage and backend options

The root [quick start](../README.md) covers Vitest, Jest and `createEnvironment`.
Version-specific additions and publication scope are listed in
the [changelog](../CHANGELOG.md) and the current [release notes](RELEASE-v0.8.11.md).

## Parser and environment

The default parser is a native html5ever addon, with WASM fallback. Force a mode
with `createEnvironment(html,{parser:'native'})`, `setParserMode('wasm')` from
`@miaskiewicz/turbo-dom/runtime`, or `TURBO_DOM_PARSER=wasm`. Explicit native mode
must actually load a compatible native parser.

```js
const { parse, parseBuffer, parseFragment } = require('@miaskiewicz/turbo-dom');
parse('<p>Hello</p>');
parseBuffer('<p>Hello</p>');
parseFragment('<rect/>', 'svg path');
```

For a host without Node builtins, instantiate the web binding from
`@miaskiewicz/turbo-dom/parser-wasm`, supply its parser methods to `setParser` or
`globalThis.__TURBO_DOM_PARSER__`, then use `installGlobals` from
`@miaskiewicz/turbo-dom/install`. This is a separate setup from native V8 embedders.

`domBackend:'js'` is the available npm DOM. `domBackend:'rust'` currently throws
a setup error; it does not select Rust CSS or the native parser.

## DOM policy

The default is `domConformance: 'chrome'` with `chromeVersion: 'latest'`, meaning
this build's latest recorded supported profile, currently Chrome 158. Pin it
with `{ domConformance: 'chrome', chromeVersion: 158 }`; use
`{ domConformance: 'spec' }` for current-standard rules on registered differences.
Unsupported versions fail before parsing. These options also pass through the
Vitest/Jest adapters. [The mode guide](DOM-CONFORMANCE-MODES.md) covers private
ownership, metadata, constructor differences and scope. Neither profile means
complete DOM conformance or a full browser Window realm.

## Canvas, media and input limits

The npm runtime provides bounded CPU canvas pixels, linked offscreen
placeholders and canvas capture tracks. It supports integer solid fills and
same-size canvas/video copies; external images, worker compositing and arbitrary
structured-transfer graphs are unsupported. Frame hosts must publish source
activity changes so capture stops with frame teardown. These paths do not provide
general CSS canvas layout or a full media player. See the [canvas contract](dom-conformance/canvas-capture.md).

Constructed Touch/TouchEvent values remain guest events. Trusted device ticks use
a runtime-private host path; page `dispatchEvent` never creates trusted input.
Native embedders use the separate [Rust host API](../crates/turbo-dom-browser-env/README.md#trusted-touch-input).
Chrome/spec simultaneous-contact batching follows the [recorded policy](dom-conformance/touch-contact-batch.md).

## Optional native hosts

`collectionBackend: 'auto'` is the default. It selects genuine native
HTMLCollection platform objects only when the built-in native parser is selected
and the exact admitted payload is available: Node 26.11.0, ABI147,
V8 14.6.202.34-node.37, macOS arm64, pointer compression and sandbox disabled.
WASM, injected parsers, unsupported runtimes and missing/disabled payloads keep
the JS collection path. `collectionBackend: 'js'` forces that path; `'native'`
requires the supported payload and fails explicitly when unavailable.
`getCollectionHostSupport()` reports capability. This does not switch the DOM
to Rust, configure newly created inert documents, or change NodeList/NamedNodeMap.
The fallback retains its documented platform-object gaps. See the
[collection host scope](../native-collections/README.md); no cross-platform
native collection distribution is certified by the local prototype.

The v0.8.12 DOMTokenList indexed-reflection guarantee has this same qualified
native-backend scope. Its real engine handlers supply Chrome's quiet Reflect
mutation behavior and the separate strict DOM readonly behavior; live values,
brands and realm identity are checked. Plain JS fallback keeps safe live
indices but cannot reproduce every Chrome exotic-object definition without
violating JavaScript Proxy invariants. It retains that explicit gap rather than
patching host Reflect/Object operations. Native capability must be probed;
selecting a parser or Chrome policy alone does not qualify a missing host.
See the [token-list proof and limits](evidence/dom-conformance-v0.8.12/issue671-owned-battery/README.md).

With `observable` omitted, ordinary Windows activate the separate genuine
Promise-reaction host only with an actual built-in native parser and a supported
payload. `observable:false` disables it. `{ observable:true }` requires it and
fails explicitly if unavailable or used with an unsupported owned-global context.
`getObservableSupport()` probes the payload explicitly. There is no JS
Promise/species workaround. Enabled Windows get scoped EventTarget, Node and signal
interfaces with `.when`; shared raw prototypes stay unchanged. Default WASM,
injected parsers and unsupported hosts keep the fallback without discovering it.

The local Node26/macOS production replay passes all14 original Observable variants
in each profile. This is a bounded host result, not Node18/22 or foreign-platform
support. See the [default proof](evidence/dom-conformance-v0.8.11/npm-observable-default-host/README.md)
and [host contract](../native-promise/README.md) for realm and distribution limits.
Default DOM and WASM use do not require these optional payloads. The later
[combined 401-variant measurement](evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md)
uses these qualified native defaults on Node 26.11.0/macOS arm64. Its raw status
matches do not extend support to other hosts or certify provisional adapters.

## Rust CSS protocols

`cssBackend:'js'` remains default. Explicit `cssBackend:'rust'` uses the shared
computed-style engine through the native/WASM CSS capability. Missing or
incompatible selected capabilities fail explicitly. The same options work in
runtime construction, Vitest's `environmentOptions.turboDom` and Jest's
`testEnvironmentOptions.turboDom`.

| Request protocol | Result protocol | Scope |
|---|---|---|
| `wire-v1` (default) | `wire-v1` (default) | Established resolve then serialize callbacks |
| `wire-v1` | `native-state-v1` | Native-owned styles and CSSOM projection |
| `context-template-v1` | `wire-v1` | Bounded retained request contexts |
| `native-assembly-v1` | either | Native target-context assembly and prefix reuse |

Context templates plus native-state results are rejected. Protocol selection does
not change CSS property support. Existing declaration snapshots stay independent
of native cache eviction, disposal and reset. No per-property NAPI calls are added.
Read the [result contract](native-css-result-protocol.md) and
[request/assembly contract](native-css-request-protocol.md) for callback ordering,
quotas, ownership, capability failures and supported fallback paths.

Repeated captures validate current DOM, style, state, shadow and owner facts;
these are bounded exact caches, not TTL or document-version-only shortcuts.
Combined native parser/CSS loading can surface a selected addon error during
parsing. Injected/already-selected parsers keep their existing selection.

## Limits

Default JS CSS supports a partial cascade and retains documented gaps in at-rule,
state/pseudo and value resolution. Rust CSS expands computed-style behavior under
its explicit policies, but does not make npm geometry a full layout engine or
establish universal browser parity. Default npm boxes are synthetic and positions
are limited. Use native `turbo-dom-layout`/raster APIs when actual layout or pixels
are required.

Shadow DOM, slots, event retargeting and host inheritance have dedicated tests;
that does not imply every CSS/geometry feature is supported. `checkVisibility`
refuses unavailable authoritative skipped-content state. Current coverage and
parser controls are scoped; retained historical Chrome recordings are not
silently relabeled to a new engine.

Use [current benchmarks](PERFORMANCE.md), not historical microbench ratios, to
assess Rust CSS migration. JavaScript has not been removed or disabled.
