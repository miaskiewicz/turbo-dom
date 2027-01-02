# #671 accepted qualified-native scope

The user selected **“Exact on qualified native hosts”**. This supersedes the
universal-portability completion condition in the prior two audit notes. The
pure-JS invariant witness and safe fallback divergence remain valid. No ports,
new V8 fork, Fast API work, or universal exact-reflection claim is promised.
Parent owns the issue scope edit, tested merge/push and eventual closure.

This qualification builds on `134527c24e6ae66102d5a60c899e521df191664d`.
No runtime, C++ or three reviewed adapter files changed during qualification.
The earlier normal hook passed2816tests,0failures,7existing optional skips and
2existing TODOs, with100%runtime lines/functions and97.53%runtime branches.
The evidence validator unit map is100%lines/branches/functions; no new native
production branches or C++ coverage claims are introduced here.

## Exact support contract

Exact pinned Chrome158 indexed reflection is available when the **genuine
qualified native collection backend is selected**. The tested host is:

| Field | Exact qualified value |
| --- | --- |
| Platform/architecture | Darwin arm64 |
| Node |26.11.0|
| Node module ABI |147|
| Node V8 |14.6.202.34-node.37|
| Pointer compression / sandbox |0 /0|
| Host API |2, immutable exports and genuine native wrapper brands|
| Host binary SHA256 |99a327a325b5ea50f0e9f3e7ad170f117113203bb51bd44535432d764b2194fc|
| C++ source SHA256 |864edefd3d30f74ec2922c5bda40fd9968e102aef7b32a2bf55870abcbf8d430|

The copied actual binary and current C++ source match the original build
receipt. The protected original sidecar was read for verification only, never
copied or edited. This is local host qualification, not an assertion that new
cross-platform release CI or target ports ran.

`collectionBackend:'native'` explicitly requires the qualified host; absent or
disabled addons must throw. This works with either the native or WASM parser
inside the qualified Node host. `auto` may select native only with the built-in
native parser. WASM/injected parser auto selection and forced JS keep their
safe, documented reflection limits. A `--no-addons` process using the genuine
WASM parser was refused with `Native collection backend unavailable`; it was
not reclassified as native success.

Chrome profile matches pinned Chrome quiet Reflect versus throwing Object/
strict-write behavior. Strict profile intentionally follows its documented
readonly Web IDL mutation policy. Strict results are not mislabeled as exact
Chrome mutation results.

## Fresh independent Chrome and actual native results

The existing allowlisted `scripts/tokenlist-0812-chrome-control.mjs` was run
through `record-chrome-control.sh` to a new file, with its approved unchanged
source, real cached Biome formatter and pinned Playwright. The wrapper verified
Chrome158.0.8127.88 executable SHA256:
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The first attempt's missing-formatter guard failure is retained; no guard or
source was bypassed. All subsequent recording checks passed.

Explicit genuine-native tests then ran native/WASM parser ×Chrome/spec profile.
Each checked actual parser-binding identity, native token-list and native
Document-children brands, per-Window prototype identity, borrowed methods and
Array iterator identity before executing the211indexed controls.

| Parser/profile |211controls |
| --- | --- |
| Native /Chrome |211/211match fresh Chrome |
| WASM /Chrome |211/211match fresh Chrome |
| Native /strict |211/211match documented strict policy |
| WASM /strict |211/211match documented strict policy |

Strict has109intentional quiet-result differences:108numeric Reflect indexed
definitions and one Reflect.set return false instead of Chrome's true. Tokens,
liveness/descriptors and throwing Object/strict paths remain checked. Nothing
patches Object, Reflect, function source text or caller/stack detection.

Additional actual native checks passed in all four combinations: live iterator
reads after attribute mutation, callback mutation, a real foreign-VM Array
iterator with its own iterator prototype, borrowed calls from a foreign VM,
forged receiver rejection, reset retention, adoption, reentrant string coercion
and invalid-token atomicity. These are behavioural checks; they do not claim
that arbitrary split-VM global topology is a browser Window realm.

## Original six-file battery

The same original8source/resource closure as the wide audit was used unchanged.
SHA256 and Git blob IDs match the pinned dom401 selection. All24npm reports used
`TURBO_DOM_WPT_COLLECTION_BACKEND=native`, captured actual native-wrapper and
conformance attestations on fd3, and used their existing reviewed battery worker
routes. Fresh pinned Chrome ran the same six files through `chrome-worker.mjs`.
Full names, statuses, failure messages and resource hashes were compared.

