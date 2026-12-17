# Five DOM WPT runs on 7d7e2bba6

All five runs completed all 451 variants on
`7d7e2bba6c7aab4c6b144e83e6c9781e193a64d4`. No case timed out or
reported a harness error or an unsupported outcome. Every run used
WPT `e4262470e942d456c363f674c6b5eec749845aca` and the same 588 resource
hashes. The new 50 variants yielded 5,489 passes in each run.

| Run | Raw pass | Raw fail | Review |
| --- | ---: | ---: | --- |
| Chrome 158.0.8127.88 | 52,218 | 319 | 192 reviewed conflict signatures and 127 other WPT failures |
| npm default | 52,218 | 319 | All 451 named status and resource sets match Chrome |
| Rust default | 52,218 | 319 | All 451 named status and resource sets match Chrome |
| npm strict | 52,345 | 192 | 192 exact expected failures |
| Rust strict | 52,345 | 192 | 192 exact expected failures |

Strict runs had no unexpected failures or unexpected passes. The separate
historical Chrome comparison matched 318 failure messages exactly. One
XHTML document clone error contained a different loopback port. Raw error
messages are preserved. No adapter guard failed.

The conservative comparison classified 436 variants as comparable and
15 as uncomparable per default engine. Host limitations include virtual
clocks, staged frames, split Window environments and lifecycle simulation.
Raw status agreement does not establish full browser fidelity or a
normative DOM coverage percentage.

The controlled release build used two jobs, an isolated copy-on-write
cache and the existing V8 SDK. Tests ran serially across the five modes
with the original budgets. The packet includes the complete raw reports
and journals, build metadata, commands and comparison summaries. The
local run directory retains binaries and duplicate raw comparison views.
No cold-build or fully hermetic attestation is made.

The manifest taken after parser build and before WPT execution matched
the final manifest byte for byte. It covers 6,701 tracked blobs, 21,733
npm dependency entries and both generated crate trees. The build checked
the tracked Git state and direct inputs separately at startup.

The release revisions `534c3c84d` and `e186baa0c` each change only 14
Markdown files relative to the tested revision. The other 6,687 tracked
blobs match in path, mode, Git ID and SHA-256. See
`tools/release-equivalence.json` inside the packet. Neither later
revision was rebuilt or rerun here.

Run `node verify.mjs` to validate the packet hash, raw reports and
journals, selection, counts, default parity and strict review. The
verifier checks consistency of the retained evidence. It does not run
Chrome or rebuild either engine.

The standalone [strict fixture](strict-fixture.json) is a byte-for-byte
copy of the reviewed ledger at the tested commit. The verifier checks
its digest against both the run summary and the tracked source manifest.
It checks each strict failure by variant, name, status and message hash.
The frozen selection and resource hashes are stored inside the packet.
No live repository files or external downloads are needed to verify it.
