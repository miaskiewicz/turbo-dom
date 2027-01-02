# Batch 1: focus and live editing state

Scope: issues #687/#688 and PR #692, original head
`e17234235e1fc50f00b561ae03ca03a2a24b08d6`. This work is local only.

## Adversarial review round 1

Reviewed native focus ownership/sequence guards, dispatch trust and reentry,
focus pseudo parsing/projection, invalid-selector handling, editing memo lifetime,
and the corresponding npm paths. Executed red regressions before production
changes. Native #687 returned `[true,true,true,true]`; its expected live result
is `[true,false,true,false]`. Native #688 lost the original focus after a nested
focus was cleared. npm overwrote retained redirects and emitted untrusted focus
events. Fresh pinned Chrome traces confirmed the required event order,
relatedTarget and trust, including the cleared and retained redirect cases.

Fixes reset editing state for public reads while preserving internal per-operation
memoization, allow native focus to resume after a cleared redirect, and use
private trusted dispatch for runtime-created npm focus events. Guest-created
focus events remain untrusted. New WPT runs also exposed npm keyword reflection
and live public focus matching gaps; these have direct unit regressions and
unchanged upstream WPT coverage. Stale resting-state test expectations were
updated to the measured browser behavior, with assertions retained.

## Adversarial review round 2

Reviewed the corrected paths for adoption/reparenting, designMode, ancestor/child
changes, captured accessors, pointer-vs-keyboard trust, shadow/slot retargeting,
parked/restored document state and selector work bounds. Tested a 6,000-level
invalid selector in an isolated native process: SyntaxError, no crash. Existing
hostile-coercion, memo/work-count and inapplicable-transform controls pass.
All 17 focus-selector tests and three Chrome-backed focus mutation controls pass.

This round found a further designMode boundary: Chrome treats false descendants
as editable, unlike the linked editable-node definition. The explicit
`designmode-editable-false` decision preserves the strict behavior separately.
Its control was recorded through the reviewed source-hash/Chrome-hash recorder.
The boundary regression includes IDL setters, reparenting, adoption, designMode
on/off and inline/stylesheet user-modify changes. The private editing getter
uses captured ownership/root operations, rather than guest-overridable methods.
The new npm getter has hostile-accessor and foreign-receiver tests in both modes.

No broad performance speedup or complete editing/focus specification claim is
made. PR #692's declared focusVisible-option and parent-frame modality limits
remain explicit; they are not silently counted as WPT passes.

## Local gates

The recorded WPT selection is two HTML files, 25 subtests, run as a Chrome
control and independently on Rust/npm in Chrome and strict modes. These cases
do not increase the DOM-only 833-variant denominator. See the reusable
`harness/dom-wpt/suites/focus-editing/README.md` for commands and host limits.

Rust conformance-profile unit tests and strict browser-env Clippy pass. Final
batch acceptance still requires the post-fix full npm gate, source-specific WPT
reports and a clean local merge. Earlier
passing diagnostics are retained separately under `.evidence/release-0.8.12`.

The final round-2 check also covers a false root HTML editing host, descendants
inheriting from it, detached nodes and shadow roots. Public npm editing accessors
rely on `exposeInterface`'s private receiver-brand Proxy. The extra inner checks
used the identical predicate and could never fail after that Proxy accepted the
receiver. They were removed; foreign-receiver tests still throw before entry.
No coverage exclusions or weaker floors were introduced.

The acceptance follow-up also checks reentry from `focusout`, not only `blur`.
Pinned Chrome resumes A after a temporary C focus is cleared in either handler.
A new red native test reproduced the focusout gap; the corrected continuation
check passes all four retained/cleared traces. Both npm modes replay the same
independent, source-hashed Chrome oracle (eight tests).
