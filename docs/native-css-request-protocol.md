# Rust CSS request protocols

The CSS backend remains `js` or `rust`. Request and result protocols change transport, not the compiler, cascade or CSS implementation. Both protocols default to `wire-v1`, and JavaScript remains the default backend.

```js
const env = createEnvironment(html, {
  parser: 'native',
  cssBackend: 'rust',
  cssRequestProtocol: 'context-template-v1',
  cssResultProtocol: 'wire-v1',
});
```

The same options work under Vitest's `test.environmentOptions.turboDom` and Jest's `testEnvironmentOptions.turboDom`. `installGlobals` forwards them and reset preserves them. Unknown request protocols, selecting templates with JavaScript, or combining templates with `cssResultProtocol: 'native-state-v1'` throws before environment creation. That restriction applies to context templates. The separate native assembly protocol supports either result protocol; no option silently overrides another.

## Callback contract

Every computed-style read still captures current input and performs the existing descriptor, scalar, cycle and quota validation. The default request protocol preserves the existing full-wire callbacks. Explicit `context-template-v1` uses `resolveRequestTemplateV1(fullWire, matchingToken)` for the first successful request with a new context bundle. Later reads use `resolveTemplateV1(compactWire, matchingToken, templateToken)`, or the original `resolveMatchingV1` when the completely freshly encoded request exactly equals the first full request. Normal CSSOM serialization remains unchanged. The three methods are invoked normally; current overrides and their original errors remain observable.

A missing retained-matching capability or template method on a selected computed-style request raises an explicit error. Internal unassociated scene/provider requests retain their existing full-wire route. Older native or WASM artifacts remain usable with the default protocol; the explicit template protocol requires the corresponding native methods.

## Lifetime and limits

Templates contain only contexts from a successful complete request. A fresh miss moves validated contexts from the original native parse, after target checks, cascade, result quotas and complete serialization. A full-wire cache hit still parses once to obtain contexts. No early context validation or duplicate typed cache changes error precedence.

At most 16 contexts are retained. The template token and context payload share the existing minimum of 64 KiB result payload and remaining 256 KiB matching allowance with all successful wire results. Oversized contexts do not retain a template. The adapter separately bounds its encoded context/shortcut strings to 32768 UTF16 units. Changed context, limits, ordering, matching owner or token cannot reuse an unrelated request. Errors do not become successful cache entries.

Native wire results and native-style-state results occupy exclusive cache modes. A successful state publication releases wire entries and template tokens; a later use of an old template fails. A failed resolve preserves the previous mode. An installation or projection error after successful resolution may leave that successful resolution published, preserving the established operation order. Concurrent compact results are retained only if the same template token remains current. Disposal and matching replacement revoke all associated retention.

`retainedBytes` reports logical payload, not allocator overhead. Old JavaScript declaration snapshots remain independent of native cache lifetime.

## Measured scope

The independently tested v1.2 candidate reduced request transport from 177716 to 127504 bytes across the authentic 118-request corpus: 14 installations, 93 compact calls and 11 exact-full-wire reuses. Exact output bytes, errors and owner/lifetime controls matched. The packed 29-test suite was 0.705% faster in seven of seven ABBA blocks; packed CPU was effectively flat. Native replay CPU did not improve (+0.617% with dynamic compact assembly; +1.285% with predetermined compact wires). These are workload-specific results, not a claim of native CPU improvement or parity with JavaScript. The integrated release-build comparison against JavaScript is recorded below.

## Integrated comparison against JavaScript

The committed `9576936a` package was measured against its own legacy JS mode in
seven ABBA blocks per supported protocol, with all 29 tests passing every run.
Context-template requests measured +8.51% whole-suite wall time and +11.90% child
CPU; native-state results measured +8.59% wall time and +12.20% child CPU. Ordinary
wire Rust measured +6.15% wall time and +9.46% child CPU. Each protocol used a
separate comparison window; these figures do not establish a ranking between
protocols. The initial opt-in comparisons encountered an unrelated compiler and
were repeated. Shared desktop/VM activity remains a limitation. JavaScript stays
the default, and the 2% wall-time gap target remains unmet. See the
[complete receipt](benchmarks/css-protocols-vs-js-2026-11-28.json) for every block,
CPU/callback metrics, artifact identities and qualifications.

