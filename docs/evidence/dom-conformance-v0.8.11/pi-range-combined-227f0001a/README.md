# Combined PI and Range validation at 227f0001a

This bounded run checks exact clean source `227f0001ac9f9cd08514c7ff5c3f46fa51f31c7e`: Range ownership optimization `3bbbf75fe`, PI current-standard behavior `002660c90`, and PI target-owner adoption `227f0001a`. Release was not modified. Four standard native probes, their unit-test binary, and the npm parser were rebuilt with the existing verified Chrome158 SDK. Authored NAPI loader/type files were restored byte-for-byte. Source and artifact hashes are in `identity.json`.

All 45 selected native checks pass: ten PI/mode/frame tests on normal installs and ten on startup-snapshot installs, twelve ownership-scale tests on each route, and one existing 8,193-record deep adoption snapshot test. That deep test uses pure Rust and has no V8 startup route. Ownership tests include real GC, pending work during conversion, owner/expando retention, observer and Range boundaries. The cross-mode PI test checks cold/warm adopt and import in both directions plus same-mode cached NUL preservation.

All twelve original PI workers complete: three exact WPT files in npm and native, both modes. Each spec engine has exactly sixteen old failures become passes; the main file retains 189 failures documented in `../pi-current-standard/`. Chrome-mode arrays remain unchanged. Every source/name/status row and mode receipt is retained.

All six original native Range cases complete under their original budgets and have exactly the original baseline named result arrays. Inputs, extracted scripts and HTML hashes match the prior Range record. Each case uses a fresh plain isolate. These are completion checks, not a new controlled performance comparison.

| Original case | Mode | Results | Budget | Elapsed |
| --- | --- | ---: | ---: | ---: |
| deleteData | chrome-158 | 564 | 55s | 20.60s |
| appendData | spec | 384 | 30s | 10.22s |
| deleteData | spec | 564 | 55s | 19.44s |
| insertData | spec | 382 | 30s | 10.22s |
| splitText | spec | 116 | 12s | 1.83s |
| Range-set | spec | 10,920 | 12s | 2.58s |

`raw-proof.json.gz` is a JSON map of exact UTF-8 logs, build/controller inputs, original baseline outputs and current worker outputs. `manifest.json` hashes every packed file. `range-runner.mjs` reproduces the six cases from a repository, pinned WPT checkout, matching classic binary and fresh output directory. PI replay uses `../pi-current-standard/run-targeted.mjs`. Frozen local binaries remain at `/private/tmp/pi-range-combined-227-artifacts-v1`; hashes are saved, binaries are not committed.

The native focused processes have a 180-second outer diagnostic limit; none timed out. Native WPT budgets remain 55/30/12 seconds. The stock archives were not changed or relabeled. No full401, native coverage-floor or npm coverage-floor run is claimed here. The npm PI-only host reuses the unchanged frozen stock CSS addon; no CSS behavior is assessed. Document/classic probes use plain isolates; snapshot coverage comes from the explicit native test route. These remain provisional adapted-host results and local build records, not full parity or hermetic attestation.
