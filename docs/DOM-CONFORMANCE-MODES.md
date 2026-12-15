# DOM conformance policy (first milestone)

This feature is incomplete. It provides the policy seam and switches the proven
cases listed below. `spec` does **not** yet disable every registered deviation
and does not promise full DOM conformance. The compatibility default preserves
existing behavior; it does not claim complete Chrome 158 emulation.

## npm runtime

```js
import { createEnvironment } from '@miaskiewicz/turbo-dom/runtime';
const env = createEnvironment('<body>', { domConformance: 'spec' });
const compatible = createEnvironment('<body>', { domConformance: 'chrome-158' });
```

Only `spec` and `chrome-158` are accepted. Omission selects `chrome-158`.
Validation happens before parsing or parser selection. Each environment stores
policy in a private WeakMap keyed by its document. Concurrent environments do
not change one another. `reset()` retains policy. Document clones, template
owner documents, `implementation.createDocument()`/`createHTMLDocument()`,
`new env.window.Document()`/`HTMLDocument()`, and that window's `DOMParser`
inherit it. Direct module-level constructors retain the compatibility default.
An adopted node uses its new owner document's policy.

## Rust browser-env

```rust
use turbo_dom_browser_env::browser_env::{self, DomConformance};
browser_env::set_dom_conformance(scope, DomConformance::Spec);
browser_env::install_with_html(scope, "<body>");
```

`DomConformance::Chrome158` is the default when no policy is set. This trusted
host setting lives in a typed V8 context slot, with no global/thread-local mode
and no page-visible setting. Set it before installing/running guest code. It
also works with a prebootstrapped snapshot context. The callback reads the
context slot at runtime rather than freezing policy into the snapshot. Document
resets/reinstalls keep policy; separate contexts keep independent slots. Calling
the host setter again changes the policy for existing objects in that context.
This milestone does not add policy to the standalone Rust `Tree` API.

## Cases switched in this milestone

The source of truth for evidence and exact IDs is
[`harness/dom-wpt/deviations.json`](../harness/dom-wpt/deviations.json). Existing
pinned Chrome controls remain unchanged.

| Registered case | npm runtime | Rust browser-env | `spec` result |
| --- | --- | --- | --- |
| `pi-replacement-character` | yes | yes | U+FFFD target accepted |
| `htmlcollection-id-priority` | yes | no registered native deviation | First ID **or** HTML name in tree order |
| `standalone-eventtarget-order` | no registered npm deviation | yes | Capture before noncapture at target |
| `pi-emoji-target`, `pi-upper-plane-target` | no registered npm deviation | yes | Valid XML targets accepted |
| `pi-feminine-target`, `pi-feminine-continuation`, `pi-masculine-start`, `pi-masculine-continuation` | no registered npm deviation | yes | Non-XML ordinal targets rejected |
| `pi-legacy-connector`, `pi-legacy-modifier`, `pi-legacy-hebrew-mark`, `pi-legacy-devanagari-mark`, `pi-legacy-enclosing-mark`, `pi-legacy-letter-number`, `pi-legacy-compatibility` | no registered npm deviation | yes | Valid XML targets accepted |

## Remaining registered cases

These registered cases still need mode handling on the paths noted below. They
are release work still to do, not hidden fallbacks advertised as spec behavior:

| ID | Required follow-up |
| --- | --- |
| `legacy-domerror` | Omit the removed interface in browser-env spec mode; npm already omits it |
| `attribute-node-prefix` | Replace the stored qualified slot name in Rust core; npm already uses the new name for the exact control |
| `attribute-null-namespace-priority` | Choose the first qualified-name match instead of null-namespace priority in Rust core and npm |
| `pi-toggle-return` | Boolean return after add/retain/remove in both runtimes |
| `pi-attribute-range` | Apply CharacterData range-boundary updates in both runtimes |
| `pi-attribute-trailing-markup` | Reject the whole malformed pseudo-attribute parse in JS and Rust core |
| `pi-attribute-reparse-order` | Preserve source order instead of Blink bucket order in JS and Rust core |
| `foreign-attribute-selector-case` | Case-sensitive foreign attribute names in Rust core selectors |

To finish this feature, thread policy through the native Tree's pseudo-attribute
and selector paths without a process-global setting, test each remaining exact
registered case against its pinned control and standard result, and validate both
adapters with both policies. Document factory/cross-realm ownership needs review
when native core policy is added. No automatic WPT-deviation suppression changes
are included: harness runs must explicitly select and report the policy they test.
