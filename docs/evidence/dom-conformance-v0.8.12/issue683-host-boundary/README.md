# #683: scoped AbortSignal ancestry and genuine Node consumers

This is a blocked investigation, not a runtime fix. No production source changed.
The user chose: **Keep Node support; defer #683 open.** Direct native Node interoperability stays unchanged. #683 is deferred to v0.9.0 as design work, not marked fixed or classified as requiring a V8 fork. The raw ancestry failure remains visible.
The baseline is `b8c5e34d0d461963c77624c0894c5b692c01a9e9`.
The independent host is Node **26.11.0**, V8 **14.6.202.34-node.37**, ABI **147**.
Chrome is **158.0.8127.88**, executable SHA256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.

## Observed contract conflict

The current npm Chrome and spec profiles preserve genuine native AbortSignal
ancestry. Captured, unmodified Node Request/fetch accept the resulting Window
signals and preserve the exact abort reason. They fail the original IDL check
that `Object.getPrototypeOf(window.AbortSignal.prototype)` equals
`window.EventTarget.prototype`. The Window EventTarget prototype already has the
required Object.prototype parent.

The approved diagnostic changes only the local Window Signal prototype's parent,
then restores it in `finally`. Under that rebase, the real native signal slots
remain accessible through the captured native aborted getter, but ordinary
native AbortSignal instance membership becomes false. Genuine captured Request
and fetch reject the signal with TypeError. Calling abort also loses the native
`kHybridDispatch` prototype method and throws; this exception stays in the raw
report. This is diagnostic evidence, not a proposed facade or passing fix.

The exact Node builtin `internal/deps/undici/undici` has SHA256
`b12f55252b2f26413e8df444cf8d823fcf0417b9a54703c0be380a07cc184a3a`.
Its `MakeTypeAssertion` uses captured `FunctionPrototypeSymbolHasInstance(I,O)`
(line 4832); `webidl.is.AbortSignal` captures the native interface, and the
RequestInit signal converter invokes that assertion. A custom Window
Symbol.hasInstance or Window Request wrapper cannot alter this saved genuine
host converter. The latter would silently drop the direct-host contract.

For the current distinct, scoped prototype objects, the exact DOM chain ends
Signal.prototype → Target.prototype → Object.prototype → null. It cannot also
contain the distinct native AbortSignal.prototype required by the host assertion.
This describes the current representation and constraints. It is not a claim
that every possible architecture needs a V8 fork.

## Alternatives and scope decision

1. Keep direct native interoperability and retain the explicit ancestry failure.
   This is the current supported behavior. Do not mark #683 fixed.
2. Canonical scoped DOM ancestry plus Window-only Request/fetch adapters can
   preserve a narrower Window API contract, but sacrifices the explicitly
   required genuine captured host consumers. This needs a user scope change.
3. Reuse/migrate to genuine Node Signal/EventTarget interface objects, or obtain
   a host consumer converter that accepts genuine brands without this exact
   prototype membership. Neither is a validated bounded fix. Native constructor
   aliasing is not a drop-in solution: its static abort/timeout/any properties
   are nonenumerable, whereas the Window interfaces require enumerable ones;
   current DOM elements fail native EventTarget ordinary-instance membership;
   native EventTarget.dispatchEvent rejects the current genuine Window.Event.
   A broad interface/event migration must prove descriptors, realms, brands,
   lifecycle and all direct consumers together. No new V8 fork is established
   as necessary or sufficient to change Node's JavaScript converter.

No caller/stack detection, host-global patches, Proxy brand workaround, changed
IDL expectations, V8 fork, native build or shipping prototype patch is adopted.
There is no changed production code and no production coverage claim.

## Fresh controls

