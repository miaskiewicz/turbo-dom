# DOM WPT measurement

## Reusable release suite

Run the [DOM 401 release suite](suites/dom-401/README.md) for each release.
Its source/URL list, 455 resource pins and upstream WPT notice live under this
harness, outside docs. `npm run conformance:dom:check -- --wpt /path/to/wpt`
checks the local pinned inputs. `npm run conformance:dom:release -- --help`
shows the existing five-run build/controller entry point. The controller now
uses the built-in 401 list by default; fresh preflight and host evidence remain
required. `npm run conformance` is a separate parser suite.

The official pinned DOM inventory has 833 testharness variants (769 sources).
This release still selects 401; adding the other 432 needs reviewed routes,
resource closure and real controls. No unselected case counts as coverage.
Historical test inputs needed by active tests live in `fixtures/historical`;
old docs archives stay unchanged as proof, not required suite inputs.

This measures **selected Web Platform Tests**, not overall DOM Standard
conformance. The initial cohort covers ten reviewed synchronous traversal files. The npm runtime
and browser-env are separate implementations. A limited browser-env adapter
is described below.

The WPT revision is pinned in `run.mjs`. Get that exact revision in a clean WPT
checkout. It needs `dom/traversal`, `dom/common.js`, and `resources` available.
No network is used by the runner. Run from this checkout:

```sh
node harness/dom-wpt/run.mjs --wpt /path/to/wpt > npm-wpt.json
node harness/dom-wpt/run.mjs --wpt /path/to/wpt \
  --chrome /path/to/Google\ Chrome\ for\ Testing \
  --playwright /path/to/node_modules/playwright-core > chrome-wpt.json
```

Optional `dom/.../*.html` arguments replace the default cohort. The Chrome
executable must match the repository's pinned 158.0.8127.88 SHA-256. Chrome
uses a local loopback server and Playwright. It runs the original test files;
the server appends result callbacks to `testharness.js` so it can report
individual subtests. The npm adapter loads the real WPT harness and scripts in
order. Each file runs in a separate process with a timeout. Output includes the
WPT revision, implementation commit, selected file hashes, result names,
completion status, failures and harness errors. A test failure is data and does
not itself cause a nonzero exit; incomplete files and runner errors exit 2.

Limits: npm parses the complete HTML before executing scripts, eagerly exposes
runtime globals into a Node VM and synthesizes a window load event. It does not
model browser parser-time execution, navigation, workers, frames, or every WPT
resource type. Arbitrary DOM WPT files may fail to start or yield misleading
results due to these adapter limits. Investigate each result and compare the
same file and subtest with Chrome before attributing it to the runtime. Missing
or incomplete tests are harness errors, not passes. Test-file selection is
manual and neither unselected nor unsupported WPT files enter a denominator.
Use a pinned full-suite manifest and a broader adapter before claiming coverage
of the DOM Standard.

The existing `npm run conformance` is a separate html5lib tree-construction
check. Its percentage and source-code coverage floors are not DOM Standard
conformance scores. The DOM Standard links to WPT as its test suite:
https://dom.spec.whatwg.org/.

## Inventory and browser-env

Inventory all files under `dom/` in the pinned Git tree and overlay a saved
report with:

```sh
node harness/dom-wpt/inventory.mjs --wpt /path/to/wpt --report npm-wpt.json
node harness/dom-wpt/inventory.mjs --wpt /path/to/wpt --report npm-wpt.json --full > inventory.json
```

This works with a sparse checkout because it reads the Git tree. It reports
tracked files, possible test files, unsupported formats, selections, failures,
harness errors and not-run files. The file-name classification is a heuristic,
not the official generated WPT manifest: some HTML support files may be counted
as possible tests. It does not count WPT variants, subtests in files not run,
or requirements from the DOM Standard. `--full` provides each file's status.

For browser-env, build the existing `parity_probe` example with the matching
patched V8 SDK and invoke:

```sh
node harness/dom-wpt/run.mjs --wpt /path/to/wpt \
  --browser-env /path/to/target/debug/examples/parity_probe > browser-env-wpt.json
```

Each adapter **only** admits the ten reviewed synchronous traversal files.
Other files report unsupported and exit 2. It uses the example's empty HTML
page, opt-in Chrome 158 surface and a minimal zero-delay task shim to deliver
WPT's load completion. It does not implement a browser event loop, timers,
parser-time scripts, navigation or asynchronous WPT tests. It runs the real
WPT harness and file scripts, not a substitute assertion library. The probe
binary hash and version output are recorded; independently verify its build
source before tying results to a commit. These results do not prove complete
browser-env conformance.

## Rust native-core checks

The pure Rust `Tree` API is a third surface. It has no JavaScript execution
host, so the WPT scripts cannot run directly against it. Its independent
spec-derived checks are **not WPT passes**. Build and run them with:

```sh
cargo build -p turbo-dom --example native_dom_probe
node harness/dom-wpt/native-core.mjs --probe /path/to/target/debug/examples/native_dom_probe \
  --chrome /path/to/Google\ Chrome\ for\ Testing \
  --playwright /path/to/node_modules/playwright-core
node harness/dom-wpt/inventory.mjs --wpt /path/to/wpt --native-core --full > native-inventory.json
```

