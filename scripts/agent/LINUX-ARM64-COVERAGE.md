# Isolated Linux ARM64 coverage

This helper preserves the three CI commands' include paths, features, timeouts and fail-under thresholds (100%, 100%, and 97.6%). It adds offline, locked, one-job execution and a fresh target. It never downloads or publishes. ARM64 results do not establish CI's Linux x86_64 result. Rust 1.98 linking with the independently built V8 SDK remains unverified until the actual run succeeds.

First use `linux-arm64-browser-env.sh --mode prepare -- PATH ...` to freeze the exact final candidate and its complete source manifest, generated V8 crate and cargo cache. Include **every** relevant uncommitted tracked path; inspect its commit, candidate patch, source manifest and generator check. The coverage runner validates the manifest but cannot prove an operator selected all intended edits. Freshly freeze again after changes. The source snapshot is copied per mode, a fresh Cargo home is assembled from lockfile-checksummed archives and the offline index, and each run gets a fresh target and output; no prior artifacts are overwritten. The verified toolchain is stored under `crates/turbo-dom-v8/.download/linux-arm64-coverage-tools.Clf0wEgc` and the reviewed SDK under `crates/turbo-dom-v8/.download/linux-arm64-tools` in this worktree. Preserve their acquisition receipts.

After coordinating CPU use, run each separately with a new nonexistent output path:

```sh
python3 scripts/agent/linux_arm64_coverage.py --mode turbo-dom --snapshot "$SNAPSHOT" --tools "$COVERAGE_TOOLS" --sdk "$SDK_TOOLS" --cache "$VERIFIED_CACHE" --out "$NEW_OUTPUT"
```

The other explicit modes are `turbo-dom-computed-style-grammar` and `browser-env`. The runner verifies the frozen manifest, reviewed SDK pair hashes, tool executable hashes, pinned Docker image and architecture; mounts the fresh source copy writable (tarpaulin writes under its `target`) and tools read-only; disables networking; and records command, identity, container name, log, exit code and coverage JSON. The container is retained. Inspect `run.log`, the JSON, and `docker inspect` before treating an exit-zero run as evidence. Failures preserve the output directory; use a new path for a retry. A failure before the output directory is created is printed to stderr. An interruption can leave no exit code: inspect the retained container and logs; do not claim success or restart it in place.

Verify controls without Docker, compilation, network or coverage:

```sh
python3 scripts/agent/test_linux_arm64_coverage.py
```

The executable hashes are checked, but this is not a full re-hash of every Rust toolchain library. Keep the official installation receipt and archive verification with the artifacts. Offline Cargo metadata resolution, writable-source operation with tarpaulin, and SDK compatibility must be demonstrated by real runs; this helper's synthetic controls do not establish those properties.

For the snapshot `linux-arm64-browser-env.NRwGiWBe`, a separate cache lives at `crates/turbo-dom-v8/.download/linux-arm64-coverage-cache-20261129/cache`; its adjacent `receipt.json` records the 58 missing archives copied from the host Cargo cache, and all 370 registry archive hashes verified against that snapshot lockfile. The snapshot cache and previous failed run remain intact. Run the helper with this cache only for a lockfile with matching registry checksums. Each run verifies all registry archives before copying; this does not independently prove the local registry index or git dependencies are complete.

The runner freezes the original manifest bytes and rejects a pre-existing root `target`; it creates a real fresh root target and verifies its type and the remaining source identity after the run. It relies on tarpaulin's exit status and checks only that a JSON file exists: inspect the report and stdout for the expected crate, nonzero measured lines and executed tests before accepting evidence. The fresh Cargo home excludes existing extracted registry source and Cargo-home configuration; unsupported Git or alternate registry lock sources and workspace Cargo configuration fail closed. The offline index is copied with a recorded content manifest, checked before and after the run, but is not independently authenticated; archive checksums come from the frozen lockfile. The container runs Cargo with a curated environment. The checks pin selected tool executables and the SDK archive/binding, not the entire toolchain's libraries. The SDK was built using Rust 1.99 while the coverage toolchain is Rust 1.98; successful linking and tests must establish compatibility for the candidate.

Each run creates a fresh cache containing only verified locked archives and an index copy, records `index-manifest.json`, rejects symlinks in index/cache inputs, and clears inherited environment variables. Cargo extracts fresh source offline. Index completeness and whether Cargo mutates the index during an offline run remain untested; failures preserve the attempt for inspection.

Tarpaulin uses `cargo +1.98.0` for its child operations. The runner places the pinned image’s rustup proxies ahead of the direct toolchain binaries, points RUSTUP_HOME at the verified 1.98 installation, and fails its `cargo +1.98.0 --version` preflight before coverage if the proxy is unavailable or selects another version. A real run must still establish that the image contains working proxies and that the selected SDK links. Failed attempt 2 remains preserved as evidence of the previous direct-Cargo failure.
