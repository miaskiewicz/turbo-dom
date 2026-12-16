# Standard JS/WASM HTMLCollection fallback

Source `babadd5be7188b7fdb4bc17e9fe9bc53fe829356` is based on registry refresh `d1c290f04`. It fixes seven genuine standard-profile failures: six strict indexed writes and one readonly named definition. The existing immutable owner profile selects the behavior. No V8 fork, native payload, test rewrite, adapter bypass or inferred caller strictness is used. NodeList and native HTMLCollection behavior remain unchanged.

The JS Proxy now rejects readonly indexed writes in spec mode. The engine supplies the real TypeError for strict syntax. An unsupported index with a distinct receiver still gets ordinary receiver behavior. Defining a supported name rejects unless a true own descriptor already exists; real descriptors retain ordinary rules. Tests cover live adoption, private owner selection, supported and absent indices, direct and derived receivers, ordinary expandos and descriptor invariants.

This follows current [Web IDL Set](https://webidl.spec.whatwg.org/#legacy-platform-object-set) and [DefineOwnProperty](https://webidl.spec.whatwg.org/#legacy-platform-object-defineownproperty), checked on 2026-12-16 against the 7 December revision. The existing `htmlcollection-native-mutation-quirks` decision now also describes the fallback standard policy. Its historical ID is retained. The pinned 72-case Chrome control remains unchanged; the 24 complete readonly observation rows have explicit standard Reflect-result adjustments and pass through both native-parser JS and WASM backends.

## Targeted results

Each route uses the current plan and real dispatch for 12 unchanged original variants in both modes. The baseline report is retained beside the new reports, with exact resources, names, environments, stdout, fd3 receipts and prepared outcomes.

| Backend | Spec | Chrome158 |
|---|---:|---:|
| Explicit JS before | 102 pass / 7 fail | 101 pass / 8 fail |
| Explicit JS after | 109 pass / 0 fail | 101 pass / 8 fail |
| Native auto after | 109 pass / 0 fail | 108 pass / 1 fail |
| WASM, addons disabled | 109 pass / 0 fail | 101 pass / 8 fail |

There are seven spec gains and zero regressions. All native-auto and Chrome fallback statuses stay unchanged. The stronger WASM replay has 48 real workers, each with explicit `--no-addons` argv and `TURBO_DOM_PARSER=wasm`; an exit-only observer records the actual shared-library inventory on fd4. Every inventory has zero addons, and every fd3 stream lacks a native backend receipt. Both explicit JS and untouched auto choose the fallback. No full401 result is claimed.

The 23 focused tests pass without skips, including the native 72-case and GC tests. The required isolated NAPI build passes. The final normal hook reports 2480 tests, 2477 pass, zero failures, one existing skip, two existing TODOs; 100% lines/functions and printed97.41% branches. Failed runs remain packed: a release Rust-format marker-pointer mismatch was fixed by the independent base commit; a later PI deep-tree child timed out under overlapping host work. That unchanged PI file then passed7/7 in6.7 seconds, and the final hook passed after the other full gate ended. The preexisting text-control TODO remains a TODO.

## Limits and replay

Chrome158 accepts quiet Reflect mutations while rejecting their throwing forms. A JavaScript Proxy receives no `ShouldThrowOnError` bit. Changing its one result to force the seven Chrome assertions to pass would regress the pinned quiet Reflect observations. The qualified optional native backend has the genuine engine bit and fixes those seven; pure JS/WASM Chrome fallback retains this documented limit. Its eight raw failures include the separate intentional Chrome inherited-name-write mismatch. No whole fallback platform-object parity, private backing rewrite, new native platform or distribution guarantee is claimed.

`manifest.json` binds 1091 source/test/harness files and all16 packed records. `raw-proof.json.gz` retains 96 final workers, baseline results, exact controllers and inventory observer, focused/build/gate logs and the historical failed attempts. Run `node docs/evidence/dom-conformance-v0.8.11/npm-htmlcollection-fallback/verify.mjs --source .` against this exact source. The verifier checks all packed bytes, source identity, original resources/names/statuses, seven gains with no regressions, mode receipts, explicit WASM commands and every empty addon inventory. Omit `--source` for the portable artifact-only checks.