The native checks cover twelve tree, sibling, fragment, attribute and text mutation cases. Chrome executes corresponding cases.
The report records the native binary hash but cannot verify which sources built
it. The WPT inventory explicitly marks candidate WPT files unsupported by this
native adapter. It does not claim that a twelve-case probe covers Web IDL,
exception semantics, events, observers, or the rest of the DOM Standard.

## Compare and extend

Save npm and Chrome reports, then compare identical file hashes, resources and
subtest names with `node harness/dom-wpt/compare.mjs npm-wpt.json chrome-wpt.json`.
The comparator rejects incomplete cases, different fixtures and non-passing
Chrome controls. It labels npm TypeError realm-identity results as
`adapter-confounded` using an error-message heuristic. This heuristic may also
hide a product TypeError identity failure; validate those in a shared realm
before attributing them to either the adapter or turbo-dom. Source status, tracked diff hash and root native-addon hashes are
recorded, but the report cannot prove which sources produced a binary.

Run the inventory to see every tracked DOM file and the files that remain
unsupported. Add a file to `cohort.mjs` only after checking its scripts,
resources, execution timing, origin, frame and host needs for each adapter.
The next broad step is to use the official generated WPT manifest, preserve
variant and subtest IDs, add a browser-accurate event loop and realm handling,
then cover events, nodes, mutation observers, shadow DOM, abort, ranges and
XPath. The native Rust API needs separate spec-mapped probes for the behaviors
it actually exposes. Its four initial checks have expanded to twelve, but do
not execute the WPT JavaScript tests. No current percentage measures full DOM
conformance.

## Official WPT manifest and battery plan

`official-dom-manifest.json` is generated by WPT's own manifest tool at the
pinned revision. It covers `dom/`, `domxpath/` and `css/selectors/`. Each source
blob hash is checked against the pinned Git tree; the manifest file itself has
a pinned SHA-256. `inventory.mjs` reports the official test type and generated
variant counts separately from the older filename heuristic. CSS Selectors and
DOM XPath are cross-spec suites and are not added to the DOM denominator.

To regenerate, check out the pinned WPT revision with those three directories,
`resources/` and `tools/` present. In an isolated Python environment install
`atomicwrites==1.4.1`, `html5lib==1.1`, `PyYAML==6.0.4`, `zstandard==0.26.0`,
`six==1.17.0` and `webencodings==0.6.1`; then run:

```sh
PYTHONPATH=/path/to/python-deps:/path/to/wpt/tools \
  python3 -c 'from manifest.update import main; main()' \
  --no-download --no-parallel --rebuild --tests-root /path/to/wpt \
  --cache-root /tmp/wpt-manifest-cache --path /tmp/wpt-manifest.json \
  /path/to/wpt/dom /path/to/wpt/domxpath /path/to/wpt/css/selectors
```

Compare the resulting file hash and Git blob entries before updating the
pinned manifest. `node harness/dom-wpt/battery-plan.mjs --wpt /path/to/wpt`
shows all official variant counts and per-engine reviewed/unsupported counts;
`--full` includes each variant and metadata. This is a plan, not a run. Ten
exact, blob-pinned dedicated-worker variants have a Chrome host. Other worker,
service worker, query, and host-dependent variants remain unsupported until
their adapter and source are reviewed.

The npm classic Range and traversal routes pin the authored fixture and its helpers. They use a preparsed document with testharness output suppressed. Both passes and failures stay provisional until a browser host confirms this setup; they are not confirmed coverage.

The npm AbortSignal event variant uses Node host AbortSignal, AbortController and DOMException. Its split-Window host records provider evidence; both passes and failures remain provisional.

## Run the variant-aware battery

After the cohort modules and adapters are in place, build the existing
`parity_probe`, `wpt_document_probe` and `dom_native_conformance` examples with
the correct local SDK and independent Cargo target. Run each engine against the
same pinned checkout. Do not mix DOM, XPath and CSS Selectors totals:

```sh
node harness/dom-wpt/battery-run.mjs --execute --wpt /path/to/wpt --engine npm > npm-battery.json
node harness/dom-wpt/battery-run.mjs --execute --wpt /path/to/wpt --engine chrome \
  --chrome /path/to/Google\ Chrome\ for\ Testing --playwright /path/to/playwright-core > chrome-battery.json
node harness/dom-wpt/battery-run.mjs --execute --wpt /path/to/wpt --engine browserEnv \
  --probe /path/to/parity_probe --document-probe /path/to/wpt_document_probe > browser-env-battery.json
node harness/dom-wpt/battery-run.mjs --execute --wpt /path/to/wpt --engine native \
  --native-probe /path/to/dom_native_conformance > native-battery.json
node harness/dom-wpt/battery-compare.mjs npm-battery.json chrome-battery.json > npm-comparison.json
```

The default scope is `dom`; set `--scope domxpath` or `--scope css/selectors`
for the separate cross-spec suites. `--only /exact/variant/url` limits a smoke
run to one manifest variant. Unreviewed cases, unavailable adapters, and
query variants are explicit unsupported results, not passes. Only the ten
pinned dedicated-worker variants use Chrome; npm and browser-env do not have a
worker host. Harness failures,
timeouts and uncomparable Chrome cases retain their own outcomes. The native
battery is a separate Rust API report; its results are never WPT subtests.
A browser-env probe needs its matching document probe for authored-DOM cases.
The report records binary hashes and source status; they alone do not prove
binary build provenance. TypeError realm attribution remains a heuristic.

