# Element.checkVisibility (#589)

The npm Element and native browser-env Element expose the CSSOM View method, its
historical aliases and Web IDL dictionary conversion. The default CSS backend
remains JavaScript. The Rust CSS opt-in is honored, including its existing strict
unknown-input refusals. This change does not implement offsetParent.

## Oracle

Before recording, official desktop CfT metadata was independently checked:
https://googlechromelabs.github.io/chrome-for-testing/last-known-good-versions-with-downloads.json
(timestamp 2026-11-30T13:15:01.032Z) selects Stable 158.0.8127.88 on mac-arm64.
The collector pins executable SHA-256
61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97 and runtime
V8 15.8.62.31, records launch arguments and hashes both probe and collector.
Historical controls were not changed. New control copies are byte-identical in
`test/fixtures/check-visibility/` and the browser-env crate; the tests verify the
probe hash and compare the complete behavioral result.

The CSSWG algorithm is the contract, not happy-dom:
https://drafts.csswg.org/cssom-view/#dom-element-checkvisibility

Controls cover box existence independently of dimensions/offsetParent,
`display:none` and `contents`, flat-tree slots (including closed roots,
unassigned children and suppressed fallback), opacity/visibility defaults and
aliases, content-visibility:hidden, hidden-until-found, closed details and its
first summary, HTML UA suppression and author display overrides, zero-size SVG,
inert/detached documents, dictionary conversion order and primitive/receiver
errors. Auxiliary Chrome style witnesses establish hidden-until-found's UA
content-visibility:hidden and ::details-content suppression.

## Implementation boundaries

No positive-area, viewport intersection or occlusion test is implied. Native
reads use captured DOM/CSS intrinsics and private native flat-tree receipts.
Collected primitive styles are accepted only after the native owner/path and
CSS world stamp remain current; an invalidated read retries twice, then refuses.
No cross-call style or presentation cache is introduced. Native opacity checks
observe existing computed animation values, including explicit seeks.

The engine does not expose an authoritative automatic skipped-content lifecycle
state. When contentVisibilityAuto is true and an actual auto ancestor requires
that state, both surfaces throw an explicit capability error. They never guess
from offscreen geometry. Box/hidden/opacity/visibility false results take
precedence; an element's own content-visibility does not suppress its own box.
This is a documented capability refusal, not a claim of automatic skipping parity.

The npm legacy cascade remains its existing partial CSS implementation. The
method adds UA box classification required by the independent controls; it does
not silently route default CSS through Rust. Existing opt-in CSS provenance and
budget failures propagate unchanged.

## Validation

Original unchanged release source fails all nine initial regression tests because
the method is absent; raw RED and intermediate oracle diffs remain in the
worktree's `.evidence/check-visibility-589/`. The final tests compare the same
source-hashed Chrome control on npm and native V8. Additional inverses cover
stylesheet/DOM/reset changes, native prototype poisoning, live opacity seeks,
option mutation/error ordering, unknown adopted-sheet refusal without traps,
and automatic-state refusal versus a display:none ancestor.

Full combined native coverage belongs to the final merged #587/#588/#589 graph;
this isolated change does not claim that final coverage or universal Chrome parity.


## Receiver-brand review

A separate freshly recorded Stable control (`check-visibility-brand-probe.js`)
proves that a genuine Text with Element.prototype is still an illegal receiver
and reads zero options, while a genuine Element with its prototype erased stays
branded and converts all five options. The previous prototype-chain proof failed
both directions; raw RED is retained locally.

The npm implementation now tags Element construction with one private module token
in Node's already-existing #cssNative slot. It adds no per-element field or
WeakMap allocation and preserves Node constructor length. The token is not a
public constructor enum that callers can forge. A normal custom prototype that
inherits Element remains supported.

A prototype-erased genuine Element passes the private brand and complete option
conversion. The existing npm CSS/DOM readers cannot authoritatively read that
object's style without its prototype seam, so the method explicitly reports a
CSS capability error after conversion. Chrome returns true for the control's
simple visible element; this difference is recorded as a supported-capability
boundary, never a false result or Illegal invocation. No broad CSS rewrite or
native-runtime change is included in this Node-only hardening.
