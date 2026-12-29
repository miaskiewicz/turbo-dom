# DOM conformance policy

Choose the DOM Standard or a recorded Chrome profile for the registered proven
differences in [`deviations.json`](../harness/dom-wpt/deviations.json).
The default is `chrome` with `chromeVersion: 'latest'`: the latest supported
profile recorded in this build, currently major 158 pinned to 158.0.8127.88.
Selection does not inspect installed browsers or consult the network. These modes cover the registered differences;
neither name promises full DOM conformance or complete Chrome emulation.

## npm runtime

```js
import { createEnvironment } from '@miaskiewicz/turbo-dom/runtime';
const env = createEnvironment('<body>', { domConformance: 'spec' });
const compatible = createEnvironment('<body>', { domConformance: 'chrome-158' });
```

Use `domConformance: 'chrome'` (or omit it) with `chromeVersion: 158` to pin the
supported major, or `'latest'` to select this build's latest recorded profile.
The existing `domConformance: 'chrome-158'` shorthand stays pinned to 158, and
`'spec'` remains unchanged. `chromeVersion` is rejected alongside either shorthand
or spec. Unsupported versions, including 159, fail before parsing or parser selection.
There is no fallback to 158 for a request for 159.

```js
const latest = createEnvironment('<body>');
const pinned = createEnvironment('<body>', { domConformance: 'chrome', chromeVersion: 158 });
console.log(latest.conformance); // frozen resolved metadata; id: 'chrome-158'
```

`resolveDomConformance(mode?, chromeVersion?)`, `LATEST_SUPPORTED_CHROME_VERSION`,
and frozen `SUPPORTED_CHROME_VERSIONS` are exported from the runtime entry point.
Metadata includes the canonical ID, selected major, recorded full version, and
baseline major. `installGlobals`, Jest, and Vitest pass both selection options
through to the runtime. Later changes to the options object cannot change an environment. A private WeakMap holds
policy per document. Concurrent environments do not change one another.
`reset()` retains policy. Document clones, template owner documents,
`implementation.createDocument()`/`createHTMLDocument()`,
`new env.window.Document()`/`HTMLDocument()`, and that window's `DOMParser`
inherit it. Runtime-owned EventTarget, Window, controller signals, AbortSignal
static-factory results, and MessagePort instances use their environment's policy.
Direct module-level constructors keep the compatibility default. Adopted nodes use their new owner document's policy. Guest properties
such as `ownerDocument` and `__domConformance` cannot choose a policy.

Policy is assigned before parser inflation, including XHTML template owner
documents. Materialized nested template contents receive the destination's inert
owner document on adoption; creation origin stays unchanged. Signal wrappers keep
genuine native backing, exact native Request cancellation reasons, and isolated,
freezable constructors. Native host objects created outside this runtime retain
their host's behavior.

The fresh [scope control](../test/fixtures/dom-conformance-scope-chrome158.json)
records all seven runtime target kinds in pinned Chrome and warm/nested template
owner transitions. Its [probe](../test/fixtures/dom-conformance-scope-probe.js) and
[collector](../scripts/dom-conformance-scope-chrome-control.mjs) are hashed in the
control; recording verifies the exact Chrome executable and source hashes.

The compatibility policy also closes prior npm gaps for these pinned cases:
XML PI target validation, the historical DOMError interface, Attr prefix/slot
identity, qualified attribute lookup, and foreign attribute selector casing.
This preserves existing demonstrated Chrome behavior while making those paths
match the same pinned control as browser-env.

## Rust browser-env

```rust
use turbo_dom_browser_env::browser_env::{self, DomConformance};
browser_env::set_dom_conformance(scope, DomConformance::Spec);
browser_env::install_with_html(scope, "<body>");
```

Omitted policy selects the latest recorded supported Chrome profile. The public
`DomConformance` enum keeps exactly its existing `Chrome158` and `Spec` variants,
so exhaustive matches keep compiling. Both old calls stay valid.

```rust
use turbo_dom_browser_env::browser_env::{self, ChromeProfile, DomConformance};
let profile = ChromeProfile::for_version(158)?; // 159 returns an error
browser_env::set_dom_conformance(scope, DomConformance::chrome(profile));
assert_eq!(browser_env::dom_conformance(scope).chrome_profile(), Some(profile));
```