The shared cohort policy fails closed when overlapping source reviews conflict;
an explicit reviewed variant can authorize that exact URL. Resource preflight
rejects asynchronous tests, dynamic or nested resources, and unsupported script
scheduling that the lightweight hosts cannot trace. This conservative scan can
also reject harmless text; such files stay unsupported until a fuller host is
available. Battery totals distinguish timed-out subtests, not-run subtests,
failed preconditions and incomplete variants. Pass and fail totals include only
complete reports; earlier rows from incomplete reports stay diagnostic and are
excluded from comparisons.

Reviewed XML/XHTML fixtures use the Chrome XML worker with XML MIME and tracked
script hashes. The npm and browser-env adapters still report those XML documents
unsupported. Browser-env's blank-document worker is limited to fixtures with
explicitly reviewed blank-document behavior; other authored markup requires a
document worker and its matching probe binary. Saved reports are independently
checked for completion and nonempty subtests before comparison.

Tests needing WPT-specific HTTPS/H2 origins, URL substitution or companion
`.headers` responses remain unsupported by the local lightweight server. The
preflight also rejects CSS resource references and `<base>` until those inputs
can be captured and replayed faithfully.

The planner shows `reviewed` separately from `routeAvailable`: the latter means
an adapter module could be selected assuming its binaries are configured. It is
not a claim that resource preflight will admit the fixture or that it passes.

Cohort support values distinguish `reviewed` (independently audited),
`unreviewed` (no opinion) and `unsupported` (a known unsafe capability). A
second unreviewed inventory entry does not veto an audited case. A conflicting
explicit unsupported assessment does veto it. Without any reviewed entry, the
result remains unsupported. Exact-variant reviews are evaluated separately.

The variant battery lists every official variant in the chosen scope, including
crash, reference, manual and visual cases. Those test types currently have no
adapter and are reported unsupported. `testharnessVariants` and `otherVariants`
remain separate; no type is silently removed from the total.

## Chrome failure oracles and standard deviations

After the full battery, run pinned Chrome for every Rust browser-env and npm
WPT failure. Save both full reports and build a static per-failure artifact:

```sh
node harness/dom-wpt/failure-oracle.mjs browser-env-battery.json chrome-battery.json > browser-env-failure-oracle.json
node harness/dom-wpt/failure-oracle.mjs npm-battery.json chrome-battery.json > npm-failure-oracle.json
```

Each record identifies the WPT source, exact variant and subtest, source and
resource hashes, candidate output, Chrome 158 version and executable hash. The
artifact binds to both report hashes. Missing or incomplete controls remain
explicit; its command exits 2 until each failure has a passing Chrome control.
`incompleteFailures` preserves failure rows from incomplete candidate reports,
and `incompleteVariants` records incomplete candidate or Chrome variants even
when they have no rows. It also records missing or mismatched standalone controls
and empty reports. Neither enters counted failures; either keeps the command
non-green. If both engines fail, their failure statuses do not prove equal behavior: record
a direct, pinned Chrome behavior probe before deciding whether Chrome differs
from the standard. The native Rust API probe needs its own paired Chrome oracle;
it is not a WPT JavaScript run. Keep artifacts in versioned repository files.

The DOM Standard is the default. Where a direct, reproducible Chrome control
proves a different observable behavior, follow Chrome and record the precise
deviation in `deviations.json`. The empty registry is a starting point, not an
audit claim that no deviations exist. Run `node harness/dom-wpt/deviations.mjs`
to validate records. Each record requires a specific standard fragment URL,
either an exact WPT revision, source hash and source/variant/subtest, or a uniquely named direct-control identity when no WPT covers the case. Each also needs a detailed rationale, dedicated docs linking the standard/control/oracle, and an exact code line
bearing `DOM-DEVIATION:<id>`. It must also link a checked-in direct control JSON
under `oracles/`, its SHA-256, the pinned Chrome version and binary hash, the
control collector's path and SHA-256, and different `standardExpected` and
`chromeObserved` values for that exact test. Blanket labels and two engines'
matching failure statuses are not evidence of a deviation. Update code comments
and explanatory docs with the same rationale when adding a real record.

For a browser-env comparison, an optional direct candidate probe can identify
an exact registered Chrome match separately:

```sh
node harness/dom-wpt/battery-compare.mjs browser-env-battery.json chrome-battery.json \
  --candidate-probe /path/to/wpt_document_probe > browser-env-comparison.json
```

The probe must match the candidate report's document-probe hash and its clean
source claim. The comparator validates the registry and runs only its pinned
candidate controls. It checks the candidate's marked source against the claimed
commit, the exact WPT revision, source hash, variant and subtest, and requires
the full resource set and both failure messages to match the pinned WPT
signatures. The signature artifact records the source report and extractor
hashes. It also requires the direct result to equal the pinned Chrome observation. It reports such a
case as `chrome-match-spec-deviation-source-claim-unverified`, with links and observed values. This
does not independently prove the caller's binary-to-source claim. Other Chrome
failures remain unclassified; a variant containing them is `partially-compared`,
and provisional hosts remain provisional. Without
direct candidate evidence, existing comparisons remain unchanged. Direct-only
registry entries and npm candidates are not classified by this route.

