# Migrating to v0.8.11

Version 0.8.11 is unreleased. The final combined-source WPT battery, platform
and optional-host artifact matrices, and consumer checks remain pending.
Before publication, use one reviewed commit for the required DOM-family crates;
see [dependency setup](CONSOLIDATION.md#how-consumers-depend-on-the-crates).
This guide supplements the [0.8.10 migration history](MIGRATION-v0.8.10.md).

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

Observable remains off by default and requires a separate genuine native
Promise-reaction host when explicitly requested. Default environments and WASM
keep working without it. See [its capability and realm contract](../native-promise/README.md).
Neither optional host changes parser/CSS N-API artifacts or authorizes a new V8 fork.

## Rust source compatibility and rendering

`SnapshotError` adds `VariableComputation`. Exhaustive downstream matches must
handle it; static layout APIs report bounded variable failures through diagnostics.
Logical sizing and transformed fixed-owner/frame APIs require the stated host
proof and snapshot invalidation. Broader layout, SVG, visibility and raster work
remains deferred as recorded in the [release notes](RELEASE-v0.8.11.md).

DOM-family manifest versions are 0.8.11. The independently versioned V8 158.0.0,
tiny-skia 0.11.4 and rav1d 1.1.0 inputs remain unchanged. Reuse matching reviewed
SDK archive/bindings; do not relabel old or incompatible SDK bytes. Historical
measurements and published derivative receipts are not final 0.8.11 platform,
performance or distribution acceptance.