`ChromeProfile::latest()` and `DomConformance::chrome_latest()` select the build's
recorded default. `ChromeProfile` exposes its major, canonical ID, recorded full
version and baseline major. No unsupported profile can be constructed through
this API. This trusted host setting lives in a
typed V8 context slot, with no global/thread-local mode and no page-visible knob.
Set it before installing/running guest code. Use the existing
`install_independent_html` API for simultaneous documents in different contexts
of one isolate. Contexts and isolates keep separate policy slots.

The callback reads policy at runtime instead of freezing it into the snapshot.
Prebootstrapped snapshot contexts work. Resets/reinstalls and inert document
factories retain policy. Calling the host setter again updates existing Trees
owned by that context, clears mode-sensitive PI parse results, invalidates
selector/style generations, and hides/restores the historical DOMError global.

Real iframe contexts inherit their actual owning document's policy before
bootstrap and guest init scripts. Nested frames and replacement frame contexts
use the same rule, including cross-context adoption. Borrowing another realm's
getter or forging page properties cannot select the policy. Existing child
contexts keep their own policy if the parent host changes its setting later.

Host-managed staged nested contexts, new popups, and navigation replacements
inherit the creator/previous context's policy at admission, before deferred init
scripts. An explicit host setting on the target takes precedence. Selecting an
existing named popup preserves its policy. Unrelated new contexts keep the
compatibility default, even when created while a spec context is active.

## Native Tree

```rust
use turbo_dom::rtdom::{DomConformance, Tree};
let mut tree = Tree::parse("<svg viewBox='x'></svg>");
tree.set_dom_conformance(DomConformance::Spec);
assert!(tree.query_selector("[viewbox]").is_none());
```

The shared enum is available from `rtdom` and browser-env. Tree policy controls
qualified attribute operations, replacement slot names, PI pseudo-attribute
parsing/order, and foreign selector names. Each Tree owns its mode. A mode
change invalidates query/style caches and keys cached PI parses by mode. The
low-level Tree creation API remains unchecked; Web IDL coercion, exception,
listener, Range, and global-interface behavior belong to the browser bindings.

## Registered behavior

The table applies to npm and browser-env except the explicitly runtime-specific rows. Chrome results come from the unchanged
pinned controls linked in the registry. Native Tree tests cover core behavior;
the shared binding probe covers both runtimes and concurrent modes.

| Registered IDs | `spec` | `chrome-158` |
| --- | --- | --- |
| `pi-replacement-character`, `pi-emoji-target`, `pi-upper-plane-target` | Accept valid XML names | Reject the exact pinned names |
| `pi-feminine-target`, `pi-feminine-continuation`, `pi-masculine-start`, `pi-masculine-continuation` | Reject non-XML ordinal names | Accept the pinned ordinal names |
| `pi-legacy-connector`, `pi-legacy-modifier`, `pi-legacy-hebrew-mark`, `pi-legacy-devanagari-mark`, `pi-legacy-enclosing-mark`, `pi-legacy-letter-number`, `pi-legacy-compatibility` | Accept valid XML names | Reject the exact pinned names |
| `htmlcollection-id-priority` | First ID or HTML name in tree order | Any matching ID wins |
| `htmlcollection-inherited-name-write` | Derived receiver may create its own named property | Visible supported name blocks that write |
| `standalone-eventtarget-order` | Capture before noncapture at target | Registration order |
| `pi-toggle-return` | Boolean add/retain/remove result | Undefined |
| `pi-attribute-range` | Apply CharacterData boundary updates | Retain offsets after attribute writes |
| `pi-attribute-trailing-markup` | Reject malformed pseudo-attribute data | Retain attributes before raw terminator |
| `pi-attribute-reparse-order` | Source order | Pinned Blink bucket order |
| `tokenlist-empty-update` (npm only) | Keep absent attribute absent for empty token set | Write empty attribute and emit mutation |
| [`touch-contact-batch`](dom-conformance/touch-contact-batch.md) (native and npm) | Group simultaneous touch changes by target | Split down and up by contact as observed through Chrome CDP |
| `legacy-domerror` | Interface absent | Pinned constructible interface present |
| `attribute-node-prefix` | Replacement Attr name becomes element slot name | Preserve element slot name independently of Attr name |
| `attribute-null-namespace-priority` | First matching qualified name | Null namespace match wins |
| `foreign-attribute-selector-case` | Foreign attribute names exact | ASCII-insensitive in HTML documents; XML exact |
| `event-listener-noncallable-operation` (native and npm) | Report callback-realm TypeError | Skip non-callable handleEvent |
| `legacy-document-xml-properties` (native and npm) | Omit xmlEncoding, xmlStandalone, xmlVersion | Retain measured legacy properties |
| `dom-selector-sensitive-flag` (native and npm) | Admit s/S in DOM attribute selectors | Reject direct s/S syntax |
| `create-document-qualified-name` (native and npm) | Keep full remainder after first colon | Truncate after second name part |
| `xml-document-clone-base` (native and npm) | Retain effective XML clone base override | Drop shallow XHTML clone override |