If the marked file has changed since the candidate commit, the comparator
accepts only the exact archived candidate report bytes, commit and probe hash
pinned in the WPT signature artifact. The old commit must also contain the
registered marker at its recorded line. This exception does not apply to other
reports and still leaves the source-to-binary claim unverified.

The normal npm test suite validates the registry and checks that every tracked
`DOM-DEVIATION:<id>` marker under `src/` and `crates/` has a matching record.
It cannot discover an intentional deviation whose code has no marker; reviewers
must still identify and document those cases.

Reviewed native async Window tests need `--async-probe /path/to/wpt_async_probe`
in addition to the normal browser-env probes. The adapter models a bounded
virtual clock and microtask checkpoints, not wall-clock timing. Its report says
`clock: virtual`, records the async binary hash, and labels both passes and failures
`virtual-clock-needs-confirmation` until a suitable host-clock control verifies
them. Saved reports missing the required clock evidence remain unverified. Other async, navigation, network, and unreviewed worker cases remain unsupported.

After the cohort is finalized, generate the uncovered variant inventory with:

```sh
node harness/dom-wpt/uncovered-report.mjs --wpt /path/to/wpt \
  --json /path/to/uncovered.json --markdown /path/to/uncovered.md \
  --issue-url https://github.com/miaskiewicz/turbo-dom/issues/123
```

The issue URL is optional until a tracking issue exists. Both files describe
per-engine plan coverage, not execution or passing results. The JSON includes
source status, revision and tracked diff hash; regenerate after changes.


Use `battery-plan.mjs --wpt /path/to/wpt --preflight --full` to check the
tracked resources and known host limitations for each routed variant without
executing WPT. It reports ready, unsupported and error counts. Binaries are
assumed configured and readiness does not check adapter-specific admission or
prove execution. The uncovered report records the same resource preflight
rejections; only an actual battery can reveal all runtime unsupported cases.

After the battery, pass `--browser-env-report`, `--npm-report`, and
`--chrome-report` together to the uncovered report command. It then uses actual
per-variant outcomes: completed files count as covered even when subtests fail;
missing, unsupported, timed-out, incomplete, and harness-error files remain
uncovered. A completed file also needs the pinned resource closure and exact
Chrome subtest identities. The reports must use the pinned revision, same
implementation and tracked source diff. Generator and runtime identities remain
separate. Report and binary hashes are retained for review; untracked content
and binary build provenance are not proven by those hashes.

Eight exact blank-frame fixtures and three moveBefore fixtures with named-ID shims
can use the native staged-frame adapter. Its
`frameHost` evidence records each replacement and named-global shim. This tests
realm behavior after staging, not parser-created frame lifecycle or Window named
properties. All subtests with replacement or a shim, including passes, are
labeled `staged-frame-needs-confirmation` until independently verified and remain
uncovered in runtime inventory. Saved native reports must include matching frame
evidence; Chrome comparisons require the pinned binary hash and version.

## Native generated document errors

The shared generated probe retains delivered rows from a later script-evaluation
error as diagnostic `partialResults`. Completion, load-dispatch, task-draining,
and final serialization errors use the same path. The outcome stays
`harness-error`, `results` stays empty, and no completion is fabricated. Internal
proof rows are excluded. Errors before harness registration, errors in proof
setup, and termination may still lose diagnostics. The separate authored probe,
including the collection-iterator route, likewise keeps delivered rows outside
totals when a script, lifecycle step, or proof fails. Its own setup and timeout
limits still apply. All existing host and parser timing limitations remain.

## Classic Range scripts

The optional `--classic-probe` is built from the `wpt_classic_probe` example.
It runs each original script as a separate V8 classic script in one shared
context. This preserves strict `var` and global lexical bindings that indirect
`eval` cannot. Only explicitly reviewed synchronous Range sources use it. It
turns off WPT's rendered result UI, retaining subtest callbacks and statuses.
Top-level script and completion errors fail closed as harness errors. Rows
received before an ordinary error are retained only in `partialResults`, outside
battery counts and comparisons; they are diagnostics, not complete WPT results.
If the snapshot fails or execution terminates, the host may retain no rows. The
worker still applies its time and output limits. Window error events and parser-time
execution are not modeled. The npm adapter is not approved for
these cases: its current `Document` lacks `createCDATASection`, required by the
shared WPT helper. The runner records the classic binary hash alongside the
other probe hashes; a hash does not prove which sources produced a binary.

The classic Range and traversal fixtures include `document` and its ancestors
among range or traversal roots. The native host pre-parses the fixture and suppresses WPT
presentation, while Chrome may write status text into `#log`. Their native
results therefore record `classicHost` and remain
`classic-host-needs-confirmation` for both passes and failures. They are not
counted as confirmed parity or covered in the runtime uncovered inventory.

Battery resource preflight verifies every tracked fixture and helper's Git blob
against the pinned WPT revision before a route runs. Direct worker commands do
not provide that checkout gate. This is not an immutable snapshot: concurrent
changes after preflight can still affect later reads, so keep the checkout clean
and untouched during a run.

With `--preflight`, the planner separates known staged-frame, classic-host and
virtual-clock routes from routes with no known adaptation. The latter is not a
trusted execution or parity count: binaries, adapter admission, parser timing,
and other host differences still need verification.