## Envelope allocation improvement

Template installation now serializes its response directly into a buffer with a
bounded initial capacity hint. The buffer may grow for escaping or larger inputs;
the hint is not a quota. Normal serde serialization and checked UTF-8 conversion
preserve exact output bytes, field order, nulls and publication/error ordering.
No new option is needed: this applies to `context-template-v1` installation.

Across the 14 actual installation envelopes, allocations fell from 141 to 14.
An isolated benchmark using the default System allocator measured 20.27% less
serialization CPU, winning all seven ABBA blocks. The full native replay measured
1.54% less CPU with five wins; packed wall time (+0.34%) and CPU (+0.18%) were
effectively flat. Allocation counts were gathered separately from timing to avoid
counting-allocator overhead. These independent results precede the coherent build
with projection reuse; they are not additive or a new JS-parity claim. See
[all results and identities](benchmarks/css-template-envelope-2026-11-28.json).

## Native request assembly

```js
const env = createEnvironment(html, {
  parser: 'native',
  cssBackend: 'rust',
  cssRequestProtocol: 'native-assembly-v1',
  cssResultProtocol: 'native-state-v1',
});
```

This opt-in moves inheritance-chain and target-context assembly into Rust for
the built-in document profile. JavaScript still captures and validates current
selector inputs. A matching installation carries a validated graph; subsequent
requests carry the target ID, current environment and limits. Rust checks graph
ownership, parent relationships, target membership and budgets before resolving.
Custom profiles and requests without a supported assembly context retain their
full-request path. Missing assembly methods or a declined installation use the
existing full-request operation; thrown callback errors remain observable.

The selected callbacks are `storeAssemblyMatchingV1` followed by
`resolveAssembledV1` for wire results or `resolveAssembledStyleStateV1` for native
results. They are called normally, including injected overrides. Both result
protocols are supported. Defaults remain `cssBackend: 'js'` and `wire-v1` for both
protocols. Older artifacts can take the full-request fallback.

Native-state results can reuse a complete computed prefix from one retained
assembly result, with exact context/limits and the same immutable matching graph.
Fresh validation, route checks, renderer defaults and quotas remain in place.
The private backing and proof receipts share the existing cache allowance;
retention cannot revive a disposed owner or a replaced matching installation.

Against the same assembly implementation without prefix reuse, seven ABBA blocks
measured 10.38% less native replay CPU. Packed Vitest measured 0.99% less wall time
and 0.82% less child CPU (six wins each), with all 29 tests passing every run.
A separate allocation audit measured 18.46% fewer allocation calls. These measure
prefix reuse, not assembly versus the default request path or parity with JS.
Shared desktop/VM activity remains a limitation. See the
[complete receipt](benchmarks/css-style-prefix-reuse-2026-11-29.json).

## Source ownership and capture

The optional CSS backend resolves independently from the minimal HTML parser
binding. Forced native or WASM selection never substitutes the other backend;
loader and initialization errors propagate. Native loading does not require
WebAssembly.

Connected-document checkpoints observe audited DOM, form, focus and CSSOM
writes. Detached construction preserves the connected token. Tracking is armed
per document. Pre-arm, publicly constructed, foreign and adopted plain sheet
stores remain uncertified: each computed-style read includes their exact
source/use/media fingerprint, rather than relying on a document stamp. Only
internal sheets created for an already-armed document receive observation
wrappers. Arming one document does not arm another.

Mechanical capture reads physical STYLE text and injected rules once. Selector
facts use exhaustive sparse domains and conservative subject indexes, including
duplicate IDs. Root/limit selection, specificity, layers, values and cascade stay
with the Rust model. Computed-style declarations own primitive UTF-16 snapshots,
preserve custom-property case and remain usable after reset or disposal; a
property getter does not call back into a native result model.

## Preference and user-agent profile

The private shared-adapter profile may provide `userAgentSource(backend)` as an
owned decoded UA bundle. Without it, the existing no-argument bridge and decoder
are used. Custom providers are not assumed immutable. The caller includes
preference identity in the environment key; backend/preference changes, mutable
custom UA, reset and provider errors retain the ordinary cache and error checks.
Historical control results are kept in the
[benchmark history](benchmarks/README-HISTORY.md#css-adapter-and-packaging-checkpoints--v087).
