# v0.8.8 V8 and Chrome parity: restart checklist

Last updated: 2026-11-29. Working branch: `codex/v088-v8-oracle-sequence` in
`/Users/grzegorz/github-flux/turbo-dom/.worktrees/v088-v8-oracle-sequence`.
This is an active local implementation, not a release acceptance receipt.
Check `git status`, `git log -1`, existing process state and the latest logs before
continuing; never restart a still-running job or overwrite preserved evidence.

User direction: finish implementation, Chrome/parser/render and consumer work
first; **run Linux coverage last**. Coordinate integration into local
`release/0.8.8` with the other turbo-dom chat and do not race its work. Windows
builds and release distribution may be done later. No push, tag or publish from
this V8 lane. Preserve existing artifacts and all recorded evidence. Do not
access or mutate Surf apps, services or fixtures. Downstream network parity is
handed off in `tools/parity/evidence/downstream-network-parity-handoff.md`.

## Verified reference and durable files

- The last independently verified official desktop Stable Chrome for Testing was
  **158.0.8127.88**, revision 1727472, macOS ARM64 and Linux ARM64. Its Chromium
  DEPS V8 revision is `b601a2347f005e8bfadd32f285df97ffba5cf1bd`, V8
  **15.8.62.31**. Before any new V8 build or oracle recording, independently
  recheck the current official Stable release and platform/channel metadata.
- Repeatable process and version-resolution sources: `docs/CHROME-UPDATE-ORACLE.md`.
- Preserved Chrome binary and oracle zip: `.evidence/chrome158/oracle/`.
- Preserved V8 sources, macOS/Linux SDKs, targets and tools:
  `crates/turbo-dom-v8/.download/`. These and `.evidence/` are ignored by Git
  but survive Codex restarts; do not clean the worktree or remove them.
- Mac SDK archive SHA-256 `c0fb08bd40b347ae58583c420193c9a1ef990221c58592d53b796fd2584d1665`;
  binding SHA-256 `d9bd6f77bfcfc6910c68c13c6894b55c4f11773888a4fd786045a6de1fa055c0`.
- Latest preserved origin/main turbo-test binary:
  `.evidence/chrome158/downstream/turbo-test-6f14-final`, SHA-256
  `c82c1c7f4dbb8b0ebeb5b3f95553759dca33738b6dd13d778516d8dd503d1af6`.
  It was built from turbo-dom `6f14eddacd0308f53fcd3c2972075de9a1d0b73c`,
  turbo-test origin/main `82c9c0ff9ac0d79f01a0ade715455016582f8977`, plus
  the preserved local adapter diff SHA-256
  `318142854fd755f257c5badee5ca36db5e922fca7d151cf63904c239c4a56810`.
  The prior binary and target are preserved separately.

## Remaining tasks, in requested order

### #480 V8 upgrade; #383 callbacks; #501 time zones

- [ ] Finish final combined-source macOS and Linux correctness gates and verify
  the actual consumer uses a single V8 graph. The matching SDKs and focused
  callback/time-zone tests have passed locally; do not equate those with final
  integrated acceptance.
- [ ] Integrate locally with current `release/0.8.8` after coordination, and
  repeat checks affected by the combined graph. Windows/release distribution
  remain deferred, not silently passed.

### #300 fast calls and real consumers

- [x] Build the isolated turbo-test origin/main candidate above; single-V8
  dependency check passed.
- [x] Run the UI suite with that exact binary: **485 files, 7,526 tests passed**.
  Log `.evidence/chrome158/downstream/ui-6f14-final-full.log`, SHA-256
  `f5eb2114acaaa15ab61381df51c03dbb407b2632149a4870b1f32bc385499b89`.
- [x] Run the payroll suite using that binary: **2,360 files, 38,445 tests
  passed, 1 skipped**, with one worker. Log
  `.evidence/chrome158/downstream/payroll-6f14-final-full.log`, SHA-256
  `03733349c0006d6121585b1c2da309dc58797eabac5620051217e1fee13872b8`.
  This is correctness for that isolated binary; performance and the separately
  committed turbo-test v0.8.8 release remain to be validated.
- [ ] Coordinate with the turbo-test chat `01a2224c-793d-7e22-bd3f-4c27097dc180`.
  Its v0.8.8 release work was uncommitted at last report. Once it supplies an
  immutable release commit, build an isolated copy against the final turbo-dom
  candidate and run the appropriate consumer suite; do not edit its active
  release tree or overwrite its target.