The `OpaqueRange-unsupported-elements.html` fixture has a narrow exception for
its exact pinned `html/resources/common.js` helper. Its test calls only
`newHTMLDocument` and uses `HTML5_INPUT_TYPES`; the helper's iframe and async
functions are not called. npm and native recheck the fixture and helper bytes
at execution; the Chrome worker checks and freezes both before serving them.
The native classic host remains provisional because it pre-parses the fixture.

Thirteen pinned event and interface fixtures use the npm Window event host. It exposes
the runtime Window and checks `document.defaultView`, but its VM global is a
separate object. Both passing and failing results need confirmation. Reports
require the `split-vm-global-real-window` host evidence and keep these results
out of ordinary pass/fail totals and covered-variant counts.

The native virtual-clock probe retains delivered rows as diagnostic
`partialResults` on ordinary script-evaluation and completion errors. Those
reports remain `harness-error` with empty counted results. A one-shot native
snapshot also retains delivered rows on ordinary Rust-driven timer or queue
errors, pending runs, and task or wall-clock budget exhaustion. Proof/setup
errors, failed snapshots, and termination may still lose rows. The probe installs a termination fault only when
`TURBO_DOM_WPT_TEST_TERMINATE=1`; normal runs do not expose it. The direct V8
termination control checks the timer path, not all host callbacks. The virtual
clock remains provisional.

Three exact generated MutationObserver fixtures run on the native virtual-clock
host. Their assertions use detached nodes and V8 microtask checkpoints, followed
by zero-delay task boundaries. No frame, network or elapsed-time behavior is
modeled. Both passing and failing results remain provisional until confirmed
with a real browser task host; they do not count as trusted runtime coverage.

Two exact authored MutationObserver fixtures run with their parsed HTML and a
pinned local helper under the native virtual-clock host. Their callbacks run at
V8 microtask checkpoints. Parser timing and wall-clock task behavior are not
proven, so passes and failures remain provisional and uncovered.

The Chrome HTML worker requires the final preflight resource map as a JSON
argument. Use `battery-run.mjs --execute --only` for a single variant; the
battery supplies this map. The worker snapshots and verifies the closure
before launching Chrome, and serves only those frozen bytes.

The exact `dom/historical-mutation-events.html` fixture requires nine event
delivery sentinels in the local hosts. Old results without this proof are
unverified; native and npm outcomes remain provisional.

The native `dom/interface-objects.html` adapter precreates its synthetic load
event before the fixture deletes `Event` and suppresses WPT report drawing. It
pins the fixture and harness, checks enumeration and all 23 named rows, and verifies delivery of a failing
WPT assertion. An early enumeration failure retains the failed row but leaves
the host unverified because the loop did not finish. Old results fail closed;
new results remain provisional.

The classic host also admits the pinned Node.compareDocumentPosition fixture.
Its pre-parsed document makes npm and native results provisional.

The pinned `Document-cloneNode-base-url-xml.window.js` source has an inert
`<base>` in XML parsed by `DOMParser`. Its source-specific preflight exception
only changes scanning. The Rust generated host seeds a fixed HTTP URL before test
code and checks parsed and cloned document URLs. Its result is provisional: it
does not model a full browsing context. Chrome 158 fails the XHTML clone subtest,
so that subtest cannot serve as a passing parity control.

The native and npm name-validation hosts disable WPT report drawing for speed. Its
exact source does not inspect the report or document tree. The result records
`outputSuppressed`; original tests and resource bytes remain unchanged.

The native `Event-dispatch-order.html` adapter dispatches a synthetic
`DOMContentLoaded` after installing the authored tree. Its outcomes stay
provisional and require browser confirmation.

The npm and native case-sensitivity hosts use a pre-parsed document and suppressed WPT
report drawing. Its results remain provisional until parser timing is verified.

The native createDocumentType fixture disables WPT report drawing for speed.
Its exact source checks detached doctypes and does not inspect the report tree.

The native createDocument fixture disables WPT report drawing for speed. Its
exact source and helper do not inspect the report tree.
Both createDocument host results are provisional. The npm runtime and VM
have distinct exception realms: runtime exceptions and VM
TypeError have separate identities. The npm host also suppresses report output.

The createHTMLDocument fixture asks for a windows-1252 parent. The adapted
HTML hosts do not prove parent encoding; their results remain provisional.

The npm createTreeWalker fixture is provisional: the VM and runtime may use
different TypeError constructors. Its exact source is pinned.

The npm Document constructor fixture remains provisional: its parent requests
windows-1252, which this adapted host does not verify. Source is pinned.

The npm childNodes fixture remains provisional: it compares Array prototypes
across the VM and runtime realms. Its exact source is pinned.

The npm insertBefore fixture stays provisional: its TypeError checks cross
the VM and runtime realms. Exact source and both helpers are pinned.

The npm replaceChild fixture stays provisional: its TypeError checks cross
the VM and runtime realms. Exact source and helper bytes are pinned.

The npm classList fixture stays provisional: its TypeError checks cross VM
and runtime realms. Exact source and MutationObserver presence are checked.

Native event subclass tests suppress reporter drawing to finish. Outcomes stay
provisional until the pre-parsed host is checked against the browser.

The npm at-target event fixture uses the runtime MessageChannel polyfill. The
worker checks private paired-port records in two fresh runtime Windows, the
selected mode's event order, and queued message delivery in both directions.
It requires privately registered runtime constructors and pins the runtime port
sender and EventTarget methods before those checks.
Scoped spec constructors may differ between Windows. The check rejects host or
unbranded ports and broken delivery. It does not prove structured cloning,
transfer, cross-realm delivery or full MessagePort conformance. All npm outcomes
stay provisional; Chrome failures remain uncomparable.

