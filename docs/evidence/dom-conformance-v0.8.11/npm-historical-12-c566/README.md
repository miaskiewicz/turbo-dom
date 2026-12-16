# Historical twelve-slot npm mutation repeat at c566

This bounded replay uses exact clean guarded source `c5668256dbb69167d8287bb7fbf5a9182c438465`, WPT `e4262470e942d456c363f674c6b5eec749845aca`, Node 26.11.0 / macOS arm64, and read-only copies of the fresh c566 full-battery native payloads. The payload hashes, original build/Promise/collection receipts and Node executable hash are retained. No new build or browser run is claimed. The exact c566 replay checkout stayed clean; all 2,765 tracked runtime/harness/native source hashes and four addon hashes match before/after.

The primary replay repeats only the twelve formerly escaped npm `neutralize-assertions` slots: six exact routes, both profiles. The original preload is byte-identical to the historical archive, SHA-256 `237b1b1e14a484c731619111f8b0a2ac4fb5327fbc62d0038eae96c93d2fd90c`. Original slot/config/resource identities are checked against the pinned archive before preparation. Only output paths and current production route/resource arguments are remapped; admission is not weakened. Every slot gets a plain baseline, the exact old preload with operation `none`, and the exact old mutation: 36 actual workers total. All 24 baselines are equivalent and valid. All mutant mode controls are valid; no parse or consumer exception occurs. Inherited `TURBO_DOM_*`/Node instrumentation options are removed before imports/children, with cleared names recorded. Current producers use their default qualified backends, plus the required per-slot mode transport.

## Exact historical result

**10 caught, 0 escaped, 2 unexecuted.** The original strict rule requires actual fault calls before `caught` or `escaped`. Nonzero exits, consumer exceptions, invalid mode or invalid baselines cannot become certified catches. The original 8-second worker cap is unchanged. An exported helper change rejected by the guard with zero replacement calls stays unexecuted.

| Exact fixture / route | Chrome mode | Spec mode | Fault calls per mode |
| --- | --- | --- | ---: |
| passive / events-passive-npm | caught | caught | 59 |
| createDocument contentType / nodes-npm-authored-worker | caught | caught | 1 |
| bubble-canceled / npm-window-event-worker | caught | caught | 1 |
| nullable XML child / npm-xml-worker | unexecuted | unexecuted | 0 |
| takeRecords / take-records-npm-worker | caught | caught | 47 |
| eventPathRemoved / worker | caught | caught | 4 |

Every mutant is rejected as a harness error by the worker/current consumer. That observation does not upgrade the two zero-call XML slots to caught. The archived full sweep and its old twelve escape records remain unchanged; this is a new bounded measurement, not a rewrite or a repeat of all historical families.

## Separate XML late controls

The zero-call XML result has a specific cause. The old hook writes helpers through `globalThis`, which is the runtime Window. The current helper bridge has already copied canonical functions into the VM's own bindings. The original fixture's unqualified `assert_equals` reaches the VM copy, so the exported Window replacements get no calls. The provider-identity check still rejects the change after the fixture, preserving its original one-PASS row.

The existing source-bound current XML guard tests were then run separately on the same clean c566 source: three tests PASS, zero skip, eight actual workers. A late mutation replaces the actual VM binding immediately before the unchanged fixture. In each mode that `assert_equals` replacement is called **twice** and rejected, retaining the original one-PASS row and completion 0. A registration drop is called once and rejected; a genuine DOM getter fault is called once and remains an original raw FAIL with valid assertion evidence. Each mode also has a healthy control. These supplemental tests keep their existing **12-second** worker bound; they are not the original 8-second historical sweep, and do not relabel its two unexecuted slots.

## Packet and limits

The packet retains all 36 primary raw outputs, commands, exact configs and witness logs; the eight separate XML raw workers; reviewed driver and prepared-only history; nine pure classifier checks; four preparation-admission negatives; source/addon/mode identities; all build and independent review receipts; and setup diagnostics. Driver review blockers were fixed before any fixture run. Failed setup paths and original zero-call counts are retained honestly. Saved code is data; the portable verifier does not execute it.

Run `python3 verify.py --source /path/to/checkout` to verify bytes, source hashes and classifications. The original default-supported Node/macOS native path is the measured scope. This does **not** certify all 401 adapters, native/browser routes, other fixture variants, other mutation operations, temporary restored mutations, continuous whole-body integrity, sandbox safety, other Node versions, WASM or foreign platforms. Remaining full-host and broader historical-sweep work stays open.