The tracked fixture `test/fixtures/abort-ancestry-0812-control.js` has SHA256
`7a5cbecb45067a9f7e51d731d1293fcd10428d4f3fddc7a4d978d545b032130f`.
Its approved collector has SHA256
`efb7436fd88bdeadf0badce2ca6dd485cbf5fd09c682ba11e66c0c10a0b7d566`.
The unmodified recording wrapper verifies Biome formatting, allowlist hash,
Chrome executable/version and fresh output. Chrome has the canonical chain,
accepts Request/fetch with exact reasons, and rejects a Proxy signal. Native
Node26 accepts a Proxy of its own native signal; this difference is retained,
not normalized into a Chrome pass. A separate forged-prototype negative rejects
both its captured native getter and Request in every tested npm profile.

The existing `abort-webidl` and `abort-host-interop` cohort passes **12/12** on
Node26, including the actual localhost in-flight cancellation. The first
sandbox-limited run was **11/12**, with a raw `listen EPERM` fixture failure; its
report is retained separately, not called a runtime failure or pass.

Fresh independent native/runtime GC children use the unchanged bounded GC
control and preserve exact callback/reason counts. On Node26, both families
retain a Request source through abort and release it after Request release.
Node22.24.0 retains the known native persistent-listener source after abort,
where the runtime releases it. Native and runtime Node22.24 suppression controls
both leave Request/fetch uncanceled when the earlier source handler stops the
event; Node26 and Chrome controls cancel. These are host-version diagnostics.
Historical Node22.23.3 receipts remain distinct and unchanged. GC observations
are not browser GC guarantees, conformance credit, or a new runtime defect.

## Original WPT IDL

The existing DOM IDL plan and untouched npm worker use all eight original WPT
resource/interface files at `e4262470e942d456c363f674c6b5eec749845aca`.
Each downloaded byte sequence matches the existing recorded SHA256, including
original testharness, idlharness and webidl2. No shared frozen input was edited.
Both original pass/fail sentinels fire, completion status is zero, and every
name/status/message stays in the raw output. The strict profile has 1504 rows:
1489 pass and 15 fail. The Chrome profile has 1504 rows: 1488 pass and 16 fail.
Both retain this exact raw failure:

> AbortSignal interface: existence and properties of interface prototype object

Its message says the prototype is not EventTarget.prototype. Other failures
remain visible. These already-shipped IDL rows add zero new DOM test credit.
Independent fresh Chrome completes with status zero and the exact same 1504
names, 1488 pass and 16 raw fail. All 13 AbortSignal interface rows pass there,
including the ancestry row that fails in both npm profiles. Chrome's 16 raw
failures are XSLTProcessor (14), ProcessingInstruction length (1), and Document
unscopables (1). Strict npm differs from Chrome on exactly those last two rows
and the AbortSignal ancestry row; npm Chrome-profile differs on Document
unscopables and AbortSignal ancestry. None is rewritten or silently discarded.

The first fresh Chrome IDL attempt loaded testharness after the initial page
load. It produced all 1504 rows but completion status **2 (timeout)**; its report
is preserved and is not qualified completion proof. The approved final capture
uses real parser-blocking external data scripts with the exact original UTF-8
bytes. It binds all eight resources, all four assembled npm script hashes,
registration text, decoded executed script hashes and the Chrome executable,
refuses an existing output, and preserves both sentinels. No synthetic load,
changed timeout, assertion rewriting or result transformation is used. This is
the existing DOM IDL plan, not the whole DOM WPT suite.

## Excluded first draft

An earlier local diagnostic draft briefly changed and restored the native
constructor's Symbol.hasInstance for a spoof negative. This violated the
no-host-patch investigation boundary and is excluded from all qualified evidence.
The draft source and its first uncaught abort error are retained. The final
reviewed fixture never changes a host global; recorded Node/Chrome controls use
only that source. No runtime source was edited by either draft.

## User decision after the recorded investigation

The user requested the full background and then explicitly selected
“Keep Node support; defer #683 open.” The release therefore keeps its current
direct-host compatibility. No Window-only breaking bridge, runtime ancestry
change or host-global patch is adopted. The issue stays OPEN on v0.9.0 for the
separate interface/event design. This user-approved compatibility deferral is
separate from #680/#682's practical native-SDK blockers and #613's fork feature.
The sealed packet predates that decision; its pending-scope metadata remains
historical capture evidence and was not rewritten.