The separate `surf-frame-worker.mjs` runs one pinned iframe fixture as provisional
Surf evidence. It does not contribute to standalone browser-env totals. It records
the binary hash, the appended harness capture, the permissive unload policy and
the empty favicon response. Results stay incomplete until the Surf build and
frame lifecycle are independently verified. Cleanup waits for the direct Surf
process only; it does not prove that descendant processes have exited.

The npm stopImmediatePropagation fixture forwards a thrown single-test error
through a synthetic error event. Its results require this host evidence and
remain provisional.

The npm window composed-path and stopImmediatePropagation hosts first verify
that listener throws reach the test harness. They reject the run if they do not.

The npm TouchEvent createEvent fixture records whether ontouchstart is exposed.
Chrome and native use the absent branch; npm outcomes remain provisional when
its feature branch differs.

The native shadow-removal Range query route pre-parses the fixture, supplies a synthetic `document.location` and dispatches `load` after scripts. Both query variants are exact pinned inputs. Its results are provisional classic-host evidence and do not establish native navigation, location or parser timing.

Generate a shared DOM list with `battery-plan.mjs --wpt PATH --preflight --full`
and save its JSON. Pass the same file to each WPT battery with
`--common-selection PATH`. Only variants ready on all three hosts are selected.
The runner rejects stale plans and records the file hash; comparison and coverage
reports reject mismatched hashes. Preflight readiness still does not prove execution.

Native Range appendData and insertData mutation fixtures use the pre-parsed classic host, so results remain provisional. In a local probe they matched all 384 and 382 Chrome 158 subtest outcomes in 11.3 s and 9.9 s respectively under shared load. Their exact pinned routes have a 30 s probe budget and a 35 s outer budget; timeouts remain visible. The exact deleteData fixture has a 55 s inner and 60 s outer budget: a source-built native run completed 564 matching Chrome IDs in 33.7 s. Its results remain provisional and timeouts stay visible. The replaceData fixture timed out at 45 s and remains unsupported.

The npm XML adapter builds a bounded XHTML tree with the pinned `saxes` test
and `xmlchars` dependencies. It runs only exact reviewed post-parse DOM
fixtures, accepts only the bare `<!DOCTYPE html>` declaration, rejects other
DTDs. It records that attribute namespace metadata is retained. All npm XML results
remain provisional and uncovered. Install dev dependencies to use this adapter.
The `npm-xml-tree-control.mjs WPT_ROOT CHROME PLAYWRIGHT_DIR` command compares
reviewed trees with scripts blocked; it compares attribute names, values, and
namespace metadata. Input-encoding metadata is not modeled.

The native `MutationObserver-takeRecords.html` route schedules each pinned
fixture script in a separate zero-delay virtual task. The V8 host drains its
microtasks between tasks. Its results remain provisional: these task boundaries
are a host adaptation, and old results without checkpoint evidence are invalid.

The native default `:active` fixture uses a preparsed document without activating
input. Its focus host is not probed. Pass and fail results remain provisional.

The XML `Node-contains` fixture conditionally tests document fragments. The npm
and native hosts record whether `createContextualFragment` exists before its
scripts run. Old reports and reports that lack this evidence remain unverified;
passing results from these adapted hosts are provisional.

The local `abort/event.any.js` and `abort/AbortSignal.any.js` routes require a
four-part listener sentinel. It verifies assertion delivery on fresh and
already-aborted signals. Old reports without that evidence remain unverified;
all local outcomes remain provisional.

The pinned `legacy-pre-activation-behavior.window.js` local routes require a radio change listener sentinel. It must record the exact WPT assertion failure before the fixture runs. Old results lack this proof; both local outcomes remain provisional.

The two pre-stopped event fixtures require a separate WPT sentinel for an unstopped `foo` event on the same table path. Both local host outcomes remain provisional; prior reports lack proof of listener delivery.

Native `Node-cloneNode.html` runs with WPT report drawing suppressed. Its exact
fixture and harness closure are pinned; all native results remain provisional.
The fixture creates detached nodes and does not inspect the report document.
A source-built local probe produced 135 IDs matching pinned Chrome 158: 132
passed and three failed. This is host evidence, not final release certification.

The npm XML base clone fixture uses its runtime DOMParser in a split Window
host. The exact source and harness closure are pinned. Its results remain
provisional. Chrome 158 fails the XHTML shallow-clone subtest, so that paired
result is uncomparable; the local npm run also fails the non-HTML base subtest.

To keep a previously frozen source/URL set, pass its inventory with
`--frozen-selection PATH` alongside the newly generated `--common-selection`
plan. The runner verifies the frozen inventory's revision, unique pairs and
list digest, then rejects a refreshed selection that adds, drops or changes a
pair. A held or failed-preflight case must be fixed before the full frozen run.

The exact `NodeList-Iterable.html` local routes use a source-pinned loop-count
guard and a captured WPT assertion sentinel. The guard checks the loop in the
original fixture, since an empty iterator can otherwise make that subtest pass
without executing its assertions. Both local outcomes remain provisional and
saved results without this evidence are rejected. Reporter output is suppressed
to prevent the sentinel from changing the fixture's paragraph collection.


