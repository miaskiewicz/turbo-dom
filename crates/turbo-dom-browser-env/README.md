# turbo-dom-browser-env

The native browser environment of turbo-dom. It binds turbo-dom's pure-Rust DOM
(`turbo_dom::rtdom::Tree`) to V8 through native callbacks. Scripts get the browser
surface with **no JavaScript DOM implementation**:

- `window`, `document`, nodes, ranges and selection;
- CSSOM, forms, events;
- custom elements, shadow DOM, view transitions;
- canvas state and text metrics, Trusted Types and the rest of the surface;
- XML documents (`DOMParser` XML types, CDATA sections, `XMLSerializer`), HTML processing
  instructions, XPath (fragment and shadow-root contexts included), CSS animations and
  transitions in `getAnimations()`, the CSSOM grouping / condition rule interfaces
  (`CSSContainerRule`, `CSSMediaRule`, `CSSLayerBlockRule`, …).
- native HTML5 drag (v0.8.9): an operation-owned `DataTransfer` the host controls, a branded
  `DragEvent extends MouseEvent` whose `dataTransfer` is a readonly interface member, and
  document-scoped drag-operation ownership enforced on every host drag call; plus
  target-relative `MouseEvent` `offsetX/Y` and `layerX/Y` (inherited by `PointerEvent` /
  `WheelEvent` / `DragEvent`), mapped through a private host-owned geometry seam
  (`mouseEventGeometry`) that page script cannot replace or observe and that resolves
  transformed / SVG / nested-frame targets an axis-aligned rect cannot;
- Chrome 158 window interfaces (v0.8.9), each verified against a real 158 control:
  HTML-in-Canvas (`CanvasPaintEvent`, `ElementGeometryUpdateEvent`, `ElementImage`),
  `TrustedHTMLParserOptions` + `TrustedTypePolicy.prototype.createParserOptions`, and
  `HTMLInstallElement` / `InstallResultEvent` / `oninstallresult`;
- standard interfaces added in v0.8.10, each verified against a real Chrome 158 control:
  `NodeIterator` / `TreeWalker` / `NodeFilter`; `ResizeObserver` / `IntersectionObserver`;
  `URL` / `URLSearchParams`; `Path2D` / `CanvasGradient` / `CanvasPattern`; `TextEncoder` /
  `TextDecoder`; the per-element SVG interfaces and local shape geometry; the CSS at-rule
  interfaces; `VisualViewport`; `HTMLModElement`; and the `<frame>` / `<frameset>` →
  `HTMLFrameElement` / `HTMLFrameSetElement` mapping. The opt-in Chrome 158 surface add-on
  (`install_chrome158_surface`, #618) additionally exposes the DOM/canvas members new in
  Chrome 158 under a per-context key-order profile overlay; the default prototype-order profile remains Chrome 156; shared fixes apply to both profiles;
- `DOMParser.parseFromString` for HTML and all four XML MIME types, with inert
  native documents, UTF-16 preservation and Trusted Types enforcement;
- same-document `history.pushState` / `replaceState` on the standalone default
  window, with cloned state and synchronized Location fields. Back/forward traversal
  uses the host's captured task scheduler; reloading requires a navigation host.
  Embedders that supply navigation objects retain their own History and Location.
- a `getComputedStyle` cascade that orders rules by Selectors 4 specificity, cascade
  layer and `@scope` proximity, and applies the rules nested in `@media`, `@supports`,
  `@layer` and `@scope` (`@container` / `@starting-style` children never apply);
- XML internal DTD subsets: ATTLIST defaults (attributes and namespace declarations),
  with entity expansion bounded like Chrome ("Entity too big").

Counter-style calculated integers use a bounded evaluator for numeric arithmetic,
`min()`, `max()`, `clamp()`, `abs()` and `sign()`. It accepts up to 64 nested
levels and 1,024 tokens, within a shared per-descriptor work budget. Other math
functions nested beyond 12 levels are declined while their bounded evaluation
remains unsupported.

Scoped CSS animation discovery reads the element's native shadow root (open or
closed), its live stylesheet records and adopted sheets. Host lifecycle snapshots
therefore identify the actual scoped animation names; missing keyframes remain
unproven rather than being treated as completed effects.

Behaviour is held to Chrome by committed Chrome 155 through 158 controls asserted in the
crate's tests. The crate ships its engine JS (`src/*.js`, run in V8) and production JSON with it.

## Release and upgrade notes

