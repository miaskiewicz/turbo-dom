# AGENTS.md

Field guide for AI agents (and humans) working on turbo-dom. Read this first.
The current architecture is in [CONSOLIDATION.md](CONSOLIDATION.md); the original
npm JS design is preserved in the [historical archive](RETIRED-NOTES.md). The dev notes
are in [CLAUDE.md](../CLAUDE.md); publishing is in [PUBLISHING.md](../PUBLISHING.md).

## One-command workflows

All in `scripts/agent/`. Each supports `--help`.

| script | what it does |
|---|---|
| [`build-napi.sh`](../scripts/agent/build-napi.sh) | Build the native html5ever addon with the shared cache env. Needed before any `npm test` / commit that touches `src/` or `test/`. |
| [`test-crate.sh CRATE [TEST]`](../scripts/agent/test-crate.sh) | `cargo test -p CRATE` with the right features and `CARGO_TARGET_DIR`. |
| [`coverage-crate.sh CRATE [VARIANT]`](../scripts/agent/coverage-crate.sh) | Tarpaulin against the ci.yml floor for that crate. |
| [`record-chrome-control.sh PROBE OUT`](../scripts/agent/record-chrome-control.sh) | Verify the explicit Stable Chrome binary and reviewed probe formatting/hash; write a new versioned control without overwriting history. |
| [`check-versions.sh`](../scripts/agent/check-versions.sh) | The version-sync guard (every manifest + lockfile + WASM pkg). |
| [`verify-copied.sh`](../scripts/agent/verify-copied.sh) | Run all three S1/S5 "verify copied" guards. |
| [`release-prep.sh X.Y.Z`](../scripts/agent/release-prep.sh) | Bump every manifest, re-lock, rebuild WASM, run the guards. Does **not** tag or publish. |

For paired native layout performance and output-parity checks, use
[`benchmark-cascade-refs.py`](../scripts/benchmark-cascade-refs.py) with two refs;
the [runbook](CASCADE-PERFORMANCE.md) explains accuracy gates, retained artifacts
and timing noise.

## Shared cache locations

The helpers read these via `scripts/agent/lib.sh`; override any one with an
env var of the same name.

| name | default | what |
|---|---|---|
| `CACHE_ROOT` | `~/.cache/turbo-consolidation` | parent dir |
| `CHROME156` | `$CACHE_ROOT/chrome156/chrome-headless-shell-mac-arm64/chrome-headless-shell` | Historical Chrome 156 controls only |
| `CHROME_EXECUTABLE` | Explicit reviewed path | Current Chrome Stable control binary; exact version checked by the recording helper |
| `V8_ARCHIVE` → `RUSTY_V8_ARCHIVE` | Explicit patched Chrome 158 SDK | Set its `RUSTY_V8_ARCHIVE_SHA256`, `RUSTY_V8_SRC_BINDING_PATH`, and `RUSTY_V8_SRC_BINDING_SHA256` too; browser-env helpers check both file hashes before Cargo |
| `TARGET_DIR` → `CARGO_TARGET_DIR` | Worktree-local `crates/turbo-dom-v8/.download/target-agent-158` | Cargo target isolated from other worktrees |
| experiment target | a persistent worktree-owned directory, e.g. `.local-work/target-experiment` | never share primary Cargo artifacts across parallel worktrees; save source/binary identity with results |

Run `bash scripts/agent/lib.sh --help` to verify each path exists on the host.

## Chrome Stable control probes

Only the probes listed by path and source hash in `scripts/agent/chrome-oracle-probes.json` are approved for the recording helper. These probes honor this contract:

```sh
node scripts/FOO-chrome-control.mjs [--chrome PATH] [--out FILE]
```

Most approved probes use these chromium.launch args:

```
headless: true, args: ["--use-mock-keychain", "--password-store=basic"]
```

The Stable window-getter probe retains the older control's default launch flags
for comparison and records that choice. Record each probe's actual environment.

A new probe must support both explicit arguments and write only its requested output. Format and review its source, then add its path and SHA256 to the allowlist before recording with:

```bash
CHROME_EXECUTABLE=/path/to/reviewed/chrome scripts/agent/record-chrome-control.sh my-new-probe crates/turbo-dom/tests/fixtures/my_new_probe_chrome158.json
```

The wrapper requires a fresh output path, verifies the exact version and executable SHA256 in `scripts/agent/chrome-oracle-pin.json`, checks Biome formatting and rejects source hashes that differ from the reviewed allowlist. It does not modify probe source. Set `BIOME_BIN` to a reviewed formatter executable when it is not installed in this worktree; the wrapper fails on a missing formatter. Historical probes outside the allowlist may have hardcoded destinations and must not be run through the wrapper. Update the Chrome pin only after reviewing a new Stable release. See [CHROME-UPDATE-ORACLE.md](CHROME-UPDATE-ORACLE.md) for the full source, binary, runtime and parity process.

## Coverage floors (ci.yml, blocking)

| crate / variant | floor |
|---|---|
| `turbo-dom` | 100 |
| `turbo-dom-parser` (`src/core.rs`) | 100 |
| `turbo-dom-layout` (default) | 99.75 |
| `turbo-dom-layout` (`all-features`: svg+perf+serde+test-support) | 99.75 |
| `turbo-dom-raster` (default / `avif` / `jxl`) | 99.9 each |
| `turbo-dom-browser-env` (`host-internals,test-support`) | 97.6 |

Don't lower one to pass a change. Add or restructure the code so the test covers
the real behaviour; a provably dead defensive line is `unreachable!()` with its
proof in a comment.

## Pre-publish pin and tagging

turbo-dom is the leaf: consumers (turbo-test, turbo-html2pdf, turbo-surf) pin a
pre-publish `turbo-dom-*` through `[patch.crates-io]` against this repo's
release branch while the release PR is open. The order is:

1. Open and merge this repo's release PR into `main` with a merge commit.
2. Create an **annotated** `vX.Y.Z` tag on the actual merge commit
   (not the PR branch tip). Pushing it triggers `publish.yml`.
3. Once crates.io lists every crate, consumers drop their `[patch.crates-io]`
   sections and re-lock (see
   [docs/CONSOLIDATION.md](CONSOLIDATION.md) "How consumers depend on the
   crates" for the exact section names).

Never tag without the release PR merged, and never force-push the tag.

## Pre-commit hook gotchas

The hook is `.githooks/pre-commit`, zero-dep, wired by the `prepare` script at
`npm install`. It runs `npm run test:cov` **only** when staged paths match
`src/` / `test/` / `harness/` / `index.js` / `package.json`.

- A src/test change needs the native addon present. Run
  [`scripts/agent/build-napi.sh`](../scripts/agent/build-napi.sh) first.
- Don't commit with `--no-verify`. If the hook fails, fix the test, don't
  bypass it.
- Commit subjects: short, lower-case / sentence-case, scope in parens
  (`fix(runtime): ...`, `chore(release): ...`). Match the style of
  `git log --oneline` on `main`.
- A Chrome-control probe you hand-edit must be biome-formatted before it lands.
  The recording helper checks formatting and the reviewed source hash; it does not edit the probe.

## Agent etiquette

- Branches follow `chore/<area>-<topic>` or `fix(<scope>)/<topic>`. One PR per
  logical change.
- Never touch `CLAUDE.md`, `CHANGELOG.md` or `.github/workflows/` from an
  agent-tooling PR — those are the release agents' territory.
- Large hand-off notes live in the group's shared notes folder (outside the
  repo), not in the PR.
- Long-running builds (`npm run build`, tarpaulin, publish-crate-dry-run) run
  in the background.