The [bounded npm listener proof](evidence/dom-conformance-v0.8.11/npm-handleevent-errors/README.md)
adds private creation-owner policy and an exact owned-global WPT route. Its
non-configurable declaration requires terminal dedicated-process disposal with
parent-observed successful exit; it is not reported as restored. The earlier
[hash-bound Rust proof](evidence/dom-conformance-v0.8.11/rust-listener-errors/README.md)
is a historical native-only milestone and remains unchanged. This follow-up does
not retroactively expand that packet or certify general cross-realm callbacks.

## Limits and release validation

This switch does not remove other conformance gaps. In particular, npm's existing
XMLSerializer namespace-fixup gap remains: an extra XML attribute-control surface
may omit generated namespace declarations. Tests compare that surface's lookup
metadata separately and retain the complete pinned foreign-selector surface.
This is outside the registered prefix/priority decisions selected by the mode.

WPT deviation suppression is unchanged. Harness runs must explicitly select and
report their policy; compatibility evidence must not be presented as a spec run.
Release adapter validation and the release checklist remain separate gates.

## Profile extension and WPT tooling

Each recorded profile resolves an immutable baseline plus only its proven
per-decision overrides. Current Chrome 158 and spec callers pass the same pinned
controls. PI target exceptions, PI parsing/order/range/toggle behavior, collection
lookup, event dispatch, DOMError, Attr rules and foreign selectors read those
resolved decisions. No 159 profile or hypothetical override is registered.
Adding support requires pinned controls, reviewed overrides, type/API updates and
cross-runtime tests in a compatible release. The v0.8.11 Rust enum intentionally
represents only its existing158/spec choices; future major profiles also require
a compatible mode representation and mapping. Adding a registry row or changing
a version label alone cannot activate an unimplemented profile.

WPT battery flags accept `--dom-conformance chrome --chrome-version 158` (or
`latest`). Direct native probes and trusted worker helpers also accept
`TURBO_DOM_WPT_CONFORMANCE=chrome` with `TURBO_DOM_WPT_CHROME_VERSION=158` or
`latest`. Existing `chrome-158` and `spec` transport still works. Selection resolves
before guest setup, and receipts always contain the canonical `chrome-158` or
`spec` ID. The battery passes its captured canonical selection to workers and
clears the redundant version environment option. Unknown versions fail before
execution. Chrome comparison still requires the matching pinned Chrome 158 oracle;
no 159 score can be produced from 158 evidence.

The npm legacy HTML constructor path also records two direct differences:
`htmlconstructor-active-registry` chooses the current HTML active constructor
registry in spec mode; `htmlconstructor-prototype-order` rejects a wrong built-in
interface before reading its prototype. Chrome158 keeps its recorded registry
and prototype-read behavior. These are npm-only; no native Rust implementation
is claimed. See the [exact constructor controls](evidence/dom-conformance-v0.8.11/npm-legacy-clone/constructor-contract/README.md).

The native DOM sensitive-attribute flag decision does not change the low-level Tree `_checked` selector helpers. Those helpers retain their fixed Chrome grammar, including rejection of s/S flags, even on a spec Tree. Browser DOM selector methods use the private Tree mode. CSSOM grammar is unchanged.

The optional npm native HTMLCollection prototype records `htmlcollection-native-mutation-quirks`: quiet readonly Reflect results, indexed writes through another receiver, and hidden supported-name definitions use the exact Chrome158 control in compatibility mode and current Web IDL in spec mode. The supported Node26.11/macOS-arm64 native backend implements both profiles (auto when a native parser and matching payload are present, or explicit native). The JS/WASM HTMLCollection fallback also applies this decision in spec mode for readonly indexed writes and named definitions. Chrome compatibility cannot reproduce quiet acceptance plus throwing syntax in a JS Proxy; that fallback gap remains explicit. NodeList, NamedNodeMap and native Rust behavior are unchanged. See [bounded native collection scope](evidence/dom-conformance-v0.8.11/npm-native-collections/README.md).

`document-replace-all-validity` validates the replacement tree in `spec`; `chrome-158` keeps the pinned Chrome rejection while an old root and doctype exist. See [the control](dom-conformance/document-replace-all-validity.md).