- [ ] Run a clean matched old/new performance comparison with pinned binaries,
  source, inputs, ABBA pairs and quiet-window coordination. Preserve interrupted
  and contaminated attempts. Do not infer consumer speed or acceptance from
  producer tests or count-only profiling.

### #553 Chrome, parser and rendering parity

- [x] Clean-source producer gate passed at turbo-dom `6f14eddacd0308f53fcd3c2972075de9a1d0b73c`:
  V8 identity, Chrome 158 DOM mutation and window-getter controls, navigator
  fixture integrity and Chrome 156 geometry controls. Report:
  `.evidence/chrome158/producer-gate-6f14-final/report.json`, SHA-256
  `580ecd53d9668cc5f4787c2d14d696bfc6a0d3b1db31691175ac8f8a3b1a699f`.
  Navigator integrity is not a consumer network result.
- [x] On that clean source, five static cases / 67 sampled pixel and geometry
  observations matched Chrome 158; six actual V8 live mutation phases / 24
  geometry coordinates also matched. Logs:
  `.evidence/chrome158/render-paint-6f14-final.log` and
  `.evidence/chrome158/live-mutation-6f14-final.log`. These are scoped samples,
  not full visual or iframe parity.
- [x] Chrome-backed script/module/Wasm syntax tests passed 2/2, HTML UTF-16
  control passed 1/1, and Rust html5lib full-document control passed 1591/1591
  with 200 fragment/script-on cases excluded by that control.
- [x] Compare seven Chrome select-fragment cases structurally in both Rust DOM
  paths, the V8 binding (normal/snapshot), and explicitly rebuilt NAPI/WASM
  backends (14/14, no skips). See `tools/parity/evidence/select-fragment-chrome158.md`.
  Chrome 158 and the npm parser both retain `<input>` in the historical select
  case; the unchanged old html5lib fixture expects otherwise. At the user's
  explicit direction, only that exact case is skipped with a code comment:
  npm conformance is now 1782 passed / 0 failed / 9 skipped. The prior result
  and unchanged threshold are preserved; the other 80 cases in that file run.
- [ ] Complete final normal/snapshot, parser and mutation gates, including the
  required 25-shard mutation sweep and aggregate if applicable. Avoid
  zero-test filters and do not treat runner self-tests as a mutation sweep.
- [ ] Resolve or explicitly hand off the documented pseudo-selector reentry
  limitation (`tools/parity/evidence/pseudo-projection-reentry-553.md`); do not
  claim full parity from the scoped controls.
- [x] Record separate focus-removal follow-up [#587](https://github.com/miaskiewicz/turbo-dom/issues/587)
  in milestone v0.8.8. Its broader focus lifecycle is not claimed fixed here.
- [x] Document downstream network parity rather than touching Surf:
  `tools/parity/evidence/downstream-network-parity-handoff.md`. It explains
  strict comparator calibration, exact capture identities and a fresh matched
  certificate/Chrome/consumer capture. No consumer network parity is claimed.

### Final integration and Linux coverage — last

- [ ] Complete all remaining functional/consumer work first. Coordinate with
  originating turbo-dom chat `01a20a93-042c-72a0-9c88-ccc6b8083c2e` before
  integration or CPU-intensive comparisons. Use at most the agreed compiler
  slots and wait for quiet benchmark windows; do not stop another lane's tests.
- [ ] Commit final source normally, preserve hooks, record exact HEAD/tree,
  SDK and artifact identities, and re-run affected checks on combined source.
- [ ] Run Linux core default coverage at the unchanged **100%** floor.
- [ ] Run Linux core `computed-style-grammar` coverage at unchanged **100%**.
- [ ] Run Linux browser-env coverage at unchanged **97.6%**.
- [ ] The first default ARM64 coverage attempt reported **99.85%**, missing 21
  lines in a test-only file that its parent feature did not compile. The intact
  tests were moved into that feature-gated parent at `72e3d938`; focused grammar
  tests passed 4/4. Both real coverage modes must now be rerun; do not lower a
  floor or exclude tests. Runner and known limits:
  `scripts/agent/LINUX-ARM64-COVERAGE.md`.
- [ ] Report exact commits, gates, ignored tests, scoped limitations and the
  integration state; never call the whole assignment complete until verified.