Version 0.8.12 continues 0.8.11 support for lazy host image-pixel resolution and bounded
same-size native image/video canvas readback. Only admitted source-over draws
with verified source and destination pixels yield exact snapshots; scaling,
offsets, partial alpha and unavailable source bytes do not gain that proof.
See [native drawImage readback](../../docs/dom-conformance/canvas-capture.md#native-drawimage-readback).

Version 0.8.11 also adds [trusted touch input](#trusted-touch-input), linked
canvas placeholders and paint-driven capture tracks. Interface presence alone
is not an integrated browser compositor or input driver. Hosts must implement
the documented paint, origin, frame-retirement and input-routing seams. Final
source validation remains tracked in the [release notes](../../docs/RELEASE-v0.8.12.md).


The current API includes host editing/drag/focus, private geometry seams,
document/effect checkpoints, native DOMParser/History and content replacement
from earlier releases. Version 0.8.10 hardens existing guest document streams and adds nested Window
contracts, bounded local SVG geometry and paced no-layout frame fallbacks.
SVG shape animated-length reflections cover physical units for rect, circle, ellipse,
line, use and image. Percentages use the shared SVG viewport seam; `em` uses the host-reported
used font size. Missing host data and `ex` resolution report `NotSupportedError`.
Bounded SMIL sampling is available for supported timeline and geometry cases;
initial parsed and shadow-tree discovery and broader animation parity remain in
[#667](https://github.com/miaskiewicz/turbo-dom/issues/667).
`SVGMatrix` supports branded affine value operations. Layout-backed CTM and
screen coordinate calculation remain unavailable in the bare environment.
The default key-order profile remains Chrome 156; `install_chrome158_surface`
is opt-in. The independent V8 158 fork and matching archive/bindings must form
one coherent graph. This crate does not supply page layout, networking or full
canvas rasterization. The saved controls pin supported cases and known gaps;
they do not certify every member of each exposed interface.

Version 0.8.11 improves event conversion, Path2D and TextDecoder behavior,
and captures private event conversion intrinsics against later global replacement.
It adds genuine bounded OffscreenCanvas and VideoFrame sources with transfer,
copy and close lifecycle checks, plus source-bound data-URL PNG pixels for admitted
gray, RGB, palette, transparency and Adam7 profiles. Partial-alpha conversion and
size/format bounds remain explicit; unproved pixel conversions are refused.
Image source changes invalidate host-published pixels. Native insertion/adoption
hooks discover admitted PNG requests across HTML insertion, Range fragments and
shadow roots without source-property reads. Inert/template owners stay idle until
activation; stream parsing and pre-insertion detached-clone timing remain outside
this discovery contract. General network images,
media decoding and complete canvas source providers remain host work
([#673](https://github.com/miaskiewicz/turbo-dom/issues/673)).
Genuine ServiceWorker MessageEvent sources remain unsupported.

The default Screen is a branded zero-area virtual display with ScreenOrientation.
An embedder's existing screen provider is preserved without invoking its getters.
Valid orientation locks reject with `NotSupportedError`; invalid input and inactive
documents follow their own validation paths. Unlock uses the registered
Chrome/spec activity policy. This is not hardware display control.

The release also adds per-context standard/recorded-Chrome DOM policy, propagates
it through native documents and frames, and fixes bounded PI, adoption, clone,
listener, collection and Range ownership cases. Set policy before installation
with `set_dom_conformance`; [the mode guide](../../docs/DOM-CONFORMANCE-MODES.md#rust-browser-env)
records the exact API and limits. This DOM policy is separate from the optional
Chrome 158 surface/key-order overlay; the default prototype-order profile above
is not silently replaced. The [guarded `1b6451543` DOM measurement](../../docs/evidence/dom-conformance-v0.8.11/full-mode-1b6451543/README.md)
completes all 401 variants in both native browser-env profiles. Raw Chrome-mode
statuses match the pinned oracle, including shared failures; spec retains 192
expected raw failures. This local macOS result does not certify provisional
hosts, every exposed API or foreign platforms. The historical mutation sweep and
consumer/platform validation remain open.

See the [crate changelog](CHANGELOG.md), [0.8.11 release notes](../../docs/RELEASE-v0.8.12.md)
and [0.8.11 migration guide](../../docs/MIGRATION-v0.8.11.md). Install examples below
describe registry use after publication. Before publication, pin all required
DOM-family crates to one reviewed release commit as described in
[the consumer guide](../../docs/CONSOLIDATION.md#how-consumers-depend-on-the-crates).

### Standalone iframe lifetime limits

An iframe without a connected browsing context has no `contentWindow` or
`contentDocument`. The standalone host tracks connected frame lifetimes with
private state; removing and reinserting a frame creates a new child window,
while `moveBefore` preserves it. A retired child document has no `defaultView`.
Tracking admits at most 4,096 live frame records per document and uses a shared
100,000-step ancestry budget per removal or lifetime check. Exhaustion fails
closed: new frame reads can throw `NotSupportedError`, and affected child
documents report no `defaultView`. Installing a fresh tree resets its tracking.
This does not establish Window named-frame access or full navigation parity.

## Where it sits

```
turbo-dom ──┐
            ├──► turbo-dom-browser-env ──► turbo-test (the runner's DOM, per test file)
turbo-dom-v8┘                          └─► turbo-surf (pages; with host-internals)
```

It moved here from turbo-test (miaskiewicz/turbo-test@cb5c64e) in the 0.6.0 consolidation,
so turbo-test and turbo-surf share one published crate. `scripts/verify-copied.sh`
(repository root) re-derives that one-time move for review
([docs/CONSOLIDATION.md](../../docs/CONSOLIDATION.md)).

## Install

```toml
[dependencies]
turbo-dom-browser-env = "0.8"                       # embedders: features = ["host-internals"]
[dev-dependencies]
turbo-dom-browser-env = { version = "0.8", features = ["test-support"] }
```

MSRV 1.91. v0.8.11 retains `turbo-dom-v8` `~158.0.0`, which links the patched rusty_v8
158.0.0 / V8 15.8.62.31 archive supplied through `RUSTY_V8_ARCHIVE` (there is no upstream
download fallback; see the turbo-dom-v8 README). A dependency graph holds
exactly one turbo-dom-v8 (`links = "rusty_v8"`).

The host-only auxiliary browsing-context candidate (#504) uses genuine native
WindowProxy primitives and synchronous admission, rather than a JS popup shim.
See [AUXILIARY-CONTEXTS.md](AUXILIARY-CONTEXTS.md) for the initialization, identity,
navigation and Page-owner contract. The host must supply network/popup policy and
Page lifecycle integration; the boundary alone is not a complete consumer feature.

## Features

| feature | default | effect |
|---|---|---|
| `host-internals` | off | `turbo_dom_browser_env::host_internals` (doc-hidden): host-only access to the native documents behind DOM wrappers. Never reachable from page JS |
| `test-support` | off | `turbo_dom_browser_env::test_support`: the probe / control / case files as `pub const`s plus `FILES` (name → bytes), for embedders' Chrome-parity tests |
| `native-sdk-frame-read` | off | reads an interceptor's should-throw mode from the V8 frame instead of the fork's `PropertyCallbackArguments::should_throw_on_error`. Only for native V8 SDKs without the fork fix (turbo-surf's engine overlay); otherwise `assert!(v8::FORK_SHOULD_THROW_FIX)` rejects a stock V8 at compile time |
| `native-entry-profile` | off | Host-only process-wide native entry counts for diagnostic consumer runs. Instrumentation changes timing. |

With `native-entry-profile`, call `native_entry_profile::start()` before
starting workers and `native_entry_profile::finish()` after joining them. The
first call returns false if a session is already active; the second returns
sorted `(name, count)` rows or `None` if there is no session. Rows identify
wrapped methods and setters, projected accessor gets/sets, fast calls and
selected direct dispatch helpers. They describe callback layers: one operation
can enter more than one layer, so do not sum rows as independent JS calls. Other
direct V8 callback families are not instrumented. No profile data or controls are
exposed to guest JavaScript. Collect timings in a separate non-instrumented run.

## API

**Model.** There is one native document per V8 context. `window` has Chrome's Window
interface chain (`Window.prototype` -> `WindowProperties` -> `EventTarget.prototype`). A JS node is a V8 object that
carries its `Handle`. Native callbacks read the handle, call `Tree`, and wrap results
back, preserving identity (`el === el`). A callback entered through a node of another
context switches to that context's document and restores the caller's document on
return.

`turbo_dom_browser_env::browser_env`:

| use | items |
|---|---|
| test runners (turbo-test) | `install(scope)` (blank document per test file), `enabled()`; hold `activate_isolate(isolate)` for each synchronous operation/Future poll and call `reset_isolate(isolate)` while the target isolate is live when clearing state |
| seeding documents | `install_with_html`, `try_install_with_html` (`Err(SetupTerminated)` when a watchdog terminated setup), `install_html`, `install_with_html_source_positions`, `install_with_utf16_source_positions`, `install_independent_html`, `install_independent_html_units`, `install_independent_utf16_source_positions`, `install_independent_srcdoc_units` (never quirks) |
| serializing | `document_html()` |
| event loop | `flush_ownership(scope)` between tasks (wrapper ownership is reconciled in batches, so building n nodes is O(n)) |
| realms and frames | `register_dom_exception`, `capture_window_event_interfaces`, `retire_custom_element_context`, `set_computed_font_defaults`, `set_canvas_fonts` (canvas `measureText` fonts: the page's loaded `@font-face` faces + system fonts as a turbo-dom-layout `FontRegistry`; bundled faces otherwise) |
| virtual screen | `window.screen` exposes branded `Screen` and `ScreenOrientation` EventTargets, with isolate-private per-object records shared across realms. The bare window has zero-area screen metrics, 24-bit color and a natural `landscape-primary` orientation at angle 0. Hosts may replace `screen` or its configurable metric getters. Orientation locking rejects `NotSupportedError`; listeners and `onchange` are functional. The [inactive unlock decision](../../docs/dom-conformance/screen-orientation-unlock-activity.md) keeps Chrome 158's no-op in Chrome mode and checks document activity in spec mode. |
| bare platform globals | `install_platform_globals(scope)` installs canonical `URL`, `URLSearchParams`, `TextEncoder` and `TextDecoder` with private host serializer brands, without `window`, `document` or DOM constructors. Returns `Result<(), PlatformGlobalsInstallError>`; call before guest code in a bare realm. Configurable URL/query/encoder globals are replaced, locked globals are refused, and failed installs remain retryable without a success marker. Repeated successful calls preserve constructor identities. Existing host `TextDecoder` providers remain supported without reading their accessors. `install_worker_global_scope(scope, context)` includes this automatically and now returns `Result<(), WorkerGlobalScopeInstallError>` so failures cannot appear as success. |
| engine namespace | `engine_namespace(scope)` (the realm's internal state object, held in a V8 private: page script cannot reach it), `run_engine_script(scope, source)` (runs `source` as a function body whose `__tsNs` parameter is that namespace; `ENGINE_NAMESPACE_PARAM`). An embedder with a layout sets `layoutUsedSize` on it: `(element) => [borderBoxWidth, borderBoxHeight, contentBoxWidth, contentBoxHeight, fontSizePx?]` in unzoomed CSS px, or `null` for an element without a box; getComputedStyle's `width` / `height` then read the used value of a rendered box like Chrome 156 (turbo-dom#316), and `transform` percentage translates / `em` resolve against the border box and the (optional) fifth fontSize entry (turbo-dom#353). Without it a rendered box reports its declared size (or "") and a transform list with a percentage keeps its declared text. The binding installs no `CSS` namespace: an embedder's `CSS.supports()` calls the namespace's `cssSupports(text)` / `cssSupportsProperty(property, value)` (the grammar of the cascade, `@supports` and `el.style`; turbo-dom#322) and its `CSS.px()`-style factories come from `typedOmFactories()`. `mark_worker_context(scope, context) -> Result<(), WindowAlreadyInstalled>` tags a context as a worker so a later `install*` call skips the DOM template entirely — no `window` / `document` / `Element` on its `globalThis`. Mark it before anything installs into it: a context that already holds a window is refused (`Err(WindowAlreadyInstalled)`, left unmarked), and that includes every context `v8::Context::new` makes on a `snapshot_blob()` isolate (the blob's default context is the bootstrapped window), so worker contexts come from a non-snapshot isolate or the default context of a `snapshot_blob_with(prelude)` isolate (the prelude alone; the window is `SNAPSHOT_WINDOW_CONTEXT`) (minimum opt-out hook for a Worker-shaped global scope that owns its own globals, turbo-dom#385 for turbo-surf #203; the full `install_worker_global_scope` helper — `self`, `importScripts`, structured-clone — is also available). |
| native input defaults (turbo-surf, v0.8.9) | host-only canonical defaults the embedder applies after an admitted, uncanceled key event (never guest-callable): `editing_user_input` / `editing_user_input_outcome` (canonical typing/deletion on a focused `<input>`/`<textarea>` with cancelable `beforeinput`/`input` and a cancel/stale/mutated outcome), `keyboard_control_selection` (keyboard caret movement — Arrow left/right, Arrow up/down with Chrome's sticky preferred-x, and rendered-line / soft-wrap-aware Home/End via a live text-layout seam — plus Shift selection extension, scheduling the measured `select` / `selectionchange`; a distinct `UnsupportedGeometry` outcome when live layout cannot be resolved), `sequential_focus_navigation` (Tab / Shift+Tab next-focus target across shadow roots and frames, re-resolving the live target after guest callbacks; frame/Page routing stays the embedder's), `keyboard_delete_content` (canonical Backspace/Delete — deletes the selection or one grapheme at a collapsed caret, select-free: cancelable `beforeinput`/`input`/`selectionchange`, never `select`; `KeyboardDeleteOutcome`). Typing/insert edits now adjust the focused control's `createValueRange` OpaqueRanges like the delete seam does, and the typing/insert caret restore is select-free, so typing / insert / undo / redo fire `selectionchange` but never `select` (`execCommand selectAll` still fires `select`) (turbo-surf #542 / #568). Each re-resolves the live control/document after guest callbacks so a stale or foreign target is never mutated. |
| embedding hooks (turbo-surf) | the other `pub fn`s: document response facts (`set_document_last_modified`, `set_document_domain_sandboxed`, `set_document_origin_keyed`; `share_document_domain(scope, document, origin)` joins a document to another's origin — initial `about:blank` / `about:srcdoc` children of one agent cluster — so `document.domain` reads and relaxes one effective domain across them like Chrome 156, turbo-dom#284; without it every document keeps its own), form submission, CSS policy, Trusted Types, inline handlers, trusted events (`mark_event_trusted`, `dispatch_host_event`; `dispatch_host_event_did_listeners_throw(scope, event, target) -> bool` dispatches and also returns the DOM's legacy-output-did-listeners-throw flag — whether a listener of that dispatch threw (nested dispatches don't count) — which IndexedDB aborts a transaction on, turbo-surf#148; every listener exception is reported at the listener's window like Chrome 156, turbo-dom#301), user activation (`ActivationHost` answering `ActivationQuery`: new `ActivationQuery::Sticky` variant — the window has ever been activated — gates media `play()`'s autoplay policy, turbo-dom#323; without a host `Sticky` reports false), document parsing / import (`parse_xml_document_units` parses `DOMParser`'s XML types into an `XMLDocument`, `<parsererror>` documents included, and returns it as `ParsedXmlDocument { document, well_formed }` so an embedder can tell a malformed source without inspecting the tree), node nonces |

**Runtime switches.** Set per window after install; an embedder that never calls them gets
Chrome's behaviour. Embedders select jsdom compatibility explicitly for their test environments.

| switch | default | off / other value |
|---|---|---|
| `set_media_mode(scope, MediaMode)` | `MediaMode::Chrome`: live `matchMedia` / `MediaQueryList`, `@media` / `@import` media lists evaluated against the viewport | `MediaMode::Jsdom` (jsdom 27): no `matchMedia`, a media list applies only with an exact `screen` item |
| `set_css_transitions(scope, enabled)` | `true`: a transitioned property's change creates a `CSSTransition` that animates it and fires `transitionrun` / `transitionstart` / `transitionend` / `transitioncancel` like Chrome 156 | `false` (jsdom 27): no transition runs, the end value applies at once, no transition event fires |
| `set_css_animations(scope, enabled)` | `true`: an `animation-name` naming a `@keyframes` rule creates a `CSSAnimation` that animates the element and fires `animationstart` / `animationiteration` / `animationend` / `animationcancel` like Chrome 156 | `false` (jsdom 27): no `@keyframes` animation runs, no animation event fires; `Element.animate` is unaffected |
| `set_touch_event_mode(scope, TouchEventMode)` | `TouchEventMode::Chrome`: TouchEvent init lists require branded `Touch` entries | `TouchEventMode::Jsdom`: retain entries unchanged in `touches`, `targetTouches`, and `changedTouches`, including touch-like plain objects |
| `set_computed_style_mode(scope, ComputedStyleMode)` | `ComputedStyleMode::Chrome`: Chrome computed-value serialization | `ComputedStyleMode::Jsdom`: preserve the winning declared `text-decoration` shorthand without synthesized computed color; other properties retain Chrome semantics |

The computed-style mode is independent of media, CSS motion and touch-event mode. It
currently scopes compatibility to the declared `text-decoration` shorthand: explicit color
and style tokens remain represented using declared CSSOM serialization, while separately declared longhands do not synthesize a
shorthand. Explicit colors use the same canonical spelling as the declared style (for
example, a hexadecimal color serialized as RGB); equivalent format-only assignments
therefore preserve coherent retained views. Mode changes invalidate computed snapshots,
including retained live views.

The touch-event switch is independent of media and CSS motion. It affects future event
construction in the current realm; existing lists and other realms are unchanged. jsdom
mode preserves entry identity through list indexing, iteration and `item()` (the latter is
an additional TouchList convenience; jsdom 27 itself exposes arrays). A test runner should
select this mode from its effective environment, independently of a Chrome-media opt-in.

The two CSS switches are independent of each other and of the media mode. With both off,
the Web Animations surface jsdom lacks (`Element.prototype.animate` / `getAnimations`,
`Document.prototype.getAnimations` / `timeline`, `ShadowRoot.prototype.getAnimations`,
`Animation`, `AnimationEffect`, `AnimationTimeline`, `DocumentTimeline`, `KeyframeEffect`,
`AnimationPlaybackEvent`, `CSSAnimation`, `CSSTransition`, `AnimationEvent`) is hidden too;
turning either back on restores the same bindings (`TransitionEvent` always stays). CSS
events dispatch to the owner element in the rendering frame after the change, before that
frame's animation-frame callbacks (`css_animation_events_chrome156.json`). A running CSS
animation keeps rendering frames requested while its switch is on (its next iteration is an
event), as Chrome does; script animations without an end still request none.

Also in the crate:
- `css_snapshot::{SheetSnapshot, RuleSnapshot}` is the JSON contract of the private
  `cssHost.exportSheet` ([docs/live-css-host.md](docs/live-css-host.md)).
- `css_values` re-exports `turbo_dom::rtdom::css_values` (`zoom_value`, `css_number`).
- `host_internals` provides:
  - `enter_document_of` / `enter_context_document` (nesting `DocumentScope` guards);
  - `with_tree`, `handle_of`, `wrap`, `is_connected`, `host_composed_children`;
  - `listeners_for(handle)` / `listeners_summary()` → `ListenerInfo { event_type,
    capture, passive, once, source }` over the tracked listener table (counts + flags
    only, no callback handle/id/node); `ListenerSource::{AddEventListener, Property}`
    separates `addEventListener` from a property-assigned `on*` handler, with
    attribute-derived wrappers excluded (turbo-surf #560);
  - `current_document_id`, `document_id_of`, `is_browsing_context`,
    `current_document_context`, `retire_context`;
  - `interface_record`, `cascade_policy`;
  - `prepare_selector(scope, native_root, source)`: match-only canonical form,
    popover, dialog, interest and view-transition state projection for native
    stylesheet matchers. Retain authored specificity and scope metadata; never
    rank the projected structural predicate. `SelectorPreparationError` distinguishes
    invalid syntax, unavailable owner/state and pending exceptions. The genuine
    root's creation realm is entered under explicit microtask checkpoints, without
    guest getters or layout. `PreparedSelector::stamp` / `selector_state_stamp`
    record capture provenance, not a standalone cache permission: fresh capture,
    owner/composition and all host invalidation guards remain required. Connected
    checkpoint reuse may separately justify detached-storage equivalence; local
    or disconnected scopes still require full native-version validation.
    `PreparedSelector::is_volatile()` marks interest/view-transition state, which
    has no invalidation epoch and must be prepared afresh for each read. Stamp or
    checkpoint equality cannot justify cached targets/geometry for these selectors;
    a fresh complete projection-equality proof still needs every other host guard;
  - `cached_own_box(scope, element)` and `CachedOwnBox`: cache-only own
    `display:none` admission for visual bounding/client rectangles;
  - `document_checkpoint(scope, native_document)` and opaque `DocumentCheckpoint`:
    conservative connected native-input identity for host solved-layout cache reuse;
  - `css_effect_lifecycle(scope, element)` and `CssEffectSnapshot`: trusted per-element
    CSS/Web Animations lifecycle inspection for native geometry (see below);
  - re-exports of `Tree`, `Handle`, `StylePolicy`, `zoom_value` and the snapshot types.
- `test_support` has 98 constants named after their files (for example
  `KEY_ORDER_PROBE_JS`), plus `FILES` and `frame_read_should_throw`. The files ship in
  the package; consumers reference the constants and never copy the files.

**Cache-only visual rectangles (#549).** `cached_own_box(scope, element)` returns
`CachedOwnBox::DisplayNone` only when a valid private computed-style snapshot
proves invariant own `display:none`. `Unknown` retains the embedder's normal
geometry path and errors. Cold/stale entries, animation, uncertain CSS groups,
foreign or detached ownership, shadow trees, `display:contents` and ancestor-only
hiding do not grant a proof. Capability metadata considers potentially applicable
declarations even inside currently inactive media/supports branches. The probe
does not evaluate media, recompute style, inspect animation lifecycle, call layout
providers or access guest getters. Use explicit microtask checkpoints for the
isolate and any attached context queue, and consume the result synchronously
without guest reentry. It permits empty bounding/client rectangles only, never
substitutes for used-size, client, offset, scroll or viewport metrics. The public
offline capture example and validation receipt are documented in
[`cached-own-box-0.8.7.md`](../../tools/release/cached-own-box-0.8.7.md).

**Connected-document checkpoints (#552).** `document_checkpoint(scope, native_document)`
returns an opaque `Some` token only for the exact native document and its live creation
realm under explicit microtask checkpoints. Compare fresh tokens to recognize audited
unrelated detached construction. `None` (including uncertain native shadow ownership, inert/retired
owners and unaccounted native versions) keeps ordinary full-version handling. Connected
attribute/text/child/form/custom-state mutations, global invalidation and storage
collection invalidate the token conservatively. Open and closed shadow trees use
native shadow-inclusive ownership; slot/name/light-DOM changes invalidate as connected
mutations. Detached construction remains unrelated even when a connected shadow root
exists. Malformed or nonreciprocal native shadow mappings never supply proof. It reads no guest properties, cascade,
resources or layout. The host must retain every CSSOM, live-state, composition,
resource, viewport and query-admission check. `Tree.version` remains the broad storage
revision: recapture normally and check that full version before every live layout;
a checkpoint never grants permission to read an outdated `LiveCapture`.

**Bare no-layout metrics and frames (#654).** `Element.clientWidth`,
`clientHeight`, `clientLeft`, `clientTop`, `scrollWidth` and `scrollHeight` are
readonly numeric zero getters when no layout host supplies their values. Their
descriptors remain configurable so turbo-surf can install real geometry. The
fallback `requestAnimationFrame` uses a 16 ms timer, a captured performance/Date
clock, synchronous callback validation and a window receiver. Existing host frame
providers remain authoritative. These fallbacks do not compute connected-page
layout or certify the older unrecorded animation crash.

**Native geometry and animations (#507).** With `host-internals`,
`css_effect_lifecycle(scope, element)` enters the wrapper's creation realm and native
owning document, then synchronizes only its underlying CSS cascade and style dependencies.
It reads private canonical animation records, including completed CSS animations no longer
returned by `getAnimations()`. It never calls page-overridable animation getters, flushes the
whole document, composes/interpolates effects, resolves transforms or invokes native layout.
There is no page JavaScript entry point. Normal Chrome animation behavior stays enabled.
Cancellation events constructed by inspection use its pinned private host-clock sample,
so runtime Date adapters and page replacements of Date/performance cannot intercept the
read. Ordinary event construction keeps its existing clock behavior.

The returned snapshot identifies the native document/element, declared names and canonical
effect identities, timing phases, play states, fill, contribution and script overrides.
`allows_underlying_geometry()` proves only that every declared animation has naturally
completed, is finite and non-filling, with no other indexed effects. Active/pending/paused,
infinite, filling, cancelled, replaced, retargeted or script-modified animations, missing
rules, unsupported timelines/composition and disabled CSS kinds retain strict guards.
`None` means unavailable/error/reentry, never an inactive-effect proof. Modified standard builtins/shared
prototypes, indexed prototype properties and promise-assimilation hooks also fail
closed before CSS synchronization can execute guest code. Inspect every element
whose geometry is captured; a target's proof says nothing about its ancestors or descendants.

The host must use explicit microtask checkpoints on the isolate and any separately
attached context queue. The API rejects the isolate's `Auto` policy and never checkpoints
microtasks itself; hosts creating custom queues must configure those queues as `Explicit`.
A snapshot is instantaneous and pins one canonical host-clock sample. Consume it in the same
synchronous native capture without guest JS reentry or advancing the host clock. Requery after
CSSOM/DOM edits, animation methods or frame tasks: private animation changes need not change
the DOM tree epoch. Do not persist these snapshots as a layout-cache permission. The host still
owns the frame clock/animation scheduler and must drive it normally; inspection neither
advances frames nor finishes/cancels animations on the caller's behalf.

**Install phases (turbo-dom#249).** Inside, an install has two parts. The engine bootstrap
(`bootstrap_engine`) does the tree-independent work: templates, natives and the engine
scripts (about 50 `run_engine_script` calls). The document attach (`attach_document`) does
the per-document work: parser scripts, declarative shadow roots, nonces, checkedness,
template contents and inline handlers. The attach runs no engine script. By default every
`install_*` call still runs the original interleaved install. Setting
`TURBO_DOM_ATTACH_PATH=1` makes each install bootstrap the empty shell and then attach the
parsed document.

**Startup snapshot install (turbo-dom#249, opt-in).** `snapshot_blob()` builds, once per
process and from the process's own V8, a startup snapshot whose default context is the
bootstrapped shell, plus the external reference table every isolate made from it needs
(`SnapshotBlob::create_params()`). The blob is never shipped: it is tied to the V8 build
and flags. `install_from_snapshot(html)` creates and owns an isolate from the blob,
rehydrates what the snapshot cannot carry (context slots, isolate keys, the live-range
registry, the window document's native state) and attaches the document. It returns a
`SnapshotWindow` (isolate + context). It runs no engine script, so per install it costs a
deserialization and a parse instead of a bootstrap. The existing `install*` functions are
unchanged. Embedder capabilities (activation host, timers, fonts, …) are registered on
the new context as after any install. Only the window document's wrapper is carried in
the blob: the build releases every other shell node wrapper and checks none is still
reachable. When the build fails (that check, a callback missing from the reference table,
a panic), a line is logged and `snapshot_blob()` / `install_from_snapshot` return `None`,
so the embedder keeps the normal install. Bootstrap options cannot apply to a snapshot
context: a test namespace, deferred key order, an embedder global template, or page script
run before the install. Embedders that use them keep the normal install.

Measured on darwin-arm64, release build, min / median of 30
(`cargo run --release -p turbo-dom-browser-env --example snapshot_install_cost`):

| | min | median |
|---|---|---|
| fresh isolate + `install_with_html` | 21.04 ms | 22.63 ms |
| `install_from_snapshot` (isolate included) | 4.99 ms | 5.38 ms |
| one-time `snapshot_blob()` build | 171 ms | |

An embedder that bakes its own startup context (turbo-test's framework layer) uses
`snapshot_blob_with(prelude)`: the blob's default context ran `prelude` alone (the
embedder's window-free contexts), and context `SNAPSHOT_WINDOW_CONTEXT` ran `prelude`, then
the engine bootstrap (`v8::Context::from_snapshot`). With `set_snapshot_install(true)`, an
install into a window context rehydrates instead of running the engine scripts; installs
into any other context are unchanged. The prelude must hand V8 no native callback.

`TURBO_DOM_SNAPSHOT_PATH=1` makes the test isolates come from the blob and routes every
install into a snapshot context through the same rehydrate + attach. Each such install
asserts that it ran 0 engine scripts. CI runs the whole suite on all three paths
(default, `TURBO_DOM_ATTACH_PATH`, `TURBO_DOM_SNAPSHOT_PATH`). Tests that configure the
bootstrap itself use a plain isolate on every path.

`tests/public_api.rs`, `tests/host_internals_api.rs` and `tests/test_support_api.rs` pin
every item that turbo-test and turbo-surf call, from outside the crate.

## Gates

- Line coverage **97.6%** floor in the `host-internals,test-support` configuration
  (blocking). This is a configured requirement, not a final-source coverage result.
  Corrected-tool final measurement remains pending; see the [coverage closeout
  status](../../docs/RELEASE-v0.8.12.md#coverage-closeout-status). Historical measurements
  are retained in docs/CONSOLIDATION.md "Coverage".
- CI `v8 + browser-env` job: tests in the default configuration and with
  `host-internals,test-support`, plus clippy with `-D warnings` (new warnings only).
  - Pull requests: linux x64/arm64 and windows x64, each with the default and simdutf V8
    archives.
  - Full manual pre-release CI and the release run add macOS arm64.
- The crate is lint-exempt by design (`#![allow(unused, clippy::all)]` in `src/lib.rs`).
- Browser-env is excluded from both complexity scans after build-breaking extractions
  were reverted (#490). The blocking cc ≤ 9 gates cover the other tracked Rust crates
  and the npm runtime (`src/`); they do not certify this binding.
- Native guards reachable by page-controlled values must throw, never abort. Examples:
  oversized strings raise `RangeError` (turbo-dom#183), and a terminated setup returns
  `SetupTerminated` (#184).

## Testing

```sh
# turbo-dom-v8 158 needs four SDK variables (RUSTY_V8_ARCHIVE + _SHA256,
# RUSTY_V8_SRC_BINDING_PATH + _SHA256); restore and print them with
# ../turbo-dom-v8/scripts/release_sdk_158.py (see the turbo-dom-v8 README), then export them.
cargo test -p turbo-dom-browser-env
cargo test -p turbo-dom-browser-env --features host-internals,test-support
TURBO_DOM_ATTACH_PATH=1 cargo test -p turbo-dom-browser-env --features host-internals,test-support   # split install path
TURBO_DOM_SNAPSHOT_PATH=1 cargo test -p turbo-dom-browser-env --features host-internals,test-support   # startup snapshot path
```

**Title scaling harness (offline).** The ignored `title_search_scaling` lib test
builds documents with 0, N/10 and N unrelated body rows, checks every title read
and write, and prints native DOM call counts and elapsed milliseconds. For example:

```sh
TITLE_ROWS=5000 TITLE_ITERATIONS=200 cargo test -p turbo-dom-browser-env --lib title_search_scaling -- --ignored --nocapture
```

The regular `title_search_stops_before_unrelated_body_content` regression compares
native call counts, so CI does not depend on wall-clock speed. Document-order,
namespace, insertion and mutation semantics have a separate regression.

**Chrome controls.** Every `src/*_chrome15x.json` file is Chrome's own result for the
probe beside it (`src/*_probe.js`, with cases in `src/*_cases.json`). Each was recorded
with an independently installed Chrome and is pinned to its probe by `probeSha256`.
Leaves that still differ from Chrome are pinned as known gaps, with both values and the
issue number. The collectors live in this crate's `scripts/`; run them from this crate's
directory:

| collector | records |
|---|---|
| `scripts/dom-lifecycle-chrome-control.mjs` | lifecycle probes (custom elements, adoption, templates, form collections, …) |
| `scripts/css-probe-chrome-control.mjs`, `scripts/css-live-chrome-control.mjs` | CSS/CSSOM probes; `css_live_chrome155.json` |
| `scripts/dom-implementation-chrome-control.mjs`, `scripts/xml-factory-elements-chrome-control.mjs` | `dom_implementation_chrome155.json`, `xml_factory_elements_chrome155.json` |
| `scripts/animations-chrome-control.mjs`, `scripts/select-element-chrome-control.mjs`, `scripts/typed-om-chrome-control.mjs` | probe + cases controls (`animations*`, `select_element*`/form pseudo-classes, `option_factory*` (`new Option()`, `HTMLOptionsCollection` definer), `typed_om*`) |
| `scripts/typed-om-registry.mjs` | `typed_om_registry_cases.json` and the production registry `typed_om_properties.json` (from Blink's json5 metadata + the registry control) |
| `scripts/view-transitions-chrome-control.mjs`, `scripts/shadow-html-chrome-control.mjs` | `view_transitions_chrome156.json`; shadow-root / HTML serialization / sanitizer controls |
| `scripts/invokers-chrome-control.mjs`, `scripts/editing-input-chrome-control.mjs`, `scripts/trusted-input-chrome-control.mjs` | invokers/popover, editing, pointer and other trusted-input controls; `canvas_style_chrome156.json` (2D context `fillStyle` / `strokeStyle` / `shadowColor`, `currentcolor`), `canvas_state_chrome156.json` (2D context `save()` / `restore()` drawing-state stack); the edge probes of `edge_probes_tests.rs` (`shadow_slots_edges`, `dom_mutation_validity`, `selector_edges`, `sanitizer_edges`, `document_edges`, `receivers_edges`) |
| `scripts/image-srcset-chrome-control.mjs` | `html_image_srcset_chrome156.json` (Playwright, DPR 1 / 2, local image server; cases from `scripts/make-image-srcset-cases.py`) |
| `scripts/xml-documents-chrome-control.mjs` | `xml_documents_chrome156.json` (XML documents, `<parsererror>`, CDATA sections, `XMLSerializer`; Playwright with `--chrome` the frozen headless shell) |
| `scripts/document-legacy-chrome-control.mjs` | `document_legacy_chrome156.json` (loopback HTTP/HTTPS cases); `document_domain_chrome156.json` (shared `document.domain` across top / about:blank / srcdoc, recorded with the frozen headless shell via `TURBO_SURF_CHROME_PATH`) |
| `scripts/trusted-types-control/` | Trusted Types controls (`trusted_types*_chrome155.json`); `cdp-connection.mjs` is shared with the document-legacy collector |

The `--runner` collectors drive turbo-surf's `harness/detection/chrome-cdp-trace.mjs`.
Pass its absolute path. A refreshed control changes the oracle, so commit it together
with the probe change that needed it.

Local SVG path/rect/circle/ellipse/line/polyline/polygon math is built in: length,
point, bounds and fill/stroke queries use native bounded geometry. See the
[geometry contract](../../docs/SVG-GEOMETRY.md) for coordinate scope, approximation
and remaining text/group/transform gaps.

Layout-dependent reads belong to the embedder: this crate lays nothing out.
turbo-surf answers them with turbo-dom-layout, whose tests use fixture fonts. The one
exception is canvas `measureText`, which measures with turbo-dom-layout's text stack
(a dependency since 0.7.0) against the fonts the host passes to `set_canvas_fonts`.

## ImageData and canvas pixels

`ImageData` supports dimension allocation and borrowed `Uint8ClampedArray` / `Float16Array`
views, including inferred height, `colorSpace` and `pixelFormat` settings. Its internal
brand follows genuine objects across V8 realms; forged receivers, shared/resizable
views and detached buffers are rejected. The Chromium control is
`src/image_data_chrome156.json`, generated by `scripts/image-data-chrome-control.mjs`.

Canvas `createImageData` returns genuine instances. RGBA8/sRGB `putImageData` records an
immutable pixel snapshot and dirty rectangle for native raster replay; readback of those
uploads preserves clipping and premultiplied-alpha quantization. Private readback storage
is bounded by canvas area, including dirty updates after the host drains upload logs.
A full-canvas upload replaces earlier upload-only log entries; mixed drawing/path logs
remain available for host replay. Other bare-binding paint
readback remains the existing op-log approximation unless the host supplies a raster
backend. Canvas pixel conversion for display-P3 and float16 currently throws
`NotSupportedError`; constructing and inspecting those ImageData formats is supported.
Canvas `width` / `height` reflect their null-namespace content attributes (300 x 150
by default). Setting a dimension, including its current value, or changing/removing an
existing dimension attribute resets the 2D drawing state, path log and bitmap. Missing
attribute removals and unrelated namespaces preserve them. Native attribute and Attr-node
mutation routes notify an engine-private reset callback synchronously.

Embedders obtain `canvasHost` from the document's private `get_interface_record`:
`readContext(canvas)`, `readCanvas(context)`, `snapshotJSON(context)` and `size(canvas)`.
These read canonical records and native dimensions, ignoring overwritten diagnostic
`__ctx2d`, `_ops`, `canvas`, `width` or `height` properties. Unknown or foreign-document
objects return `null`; snapshots are nondraining JSON. The seam is never a guest global
or a document property.

For host-published nonresponsive HTML images, changing the null-namespace `src`
invalidates source pixels and pending `decode()` promises synchronously. Pending
replacement keeps the previous natural size/currentSrc but cannot seed a pattern;
empty or removed src clears the size. Reassigning the loaded current URL and
namespaced attributes preserve pixels. Saved patterns retain immutable pixels.
Native attribute, Attr-value and Attr-replacement writes use the image creator's
private service across realms. Loading/completion, responsive source changes,
network/SVG decoding and responsive load/error events remain host-owned; this
lifecycle hook does not fabricate image bytes. Chrome 158 controls are in
`src/image_source_lifecycle_chrome158.json`.

HTML images also load a bounded `data:image/png` profile from real native-decoded
bytes: RGB8/RGBA8/gray-alpha8, gray1/2/4/8 and indexed1/2/4/8,
including partial alpha. Gray16 and gray-alpha16 also work when the 16-bit alpha
is exactly 0 or 65535; gray samples use Chrome's high-byte stripping. Supported
chunks are IHDR/PLTE/IDAT/IEND/sRGB/tRNS. Both noninterlaced and Adam7 forms work.
Indexed images require a full 2^bit-depth palette, so every index is defined;
short alpha tables leave the other palette entries opaque. Gray transparency
keys are checked against the source bit depth; RGB8 keys match all three channels.
Limits are 8 MiB serialized URL, 6 MiB PNG payload, 8192 per axis and 1,048,576 pixels
(4 MiB RGBA). CRCs are checked before decoding. Short palettes,
RGB16/RGBA16, partial 16-bit alpha, 16-bit transparency keys, animation and
other color/metadata chunks reject with `NotSupportedError`;
malformed admitted PNGs reject with `EncodingError`. Rejected sources publish no pixels.
Percent/base64 data URLs and URL fragments are supported. Data source pixels inherit the
owner document's origin; adoption or a changed source cancels the old request before
it can publish bytes. Host-published image state overrides pending builtin work.

The host must capture its task driver with `capture_popover_scheduler` before loading;
this also starts initial parsed inline PNGs. Completion runs in a microtask, followed
by a trusted load/error task and decode promise settlement. No driver rejects with
`NotSupportedError`. Native src/Attr writes and insertion hooks start loads without
reading source properties. This includes innerHTML/outerHTML/insertAdjacentHTML,
Range fragments and shadow roots, connected or detached. Template/inert documents
stay idle; adopting or inserting their images into an active owner starts the load.
Hooks walk native nodes and retain image identities across reentrant mutation consumers.
Host-published state still overrides builtin requests. Incremental document.write/parser
streams, detached clones before insertion and fresh-element cache-hit timing are not
covered by this discovery contract. Network fetch, responsive requests, SVG/other image formats,
full decoding profiles and direct PNG-to-VideoFrame format conversion remain unsupported.
Chrome 158 load order, pattern/ImageBitmap pixels and source-cancel controls are in
`src/image_png_chrome158.json`. Dense PNG and ImageBitmap pattern controls cover every
8-bit alpha/channel pair in `src/image_png_alpha_chrome158.json`. Raster replay still
rejects unproved large-readback half ties; enabling alpha source bytes does not widen
that raster contract. Grayscale alpha/channel pairs, transparency keys and sRGB
markers have separate controls in `src/image_png_gray_chrome158.json`. Full palettes,
all palette alpha/channel pairs, packed rows/padding and every low-bit gray
transparency key are covered in `src/image_png_palette_chrome158.json`. Exhaustive
16-bit gray channels and binary alpha are covered in `src/image_png_16_chrome158.json`.
That control also records unsupported RGB16 paths: direct image and ImageBitmap
conversion differ, so those sources remain blocked. Adam7 pass-boundary dimensions
across every admitted color/bit-depth form are checked in
`src/image_png_interlace_chrome158.json`. The strict decoder rejects truncated pass
streams without publishing partial pixels, even where Chrome accepts a partial frame.
RGB8 transparency keys, channel near misses and Adam7 forms have exact controls in
`src/image_png_rgb_key_chrome158.json`. Cold insertion timing, inert/template activation,
removal and src replacement are pinned in `src/image_png_insertion_chrome158.json`.

`createImageBitmap` creates genuine private-branded `ImageBitmap` objects from
proved RGBA8/sRGB ImageData, canvas and host-published sources. The bounded path
preserves straight alpha (including partial alpha) and supports integer crops (including negative sizes and
transparent padding), `flipY`, copying and `close()`. `pixelated` resize supports
crop and output dimensions through 64 pixels per axis, with inferred aspect
ratios rounded up. Nearest sampling follows Chrome's float-scale inversion and
boundary bias. Larger resizes and other resize filters reject explicitly. Dimensions become zero on
close; prior patterns keep their copied pixels. Output is capped at 4 MiB.
Unproved origins/pixels, unsupported resize and non-default
premultiplication/color conversion reject with `NotSupportedError`. The raster
backend resolves exact readback half ties below 4096 output pixels and
for power-of-two byte alphas in larger readbacks. Other ambiguous large ties
remain rejected; source alpha support does not claim that conversion path is repaired. This does not
provide Blob/image/video decoding, bitmap transfer or structured-clone support.

`OffscreenCanvas` owns a private HTML-canvas backing and exposes its bounded 2D
context as `OffscreenCanvasRenderingContext2D`. Source patterns, bitmap creation,
integer-rectangle/upload pixels, dimension resets and `transferToImageBitmap()`
use genuine private brands and copied bytes. Transfer clears pixels while keeping
drawing state and old pattern/bitmap snapshots. Unknown drawing and locked draw
logs reject transfer before clearing. Foreign-realm methods keep the source's
context/bitmap realm; replay still requires verified origin equality.
Only default RGBA8/sRGB 2D settings are supported. Other renderers return `null`;
public `getImageData` readback, encoding and complete offscreen 2D surface parity
remain unsupported. `HTMLCanvasElement.transferControlToOffscreen()` links the
original placeholder to the offscreen backing store and checks existing-context
and repeated-transfer guards. A host render step can obtain due owned VideoFrames
from capture tracks; the host supplies paint scheduling and proved pixels. Direct
context-free offscreen transfer requires the documented serializer seam. Worker
transfer and arbitrary clone graphs remain unsupported. See the
[canvas capture contract](../../docs/dom-conformance/canvas-capture.md). Dimensions above 2,147,483,647
reject explicitly; source/transfer pixels retain the 4 MiB limit.

`VideoFrame` supports copied full-frame packed RGBA/BGRA buffers, existing owned
frames, opaque/transparent canvas/OffscreenCanvas pixels and ImageBitmaps with proved storage
formats (including transferred Offscreen bitmaps). It exposes timestamp/duration,
readonly bounds and default RGB `VideoColorSpace` metadata. `clone()`, `close()`,
`allocationSize()` and contiguous RGBA/BGRA `copyTo()` use private records; closing
invalidates current pixels while old patterns and clones retain their snapshots.
Copy planes are stored separately from pattern pixels so bitmap premultiplication
and RGBA/BGRA conversion match Chrome. Buffer offsets, source changes during coercion and cross-document origins are
checked before publication. Direct Offscreen sources require an initialized 2D
context and positive dimensions; frames retain old pixels after resize or transfer. Raw frames preserve partial alpha. Image-source capture and cross-format copy
support partial alpha below 4096 pixels; larger unproved conversions reject.
Same-format raw copying keeps its original bytes. Generation checks prevent
stale copy planes from surviving host invalidation or republishing. The 4 MiB
pixel cap remains.
YUV/other packed formats, custom planes/rectangles, display resize, rotation,
non-default color conversion, shared buffers, structured transfer and
decode-backed image/video sources remain
unsupported. Those paths reject explicitly rather than infer bytes or format.

`canvasHost.setImageSourceState(source, state)` is a **trusted host** lifecycle seam.
It accepts `image-bitmap`, `detached-image-bitmap`, `offscreen-canvas`,
`empty-offscreen-canvas`, `video-frame`, `closed-video-frame`, `svg-image`,
`loading-svg-image`, `broken-svg-image`, `video` and `empty-video`. The host must register only genuine
objects it owns and update state when the source loads, closes or resizes. SVG
states require a genuine SVG `<image>`; video states require a genuine HTML
`<video>`. Unknown states and impostors are refused. The private brand survives closure. A ready bitmap, offscreen canvas,
video frame, SVG image, host-ready HTML video or ready HTML image can receive copied RGBA8/sRGB bytes through
`setImageSourcePixels(source, width, height, bytes)`, with a 4 MiB limit. Every
state update clears the source's published bytes; publish pixels after the ready
state. Video `src` changes, `srcObject` changes and `load()` invalidate published
frames synchronously. An `empty-video` pattern is transparent; a `video` without
published pixels remains unproved and fails host snapshot. The video states cover
canvas source pixels only: they do not supply a decoder, media readiness,
playback, video dimensions or frame callback delivery. Existing patterns retain their
creation-time snapshot. The host owns
origin-clean checks and source lifetime; neither is inferred from this seam. A trusted host
may call `setDocumentOrigin` once with its verified serialized tuple origin, or `"null"`
for an opaque origin. The binding also checks the V8 context token, freezes the result,
and permits cross-document pixel replay only for equal verified tuples. Without host
initialization, replay is restricted to the same document. The binding does not load SVG
images on its own: without host state they remain unready. `createPattern` state
and brand checks alone do not provide pattern pixel replay or raster parity.

For `CanvasPattern` backed by a blank, RGBA8 `putImageData`-only canvas, or
a canvas whose private proof contains only opaque integer `fillRect` draws,
the host draw log carries `__canvasPattern` records with an immutable source
snapshot, repetition, transform, smoothing and smoothing quality at each draw.
Only the style used by a draw carries pattern bytes; path and state commands do not.
Sources are capped at 4 MiB
of RGBA and a host log snapshot at 16 MiB of pattern data. Built-in rectangle
source replay admits at most 1024 draws and 16,777,216 touched pixels per snapshot.
It uses the private proof, so changes to the public draw log cannot forge source bytes.
A trusted host may install
`rasterPatternSource` and consume `rasterProofJSON`: this private proof admits only
bounded opaque solid integer rectangles with default alpha, composite, shadow and
filter state. Any unproven draw or state command disables that fallback until reset.
Other drawings, and image types without trusted pixel providers, fail host snapshot
with `NotSupportedError` instead of silently replaying the previous color.
The raster crate replays a bounded integer-translation subset of this format; other
pattern transforms return an error. The transfer format alone does not establish general
raster or pixel parity.

`restoreJSON(canvas, text)` accepts one complete, unpositioned RGBA8/sRGB
`putImageData` seed matching the canvas's native dimensions. A host must flatten old
render operations into that bitmap first. Validation and pixel allocation complete
before commit; failure preserves the prior context, pixels and draw log. A successful
restore preserves an existing 2D context's identity while resetting drawing defaults,
paths and the save stack. It transfers neither earlier transforms nor JavaScript state.
Zero-area / over-budget seeds are rejected (268,435,456 pixels and 256M JSON code units plus a fixed 1 KiB envelope allowance);
foreign or unknown canvases return `null`.

Bare-binding readback snapshots reject Proxy/accessor-backed draw records and use
prototype-free copies, so guest serialization hooks are never invoked implicitly.
Constructor support alone does not establish complete animation-player support.

## Links

[turbo-dom](../turbo-dom/README.md) · [turbo-dom-v8](../turbo-dom-v8/README.md) ·
[docs/live-css-host.md](docs/live-css-host.md) · [src/xpath_provider/README.md](src/xpath_provider/README.md) ·
[CHANGELOG](../../CHANGELOG.md)

License: MIT.

### Replacing a live document's contents

`replace_document_content(scope, document, utf16)` is an additive host handoff for
`Page.setContent`. It preserves the existing Window, document wrapper, detached
old nodes, document listeners, URL, compatibility mode and installed host policies.
It synchronously parses and replaces the document's children, then returns script
nodes in parser order. Parser scripts do not execute inside the call. Custom-element
constructors and reactions run synchronously through the normal insertion path
after the replacement content is attached; they can observe and mutate that
content. Their execution is distinct from the host loader completion signal.
Scripts created by those reactions retain their dynamic admission state and are
not returned as newly parsed work; a host-admitted script is never reset.

```rust,ignore
let scripts = replace_document_content(scope, document, &html.encode_utf16().collect::<Vec<_>>())?;
for node in scripts {
    if let Some(script) = prepare_script(scope, node) {
        // Apply the same CSP checks and module/external/inline scheduling as
        // the initial document load, including parser-blocking order.
        page_loader.enqueue(script);
    }
}
// Resolve setContent only when page_loader reaches the requested load state.
```

The call's return means DOM replacement has completed, not that resources have
loaded. The embedder must invalidate its layout/resource captures, update its
ready-state tracking, execute admitted scripts through its existing loader, and
emit DOMContentLoaded/load as that loader completes. `prepare_script` retains its
one-shot admission semantics, parser-inserted flags, UTF-16 source, nonce and
external/module metadata. Inline-handler authorization stays installed and is
applied to the new attributes. Host script policy still belongs to the loader.

This host API preserves compatibility mode and document listeners. Guest
`document.open/write/writeln/close` is a separate incremental parser path in
0.8.10: it resets the stream, preserves emitted node identity across writes,
handles nested parser writes and updates readiness through the stream lifecycle.
The three-argument window-opening `document.open` overload throws
`NotSupportedError`. The bounded stream controls are not a full network-loader
implementation. Hosts should call `replace_document_content` directly for their
content-replacement operation and thread the returned scripts into their
parser/CSP/resource scheduler. Its return alone cannot satisfy a load-state wait.

With `host-internals`, embedders can register
`set_hyperlink_activation_handler` for canonical uncanceled primary hyperlink
click defaults and read `hyperlink_activation_handled` after dispatch to prevent
a duplicate driver default. Navigation/download/CSP/sandbox admission remains
host policy, including denied and noopener-null requests. See
[AUXILIARY-CONTEXTS.md](AUXILIARY-CONTEXTS.md#guest-hyperlink-activation).

With `host-internals`, `NamedMutationResult` lets host setter callbacks report
success through the actual typed `ReturnValue` selected by V8. Generic callbacks
can satisfy the default void return slot and the native SDK Boolean slot without
casting their callback frames or guessing the ABI from an engine version. Native
SDK compilation, linking and runtime validation remain separate requirements.

### Opt-in FormData host

`browser_env::install_form_data_host` installs an entry-owning `FormData`
constructor over the native form-entry transaction and `formdata` event. It
requires three trusted callbacks from a real Blob/File host in the same realm:
`is_blob(value)`, `to_file(blob, filename, provided)`, and
`snapshot_file(value)`. The last returns the host's private
`{kind: "file", value, name}` record for a genuine File or null otherwise.
`to_file` must preserve a File when no filename is supplied and create a real
File with the requested name for other Blob cases. The embedder must install its
File constructor and call `capture_file_host` before page script. The FormData
host does not supply or emulate Blob, File, bytes, or streams; do not install it
without a genuine provider. It does not replace an existing FormData constructor.
The constructor is a JavaScript implementation; complete browser interface and
File interoperability parity have not yet been established.

This is opt-in. The standalone WPT probes do not yet install a real Blob/File
provider, so this API alone does not turn their FormData results into passes.

`install_blob_file_form_data_host` is an experimental, opt-in byte-backed
provider for standalone hosts. It owns Blob and File bytes and metadata, binds
those files to native input selections and FormData, and shares private brands
across realms in one isolate. Its File API is incomplete: Blob streaming and
full Web IDL behavior are not established. Install it only before page code and
only where that limited API is acceptable. For startup snapshots, install this
host after restoring the context; serializing an already installed host is not
supported. The classic WPT probe enables this
provider only when `TURBO_DOM_WPT_EXPERIMENTAL_FILE_HOST` is set; results under
that switch are experimental and do not establish full File API conformance.

## Trusted touch input

`browser_env::host_touch(scope, document, phase, points, activate, focus)`
delivers changed contacts for a single physical document. The embedder must
activate the isolate, enter the current frame context and supply hit-tested
light-DOM elements. Keep a contact's identifier stable until End or Cancel.
Use at most ten live contacts. Supply frame-local CSS pixel client and page
coordinates, screen coordinates, radii, pressure, and recognized tap count.
Set `internal_hit` on Start only when the hit is a user-agent control part such
as a text editor. Its exposed host receives retargeted events while the internal
part holds implicit capture.

Use `TouchPhase::Start`, `Move`, `End` or `Cancel` with a slice of `TouchPoint`.
The host owns gesture recognition, coordinate adjustment and scrolling.
A Move is a recognized manipulation and suppresses tap compatibility. Cancel
when scrolling takes the gesture. The Chrome profile splits simultaneous
down/up changes by contact as observed through Chrome 158 CDP. Spec mode
groups changes within a tick by target.

Both host hooks take a scope and a V8 object. On End, `activate` receives
the document before events. Grant host activation and call
`notify_user_activation` once. After an uncanceled compatibility mousedown,
`focus` receives the hit element. Use the host's normal focus policy and a
captured focus intrinsic. Never look up guest-replaced methods.

`TouchResult` reports pointer IDs in submitted order, whether a touch event
was prevented, and whether a click was sent. Invalid batches fail before
events. `TouchError::Interrupted` abandons the current device contacts if
delivery becomes unsafe. Retire a context with `host_internals::retire_context`
when its frame is removed or navigates. Stop routing its input at that point.

A light-DOM touch may explicitly capture the pointer on a connected shadow
descendant. Starting or hit-testing a touch directly inside a shadow tree is
unsupported until TouchLists can be retargeted per listener. The host still
owns modal hit testing, cross-frame coordinates, physical device routing,
tap timing, movement thresholds and UA gesture adjustment.

Use `browser_env::host_touch_with_policy(scope, document, phase, points,
activate, focus, &policy)` for a live renderer. Implement both methods of
`browser_env::TouchPolicy` in the active physical frame. The callbacks run
synchronously with no native tree or device borrow held.

- `pointer_default` receives the actual pointerdown or pointerup event after
  dispatch. Use the hit and client coordinates to identify a modal backdrop,
  then call `light_dismiss(scope, event, backdrop)`.
- `compatibility_hit` resolves the current light-DOM element at the frame's
  client coordinates before hover, mouse press and mouse release. Return
  `Ok(None)` to suppress the remaining compatibility events. This leaves
  `touch_prevented` unchanged. Return `Err(TouchError::Interrupted)` from
  either hook if delivery can no longer continue safely.

The initial hit must exclude inert subtrees. A native modal dialog escapes
inertness inherited from outside the dialog, but its own inert attribute
and inert descendants still count. Recheck the top layer and backing hit
after guest callbacks. The driver checks live HTML
disabled state before each mouse button event and click. A descendant can
receive those events up to the disabled control boundary. A release over
another element clicks the nearest common ancestor of the press and release
targets if both remain connected. As in Chrome, a boundary listener may
detach the current target without changing the event already being delivered.
When press and release share a target, removing it in mouseup still sends
that element a click. Plain `host_touch` uses the supplied hit
without another layout query. It can drop stale compatibility hits but
cannot locate a newly exposed element or dismiss a backdrop by itself.
