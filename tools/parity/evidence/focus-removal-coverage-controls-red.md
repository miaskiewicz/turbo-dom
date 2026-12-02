# Focused old-child removal: preserved coverage controls and Chrome RED

This is a **test-only failing handoff**, based on combined source `89a07398`.
It is not runtime, coverage, or release acceptance. No production source, floor,
timeout, SDK asset, existing oracle, or existing test exclusion changed.

The final focused run has 11 passed and 3 failed tests, no ignored tests. Two
failures are the seven-case public comparison in normal and snapshot startup;
the third is the five-case public inverse comparison. The same existing
33/36/86-case continuation controls remain present and pass in this run.
Full coverage was deliberately not run after the public failure. The preceding
combined-source 97.559078% result remains below the unchanged 97.6% floor.

## Fresh independent Chrome observations

Both new collectors independently rechecked official current desktop Stable
metadata, executable hash, and CDP runtime identity immediately before recording:
Chrome `158.0.8127.88`, V8 `15.8.62.31`, mac-arm64 executable SHA-256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

The exact seven-case receipt is preserved under
`crates/turbo-dom-browser-env/tests/oracles/focus-mutation-coverage-boundaries`:
`chrome-stable-formatted.json` SHA-256
`d3fd6693ce4573294f9c9b272a7aff616528344d731988869f7df54b8ac2a269`.
It observes focused replacement with a following sibling, focused-old removal,
ordinary removal, fragment cycle atomicity, successful fragment insertion,
doctype admission, and an empty ShadowRoot replacement. In particular, Chrome
accepts the empty ShadowRoot replacement; the probe records the result rather
than assuming a rejection. Six cases match; the self-removal record differs.

The five-case inverse receipt is separately preserved under
`tests/oracles/focus-removal-semantic-snapshot`. The old destination child is
focused, and its blur handler removes, reparents, adopts, reinserts, or attempts
an invalid removal before `destination.replaceChildren()` continues.

* Self-removal: Chrome queues two destination records removing the same retained
  old wrapper. The binding queues one.
* Reparenting: Chrome leaves old in its new third parent and queues an outer
  destination removal record. The binding detaches old from the third parent
  and reports that removal there instead.
* Adoption: Chrome preserves the foreign owner and queues the outer destination
  removal record. The binding preserves the owner but omits the outer record.
* Reinsertion: Chrome queues the initial removal, then one compound record with
  both added and removed old. The binding queues three separate records.
* Invalid removal: both return the caught `NotFoundError` in blur and then queue
  the ordinary outer removal. Recovery focus succeeds in every case.

## Added native controls and expectation qualification

Host insertion tests exercise the actual native insertion seams used by
outerText/document.open. Rejected text-parent, foreign-reference, doctype and
ShadowRoot inputs preserve both source and destination identities, then permit
an ordinary recovery append. Single and repeated-fragment insertion preserve
order and drain once. These are host robustness checks, separate from public
Chrome parity.

Host consumer reentry checks relocate an old replacement through a synchronous
trusted consumer and verify original compound timing, retained following sibling,
actual source detachment and recovery. A host self-removal control originally
asserted one observer record, and passed before the independent Chrome recording.
**That observer expectation is contradicted by Chrome and must be corrected by
the causal production fix, not treated as acceptance or weakened public oracle.**
The trusted consumer's own physical/compound delivery contract is distinct from
MutationObserver grouping and must be reviewed independently.

The existing real V8 cancellation control now also cancels during blur of the
focused old destination child, before physical removal. It asserts unchanged
source/destination identities, no child-list record, and valid recovery after
cancellation. The original later incoming-node cancellation control is retained.

## Source routes for the next owner

`dom_mutations::replan_after_focus_inner` disconnects the admitted original
removal set before starting `remove_replaced_inputs`. Self-removal therefore
produces its inner record before the destination scope exists; the later
parent/owner filter skips the missing child and loses the outer semantic record.
The later unconditional `relocated_replacements` additionally detaches an old
child moved elsewhere by its own blur. Starting an ordinary accumulator earlier
without a typed remove-all phase would change grouping of nested removal and
reinsertion; blindly duplicating a payload does not fix these inverses.

Read the actual matching Blink accumulator source cached at
`/private/tmp/focus-mutation-continuation/child_list_mutation_scope.cc`
(Chromium tag `158.0.8127.88`,
`third_party/blink/renderer/core/dom/child_list_mutation_scope.cc`). The next owner
should separately inspect the matching ContainerNode remove-all vs replace-one
lifecycle algorithms; no local ContainerNode source cache was identified here.

Raw runtime failures, fresh receipts, and the SDK-configured focused runner are
in `/private/tmp/focus-coverage-controls-results/`. The runner uses one Cargo job,
four test threads, toolchain 1.98.0, canonical hashed V8 archive/bindings, and the
shared target `/private/tmp/combined-focus-selector-target`. All compiler,
browser and test processes from this work have exited. A dedicated owner must
resolve the typed lifecycle behavior and obtain fresh independent review before
coverage resumes. No production patch is included in this handoff.