| File | Each of four qualified npm runs | Fresh Chrome158 |
| --- | --- | --- |
| Element-classlist |1420PASS|1420PASS|
| DOMTokenList-Iterable |6PASS|6PASS|
| DOMTokenList-iteration |6PASS|6PASS|
| DOMTokenList-stringifier |1PASS|1PASS|
| DOMTokenList-value |1PASS|1PASS|
| DOMTokenList-coverage-for-attributes |174PASS,1raw FAIL|174PASS,1raw FAIL|

The175th coverage row is the existing MathML `a.relList` expectation. Independent
Chrome has the exact same status1 and message:

```
assert_class_string: expected "[object DOMTokenList]" but got "[object Undefined]"
```

Its existing strict XFAIL remains visible; the raw Chrome failure is retained,
not invented as a browser pass. All1609named rows per configuration match Chrome
exactly. Zero timeout/unsupported rows or XPASS were introduced. These six files
were already selected/shipped; there is no new DOM credit or whole-battery claim.
Generic battery host adaptations remain provisional, even with exact local
results and actual native backend proof.

`controls.json.gz` retains fresh Chrome211, all42original WPT reports, all24fd3
streams, qualified indexed/lifetime results, the genuine unavailable-host refusal,
source/binary identities, driver sources and logs.

## Fresh Rust proof complete

Parent built and verified the real `wpt_document_probe` on tracked-clean source
`60573aa2173ca91d2b5c1551c4edf5394d2f303a` (tree
`eb6009023648dd878d315101755c94b78ccbffad`). Source and Cargo.lock were unchanged
before/after. Actual Cargo build exit0, compiler-artifact JSON and build logs are
bound by the verified receipt. Rust1.98.0 and immutable Chrome158 SDK inputs:

| Input | SHA256 |
| --- | --- |
| Cargo.lock |c5484821f43eb9f5722ccca32ca435c30238937ad71b7561c4d23a838508ab82|
| SDK archive |c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665|
| SDK binding |d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0|
| Actual probe |8086f326948b819af6cba159727ba873f51829b6f8a037bb1d768956aa660095|
| Verified build receipt |aa8319f76c648415488a3e40e6f73e0c79072411e85aad4760d1bccfc5bde8e4|

The actual build command used `cargo +1.98.0 build --locked --offline -p
 turbo-dom-browser-env --features host-internals --example wpt_document_probe
 --message-format=json-render-diagnostics -j1`. The package remains0.8.11 pending
the separate final version bump; this is intentional, not a0.8.12publication
claim. The immutable555binary snapshot was executed directly, never shared as a
mutable target. Binary and receipt hashes matched before and after all runs.

All12existing `nodes-document-worker.mjs` runs completed with exit0 and fixture
completion0: six original files in each of chrome/spec. Each profile has1608raw
PASS plus the single raw MathML `a.relList` failure, exactly matching fresh
Chrome names, statuses, resource hashes and failure messages. Both native
conformance attestations were checked in actual stderr. The existing strict
XFAIL remains visible; no result was suppressed or rewritten as PASS.

The exact six-file table above therefore applies to **both fresh Rust profiles**
as well as the four qualified npm configurations. Zero unsupported, timeout,
other-status or XPASS results occurred. This is scoped proof on the recorded
source, not a whole-suite or future-HEAD claim. All raw Rust reports, exact
commands, driver source and the actual verified build receipt are in
`controls.json.gz`. No old unknown Rust executable was adopted.

All requirements are now proven under the user-accepted qualified-native scope.
The parent can adopt this evidence, merge/push the tested change, update the
issue's availability scope and close it. The portable divergence remains
explicit; nothing here promises new host ports or universal JS parity.

## Proposed parent issue scope update

“User-approved scope: exact DOMTokenList token/indexed/iteration/realm behaviour
on the explicitly qualified native npm host when that backend is selected.
The portable JS/WASM-only fallback remains safe and explicitly limited for
Chrome indexed reflection. Qualification is currently Darwin arm64,
Node26.11.0/ABI147 with the documented V8/configuration and actual host payload.
No cross-platform host ports or new V8 fork are part of this issue. Retain the
original WPT raw outcomes, the known MathML expectation and both runtime-profile
proofs. All scoped proof, including the fresh Rust receipt, is complete; close
only after tested merge/push.”