For a long WPT battery, pass `--journal PATH` to create a new JSONL journal.
The runner writes and syncs each finished variant before the next starts. It
records the selected variant list, source identity and binary hashes in the
header, and writes a final marker only after checking source and binary hashes
again. The path must not already exist. Inspect an interrupted file with
`node harness/dom-wpt/run-journal.mjs PATH`. The inspection output is not a
battery report; partial work is not accepted as a completed run. The journal
preserves work but does not automatically resume it.

Pass `--build-provenance PATH` with JSON containing `sourceCommit`,
`trackedDiffSha256`, and a `commands` object with nonempty `parser`, `css`, and
`native` build commands. The source values must match the run. The result
records these as caller-supplied claims, not proof linking binaries to source.
The runner hashes root and `native-css` native addons and all supplied probe
binaries; the build record and release procedure must establish their origin.

The two exact processing-instruction attribute fixtures use suppressed reporter
output in browser-env, with pinned source and harness hashes and an assertion
delivery sentinel. Their results require provisional classic-host evidence; old
reports without that evidence are rejected. This adaptation does not implement
processing-instruction attributes or turn failing subtests into passes.

The local npm and browser-env routes for `HTMLCollection-iterator.html` use
a source-pinned count guard and a captured WPT assertion sentinel because the
original for-of row can pass on an empty collection. Old local reports fail
closed. Guarded results remain provisional; Chrome uses the original fixture.

The local npm and browser-env routes for `DOMImplementation-hasFeature.html`
use a source-pinned generation-count guard and WPT assertion sentinel because
the outer test can pass without registering inner tests. Old local reports fail
closed. Guarded results remain provisional; Chrome uses the original fixture.

The local npm and browser-env routes for `DOMImplementation-createDocumentType.html`
use a source-pinned generation-count guard and WPT assertion sentinel because
the outer test can pass without registering inner tests. Old local reports fail
closed. Guarded results remain provisional; Chrome uses the original fixture.

The local npm and browser-env routes for `DOMImplementation-createDocument.html`
use a source-pinned 214-callback guard, 434-row check, and WPT assertion
sentinel. Old local reports fail closed. Guarded results remain provisional;
Chrome uses the original fixture.

The exact generated `Event-isTrusted.any.js` and
`Event-dispatch-listener-order.window.js` Window routes supply their pinned
page titles and check delivery of a failing WPT assertion. Old local reports
fail closed; new reports remain provisional and preserve actual test failures.

The native `getElementById-namespaced-id.html` route opts into the standalone
byte-backed File/FormData host only for the pinned fixture and testharness. A
pre-test check covers File brands, copied bytes, form-entry construction and the
`formdata` event. The probe must report the native host marker and the check
must pass. Both passes and failures remain provisional: File streams, the full
Web IDL surface and general browser-host parity are not established. Results
from older probes lack this proof and are not confirmed coverage.

The npm `Event-initEvent.html`, `Event-subclasses-constructors.html`,
`CharacterData-appendData.html`, `CharacterData-substringData.html`,
`Range-comparePoint-2.html`, `Range-intersectsNode-binding.html` and
`StaticRange-constructor.html`, `TreeWalker-acceptNode-filter.html`,
`CustomEvent.html` and
`Event-constructors.any.js` routes
run their pinned original scripts in a child process in the npm runtime's Node
realm. The runtime's thrown TypeErrors and the test script's TypeError are the
same intrinsic; the adapter does not replace TypeError or translate exceptions.
The runtime Window remains distinct from Node's actual global object. The host
also retains Node globals and uses a pre-parsed document, so both passes and
failures remain provisional. The StaticRange case also uses the runtime XML
parser; general XML parser parity is not established. The generated Event case
uses its pinned metadata title in a pre-created document. The pinned route checks the exact three-resource
closure (including the TreeWalker helper), subtest names and count, an
intentionally failing test, a foreign-realm
TypeError assertion, and listener assertion delivery. CustomEvent also requires
its own failed-listener assertion sentinel. Old split-VM reports lack
this evidence and remain unverified.

`host-route-control.mjs` checks a reported assertion sentinel against one
manifest entry and refuses missing, changed, or duplicate results. It never
certifies a fixture. The caller must independently verify the full manifest,
selection digest, source, artifacts and measurements before using its output as
evidence; a matching digest alone is not provenance. `host-route-workers.test.mjs`
is an opt-in local mechanism test using a synthetic one-row manifest and
in-transit hooks. It checks authored npm, native document and Chrome workers,
including a deliberately dropped sentinel. It does not certify those hosts or
any fixture. Set `WPT_ROOT`, `WPT_NATIVE_DOCUMENT_PROBE`, `WPT_CHROME` and
`PLAYWRIGHT_CORE` to run it with local artifacts.

The npm `querySelector-empty-id.html` and `querySelector-id-nth-child.html`
fixtures use the split Window host with a unique, pre-parsed ID staged into the
script context. The exact fixture and harness closure, subtest names and a
failing assertion sentinel are checked. Staging is a host adaptation, not
proof of Window named-property behavior. Old reports lack this evidence;
passes and failures stay provisional.

## Explicit conformance runs

`battery-run.mjs --engine npm|browserEnv --dom-conformance chrome-158|spec`
selects policy for that run. Omission retains `chrome-158`. Chrome controls have
no turbo-dom mode. Use the same refreshed common plan and frozen selection for
both candidate runs. Each journal and final report records the selected mode.

