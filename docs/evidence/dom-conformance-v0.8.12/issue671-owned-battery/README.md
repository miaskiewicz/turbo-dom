# #671 battery realm fix; portable reflection remains open

Base: `70a2593b100352a44d7c1c3f5ec2728f650be134`.
This follow-up changes only harness routing/evidence/tests. No shipped runtime,
C++ host, V8 fork, native sidecar or WPT resource changed.

The guarded battery route previously constructed a separate Window, copied its
keys into Node and explicitly certified `windowIsGlobal:false`. The dedicated
batch7 token-list runner already used an owned Node global. The battery now uses
the same existing owned-global constructor for this one source. Other cohorts
retain their prior construction. Both startup and post-fixture checks require
Window/self/document.defaultView identity with the actual Node global. Evidence
has a distinct model and rejects the old split-global claim. The guarded
iteration/callback counts, captured assertion failure, foreign-error rejection,
Array intrinsic checks and all six original WPT names remain intact. Guarded
battery results remain provisional; owned-global identity alone does not grant
browser-host conformance or erase raw failures.

## Checks

Node26.11.0, using APFS copies of previously proved batch1 parser/CSS/optional
host assets and read-only dependency access. No build or browser was launched.
The frozen WPT root is `.evidence/release-0.8.12/wpt-inputs`; all three resource
SHA256 values were checked against `suites/tokenlist/resources.json` first.

For each native/WASM parser and chrome/spec policy pair, this command passed
8/8 tests, zero skips. Each positive run retained six passing original WPT IDs.
The controls include lost/swallowed callback assertions, altered Array methods,
foreign intrinsic substitution, changed source bytes/resources/inventory, root
escape, and replacement of the actual Window during the fixture. The last fault
retains six observed rows and reports unsupported instead of certifying them.

```sh
WPT_TEST_ROOT=/absolute/frozen/wpt-inputs \
TURBO_DOM_WPT_CONFORMANCE=chrome TURBO_DOM_PARSER=native \
WPT_HOST_CONTROL_OUTPUT=/absolute/fresh/output \
node --test harness/dom-wpt/npm-tokenlist-same-realm.test.mjs
```

The evidence validator unit map measures100%lines,100%branches,100%functions:

```sh
node --experimental-test-coverage \
  --test-coverage-include=harness/dom-wpt/npm-tokenlist-same-realm.mjs \
  --test harness/dom-wpt/npm-tokenlist-same-realm.test.mjs
```

The unchanged targeted runtime/guard cohort passed20tests with two optional
Rust-probe/manifest tests skipped because their separate inputs were not supplied.
It includes all211 previously pinned native indexed controls, token conversion,
brands, reset/adoption, inherited indices and cross-window method borrowing.
No claim is made that the skipped Rust probes ran, nor that the whole shared
battery worker has100%coverage. There is no new handwritten shipped production
code in this change.

`controls.json.gz` retains four complete fault-control capture sets, exact
changed-source hashes, the portable witness source and its observed output.
Historical batch7 proof is unchanged. The normal commit hook passed on
`134527c24e6ae66102d5a60c899e521df191664d`: 2,816 passing tests, zero
failures, seven existing optional skips and two existing TODOs; runtime
line/function coverage 100%, branch coverage 97.53%. Two missing-asset guard
failures were preserved before the untouched gate passed. No gate was bypassed.

## Remaining portable blocker

The existing Chrome158 v3 control row with `data:'a', key:'0', descriptor:3`
uses `{value:'x', configurable:false}`. Chrome reports Reflect definition success,
but keeps the live readonly index descriptor configurable and value `a`.
After a real class change the index must continue to follow its owner.

A Proxy cannot truthfully reproduce this:

```js
const proxy = new Proxy({}, {defineProperty() { return true; }});
Reflect.defineProperty(proxy, '0', {value:'x', configurable:false}); // TypeError
```

An explicit nonconfigurable definition cannot be accepted by a Proxy unless its
target has a matching permanent property. Materializing that property then makes
Chrome's configurable descriptor and changed readonly indexed value impossible:
lying about either causes another engine TypeError. The saved witness checks
both invariant failures and the actual npm JS fallback in both profiles. The
fallback safely returns false, retains live values and remains extensible.

Reflect and Object.defineProperty also share the same Proxy define trap, while
the pinned Chrome exotic host differentiates their quiet/throwing behavior.
No call-stack/caller detection, global Reflect/Object replacement or synthetic
function-source patch is an acceptable solution.

Safe options are to keep the explicit portable divergence, or qualify a genuine
native exotic host on more runtime/platform targets. The current native host is
qualified only for Node26.11.0/V814.6/ABI147 Darwin arm64. WASM, injected parsers,
other runtime builds/platforms and forced JS retain the documented fallback.
Changing that support contract needs actual host ports and their native branch
coverage, not a pure-JS descriptor workaround. Therefore #671 remains partial
and must not close from this battery-only fix.

## Approved v0.8.12 availability scope

The user selected exact behavior on qualified native hosts. Exact indexed
reflection is promised only when the documented native backend is selected
and its actual admitted binary/runtime configuration is available. The safe
portable JS fallback remains explicit; universal pure-JS Chrome exotic-object
parity is not promised. This does not certify new native targets or change
fallback behavior. Final qualified native Chrome/strict battery attribution
and a verified current Rust document-probe run are still pending. #671 stays
open until that acceptance evidence is complete and its scope is recorded.
