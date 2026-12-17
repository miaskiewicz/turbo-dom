# Migrating to v0.8.11

Version 0.8.11 is unreleased. The [guarded five-run DOM measurement](evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md)
is retained at `1b6451543` on Node 26.11.0/macOS arm64. Full host/mutation
validation, platform/optional-host matrices and consumer checks remain open.
Before publication, use one reviewed commit for the required DOM-family crates;
see [dependency setup](CONSOLIDATION.md#how-consumers-depend-on-the-crates).
The later [451-source interim packet](evidence/dom-conformance-v0.8.11/post-guard-08859b401/README.md)
is tied to `08859b401`. Neither retained packet validates subsequent changes or
completes final-candidate checks. This guide supplements the [0.8.10 migration history](MIGRATION-v0.8.10.md).

## Native isolate lifetime

For hosts that reuse or alternate isolates, hold `activate_isolate(isolate)`'s
`NativeDomScope` guard around each synchronous operation or Future poll. Include
evaluation, callbacks and teardown. Drop it before leaving the isolate or yielding.
Native Tree borrows within the guarded operation are allowed and must end before
guard drop. Do not activate, switch or reset isolates while a Tree borrow is active.
When clearing an isolate's
native trees, call `reset_isolate(isolate)` while that isolate is still live.
Do not defer an unscoped `reset()` until after disposal: it can select a peer's
state. Frame removal/navigation also requires context retirement and routing cleanup.

## Native worker installation

`browser_env::install_worker_global_scope(scope, context)` now returns
`Result<(), WorkerGlobalScopeInstallError>`. Match its `WindowAlreadyInstalled`
variant for an existing Window realm and `PlatformGlobals(error)` for a failed
canonical URL/query/text-codec install. `BootstrapFailed` and `ExecutionTerminated`
report worker bootstrap failures; discard that failed worker context. Existing
callers that explicitly name
`Result<(), WindowAlreadyInstalled>` or match `Err(WindowAlreadyInstalled)` must
update the error type or match; `mark_worker_context` retains its original
`Result<(), WindowAlreadyInstalled>` signature.

The new `install_platform_globals(scope)` helper returns
`Result<(), PlatformGlobalsInstallError>` for bare host-managed realms without
Window or Document. Call it before guest code. Configurable URL, URLSearchParams
and TextEncoder slots are replaced by the canonical implementations;
non-configurable slots produce `ConflictingGlobal(name)` before changing public
globals. Existing host TextDecoder descriptor/accessor providers remain intact
without invoking their getters. Constructor creation is staged, ordinary caught commit exceptions restore
prior public descriptors, and only a checked successful install sets the
idempotence marker. Repair a transient host conflict and retry after an ordinary
error. V8 execution termination cannot run JavaScript rollback reliably; discard
a realm terminated during installation instead of reusing it as a Window.
Worker platform failures return before worker bootstrap and undo a newly added
worker marker.

## DOM policy

The npm default is `domConformance: 'chrome'`, `chromeVersion: 'latest'`, which
selects the latest supported recorded profile in this build, currently major
158 pinned to 158.0.8127.88. It neither probes a browser nor consults the network.
Use `{ domConformance: 'chrome', chromeVersion: 158 }` to pin that profile, or
`{ domConformance: 'spec' }` for current-standard behavior on registered differences.
The existing `chrome-158` shorthand remains available. Unsupported versions fail
before parsing; `chromeVersion` is rejected alongside spec or a pinned shorthand.

Rust `Tree` and browser-env expose `DomConformance`; browser-env also exposes
`ChromeProfile`. Set the native context policy before installing its DOM.
The public enum retains `Chrome158` and `Spec`; new profile helpers do not add a
new enum variant. The [mode guide](DOM-CONFORMANCE-MODES.md) covers document/frame
inheritance, owner policy, startup snapshots and precise proven differences.
This policy does not replace the independent Chrome 158 surface/key-order overlay.

Current-standard PI parsing keeps literal XML whitespace and only the specified
escapes; pending WPT draft requirements are not silently adopted. Qualified
attribute lookup, prefix slots, XML clone bases, selector flags, constructors and
listener errors have explicit recorded policies. Do not infer full Chrome or
DOM conformance from selecting a mode. WPT expectations remain unchanged;
exact reviewed conflicts use the separate expected-failure/XPASS report.

## npm interfaces and collections

Genuine token-list, legacy and table interfaces replace earlier generic paths
for the bounded supported tags. Private tree/attribute identity drives clone,
mutation and namespace operations. New constructor checks reject invalid base
or mismatched customized built-in construction. Prototype chains and callable
methods are not all separate browser Window realms; retain the documented limits.

`collectionBackend: 'auto'` now selects the optional native HTMLCollection host
only with the built-in native parser and exact admitted payload/runtime. The
current prototype admits Node 26.11.0 / ABI147 / V8 14.6.202.34-node.37 on macOS
arm64 with pointer compression and sandbox disabled. `js` keeps the fallback;
`native` requires support and fails otherwise. WASM, injected parsers and absent
or unsupported payloads retain JS by default. NodeList, NamedNodeMap and newly
created unconfigured inert documents are unchanged by this backend. See
[capability details](../native-collections/README.md); native platform-object
semantics and distribution are not claimed for every host.

With `observable` omitted, ordinary Windows enable the separate genuine
Promise-reaction host only with an actual built-in native parser and a supported
payload. `observable:false` disables it. `observable:true` requires support and
fails explicitly when unavailable or used with an unsupported owned-global host.
Enabled Windows get scoped EventTarget, Node and signal interfaces; shared raw
prototypes stay unchanged. Default WASM, injected parsers and unsupported hosts
keep working without it. This is not a full browser realm or foreign-platform
claim. See [its capability and realm contract](../native-promise/README.md).
Neither optional host changes parser/CSS N-API artifacts or authorizes a new V8 fork.

## Rust source compatibility and rendering

For canvas capture and `transferControlToOffscreen`, integrate the native paint
step, origin-clean provider and checked direct-transfer serializer; do not replace
canonical constructors with host shims. Close returned VideoFrames after copying.
Worker transfer and arbitrary transfer graphs remain unsupported. npm iframe hosts
must register source-document activity changes. See the [canvas contract](dom-conformance/canvas-capture.md).

For native image/video canvas readback, wire the source document's lazy pixel
resolver and captured-media host. Metadata reads do not force decode. Exact
readback covers only the documented same-size, zero-offset source-over subset;
unsupported composition must not reuse stale pixels. See [the draw contract](dom-conformance/canvas-capture.md#native-drawimage-readback).

For trusted input, call `browser_env::host_touch` only after isolate activation
and frame-context entry, with host-hit-tested light-DOM targets. Retire removed
or navigated contexts and stop routing contacts to them. Guest `dispatchEvent`
does not grant trust. See [native touch input](../crates/turbo-dom-browser-env/README.md#trusted-touch-input).

The fallback Screen represents a zero-area virtual display. Hosts may retain
or provide their own screen metrics. Orientation lock does not control hardware;
code that requires a real display must use a host provider.

npm select state now retains explicit empty selection; attached Attr comparison
uses private owner order. Range inputs use exact decimal grid rounding within
the admitted path. Remaining range precision/serialization is tracked separately
in #689; do not infer general numeric parity from that fix.


`SnapshotError` adds `VariableComputation`. Exhaustive downstream matches must
handle it; static layout APIs report bounded variable failures through diagnostics.
Logical sizing and transformed fixed-owner/frame APIs require the stated host
proof and snapshot invalidation. Additional bounded flex/grid profiles do not remove
`UnsupportedFixedContainingBlock`. New layer/text/clip records and raster sampled
alpha/overwrite receipts retain each API's input, work and freshness limits.
Canvas consumers can use admitted OffscreenCanvas/VideoFrame and data-URL PNG
sources; transfer/close or source changes can invalidate pixels. Unsupported
formats, conversions and providers must retain their documented failure paths.
Native PNG insertion/adoption discovery requires the captured host task driver;
inert/template owners activate only on an active owner. Incremental streams and
pre-insertion clone timing remain outside that contract. Shared-opacity-buffer
receipts label unattenuated diagnostic replay separately from original page alpha;
callers must not use that diagnostic value as final pixel ownership. Broader layout, SVG, visibility and raster work
remains deferred as recorded in the [release notes](RELEASE-v0.8.11.md).

DOM-family manifest versions are 0.8.11. The independently versioned V8 158.0.0,
tiny-skia 0.11.4 and rav1d 1.1.0 inputs remain unchanged. Reuse matching reviewed
SDK archive/bindings; do not relabel old or incompatible SDK bytes. Historical
measurements and published derivative receipts are not final 0.8.11 platform,
performance or distribution acceptance.
