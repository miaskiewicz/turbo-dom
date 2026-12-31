# DOM next 50 candidate suite

This work list fixes 50 distinct source/URL pairs beyond dom-401 at pinned WPT
revision `e4262470e942d456c363f674c6b5eec749845aca`. It is a candidate selection,
not a passing release suite. No expected passes live here. The exact list may be
revised during source review; each revision must retain 50 distinct new sources
and document substitutions in `selection-decisions.json`.

`selection.json` fixes the additional 50. `combined-selection.json` fixes the
451-case union, preserving all 401 release cases. `groups.json` assigns host work.
`coverage-map.json` maps each case to a relevant standard area and capability;
it does not enumerate every normative requirement or establish a specification
coverage percentage. Observable cases retain their separate proposal label.
HTML parsing, activation and Window dependencies are separate from DOM coverage;
the repository's HTML conformance checks retain their own evidence and scope.

The selection targets node construction and ownership, parent/child mutations,
namespace behavior, live collections, mutation records and callback delivery,
range boundaries, listener invocation, current-event restoration, passive
listener defaults and subscription completion. Source review records explain
replacements for live-frame, trusted-input, render, or stress-test requirements.
Do not replace unresolved substantive core cases with duplicate easy variants.
Some retained fixtures still require host work; keep their failures visible.

Run the candidate list through the existing guarded battery without widening the
401-case release controller:

```sh
node harness/dom-wpt/next50-run.mjs --help
node harness/dom-wpt/next50-run.mjs --out /path/to/fresh-results \
  --wpt /path/to/pinned-wpt --engine npm --dom-conformance spec
```

Pass the battery's pinned Chrome/Playwright or Rust probe flags for those hosts.
Each case retains raw stdout/stderr and source/binary identity. The runner also
rejects a changed source or binary identity between cases. A runner error,
unsupported route, timeout or harness error remains visible; the runner exits
nonzero unless every raw assertion passes. Chrome-profile expected deviations
are not converted into raw passes by this runner.

Promotion requires fresh execution of the same final list in Chrome, npm Chrome
and spec profiles, and Rust browser-env Chrome and spec profiles. Use a settled
source commit and matching build receipts. Keep raw failures, strict expected
failures, unsupported routes and harness errors separate. A preflight alone does
not establish conformance. Diagnostic runs while the source changes do not
qualify the final suite.

The reviewed `Range-mutations-dataChange.html` and `Range-mutations-replaceData.html`
adapters (including the excluded dataChange diagnostic) declare the upstream `timeout=long` metadata. Their existing script
limits remain 30 seconds in npm and 60 seconds in the native classic host.
The outer controller now allows 35 and 65 seconds respectively, so the inner
worker can report its own result and serialize its evidence. The override also
requires the original manifest's `long` metadata. Source/helper pins in preflight
and the worker still gate execution; `next50-range-budgets.mjs` records source
hashes. The generic 15-second controller limit had cut these workers off first;
those earlier timeouts remain diagnostic failures. This change does not alter
assertion outcomes, inner limits, other fixtures, or the fast selectNode budget.

The reviewed native classic Range adapters retain their original separate strict
scripts and parser staging. Their pinned testharness script also receives the
canonical assertion instrumentation before authored code runs. The classic
probe's `--canonical-assertions` mode emits that measured receipt at final
completion using a captured serializer. Both this receipt and the existing nine
captured classic assertion failures are required; neither replaces the other.

The final candidate selection replaces `Range-mutations-dataChange.html` with
`Node-isConnected.html`. The 2,808-row setter grid exceeded its unchanged native
60-second limit in spec-mode controls. A separate non-qualifying diagnostic
finished at 62.815 seconds; the original timeouts stay failures. Its adapter is
retained outside the selected 50 for future performance work. The selected
replaceData grid still checks partial-replacement boundaries, but does not claim
complete data-assignment setter coverage.

The replacement checks a distinct core contract: connectivity follows a node's
document root through ordinary mutation, four nested blank frames, and retained
nodes after frames are removed. Frame creation and lifetime are explicit HTML
host dependencies, not added HTML specification coverage. See
`selection-decisions.json` for the retained diagnostic evidence.

The script-tree adapters leave native Window named access intact. For the one
fixture that uses `container` and `target`, native staging checks the unique
source elements and rejects own or prototype collisions before running the
original script. npm uses a split Node global; its checked accessors delegate
live reads and writes to the genuine runtime Window. They do not cache elements
or query IDs on reads. Private Window/document pairing and collision checks run
before those accessors are installed. Reports identify the provider, and reject
missing or fixture-getter provider receipts. The split-global bridge does not
model WindowProxy `has` or `delete` behavior; this is a fixture adapter, not a
claim of complete Window named-property conformance.
