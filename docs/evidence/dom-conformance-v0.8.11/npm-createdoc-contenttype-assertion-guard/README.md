# Authored createDocument assertion guard

Source: `d9634dd3507d754fe1636fb4cf95d67ccefadeeb`, based on shared guard `2ca46971e`. This adds one exact source/name entry and tests. The shared worker, cohort, WPT assertion bodies and statuses stay unchanged.

Scope is `dom/nodes/Document-contentType/contentType/createDocument.html`, in Chrome158 and spec modes. This is the authored **VM** route. It is not the distinct Node-main `DOMImplementation-createDocument.html` route. Live witnesses show one target VM call, zero target main calls, a real VM parsing context, and the actual global/window/self/document roots. All 13 canonical assertion controls pass on healthy runs.

## Escape and repair

The byte-identical historical sweep preload (`237b1b1e…2fd90c`) was replayed before and after the guard. Before, it replaced the actual assertion function, made one real assertion call, and produced one raw PASS with a complete result in each mode. After, the same applied fault and one call still leave that raw PASS visible, but the canonical proof rejects the run as `harness-error`. Original completion is retained; scored completion is null. The historical archive and counts are unchanged.

The 17 final worker records include two healthy VM-root controls, late assertion replacement, hidden genuine SVG factory faults, altered registration, private-output prototype poisoning, early assertion replacement, a visible genuine factory failure, dropped output rows, and altered helper bytes. The early replacement stops before fixture execution: zero assertion calls is expected. It is not an exercised original-host fault. The genuine wrong-namespace factory alone leaves an original FAIL with valid proof; the guard does not filter product failures. Dropped output rows are rejected by exact consumer inventory. Malformed null rows are checked by the scoped validator; raw retention tests use well-formed WPT rows.

Healthy original rows and resource hashes match the retained Chrome158 oracle from `full-mode-5dc23323e`. This packet does not contain a new Chrome capture. The archived contract pins the 13 names/messages and capture hash. Measurements occur before and after the fixture, not continuously through all guest code.

## Gates and retained failures

Final focused tests: 4 pass, zero skip. Full enabled harness v3: 1,062 total, 1,050 pass, zero fail, 12 existing optional skips. Required normal hook: 2,529 total, 2,526 pass, zero fail, one skip and two existing TODOs; 100% lines/functions and 97.38% printed branch coverage. This full harness is not a new 401-variant battery or browser certification.

The initial focused expectation failure is retained. It incorrectly expected a generic consumer to retain a malformed null row; the new test was corrected without a production change. Full v1 failed under restricted loopback (EPERM). Full v2 also failed; system sleep transitions overlap it. Power records do not establish the cause of each failure. Published power records are scoped excerpts: only own caffeinate assertion and needed state/cause/duration timestamps remain. Unrelated process, device, network and battery details are omitted; full originals stay local. V3 used authorized loopback and an observed `caffeinate -i` assertion after full wake. All timeout budgets stayed unchanged. Earlier logs remain packed rather than replaced.

Local payload hashes are recorded at seal. These are existing local copies; no fresh native build or foreign-platform proof is claimed. Before-run executable paths were recorded, but binary hashes were not separately captured then. Source hashes bind the listed closure, not every external tool or dependency.

Run `python3 verify.py --source /path/to/turbo-dom` from this folder, or omit `--source` for the portable packed-data checks. The verifier reads only. It checks the closed archive, source hashes when supplied, live fault witnesses, raw rows, resource ties, mode traces, original Chrome rows and final gate footers. Independent source review cleared this bounded change before this docs seal.
