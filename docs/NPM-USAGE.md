# npm usage and backend options

The root [quick start](../README.md) covers Vitest, Jest and `createEnvironment`.
Version-specific additions and publication scope are listed in
[the v0.8.8 feature guide](FEATURES-v0.8.8.md) and [release notes](RELEASE-v0.8.8.md).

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
