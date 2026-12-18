# DOM next50 evidence

Tested source: `02b4cee6be72733ee91cfaa4b91f42475ae43fba`.
Merged source: `07cd5070867f4423a4ecc876189aa571346d2df5`.
This evidence commit changes docs only. Later code changes need their own checks.

WPT: `e4262470e942d456c363f674c6b5eec749845aca`.
Chrome: `158.0.8127.88`; executable SHA256
`61c256bd09e73a6a17198764d8c1965b58bc8de140c264f4175e798a087f2d97`.
The packet holds exact commands, build inputs and hashes, five raw reports and
journals, comparison results, guard checks, and retained failed diagnostics.
No executable binaries or SDK archive are stored here. The build was controlled
and local; it was not an independent or fully hermetic attestation.

## New50

All five lanes completed all 50 cases. Each gave 5,489 named PASS observations,
zero raw FAIL, zero XFAIL/XPASS, and zero unexpected, unsupported, timeout or
harness-error outcomes. Both Chrome comparisons match all names, statuses and
resource hashes. Both spec scorers accept. Independent proof guard failures: 0.

| Comparison | Raw PASS | Raw FAIL |
| --- | ---: | ---: |
| npm Chrome profile vs Chrome | 5,489 | 0 |
| npm spec profile vs reviewed WPT | 5,489 | 0 |
| Rust Chrome profile vs Chrome | 5,489 | 0 |
| Rust spec profile vs reviewed WPT | 5,489 | 0 |
| Chrome vs reviewed WPT | 5,489 | 0 |

## Combined451

The union preserves the old 401 and adds 50 distinct sources. All five lanes
completed 451 cases and 52,537 named observations. Unsupported cases, timeouts,
harness errors and failed adapter proof guards: 0.

| Comparison | Raw PASS | Raw FAIL | Review |
| --- | ---: | ---: | --- |
| npm Chrome profile vs Chrome | 52,218 | 319 | All 451 name/status/resource sets match Chrome |
| npm spec profile vs reviewed WPT | 52,345 | 192 | 192 reviewed WPT/current-standard conflicts; 0 unexpected; accepted |
| Rust Chrome profile vs Chrome | 52,218 | 319 | All 451 name/status/resource sets match Chrome |
| Rust spec profile vs reviewed WPT | 52,345 | 192 | 192 reviewed WPT/current-standard conflicts; 0 unexpected; accepted |
| Chrome vs reviewed WPT | 52,218 | 319 | 192 exact reviewed conflict signatures; 127 other raw WPT failures |

The other 127 Chrome WPT failures still need per-case standards review. They
are not all proven current-standard gaps. The separate historical ledger has
318 exact failure-message matches and one retained mismatch caused only by a
local server port in the message. Raw messages and hashes stay unchanged. No
Chrome spec mode is invented. Reviewed conflicts are not raw passes.

## Scope

Passing guarded fixtures does not prove complete normative DOM coverage.
The case map names relevant areas, not every requirement. HTML dependencies and
the two Observable proposal sources keep their own scope.

New50 adapter labels remain provisional for all 50 npm variants and 40 Rust
variants. In the full451, explicit provisional labels cover 411 npm and 138 Rust
variants. No explicit label is not an independent execution certification.

Frame hosts cover pinned first static same-origin fixture navigation and node
lifetime. General connected `src`/`srcdoc` reloads are outside that claim.
One script-tree fixture uses live `getElementById` aliases for `container` and
`target`; its tree assertions are not evidence of Window named lookup or
collision rules. The other six unscopable rows use neither alias. The old four
named-global VM fixtures delegate reads and writes to the genuine Window;
WindowProxy `has`/delete semantics remain outside that bridge.

`Range-mutations-dataChange.html` is outside the final50. Its unchanged 60-second
spec-mode timeout remains a failed observation. A non-qualifying timing run
finished at 62.815 seconds with all 2,808 authored rows passing; this did not
convert the timeout into a pass. `Node-isConnected.html` replaced it with a
distinct connection/lifetime contract. The selected replaceData grid remains.

## Verify

Run `node verify.mjs` in this directory. This checks packet and file hashes,
raw report/journal equality, source identity, exact case sets, mode tags and
counts. It does not rerun a browser or prove an untrusted producer honest.

Comparison summary SHA256:
`0097730d509246437664151ea379ef6ceece61a94e4ec2bae5fc6ea7c5d5b781`.
Packet SHA256:
`f894d509d6544d9d8399b94491573d2d883e215262d77c05a5b1531860b69457`.