The worker process gets a trusted harness setting. npm passes it to each
`createEnvironment` call. Rust probes set the typed V8 context slot before
installing the DOM, including snapshot contexts. Each host checks a registered
PI distinction before authored WPT execution and emits a separate fd3 trace
control. Completed rows without that control become harness errors. Existing
probe binaries without mode support cannot establish new mode evidence.

Use `battery-compare.mjs candidate-chrome.json chrome.json` for the existing
qualified pinned-Chrome comparison. It rejects spec candidates. Use
`battery-spec-report.mjs candidate-spec.json` for original WPT assertion scores.
The spec report accepts no Chrome input, applies no deviation suppression, and
counts named WPT subtest statuses from valid completed or incomplete variants.
Timeout, not-run and failed-precondition statuses stay counted. `observedCounts`
retains every raw status, including observations from invalid or interrupted
adapters; those rows do not inflate the verified score.
Host assumptions remain visible alongside the score; a mode name does not
prove full DOM conformance.

Reviewed conflicts with the current DOM/HTML standards now have a separate
`EXPECTED FAIL` classification. The exact source/revision/resource/name/status
manifest and failure-message hashes are in `strict-expected-failures.json`;
missing or stale evidence fails closed. Raw `counts`, `observedCounts`, WPT
statuses and messages stay unchanged. `expectations.counts` separates expected
failures, unexpected failures and XPASS. A listed test that starts passing is
XPASS, not an expected failure. Chrome comparison does not use this strict list.
Add `--check` to `battery-spec-report.mjs` to exit nonzero for unexpected failure,
XPASS, or incomplete/unverified execution. Normal report generation remains
available without that gate. See the [standards review and frozen baseline
replay](../../docs/evidence/dom-conformance-v0.8.11/strict-wpt-expected-failures/README.md).


The removed-elements selector fixture contains a short-lived `img src="foo.jpg"`.
That path is absent from both the pinned WPT tree and working tree. Chrome may
request it before replacement. The Chrome route admits only its exact main-frame
Image GET and genuine HTTP 404, with the fixed fallback body hash and length. A
separate source-hashed manifest pins the authored file, both harness helpers,
variant, and absence checks before and after execution. It does not add a fake
image to the resource closure or suppress other 404s. The request may be canceled;
when observed, at most one matching response is accepted and its raw bytes stay
in delivery evidence. These bounded controls are not a full battery result.

The npm classic host keeps its preparsed document and suppressed reporter
provisional. Its 23 pinned classic sources now require nine captured, intentional
WPT assertion failures after authored scripts and before host completion. The
guard covers every assertion family used by these source/helper bytes. Exact
reserved names, failure status and full messages are retained in a separate
classic-host receipt; only those nine validated internal rows leave the authored
result list. Missing, changed, swallowed or duplicate guard rows reject the
receipt. Old model-only receipts stay unverified. This proves failure callback
delivery, not browser parser timing, Window identity or error-realm equivalence.
The host clears its own Node timer handles when execution ends, including errors.

The frozen npm authored host audit found 197 source-pinned routes without a prior
host receipt. These now require a measured VM topology receipt before the first
authored script. It records that `window` is the context global while
`document.defaultView` is the runtime Window, confirms both share the runtime
document and Node constructor, and verifies a genuine runtime TypeError belongs
to a different realm. The guard neither aliases Error constructors nor changes
WPT scripts, helpers, setup, assertions, parser order or document output behavior.
The v3 receipt also requires the actual VM intrinsic error prototype and native
constructor, without relying on replaceable `instanceof` behavior. Joint, proxy
and script constructor aliases fail closed. The held v1/v2 receipts are rejected. The actual Script `this` anchors the VM
global; matching replaceable `window` and `globalThis` aliases cannot certify it.
A changed source, missing/altered receipt or wrong measured topology fails closed.
Both pass and fail rows remain provisional Window-host outcomes, excluded from
ordinary parity totals. This one-time topology measurement does not prove complete
Window behavior, later script mutations, parser timing, browser error-realm parity
or assertion callback delivery for all authored sources. The separate classic and
source-specific assertion guards retain their own scopes.

The three npm generated MutationObserver fixtures now require an execution-VM
receipt, rather than a marker from a fresh second window. Before original source,
one detached-node control checks Promise/observer/queueMicrotask/nested-job/timer
order, actual observer/record/receiver identities, intrinsic VM Promise and Array
constructors, and a real captured WPT assertion failure inside the callback. Its
record array remains explicitly foreign to the VM. Exact internal rows leave the
fixture result list only after validation; original WPT arrays stay intact. The
existing generated topology/resource guards remain required. These observations
stay provisional and do not certify every MutationObserver or scheduler behavior.
The separate takeRecords host keeps its existing scope and is not changed here.

### Full-run postprocessing errors

The frozen full-run controller records strict-scoring and Chrome-comparison command
failures in each run's `analysis` summary. The raw report, partial analysis stdout,
full stderr, return code and output hashes remain intact. Later requested batteries
still execute. After all five runs, `postProcessingFailures` lists the failed run
labels and the controller exits 2. A completed battery is not a successful score.
Build failures, malformed battery reports, source/artifact changes and missing
journals remain fatal. Existing output directories and command logs are never reused.
