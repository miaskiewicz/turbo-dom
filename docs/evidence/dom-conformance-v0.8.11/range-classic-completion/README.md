# Range classic completion guards

The probe now rechecks its captured URL, opener, parser lifecycle and parser body/tail after `done()` callbacks and queued tasks finish. Previously, a completion callback could change these values after the last lifecycle guard and the probe could still emit its v4 proof. Failed final checks discard results and proof; captured partial rows remain diagnostic only.

The focused Range suites pass all 43 tests with the pinned WPT checkout and native probe, with no skips. The synthetic completion host control has a positive case and eight late-change cases: URL, opener, `document.open()` and body removal, each from completion callbacks and queued timers. It is a host fault control, not a WPT fixture or Chrome parity result. The real WPT harness also checks late completion changes. Existing old/missing/forged proof, parser drift and termination controls still pass.

`five-runs.json.gz` saves fresh runs of all five unmodified source-pinned fixtures. All 33,902 ordered names and statuses match the archived 9a5 Chrome report, with equal resource hashes. `source-identity.json` binds the relevant source files, probe binary, generated V8 input and pinned SDK artifacts. The probe was built directly from this feature checkout using the listed command and the shared target after handoff. These recorded hashes identify inputs and output; they are not independent build attestation.

The v4 model stays provisional. This adds final-boundary checks, not continuous monitoring, general parser timing, navigation, origin security or network fidelity. No fresh Chrome run was made. This does not certify the full 401 selection. The original source-pinned Chrome URL, lifecycle and parser controls remain the comparison basis.
