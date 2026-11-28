# Isolated Linux arm64 browser environment gates

`scripts/agent/linux-arm64-browser-env.sh` snapshots a reviewed source candidate
and runs either a focused `node_type` gate or the full browser-env library
suite against the pinned Linux arm64 V8 SDK. It uses one Docker CPU, one Cargo
job, one Rust test thread, `--offline --locked`, and the same
`host-internals,test-support` features as the earlier Linux integration gate.
It does not enable `fast-api-profile` or access Surf fixtures.

Prerequisites are the generated `crates/turbo-dom-v8/crate`, the pinned upstream
source archive, the Linux SDK and matching generated bindings, the offline Cargo
cache and the prior browser-env target cache. By default their locations are
under `crates/turbo-dom-v8/.download/`; the image is the exact image ID recorded
by the existing `turbo-v8-158-linux-arm64-browser-env` container. The SDK and
binding hashes are checked against the snapshot's `pins-158.json` before and
after each gate. The generated crate is checked against the pinned upstream
source archive before either container starts.

On the macOS APFS host, `cp -cR` creates independent copies of the Cargo cache
and browser-env target, leaving the originals untouched. The SDK and source
snapshot are mounted read-only. The utility needs disk space for changed build
outputs and for a source snapshot. No prior logs or artifacts are overwritten.

Run the focused gate first:

```sh
scripts/agent/linux-arm64-browser-env.sh --mode focused
```

The default focused filter is `node_type`. To select a different set of tests,
use an explicit literal test-name substring, for example:

```sh
scripts/agent/linux-arm64-browser-env.sh --mode focused --filter collection_record --resume "$RUN_DIR"
```

Filters are limited to 128 ASCII letters, digits, underscores, colons, dots and
hyphens, and must begin with a letter, digit or underscore. They are not shell
expressions or regular expressions. The run records the filter in
`focused-filter.txt`; it fails if the test harness reports zero tests or no test
count, even if Cargo exits successfully. Filters are only accepted in focused
mode. A different focused filter requires a new run directory because prior
focused logs and containers are never overwritten.

To create and validate the snapshot and cloned caches without launching any
test container, use `--mode prepare`, then pass the printed directory to
`--mode focused --resume "$RUN_DIR"` when a compiler slot is available.

The utility prints a new `.evidence/chrome158/linux-arm64-browser-env.*` run
directory and a unique retained container name. Capture the printed directory
as `RUN_DIR`. The default snapshot contains `HEAD` plus tracked edits to
`browser_env.rs` and `perf_gates_tests.rs`. To snapshot different tracked edits,
pass their repository-relative paths after `--`; untracked paths are rejected:

```sh
scripts/agent/linux-arm64-browser-env.sh --mode focused -- path/to/first.rs path/to/second.rs
```

After a safe CPU barrier, run the full gate against that exact frozen source,
image, cloned target and cache:

```sh
scripts/agent/linux-arm64-browser-env.sh --mode full --resume "$RUN_DIR"
```

`--mode full` without `--resume` creates a fresh snapshot and runs only the
full gate. The run records the base commit, selected paths, tracked patch,
worktree status, full source-file manifest, image ID, exact Docker commands,
SDK hashes, per-gate logs, exit codes, container states and SHA256 receipts.
It refuses to run the same mode twice in one directory. A focused pass does not
prove the full suite, downstream acceptance or cross-platform release readiness.

## Pausing and recovering a running gate

Read the retained name from `focused-container.txt` or `full-container.txt`.
Confirm that the container is running and belongs to this run before acting:

```sh
docker inspect --format '{{.Name}} {{.State.Status}}' "$CONTAINER"
docker pause "$CONTAINER"      # reversible quiet window
docker unpause "$CONTAINER"    # continue the same process and cached objects
```

Do not use `docker start` to resume a paused or running test: it starts a new
process after exit. If the attached terminal is lost, inspect its state with
`docker inspect`, wait with `docker wait "$CONTAINER"`, and preserve a new log
using a new path, for example `docker logs "$CONTAINER" > "$RUN_DIR/recovered-1.log"`
only after verifying that path does not exist. Record its hash and exit status.
The automatically captured `*.log` may be incomplete after terminal loss, so
review the recovered log before reporting a result. Containers are deliberately
retained for inspection; remove one only after its evidence has been preserved.

For a different prepared local builder, set `LINUX_V8_IMAGE_ID` to an immutable
Docker image ID and optionally set `LINUX_V8_TOOLS_DIR`, `LINUX_V8_CACHE_DIR`,
`V8_SOURCE_ARCHIVE`, or `LINUX_V8_REFERENCE_CONTAINER`. The selected image must
provide the Rust 1.99 toolchain and native LLVM 24 paths encoded in the command;
changing an image is a new test environment and must be documented.
