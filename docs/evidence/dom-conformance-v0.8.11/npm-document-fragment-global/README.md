# Scoped DocumentFragment global inventory

Source `c7f2606f4` adds only `DocumentFragment` to the adapter's known globals when the Observable scope makes that existing constructor non-enumerable. Its actual Window property remains writable/configurable and non-enumerable. Explicit opt-out inventories are byte-for-byte unchanged; no other name or relative order changes.

Four unchanged original WPT sources pass in both profiles:150 rows per mode. The before/after replay fixes exactly six `DocumentFragment is not defined` assertions per mode: constructor2, getElementById2, cloneNode1 and SameObject collections1. All other rows retain their prior passing result. Independent current-plan/dispatch replay also passes300/300 rows. No WPT assertions or resource bytes were changed.

Eight product tests cover native default, explicit opt-out, WASM default and supported WASM opt-in across both policies. They copy the real constructor through the public global inventory into a VM, construct a fragment with the right owner, check its unchanged descriptor, mutate its stable live children collection and clone it. This does not activate Observable on unsupported hosts or default WASM.

The normal required commit hook passes2522 tests:2519 pass,0 fail,1 skip and2 pre-existing TODOs. Lines/functions reach100%; the exact integer branch audit clears97.3%. Its489 raw V8 profiles remain local, with hashes and merged runtime coverage retained here.

The guarded before observation was made after integration with `2445fd86a`, temporarily restoring only the exact old global inventory line. All other private host checks and payloads stayed the same. Earlier `c3d2ee481` observations blocked three routes at the old authored Node identity guard; those bytes are retained as historical failures, not positive proof. The broader Reflect inventory proposal was rejected because it duplicated existing exports.

This is local macOS arm64 Node26 evidence with existing genuine payloads. It is not a foreign-platform release claim, full401 battery or complete DOM certification. The full native and npm host limits remain in their separate proofs.

Run `node verify.mjs` for closed-packet integrity and exact before/after checks. Add `--source` only when this checkout should match the captured source anchor.
