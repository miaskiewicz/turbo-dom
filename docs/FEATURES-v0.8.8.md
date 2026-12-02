# v0.8.8 feature guide

This guide describes the v0.8.8 source APIs. Product versions, exact-source
validation and registry availability are tracked separately in the release
workflow; a feature audit alone is not a publication receipt.

## npm DOM and CSS

The npm DOM and CSS defaults remain JavaScript. Rust parsing, optional Rust CSS,
and the standalone native V8 DOM are three distinct capabilities.

| Issue | Added behavior | Scope |
|---|---|---|
| [#296](https://github.com/miaskiewicz/turbo-dom/issues/296) | Optional shared Rust computed style | `cssBackend: 'rust'`; validated requests, bounded caches and explicit capability failures |
| [#589](https://github.com/miaskiewicz/turbo-dom/issues/589) | `Element.checkVisibility` | npm and native environment; box/flat-tree/options checks, explicit refusal when authoritative skipped-content state is unavailable |
| [#590](https://github.com/miaskiewicz/turbo-dom/issues/590) | Reflected URLs | Anchor/area URLs, image `src` and form `action` resolve against document/base state; authored attributes stay intact |
| [#591](https://github.com/miaskiewicz/turbo-dom/issues/591) | `NodeFilter` constants | Runtime/window and shared Vitest/Jest installation |
| [#592](https://github.com/miaskiewicz/turbo-dom/issues/592) | Label descendant activation | Noninteractive descendants activate the associated control, respecting cancellation and disabled/interactive boundaries |
| [#593](https://github.com/miaskiewicz/turbo-dom/issues/593) | Frozen document bases | Relative bases keep their resolution through history updates; connected mutations, adoption, shadow changes and reset refresh the relevant state |

Rust CSS includes selector preparation reuse, bounded exact request caches,
streamed metadata, request-prefix reuse and validated field-name encoding.
These preserve fresh DOM/state/owner checks. Optional native-owned results avoid a
second CSSOM serialization crossing; they are not the default and did not show a
repeatable full-fixture speed win in the latest screen. See
[npm options](NPM-USAGE.md), the [request contract](native-css-request-protocol.md),
the [result contract](native-css-result-protocol.md) and
[measurements](PERFORMANCE.md). Native CSS does not add native layout to Node.

## Native browser environment and parser

| Issue | Added behavior | Scope |
|---|---|---|
| [#480](https://github.com/miaskiewicz/turbo-dom/issues/480) | Chrome 158 / V8 15.8.62.31 fork | One coherent generated fork, matching SDK and bindings; checked hashes, no incompatible upstream fallback |
| [#383](https://github.com/miaskiewicz/turbo-dom/issues/383) | Task/microtask completion callback | Host callback ordering and lifetime controls on the native graph |
| [#501](https://github.com/miaskiewicz/turbo-dom/issues/501) | Native timezone override | `timezone::set_isolate_timezone`; isolate-wide Date/implicit Intl/Temporal defaults, without process `TZ` changes; separate simultaneous zones require separate isolates |
| [#300](https://github.com/miaskiewicz/turbo-dom/issues/300) | Primitive DOM Fast API paths | Guarded hot callbacks with slow fallback, ownership/GC/termination checks and snapshot controls |
| [#553](https://github.com/miaskiewicz/turbo-dom/issues/553) | Chrome 158 oracle/parser reconciliation | Recorded document/fragment entry points, UTF-16 and compatibility-mode propagation; historical controls retain their original identities |
| [#586](https://github.com/miaskiewicz/turbo-dom/issues/586) | UTF-16 document streams | `document.open/write/close`, created/iframe ownership, listener cleanup and readiness; unsupported parser boundaries fail explicitly |
| [#587](https://github.com/miaskiewicz/turbo-dom/issues/587) | Focus removal events | Events before detach, with shadow/adoption, listener reentry and interrupted-removal controls |
| [#588](https://github.com/miaskiewicz/turbo-dom/issues/588) | Selector projection reentry audit | Receiver/coercion, owner changes, bounded projection restarts and prototype safety controls |

See the [browser-env guide](../crates/turbo-dom-browser-env/README.md),
[document stream contract](DOCUMENT-STREAMS.md),
[projection audit](../tools/parity/evidence/pseudo-projection-588-closeout.md) and
[Chrome oracle process](CHROME-UPDATE-ORACLE.md). `host-internals`, `test-support`
and profiling features have distinct scopes in the [build guide](BUILDING.md).

Diagnostic named interceptors are skipped when logging is off, while diagnostic
logging and indexed select behavior remain. Bounded deferred-pin storage reuse
retains release/teardown semantics. Their scoped native UI gains are recorded in
[the performance guide](PERFORMANCE.md); neither is an npm CSS speed claim.

## Layout, regions and component scenes

| Issue | Added behavior | Scope |
|---|---|---|
| [#581](https://github.com/miaskiewicz/turbo-dom/issues/581) | Page crop API | Explicit coordinates, rounding, clipping and allocation limits; original path paints then crops |
| [#582](https://github.com/miaskiewicz/turbo-dom/issues/582) | Direct bounded region painting | `PreparedScreenshot::paint_region` paints the canonical window without allocating the full-page destination; full-context preparation remains |
| [#583](https://github.com/miaskiewicz/turbo-dom/issues/583) | Component/composed-source scenes | Owned resources and ancestor/layout context, including trusted closed-shadow capture; not independent component layout |
| [#584](https://github.com/miaskiewicz/turbo-dom/issues/584) | Exact visual comparison | Decoded RGBA/prepared snapshots, masks and transparent-RGB policy; unequal dimensions fail, no implicit scaling or alignment |
| [#585](https://github.com/miaskiewicz/turbo-dom/issues/585) | Retained incremental repaint | Dependency-safe replacement tiles, transactional commit and conservative full repaint fallback; mutation hints cannot suppress actual damage |

Layout also corrects inherited percentage font sizes in metadata/shadow layers
and absolute descendants in static flex items. Owned scenes avoid an extra
decoded RGBA clone. These work/allocation controls do not establish end-to-end
application speedups.

Read the [raster API guide](../crates/turbo-dom-raster/README.md),
[component scenes](../crates/turbo-dom-raster/COMPONENT-SCENES.md) and
[retained repaint](../crates/turbo-dom-raster/RETAINED-REPAINT.md). Retained repaint
still prepares full style/layout. Topology/resource changes and wider effects
can require full paint. Errors, refusal and cancellation preserve the prior frame.

## Audit and release boundaries

This documentation refresh reviewed all 304 commits from published `v0.8.7`
(`aade346f`) through `dfce660f`, the changelog and current GitHub milestones.
All 19 issues in the v0.8.8 milestone were closed/completed at that audit; every
one is mapped above. Closed source work does not mean published artifacts or
universal browser parity. XML entity expansion limits (#290) remain a v0.9.0 item.

The three adversarial review rounds added causal regression tests for URL/base,
form-state, selector/prototype, lifecycle, CSS validation and rendering behavior.
See [release notes](RELEASE-v0.8.8.md) for frozen validation receipts and remaining
full release/platform/coverage/mutation gates. Permanent pinned V8 SDK assets and a guarded publisher are now prepared; actual
registry verification remains required. No PR, tag or publication is made by this
source documentation update.
