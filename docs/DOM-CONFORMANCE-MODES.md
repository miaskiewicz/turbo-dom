# DOM conformance policy

Choose the DOM Standard or pinned Chrome 158 behavior for the registered proven
differences in [`deviations.json`](../harness/dom-wpt/deviations.json).
`chrome-158` is the default. These modes cover the registered differences;
neither name promises full DOM conformance or complete Chrome emulation.

## npm runtime

```js
import { createEnvironment } from '@miaskiewicz/turbo-dom/runtime';
const env = createEnvironment('<body>', { domConformance: 'spec' });
const compatible = createEnvironment('<body>', { domConformance: 'chrome-158' });
```

Only `spec` and `chrome-158` are accepted. Omission selects `chrome-158`.
Validation happens before parsing or parser selection. A private WeakMap holds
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

`DomConformance::Chrome158` is the default. This trusted host setting lives in a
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

The table applies to npm and browser-env except the explicitly npm-only row. Chrome results come from the unchanged
pinned controls linked in the registry. Native Tree tests cover core behavior;
the shared binding probe covers both runtimes and concurrent modes.

| Registered IDs | `spec` | `chrome-158` |
| --- | --- | --- |
| `pi-replacement-character`, `pi-emoji-target`, `pi-upper-plane-target` | Accept valid XML names | Reject the exact pinned names |
| `pi-feminine-target`, `pi-feminine-continuation`, `pi-masculine-start`, `pi-masculine-continuation` | Reject non-XML ordinal names | Accept the pinned ordinal names |
| `pi-legacy-connector`, `pi-legacy-modifier`, `pi-legacy-hebrew-mark`, `pi-legacy-devanagari-mark`, `pi-legacy-enclosing-mark`, `pi-legacy-letter-number`, `pi-legacy-compatibility` | Accept valid XML names | Reject the exact pinned names |
| `htmlcollection-id-priority` | First ID or HTML name in tree order | Any matching ID wins |
| `standalone-eventtarget-order` | Capture before noncapture at target | Registration order |
| `pi-toggle-return` | Boolean add/retain/remove result | Undefined |
| `pi-attribute-range` | Apply CharacterData boundary updates | Retain offsets after attribute writes |
| `pi-attribute-trailing-markup` | Reject malformed pseudo-attribute data | Retain attributes before raw terminator |
| `pi-attribute-reparse-order` | Source order | Pinned Blink bucket order |
| `tokenlist-empty-update` (npm only) | Keep absent attribute absent for empty token set | Write empty attribute and emit mutation |
| `legacy-domerror` | Interface absent | Pinned constructible interface present |
| `attribute-node-prefix` | Replacement Attr name becomes element slot name | Preserve element slot name independently of Attr name |
| `attribute-null-namespace-priority` | First matching qualified name | Null namespace match wins |
| `foreign-attribute-selector-case` | Foreign attribute names exact | ASCII-insensitive in HTML documents; XML exact |

## Limits and release validation

This switch does not remove other conformance gaps. In particular, npm's existing
XMLSerializer namespace-fixup gap remains: an extra XML attribute-control surface
may omit generated namespace declarations. Tests compare that surface's lookup
metadata separately and retain the complete pinned foreign-selector surface.
This is outside the registered prefix/priority decisions selected by the mode.

WPT deviation suppression is unchanged. Harness runs must explicitly select and
report their policy; compatibility evidence must not be presented as a spec run.
Release adapter validation and the release checklist remain separate gates.
