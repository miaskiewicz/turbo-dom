# turbo-dom-browser-env changelog

Selected crate changes backfilled from the repository release history. Omitted versions do not imply no changes. Dates and the complete cross-crate history remain in the [root changelog](../../CHANGELOG.md). Release entries describe source changes; registry availability is established by the publishing workflow.

## [0.8.11] - Unreleased

- Resolve verified image pixels lazily and copy admitted same-size image/video draws into canvas readback. Unsupported composition withholds exact pixel evidence; hosts still own decode, scheduling and source-generation invalidation.
- Resolve touch compatibility hits from live state and honor disabled-button and modal inert boundaries. Guest dispatch does not become trusted.
- Keep final source coverage pending under the corrected LLVM mapper. A configured floor or an earlier report does not establish a final-source pass; see the [coverage closeout status](../../docs/RELEASE-v0.8.11.md#coverage-closeout-status).

- Add linked offscreen placeholders and paint-driven canvas capture with frame requests, owned VideoFrames, origin-clean and teardown checks. Native render/serializer integration is required; worker transfer and arbitrary clone graphs remain unsupported.
- Add `host_touch` with bounded live contacts, trusted pointer/touch dispatch, cancellation, compatibility defaults and retirement checks. Hosts retain hit testing, routing, activation/focus and gesture policy; initial shadow-tree hits remain unsupported.
- Add canonical bare/worker URL and codec installation with private serializer brands; worker installation now returns `WorkerGlobalScopeInstallError`. Add a zero-area virtual Screen without a physical orientation service.

- Discover bounded PNG requests through native parser insertion and adoption, including HTML insertion, Range fragments, shadow roots and inert/template activation. Keep incremental streams and detached-clone/cache-hit timing outside this contract.

- Capture private event conversion intrinsics so replacing guest globals cannot redirect native conversion.
- Add genuine bounded OffscreenCanvas and VideoFrame sources with transfer/copy/close lifetime checks, and admitted data-URL PNG pixel decoding including bounded transparency, alpha and Adam7 cases. Refuse unproved conversions and invalidate host pixels on source changes; general media/network providers remain unsupported.

- Improve event constructor and MessageEvent source conversion, Path2D copy branding, TextDecoder streaming and encoding support, observer margins and counter descriptors.
- Extend bounded SVG geometry, animated lengths and SMIL sampling. General SVG and animation work remains in [#667](https://github.com/miaskiewicz/turbo-dom/issues/667); remaining counter math is tracked in [#669](https://github.com/miaskiewicz/turbo-dom/issues/669).
- Validate CanvasImageSource brands and host-published state. Real pixel providers and lifecycle integration remain in [#673](https://github.com/miaskiewicz/turbo-dom/issues/673); genuine ServiceWorker MessageEvent sources remain unsupported.

- Add isolated DOM policy and document/frame propagation, current-standard PI parsing/escaping, target-owner adoption caches, XML clone base handling and bounded listener/collection fixes. Keep observed Chrome divergences in the registry.
- Reduce ownership bookkeeping for proven data-only changes and detached node factories while retaining lifecycle checks. Historical measurements do not certify later source.

The sealed [five-run `1b6451543` measurement](../../docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md) completes 401 variants in both native profiles. Raw Chrome-mode matches include shared WPT failures; strict expected failures remain FAIL. Provisional host, broader mutation and foreign-platform validation remain open. See the [release notes](../../docs/RELEASE-v0.8.11.md) for all limits and deferred work.

## 0.8.10 — 2026-12-09

- Avoid the default key-order merge map and overlay deep copies. Reuse the native element namespace within each computed-style cascade; retain adoption and hostile-property checks. Work-count tests show 87 fewer map allocations and 32 fewer namespace calls per 16 controlled style rebuilds; these are not whole-suite speed claims.
- Add traversal, observer, URL/codec, canvas and SVG interface families with recorded Chrome controls. Local SVG geometry is real bounded shape math; connected-page layout remains the host's job.
- Harden existing incremental guest `document.open/write/writeln/close`; preserve live parser identities and template ownership. Add live table/content APIs and an opt-in Chrome 158 surface/key-order profile.
- Fix CSS no-op mutation delivery, collected-wrapper ownership bookkeeping, traversal callback/reentry behavior and bootstrap completion.
- Supply numeric zero client/scroll metrics without a layout host and a 16 ms animation-frame fallback; preserve host providers. These changes do not certify the old unrecorded animation crash.
- Retain explicit known gaps: observer margins/CSS descriptor/image-source edges (#656), Path2D constructor branding/coercion (#658), and broader geometry (#650). Interface presence does not mean full browser parity.

## 0.8.9

- Add host-owned drag data, branded drag events and private target-relative mouse geometry.
- Add native editing, keyboard selection and sequential focus seams, plus listener inspection and the Chrome 158 HTML-in-Canvas, parser-options and install interfaces.

## 0.8.8

- Add UTF-16 guest document streams with readiness/listener cleanup and explicit parser capability boundaries. Version 0.8.10 backfills and hardens that existing path.

- Move the coherent engine graph from V8 150 to the separately versioned V8 158 fork/SDK. Direct V8 consumers must adapt callback APIs and use a matching SDK; browser-env version alone does not establish ABI compatibility.
- Correct focus-removal/label activation, base URL lifecycle, visibility checks and selector reentry; reduce proven-empty native bookkeeping.

## 0.8.7

- Add host CSS effect sampling, document checkpoints, conditional native storage collection and interrupted-inspection recovery.
- Add inert native DOMParser and standalone same-document History adapters. Navigation and live geometry remain host responsibilities.

## 0.8.3

- Add host `replace_document_content`, returning admitted-parser work to the loader without replacing Window/document identity.
- Add branded touch payloads and title-search work bounds. Guest document streams were unsupported then; 0.8.10 adds them separately.

## Earlier releases and consolidation

The 0.6.0 consolidation established this crate's place in the shared family.
Older API, CSS, layout and host integration work is retained in the root release
history; this backfill does not infer a feature's first release from its current
presence. Existing source examples below the README's upgrade notes describe
the current API, while Chrome fixture versions describe the control actually
recorded, not a promise that every fixture was refreshed for 0.8.10.

Earlier consolidation and release history: [root changelog](../../CHANGELOG.md).