`pi-constructor` exposes the ProcessingInstruction constructor with one required
target in npm `spec` mode. The npm `chrome-158` profile keeps the pinned illegal
constructor with zero arity. See [the control](dom-conformance/pi-constructor.md).

### Canvas sizing and media tracks

`canvas-placeholder-size` and `canvas-track-resize` control intrinsic
placeholder dimensions and the size reported by a captured video track.
See the [Chrome and WPT controls](dom-conformance/canvas-capture.md).

### Screen orientation

`screen-orientation-unlock-activity` controls unlock behavior when a document
is inactive. See [the recorded control](dom-conformance/screen-orientation-unlock-activity.md).

### Unchanged option selectedness

`option-selected-noop` (npm) keeps Chrome's unchanged `.selected` writes separate
from the standard's unconditional dirty/reset steps. See [the recorded control](dom-conformance/option-selected-noop.md).

[`text-decoder-fatal-reset`](dom-conformance/text-decoder-fatal-reset.md)
applies to native window/worker and npm native/WASM decoders. Spec mode resets
the decoder and BOM check after a fatal error. Chrome158 retains stream state
when the failed call requested streaming.

`window-named-frame-order` selects duplicate child Window lookup order after
reordering iframe containers. Strict native lookup uses DOM tree order; pinned
Chrome mode preserves the measured navigable order. See the
[direct frame control](dom-conformance/window-named-frame-order.md).
This does not claim the npm host has the full native target-name matrix.

`text-decoder-shared-input` independently selects fixed shared input: strict
mode follows AllowSharedBufferSource, while pinned isolated Chrome158 rejects
shared buffers and their views. Both modes reject resizable/growable backing
before reading options and treat detached fixed buffers as empty. See the
[exact input control](dom-conformance/text-decoder-shared-input.md).

### Live editability in v0.8.12

The native getter records `designmode-editable-false`. Chrome158 treats a false
HTML descendant as editable when its document has designMode enabled; strict
DOM mode retains the linked editable-node rule and returns false. The root HTML
element remains an editing host in strict mode. The [direct control and scope](evidence/dom-conformance-v0.8.12/editable-designmode/README.md)
cover live attributes, ownership/root changes and designMode transitions.
This is a native editing decision; it does not claim complete npm editing APIs.
The additional [focus/editing WPT suite](../harness/dom-wpt/suites/focus-editing/README.md)
runs npm and Rust in both explicit modes, with a separate pinned Chrome control.
Its two HTML files are counted separately from the DOM-only WPT inventory.

### Range value spelling in v0.8.12

`range-value-serialization` selects npm range value spelling after the exact
step-grid decision. Strict mode preserves an already valid in-range value;
Chrome158 uses the independently measured bounded decimal spelling. Integer
coefficients and fractional coefficients follow distinct rules. Ordinary
number inputs and general JS numeric formatting stay unchanged. See the
[direct control and scope](dom-conformance/range-value-serialization.md).
The shared native profile table recognizes this fact; this batch does not
claim a new native range serializer. Additional HTML/Selection WPT counts
remain separate from the DOM-only inventory.

Candidate `tokenlist-native-mutation-quirks` uses a separate private npm fact.
Its `readonly-tokenlist-mutations` control is
`harness/dom-wpt/oracles/tokenlist-index-0812-chrome158-v3.json`.
Pinned Chrome returns true for quiet Reflect indexed writes/definitions, while
strict writes and Object.defineProperty throw. Web IDL rejects readonly Reflect
mutations. Qualified native interceptors support that distinction; the portable
Proxy fallback remains explicitly unsupported for Chrome's native invariant
quirk. See the batch7 evidence; no completed issue or portable pass is claimed.

`xml-doctype-id-quotes` keeps Chrome158 raw double-quoted XML doctype IDs while
strict mode uses apostrophe delimiters for IDs containing double quotes, per the
current DOM-Parsing algorithm. It follows the real owner document after adoption.
Both preserve IDs and the existing HTML bare-doctype path; neither promises
well-formed output for arbitrary invalid ID contents. See
[the explicit control and scope](dom-conformance/xml-doctype-id-quotes.md).

HTMLCollection own-key enumeration has a distinct
[`htmlcollection-own-key-enumeration`](dom-conformance/htmlcollection-own-key-enumeration.md)
decision. Chrome mode follows measured ordinary-string/symbol-before-name
order and prototype-hidden enumeration. JS spec keeps Web IDL order. Native
spec expando order and the portable quiet-versus-throwing mutation gap remain
explicit limitations; this is not full backend parity.
