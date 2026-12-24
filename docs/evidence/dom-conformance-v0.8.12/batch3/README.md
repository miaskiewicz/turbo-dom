# Batch 3: named child Windows and CSS string reads

Issue scope: #684 and #694. This branch keeps the existing V8 fork and SDK.
The original native public regressions were red before production changes.

Window named lookup now captures the real private `contentWindow` provider.
Its temporary namespace key is removed after capture. Child target names live
in private, owner-, serial- and generation-checked state. Changing an iframe attribute does not
rename an existing child; changing the genuine child Window name does. Removed
contexts cannot rename their replacements. Private target state survives wrapper
rehydration, and oversized UTF-16 names use the bounded index's exact scan path.
The child setter holds a captured WeakRef, so a retained old Window does not
root a removed iframe. The existing GC assertion caught the initial strong
closure and remains intact in the final regression.

Five independent pinned Chrome probes cover public identity, rename/removal,
duplicate names, ID precedence, getter spoofing and CSS reads under a replaced
or throwing global String. Chrome158 keeps context order after moving duplicate
iframes; strict mode uses the HTML algorithm's DOM tree order. This exact split
has its own `window-named-frame-order` control, metadata and documentation.
It does not alter element-ID collection ordering.

The CSS fix uses the bootstrap's captured String in the private join helper.
Both public condition/media reads and the host's genuine live-sheet export are
tested. No public CSS method, Function.toString or host prototype is patched.

The five pinned upstream WPT sources contain 11 subtests. HTML/CSS counts remain
outside the DOM-only inventory. Rust Chrome, Rust strict and pinned Chrome run
all 11. The npm adapter runs the same original files with genuine same-origin
VM child realms, both conformance profiles and explicit parser selection.
Every run also verifies an intentionally failing WPT assertion; that proof is
retained separately and never counted as an upstream test.

**npm baseline gap:** the CSSConditionRule WPT raises the original
`CSSConditionRule is not defined` failure. The npm CSSOM is still a raw rule
store without that grouping interface. Reports label this one case UNSUPPORTED,
with its real failure intact; the other 10 pass. No fake CSS constructor, rule
alias or changed upstream assertion is used. This batch fixes native #694; it
does not claim complete npm CSSOM grouping support. The npm frame host likewise
does not claim the full native target-name/order matrix from the direct controls.

Sources, exact adapter commands, artifact hashes, gate results and limitations
are in `source-and-results.json`. Raw WPT reports are under
`harness/dom-wpt/evidence/v0.8.12-batch3/final/`. The release checklist records
local integration only: no PR, push, public issue closure, tag or publication.
