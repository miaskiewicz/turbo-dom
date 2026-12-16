# Interim post-guard five-lane WPT run

Tested source: `08859b4017e20f0771d9055261e592dd1cc517d8`. This run includes the npm owned-global guard fix. Other release work continued later; this is interim evidence, not final-release proof. The preceding failed source11316 diagnostic remains in its own committed packet.

| Comparison | Raw pass | Raw fail | Result |
| --- | ---: | ---: | --- |
| npm Chrome mode vs pinned Chrome | 52,218 | 319 | All451 named/status/resource multisets match |
| npm strict mode vs reviewed WPT | 52,345 | 192 |192 reviewed expected conflicts; zero unexpected or XPASS |
| Rust Chrome mode vs pinned Chrome | 52,218 | 319 | All451 named/status/resource multisets match |
| Rust strict mode vs reviewed WPT | 52,345 | 192 |192 reviewed expected conflicts; zero unexpected or XPASS |
| Pinned Chrome vs reviewed WPT | 52,218 | 319 |192 exact reviewed conflict signatures;127 other raw WPT failures pending per-case standards review |

All five lanes completed all451 sources with zero harness errors, unsupported outcomes, or timeouts. All independently revalidated adapter guards passed. The added50 sources completed in every lane:5,489 passes, zero failures. Historical Chrome expectations retain318 exact failure signatures plus one unmatched loopback-port message difference; no message normalization is used.

The same pinned WPT revision `e4262470e942d456c363f674c6b5eec749845aca` and Chrome158.0.8127.88 were used. Build receipts retain exact executable/addon hashes. Build jobs were capped at two; all five lanes ran sequentially. The isolated target used a copy-on-write prior cache, so no cold-build claim is made.

Adapter limits remain. Blank/resource frame hosts cover first static same-origin fixture navigation and lifetime, not general iframe reloads. Script-tree native names come from genuine inherited Window lookup; npm delegates live reads/writes to its privately owned Window after unique-ID/collision checks. Required provider receipts are checked. Split-global bridges do not establish full WindowProxy has/delete behavior. Provisional, virtual-clock, frame, Window, load, and classic-host results stay separately qualified in the comparison. No normative DOM coverage percentage is claimed.

Raw reports and matching journals remain unchanged in this packet. The initial comparison had a stale script-tree scope description copied from the earlier run; it is retained under `comparisons-initial-stale-scope-description`. The corrected reporter uses the same raw results and current frozen helper guards. Canonical corrected summary SHA256:`17b05af8aa06917de832c22709004f1a4db34bdf46e5fc31187a87b2f06a799d`.

Run `node verify.mjs` to check packet/file hashes, reports against journals, selection, raw counts, named status parity, guards, and strict acceptance. This checks consistency, not a browser rerun or independent producer attestation. Executable binaries and SDK archives are excluded; their identities and exact commands are retained.
